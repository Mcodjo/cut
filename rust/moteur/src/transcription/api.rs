//! Transcription par Groq ou OpenAI : la voix est envoyée en M4A, la réponse donne chaque mot daté.

use super::Mot;
use crate::erreur::{Erreur, Resultat};
use crate::execution::{lancer_ffmpeg, Suivi};
use crate::media::arguments;
use crate::outils::Outils;
use crate::reseau::{envoyer, multipart, Requete};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

pub struct Service {
    pub nom: &'static str,
    pub url: &'static str,
    pub modele: &'static str,
}

pub const GROQ: Service =
    Service { nom: "Groq", url: "https://api.groq.com/openai/v1/audio/transcriptions", modele: "whisper-large-v3-turbo" };
pub const OPENAI: Service =
    Service { nom: "OpenAI", url: "https://api.openai.com/v1/audio/transcriptions", modele: "whisper-1" };

/// Limite d'envoi des deux services.
const TAILLE_MAX: u64 = 25 * 1024 * 1024;

/// Mots d'une réponse `verbose_json` (même format chez Groq et OpenAI).
pub fn lire_reponse(corps: &str) -> Resultat<Vec<Mot>> {
    let illisible = || Erreur::nouvelle("La réponse du service de transcription est illisible.");
    let json: Value = serde_json::from_str(corps).map_err(|_| illisible())?;
    let mots = json["words"].as_array().ok_or_else(illisible)?;
    Ok(mots
        .iter()
        .filter_map(|m| {
            Some(Mot {
                texte: m["word"].as_str()?.trim().to_string(),
                debut: m["start"].as_f64()?,
                fin: m["end"].as_f64()?,
            })
        })
        .filter(|m| !m.texte.is_empty())
        .collect())
}

/// Message clair pour un refus du service. La clé n'y figure jamais.
pub fn refus(service: &str, statut: u16, corps: &str) -> Erreur {
    let detail = serde_json::from_str::<Value>(corps)
        .ok()
        .and_then(|j| j["error"]["message"].as_str().or_else(|| j["error"].as_str()).map(str::to_string))
        .map(|m| m.chars().take(200).collect::<String>())
        .unwrap_or_default();
    let cause = match statut {
        401 | 403 => "la clé est refusée. Vérifiez-la dans Réglages".to_string(),
        413 => "la vidéo est trop longue pour être envoyée".to_string(),
        429 => "le quota est dépassé, réessayez plus tard ou changez d'offre".to_string(),
        500..=599 => "le service est indisponible pour le moment".to_string(),
        _ if !detail.is_empty() => detail,
        _ => format!("refus (code {statut})"),
    };
    Erreur::Message(format!("{service} : {cause}."))
}

pub fn transcrire(
    outils: &Outils,
    service: &Service,
    cle: &str,
    voix: &Path,
    langue: &str,
    dossier: &Path,
    suivi: &Suivi,
) -> Resultat<Vec<Mot>> {
    let fichier = dossier.join("voix_envoi.m4a");
    let (_, duree) = crate::son::infos_wav(voix)?;
    let mut args = arguments(["-i"]);
    args.push(voix.into());
    args.extend(arguments(["-ac", "1", "-ar", "16000", "-c:a", "aac", "-b:a", "48k"]));
    args.push(fichier.clone().into());
    lancer_ffmpeg(outils, None, &args, duree, &suivi.etape(0.0, 0.1))?;
    let octets = std::fs::read(&fichier).map_err(|_| Erreur::nouvelle("La voix n'a pas pu être préparée."))?;
    let _ = std::fs::remove_file(&fichier);
    if octets.len() as u64 > TAILLE_MAX {
        return Err(Erreur::Message(format!("{} : la vidéo est trop longue pour être envoyée (25 Mo au plus).", service.nom)));
    }
    let langue = if langue == "auto" { "" } else { langue };
    let mut champs = vec![
        ("model", service.modele),
        ("response_format", "verbose_json"),
        ("timestamp_granularities[]", "word"),
        ("temperature", "0"),
    ];
    if !langue.is_empty() {
        champs.push(("language", langue));
    }
    let (type_corps, corps) = multipart(&champs, ("voix.m4a", "audio/mp4", &octets));
    let mut requete = Requete::nouvelle("POST", service.url)
        .entete("authorization", format!("Bearer {cle}"))
        .entete("content-type", type_corps)
        .delai(Duration::from_secs(600));
    requete.corps = corps;
    suivi.verifier()?;
    let reponse = envoyer(&requete)?;
    suivi.verifier()?;
    if reponse.statut != 200 {
        return Err(refus(service.nom, reponse.statut, &reponse.corps));
    }
    suivi.avancer(1.0);
    lire_reponse(&reponse.corps)
}
