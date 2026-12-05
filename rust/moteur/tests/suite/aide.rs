//! Vidéos d'essai fabriquées par FFmpeg, créées une seule fois par lancement.
use motivy_moteur::outils::Outils;
use std::path::PathBuf;
use std::process::Command;

pub fn outils() -> Outils {
    Outils::trouver(&[]).expect("FFmpeg est nécessaire pour ces tests")
}

pub fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("motivy-test-{}-{nom}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Lance FFmpeg avec des arguments séparés par des espaces, puis le fichier de sortie.
pub fn ffmpeg(arguments: &str, sortie: &std::path::Path) {
    let r = Command::new(outils().ffmpeg).args(["-v", "error", "-y"]).args(arguments.split_whitespace()).arg(sortie).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
}

pub const MIRE: &str = "-f lavfi -i testsrc2=s=320x180:r=30:d=2 -f lavfi -i sine=f=300:d=2 -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -shortest";
