//! Outils rapides : une action, un fichier en sortie, sans passer par un style complet.

use crate::analyse::analyser;
use crate::decoupe::Retouches;
use crate::erreur::{Erreur, Resultat};
use crate::execution::{lancer_ffmpeg, vers_fichier, Suivi};
use crate::media::{self, arguments};
use crate::montage::{composer, Ajouts, Demande, Format, Marque, Montage, Plan};
use crate::projet::Atelier;
use crate::rendu::{Controle, MoteurRendu, RenduFfmpeg};
use crate::style::{Etalonnage, Habillage, Mouvement, Sonorisation, Style, TypeTransition};
use std::path::{Path, PathBuf};

/// Les outils proposés dans l'application, avec leur nom et ce qu'ils font.
pub const OUTILS: [(&str, &str); 5] = [
    ("couper-silences", "Couper les silences et les hésitations, sans sous-titres ni effets."),
    ("recadrer", "Mettre la vidéo au format vertical, carré ou paysage, sans rien couper."),
    ("ameliorer-son", "Nettoyer la voix et régler le volume, l'image reste intacte."),
    ("extraire-audio", "Garder uniquement le son, en WAV ou M4A."),
    ("sous-titres", "Écrire le texte de la vidéo : sous-titres SRT ou VTT, ou texte brut."),
];

fn dossier_outil(atelier: &Atelier, nom: &str) -> PathBuf {
    atelier.travail.join("outils-rapides").join(nom)
}

/// Format le plus proche de la forme de la vidéo, pour ne pas la déformer.
fn format_proche(largeur: u32, hauteur: u32) -> Format {
    let r = largeur as f64 / hauteur.max(1) as f64;
    if r > 1.3 {
        Format::PAYSAGE
    } else if r < 0.8 {
        Format::VERTICAL
    } else {
        Format::CARRE
    }
}

/// Un style neutre : ni zoom, ni habillage, ni effets. Seul le rythme vient du style choisi.
fn style_nu(rythme_de: &Style) -> Style {
    let mut s = rythme_de.clone();
    s.cadrage.zoom = [1.0, 1.0];
    s.cadrage.mouvement = Mouvement::Fixe;
    s.transitions.genre = TypeTransition::Aucune;
    s.transitions.frequence = 0.0;
    s.habillage = Habillage::default();
    s.son = Sonorisation { musique: false, ..Sonorisation::default() };
    s.image.etalonnage = Etalonnage::Aucun;
    s.image.bandes = false;
    s
}

fn composer_nu(atelier: &Atelier, source: &Path, dossier: &Path, style: &Style, format: Option<Format>, suivi: &Suivi) -> Resultat<Montage> {
    let mut a = analyser(&atelier.outils, source, dossier, &suivi.etape(0.0, 0.3))?;
    // Sans texte, la découpe se fait sur les silences mesurés seuls et aucun sous-titre n'est dessiné.
    a.mots.clear();
    let format = format.unwrap_or_else(|| format_proche(a.infos.largeur, a.infos.hauteur));
    Ok(composer(&Demande {
        source,
        voix: Some(&dossier.join(crate::analyse::VOIX)).filter(|v| v.is_file()).map(|v| v.as_path()),
        analyse: &a,
        style,
        retouches: &Retouches::default(),
        format,
        marque: &Marque::default(),
        ajouts: &Ajouts::default(),
    }))
}

fn rendre(atelier: &Atelier, dossier: &Path, m: &Montage, sortie: &Path, suivi: &Suivi) -> Resultat<Controle> {
    RenduFfmpeg::nouveau(atelier.outils.clone(), dossier.join("rendu")).rendre(m, sortie, &suivi.etape(0.3, 1.0))
}

