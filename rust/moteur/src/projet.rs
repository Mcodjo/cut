//! Projet : une vidéo, ses réglages et tout ce qui a déjà été calculé.
//!
//! L'analyse et la transcription sont gardées dans le dossier du projet : rouvrir la vidéo ou changer
//! de style ne les refait pas. Seuls le montage (quelques millisecondes) et le rendu sont refaits.

use crate::analyse::{analyser, Analyse, VOIX};
use crate::decoupe::Retouches;
use crate::erreur::{Contexte, Erreur, Resultat};
use crate::execution::{vers_fichier, Suivi};
use crate::ia::{assistant, Client};
use crate::media::{self, extraire_voix};
use crate::montage::{composer, Ajouts, Demande, Format, Marque, Montage};
use crate::outils::Outils;
use crate::rendu::{Controle, MoteurRendu, Qualite, RenduFfmpeg};
use crate::son::FREQUENCE;
use crate::srt;
use crate::style::{Auto, Bibliotheque};
use crate::texte::identifiant;
use crate::transcription::{self, aligner, Mot, Moteur};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const VERSION: u32 = 1;
const FICHIER: &str = "projet.json";

/// Ce dont le moteur a besoin pour travailler : outils, dossiers, styles, transcription.
#[derive(Clone, Debug)]
pub struct Atelier {
    pub outils: Outils,
    /// Les projets sont rangés ici, un dossier par vidéo.
    pub travail: PathBuf,
    pub styles: Bibliotheque,
    pub transcription: transcription::Reglages,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Transcrit {
    moteur: Moteur,
    langue: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Etat {
    version: u32,
    source: PathBuf,
    empreinte: u64,
    analyse: Analyse,
    transcrit: Option<Transcrit>,
    /// Nombre de fois où la transcription a vraiment tourné.
    transcriptions: u32,
    style: String,
    format: Format,
    marque: Marque,
    ajouts: Ajouts,
    retouches: Retouches,
}

pub struct Projet {
    dossier: PathBuf,
    etat: Etat,
}

/// Signature d'un fichier : si elle change, le projet est refait.
fn empreinte(source: &Path) -> Resultat<u64> {
    let m = std::fs::metadata(source).contexte("Lecture de la vidéo")?;
    let date = m.modified().ok().and_then(|d| d.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for octet in source.to_string_lossy().bytes().chain(m.len().to_le_bytes()).chain(date.to_le_bytes()) {
        h = (h ^ octet as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    Ok(h)
}

impl Projet {
    /// Ouvre la vidéo : reprend le projet déjà analysé, ou l'analyse.
    pub fn ouvrir(atelier: &Atelier, source: &Path, suivi: &Suivi) -> Resultat<Projet> {
        let source = std::path::absolute(source).contexte("Chemin de la vidéo")?;
        let empreinte = empreinte(&source).map_err(|_| Erreur::Message(format!("Fichier introuvable : « {} ».", media::nom(&source))))?;
        let nom = identifiant(&media::nom(&source)).unwrap_or_else(|| "video".into());
        let dossier = atelier.travail.join(format!("{}-{:08x}", nom.chars().take(24).collect::<String>(), empreinte >> 32));
        if let Some(etat) = lire_etat(&dossier).filter(|e| e.empreinte == empreinte && e.source == source) {
            return Ok(Projet { dossier, etat });
        }
        std::fs::create_dir_all(&dossier).contexte("Création du dossier du projet")?;
        let analyse = analyser(&atelier.outils, &source, &dossier, suivi)?;
        let etat = Etat {
            version: VERSION,
            source,
            empreinte,
            analyse,
            transcrit: None,
            transcriptions: 0,
            style: "classique".into(),
            format: Format::VERTICAL,
            marque: Marque::default(),
            ajouts: Ajouts::default(),
            retouches: Retouches::default(),
        };
        let projet = Projet { dossier, etat };
        projet.enregistrer()?;
        Ok(projet)
    }

    pub fn dossier(&self) -> &Path {
        &self.dossier
    }

    pub fn source(&self) -> &Path {
        &self.etat.source
    }

    pub fn analyse(&self) -> &Analyse {
        &self.etat.analyse
    }

    pub fn mots(&self) -> &[Mot] {
        &self.etat.analyse.mots
    }

    pub fn texte(&self) -> String {
        transcription::texte(self.mots())
    }

    pub fn est_transcrit(&self) -> bool {
        self.etat.transcrit.is_some()
    }

    /// Nombre de fois où la transcription a vraiment tourné pour cette vidéo.
    pub fn transcriptions_faites(&self) -> u32 {
        self.etat.transcriptions
    }

    pub fn style(&self) -> &str {
        &self.etat.style
    }

    pub fn format(&self) -> Format {
        self.etat.format
    }

    pub fn marque(&self) -> &Marque {
        &self.etat.marque
    }

    pub fn ajouts(&self) -> &Ajouts {
        &self.etat.ajouts
    }

    pub fn retouches(&self) -> &Retouches {
        &self.etat.retouches
    }

    pub fn choisir_style(&mut self, id: &str, styles: &Bibliotheque) -> Resultat<()> {
        styles.lire(id)?;
        self.etat.style = id.to_string();
        self.enregistrer()
    }

    pub fn choisir_format(&mut self, format: Format) -> Resultat<()> {
        self.etat.format = format;
        self.enregistrer()
    }

    pub fn definir_marque(&mut self, marque: Marque) -> Resultat<()> {
        self.etat.marque = marque;
        self.enregistrer()
    }

    pub fn definir_ajouts(&mut self, ajouts: Ajouts) -> Resultat<()> {
        self.etat.ajouts = ajouts;
        self.enregistrer()
    }

    pub fn definir_retouches(&mut self, retouches: Retouches) -> Resultat<()> {
        self.etat.retouches = retouches;
        self.enregistrer()
    }

    fn voix(&self, atelier: &Atelier, suivi: &Suivi) -> Resultat<PathBuf> {
        let voix = self.dossier.join(VOIX);
        if !voix.is_file() {
            extraire_voix(&atelier.outils, &self.etat.source, &voix, FREQUENCE, suivi)?;
        }
        Ok(voix)
    }

    /// Transcrit la voix, sauf si elle l'est déjà avec le même moteur et la même langue.
    pub fn transcrire(&mut self, atelier: &Atelier, cle: Option<&str>, forcer: bool, suivi: &Suivi) -> Resultat<()> {
        let voulu = Transcrit { moteur: atelier.transcription.moteur, langue: atelier.transcription.langue.clone() };
        if !forcer && self.etat.transcrit.as_ref() == Some(&voulu) {
            return Ok(());
        }
        if !self.etat.analyse.infos.a_son {
            return Err(Erreur::Message(format!("« {} » n'a pas de son : il n'y a rien à transcrire.", media::nom(&self.etat.source))));
        }
        let voix = self.voix(atelier, suivi)?;
        let silences = self.etat.analyse.silences(Auto::Auto, 0.2);
        let mots = transcription::transcrire(&atelier.outils, &voix, &silences, &atelier.transcription, cle, &self.dossier, suivi)?;
        self.etat.analyse.mots = mots;
        self.etat.transcrit = Some(voulu);
        self.etat.transcriptions += 1;
        self.enregistrer()
    }

    /// Transcrit si la vidéo a du son ; une vidéo muette se monte sans sous-titres.
    pub fn transcrire_si_possible(&mut self, atelier: &Atelier, cle: Option<&str>, suivi: &Suivi) -> Resultat<()> {
        if self.etat.analyse.infos.a_son {
            self.transcrire(atelier, cle, false, suivi)
        } else {
            Ok(())
        }
    }

    /// Remplace le texte par une version corrigée à la main ; les mots gardent leurs horaires.
    pub fn corriger_texte(&mut self, texte: &str) -> Resultat<()> {
        if self.etat.analyse.mots.is_empty() {
            return Err(Erreur::nouvelle("Il n'y a pas encore de texte à corriger : lancez d'abord la transcription."));
        }
        let mots = aligner(&self.etat.analyse.mots, texte);
        if mots.is_empty() {
            return Err(Erreur::nouvelle("Le texte ne peut pas être vide."));
        }
        self.etat.analyse.mots = mots;
        self.enregistrer()
    }

    pub fn corriger_par_ia(&mut self, client: &Client, suivi: &Suivi) -> Resultat<()> {
        self.etat.analyse.mots = assistant::corriger(client, &self.etat.analyse.mots, suivi)?;
        self.enregistrer()
    }

    /// Le montage neutre pour le style et le format choisis. Rapide : rien n'est relu ni retranscrit.
    pub fn montage(&self, atelier: &Atelier) -> Resultat<Montage> {
        let style = atelier.styles.lire(&self.etat.style)?;
        let voix = self.dossier.join(VOIX);
        Ok(composer(&Demande {
            source: &self.etat.source,
            voix: voix.is_file().then_some(voix.as_path()),
            analyse: &self.etat.analyse,
            style: &style,
            retouches: &self.etat.retouches,
            format: self.etat.format,
            marque: &self.etat.marque,
            ajouts: &self.etat.ajouts,
        }))
    }

    fn rendu(&self, atelier: &Atelier, qualite: Qualite, limite: Option<u64>) -> RenduFfmpeg {
        let mut r = RenduFfmpeg::nouveau(atelier.outils.clone(), self.dossier.join("rendu"));
        r.qualite = qualite;
        r.limite = limite;
        r
    }

    /// Court aperçu léger du début du montage.
    pub fn apercu(&self, atelier: &Atelier, secondes: f64, suivi: &Suivi) -> Resultat<PathBuf> {
        let m = self.montage(atelier)?;
        let sortie = self.dossier.join("apercu.mp4");
        let images = (secondes.clamp(1.0, 30.0) * m.images_par_seconde as f64).round() as u64;
        self.rendu(atelier, Qualite::Apercu, Some(images)).rendre(&m, &sortie, suivi)?;
        Ok(sortie)
    }

    /// La vidéo finale, contrôlée avant d'apparaître à l'emplacement demandé.
    pub fn exporter(&self, atelier: &Atelier, sortie: &Path, suivi: &Suivi) -> Resultat<Controle> {
        let m = self.montage(atelier)?;
        self.rendu(atelier, Qualite::Finale, None).rendre(&m, sortie, suivi)
    }

    /// Sous-titres à part : « srt » ou « vtt ».
    pub fn sous_titres(&self, atelier: &Atelier, genre: &str, sortie: &Path) -> Resultat<()> {
        let m = self.montage(atelier)?;
        if m.legendes.is_empty() {
            return Err(Erreur::nouvelle("Il n'y a pas de texte à écrire : lancez d'abord la transcription."));
        }
        let contenu = match genre.to_lowercase().as_str() {
            "srt" => srt::srt(&m.legendes, m.images_par_seconde),
            "vtt" => srt::vtt(&m.legendes, m.images_par_seconde),
            autre => return Err(Erreur::Message(format!("Format de sous-titres inconnu : « {autre} ». Choix : srt ou vtt."))),
        };
        vers_fichier(sortie, |p| std::fs::write(p, contenu).contexte("Écriture des sous-titres"))
    }

    pub fn enregistrer(&self) -> Resultat<()> {
        let json = serde_json::to_string(&self.etat).map_err(|e| Erreur::Message(e.to_string()))?;
        vers_fichier(&self.dossier.join(FICHIER), |p| std::fs::write(p, json).contexte("Enregistrement du projet"))
    }
}

fn lire_etat(dossier: &Path) -> Option<Etat> {
    let e: Etat = serde_json::from_slice(&std::fs::read(dossier.join(FICHIER)).ok()?).ok()?;
    (e.version == VERSION).then_some(e)
}
