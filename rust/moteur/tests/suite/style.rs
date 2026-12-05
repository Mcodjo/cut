use motivy_moteur::style::{Bibliotheque, Style, IDS_SYSTEME};
use serde_json::{json, Value};
use std::path::PathBuf;

fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("motivy-test-style-{}-{nom}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn exemple() -> Value {
    json!({"id": "essai", "nom": "Essai", "description": "Un style d'essai"})
}

/// Toute valeur présente dans `attendu` doit se retrouver à l'identique dans `recu`.
fn contient(attendu: &Value, recu: &Value, chemin: &str) {
    match attendu {
        Value::Object(o) => {
            for (cle, v) in o {
                let suite = recu.get(cle).unwrap_or_else(|| panic!("{chemin}.{cle} absent"));
                contient(v, suite, &format!("{chemin}.{cle}"));
            }
        }
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| contient(v, &recu[i], &format!("{chemin}[{i}]"))),
        Value::Number(n) => assert_eq!(n.as_f64(), recu.as_f64(), "{chemin}"),
        _ => assert_eq!(attendu, recu, "{chemin}"),
    }
}

#[test]
fn les_styles_gardent_les_valeurs_de_l_application_actuelle() {
    let origine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../publisher/videos/styles");
    let biblio = Bibliotheque::nouvelle(dossier("valeurs"));
    for id in IDS_SYSTEME {
        let attendu: Value = serde_json::from_str(&std::fs::read_to_string(origine.join(format!("{id}.json"))).unwrap()).unwrap();
        let recu = serde_json::to_value(biblio.lire(id).unwrap()).unwrap();
        // Les noms affichés reçoivent leurs accents (Récit, Épure, Cinématique) : seul cela change.
        let sans_accent = |t: &str| t.replace(['é', 'É'], "e").to_lowercase();
        assert_eq!(sans_accent(attendu["nom"].as_str().unwrap()), sans_accent(recu["nom"].as_str().unwrap()), "{id}.nom");
        for bloc in ["id", "rythme", "cadrage", "sous_titres", "son", "image"] {
            contient(&attendu[bloc], &recu[bloc], &format!("{id}.{bloc}"));
        }
    }
}

#[test]
fn chaque_reglage_hors_limites_est_refuse_avec_son_nom() {
    let cas = [
        (json!({"rythme": {"pause_min": 9}}), "rythme.pause_min"),
        (json!({"rythme": {"garde": [0.1]}}), "rythme.garde"),
        (json!({"rythme": {"seuil_db": "fort"}}), "rythme.seuil_db"),
        (json!({"rythme": {"couper_euh": "oui"}}), "rythme.couper_euh"),
        (json!({"cadrage": {"zoom": [1.4, 1.1]}}), "cadrage.zoom"),
        (json!({"cadrage": {"mouvement": "fou"}}), "cadrage.mouvement"),
        (json!({"sous_titres": {"placement": "plafond"}}), "sous_titres.placement"),
        (json!({"sous_titres": {"mots_par_ligne": 0}}), "sous_titres.mots_par_ligne"),
        (json!({"sous_titres": {"couleur": "rouge"}}), "sous_titres.couleur"),
        (json!({"sous_titres": {"police": "Comic Sans"}}), "sous_titres.police"),
        (json!({"transitions": {"frequence": 3}}), "transitions.frequence"),
        (json!({"son": {"sfx_level": "assourdissant"}}), "son.sfx_level"),
        (json!({"image": {"etalonnage": "sepia"}}), "image.etalonnage"),
        (json!({"habillage": {"logo": 1}}), "habillage.logo"),
        (json!({"rythme": 12}), "rythme"),
    ];
    for (ajout, champ) in cas {
        let mut v = exemple();
        v.as_object_mut().unwrap().extend(ajout.as_object().unwrap().clone());
        let e = Style::lire(&v.to_string()).expect_err(champ).to_string();
        assert!(e.contains(champ), "message sans le nom du champ {champ} : {e}");
    }
}

#[test]
fn un_fichier_qui_n_est_pas_un_style_donne_un_message_lisible() {
    for texte in ["", "bonjour", "[]", "{\"nom\": \"x\"}"] {
        let e = Style::lire(texte).unwrap_err().to_string();
        assert!(!e.contains("line 1 column"), "message technique : {e}");
    }
}

#[test]
fn deux_noms_proches_ne_s_ecrasent_pas_et_les_accents_restent_lisibles() {
    let biblio = Bibliotheque::nouvelle(dossier("noms"));
    let base = biblio.lire("classique").unwrap();
    let cree = |nom: &str| biblio.enregistrer(Style { id: String::new(), nom: nom.into(), ..base.clone() }).unwrap().id;
    assert_eq!(cree("Épuré d'été"), "epure-d-ete");
    assert_eq!(cree("Mon style !"), "mon-style");
    assert_eq!(cree("Mon style ?"), "mon-style-2");
    assert_eq!(cree("日本"), "style");
    assert_eq!(biblio.lister().len(), IDS_SYSTEME.len() + 4);
}

#[test]
fn un_style_modifie_garde_ses_reglages_et_un_style_fourni_est_protege() {
    let biblio = Bibliotheque::nouvelle(dossier("modif"));
    let mut s = biblio.lire("dynamique").unwrap();
    s.id = String::new();
    s.nom = "Ma version".into();
    s.rythme.pause_min = 0.44;
    let id = biblio.enregistrer(s).unwrap().id;
    let mut relu = biblio.lire(&id).unwrap();
    relu.nom = "Ma version 2".into();
    biblio.enregistrer(relu).unwrap();
    let fin = biblio.lire(&id).unwrap();
    assert_eq!((fin.nom.as_str(), fin.rythme.pause_min), ("Ma version 2", 0.44));
    assert!(biblio.enregistrer(biblio.lire("promo").unwrap()).is_err());
    assert!(biblio.supprimer("promo").is_err());
    biblio.supprimer(&id).unwrap();
    assert!(biblio.lire(&id).is_err());
}

#[test]
fn un_style_s_exporte_et_se_reimporte_sans_remplacer_l_existant() {
    let d = dossier("partage");
    let biblio = Bibliotheque::nouvelle(d.join("a"));
    let fichier = d.join("partage été.json");
    biblio.exporter("vlog", &fichier).unwrap();
    let importe = biblio.importer(&fichier).unwrap();
    assert_eq!(importe.id, "vlog-2");
    assert_eq!(importe.rythme, biblio.lire("vlog").unwrap().rythme);
    std::fs::write(d.join("gros.json"), vec![b' '; 3_000_000]).unwrap();
    assert!(biblio.importer(&d.join("gros.json")).is_err());
}

#[test]
fn un_identifiant_ne_permet_pas_de_sortir_du_dossier() {
    let biblio = Bibliotheque::nouvelle(dossier("chemin"));
    for id in ["../secret", r"..\secret", "C:/x", "", "a/b"] {
        assert!(biblio.lire(id).is_err() && biblio.supprimer(id).is_err(), "{id}");
    }
}

#[test]
fn un_style_perso_abime_est_signale_sans_cacher_les_autres() {
    let d = dossier("abime");
    std::fs::write(d.join("casse.json"), "{").unwrap();
    let biblio = Bibliotheque::nouvelle(d);
    assert_eq!(biblio.lister().len(), IDS_SYSTEME.len());
    assert_eq!(biblio.illisibles(), vec!["casse.json".to_string()]);
}
