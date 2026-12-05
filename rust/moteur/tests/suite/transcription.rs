use crate::aide::{dossier, faux_serveur, ffmpeg, modele_whisper, outils, voix_de_synthese};
use motivy_moteur::execution::Suivi;
use motivy_moteur::son::{self, Silence};
use motivy_moteur::style::Auto;
use motivy_moteur::transcription::{aligner, api, locale, nettoyer, Mot};

fn m(texte: &str, debut: f64, fin: f64) -> Mot {
    Mot { texte: texte.into(), debut, fin }
}

#[test]
fn le_texte_corrige_garde_les_horaires() {
    let entendus = [m("Bonjour", 0.0, 0.5), m("a", 0.5, 0.6), m("tous", 0.6, 1.0), m("je", 1.5, 1.6), m("suis", 1.6, 1.8), m("rodger", 1.8, 2.2), m("voila", 2.3, 2.7)];
    let corrige = aligner(&entendus, "Bonjour à tous ! Je suis Roger, votre guide.");
    let textes: Vec<&str> = corrige.iter().map(|m| m.texte.as_str()).collect();
    assert_eq!(textes, ["Bonjour", "à", "tous!", "Je", "suis", "Roger,", "votre", "guide."]);
    // Les mots retrouvés ou corrigés gardent leurs horaires.
    for (i, j) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5)] {
        assert_eq!((corrige[j].debut, corrige[j].fin), (entendus[i].debut, entendus[i].fin), "{}", corrige[j].texte);
    }
    // « voila » est retiré ; « votre guide » prend sa place dans le temps, sans chevauchement.
    assert!(corrige[6].debut >= 2.2 - 1e-9 && corrige[7].fin <= 2.7 + 1e-9, "{corrige:?}");
    assert!(corrige.windows(2).all(|p| p[0].fin <= p[1].debut + 1e-9), "{corrige:?}");
}

#[test]
fn un_mot_ajoute_sans_silence_partage_le_temps_de_son_voisin() {
    let entendus = [m("cest", 0.0, 0.4), m("simple", 0.4, 1.0)];
    let corrige = aligner(&entendus, "c'est très simple");
    assert_eq!(corrige.len(), 3);
    assert_eq!(corrige[0].debut, 0.0);
    assert!(corrige[1].debut > 0.0 && corrige[1].fin <= 0.4 + 1e-9 && corrige[2].debut == 0.4, "{corrige:?}");
}

#[test]
fn un_long_texte_s_aligne_vite() {
    let entendus: Vec<Mot> = (0..6000).map(|i| m(&format!("mot{}", i % 97), i as f64 * 0.4, i as f64 * 0.4 + 0.3)).collect();
    let mut texte: Vec<String> = entendus.iter().map(|m| m.texte.clone()).collect();
    texte[3000] = "corrigé".into();
    texte.remove(10);
    let debut = std::time::Instant::now();
    let r = aligner(&entendus, &texte.join(" "));
    assert!(debut.elapsed().as_secs() < 5);
    assert_eq!(r.len(), 5999);
    assert_eq!((r[2999].texte.as_str(), r[2999].debut), ("corrigé", 3000.0 * 0.4));
}

#[test]
fn les_mots_inventes_sur_un_silence_sont_ecartes() {
    let silences = [Silence { debut: 2.0, fin: 5.0 }];
    let mots = [m("Merci", 0.2, 0.6), m("Sous-titrage", 2.5, 3.5), m("ST'", 3.5, 4.0), m("à", 4.8, 5.3), m("demain", 5.3, 5.9)];
    let gardes = nettoyer(&mots, &silences);
    let textes: Vec<&str> = gardes.iter().map(|m| m.texte.as_str()).collect();
    assert_eq!(textes, ["Merci", "à", "demain"]);
}

