//! IA par clé : le fournisseur de son choix, en option. Sans clé, tout le reste de Motivy fonctionne.
//!
//! L'IA propose, l'application vérifie : une réponse invalide laisse le montage inchangé.

pub mod assistant;
pub mod client;
pub mod fournisseurs;

pub use client::{Client, Reglages};
pub use fournisseurs::{catalogue, trouver, Fournisseur, Protocole};
