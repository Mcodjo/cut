//! Ce que l'application garde en mémoire : l'atelier, le projet ouvert, l'opération en cours.

use motivy_moteur::execution::Suivi;
use motivy_moteur::ia::Reglages as ReglagesIa;
use motivy_moteur::outils::Outils;
use motivy_moteur::projet::{Atelier, Projet};
use motivy_moteur::style::Bibliotheque;
use motivy_moteur::transcription::{self, Moteur};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

/// Réglages enregistrés dans un fichier JSON. Aucune clé n'y figure.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    pub moteur: Moteur,
    pub modele: String,
    pub langue: String,
    pub ia: ReglagesIa,
    pub sortie: String,
}

pub struct Interne {
    pub reglages: Reglages,
    pub projet: Option<Projet>,
    pub suivi: Option<Suivi>,
    pub occupe: bool,
}

pub struct Etat {
    pub dossier: PathBuf,
    pub interne: Mutex<Interne>,
}

pub fn dossier_donnees() -> PathBuf {
    if let Some(d) = std::env::var_os("MOTIVY_DONNEES") {
        return d.into();
    }
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("Motivy")
}

impl Etat {
    pub fn nouveau() -> Etat {
        let dossier = dossier_donnees();
        let mut reglages: Reglages = std::fs::read_to_string(dossier.join("reglages.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if reglages.langue.is_empty() {
            reglages.langue = "fr".into();
        }
        if reglages.modele.is_empty() {
            reglages.modele = dossier.join("modeles").join("ggml-small.bin").to_string_lossy().into_owned();
        }
        Etat { dossier, interne: Mutex::new(Interne { reglages, projet: None, suivi: None, occupe: false }) }
    }

    pub fn atelier(&self, r: &Reglages) -> Result<Atelier, String> {
        let mut dossiers = Vec::new();
        if let Some(d) = std::env::var_os("MOTIVY_FFMPEG") {
            dossiers.push(PathBuf::from(d));
        }
        if let Some(p) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("outils"))) {
            dossiers.push(p);
        }
        Ok(Atelier {
            outils: Outils::trouver(&dossiers).map_err(|e| e.to_string())?,
            travail: self.dossier.join("projets"),
            styles: Bibliotheque::nouvelle(self.dossier.join("styles")),
            transcription: transcription::Reglages { moteur: r.moteur, modele: PathBuf::from(&r.modele), langue: r.langue.clone() },
        })
    }

    pub fn enregistrer_reglages(&self, r: &Reglages) -> Result<(), String> {
        std::fs::create_dir_all(&self.dossier).map_err(|_| "Impossible de créer le dossier de Motivy.".to_string())?;
        let json = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
        std::fs::write(self.dossier.join("reglages.json"), json).map_err(|_| "Impossible d'enregistrer les réglages.".to_string())
    }
}
