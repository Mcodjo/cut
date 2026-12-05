//! Client commun à tous les fournisseurs : une consigne et un schéma JSON en entrée, une valeur vérifiée en sortie.
//!
//! La clé vient du coffre au moment de l'appel. Elle n'est ni enregistrée, ni écrite dans un message d'erreur.

use super::fournisseurs::{trouver, Fournisseur, Protocole, SortieJson};
use crate::erreur::{Erreur, Resultat};
use crate::execution::Suivi;
use crate::reseau::{envoyer, hote, Reponse, Requete};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

const VERSION_ANTHROPIC: &str = "2023-06-01";
const SORTIE_MAX: u32 = 8000;
/// Un agent comme Manus peut travailler longtemps : on attend au plus ce délai.
const ATTENTE_AGENT: Duration = Duration::from_secs(900);

/// Réglages de l'IA. La clé n'en fait jamais partie.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    pub fournisseur: String,
    pub modele: String,
    /// Adresse du serveur, pour Ollama et les adresses personnalisées.
    pub adresse: String,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages { fournisseur: "claude".into(), modele: String::new(), adresse: String::new() }
    }
}

pub struct Client {
    fournisseur: &'static Fournisseur,
    adresse: String,
    modele: String,
    cle: Option<String>,
    delai: Duration,
    /// Pause entre deux consultations d'un agent asynchrone.
    pub intervalle: Duration,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client").field("fournisseur", &self.fournisseur.id).field("modele", &self.modele).finish_non_exhaustive()
    }
}

impl Client {
    pub fn nouveau(r: &Reglages, cle: Option<&str>) -> Resultat<Client> {
        let f = trouver(&r.fournisseur).ok_or_else(|| Erreur::Message(format!("Fournisseur d'IA inconnu : « {} ».", r.fournisseur)))?;
        let cle = cle.map(str::trim).filter(|c| !c.is_empty()).map(String::from);
        if f.cle_requise && cle.is_none() {
            return Err(Erreur::Message(format!("{} demande une clé API. Ajoutez-la dans Réglages.", f.nom)));
        }
        let adresse = if f.adresse_libre && !r.adresse.trim().is_empty() { r.adresse.trim().trim_end_matches('/').to_string() } else { f.adresse.to_string() };
        if adresse.is_empty() {
            return Err(Erreur::Message(format!("{} demande l'adresse du serveur. Ajoutez-la dans Réglages.", f.nom)));
        }
        if !(adresse.starts_with("https://") || adresse.starts_with("http://")) {
            return Err(Erreur::nouvelle("L'adresse du serveur d'IA doit commencer par https:// ou http://."));
        }
        let modele = if r.modele.trim().is_empty() { f.modele.to_string() } else { r.modele.trim().to_string() };
        Ok(Client { fournisseur: f, adresse, modele, cle, delai: Duration::from_secs(180), intervalle: Duration::from_secs(5) })
    }

    /// Envoie les demandes à une autre adresse (serveur d'essai, passerelle d'entreprise).
    pub fn vers(mut self, adresse: impl Into<String>) -> Client {
        self.adresse = adresse.into().trim_end_matches('/').to_string();
        self
    }

