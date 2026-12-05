//! Ce que l'analyse d'une vidéo a mesuré. Gardée en cache : changer de style ne la refait pas.

use crate::erreur::{Contexte, Erreur, Resultat};
use crate::execution::{lancer_ffmpeg, Suivi};
use crate::media::{self, arguments, InfosMedia};
use crate::outils::Outils;
use crate::son::{self, Silence, FREQUENCE};
use crate::style::Auto;
use crate::transcription::Mot;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Voix extraite d'une vidéo, dans le dossier de travail : WAV mono à 48 000 Hz.
pub const VOIX: &str = "voix.wav";
/// Modèle de repérage des visages (SeetaFace, licence BSD).
const MODELE_VISAGES: &[u8] = include_bytes!("../modeles/seeta_fd_frontal_v1.0.bin");
/// Largeur des images où l'on cherche le visage.
const LARGEUR_REPERAGE: u32 = 320;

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

/// Analyse une vidéo : description, niveau de la voix, place de la personne.
/// La voix extraite reste dans `dossier` (fichier `VOIX`) pour la transcription et le rendu.
pub fn analyser(outils: &Outils, source: &Path, dossier: &Path, suivi: &Suivi) -> Resultat<Analyse> {
    let infos = media::sonder(outils, source)?;
    if !infos.a_image {
        return Err(Erreur::Message(format!("« {} » n'a pas d'image : choisissez une vidéo.", media::nom(source))));
    }
    if infos.duree < 0.5 {
        return Err(Erreur::Message(format!("« {} » est trop courte pour être montée.", media::nom(source))));
    }
    std::fs::create_dir_all(dossier).contexte("Création du dossier de travail")?;
    let mut niveaux = Vec::new();
    if infos.a_son {
        let voix = dossier.join(VOIX);
        media::extraire_voix(outils, source, &voix, FREQUENCE, &suivi.etape(0.0, 0.5))?;
        niveaux = son::niveaux_wav(&voix)?.into_iter().map(|n| n as f32).collect();
    }
    suivi.verifier()?;
    let personne = reperer_personne(outils, source, &infos, dossier, &suivi.etape(0.5, 1.0))?;
    suivi.avancer(1.0);
    Ok(Analyse { infos, niveaux, personne, mots: Vec::new() })
}

fn mediane(mut valeurs: Vec<f64>) -> f64 {
    valeurs.sort_by(f64::total_cmp);
    valeurs[valeurs.len() / 2]
}

/// Cherche le visage le plus grand sur une quarantaine d'images réparties dans la vidéo.
pub fn reperer_personne(outils: &Outils, source: &Path, infos: &InfosMedia, dossier: &Path, suivi: &Suivi) -> Resultat<Personne> {
    let (sw, sh) = (infos.largeur.max(2) as f64, infos.hauteur.max(2) as f64);
    let largeur = LARGEUR_REPERAGE;
    let hauteur = ((largeur as f64 * sh / sw / 2.0).round() as u32 * 2).max(2);
    let pas = (infos.duree / 40.0).max(1.0);
    let fichier = dossier.join("visages.gris");
    let mut args = arguments(["-i"]);
    args.push(source.into());
    let filtre = format!("fps=1/{pas:.3},scale={largeur}:{hauteur},format=gray");
    args.extend(arguments(["-an", "-vf", &filtre, "-f", "rawvideo"]));
    args.push(fichier.clone().into());
    lancer_ffmpeg(outils, None, &args, infos.duree, &suivi.etape(0.0, 0.6))?;
    let octets = std::fs::read(&fichier).contexte("Repérage de la personne")?;
    let _ = std::fs::remove_file(&fichier);
    let taille = (largeur * hauteur) as usize;
    let images: Vec<&[u8]> = octets.chunks_exact(taille).collect();
    if images.is_empty() {
        return Ok(Personne::default());
    }
    let modele = rustface::read_model(std::io::Cursor::new(MODELE_VISAGES)).contexte("Lecture du modèle de visages")?;
    let mut detecteur = rustface::create_detector_with_model(modele);
    detecteur.set_min_face_size(24);
    detecteur.set_score_thresh(2.0);
    detecteur.set_pyramid_scale_factor(0.8);
    detecteur.set_slide_window_step(4, 4);
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for (i, image) in images.iter().enumerate() {
        suivi.verifier()?;
        let visages = detecteur.detect(&rustface::ImageData::new(image, largeur, hauteur));
        if let Some(v) = visages.iter().max_by_key(|v| v.bbox().width() * v.bbox().height()) {
            let b = v.bbox();
            xs.push((b.x() as f64 + b.width() as f64 / 2.0) / largeur as f64);
            ys.push((b.y() as f64 + b.height() as f64 / 2.0) / hauteur as f64);
        }
        suivi.etape(0.6, 1.0).avancer((i + 1) as f64 / images.len() as f64);
    }
    if xs.is_empty() {
        return Ok(Personne::default());
    }
    let certitude = xs.len() as f64 / images.len() as f64;
    Ok(Personne { x: mediane(xs).clamp(0.0, 1.0), y: mediane(ys).clamp(0.0, 1.0), certitude })
}
