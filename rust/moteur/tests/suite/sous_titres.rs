use crate::aide::{dossier, outils, prise, style};
use motivy_moteur::ass::{echapper, fichier_ass, heure};
use motivy_moteur::decoupe::Retouches;
use motivy_moteur::montage::{composer, Ajouts, Demande, Format, Marque, Montage};
use motivy_moteur::polices::{self, police};
use motivy_moteur::sous_titres::{grouper, preparer, Cote, MiseEnPage};
use motivy_moteur::srt::{srt, vtt};
use motivy_moteur::style::Placement;
use motivy_moteur::transcription::Mot;
use std::path::Path;

fn mots(liste: &[(&str, f64, f64)]) -> Vec<Mot> {
    liste.iter().map(|(t, d, f)| Mot { texte: t.to_string(), debut: *d, fin: *f }).collect()
}

/// Montage d'une courte prise : « Bonjour à tous. » puis « C'est parti ».
fn montage(id_style: &str, derniers_mots: (&str, &str)) -> Montage {
    let a = prise(
        &[(0.3, false), (1.5, true), (0.6, false), (1.2, true), (0.4, false)],
        &[("Bonjour", 0.3, 0.8), ("à", 0.8, 0.95), ("tous.", 0.95, 1.8), (derniers_mots.0, 2.4, 2.8), (derniers_mots.1, 2.8, 3.6)],
    );
    let s = style(id_style);
    composer(&Demande {
        source: Path::new("video.mp4"),
        voix: None,
        analyse: &a,
        style: &s,
        retouches: &Retouches::default(),
        format: Format::VERTICAL,
        marque: &Marque::default(),
        ajouts: &Ajouts::default(),
    })
}

fn lignes_legende(ass: &str) -> Vec<&str> {
    ass.lines().filter(|l| l.starts_with("Dialogue: 1,")).collect()
}

#[test]
fn les_elisions_et_la_ponctuation_restent_collees() {
    let entendus = mots(&[
        ("Aujourd", 0.0, 0.3), ("'hui", 0.3, 0.5), ("l'", 0.6, 0.7), ("entreprise", 0.7, 1.2), ("qu", 1.3, 1.4), ("'il", 1.4, 1.5),
        ("dit", 1.5, 1.7), ("est", 1.8, 1.9), ("-ce", 1.9, 2.0), ("vrai", 2.0, 2.3), ("?", 2.3, 2.35), ("euh", 2.5, 2.8),
        ("jusqu'", 3.0, 3.2), ("à", 3.2, 3.3), ("demain", 3.3, 3.7), ("!", 3.7, 3.72), ("j'ai", 4.0, 4.2), ("eu", 4.2, 4.4),
    ]);
    let p = preparer(&entendus, false);
    let textes: Vec<&str> = p.iter().map(|m| m.texte.as_str()).collect();
    assert_eq!(textes, ["Aujourd'hui", "l'entreprise", "qu'il", "dit", "est-ce", "vrai\u{a0}?", "jusqu'à", "demain\u{a0}!", "j'ai", "eu"]);
    assert_eq!((p[1].debut, p[1].fin), (0.6, 1.2));
    assert_eq!(preparer(&entendus[2..4], true)[0].texte, "L'ENTREPRISE");
}

#[test]
fn aucune_ligne_ne_depasse_la_largeur() {
    let texte = "Aujourd'hui je vais vous montrer comment anticonstitutionnellement gagner du temps chaque matin, avec une méthode simple et vraiment efficace.";
    let entendus: Vec<Mot> =
        texte.split(' ').enumerate().map(|(i, t)| Mot { texte: t.into(), debut: i as f64 * 0.3, fin: i as f64 * 0.3 + 0.25 }).collect();
    for (placement, lignes_max, largeur) in [(Placement::Cou, 1, 864.0), (Placement::Cote, 4, 300.0)] {
        let page = MiseEnPage {
            police: police("Poppins Black"),
            taille: 100.0,
            largeur_max: largeur,
            lignes_max,
            mots_par_ligne: 4,
            majuscules: true,
            placement,
            cote: Cote::Droite,
            accents: &[],
        };
        let legendes = grouper(&entendus, &page);
        let tous: Vec<String> = legendes.iter().flat_map(|l| l.mots().map(|m| m.texte.clone()).collect::<Vec<_>>()).collect();
        assert_eq!(tous.join(" "), texte.to_uppercase().replace([',', '.'], ""), "aucun mot perdu");
        for l in &legendes {
            assert!(l.mots().count() <= 4 && l.lignes.len() <= lignes_max, "{l:?}");
            assert!(l.debut < l.fin);
            for ligne in &l.lignes {
                let t: Vec<&str> = ligne.iter().map(|m| m.texte.as_str()).collect();
                let w = page.police.largeur(&t.join(" "), page.taille);
                assert!(w * l.echelle <= largeur + 0.5, "{} : {w} points pour {largeur}", t.join(" "));
                assert!(ligne.len() == 1 || w <= largeur, "seul un mot isolé peut être réduit");
            }
            assert!(l.cote == if placement == Placement::Cou { Cote::Centre } else { Cote::Droite });
        }
        let long = legendes.iter().find(|l| l.mots().any(|m| m.texte.starts_with("ANTICONSTITUTION"))).unwrap();
        assert!(long.echelle < 1.0 && long.mots().count() == 1, "{long:?}");
        assert!(legendes.windows(2).all(|p| p[0].fin <= p[1].debut), "les légendes ne se chevauchent pas");
    }
}

