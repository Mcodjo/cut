//! Serveur MCP : Motivy utilisable par un assistant IA (Claude, etc.) sur l'entrée et la sortie standard.
//!
//! Protocole JSON-RPC 2.0, un message par ligne. Un seul rendu à la fois, comme partout dans Motivy.

use crate::erreur::Erreur;
use crate::execution::Suivi;
use crate::montage::{Ajouts, Format};
use crate::outils_rapides;
use crate::projet::{Atelier, Projet};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;

const PROTOCOLE: &str = "2024-11-05";

fn outils_declares() -> Value {
    let chemin = |d: &str| json!({"type": "string", "description": d});
    json!([
        {
            "name": "lister_styles",
            "description": "Liste les styles de montage disponibles (identifiant, nom, description).",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "monter_video",
            "description": "Monte une vidéo : coupe les silences et les hésitations, ajoute les sous-titres du style, exporte un MP4 contrôlé. Transcrit la voix si besoin. Peut durer plusieurs minutes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "video": chemin("Chemin de la vidéo à monter"),
                    "sortie": chemin("Chemin du MP4 à écrire"),
                    "style": chemin("Identifiant du style (voir lister_styles), classique par défaut"),
                    "format": {"type": "string", "enum": ["vertical", "carre", "paysage"]},
                    "titre": chemin("Titre à afficher, seulement si le style en affiche un"),
                    "appel_action": chemin("Appel à l'action à afficher en fin de vidéo, seulement si le style en affiche un"),
                    "accents": {"type": "array", "items": {"type": "string"}, "description": "Mots à mettre en valeur dans les sous-titres"}
                },
                "required": ["video", "sortie"],
                "additionalProperties": false
            }
        },
        {
            "name": "ecrire_sous_titres",
            "description": "Transcrit la voix d'une vidéo et écrit les sous-titres (.srt, .vtt) ou le texte brut (.txt).",
            "inputSchema": {"type": "object", "properties": {"video": chemin("Chemin de la vidéo"), "sortie": chemin("Fichier .srt, .vtt ou .txt à écrire")}, "required": ["video", "sortie"], "additionalProperties": false}
        },
        {
            "name": "outil_rapide",
            "description": "Outil rapide : couper-silences, recadrer (avec format), ameliorer-son ou extraire-audio.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "outil": {"type": "string", "enum": ["couper-silences", "recadrer", "ameliorer-son", "extraire-audio"]},
                    "video": chemin("Chemin de la vidéo"),
                    "sortie": chemin("Fichier à écrire"),
                    "format": {"type": "string", "enum": ["vertical", "carre", "paysage"]}
                },
                "required": ["outil", "video", "sortie"],
                "additionalProperties": false
            }
        }
    ])
}

fn texte(v: &Value, cle: &str) -> Result<String, String> {
    v[cle].as_str().map(String::from).filter(|t| !t.trim().is_empty()).ok_or_else(|| format!("Le paramètre « {cle} » est obligatoire."))
}

