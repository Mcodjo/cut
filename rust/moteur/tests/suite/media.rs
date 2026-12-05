use crate::aide::{dossier, ffmpeg, outils, MIRE};
use motivy_moteur::erreur::Erreur;
use motivy_moteur::execution::{lancer_ffmpeg, vers_fichier, Suivi};
use motivy_moteur::media::sonder;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[test]
fn une_video_est_decrite_meme_avec_un_nom_difficile() {
    let f = dossier("sonde").join("L'été à Porto-Novo (1).mp4");
    ffmpeg(MIRE, &f);
    let i = sonder(&outils(), &f).unwrap();
    assert_eq!((i.largeur, i.hauteur, i.a_image, i.a_son), (320, 180, true, true));
    assert!((i.duree - 2.0).abs() < 0.1 && (i.images_par_seconde - 30.0).abs() < 0.1, "{i:?}");
}

#[test]
fn une_video_de_telephone_tournee_donne_ses_dimensions_a_l_endroit() {
    let d = dossier("rotation");
    ffmpeg(MIRE, &d.join("a.mp4"));
    let source = d.join("a.mp4");
    let r = std::process::Command::new(outils().ffmpeg)
        .args(["-v", "error", "-y", "-display_rotation", "90", "-i"]).arg(&source).args(["-c", "copy"]).arg(d.join("b.mp4")).output().unwrap();
    assert!(r.status.success());
    let i = sonder(&outils(), &d.join("b.mp4")).unwrap();
    assert_eq!((i.largeur, i.hauteur), (180, 320));
}

#[test]
fn un_fichier_sans_image_ou_abime_est_reconnu() {
    let d = dossier("sans");
    ffmpeg("-f lavfi -i sine=f=300:d=1", &d.join("voix.wav"));
    let i = sonder(&outils(), &d.join("voix.wav")).unwrap();
    assert!(!i.a_image && i.a_son);
    std::fs::write(d.join("faux.mp4"), b"pas une video").unwrap();
    let e = sonder(&outils(), &d.join("faux.mp4")).unwrap_err().to_string();
    assert!(e.contains("illisible"), "{e}");
    let e = sonder(&outils(), &d.join("absent.mp4")).unwrap_err().to_string();
    assert!(e.contains("introuvable"), "{e}");
}

#[test]
fn l_avancement_monte_jusqu_au_bout() {
    let vus = Arc::new(Mutex::new(Vec::new()));
    let v = vus.clone();
    let suivi = Suivi::nouveau(move |p| v.lock().unwrap().push(p));
    let args = ["-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=8", "-f", "null", "-"];
    lancer_ffmpeg(&outils(), None, &args, 8.0, &suivi).unwrap();
    let vus = vus.lock().unwrap();
    assert!(vus.windows(2).all(|p| p[0] <= p[1]) && *vus.last().unwrap() == 1.0, "{vus:?}");
}

#[test]
fn un_rendu_arrete_s_interrompt_vite_et_ne_laisse_rien() {
    let sortie = dossier("arret").join("resultat.mp4");
    let suivi = Suivi::nouveau(|_| {});
    let arret = suivi.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        arret.arreter();
    });
    let depart = Instant::now();
    let r = vers_fichier(&sortie, |temporaire| {
        let t = temporaire.to_string_lossy().into_owned();
        let args = ["-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=30:d=600", "-c:v", "libx264", t.as_str()];
        lancer_ffmpeg(&outils(), None, &args, 600.0, &suivi).map(|_| ())
    });
    assert_eq!(r, Err(Erreur::Annule));
    assert!(depart.elapsed() < Duration::from_secs(5));
    assert_eq!(std::fs::read_dir(sortie.parent().unwrap()).unwrap().count(), 0);
}

#[test]
fn un_echec_garde_l_ancien_fichier_et_s_explique_en_francais() {
    let sortie = dossier("echec").join("resultat.mp4");
    std::fs::write(&sortie, b"ancien").unwrap();
    let r = vers_fichier(&sortie, |temporaire| {
        let t = temporaire.to_string_lossy().into_owned();
        lancer_ffmpeg(&outils(), None, &["-i", "absent.mp4", t.as_str()], 1.0, &Suivi::muet()).map(|_| ())
    });
    let message = r.unwrap_err().to_string();
    assert!(message.contains("introuvable"), "{message}");
    assert_eq!(std::fs::read(&sortie).unwrap(), b"ancien");
}