    pub fn fournisseur(&self) -> &'static Fournisseur {
        self.fournisseur
    }

    /// Retire la clé de tout texte qui pourrait être montré.
    fn masquer(&self, texte: &str) -> String {
        match &self.cle {
            Some(c) if c.len() >= 6 => texte.replace(c.as_str(), "***"),
            _ => texte.to_string(),
        }
    }

    fn requete(&self, methode: &'static str, chemin: &str) -> Requete {
        let url = format!("{}{chemin}", self.adresse);
        let r = Requete::nouvelle(methode, url).delai(self.delai);
        let Some(cle) = &self.cle else { return r };
        match self.fournisseur.protocole {
            Protocole::Anthropic => r.entete("x-api-key", cle.as_str()).entete("anthropic-version", VERSION_ANTHROPIC),
            Protocole::Gemini => r.entete("x-goog-api-key", cle.as_str()),
            Protocole::Manus => r.entete("x-manus-api-key", cle.as_str()),
            Protocole::OpenAi => r.entete("Authorization", format!("Bearer {cle}")),
        }
    }

    /// Message compréhensible pour une réponse en échec, sans la clé.
    fn refus(&self, r: &Reponse) -> Erreur {
        let nom = self.fournisseur.nom;
        let detail = detail_erreur(&r.corps).map(|d| self.masquer(&d));
        let texte = match r.statut {
            401 | 403 => format!("{nom} : la clé est refusée. Vérifiez-la dans Réglages."),
            404 => format!("{nom} : modèle ou adresse introuvable{}.", detail.map(|d| format!(" ({d})")).unwrap_or_default()),
            408 | 504 => format!("{nom} : le serveur met trop de temps à répondre."),
            413 => format!("{nom} : la demande est trop grosse."),
            429 => {
                let attente = r.reessayer_apres.map(|s| format!(" Réessayez dans {} s.", s.ceil() as u64)).unwrap_or_default();
                format!("{nom} : quota ou limite de requêtes dépassé.{attente}")
            }
            500..=599 => format!("{nom} : le service a un problème ({}). Réessayez plus tard.", r.statut),
            s => format!("{nom} : demande refusée ({s}){}.", detail.map(|d| format!(" : {d}")).unwrap_or_default()),
        };
        Erreur::Message(texte)
    }

    fn appeler(&self, r: Requete) -> Resultat<Value> {
        let reponse = envoyer(&r).map_err(|e| match e {
            Erreur::Message(m) => Erreur::Message(self.masquer(&m)),
            autre => autre,
        })?;
        if !(200..300).contains(&reponse.statut) {
            return Err(self.refus(&reponse));
        }
        serde_json::from_str(&reponse.corps).map_err(|_| Erreur::Message(format!("{} : réponse illisible.", self.fournisseur.nom)))
    }

    /// Modèles proposés par le fournisseur, du plus récent au plus ancien quand il le dit.
    pub fn modeles(&self) -> Resultat<Vec<String>> {
        if self.fournisseur.protocole == Protocole::Manus {
            return Ok(Vec::new());
        }
        let chemin = match self.fournisseur.protocole {
            Protocole::Gemini => "/models?pageSize=200",
            Protocole::Anthropic => "/models?limit=100",
            _ => "/models",
        };
        let v = self.appeler(self.requete("GET", chemin))?;
        let mut noms: Vec<String> = match self.fournisseur.protocole {
            Protocole::Gemini => v["models"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|m| m["supportedGenerationMethods"].as_array().is_none_or(|a| a.iter().any(|x| x == "generateContent")))
                .filter_map(|m| Some(m["name"].as_str()?.trim_start_matches("models/").to_string()))
                .collect(),
            _ => v["data"].as_array().into_iter().flatten().filter_map(|m| Some(m["id"].as_str()?.to_string())).collect(),
        };
        noms.dedup();
        Ok(noms)
    }

    /// Pose une question et rend la valeur JSON demandée, vérifiée contre le schéma.
    pub fn demander(&self, consigne: &str, schema: &Value, suivi: &Suivi) -> Resultat<Value> {
        suivi.verifier()?;
        let brut = match self.fournisseur.protocole {
            Protocole::Manus => return self.demander_a_manus(consigne, schema, suivi),
            Protocole::Anthropic => self.demander_a_claude(consigne, schema)?,
            Protocole::OpenAi => self.demander_compatible(consigne, schema)?,
            Protocole::Gemini => self.demander_a_gemini(consigne, schema)?,
        };
        suivi.verifier()?;
        let valeur = lire_json(&brut).ok_or_else(|| Erreur::Message(format!("{} : la réponse n'est pas du JSON valide.", self.fournisseur.nom)))?;
        valider(&valeur, schema).map_err(|e| Erreur::Message(format!("{} : réponse invalide ({e}).", self.fournisseur.nom)))?;
        Ok(valeur)
    }

    fn demander_a_claude(&self, consigne: &str, schema: &Value) -> Resultat<String> {
        // Pas de température ni de préremplissage : les modèles récents les refusent.
        let corps = json!({
            "model": self.modele,
            "max_tokens": SORTIE_MAX,
            "messages": [{"role": "user", "content": consigne}],
            "output_config": {"format": {"type": "json_schema", "schema": schema}},
        });
        let v = self.appeler(self.requete("POST", "/messages").json(&corps))?;
        if v["stop_reason"] == "refusal" {
            return Err(Erreur::Message(format!("{} : la demande a été refusée par le modèle.", self.fournisseur.nom)));
        }
        let texte: String = v["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect();
        if v["stop_reason"] == "max_tokens" {
            return Err(Erreur::Message(format!("{} : la réponse a été coupée, elle est trop longue.", self.fournisseur.nom)));
        }
        Ok(texte)
    }

    fn demander_compatible(&self, consigne: &str, schema: &Value) -> Resultat<String> {
        let (format, texte) = match self.fournisseur.sortie {
            SortieJson::Schema => (
                json!({"type": "json_schema", "json_schema": {"name": "reponse", "strict": true, "schema": schema}}),
                consigne.to_string(),
            ),
            SortieJson::Objet => (
                json!({"type": "json_object"}),
                format!("{consigne}\n\nRéponds uniquement par un objet JSON qui respecte ce schéma JSON :\n{schema}"),
            ),
        };
        let corps = json!({
            "model": self.modele,
            "messages": [{"role": "user", "content": texte}],
            "response_format": format,
        });
        let v = self.appeler(self.requete("POST", "/chat/completions").json(&corps))?;
        let choix = &v["choices"][0];
        if choix["finish_reason"] == "length" {
            return Err(Erreur::Message(format!("{} : la réponse a été coupée, elle est trop longue.", self.fournisseur.nom)));
        }
        choix["message"]["content"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| Erreur::Message(format!("{} : réponse vide.", self.fournisseur.nom)))
    }

    fn demander_a_gemini(&self, consigne: &str, schema: &Value) -> Resultat<String> {
        let corps = json!({
            "contents": [{"role": "user", "parts": [{"text": consigne}]}],
            "generationConfig": {"responseMimeType": "application/json", "responseJsonSchema": schema},
        });
        let chemin = format!("/models/{}:generateContent", self.modele);
        let v = self.appeler(self.requete("POST", &chemin).json(&corps))?;
        let candidat = &v["candidates"][0];
        if v["promptFeedback"]["blockReason"].is_string() || candidat["finishReason"] == "SAFETY" {
            return Err(Erreur::Message(format!("{} : la demande a été bloquée par ses filtres.", self.fournisseur.nom)));
        }
        let texte: String = candidat["content"]["parts"].as_array().into_iter().flatten().filter_map(|p| p["text"].as_str()).collect();
        if texte.is_empty() {
            return Err(Erreur::Message(format!("{} : réponse vide.", self.fournisseur.nom)));
        }
        Ok(texte)
    }

    /// Manus travaille en tâche : on la crée, puis on consulte ses événements jusqu'au résultat.
    fn demander_a_manus(&self, consigne: &str, schema: &Value, suivi: &Suivi) -> Resultat<Value> {
        let nom = self.fournisseur.nom;
        let corps = json!({"message": {"content": consigne}, "structured_output_schema": schema});
        let v = self.appeler(self.requete("POST", "/task.create").json(&corps))?;
        let tache = v["task_id"].as_str().ok_or_else(|| Erreur::Message(format!("{nom} : la tâche n'a pas été créée.")))?.to_string();
        let debut = std::time::Instant::now();
        let mut sans_resultat = 0;
        loop {
            suivi.verifier()?;
            if debut.elapsed() > ATTENTE_AGENT {
                return Err(Erreur::Message(format!("{nom} : l'agent met trop de temps. Réessayez plus tard.")));
            }
            let chemin = format!("/task.listMessages?task_id={tache}&order=asc&limit=200");
            let v = self.appeler(self.requete("GET", &chemin))?;
            let evenements = v["messages"].as_array().cloned().unwrap_or_default();
            if let Some(r) = evenements.iter().find(|e| e["type"] == "structured_output_result") {
                let sortie = &r["structured_output_result"];
                if sortie["success"] == false {
                    return Err(Erreur::Message(format!("{nom} : l'agent n'a pas pu fournir le résultat demandé.")));
                }
                let valeur = sortie["value"].clone();
                valider(&valeur, schema).map_err(|e| Erreur::Message(format!("{nom} : réponse invalide ({e}).")))?;
                return Ok(valeur);
            }
            let etat = evenements.iter().rev().find(|e| e["type"] == "status_update").map(|e| &e["status_update"]);
            match etat.and_then(|s| s["agent_status"].as_str()) {
                Some("error") => {
                    let detail = etat.and_then(|s| s["error_message"].as_str()).map(|d| self.masquer(d)).unwrap_or_default();
                    return Err(Erreur::Message(format!("{nom} : la tâche a échoué. {detail}").trim().to_string()));
                }
                Some("waiting") => {
                    return Err(Erreur::Message(format!("{nom} : l'agent attend une réponse dans Manus. Ouvrez la tâche pour continuer.")));
                }
                Some("stopped") => {
                    // Le résultat arrive juste après l'arrêt : on laisse quelques consultations.
                    sans_resultat += 1;
                    if sans_resultat > 5 {
                        return Err(Erreur::Message(format!("{nom} : la tâche est finie sans résultat exploitable.")));
                    }
                }
                _ => {}
            }
            attendre(self.intervalle, suivi)?;
        }
    }
}

