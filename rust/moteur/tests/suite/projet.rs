use crate::aide::{dossier, ffmpeg, modele_whisper, outils, voix_de_synthese};
use motivy_moteur::execution::Suivi;
use motivy_moteur::mcp;
use motivy_moteur::montage::{Ajouts, Format};
use motivy_moteur::outils_rapides;
use motivy_moteur::projet::{Atelier, Projet};
use motivy_moteur::style::Bibliotheque;
use motivy_moteur::transcription;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn atelier(nom: &str) -> Atelier {
    let d = dossier(nom);
    Atelier {
        outils: outils(),
        travail: d.join("projets"),
        styles: Bibliotheque::nouvelle(d.join("styles")),
        transcription: transcription::Reglages { modele: modele_whisper().unwrap_or_default(), ..Default::default() },
    }
}

/// Une vidéo de 4 secondes avec une voix de synthèse, ou None si les outils manquent.
fn video_parlee(d: &Path) -> Option<PathBuf> {
    modele_whisper()?;
    let voix = d.join("voix.wav");
    voix_de_synthese("Bonjour à tous. Aujourd'hui je vous présente une méthode simple pour gagner du temps.", &voix)?;
    let sortie = d.join("parle.mp4");
    let cmd = format!("-f lavfi -i testsrc2=s=640x360:r=30:d=12 -i {} -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -shortest", voix.display());
    ffmpeg(&cmd, &sortie);
    Some(sortie)
}

fn image_au(outils: &motivy_moteur::outils::Outils, video: &Path, t: f64, vers: &Path) -> Vec<u8> {
    let r = std::process::Command::new(&outils.ffmpeg)
        .args(["-v", "error", "-y", "-ss", &format!("{t}"), "-i"])
        .arg(video)
        .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24"])
        .arg(vers)
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    std::fs::read(vers).unwrap()
}

#[test]
fn changer_de_style_ne_relance_pas_la_transcription_et_change_bien_l_image() {
    let a = atelier("projet");
    let d = dossier("projet-media");
    let Some(video) = video_parlee(&d) else { return eprintln!("voix de synthese ou modele Whisper absent : essai ignore") };
    let suivi = Suivi::muet();
    let mut p = Projet::ouvrir(&a, &video, &suivi).unwrap();
    p.transcrire(&a, None, false, &suivi).unwrap();
    assert!(p.est_transcrit() && !p.mots().is_empty());
    assert_eq!(p.transcriptions_faites(), 1);

    p.choisir_style("dynamique", &a.styles).unwrap();
    let un = d.join("un.mp4");
    p.exporter(&a, &un, &suivi).unwrap();
    p.choisir_style("cinematique", &a.styles).unwrap();
    p.transcrire(&a, None, false, &suivi).unwrap();
    assert_eq!(p.transcriptions_faites(), 1, "la transcription n'est pas refaite");
    let deux = d.join("deux.mp4");
    p.exporter(&a, &deux, &suivi).unwrap();

    let o = outils();
    let (x, y) = (image_au(&o, &un, 1.5, &d.join("x.rgb")), image_au(&o, &deux, 1.5, &d.join("y.rgb")));
    let differents = x.iter().zip(&y).filter(|(a, b)| a != b).count();
    assert!(differents > 5000, "les deux styles donnent la meme image ({differents} octets differents)");

    // Rouvrir le projet retrouve la transcription et le style.
    let r = Projet::ouvrir(&a, &video, &suivi).unwrap();
    assert!(r.est_transcrit() && r.transcriptions_faites() == 1);
    assert_eq!(r.style(), "cinematique");
}

#[test]
fn un_style_inconnu_est_refuse_en_francais() {
    let a = atelier("projet-inconnu");
    let d = dossier("projet-inconnu-media");
    let v = d.join("mire.mp4");
    ffmpeg(crate::aide::MIRE, &v);
    let mut p = Projet::ouvrir(&a, &v, &Suivi::muet()).unwrap();
    let e = p.choisir_style("nexiste-pas", &a.styles).unwrap_err().to_string();
    assert!(e.contains("nexiste-pas") || e.to_lowercase().contains("style"), "{e}");
}

#[test]
fn les_outils_rapides_ecrivent_des_fichiers_controles() {
    let a = atelier("rapides");
    let d = dossier("rapides-media");
    let v = d.join("mire.mp4");
    ffmpeg(crate::aide::MIRE, &v);
    let suivi = Suivi::muet();
    let o = outils();

    let c = outils_rapides::recadrer(&a, &v, Format::CARRE, &d.join("carre.mp4"), &suivi).unwrap();
    assert_eq!((c.largeur, c.hauteur), (1080, 1080));
    assert!(c.images >= 55 && c.images <= 62, "{} images", c.images);

    let wav = d.join("voix.wav");
    outils_rapides::extraire_audio(&a, &v, &wav, &suivi).unwrap();
    assert!(std::fs::metadata(&wav).unwrap().len() > 10_000);

    let m4a = d.join("voix.m4a");
    outils_rapides::extraire_audio(&a, &v, &m4a, &suivi).unwrap();
    assert!(std::fs::metadata(&m4a).unwrap().len() > 1_000);

    let net = d.join("net.mp4");
    outils_rapides::ameliorer_son(&a, &v, &net, &suivi).unwrap();
    let r = std::process::Command::new(&o.ffprobe).args(["-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0"]).arg(&net).output().unwrap();
    let flux = String::from_utf8_lossy(&r.stdout).to_string();
    assert!(flux.contains("video") && flux.contains("audio"), "{flux}");

    // Un seul sens : aucun fichier provisoire ne reste a cote de la sortie.
    let restes: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".tmp")).collect();
    assert!(restes.is_empty(), "{restes:?}");
}

