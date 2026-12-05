//! Transcription sans internet par le filtre Whisper de FFmpeg (whisper.cpp).
//!
//! Le filtre coupe le son en blocs de taille fixe, au risque de couper un mot. La voix est donc d'abord
//! découpée sur ses vrais silences en blocs de moins de 28 s, chacun complété de silence jusqu'à 30 s :
//! Whisper travaille de toute façon par fenêtres de 30 s, et aucun mot n'est coupé.

use super::Mot;
use crate::erreur::{Contexte, Erreur, Resultat};
use crate::execution::{echapper_filtre, lancer_ffmpeg, Suivi};
use crate::media::arguments;
use crate::outils::Outils;
use crate::son::{self, Silence};
use std::path::Path;

pub const FREQUENCE_WHISPER: u32 = 16_000;
const BLOC: f64 = 30.0;
const PAROLE_MAX: f64 = 28.0;

/// Début et fin de chaque bloc, coupés au milieu d'un silence quand c'est possible.
pub fn blocs(duree: f64, silences: &[Silence]) -> Vec<(f64, f64)> {
    let mut blocs = Vec::new();
    let mut debut = 0.0;
    while duree - debut > 1e-6 {
        if duree - debut <= PAROLE_MAX {
            blocs.push((debut, duree));
            break;
        }
        let limite = debut + PAROLE_MAX;
        // Le silence le plus tardif qui permet un bloc d'au moins 8 s.
        let coupe = silences
            .iter()
            .map(|s| (s.debut + s.fin) / 2.0)
            .filter(|m| *m > debut + 8.0 && *m <= limite)
            .last()
            .unwrap_or(limite);
        blocs.push((debut, coupe));
        debut = coupe;
    }
    blocs
}

/// Lit les lignes JSON du filtre Whisper. Le texte n'y est pas échappé : on le prend entre les repères.
pub fn lire_sortie(texte: &str) -> Vec<Mot> {
    texte
        .lines()
        .filter_map(|ligne| {
            let nombre = |cle: &str| -> Option<f64> {
                let reste = &ligne[ligne.find(cle)? + cle.len()..];
                reste[..reste.find([',', '}'])?].trim().parse().ok()
            };
            let debut = nombre("\"start\":")?;
            let fin = nombre("\"end\":")?;
            let ouverture = ligne.find("\"text\":\"")? + 8;
            let fermeture = ligne.rfind("\",\"language\"").or_else(|| ligne.rfind("\"}"))?;
            let mot = ligne.get(ouverture..fermeture)?.replace("\\\"", "\"").trim().to_string();
            (!mot.is_empty()).then_some(Mot { texte: mot, debut: debut / 1000.0, fin: fin / 1000.0 })
        })
        .collect()
}

/// Remet chaque mot à son heure d'origine et écarte ce que Whisper a entendu dans le silence ajouté.
pub fn replacer(mots: &[Mot], blocs: &[(f64, f64)]) -> Vec<Mot> {
    mots.iter()
        .filter_map(|m| {
            let rang = ((m.debut + 0.02) / BLOC).floor().max(0.0) as usize;
            let (debut, fin) = *blocs.get(rang)?;
            let decalage = debut - rang as f64 * BLOC;
            let (d, f) = (m.debut + decalage, (m.fin + decalage).min(fin));
            (d < fin - 0.02).then(|| Mot { texte: m.texte.clone(), debut: d, fin: f.max(d + 0.04) })
        })
        .collect()
}

pub fn transcrire(
    outils: &Outils,
    voix: &Path,
    silences: &[Silence],
    modele: &Path,
    langue: &str,
    dossier: &Path,
    suivi: &Suivi,
) -> Resultat<Vec<Mot>> {
    if !modele.is_file() {
        return Err(Erreur::nouvelle(
            "Le modèle de transcription n'est pas installé. Téléchargez-le dans Réglages, ou choisissez Groq ou OpenAI.",
        ));
    }
    if !outils.capacites().whisper {
        return Err(Erreur::Message(format!(
            "Ce FFmpeg (version {}) n'a pas la transcription Whisper. Installez FFmpeg 9 complet, ou choisissez Groq ou OpenAI.",
            outils.capacites().version
        )));
    }
    let voix16 = dossier.join("voix16.wav");
    let (frequence, duree) = son::infos_wav(voix)?;
    if frequence == FREQUENCE_WHISPER {
        std::fs::copy(voix, &voix16).contexte("Préparation de la voix")?;
    } else {
        let mut args = arguments(["-i"]);
        args.push(voix.into());
        args.extend(arguments(["-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"]));
        args.push(voix16.clone().into());
        lancer_ffmpeg(outils, None, &args, duree, &suivi.etape(0.0, 0.05))?;
    }
    let decoupage = blocs(duree, silences);
    let blocs_wav = dossier.join("blocs16.wav");
    son::assembler_blocs(&voix16, &blocs_wav, &decoupage, BLOC)?;
    let sortie = dossier.join("mots_whisper.jsonl");
    let _ = std::fs::remove_file(&sortie);
    let filtre = format!(
        "aformat=sample_fmts=flt:channel_layouts=mono:sample_rates=16000,asetnsamples=n={}:p=1,\
         whisper=model={}:language={}:queue={}:destination=mots_whisper.jsonl:format=json:max_len=1:use_gpu=0",
        (BLOC * FREQUENCE_WHISPER as f64) as u32,
        echapper_filtre(&modele.to_string_lossy()),
        echapper_filtre(langue),
        BLOC
    );
    let fils = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).to_string();
    let args = arguments(["-filter_threads", &fils, "-i", "blocs16.wav", "-af", &filtre, "-f", "null", "-"]);
    lancer_ffmpeg(outils, Some(dossier), &args, decoupage.len() as f64 * BLOC, &suivi.etape(0.05, 1.0))?;
    let brut = std::fs::read_to_string(&sortie).unwrap_or_default();
    let _ = std::fs::remove_file(&blocs_wav);
    let _ = std::fs::remove_file(&voix16);
    Ok(replacer(&lire_sortie(&brut), &decoupage))
}