/// Exécute un outil ; le texte rendu est montré à l'assistant, une erreur lui est expliquée en français.
fn appeler(atelier: &Atelier, cle_ia: Option<&str>, nom: &str, a: &Value) -> Result<String, String> {
    let suivi = Suivi::muet();
    let en_texte = |e: Erreur| e.to_string();
    match nom {
        "lister_styles" => {
            let liste: Vec<Value> = atelier.styles.lister().iter().map(|s| json!({"id": s.id, "nom": s.nom, "description": s.description})).collect();
            Ok(serde_json::to_string_pretty(&liste).unwrap_or_default())
        }
        "monter_video" => {
            let (video, sortie) = (PathBuf::from(texte(a, "video")?), PathBuf::from(texte(a, "sortie")?));
            let mut p = Projet::ouvrir(atelier, &video, &suivi).map_err(en_texte)?;
            if let Some(s) = a["style"].as_str() {
                p.choisir_style(s, &atelier.styles).map_err(en_texte)?;
            }
            if let Some(f) = a["format"].as_str() {
                p.choisir_format(Format::depuis_nom(f).map_err(en_texte)?).map_err(en_texte)?;
            }
            let ajouts = Ajouts {
                titre: a["titre"].as_str().map(String::from),
                appel_action: a["appel_action"].as_str().map(String::from),
                accents: a["accents"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(),
                musique: None,
            };
            p.definir_ajouts(ajouts).map_err(en_texte)?;
            p.transcrire_si_possible(atelier, cle_ia, &suivi).map_err(en_texte)?;
            let c = p.exporter(atelier, &sortie, &suivi).map_err(en_texte)?;
            Ok(format!("Vidéo écrite : {} ({} images, {}x{}, {:.1} s).", sortie.display(), c.images, c.largeur, c.hauteur, c.duree_image))
        }
        "ecrire_sous_titres" => {
            let (video, sortie) = (PathBuf::from(texte(a, "video")?), PathBuf::from(texte(a, "sortie")?));
            outils_rapides::ecrire_texte(atelier, &video, &sortie, cle_ia, &suivi).map_err(en_texte)?;
            Ok(format!("Texte écrit : {}.", sortie.display()))
        }
        "outil_rapide" => {
            let (video, sortie) = (PathBuf::from(texte(a, "video")?), PathBuf::from(texte(a, "sortie")?));
            match texte(a, "outil")?.as_str() {
                "couper-silences" => outils_rapides::couper_silences(atelier, &video, "classique", &sortie, &suivi).map(|_| ()),
                "recadrer" => {
                    let f = Format::depuis_nom(a["format"].as_str().unwrap_or("vertical")).map_err(en_texte)?;
                    outils_rapides::recadrer(atelier, &video, f, &sortie, &suivi).map(|_| ())
                }
                "ameliorer-son" => outils_rapides::ameliorer_son(atelier, &video, &sortie, &suivi),
                "extraire-audio" => outils_rapides::extraire_audio(atelier, &video, &sortie, &suivi),
                autre => return Err(format!("Outil inconnu : « {autre} ».")),
            }
            .map_err(en_texte)?;
            Ok(format!("Fichier écrit : {}.", sortie.display()))
        }
        autre => Err(format!("Outil inconnu : « {autre} ».")),
    }
}

/// Traite un message ; rien n'est rendu pour une notification.
pub fn repondre(atelier: &Atelier, cle_ia: Option<&str>, message: &Value) -> Option<Value> {
    let id = message.get("id").cloned()?;
    let ok = |r: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": r}));
    let erreur = |code: i64, m: &str| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": m}}));
    match message["method"].as_str().unwrap_or_default() {
        "initialize" => ok(json!({
            "protocolVersion": PROTOCOLE,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "motivy", "version": env!("CARGO_PKG_VERSION")}
        })),
        "ping" => ok(json!({})),
        "tools/list" => ok(json!({"tools": outils_declares()})),
        "tools/call" => {
            let p = &message["params"];
            let nom = p["name"].as_str().unwrap_or_default();
            let (texte, echec) = match appeler(atelier, cle_ia, nom, &p["arguments"]) {
                Ok(t) => (t, false),
                Err(e) => (e, true),
            };
            ok(json!({"content": [{"type": "text", "text": texte}], "isError": echec}))
        }
        m => erreur(-32601, &format!("Méthode inconnue : {m}")),
    }
}

/// Boucle du serveur : lit une ligne, répond une ligne, jusqu'à la fin de l'entrée.
pub fn servir(atelier: &Atelier, cle_ia: Option<&str>, entree: impl BufRead, mut sortie: impl Write) -> std::io::Result<()> {
    for ligne in entree.lines() {
        let ligne = ligne?;
        if ligne.trim().is_empty() {
            continue;
        }
        let reponse = match serde_json::from_str::<Value>(&ligne) {
            Ok(m) => repondre(atelier, cle_ia, &m),
            Err(_) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Message illisible"}})),
        };
        if let Some(r) = reponse {
            writeln!(sortie, "{r}")?;
            sortie.flush()?;
        }
    }
    Ok(())
}
