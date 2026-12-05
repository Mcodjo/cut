//! Erreurs affichables telles quelles à l'utilisateur.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Erreur {
    /// Un message en français, prêt à être montré.
    Message(String),
    /// L'utilisateur a arrêté l'opération.
    Annule,
}

pub type Resultat<T> = Result<T, Erreur>;

impl Erreur {
    pub fn nouvelle(texte: impl Into<String>) -> Self {
        Erreur::Message(texte.into())
    }
}

impl fmt::Display for Erreur {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Erreur::Message(m) => f.write_str(m),
            Erreur::Annule => f.write_str("Opération arrêtée."),
        }
    }
}

impl std::error::Error for Erreur {}

/// Ajoute à une erreur système ce que l'application était en train de faire.
pub trait Contexte<T> {
    fn contexte(self, action: impl fmt::Display) -> Resultat<T>;
}

impl<T> Contexte<T> for std::io::Result<T> {
    fn contexte(self, action: impl fmt::Display) -> Resultat<T> {
        self.map_err(|e| {
            let cause = match e.kind() {
                std::io::ErrorKind::NotFound => "fichier introuvable".to_string(),
                std::io::ErrorKind::PermissionDenied => "accès refusé".to_string(),
                _ if e.raw_os_error() == Some(112) || e.raw_os_error() == Some(28) => "disque plein".to_string(),
                _ => e.to_string(),
            };
            Erreur::Message(format!("{action} : {cause}"))
        })
    }
}
