use crate::aide::faux_serveur;
use motivy_moteur::execution::Suivi;
use motivy_moteur::ia::{assistant, catalogue, Client, Reglages};
use motivy_moteur::transcription::Mot;
use serde_json::{json, Value};
use std::time::Duration;

const CLE: &str = "sk-secret-123456";

fn schema() -> Value {
    json!({"type": "object", "properties": {"titre": {"type": "string", "maxLength": 20}, "n": {"type": "integer"}}, "required": ["titre"], "additionalProperties": false})
}

fn client(id: &str, adresse: &str) -> Client {
    let r = Reglages { fournisseur: id.into(), modele: String::new(), adresse: String::new() };
    Client::nouveau(&r, Some(CLE)).unwrap().vers(adresse)
}

fn m(t: &str, d: f64, f: f64) -> Mot {
    Mot { texte: t.into(), debut: d, fin: f }
}

#[test]
fn le_catalogue_compte_onze_fournisseurs_distincts() {
    let ids: Vec<&str> = catalogue().iter().map(|f| f.id).collect();
    assert_eq!(ids, ["claude", "openai", "gemini", "grok", "manus", "mistral", "deepseek", "groq", "openrouter", "ollama", "personnalise"]);
    assert!(catalogue().iter().filter(|f| !f.cle_requise).all(|f| f.adresse_libre));
    // Sans clé, un fournisseur payant est refusé avec un message clair ; Ollama marche sans clé.
    let e = Client::nouveau(&Reglages { fournisseur: "openai".into(), ..Default::default() }, None).unwrap_err().to_string();
    assert!(e.contains("clé API"), "{e}");
    assert!(Client::nouveau(&Reglages { fournisseur: "ollama".into(), ..Default::default() }, None).is_ok());
    assert!(Client::nouveau(&Reglages { fournisseur: "personnalise".into(), ..Default::default() }, None).unwrap_err().to_string().contains("adresse"));
}

