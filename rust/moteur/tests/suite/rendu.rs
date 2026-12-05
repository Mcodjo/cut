use crate::aide::{dossier, ffmpeg, outils, style};
use motivy_moteur::analyse::{analyser, Analyse};
use motivy_moteur::decoupe::Retouches;
use motivy_moteur::erreur::Erreur;
use motivy_moteur::execution::Suivi;
use motivy_moteur::media::sonder;
use motivy_moteur::montage::{composer, Ajouts, Demande, Format, Marque, Montage};
use motivy_moteur::rendu::{Controle, MoteurRendu, Qualite, RenduFfmpeg};
use std::path::{Path, PathBuf};

/// Vidéo de 6 s : mire en couleurs et voix de 1,4 s toutes les 2 s.
fn video(d: &Path, nom: &str, en_plus: &str) -> PathBuf {
    let f = d.join(nom);
    let args = format!(
        "-f lavfi -i testsrc2=s=320x180:r=30:d=6 -f lavfi -i aevalsrc=sin(2*PI*300*t)*0.5*lt(mod(t\\,2)\\,1.4):s=48000:d=6 {en_plus} -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -shortest"
    );
    ffmpeg(&args, &f);
    f
}

fn monter(source: &Path, travail: &Path, id: &str, format: Format) -> (Analyse, Montage) {
    let a = analyser(&outils(), source, travail, &Suivi::muet()).unwrap();
    let s = style(id);
    let m = composer(&Demande {
        source,
        voix: None,
        analyse: &a,
        style: &s,
        retouches: &Retouches::default(),
        format,
        marque: &Marque::default(),
        ajouts: &Ajouts::default(),
    });
    (a, m)
}

fn rendre(m: &Montage, travail: &Path, sortie: &Path) -> Controle {
    let mut r = RenduFfmpeg::nouveau(outils(), travail);
    r.qualite = Qualite::Apercu;
    r.rendre(m, sortie, &Suivi::muet()).unwrap()
}

fn verifier(c: &Controle, m: &Montage, format: Format) {
    assert_eq!((c.largeur, c.hauteur), if m.format == format { (format.largeur / 2, format.hauteur / 2) } else { (0, 0) });
    assert_eq!(c.images, m.images);
    assert!((c.duree_image - c.duree_son).abs() <= 1.0 / 30.0 + 1e-3, "{c:?}");
    assert!((c.duree_image - m.duree()).abs() <= 1.0 / 30.0 + 1e-3, "{c:?} pour {}", m.duree());
}

#[test]
fn un_montage_normal_a_image_et_son_calees() {
    let d = dossier("rendu-normal");
    let (_, m) = monter(&video(&d, "a.mp4", ""), &d.join("t"), "dynamique", Format::VERTICAL);
    assert!(m.images > 30 && m.images < 180, "{}", m.images);
    let sortie = d.join("sortie.mp4");
    let c = rendre(&m, &d.join("t"), &sortie);
    verifier(&c, &m, Format::VERTICAL);
    assert!(sortie.is_file() && !d.join("sortie.en-cours.mp4").exists());
}

#[test]
fn les_trois_formats_sortent_aux_bonnes_dimensions() {
    let d = dossier("rendu-formats");
    let v = video(&d, "a.mp4", "");
    for f in Format::TOUS {
        let (_, m) = monter(&v, &d.join("t"), "classique", f);
        let mut r = RenduFfmpeg::nouveau(outils(), d.join("t"));
        r.limite = Some(20);
        let c = r.rendre(&m, &d.join(format!("{}.mp4", f.nom())), &Suivi::muet()).unwrap();
        assert_eq!((c.largeur, c.hauteur, c.images), (f.largeur, f.hauteur, 20));
    }
}

#[test]
fn une_video_de_telephone_tournee_sort_a_l_endroit() {
    let d = dossier("rendu-rotation");
    let brut = video(&d, "brut.mp4", "");
    let tourne = d.join("tourne.mp4");
    let r = std::process::Command::new(outils().ffmpeg)
        .args(["-v", "error", "-y", "-display_rotation", "90", "-i"])
        .arg(&brut)
        .args(["-c", "copy"])
        .arg(&tourne)
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let infos = sonder(&outils(), &tourne).unwrap();
    assert_eq!((infos.largeur, infos.hauteur), (180, 320), "{infos:?}");
    let (a, m) = monter(&tourne, &d.join("t"), "epure", Format::VERTICAL);
    assert_eq!(a.infos.rotation % 180, 90);
    let sortie = d.join("sortie.mp4");
    rendre(&m, &d.join("t"), &sortie);
    // La mire montre « 0 » en haut à gauche, lisible à l'endroit : on compare à la même vidéo
    // tournée par FFmpeg lui-même, réduite à la même taille.
    let moyenne = |fichier: &Path, filtre: &str| -> Vec<u8> {
        let sortie = std::process::Command::new(outils().ffmpeg)
            .args(["-v", "error", "-i"])
            .arg(fichier)
            .args(["-vf", filtre, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "gray"])
            .arg("-")
            .output()
            .unwrap();
        sortie.stdout
    };
    let a_plat = moyenne(&sortie, "scale=16:28:flags=area");
    let attendu = moyenne(&tourne, "scale=16:28:flags=area");
    let ecart: f64 = a_plat.iter().zip(&attendu).map(|(x, y)| (*x as f64 - *y as f64).abs()).sum::<f64>() / a_plat.len() as f64;
    let sens_inverse = moyenne(&tourne, "vflip,hflip,scale=16:28:flags=area");
    let ecart_inverse: f64 = a_plat.iter().zip(&sens_inverse).map(|(x, y)| (*x as f64 - *y as f64).abs()).sum::<f64>() / a_plat.len() as f64;
    assert!(ecart < ecart_inverse, "image à l'envers : {ecart} contre {ecart_inverse}");
}