#[test]
fn les_premiers_mots_apres_une_pause_ne_sont_pas_perdus() {
    // Whisper date « Aujourd'hui je vais » dans la pause, juste avant la parole : ces mots sont vrais.
    let silences = [Silence { debut: 2.8, fin: 4.4 }, Silence { debut: 7.15, fin: 9.2 }];
    let mots = [
        m("Bonjour", 0.0, 0.9), m("tous.", 0.9, 2.7),
        m("Aujourd'hui,", 2.8, 3.69), m("je", 3.69, 3.79), m("vais", 3.79, 4.06), m("vous", 4.06, 4.33), m("montrer", 4.33, 5.5), m("matin.", 5.5, 7.1),
        m("Sous-titrage", 7.8, 8.2), m("ST'", 8.5, 8.8),
        m("Merci", 9.3, 9.8),
    ];
    let gardes = nettoyer(&mots, &silences);
    let textes: Vec<&str> = gardes.iter().map(|m| m.texte.as_str()).collect();
    assert_eq!(textes, ["Bonjour", "tous.", "Aujourd'hui,", "je", "vais", "vous", "montrer", "matin.", "Merci"]);
    // Les mots perdus dans la pause reprennent leur place dans la parole mesurée.
    let a = gardes.iter().find(|m| m.texte == "Aujourd'hui,").unwrap();
    assert!(a.debut >= 4.4 - 1e-9 && a.fin <= 7.15 + 1e-9, "{a:?}");
    assert!(gardes.windows(2).all(|p| p[0].fin <= p[1].debut + 1e-9), "{gardes:?}");
}

#[test]
fn la_sortie_du_filtre_whisper_est_lue_meme_avec_des_guillemets() {
    let brut = "{\"start\":10,\"end\":440,\"text\":\"Bonjour\",\"language\":\"fr\"}\n\
                {\"start\":440,\"end\":900,\"text\":\"\"vraiment\"\",\"language\":\"fr\"}\n\
                ligne cassée\n{\"start\":900,\"end\":1000,\"text\":\"fin.\"}\n";
    let mots = locale::lire_sortie(brut);
    assert_eq!(mots, [m("Bonjour", 0.01, 0.44), m("\"vraiment\"", 0.44, 0.9), m("fin.", 0.9, 1.0)]);
}

#[test]
fn les_blocs_de_transcription_tombent_dans_les_silences() {
    let silences = [Silence { debut: 12.0, fin: 12.6 }, Silence { debut: 25.0, fin: 25.4 }, Silence { debut: 50.0, fin: 50.8 }];
    let b = locale::blocs(70.0, &silences);
    assert_eq!(b.len(), 3, "{b:?}");
    assert!((b[0].1 - 25.2).abs() < 1e-9 && (b[1].1 - 50.4).abs() < 1e-9 && b[2].1 == 70.0, "{b:?}");
    // Sans silence, un bloc ne dépasse jamais 28 s.
    let b = locale::blocs(100.0, &[]);
    assert!(b.iter().all(|(d, f)| f - d <= 28.0 + 1e-9) && b.last().unwrap().1 == 100.0);
    // Les horaires reviennent à la vidéo d'origine, le silence ajouté est ignoré.
    let replaces = locale::replacer(&[m("un", 1.0, 1.4), m("bruit", 27.0, 27.5), m("deux", 30.5, 31.0)], &[(0.0, 25.2), (25.2, 50.4)]);
    assert_eq!(replaces, [m("un", 1.0, 1.4), m("deux", 25.7, 26.2)]);
}

const GROQ: &str = r#"{"task":"transcribe","language":"French","duration":2.1,"text":" Bonjour à tous.","words":[{"word":"Bonjour","start":0.0,"end":0.52},{"word":"à","start":0.52,"end":0.64},{"word":"tous.","start":0.64,"end":1.1}],"segments":[{"id":0,"start":0,"end":2.1,"text":" Bonjour à tous."}],"x_groq":{"id":"req_01"}}"#;
const OPENAI: &str = r#"{"task":"transcribe","language":"french","duration":2.0999999,"text":"Bonjour à tous.","words":[{"word":"Bonjour","start":0.0,"end":0.5},{"word":"à","start":0.5,"end":0.62},{"word":"tous","start":0.62,"end":1.08}],"usage":{"type":"duration","seconds":3}}"#;

