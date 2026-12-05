//! Transcription mot par mot : Whisper dans FFmpeg sans internet, ou Groq et OpenAI par clé.

pub mod alignement;
pub mod api;
pub mod locale;

use crate::erreur::{Erreur, Resultat};
use crate::execution::Suivi;
use crate::outils::Outils;
use crate::son::Silence;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub use alignement::aligner;

/// Un mot prononcé, avec ses horaires dans la vidéo d'origine (en secondes).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mot {
    pub texte: String,
    pub debut: f64,
    pub fin: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Moteur {
    #[default]
    Locale,
    Groq,
    #[serde(rename = "openai")]
    OpenAi,
}

/// Réglages de la transcription. La clé n'en fait jamais partie : elle vient du coffre au moment de l'appel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    pub moteur: Moteur,
    /// Modèle Whisper au format ggml, pour la transcription locale.
    pub modele: PathBuf,
    pub langue: String,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages { moteur: Moteur::Locale, modele: PathBuf::new(), langue: "fr".into() }
    }
}

/// Transcrit la voix d'une vidéo. `voix` est la voix extraite en WAV mono, `silences` ses silences mesurés.
pub fn transcrire(
    outils: &Outils,
    voix: &Path,
    silences: &[Silence],
    reglages: &Reglages,
    cle: Option<&str>,
    dossier: &Path,
    suivi: &Suivi,
) -> Resultat<Vec<Mot>> {
    let cle = || cle.filter(|c| !c.trim().is_empty()).ok_or_else(|| Erreur::nouvelle("Aucune clé enregistrée pour ce service de transcription."));
    let mots = match reglages.moteur {
        Moteur::Locale => locale::transcrire(outils, voix, silences, &reglages.modele, &reglages.langue, dossier, suivi)?,
        Moteur::Groq => api::transcrire(outils, &api::GROQ, cle()?, voix, &reglages.langue, dossier, suivi)?,
        Moteur::OpenAi => api::transcrire(outils, &api::OPENAI, cle()?, voix, &reglages.langue, dossier, suivi)?,
    };
    Ok(nettoyer(&mots, silences))
}

/// Écarte les mots que Whisper invente sur un silence (« Sous-titrage ST' 501 »), range les horaires et
/// remet à leur place les vrais mots que Whisper a étirés dans la pause qui les précède.
///
/// Après une longue pause, Whisper date souvent les premiers mots de la phrase pendant le silence. Ces mots sont
/// vrais : on les reconnaît à ce qu'ils s'enchaînent, sans trou, avec la parole qui suit. Un mot inventé,
/// lui, reste isolé dans le silence. Chaque chaîne reconnue est répartie sur la parole mesurée, au prorata
/// de la longueur des mots.
pub fn nettoyer(mots: &[Mot], silences: &[Silence]) -> Vec<Mot> {
    const TROU_MAX: f64 = 0.3;
    let dans_silence = |m: &Mot| {
        let duree = (m.fin - m.debut).max(1e-6);
        let couvert: f64 = silences.iter().map(|s| (m.fin.min(s.fin) - m.debut.max(s.debut)).max(0.0)).sum();
        couvert / duree >= 0.8
    };
    let valides: Vec<Mot> = mots
        .iter()
        .filter(|m| !m.texte.trim().is_empty() && m.fin.is_finite() && m.debut.is_finite())
        .map(|m| Mot { texte: m.texte.trim().to_string(), debut: m.debut.max(0.0), fin: m.fin.max(m.debut.max(0.0)) })
        .collect();

    // Parole mesurée qui suit chaque silence : de la fin d'un silence au début du suivant.
    let fin_du_texte = valides.last().map(|m| m.fin).unwrap_or(0.0);
    let parole_apres = |t: f64| -> Option<(f64, f64)> {
        let s = silences.iter().find(|s| s.debut - 1e-6 <= t && t < s.fin)?;
        let suivant = silences.iter().filter(|x| x.debut >= s.fin - 1e-6).map(|x| x.debut).fold(f64::INFINITY, f64::min);
        Some((s.fin, suivant.min(fin_du_texte.max(s.fin + 0.1))))
    };

    let mut gardes: Vec<Mot> = Vec::new();
    let mut attente: Vec<Mot> = Vec::new();
    let mut i = 0;
    while i < valides.len() {
        let m = &valides[i];
        if dans_silence(m) {
            attente.push(m.clone());
            i += 1;
            continue;
        }
        let enchaine = !attente.is_empty()
            && attente.windows(2).all(|p| m_trou(&p[0], &p[1]) <= TROU_MAX)
            && m.debut - attente.last().map(|a| a.fin).unwrap_or(0.0) <= TROU_MAX;
        if enchaine {
            if let Some((debut, fin_max)) = parole_apres(attente[0].debut + (attente[0].fin - attente[0].debut) / 2.0) {
                // La chaîne et la parole qui la suit, jusqu'au prochain silence.
                let mut groupe = std::mem::take(&mut attente);
                while i < valides.len() && !dans_silence(&valides[i]) && valides[i].debut < fin_max - 0.02 {
                    groupe.push(valides[i].clone());
                    i += 1;
                }
                let fin = groupe.last().map(|g| g.fin).unwrap_or(fin_max).clamp(debut + 0.1, fin_max.max(debut + 0.1));
                repartir(&mut groupe, debut, fin);
                gardes.extend(groupe);
                continue;
            }
        }
        attente.clear();
        gardes.push(m.clone());
        i += 1;
    }

    let mut ranges: Vec<Mot> = Vec::with_capacity(gardes.len());
    for mut m in gardes {
        if let Some(p) = ranges.last() {
            m.debut = m.debut.max(p.fin);
        }
        m.fin = m.fin.max(m.debut + 0.04);
        ranges.push(m);
    }
    ranges
}

fn m_trou(a: &Mot, b: &Mot) -> f64 {
    b.debut - a.fin
}

/// Répartit les mots sur `[debut, fin]` au prorata de leur longueur.
fn repartir(mots: &mut [Mot], debut: f64, fin: f64) {
    let poids: Vec<f64> = mots.iter().map(|m| m.texte.chars().count().max(1) as f64 + 1.0).collect();
    let total: f64 = poids.iter().sum();
    let mut t = debut;
    for (m, p) in mots.iter_mut().zip(poids) {
        m.debut = t;
        t += (fin - debut) * p / total;
        m.fin = t;
    }
}

/// Resserre les horaires sur la parole mesurée : un mot ne commence ni ne finit dans un silence.
pub fn affiner(mots: &[Mot], silences: &[Silence]) -> Vec<Mot> {
    let mut sortie: Vec<Mot> = mots.to_vec();
    for m in &mut sortie {
        if let Some(s) = silences.iter().find(|s| s.debut <= m.debut && m.debut < s.fin && s.fin < m.fin) {
            m.debut = s.fin;
        }
        if let Some(s) = silences.iter().find(|s| s.debut < m.fin && m.fin <= s.fin && s.debut > m.debut) {
            m.fin = s.debut;
        }
    }
    sortie
}

/// Texte complet, mots séparés par une espace.
pub fn texte(mots: &[Mot]) -> String {
    mots.iter().map(|m| m.texte.as_str()).collect::<Vec<_>>().join(" ")
}
