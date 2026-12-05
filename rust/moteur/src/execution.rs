//! Lancement de FFmpeg avec avancement, arrêt à la demande et messages d'erreur en français.

use crate::erreur::{Contexte, Erreur, Resultat};
use crate::outils::{commande, Outils};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Avancement (de 0 à 1) et demande d'arrêt, partagés entre l'écran et le moteur.
#[derive(Clone)]
pub struct Suivi {
    rappel: Arc<dyn Fn(f64) + Send + Sync>,
    arret: Arc<AtomicBool>,
    dernier: Arc<Mutex<f64>>,
    debut: f64,
    fin: f64,
}

impl Suivi {
    pub fn nouveau(rappel: impl Fn(f64) + Send + Sync + 'static) -> Suivi {
        Suivi { rappel: Arc::new(rappel), arret: Default::default(), dernier: Default::default(), debut: 0.0, fin: 1.0 }
    }

    pub fn muet() -> Suivi {
        Suivi::nouveau(|_| {})
    }

    pub fn arreter(&self) {
        self.arret.store(true, Ordering::SeqCst);
    }

    pub fn arrete(&self) -> bool {
        self.arret.load(Ordering::SeqCst)
    }

    /// `Err(Annule)` si l'utilisateur a demandé l'arrêt.
    pub fn verifier(&self) -> Resultat<()> {
        if self.arrete() {
            Err(Erreur::Annule)
        } else {
            Ok(())
        }
    }

    /// Signale l'avancement de cette étape. Les valeurs ne redescendent jamais.
    pub fn avancer(&self, part: f64) {
        let global = self.debut + (self.fin - self.debut) * part.clamp(0.0, 1.0);
        let mut dernier = self.dernier.lock().unwrap_or_else(|e| e.into_inner());
        if global > *dernier {
            *dernier = global;
            (self.rappel)(global);
        }
    }

    /// Une étape qui occupe la part `[debut, fin]` de cette étape.
    pub fn etape(&self, debut: f64, fin: f64) -> Suivi {
        let largeur = self.fin - self.debut;
        Suivi { debut: self.debut + largeur * debut, fin: self.debut + largeur * fin, ..self.clone() }
    }
}

const JOURNAL_MAX: usize = 64 * 1024;

/// Ce que FFmpeg a écrit sur sa sortie d'erreur, en gardant la fin quand c'est long.
fn lire_journal(flux: impl Read) -> String {
    let mut lu = Vec::new();
    let mut lecteur = BufReader::new(flux);
    let mut bloc = [0u8; 8192];
    while let Ok(n) = lecteur.read(&mut bloc) {
        if n == 0 {
            break;
        }
        lu.extend_from_slice(&bloc[..n]);
        if lu.len() > 2 * JOURNAL_MAX {
            lu.drain(..lu.len() - JOURNAL_MAX);
        }
    }
    String::from_utf8_lossy(&lu).into_owned()
}

/// Traduit le journal d'un FFmpeg en échec en une phrase compréhensible.
pub fn expliquer(journal: &str) -> Erreur {
    let bas = journal.to_lowercase();
    let cause = if bas.contains("no such file or directory") {
        "fichier introuvable".to_string()
    } else if ["invalid data found", "moov atom not found", "could not find codec parameters", "error opening input"]
        .iter()
        .any(|m| bas.contains(m))
    {
        "fichier illisible ou abîmé".to_string()
    } else if bas.contains("permission denied") {
        "accès refusé".to_string()
    } else if bas.contains("no space left") {
        "disque plein".to_string()
    } else if bas.contains("cannot allocate memory") || bas.contains("out of memory") {
        "mémoire insuffisante, fermez d'autres programmes".to_string()
    } else if ["no such filter", "unknown encoder", "unrecognized option", "encoder not found", "filter not found"]
        .iter()
        .any(|m| bas.contains(m))
    {
        "ce FFmpeg est trop ancien ou incomplet (FFmpeg 9 conseillé)".to_string()
    } else {
        let derniere = journal.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("erreur inconnue");
        derniere.chars().take(240).collect()
    };
    Erreur::Message(format!("FFmpeg a échoué : {cause}."))
}

/// Sous Windows, FFmpeg plante parfois au hasard (violation d'accès) : on retente deux fois.
fn plantage_aleatoire(code: Option<i32>) -> bool {
    matches!(code, Some(-1073741819) | Some(-1073741571))
}

