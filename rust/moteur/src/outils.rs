//! Programmes externes : FFmpeg et FFprobe, livrés dans le dossier de l'application ou installés sur le PC.

use crate::erreur::{Erreur, Resultat};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub struct Outils {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
    capacites: std::sync::Arc<OnceLock<Capacites>>,
}

/// Ce que le FFmpeg trouvé sait faire.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Capacites {
    pub version: String,
    pub whisper: bool,
    pub sous_titres: bool,
    pub x264: bool,
}

/// Une commande qui n'ouvre pas de fenêtre noire sous Windows.
pub fn commande(programme: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(programme);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

fn chercher(nom: &str, dossiers: &[PathBuf]) -> Option<PathBuf> {
    let fichier = format!("{nom}{}", std::env::consts::EXE_SUFFIX);
    let chemin = std::env::var_os("PATH").unwrap_or_default();
    dossiers.iter().cloned().chain(std::env::split_paths(&chemin)).map(|d| d.join(&fichier)).find(|p| p.is_file())
}

impl Outils {
    /// Cherche d'abord dans les dossiers donnés (le dossier `outils` de l'application), puis dans le PATH.
    pub fn trouver(dossiers: &[PathBuf]) -> Resultat<Outils> {
        let manque = || {
            Erreur::nouvelle(
                "FFmpeg est introuvable. Placez ffmpeg et ffprobe dans le dossier « outils » de Motivy, ou installez FFmpeg 9.",
            )
        };
        let ffmpeg = chercher("ffmpeg", dossiers).ok_or_else(manque)?;
        let ffprobe = ffmpeg.with_file_name(format!("ffprobe{}", std::env::consts::EXE_SUFFIX));
        let ffprobe = if ffprobe.is_file() { ffprobe } else { chercher("ffprobe", dossiers).ok_or_else(manque)? };
        Ok(Outils { ffmpeg, ffprobe, capacites: Default::default() })
    }

    /// Version et filtres disponibles, lus une seule fois.
    pub fn capacites(&self) -> &Capacites {
        self.capacites.get_or_init(|| {
            let lire = |args: &[&str]| {
                commande(&self.ffmpeg)
                    .args(args)
                    .output()
                    .map(|s| String::from_utf8_lossy(&s.stdout).into_owned())
                    .unwrap_or_default()
            };
            let version = lire(&["-hide_banner", "-version"]);
            let filtres = lire(&["-hide_banner", "-filters"]);
            let codeurs = lire(&["-hide_banner", "-encoders"]);
            let a_filtre = |nom: &str| filtres.lines().any(|l| l.split_whitespace().nth(1) == Some(nom));
            Capacites {
                version: version.split_whitespace().nth(2).unwrap_or("inconnue").to_string(),
                whisper: a_filtre("whisper"),
                sous_titres: a_filtre("ass"),
                x264: codeurs.contains("libx264"),
            }
        })
    }

    /// Refuse clairement un FFmpeg qui ne peut pas faire le rendu.
    pub fn verifier_rendu(&self) -> Resultat<()> {
        let c = self.capacites();
        if !c.sous_titres || !c.x264 {
            return Err(Erreur::Message(format!(
                "Ce FFmpeg (version {}) ne sait pas dessiner les sous-titres ou écrire du H.264. Installez FFmpeg 9 complet.",
                c.version
            )));
        }
        Ok(())
    }
}
