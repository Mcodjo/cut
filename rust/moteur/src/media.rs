//! Description d'un fichier vidéo ou son, et extraction de la voix.

use crate::erreur::{Contexte, Erreur, Resultat};
use crate::execution::{lancer_ffmpeg, vers_fichier, Suivi};
use crate::outils::{commande, Outils};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfosMedia {
    /// En secondes.
    pub duree: f64,
    /// Dimensions telles qu'on les voit, rotation du téléphone comprise.
    pub largeur: u32,
    pub hauteur: u32,
    /// Rotation demandée par le téléphone : 0, 90, 180 ou 270 degrés.
    pub rotation: u32,
    pub images_par_seconde: f64,
    /// Les téléphones filment souvent à cadence variable.
    pub cadence_variable: bool,
    pub a_image: bool,
    pub a_son: bool,
}

/// Nom du fichier seul, pour les messages : le chemin complet peut contenir le nom de l'utilisateur.
pub fn nom(chemin: &Path) -> String {
    chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn fraction(v: Option<&Value>) -> f64 {
    let texte = v.and_then(Value::as_str).unwrap_or("0/1");
    let (a, b) = texte.split_once('/').unwrap_or((texte, "1"));
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(a), Ok(b)) if b > 0.0 => a / b,
        _ => 0.0,
    }
}

fn nombre(v: Option<&Value>) -> Option<f64> {
    v.and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse().ok()))
}

pub fn sonder(outils: &Outils, chemin: &Path) -> Resultat<InfosMedia> {
    if !chemin.is_file() {
        return Err(Erreur::Message(format!("Fichier introuvable : « {} ».", nom(chemin))));
    }
    let illisible = || Erreur::Message(format!("Fichier illisible : « {} » n'est pas une vidéo, ou il est abîmé.", nom(chemin)));
    let sortie = commande(&outils.ffprobe)
        .args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(chemin)
        .output()
        .map_err(|e| Erreur::Message(format!("FFprobe n'a pas pu démarrer : {e}")))?;
    if !sortie.status.success() {
        return Err(illisible());
    }
    let json: Value = serde_json::from_slice(&sortie.stdout).map_err(|_| illisible())?;
    let flux = json["streams"].as_array().cloned().unwrap_or_default();
    // Une pochette d'album n'est pas une image de vidéo.
    let image = flux.iter().find(|f| f["codec_type"] == "video" && f["disposition"]["attached_pic"] != 1);
    let son = flux.iter().find(|f| f["codec_type"] == "audio");
    if image.is_none() && son.is_none() {
        return Err(illisible());
    }
    let duree = nombre(json["format"].get("duration"))
        .or_else(|| flux.iter().filter_map(|f| nombre(f.get("duration"))).reduce(f64::max))
        .unwrap_or(0.0);
    let (mut largeur, mut hauteur, mut rotation, mut ips, mut variable) = (0, 0, 0, 0.0, false);
    if let Some(v) = image {
        largeur = v["width"].as_u64().unwrap_or(0) as u32;
        hauteur = v["height"].as_u64().unwrap_or(0) as u32;
        let angle = v["side_data_list"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|d| nombre(d.get("rotation")))
            .or_else(|| nombre(v["tags"].get("rotate")))
            .unwrap_or(0.0);
        rotation = ((angle.round() as i64).rem_euclid(360) as u32 + 45) / 90 * 90 % 360;
        if rotation % 180 == 90 {
            std::mem::swap(&mut largeur, &mut hauteur);
        }
        let moyenne = fraction(v.get("avg_frame_rate"));
        let nominale = fraction(v.get("r_frame_rate"));
        ips = if moyenne > 0.0 { moyenne } else { nominale };
        variable = moyenne > 0.0 && nominale > 0.0 && (moyenne - nominale).abs() > 0.05 * moyenne;
    }
    if image.is_some() && (largeur == 0 || hauteur == 0) {
        return Err(illisible());
    }
    Ok(InfosMedia {
        duree,
        largeur,
        hauteur,
        rotation,
        images_par_seconde: ips,
        cadence_variable: variable,
        a_image: image.is_some(),
        a_son: son.is_some(),
    })
}

/// Extrait la voix en WAV mono 16 bits à la fréquence donnée.
pub fn extraire_voix(outils: &Outils, source: &Path, vers: &Path, frequence: u32, suivi: &Suivi) -> Resultat<()> {
    let infos = sonder(outils, source)?;
    if !infos.a_son {
        return Err(Erreur::Message(format!("« {} » n'a pas de son.", nom(source))));
    }
    vers_fichier(vers, |temporaire| {
        let mut args = arguments(["-i"]);
        args.push(source.into());
        // Le son est calé sur le temps de la vidéo : un son qui commence en retard est précédé de silence,
        // et les trous du son (fréquents sur les téléphones) sont comblés.
        args.extend(arguments(["-map", "0:a:0", "-vn", "-af", "aresample=async=1:first_pts=0", "-ac", "1", "-ar", &frequence.to_string(), "-c:a", "pcm_s16le"]));
        args.push(temporaire.into());
        lancer_ffmpeg(outils, None, &args, infos.duree, suivi).map(|_| ())
    })
}

/// Arguments de commande à partir de textes.
pub fn arguments<'a>(textes: impl IntoIterator<Item = &'a str>) -> Vec<std::ffi::OsString> {
    textes.into_iter().map(Into::into).collect()
}

/// Une image fixe (JPEG) de la vidéo à l'instant donné, pour montrer un aperçu quand le système ne sait pas lire la vidéo.
pub fn image(outils: &Outils, source: &Path, instant: f64, vers: &Path) -> Resultat<()> {
    vers_fichier(vers, |temporaire| {
        let mut args = arguments(["-v", "error", "-y", "-ss", &format!("{:.3}", instant.max(0.0)), "-i"]);
        args.push(source.into());
        args.extend(arguments(["-frames:v", "1", "-q:v", "3", "-f", "image2", "-c:v", "mjpeg"]));
        args.push(temporaire.into());
        let r = crate::outils::commande(&outils.ffmpeg).args(&args).output().contexte("Lecture d'une image de la vidéo")?;
        if r.status.success() && temporaire.metadata().map(|m| m.len() > 0).unwrap_or(false) {
            Ok(())
        } else {
            Err(crate::execution::expliquer(&String::from_utf8_lossy(&r.stderr)))
        }
    })
}
