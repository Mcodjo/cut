//! Motivy en ligne de commande : le même moteur que l'application, pour les scripts et les assistants IA.

use motivy_moteur::execution::Suivi;
use motivy_moteur::ia::{assistant, catalogue, Client, Reglages as ReglagesIa};
use motivy_moteur::montage::{Ajouts, Format};
use motivy_moteur::outils::Outils;
use motivy_moteur::outils_rapides::{self, OUTILS};
use motivy_moteur::projet::{Atelier, Projet};
use motivy_moteur::style::Bibliotheque;
use motivy_moteur::transcription::{self, Moteur};
use motivy_moteur::{mcp, Erreur, Resultat};
use std::path::{Path, PathBuf};

const AIDE: &str = "Motivy en ligne de commande

Usage : motivy-cli <commande> [options]

Commandes :
  styles                      Liste les styles de montage
  monter <video> -o <sortie.mp4> [--style ID] [--format vertical|carre|paysage]
         [--titre TEXTE] [--appel TEXTE] [--ia FOURNISSEUR [--modele NOM]]
                              Monte la vidéo : silences, sous-titres, export contrôlé
  apercu <video> -o <sortie.mp4> [--style ID] [--secondes N]
                              Court aperçu léger du début du montage
  sous-titres <video> -o <fichier.srt|.vtt|.txt>
                              Écrit les sous-titres ou le texte
  outil <nom> <video> -o <sortie> [--format F]
                              Outil rapide : couper-silences, recadrer, ameliorer-son, extraire-audio
  fournisseurs                Liste les fournisseurs d'IA reconnus
  modeles <fournisseur>       Liste les modèles d'un fournisseur (clé dans MOTIVY_CLE_IA)
  mcp                         Serveur MCP sur l'entrée et la sortie standard
  aide                        Affiche ce texte

Environnement :
  MOTIVY_DOSSIER   dossier de travail (défaut : dossier de données de l'utilisateur)
  MOTIVY_STYLES    dossier des styles personnels
  MOTIVY_MODELE    modèle Whisper (ggml) pour la transcription sans internet
  MOTIVY_FFMPEG    dossier de FFmpeg et FFprobe
  MOTIVY_CLE_IA    clé du fournisseur d'IA choisi (jamais dans la ligne de commande)
";

fn dossier_donnees() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("Motivy")
}

fn atelier() -> Resultat<Atelier> {
    let donnees = dossier_donnees();
    let chez = |nom: &str, defaut: PathBuf| std::env::var_os(nom).map(PathBuf::from).unwrap_or(defaut);
    let mut dossiers: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("MOTIVY_FFMPEG") {
        dossiers.push(d.into());
    }
    if let Some(exe) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("outils"))) {
        dossiers.push(exe);
    }
    let modele = std::env::var_os("MOTIVY_MODELE").map(PathBuf::from).unwrap_or_else(|| donnees.join("modeles").join("ggml-small.bin"));
    Ok(Atelier {
        outils: Outils::trouver(&dossiers)?,
        travail: chez("MOTIVY_DOSSIER", donnees.join("projets")),
        styles: Bibliotheque::nouvelle(chez("MOTIVY_STYLES", donnees.join("styles"))),
        transcription: transcription::Reglages { moteur: Moteur::Locale, modele, langue: "fr".into() },
    })
}

/// Valeur d'une option, par exemple `--style classique` ou `-o sortie.mp4`.
fn option(args: &[String], noms: &[&str]) -> Option<String> {
    args.iter().position(|a| noms.contains(&a.as_str())).and_then(|i| args.get(i + 1)).cloned()
}

fn positionnel(args: &[String], rang: usize) -> Option<&str> {
    let mut vus = 0;
    let mut i = 0;
    while i < args.len() {
        if args[i].starts_with('-') {
            i += 2;
            continue;
        }
        if vus == rang {
            return Some(&args[i]);
        }
        vus += 1;
        i += 1;
    }
    None
}

fn requis(valeur: Option<impl Into<String>>, nom: &str) -> Resultat<String> {
    valeur.map(Into::into).ok_or_else(|| Erreur::Message(format!("Il manque {nom}. Voir : motivy-cli aide")))
}

fn suivi_affiche() -> Suivi {
    let dernier = std::sync::atomic::AtomicI64::new(-1);
    Suivi::nouveau(move |p| {
        let pour_cent = (p * 100.0) as i64;
        if dernier.swap(pour_cent, std::sync::atomic::Ordering::Relaxed) != pour_cent {
            eprint!("\r{pour_cent:>3} %");
        }
    })
}

fn client_ia(args: &[String]) -> Resultat<Option<Client>> {
    let Some(fournisseur) = option(args, &["--ia"]) else { return Ok(None) };
    let cle = std::env::var("MOTIVY_CLE_IA").ok();
    let r = ReglagesIa { fournisseur, modele: option(args, &["--modele"]).unwrap_or_default(), adresse: std::env::var("MOTIVY_ADRESSE_IA").unwrap_or_default() };
    Client::nouveau(&r, cle.as_deref()).map(Some)
}