/// Attend en restant à l'écoute d'un arrêt.
fn attendre(duree: Duration, suivi: &Suivi) -> Resultat<()> {
    let fin = std::time::Instant::now() + duree;
    while std::time::Instant::now() < fin {
        suivi.verifier()?;
        std::thread::sleep(Duration::from_millis(25).min(duree));
    }
    Ok(())
}

/// Texte d'erreur d'un fournisseur, quelle que soit la forme de sa réponse.
fn detail_erreur(corps: &str) -> Option<String> {
    let v: Value = serde_json::from_str(corps).ok()?;
    let m = v["error"]["message"].as_str().or_else(|| v["error"].as_str()).or_else(|| v["message"].as_str()).or_else(|| v["detail"].as_str())?;
    Some(m.chars().take(200).collect())
}

/// Lit un JSON même entouré de texte ou de balises de code.
pub fn lire_json(texte: &str) -> Option<Value> {
    let t = texte.trim();
    if let Ok(v) = serde_json::from_str(t) {
        return Some(v);
    }
    let sans_code = t.trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
    if let Ok(v) = serde_json::from_str(sans_code) {
        return Some(v);
    }
    let (a, b) = (t.find('{')?, t.rfind('}')?);
    serde_json::from_str(&t[a..=b]).ok()
}

