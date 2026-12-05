use motivy_moteur::analyse::{Analyse, Personne};
use motivy_moteur::decoupe::{segments, Correspondance, Retouches, Segment};
use motivy_moteur::media::InfosMedia;
use motivy_moteur::style::{Bibliotheque, Style};
use motivy_moteur::transcription::Mot;

/// Une prise : suite de (durée, parole ?) et les mots, placés dans les parties parlées.
fn prise(parties: &[(f64, bool)], mots: &[(&str, f64, f64)]) -> Analyse {
    let mut niveaux = Vec::new();
    for (duree, parle) in parties {
        let n = (duree / 0.02).round() as usize;
        niveaux.extend(std::iter::repeat_n(if *parle { -20.0f32 } else { -70.0 }, n));
    }
    let duree = niveaux.len() as f64 * 0.02;
    Analyse {
        infos: InfosMedia { duree, largeur: 1080, hauteur: 1920, rotation: 0, images_par_seconde: 30.0, cadence_variable: false, a_image: true, a_son: true },
        niveaux,
        personne: Personne::default(),
        mots: mots.iter().map(|(t, d, f)| Mot { texte: t.to_string(), debut: *d, fin: *f }).collect(),
    }
}

fn style(id: &str) -> Style {
    Bibliotheque::nouvelle(std::env::temp_dir().join("motivy-aucun-style")).lire(id).unwrap()
}

/// Part de [a, b] (secondes d'origine) gardée par les morceaux.
fn garde(segs: &[Segment], a: f64, b: f64) -> f64 {
    segs.iter().map(|s| ((b.min(s.image_fin as f64 / 30.0)) - a.max(s.image_debut as f64 / 30.0)).max(0.0)).sum::<f64>() / (b - a)
}

#[test]
fn pause_min_et_garde_sont_respectes() {
    // Silence, parole, pause courte (gardée), parole, longue pause (réduite à garde[1]), parole, silence.
    let a = prise(&[(0.5, false), (1.0, true), (0.14, false), (1.0, true), (1.0, false), (1.0, true), (0.5, false)], &[]);
    let s = style("classique");
    assert_eq!((s.rythme.pause_min, s.rythme.garde), (0.2, [0.12, 0.24]));
    let segs = segments(&a, &s, &Retouches::default());
    assert_eq!(segs.len(), 2, "{segs:?}");
    // Début : 0,06 s de silence gardé avant la parole ; la pause de 0,14 s reste entière.
    assert_eq!(segs[0].image_debut, (0.44f64 * 30.0).round() as u32);
    assert_eq!(garde(&segs, 1.5, 1.64), 1.0);
    // La longue pause garde 0,12 s de chaque côté : 0,24 s au total, à une image près.
    let pause_gardee = (segs[0].image_fin - (2.64f64 * 30.0) as u32) + (3.64f64 * 30.0).round() as u32 - segs[1].image_debut;
    assert!((pause_gardee as f64 / 30.0 - 0.24).abs() <= 1.0 / 30.0 + 1e-9, "{segs:?}");
    assert!(segs[0].fin_phrase && segs[1].fin_phrase);
    // Un style plus serré coupe la pause courte et garde moins de silence.
    let serre = segments(&a, &style("dynamique"), &Retouches::default());
    let total = |v: &[Segment]| v.iter().map(Segment::images).sum::<u32>();
    assert!(total(&serre) < total(&segs), "{serre:?}");
}

#[test]
fn aucun_mot_n_est_coupe() {
    let parties = [(0.3, false), (0.8, true), (0.3, false), (1.2, true), (0.12, false), (0.6, true), (0.9, false), (0.7, true), (0.4, false)];
    let mots = [("Bonjour", 0.3, 0.75), ("à", 0.75, 0.9), ("tous.", 0.9, 1.1), ("Je", 1.4, 1.6), ("suis", 1.6, 2.0), ("content", 2.0, 2.6), ("de", 2.72, 2.95), ("vous", 2.95, 3.32), ("voir", 4.22, 4.92)];
    let a = prise(&parties, &mots);
    for id in motivy_moteur::style::IDS_SYSTEME {
        let segs = segments(&a, &style(id), &Retouches::default());
        for (texte, d, f) in mots {
            let part = garde(&segs, d, f);
            assert!(part > 0.999, "{id} : « {texte} » gardé à {part}");
        }
    }
}