#[test]
fn le_mot_prononce_est_mis_en_valeur() {
    let m = montage("dynamique", ("C'est", "parti"));
    let ass = fichier_ass(&m);
    let lignes = lignes_legende(&ass);
    let mots: Vec<_> = m.legendes.iter().flat_map(|l| l.mots().cloned().collect::<Vec<_>>()).collect();
    assert_eq!(mots.iter().map(|m| m.texte.as_str()).collect::<Vec<_>>(), ["BONJOUR", "À", "TOUS", "C'EST", "PARTI"]);
    assert_eq!(lignes.len(), mots.len(), "un moment par mot prononcé :\n{ass}");
    // Accent du style « dynamique » : #FFE14D, écrit &H4DE1FF& en ASS.
    for (ligne, mot) in lignes.iter().zip(&mots) {
        assert_eq!(ligne.matches("\\1c&H4DE1FF&").count(), 1, "{ligne}");
        assert!(ligne.contains(&format!("\\1c&H4DE1FF&}}{}{{\\1c&HFFFFFF&}}", mot.texte)), "{ligne}");
    }
    // Le mot passe en couleur à l'image où il est prononcé.
    let tous = &mots[2];
    assert!(lignes[2].starts_with(&format!("Dialogue: 1,{},", heure(tous.debut, 30))), "{}", lignes[2]);

    // Avec l'animation « ligne », la légende s'affiche d'un bloc et le mot clé est en couleur.
    let m = montage("epure", ("Parfaitement", "organisé"));
    let ass = fichier_ass(&m);
    assert_eq!(lignes_legende(&ass).len(), m.legendes.len());
    assert!(ass.contains("\\fad(90,0)"));
}

#[test]
fn les_accolades_du_texte_sont_neutralisees() {
    assert_eq!(echapper("{\\pos(0,0)}Salut {toi}\\N"), "\\{/pos(0,0)\\}Salut \\{toi\\}/N");
    let m = montage("dynamique", ("{\\an8}Piège}", "{rire}"));
    let ass = fichier_ass(&m);
    let dernieres = lignes_legende(&ass);
    let ligne = dernieres.iter().find(|l| l.contains("PIÈGE")).unwrap();
    assert!(ligne.contains("\\{/AN8\\}PIÈGE\\}"), "{ligne}");
    // Une fois les accolades échappées retirées, il ne reste que les blocs de commandes de Motivy.
    let texte = ligne.split(",,0,0,0,,").nth(1).unwrap().replace("\\{", "").replace("\\}", "");
    let mut profondeur = 0;
    for (i, c) in texte.char_indices() {
        match c {
            '{' => {
                assert_eq!(profondeur, 0);
                assert!(texte[i + 1..].starts_with('\\'), "bloc qui ne vient pas de Motivy : {texte}");
                profondeur = 1;
            }
            '}' => {
                assert_eq!(profondeur, 1);
                profondeur = 0;
            }
            _ => {}
        }
    }
}

#[test]
fn srt_et_vtt_reprennent_les_legendes() {
    let m = montage("classique", ("R&D", "<b>gras</b>"));
    let s = srt(&m.legendes, 30);
    assert!(s.starts_with("1\r\n00:00:00,"), "{s}");
    assert!(s.contains(" --> ") && s.contains("Bonjour à tous"), "{s}");
    assert_eq!(s.matches(" --> ").count(), m.legendes.len());
    let v = vtt(&m.legendes, 30);
    assert!(v.starts_with("WEBVTT\n\n00:00:00."), "{v}");
    assert!(v.contains("R&amp;D") && v.contains("&lt;b&gt;gras&lt;/b&gt;") && !v.contains("<b>"), "{v}");
    // Les heures suivent les images : 30 images font une seconde.
    let ms = (m.legendes[0].debut * 1000 + 15) / 30;
    assert!(s.contains(&format!("00:00:{:02},{:03} -->", ms / 1000, ms % 1000)), "{s}");
}

#[test]
fn les_sous_titres_sont_dessines_par_ffmpeg() {
    let m = montage("dynamique", ("C'est", "{parti}"));
    let d = dossier("ass");
    std::fs::write(d.join("sous_titres.ass"), fichier_ass(&m)).unwrap();
    polices::ecrire(&d.join("polices")).unwrap();
    // Image au milieu du second mot d'une légende : le premier en blanc, le second en jaune.
    let legende = m.legendes.iter().find(|l| l.mots().count() >= 2).unwrap();
    let second = legende.mots().nth(1).unwrap();
    let t = (second.debut + second.fin) as f64 / 2.0 / 30.0;
    let image = d.join("image.rgb");
    let r = std::process::Command::new(outils().ffmpeg)
        .current_dir(&d)
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x2B4C6F:s=1080x1920:r=30:d=4", "-vf"])
        .arg("subtitles=f=sous_titres.ass:fontsdir=polices")
        .args(["-ss", &format!("{t:.3}"), "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24"])
        .arg(&image)
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let px = std::fs::read(&image).unwrap();
    assert_eq!(px.len(), 1080 * 1920 * 3);
    let (mut blanc, mut jaune, mut haut, mut bas) = (0, 0, usize::MAX, 0);
    for (i, p) in px.chunks(3).enumerate() {
        let y = i / 1080;
        if p[0] > 235 && p[1] > 235 && p[2] > 235 {
            blanc += 1;
        }
        // La barre de progression, jaune elle aussi, occupe le haut de l'image.
        if y > 40 && p[0] > 230 && p[1] > 200 && p[2] < 120 {
            jaune += 1;
            haut = haut.min(y);
            bas = bas.max(y);
        }
    }
    assert!(blanc > 2000 && jaune > 1000, "blanc {blanc}, jaune {jaune}");
    // Le texte est autour de 64 % de la hauteur, comme le demande le style.
    let milieu = (haut + bas) as f64 / 2.0 / 1920.0;
    assert!((milieu - 0.64).abs() < 0.03, "texte à {milieu}");
}