/// Vérifie une valeur contre les parties du schéma que Motivy emploie : type, champs obligatoires,
/// choix fermés, longueurs et éléments de liste.
pub fn valider(valeur: &Value, schema: &Value) -> Result<(), String> {
    valider_a(valeur, schema, "réponse")
}

fn valider_a(valeur: &Value, schema: &Value, chemin: &str) -> Result<(), String> {
    if let Some(choix) = schema["enum"].as_array() {
        if !choix.contains(valeur) {
            return Err(format!("{chemin} n'est pas une valeur permise"));
        }
    }
    match schema["type"].as_str() {
        Some("object") => {
            let o = valeur.as_object().ok_or_else(|| format!("{chemin} devrait être un objet"))?;
            for requis in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                if !o.contains_key(requis) {
                    return Err(format!("« {requis} » manque"));
                }
            }
            for (nom, sous) in schema["properties"].as_object().into_iter().flatten() {
                if let Some(v) = o.get(nom) {
                    valider_a(v, sous, nom)?;
                }
            }
        }
        Some("array") => {
            let a = valeur.as_array().ok_or_else(|| format!("{chemin} devrait être une liste"))?;
            if schema["maxItems"].as_u64().is_some_and(|m| a.len() as u64 > m) {
                return Err(format!("{chemin} a trop d'éléments"));
            }
            for v in a {
                valider_a(v, &schema["items"], chemin)?;
            }
        }
        Some("string") => {
            let s = valeur.as_str().ok_or_else(|| format!("{chemin} devrait être un texte"))?;
            if schema["maxLength"].as_u64().is_some_and(|m| s.chars().count() as u64 > m) {
                return Err(format!("{chemin} est trop long"));
            }
        }
        Some("number") | Some("integer") if !valeur.is_number() => return Err(format!("{chemin} devrait être un nombre")),
        Some("boolean") if !valeur.is_boolean() => return Err(format!("{chemin} devrait être oui ou non")),
        _ => {}
    }
    Ok(())
}

/// Adresse du serveur, pour les messages.
pub fn serveur(r: &Reglages) -> String {
    trouver(&r.fournisseur).map(|f| if f.adresse_libre && !r.adresse.is_empty() { hote(&r.adresse) } else { hote(f.adresse) }).unwrap_or_default()
}