#[test]
fn un_nom_avec_espaces_accents_et_apostrophe_marche() {
    let d = dossier("rendu-nom");
    let brut = video(&d, "a.mp4", "");
    let dossier_nom = d.join("Mes vidéos d'été");
    std::fs::create_dir_all(&dossier_nom).unwrap();
    let source = dossier_nom.join("L'idée géniale n°1 (final).mp4");
    std::fs::copy(&brut, &source).unwrap();
    let (_, m) = monter(&source, &d.join("Dossier de travail é"), "dynamique", Format::VERTICAL);
    let sortie = dossier_nom.join("Résultat d'essai.mp4");
    let c = rendre(&m, &d.join("Dossier de travail é"), &sortie);
    verifier(&c, &m, Format::VERTICAL);
}

#[test]
fn une_video_sans_son_donne_une_video_entiere() {
    let d = dossier("rendu-muet");
    let v = d.join("muet.mp4");
    ffmpeg("-f lavfi -i testsrc2=s=320x180:r=30:d=3 -c:v libx264 -preset ultrafast -pix_fmt yuv420p", &v);
    let (a, m) = monter(&v, &d.join("t"), "dynamique", Format::VERTICAL);
    assert!(!a.infos.a_son);
    assert_eq!(m.plans.len(), 1);
    let sortie = d.join("sortie.mp4");
    let c = rendre(&m, &d.join("t"), &sortie);
    verifier(&c, &m, Format::VERTICAL);
    assert!(c.duree_son > 0.0 && (c.images as i64 - 90).abs() <= 1, "{c:?}");
}

#[test]
fn une_cadence_variable_reste_calee() {
    let d = dossier("rendu-variable");
    let v = d.join("variable.mp4");
    ffmpeg(
        "-f lavfi -i testsrc2=s=320x180:r=30:d=6 -f lavfi -i aevalsrc=sin(2*PI*300*t)*0.5*lt(mod(t\\,2)\\,1.4):s=48000:d=6 -vf select=gt(mod(n\\,7)\\,3)+lt(mod(n\\,7)\\,3) -fps_mode vfr -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -shortest",
        &v,
    );
    let (a, m) = monter(&v, &d.join("t"), "classique", Format::VERTICAL);
    assert!(a.infos.cadence_variable, "{:?}", a.infos);
    let sortie = d.join("sortie.mp4");
    let c = rendre(&m, &d.join("t"), &sortie);
    verifier(&c, &m, Format::VERTICAL);
}

#[test]
fn un_rendu_annule_ou_en_echec_ne_laisse_aucun_fichier() {
    let d = dossier("rendu-annule");
    let (_, m) = monter(&video(&d, "a.mp4", ""), &d.join("t"), "dynamique", Format::VERTICAL);
    let sortie = d.join("sortie.mp4");
    let suivi = Suivi::muet();
    let arret = suivi.clone();
    let fil = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        arret.arreter();
    });
    let mut r = RenduFfmpeg::nouveau(outils(), d.join("t"));
    r.qualite = Qualite::Finale;
    let e = r.rendre(&m, &sortie, &suivi).unwrap_err();
    fil.join().unwrap();
    assert!(matches!(e, Erreur::Annule), "{e:?}");
    assert!(!sortie.exists() && !d.join("sortie.en-cours.mp4").exists());

    // Vidéo disparue : message clair, rien d'écrit.
    let mut perdu = m.clone();
    perdu.source = d.join("disparue.mp4");
    let e = r.rendre(&perdu, &sortie, &Suivi::muet()).unwrap_err().to_string();
    assert!(e.contains("introuvable") && e.contains("disparue.mp4") && !e.contains(d.to_str().unwrap()), "{e}");
    assert!(!sortie.exists() && !d.join("sortie.en-cours.mp4").exists());

    // Dossier de sortie impossible : échec compréhensible.
    let mauvais = d.join("a.mp4").join("sortie.mp4");
    assert!(r.rendre(&m, &mauvais, &Suivi::muet()).is_err());
}

#[test]
fn deux_styles_donnent_deux_images_differentes() {
    let d = dossier("rendu-styles");
    let v = video(&d, "a.mp4", "");
    let mut images = Vec::new();
    for id in ["dynamique", "cinematique"] {
        let (_, m) = monter(&v, &d.join("t"), id, Format::VERTICAL);
        let mut r = RenduFfmpeg::nouveau(outils(), d.join("t"));
        r.limite = Some(40);
        let f = d.join(format!("{id}.mp4"));
        r.rendre(&m, &f, &Suivi::muet()).unwrap();
        let sortie = std::process::Command::new(outils().ffmpeg)
            .args(["-v", "error", "-ss", "0.8", "-i"])
            .arg(&f)
            .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "gray", "-"])
            .output()
            .unwrap();
        images.push(sortie.stdout);
    }
    let ecart = images[0].iter().zip(&images[1]).filter(|(a, b)| a != b).count() as f64 / images[0].len() as f64;
    assert!(ecart > 0.1, "les deux styles ne changent que {ecart} de l'image");
}