#[test]
fn les_euh_et_les_reprises_sont_retires() {
    // « Aujourd'hui je vais » abandonné, « euh », puis la bonne prise.
    let parties = [(0.2, false), (1.0, true), (0.4, false), (0.4, true), (0.35, false), (2.5, true), (0.3, false)];
    let mots = [
        ("Aujourd'hui", 0.2, 0.6), ("je", 0.6, 0.75), ("vais", 0.75, 1.2),
        ("euh", 1.6, 2.0),
        ("Aujourd'hui", 2.35, 2.8), ("je", 2.8, 2.95), ("vais", 2.95, 3.2), ("vous", 3.2, 3.5), ("parler", 3.5, 3.9), ("du", 3.9, 4.1), ("travail.", 4.1, 4.85),
    ];
    let a = prise(&parties, &mots);
    let segs = segments(&a, &style("classique"), &Retouches::default());
    assert_eq!(garde(&segs, 0.2, 1.2), 0.0, "première prise gardée : {segs:?}");
    assert_eq!(garde(&segs, 1.6, 2.0), 0.0, "« euh » gardé : {segs:?}");
    assert!(garde(&segs, 2.35, 4.85) > 0.999);
    // Sans les réglages de coupe, tout reste.
    let mut doux = style("classique");
    doux.rythme.couper_euh = false;
    doux.rythme.couper_reprises = false;
    let segs = segments(&a, &doux, &Retouches::default());
    assert!(garde(&segs, 0.2, 1.2) > 0.999 && garde(&segs, 1.6, 2.0) > 0.999);
}

#[test]
fn tres_tres_est_garde_mais_un_begaiement_est_coupe() {
    // « C'est très... très bien » : insistance gardée. « Je... je participe » : bégaiement coupé.
    let parties = [(0.2, false), (0.7, true), (0.3, false), (0.6, true), (0.6, false), (0.25, true), (0.3, false), (0.9, true), (0.3, false)];
    let mots = [
        ("C'est", 0.2, 0.5), ("très", 0.5, 0.9), ("très", 1.2, 1.5), ("bien.", 1.5, 1.8),
        ("Je", 2.4, 2.65), ("je", 2.95, 3.15), ("participe.", 3.15, 3.85),
    ];
    let a = prise(&parties, &mots);
    let segs = segments(&a, &style("classique"), &Retouches::default());
    for (d, f) in [(0.2, 0.5), (0.5, 0.9), (1.2, 1.5), (1.5, 1.8)] {
        assert!(garde(&segs, d, f) > 0.999, "mot {d}-{f} coupé : {segs:?}");
    }
    assert_eq!(garde(&segs, 2.4, 2.65), 0.0, "{segs:?}");
    assert!(garde(&segs, 2.95, 3.85) > 0.999);
}

#[test]
fn une_video_sans_parole_ou_sans_son_est_gardee_entiere() {
    let muette = prise(&[(3.0, false)], &[]);
    assert_eq!(segments(&muette, &style("classique"), &Retouches::default()), [Segment { image_debut: 0, image_fin: 90, fin_phrase: true }]);
    let mut sans_son = prise(&[(2.0, true)], &[]);
    sans_son.infos.a_son = false;
    sans_son.niveaux.clear();
    assert_eq!(segments(&sans_son, &style("classique"), &Retouches::default()).len(), 1);
}

#[test]
fn les_retouches_retirent_gardent_et_bornent() {
    let a = prise(&[(0.2, false), (3.0, true), (0.2, false)], &[("un", 0.2, 1.0), ("deux", 1.2, 2.0), ("trois", 2.2, 3.2)]);
    let r = Retouches { retirer: vec![(1.1, 2.1)], debut: Some(0.5), ..Default::default() };
    let segs = segments(&a, &style("classique"), &r);
    assert_eq!(garde(&segs, 1.15, 2.05), 0.0);
    assert_eq!(segs[0].image_debut, 15);
    // Le temps du montage se retrouve à partir du temps d'origine.
    let c = Correspondance::nouvelle(&segs);
    assert_eq!(c.vers_montage(0.5), Some(0.0));
    assert_eq!(c.vers_montage(1.5), None);
    // 0,6 s gardées avant la coupe, puis 0,1 s après sa fin (2,1 s).
    assert!((c.vers_montage(2.2).unwrap() - 0.7).abs() < 0.05, "{:?}", c.vers_montage(2.2));
}
