//! Sous-titres à part, pour les plateformes qui les affichent elles-mêmes : SRT et WebVTT.

use crate::sous_titres::Legende;
use std::fmt::Write;

/// Millisecondes d'une image, arrondies.
fn millisecondes(image: u64, ips: u32) -> u64 {
    (image * 1000 + ips as u64 / 2) / ips.max(1) as u64
}

fn heure(image: u64, ips: u32, separateur: char) -> String {
    let ms = millisecondes(image, ips);
    format!("{:02}:{:02}:{:02}{separateur}{:03}", ms / 3_600_000, (ms / 60_000) % 60, (ms / 1000) % 60, ms % 1000)
}

/// Lignes d'une légende telles qu'à l'écran (l'espace insécable garde « ? » avec son mot).
fn lignes(l: &Legende) -> Vec<String> {
    l.texte().lines().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()
}

pub fn srt(legendes: &[Legende], ips: u32) -> String {
    let mut s = String::new();
    for (i, l) in legendes.iter().enumerate() {
        let _ = write!(s, "{}\r\n{} --> {}\r\n{}\r\n\r\n", i + 1, heure(l.debut, ips, ','), heure(l.fin, ips, ','), lignes(l).join("\r\n"));
    }
    s
}

pub fn vtt(legendes: &[Legende], ips: u32) -> String {
    let mut s = String::from("WEBVTT\n\n");
    for l in legendes {
        // En WebVTT, « < » et « & » ouvriraient une balise : ils sont écrits comme du texte.
        let texte: Vec<String> = lignes(l).iter().map(|t| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")).collect();
        let _ = write!(s, "{} --> {}\n{}\n\n", heure(l.debut, ips, '.'), heure(l.fin, ips, '.'), texte.join("\n"));
    }
    s
}