fn lancer(args: &[String]) -> Resultat<()> {
    let commande = args.first().map(String::as_str).unwrap_or("aide");
    let reste = &args[args.len().min(1)..];
    match commande {
        "aide" | "--help" | "-h" => print!("{AIDE}"),
        "fournisseurs" => {
            for f in catalogue() {
                println!("{:<13} {}{}", f.id, f.nom, if f.cle_requise { "" } else { " (sans clé)" });
            }
        }
        "modeles" => {
            let id = requis(positionnel(reste, 0), "le fournisseur")?;
            let r = ReglagesIa { fournisseur: id, modele: String::new(), adresse: std::env::var("MOTIVY_ADRESSE_IA").unwrap_or_default() };
            let c = Client::nouveau(&r, std::env::var("MOTIVY_CLE_IA").ok().as_deref())?;
            c.modeles()?.iter().for_each(|m| println!("{m}"));
        }
        "styles" => {
            for s in atelier()?.styles.lister() {
                println!("{:<14} {} : {}", s.id, s.nom, s.description);
            }
        }
        "mcp" => {
            let a = atelier()?;
            let cle = std::env::var("MOTIVY_CLE_IA").ok();
            mcp::servir(&a, cle.as_deref(), std::io::stdin().lock(), std::io::stdout().lock()).map_err(|e| Erreur::Message(e.to_string()))?;
        }
        "monter" | "apercu" => {
            let a = atelier()?;
            let video = requis(positionnel(reste, 0), "la vidéo")?;
            let sortie = PathBuf::from(requis(option(reste, &["-o", "--sortie"]), "la sortie (-o)")?);
            let suivi = suivi_affiche();
            let mut p = Projet::ouvrir(&a, Path::new(&video), &suivi.etape(0.0, 0.15))?;
            if let Some(s) = option(reste, &["--style"]) {
                p.choisir_style(&s, &a.styles)?;
            }
            if let Some(f) = option(reste, &["--format"]) {
                p.choisir_format(Format::depuis_nom(&f)?)?;
            }
            let ia = client_ia(reste)?;
            p.transcrire_si_possible(&a, std::env::var("MOTIVY_CLE_IA").ok().as_deref(), &suivi.etape(0.15, 0.5))?;
            let mut ajouts = Ajouts { titre: option(reste, &["--titre"]), appel_action: option(reste, &["--appel"]), ..Ajouts::default() };
            if let Some(c) = ia.as_ref().filter(|_| p.est_transcrit()) {
                p.corriger_par_ia(c, &suivi)?;
                let styles: Vec<(String, String)> = a.styles.lister().into_iter().map(|s| (s.id, s.nom)).collect();
                let prop = assistant::proposer(c, p.mots(), &styles, &suivi)?;
                ajouts.titre = ajouts.titre.or(prop.titre);
                ajouts.appel_action = ajouts.appel_action.or(prop.appel_action);
                ajouts.accents = prop.accents;
            }
            p.definir_ajouts(ajouts)?;
            if commande == "apercu" {
                let secondes = option(reste, &["--secondes"]).and_then(|s| s.parse().ok()).unwrap_or(8.0);
                let fichier = p.apercu(&a, secondes, &suivi.etape(0.5, 1.0))?;
                std::fs::copy(&fichier, &sortie).map_err(|e| Erreur::Message(format!("Copie de l'aperçu : {e}")))?;
                eprintln!();
                println!("Aperçu écrit : {}", sortie.display());
            } else {
                let c = p.exporter(&a, &sortie, &suivi.etape(0.5, 1.0))?;
                eprintln!();
                println!("Vidéo écrite : {} ({} images, {}x{}, {:.1} s)", sortie.display(), c.images, c.largeur, c.hauteur, c.duree_image);
            }
        }
        "sous-titres" => {
            let video = requis(positionnel(reste, 0), "la vidéo")?;
            let sortie = PathBuf::from(requis(option(reste, &["-o", "--sortie"]), "la sortie (-o)")?);
            let cle = std::env::var("MOTIVY_CLE_IA").ok();
            outils_rapides::ecrire_texte(&atelier()?, Path::new(&video), &sortie, cle.as_deref(), &suivi_affiche())?;
            eprintln!();
            println!("Texte écrit : {}", sortie.display());
        }
        "outil" => {
            let a = atelier()?;
            let nom = requis(positionnel(reste, 0), "le nom de l'outil")?;
            let video = PathBuf::from(requis(positionnel(reste, 1), "la vidéo")?);
            let sortie = PathBuf::from(requis(option(reste, &["-o", "--sortie"]), "la sortie (-o)")?);
            let suivi = suivi_affiche();
            match nom.as_str() {
                "couper-silences" => outils_rapides::couper_silences(&a, &video, &option(reste, &["--style"]).unwrap_or("classique".into()), &sortie, &suivi).map(|_| ())?,
                "recadrer" => {
                    let f = Format::depuis_nom(&option(reste, &["--format"]).unwrap_or("vertical".into()))?;
                    outils_rapides::recadrer(&a, &video, f, &sortie, &suivi).map(|_| ())?
                }
                "ameliorer-son" => outils_rapides::ameliorer_son(&a, &video, &sortie, &suivi)?,
                "extraire-audio" => outils_rapides::extraire_audio(&a, &video, &sortie, &suivi)?,
                autre => {
                    let noms: Vec<&str> = OUTILS.iter().map(|(n, _)| *n).collect();
                    return Err(Erreur::Message(format!("Outil inconnu : « {autre} ». Choix : {}.", noms.join(", "))));
                }
            }
            eprintln!();
            println!("Fichier écrit : {}", sortie.display());
        }
        autre => return Err(Erreur::Message(format!("Commande inconnue : « {autre} ». Voir : motivy-cli aide"))),
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = lancer(&args) {
        eprintln!("\nErreur : {e}");
        std::process::exit(if matches!(e, Erreur::Annule) { 130 } else { 1 });
    }
}