#[test]
fn un_outil_annule_ne_laisse_aucun_fichier() {
    let a = atelier("annule");
    let d = dossier("annule-media");
    let v = d.join("mire.mp4");
    ffmpeg(crate::aide::MIRE, &v);
    let suivi = Suivi::muet();
    suivi.arreter();
    let sortie = d.join("sortie.mp4");
    assert!(outils_rapides::recadrer(&a, &v, Format::VERTICAL, &sortie, &suivi).is_err());
    assert!(!sortie.exists());
}

fn appel(a: &Atelier, id: u64, methode: &str, params: Value) -> Value {
    mcp::repondre(a, None, &json!({"jsonrpc": "2.0", "id": id, "method": methode, "params": params})).expect("une reponse")
}

#[test]
fn le_serveur_mcp_repond_comme_un_serveur_mcp() {
    let a = atelier("mcp");
    let init = appel(&a, 1, "initialize", json!({}));
    assert_eq!(init["result"]["serverInfo"]["name"], "motivy");
    assert!(init["result"]["capabilities"]["tools"].is_object());

    let liste = appel(&a, 2, "tools/list", json!({}));
    let noms: Vec<&str> = liste["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(noms, ["lister_styles", "monter_video", "ecrire_sous_titres", "outil_rapide"]);
    assert!(liste["result"]["tools"].as_array().unwrap().iter().all(|t| t["inputSchema"]["type"] == "object" && !t["description"].as_str().unwrap().is_empty()));

    let styles = appel(&a, 3, "tools/call", json!({"name": "lister_styles", "arguments": {}}));
    assert_eq!(styles["result"]["isError"], false);
    assert!(styles["result"]["content"][0]["text"].as_str().unwrap().contains("dynamique"));

    // Une erreur est expliquee a l'assistant, elle ne plante pas le serveur.
    let manque = appel(&a, 4, "tools/call", json!({"name": "monter_video", "arguments": {"video": "/introuvable.mp4"}}));
    assert_eq!(manque["result"]["isError"], true);
    assert!(manque["result"]["content"][0]["text"].as_str().unwrap().contains("sortie"));
    let inconnu = appel(&a, 5, "tools/call", json!({"name": "rien", "arguments": {}}));
    assert_eq!(inconnu["result"]["isError"], true);
    assert_eq!(appel(&a, 6, "methode/inconnue", json!({}))["error"]["code"], -32601);

    // Une notification n'appelle aucune reponse.
    assert!(mcp::repondre(&a, None, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
}

#[test]
fn le_serveur_mcp_lit_et_ecrit_ligne_par_ligne() {
    let a = atelier("mcp-flux");
    let entree = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n\nn'importe quoi\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n";
    let mut sortie = Vec::new();
    mcp::servir(&a, None, entree.as_bytes(), &mut sortie).unwrap();
    let lignes: Vec<Value> = String::from_utf8(sortie).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lignes.len(), 3);
    assert_eq!(lignes[0]["id"], 1);
    assert_eq!(lignes[1]["error"]["code"], -32700);
    assert_eq!(lignes[2]["id"], 2);
}

#[test]
fn les_ajouts_par_defaut_sont_vides() {
    let a = Ajouts::default();
    assert!(a.titre.is_none() && a.appel_action.is_none() && a.accents.is_empty());
}

#[test]
fn une_video_muette_se_monte_sans_sous_titres() {
    let a = atelier("muette");
    let d = dossier("muette-media");
    let v = d.join("muette.mp4");
    ffmpeg("-f lavfi -i testsrc2=s=640x360:r=30:d=3 -c:v libx264 -preset ultrafast -pix_fmt yuv420p -an", &v);
    let suivi = Suivi::muet();
    let mut p = Projet::ouvrir(&a, &v, &suivi).unwrap();
    p.transcrire_si_possible(&a, None, &suivi).unwrap();
    assert!(!p.est_transcrit());
    let sortie = d.join("sortie.mp4");
    let c = p.exporter(&a, &sortie, &suivi).unwrap();
    assert_eq!((c.largeur, c.hauteur), (1080, 1920));
    assert!(c.images >= 80 && c.images <= 95, "{} images", c.images);
}
