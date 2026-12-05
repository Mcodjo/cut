//! Moteur de montage vidéo de Motivy.
//!
//! Il calcule un montage neutre (images gardées, zooms, textes, sons), qu'un moteur de rendu exécute ensuite.

pub mod analyse;
pub mod ass;
pub mod cadrage;
pub mod decoupe;
pub mod erreur;
pub mod execution;
pub mod ia;
pub mod mcp;
pub mod media;
pub mod montage;
pub mod polices;
pub mod projet;
pub mod outils;
pub mod outils_rapides;
pub mod rendu;
pub mod reseau;
pub mod son;
pub mod sous_titres;
pub mod srt;
pub mod style;
pub mod texte;
pub mod transcription;

pub use erreur::{Erreur, Resultat};