/// Lance FFmpeg et renvoie son journal. `duree` (secondes de sortie) sert à calculer l'avancement.
/// `dossier` devient le dossier courant de FFmpeg : les filtres y trouvent leurs fichiers par un nom simple.
pub fn lancer_ffmpeg<S: AsRef<OsStr>>(
    outils: &Outils,
    dossier: Option<&Path>,
    args: &[S],
    duree: f64,
    suivi: &Suivi,
) -> Resultat<String> {
    let mut essai = 0;
    loop {
        match lancer_une_fois(outils, dossier, args, duree, suivi) {
            Err((code, _)) if plantage_aleatoire(code) && essai < 2 => essai += 1,
            Err((_, e)) => return Err(e),
            Ok(journal) => return Ok(journal),
        }
    }
}

fn lancer_une_fois<S: AsRef<OsStr>>(
    outils: &Outils,
    dossier: Option<&Path>,
    args: &[S],
    duree: f64,
    suivi: &Suivi,
) -> Result<String, (Option<i32>, Erreur)> {
    suivi.verifier().map_err(|e| (None, e))?;
    let mut cmd = commande(&outils.ffmpeg);
    cmd.args(["-hide_banner", "-nostdin", "-y", "-nostats", "-progress", "pipe:1", "-v", "error"]);
    cmd.args(args.iter().map(AsRef::as_ref));
    if let Some(d) = dossier {
        cmd.current_dir(d);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut enfant = cmd
        .spawn()
        .map_err(|e| (None, Erreur::Message(format!("FFmpeg n'a pas pu démarrer : {e}"))))?;
    let journal = enfant.stderr.take().map(|f| std::thread::spawn(move || lire_journal(f)));
    let sortie = enfant.stdout.take();
    let etape = suivi.clone();
    let lecteur = std::thread::spawn(move || {
        for ligne in sortie.into_iter().flat_map(|s| BufReader::new(s).lines().map_while(Result::ok)) {
            if let Some(us) = ligne.strip_prefix("out_time_us=").and_then(|v| v.trim().parse::<f64>().ok()) {
                if duree > 0.0 {
                    etape.avancer(us / 1e6 / duree);
                }
            }
        }
    });
    let statut = loop {
        if suivi.arrete() {
            let _ = enfant.kill();
            let _ = enfant.wait();
            let _ = lecteur.join();
            return Err((None, Erreur::Annule));
        }
        match enfant.try_wait() {
            Ok(Some(statut)) => break statut,
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => return Err((None, Erreur::Message(format!("FFmpeg ne répond plus : {e}")))),
        }
    };
    let _ = lecteur.join();
    let journal = journal.and_then(|j| j.join().ok()).unwrap_or_default();
    if !statut.success() {
        return Err((statut.code(), expliquer(&journal)));
    }
    suivi.avancer(1.0);
    Ok(journal)
}

/// Fichier provisoire voisin de `sortie`, avec la même extension (FFmpeg en déduit le format).
pub fn provisoire(sortie: &Path) -> PathBuf {
    let nom = sortie.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "sortie".into());
    let suite = sortie.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    sortie.with_file_name(format!("{nom}.en-cours{suite}"))
}

/// Écrit `sortie` par un fichier provisoire : en cas d'arrêt ou d'échec, rien n'est laissé à moitié
/// et l'ancien fichier reste intact.
pub fn vers_fichier<T>(sortie: &Path, faire: impl FnOnce(&Path) -> Resultat<T>) -> Resultat<T> {
    if let Some(dossier) = sortie.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dossier).contexte("Création du dossier de sortie")?;
    }
    let temporaire = provisoire(sortie);
    let _ = std::fs::remove_file(&temporaire);
    let resultat = faire(&temporaire).and_then(|v| {
        if std::fs::metadata(&temporaire).map(|m| m.len()).unwrap_or(0) == 0 {
            return Err(Erreur::nouvelle("Le fichier produit est vide : rien n'a été enregistré."));
        }
        std::fs::rename(&temporaire, sortie).contexte("Enregistrement du résultat")?;
        Ok(v)
    });
    if resultat.is_err() {
        let _ = std::fs::remove_file(&temporaire);
    }
    resultat
}

/// Échappe une valeur d'option placée dans un graphe de filtres FFmpeg (deux niveaux d'échappement).
pub fn echapper_filtre(valeur: &str) -> String {
    let echapper = |s: &str, speciaux: &[char]| {
        s.chars().fold(String::new(), |mut r, c| {
            if speciaux.contains(&c) {
                r.push('\\');
            }
            r.push(c);
            r
        })
    };
    // Sous Windows, FFmpeg accepte « / » dans les chemins, ce qui évite un niveau de barres obliques inverses.
    let valeur = if cfg!(windows) { valeur.replace('\\', "/") } else { valeur.to_string() };
    let option = echapper(&valeur, &['\\', '\'', ':']);
    echapper(&option, &['\\', '\'', '[', ']', ',', ';'])
}
