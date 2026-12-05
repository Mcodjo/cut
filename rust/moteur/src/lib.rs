//! Moteur de montage vidéo de Motivy.
//!
//! Il calcule un montage neutre (images gardées, zooms, textes, sons), qu'un moteur de rendu exécute ensuite.

pub mod analyse;
pub mod decoupe;
pub mod erreur;
pub mod execution;
pub mod media;
pub mod outils;
pub mod reseau;
pub mod son;
pub mod style;
pub mod texte;
pub mod transcription;

pub use erreur::{Erreur, Resultat};