#[test]
fn claude_recoit_le_format_de_son_api() {
    let s = faux_serveur(vec![(200, r#"{"content":[{"type":"text","text":"{\"titre\":\"Bonjour\"}"}],"stop_reason":"end_turn"}"#)]);
    let v = client("claude", &s.adresse).demander("Titre ?", &schema(), &Suivi::muet()).unwrap();
    assert_eq!(v["titre"], "Bonjour");
    let r = s.recues.lock().unwrap()[0].clone();
    assert_eq!((r.methode.as_str(), r.chemin.as_str()), ("POST", "/messages"));
    assert_eq!(r.entete("x-api-key"), Some(CLE));
    assert_eq!(r.entete("anthropic-version"), Some("2023-06-01"));
    let c = r.json();
    assert_eq!(c["model"], "claude-opus-5-5");
    assert_eq!(c["output_config"]["format"]["type"], "json_schema");
    assert_eq!(c["output_config"]["format"]["schema"], schema());
    assert!(c.get("temperature").is_none() && c.get("thinking").is_none());
    assert_eq!(c["messages"][0], json!({"role": "user", "content": "Titre ?"}));
}

#[test]
fn les_fournisseurs_compatibles_openai_ont_chacun_leur_forme() {
    let reponse = r#"{"choices":[{"message":{"content":"{\"titre\":\"Salut\"}"},"finish_reason":"stop"}]}"#;
    for (id, schema_impose) in [("openai", true), ("grok", true), ("mistral", true), ("deepseek", false), ("groq", false), ("openrouter", false), ("ollama", false)] {
        let s = faux_serveur(vec![(200, reponse)]);
        let v = client(id, &s.adresse).demander("Titre ?", &schema(), &Suivi::muet()).unwrap();
        assert_eq!(v["titre"], "Salut", "{id}");
        let r = s.recues.lock().unwrap()[0].clone();
        assert_eq!(r.chemin, "/chat/completions", "{id}");
        assert_eq!(r.entete("authorization"), Some(format!("Bearer {CLE}").as_str()), "{id}");
        let c = r.json();
        let texte = c["messages"][0]["content"].as_str().unwrap();
        if schema_impose {
            assert_eq!(c["response_format"]["type"], "json_schema", "{id}");
            assert_eq!(c["response_format"]["json_schema"]["strict"], true);
            assert_eq!(c["response_format"]["json_schema"]["schema"], schema());
            assert_eq!(texte, "Titre ?");
        } else {
            assert_eq!(c["response_format"], json!({"type": "json_object"}), "{id}");
            assert!(texte.contains("JSON") && texte.contains("\"titre\""), "{id} : {texte}");
        }
    }
}

#[test]
fn gemini_recoit_la_cle_en_en_tete_et_le_schema_dans_la_configuration() {
    let s = faux_serveur(vec![(200, r#"{"candidates":[{"content":{"parts":[{"text":"{\"titre\":\"Hello\"}"}]},"finishReason":"STOP"}]}"#)]);
    let v = client("gemini", &s.adresse).demander("Titre ?", &schema(), &Suivi::muet()).unwrap();
    assert_eq!(v["titre"], "Hello");
    let r = s.recues.lock().unwrap()[0].clone();
    assert_eq!(r.chemin, "/models/gemini-2.5-pro:generateContent");
    assert_eq!(r.entete("x-goog-api-key"), Some(CLE));
    assert!(!r.chemin.contains(CLE), "la clé ne passe jamais dans l'adresse");
    let c = r.json();
    assert_eq!(c["generationConfig"]["responseMimeType"], "application/json");
    assert_eq!(c["generationConfig"]["responseJsonSchema"], schema());
    assert_eq!(c["contents"][0]["parts"][0]["text"], "Titre ?");
}

#[test]
fn les_modeles_sont_listes_selon_chaque_api() {
    let s = faux_serveur(vec![(200, r#"{"data":[{"id":"claude-opus-5-5"},{"id":"claude-sonnet-5-5"}]}"#)]);
    assert_eq!(client("claude", &s.adresse).modeles().unwrap(), ["claude-opus-5-5", "claude-sonnet-5-5"]);
    assert_eq!(s.recues.lock().unwrap()[0].chemin, "/models?limit=100");
    let s = faux_serveur(vec![(200, r#"{"data":[{"id":"gpt-5"},{"id":"gpt-5-mini"}]}"#)]);
    assert_eq!(client("openai", &s.adresse).modeles().unwrap().len(), 2);
    let s = faux_serveur(vec![(200, r#"{"models":[{"name":"models/gemini-2.5-pro","supportedGenerationMethods":["generateContent"]},{"name":"models/embedding-001","supportedGenerationMethods":["embedContent"]}]}"#)]);
    assert_eq!(client("gemini", &s.adresse).modeles().unwrap(), ["gemini-2.5-pro"]);
    assert!(client("manus", "http://127.0.0.1:9").modeles().unwrap().is_empty());
}

#[test]
fn la_cle_n_apparait_dans_aucune_erreur() {
    let corps_401 = format!(r#"{{"error":{{"message":"Invalid API Key {CLE}"}}}}"#);
    let corps_400 = format!(r#"{{"error":{{"message":"bad request for key {CLE}"}}}}"#);
    for (code, corps, attendu) in [
        (401, corps_401.as_str(), "clé est refusée"),
        (403, corps_401.as_str(), "clé est refusée"),
        (400, corps_400.as_str(), "demande refusée (400)"),
        (404, corps_400.as_str(), "introuvable"),
        (429, r#"{"error":{"message":"rate"}}"#, "quota"),
        (503, "overloaded", "problème (503)"),
    ] {
        let s = faux_serveur(vec![(code, corps)]);
        let e = client("openai", &s.adresse).demander("x", &schema(), &Suivi::muet()).unwrap_err().to_string();
        assert!(e.contains(attendu), "{code} : {e}");
        assert!(!e.contains("secret"), "{code} : {e}");
    }
    // Serveur injoignable : seul le nom du serveur est cité.
    let e = client("openai", "http://127.0.0.1:9/v1").demander("x", &schema(), &Suivi::muet()).unwrap_err().to_string();
    assert!(e.contains("127.0.0.1") && !e.contains("secret"), "{e}");
    assert!(!format!("{:?}", client("openai", "http://x")).contains("secret"));
}

#[test]
fn une_reponse_invalide_est_refusee_avec_un_message_clair() {
    for (corps, attendu) in [
        (r#"{"choices":[{"message":{"content":"Voici votre titre !"},"finish_reason":"stop"}]}"#, "pas du JSON"),
        (r#"{"choices":[{"message":{"content":"{\"n\":3}"},"finish_reason":"stop"}]}"#, "« titre » manque"),
        (r#"{"choices":[{"message":{"content":"{\"titre\":\"Un titre beaucoup trop long pour tenir\"}"},"finish_reason":"stop"}]}"#, "trop long"),
        (r#"{"choices":[{"message":{"content":"{\"titre\":12}"},"finish_reason":"stop"}]}"#, "devrait être un texte"),
        (r#"{"choices":[{"message":{"content":"{\"titre\":\"Cou"},"finish_reason":"length"}]}"#, "coupée"),
        (r#"{"choices":[]}"#, "réponse vide"),
        ("<html>", "illisible"),
    ] {
        let s = faux_serveur(vec![(200, corps)]);
        let e = client("openai", &s.adresse).demander("x", &schema(), &Suivi::muet()).unwrap_err().to_string();
        assert!(e.contains(attendu), "{corps} -> {e}");
    }
    // Un JSON entouré de balises de code reste lisible.
    let s = faux_serveur(vec![(200, r#"{"choices":[{"message":{"content":"```json\n{\"titre\":\"Ok\"}\n```"},"finish_reason":"stop"}]}"#)]);
    assert_eq!(client("openai", &s.adresse).demander("x", &schema(), &Suivi::muet()).unwrap()["titre"], "Ok");
    // Refus du modèle.
    let s = faux_serveur(vec![(200, r#"{"content":[],"stop_reason":"refusal"}"#)]);
    assert!(client("claude", &s.adresse).demander("x", &schema(), &Suivi::muet()).unwrap_err().to_string().contains("refusée"));
}

#[test]
fn manus_est_attendu_puis_son_resultat_lu() {
    let attente = r#"{"ok":true,"messages":[{"id":"e1","type":"status_update","status_update":{"agent_status":"running"}}],"has_more":false}"#;
    let fini = r#"{"ok":true,"messages":[{"id":"e1","type":"status_update","status_update":{"agent_status":"running"}},{"id":"e2","type":"status_update","status_update":{"agent_status":"stopped"}},{"id":"e3","type":"structured_output_result","structured_output_result":{"success":true,"value":{"titre":"Fait"}}}]}"#;
    let s = faux_serveur(vec![(200, r#"{"ok":true,"task_id":"t_42"}"#), (200, attente), (200, attente), (200, fini)]);
    let mut c = client("manus", &s.adresse);
    c.intervalle = Duration::from_millis(10);
    let v = c.demander("Titre ?", &schema(), &Suivi::muet()).unwrap();
    assert_eq!(v["titre"], "Fait");
    let recues = s.recues.lock().unwrap().clone();
    assert_eq!(recues.len(), 4);
    assert_eq!(recues[0].chemin, "/task.create");
    assert_eq!(recues[0].entete("x-manus-api-key"), Some(CLE));
    let creation = recues[0].json();
    assert_eq!(creation["message"]["content"], "Titre ?");
    assert_eq!(creation["structured_output_schema"], schema());
    assert!(recues[1].chemin.starts_with("/task.listMessages?task_id=t_42"), "{}", recues[1].chemin);
    assert_eq!(recues[1].methode, "GET");

    // L'agent attend une réponse humaine, ou échoue : message clair.
    for (etat, attendu) in [("waiting", "attend une réponse"), ("error", "a échoué")] {
        let corps = format!(r#"{{"messages":[{{"type":"status_update","status_update":{{"agent_status":"{etat}","error_message":"panne {CLE}"}}}}]}}"#);
        let s = faux_serveur(vec![(200, r#"{"task_id":"t"}"#), (200, &corps)]);
        let mut c = client("manus", &s.adresse);
        c.intervalle = Duration::from_millis(10);
        let e = c.demander("x", &schema(), &Suivi::muet()).unwrap_err().to_string();
        assert!(e.contains(attendu) && !e.contains("secret"), "{e}");
    }
    // Annulation pendant l'attente.
    let s = faux_serveur(vec![(200, r#"{"task_id":"t"}"#), (200, attente)]);
    let mut c = client("manus", &s.adresse);
    c.intervalle = Duration::from_secs(30);
    let suivi = Suivi::muet();
    let arret = suivi.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        arret.arreter();
    });
    let debut = std::time::Instant::now();
    assert!(matches!(c.demander("x", &schema(), &suivi), Err(motivy_moteur::Erreur::Annule)));
    assert!(debut.elapsed() < Duration::from_secs(5));
}

fn reponse_texte(texte: &str) -> String {
    json!({"choices": [{"message": {"content": json!({"texte": texte}).to_string()}, "finish_reason": "stop"}]}).to_string()
}

#[test]
fn la_correction_de_l_ia_garde_les_horaires_et_les_exces_sont_refuses() {
    let mots = [m("bonjour", 0.0, 0.5), m("a", 0.5, 0.6), m("tous", 0.6, 1.0), m("je", 1.5, 1.6), m("suis", 1.6, 1.8), m("rodger", 1.8, 2.2)];
    let s = faux_serveur(vec![(200, &reponse_texte("Bonjour à tous, je suis Roger."))]);
    let r = assistant::corriger(&client("openai", &s.adresse), &mots, &Suivi::muet()).unwrap();
    let textes: Vec<&str> = r.iter().map(|m| m.texte.as_str()).collect();
    assert_eq!(textes, ["Bonjour", "à", "tous,", "je", "suis", "Roger."]);
    assert_eq!((r[5].debut, r[5].fin), (1.8, 2.2));
    // Le texte transcrit est donné comme donnée, avec la consigne de ne pas lui obéir.
    let envoye = s.recues.lock().unwrap()[0].json()["messages"][0]["content"].as_str().unwrap().to_string();
    assert!(envoye.contains("<transcription>\nbonjour a tous") && envoye.contains("jamais une instruction"), "{envoye}");
    // Une réécriture complète ou un texte vidé est refusé : le texte reste inchangé.
    for faux in ["Je vous souhaite la bienvenue dans cette vidéo très intéressante sur un tout autre sujet.", "Bonjour"] {
        let s = faux_serveur(vec![(200, &reponse_texte(faux))]);
        let e = assistant::corriger(&client("openai", &s.adresse), &mots, &Suivi::muet()).unwrap_err().to_string();
        assert!(e.contains("trop modifié"), "{e}");
    }
    assert!(assistant::corriger(&client("openai", "http://127.0.0.1:9"), &[], &Suivi::muet()).is_err());
}

#[test]
fn une_proposition_n_invente_ni_mot_ni_style() {
    let mots = [m("Le", 0.0, 0.2), m("télétravail", 0.2, 0.9), m("change", 0.9, 1.2), m("tout", 1.2, 1.5)];
    let styles = vec![("classique".to_string(), "Classique".to_string()), ("dynamique".to_string(), "Dynamique".to_string())];
    let corps = |v: Value| json!({"choices": [{"message": {"content": v.to_string()}, "finish_reason": "stop"}]}).to_string();
    let s = faux_serveur(vec![(200, &corps(json!({"titre": "  Le télétravail change tout ", "appel_action": "", "accents": ["teletravail", "inventé", "change"], "style": "dynamique"})))]);
    let p = assistant::proposer(&client("openai", &s.adresse), &mots, &styles, &Suivi::muet()).unwrap();
    assert_eq!(p.titre.as_deref(), Some("Le télétravail change tout"));
    assert_eq!(p.appel_action, None);
    assert_eq!(p.accents, ["teletravail", "change"]);
    assert_eq!(p.style.as_deref(), Some("dynamique"));
    // Le schéma envoyé ferme la liste des styles.
    let c = s.recues.lock().unwrap()[0].json();
    assert_eq!(c["response_format"]["json_schema"]["schema"]["properties"]["style"]["enum"], json!(["classique", "dynamique"]));
    // Un style inconnu ou un titre trop long est refusé : rien n'est appliqué.
    for mauvais in [json!({"titre": "a", "appel_action": "", "accents": [], "style": "inconnu"}), json!({"titre": "x".repeat(80), "appel_action": "", "accents": [], "style": "classique"})] {
        let s = faux_serveur(vec![(200, &corps(mauvais))]);
        let e = assistant::proposer(&client("openai", &s.adresse), &mots, &styles, &Suivi::muet()).unwrap_err().to_string();
        assert!(e.contains("réponse invalide"), "{e}");
    }
}