pub fn couper_silences(atelier: &Atelier, source: &Path, style: &str, sortie: &Path, suivi: &Suivi) -> Resultat<Controle> {
    let dossier = dossier_outil(atelier, "couper-silences");
    let style = style_nu(&atelier.styles.lire(style)?);
    let m = composer_nu(atelier, source, &dossier, &style, None, suivi)?;
    rendre(atelier, &dossier, &m, sortie, suivi)
}

pub fn recadrer(atelier: &Atelier, source: &Path, format: Format, sortie: &Path, suivi: &Suivi) -> Resultat<Controle> {
    let dossier = dossier_outil(atelier, "recadrer");
    let style = style_nu(&atelier.styles.lire("epure")?);
    let mut m = composer_nu(atelier, source, &dossier, &style, Some(format), suivi)?;
    // Rien n'est coupé : un seul plan couvre toute la vidéo.
    let images = (media::sonder(&atelier.outils, source)?.duree * m.images_par_seconde as f64).floor() as u64;
    m.plans = vec![Plan { source_debut: 0, source_fin: images, debut: 0, images, zoom: [1.0, 1.0], fin_phrase: true }];
    m.images = images;
    m.vitesse = 1.0;
    rendre(atelier, &dossier, &m, sortie, suivi)
}

pub fn ameliorer_son(atelier: &Atelier, source: &Path, sortie: &Path, suivi: &Suivi) -> Resultat<()> {
    let infos = media::sonder(&atelier.outils, source)?;
    if !infos.a_son {
        return Err(Erreur::Message(format!("« {} » n'a pas de son à améliorer.", media::nom(source))));
    }
    vers_fichier(sortie, |p| {
        let mut args = arguments(["-i"]);
        args.push(source.into());
        args.extend(arguments([
            "-map", "0:v?", "-map", "0:a:0", "-c:v", "copy",
            "-af", "highpass=f=70,afftdn=nr=12:nf=-45:tn=1,acompressor=threshold=-18dB:ratio=3:attack=5:release=150,loudnorm=I=-14:TP=-1.5:LRA=11",
            "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-f", "mp4", "-movflags", "+faststart",
        ]));
        args.push(p.into());
        lancer_ffmpeg(&atelier.outils, None, &args, infos.duree, suivi).map(|_| ())
    })
}

pub fn extraire_audio(atelier: &Atelier, source: &Path, sortie: &Path, suivi: &Suivi) -> Resultat<()> {
    let infos = media::sonder(&atelier.outils, source)?;
    if !infos.a_son {
        return Err(Erreur::Message(format!("« {} » n'a pas de son.", media::nom(source))));
    }
    let wav = sortie.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav"));
    vers_fichier(sortie, |p| {
        let mut args = arguments(["-i"]);
        args.push(source.into());
        args.extend(arguments(["-map", "0:a:0", "-vn"]));
        args.extend(arguments(if wav { ["-c:a", "pcm_s16le", "-f", "wav"] } else { ["-c:a", "aac", "-f", "ipod"] }));
        args.push(p.into());
        lancer_ffmpeg(&atelier.outils, None, &args, infos.duree, suivi).map(|_| ())
    })
}

/// Écrit le texte de la vidéo : `.srt`, `.vtt` ou `.txt` selon l'extension demandée.
pub fn ecrire_texte(atelier: &Atelier, source: &Path, sortie: &Path, cle: Option<&str>, suivi: &Suivi) -> Resultat<()> {
    let mut projet = crate::projet::Projet::ouvrir(atelier, source, &suivi.etape(0.0, 0.2))?;
    projet.transcrire(atelier, cle, false, &suivi.etape(0.2, 1.0))?;
    let extension = sortie.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match extension.as_str() {
        "txt" => vers_fichier(sortie, |p| std::fs::write(p, projet.texte() + "\n").map_err(|e| Erreur::Message(format!("Écriture du texte : {e}")))),
        "srt" | "vtt" => projet.sous_titres(atelier, &extension, sortie),
        _ => Err(Erreur::nouvelle("Choisissez un fichier .srt, .vtt ou .txt.")),
    }
}