#[test]
fn les_reponses_de_groq_et_d_openai_sont_lues() {
    let g = api::lire_reponse(GROQ).unwrap();
    assert_eq!(g, [m("Bonjour", 0.0, 0.52), m("à", 0.52, 0.64), m("tous.", 0.64, 1.1)]);
    let o = api::lire_reponse(OPENAI).unwrap();
    assert_eq!(o.len(), 3);
    assert_eq!(o[2], m("tous", 0.62, 1.08));
    assert!(api::lire_reponse("<html>erreur</html>").unwrap_err().to_string().contains("illisible"));
}

#[test]
fn l_envoi_a_groq_a_le_bon_format_et_un_refus_ne_montre_pas_la_cle() {
    let d = dossier("envoi");
    let voix = d.join("voix.wav");
    son::ecrire_wav(&voix, 16000, &vec![0i16; 16000]).unwrap();
    let serveur = faux_serveur(vec![(200, GROQ), (401, r#"{"error":{"message":"Invalid API Key sk-secret-123"}}"#)]);
    let url: &'static str = Box::leak(format!("{}/openai/v1/audio/transcriptions", serveur.adresse).into_boxed_str());
    let service = api::Service { nom: "Groq", url, modele: "whisper-large-v3-turbo" };
    let mots = api::transcrire(&outils(), &service, "sk-secret-123", &voix, "fr", &d, &Suivi::muet()).unwrap();
    assert_eq!(mots.len(), 3);
    let recue = serveur.recues.lock().unwrap()[0].clone();
    assert_eq!((recue.methode.as_str(), recue.chemin.as_str()), ("POST", "/openai/v1/audio/transcriptions"));
    assert_eq!(recue.entete("authorization"), Some("Bearer sk-secret-123"));
    assert!(recue.entete("content-type").unwrap().starts_with("multipart/form-data; boundary="));
    let corps = String::from_utf8_lossy(&recue.corps);
    for attendu in ["name=\"model\"\r\n\r\nwhisper-large-v3-turbo", "name=\"timestamp_granularities[]\"\r\n\r\nword", "name=\"response_format\"\r\n\r\nverbose_json", "name=\"language\"\r\n\r\nfr", "filename=\"voix.m4a\""] {
        assert!(corps.contains(attendu), "absent : {attendu}");
    }
    let e = api::transcrire(&outils(), &service, "sk-secret-123", &voix, "fr", &d, &Suivi::muet()).unwrap_err().to_string();
    assert!(e.contains("clé est refusée") && !e.contains("sk-secret"), "{e}");
}

#[test]
fn une_voix_est_transcrite_sans_internet_par_ffmpeg() {
    let Some(modele) = modele_whisper() else {
        eprintln!("essai sauté : aucun modèle Whisper (variable MOTIVY_MODELE)");
        return;
    };
    let d = dossier("whisper");
    let phrase = d.join("phrase.wav");
    if voix_de_synthese("Bonjour à tous. Aujourd'hui, je vais vous parler du travail à distance.", &phrase).is_none() {
        eprintln!("essai sauté : espeak-ng absent");
        return;
    }
    // La phrase, 26 s de silence, puis la phrase encore : la seconde tombe dans un autre bloc de 30 s.
    let voix = d.join("voix.wav");
    let args = format!("-i {p} -i {p} -filter_complex [0:a]apad=pad_dur=26[a];[a][1:a]concat=n=2:v=0:a=1 -ar 48000 -ac 1", p = phrase.display());
    ffmpeg(&args, &voix);
    let (_, s) = son::lire_wav(&voix).unwrap();
    let silences = son::silences(&s, 48000, Auto::Auto);
    let mots = motivy_moteur::transcription::transcrire(
        &outils(),
        &voix,
        &silences,
        &motivy_moteur::transcription::Reglages { modele, ..Default::default() },
        None,
        &d,
        &Suivi::muet(),
    )
    .unwrap();
    let texte = motivy_moteur::transcription::texte(&mots).to_lowercase();
    assert_eq!(texte.matches("distance").count(), 2, "{texte}");
    assert!(mots.windows(2).all(|p| p[0].fin <= p[1].debut + 1e-9), "{mots:?}");
    let duree = s.len() as f64 / 48000.0;
    let seconde = mots.iter().rev().find(|m| m.texte.to_lowercase().contains("distance")).unwrap();
    assert!(seconde.debut > duree - 6.0 && seconde.fin <= duree + 0.05, "{seconde:?} sur {duree} s");
}
