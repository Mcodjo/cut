//! Ce que l'analyse d'une vidéo a mesuré. Gardée en cache : changer de style ne la refait pas.

use crate::media::InfosMedia;
use crate::son::{self, Silence};
use crate::style::Auto;
use crate::transcription::Mot;
use serde::{Deserialize, Serialize};

/// Centre du visage dans l'image vue, de 0 à 1 (0,5 et 0,38 : personne centrée).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Personne {
    pub x: f64,
    pub y: f64,
    /// Part des images où une personne a été repérée, de 0 à 1.
    pub certitude: f64,
}

impl Default for Personne {
    fn default() -> Self {
        Personne { x: 0.5, y: 0.38, certitude: 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Analyse {
    pub infos: InfosMedia,
    /// Niveau de la voix par fenêtre de 20 ms, en décibels.
    pub niveaux: Vec<f32>,
    #[serde(default)]
    pub personne: Personne,
    /// Mots entendus, horaires de la vidéo d'origine. Vide tant que la transcription n'est pas faite.
    #[serde(default)]
    pub mots: Vec<Mot>,
}

impl Analyse {
    pub fn duree(&self) -> f64 {
        self.infos.duree
    }

    pub fn niveaux(&self) -> Vec<f64> {
        self.niveaux.iter().map(|n| *n as f64).collect()
    }

    /// Silences d'au moins `duree_min` secondes, au seuil du style.
    pub fn silences(&self, seuil: Auto, duree_min: f64) -> Vec<Silence> {
        if !self.infos.a_son || self.niveaux.is_empty() {
            return Vec::new();
        }
        son::silences_niveaux(&self.niveaux(), seuil, duree_min)
    }

    /// Vrai quand le son ne contient aucune parole mesurable.
    pub fn sans_parole(&self, seuil: Auto) -> bool {
        if !self.infos.a_son || self.niveaux.is_empty() {
            return true;
        }
        let calme: f64 = self.silences(seuil, 0.02).iter().map(|s| s.fin - s.debut).sum();
        calme >= 0.97 * self.niveaux.len() as f64 * 0.02
    }
}
