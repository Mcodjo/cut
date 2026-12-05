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

/// Écarte les mots que Whisper invente sur un silence (« Sous-titrage ST' 501 ») et range les horaires :
/// chaque mot commence après la fin du précédent et dure au moins 40 ms.
pub fn nettoyer(mots: &[Mot], silences: &[Silence]) -> Vec<Mot> {
    let dans_silence = |m: &Mot| {
        let duree = (m.fin - m.debut).max(1e-6);
        let couvert: f64 = silences.iter().map(|s| (m.fin.min(s.fin) - m.debut.max(s.debut)).max(0.0)).sum();
        couvert / duree >= 0.8
    };
    let mut gardes: Vec<Mot> = Vec::new();
    for m in mots.iter().filter(|m| !m.texte.trim().is_empty() && m.fin.is_finite() && m.debut.is_finite()) {
        if dans_silence(m) {
            continue;
        }
        let mut m = Mot { texte: m.texte.trim().to_string(), debut: m.debut.max(0.0), fin: m.fin };
        if let Some(p) = gardes.last() {
            m.debut = m.debut.max(p.fin);
        }
        m.fin = m.fin.max(m.debut + 0.04);
        gardes.push(m);
    }
    gardes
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
