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

/// Une requête reçue par le faux serveur.
#[derive(Clone, Debug)]
pub struct Recue {
    pub methode: String,
    pub chemin: String,
    pub entetes: Vec<(String, String)>,
    pub corps: Vec<u8>,
}

impl Recue {
    pub fn entete(&self, nom: &str) -> Option<&str> {
        self.entetes.iter().find(|(n, _)| n.eq_ignore_ascii_case(nom)).map(|(_, v)| v.as_str())
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.corps).unwrap_or(serde_json::Value::Null)
    }
}

/// Faux serveur HTTP local : répond dans l'ordre les réponses données (la dernière se répète)
/// et garde chaque requête pour les vérifications.
pub struct FauxServeur {
    pub adresse: String,
    pub recues: std::sync::Arc<std::sync::Mutex<Vec<Recue>>>,
}

pub fn faux_serveur(reponses: Vec<(u16, &str)>) -> FauxServeur {
    use std::io::{BufRead, BufReader, Read, Write};
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let adresse = format!("http://{}", ecoute.local_addr().unwrap());
    let recues = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let journal = recues.clone();
    let reponses: Vec<(u16, String)> = reponses.into_iter().map(|(c, t)| (c, t.to_string())).collect();
    std::thread::spawn(move || {
        for (rang, flux) in ecoute.incoming().enumerate() {
            let Ok(mut flux) = flux else { continue };
            let mut lecteur = BufReader::new(flux.try_clone().unwrap());
            let mut premiere = String::new();
            lecteur.read_line(&mut premiere).unwrap();
            let mut morceaux = premiere.split_whitespace();
            let (methode, chemin) = (morceaux.next().unwrap_or("").to_string(), morceaux.next().unwrap_or("").to_string());
            let mut entetes = Vec::new();
            loop {
                let mut l = String::new();
                lecteur.read_line(&mut l).unwrap();
                let l = l.trim_end();
                if l.is_empty() {
                    break;
                }
                if let Some((n, v)) = l.split_once(':') {
                    entetes.push((n.trim().to_lowercase(), v.trim().to_string()));
                }
            }
            let taille = entetes.iter().find(|(n, _)| n == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
            let mut corps = vec![0u8; taille];
            lecteur.read_exact(&mut corps).unwrap();
            journal.lock().unwrap().push(Recue { methode, chemin, entetes, corps });
            let (code, texte) = reponses[rang.min(reponses.len() - 1)].clone();
            let reponse = format!(
                "HTTP/1.1 {code} Reponse\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{texte}",
                texte.len()
            );
            let _ = flux.write_all(reponse.as_bytes());
        }
    });
    FauxServeur { adresse, recues }
}

/// Modèle Whisper pour les essais de transcription locale : MOTIVY_MODELE, sinon un emplacement courant.
pub fn modele_whisper() -> Option<PathBuf> {
    std::env::var_os("MOTIVY_MODELE")
        .map(PathBuf::from)
        .into_iter()
        .chain(["/opt/modeles/ggml-base.bin", "C:/motivy/modeles/ggml-base.bin"].map(PathBuf::from))
        .find(|p| p.is_file())
}

/// Voix française de synthèse (espeak-ng, voix MBROLA) : None si l'outil manque sur ce PC.
pub fn voix_de_synthese(texte: &str, vers: &std::path::Path) -> Option<()> {
    let ok = Command::new("espeak-ng").args(["-v", "mb-fr1", "-s", "150", "-w"]).arg(vers).arg(texte).output().ok()?;
    ok.status.success().then_some(())
}
