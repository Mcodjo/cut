use motivy_moteur::son::{couper_wav, ecrire_wav, lire_wav, piste_effets, silences, Effet, Morceau, ECHANTILLONS_PAR_IMAGE as EPI, FREQUENCE};
use motivy_moteur::style::Auto;
use std::path::PathBuf;

fn fichier(nom: &str) -> PathBuf {
    std::env::temp_dir().join(format!("motivy-test-son-{}-{nom}", std::process::id()))
}

/// Son de synthèse : suite de (durée en secondes, niveau en décibels).
fn signal(frequence: u32, parties: &[(f64, f64)]) -> Vec<i16> {
    let (mut s, mut n) = (Vec::new(), 0u32);
    for (duree, db) in parties {
        let niveau = 10f64.powf(db / 20.0) * 32767.0 * 2f64.sqrt();
        for _ in 0..(duree * frequence as f64).round() as usize {
            s.push(((n as f64 * 220.0 * std::f64::consts::TAU / frequence as f64).sin() * niveau) as i16);
            n += 1;
        }
    }
    s
}

#[test]
fn les_silences_sont_trouves_au_bon_endroit() {
    let s = silences(&signal(16000, &[(1.0, -20.0), (0.6, -75.0), (1.0, -20.0), (0.1, -75.0), (0.5, -20.0)]), 16000, Auto::Auto);
    assert_eq!(s.len(), 1, "{s:?}");
    assert!((s[0].debut - 1.0).abs() < 0.03 && (s[0].fin - 1.6).abs() < 0.03, "{s:?}");
}

#[test]
fn un_bruit_de_fond_ne_cache_pas_les_silences() {
    let s = silences(&signal(16000, &[(1.0, -18.0), (0.6, -52.0), (1.0, -18.0)]), 16000, Auto::Auto);
    assert_eq!(s.len(), 1, "{s:?}");
    assert!(silences(&signal(16000, &[(1.0, -18.0), (0.6, -52.0), (1.0, -18.0)]), 16000, Auto::Valeur(-60.0)).is_empty());
}

#[test]
fn un_son_vide_ou_muet_ne_fait_pas_planter() {
    assert!(silences(&[], 16000, Auto::Auto).is_empty());
    let muet = silences(&vec![0; 32000], 16000, Auto::Auto);
    assert_eq!(muet.len(), 1);
    assert!((muet[0].fin - 2.0).abs() < 0.03);
}

#[test]
fn la_coupe_dure_exactement_le_nombre_d_images_demande_et_ne_claque_pas() {
    let (src, dst) = (fichier("a.wav"), fichier("b.wav"));
    ecrire_wav(&src, FREQUENCE, &signal(FREQUENCE, &[(3.0, -12.0)])).unwrap();
    let morceaux = [Morceau { debut: 5, fin: 20 }, Morceau { debut: 31, fin: 62 }, Morceau { debut: 85, fin: 100 }];
    couper_wav(&src, &dst, &morceaux).unwrap();
    let (freq, s) = lire_wav(&dst).unwrap();
    assert_eq!((freq, s.len()), (FREQUENCE, (15 + 31 + 15) * EPI));
    for raccord in [0, 15 * EPI, 46 * EPI, s.len()] {
        for i in raccord.saturating_sub(3)..(raccord + 3).min(s.len()) {
            assert!(s[i].abs() < 400, "claquement au raccord {raccord} : {}", s[i]);
        }
    }
    // Au-delà de la fin du son (image 90), la piste est complétée par du silence.
    assert!(s[(46 + 6) * EPI..].iter().all(|v| *v == 0));
}

#[test]
fn les_effets_tombent_a_l_heure_dite_et_ne_saturent_pas() {
    let dst = fichier("effets.wav");
    let bip = vec![30000i16; 4800];
    let effets = [Effet { instant: 1.0, niveau: 1.0, son: &bip }, Effet { instant: 1.05, niveau: 1.0, son: &bip }, Effet { instant: 1.98, niveau: 0.5, son: &bip }];
    piste_effets(&dst, 2.0, &effets).unwrap();
    let (_, s) = lire_wav(&dst).unwrap();
    assert_eq!(s.len(), 2 * FREQUENCE as usize);
    assert_eq!((s[47999], s[48000], s[51000]), (0, 30000, 32767));
    assert_eq!(*s.last().unwrap(), 15000);
}

#[test]
fn un_fichier_qui_n_est_pas_un_wav_est_refuse() {
    let f = fichier("faux.wav");
    std::fs::write(&f, b"RIFFxxxxWAVE").unwrap();
    assert!(lire_wav(&f).is_err());
}
