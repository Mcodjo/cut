//! Requêtes HTTPS. Un seul endroit pour les délais, le proxy et des messages d'erreur qui ne montrent
//! jamais la clé : seul le nom du serveur apparaît.

use crate::erreur::{Erreur, Resultat};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Requete {
    pub methode: &'static str,
    pub url: String,
    pub entetes: Vec<(String, String)>,
    pub corps: Vec<u8>,
    pub delai: Duration,
}

#[derive(Clone, Debug)]
pub struct Reponse {
    pub statut: u16,
    pub corps: String,
    /// Délai demandé par le serveur avant de réessayer, en secondes.
    pub reessayer_apres: Option<f64>,
}

impl Requete {
    pub fn nouvelle(methode: &'static str, url: impl Into<String>) -> Requete {
        Requete { methode, url: url.into(), entetes: Vec::new(), corps: Vec::new(), delai: Duration::from_secs(120) }
    }

    pub fn entete(mut self, nom: &str, valeur: impl Into<String>) -> Requete {
        self.entetes.push((nom.to_string(), valeur.into()));
        self
    }

    pub fn json(self, corps: &serde_json::Value) -> Requete {
        let mut r = self.entete("content-type", "application/json");
        r.corps = corps.to_string().into_bytes();
        r
    }

    pub fn delai(mut self, delai: Duration) -> Requete {
        self.delai = delai;
        self
    }
}

/// Nom du serveur d'une adresse, sans chemin ni paramètres.
pub fn hote(url: &str) -> String {
    let sans_schema = url.split_once("://").map_or(url, |(_, r)| r);
    let hote = sans_schema.split(['/', '?', '#']).next().unwrap_or("");
    hote.rsplit('@').next().unwrap_or(hote).to_string()
}

fn agent(delai: Duration) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(delai))
        .http_status_as_error(false)
        .user_agent(concat!("motivy/", env!("CARGO_PKG_VERSION")));
    #[cfg(windows)]
    let config = config.tls_config(
        ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build(),
    );
    config.build().new_agent()
}

pub fn envoyer(r: &Requete) -> Resultat<Reponse> {
    let serveur = hote(&r.url);
    let mut construite = ureq::http::Request::builder().method(r.methode).uri(r.url.as_str());
    for (nom, valeur) in &r.entetes {
        construite = construite.header(nom.as_str(), valeur.as_str());
    }
    let requete = construite
        .body(r.corps.as_slice())
        .map_err(|_| Erreur::Message(format!("Adresse refusée pour {serveur}.")))?;
    let mut reponse = agent(r.delai).run(requete).map_err(|e| expliquer(&serveur, e))?;
    let statut = reponse.status().as_u16();
    let reessayer_apres = reponse
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<f64>().ok());
    let corps = reponse
        .body_mut()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| expliquer(&serveur, e))?;
    Ok(Reponse { statut, corps, reessayer_apres })
}

fn expliquer(serveur: &str, e: ureq::Error) -> Erreur {
    let cause = match e {
        ureq::Error::Timeout(_) => "le serveur met trop de temps à répondre",
        ureq::Error::HostNotFound => "serveur introuvable, vérifiez la connexion internet ou l'adresse",
        ureq::Error::ConnectionFailed | ureq::Error::Io(_) => "connexion impossible, vérifiez la connexion internet",
        ureq::Error::BodyExceedsLimit(_) => "réponse trop grosse",
        ureq::Error::BadUri(_) | ureq::Error::Http(_) => "adresse invalide",
        ureq::Error::ConnectProxyFailed(_) | ureq::Error::InvalidProxyUrl => "le proxy refuse la connexion",
        _ => "échange impossible avec le serveur",
    };
    Erreur::Message(format!("{serveur} : {cause}."))
}

/// Corps multipart pour envoyer un fichier, avec sa frontière.
pub fn multipart(champs: &[(&str, &str)], fichier: (&str, &str, &[u8])) -> (String, Vec<u8>) {
    let frontiere = format!("motivy{:016x}", fichier.2.len() as u64 ^ 0x5eed_cafe_f00d);
    let mut corps = Vec::new();
    for (nom, valeur) in champs {
        corps.extend_from_slice(
            format!("--{frontiere}\r\nContent-Disposition: form-data; name=\"{nom}\"\r\n\r\n{valeur}\r\n").as_bytes(),
        );
    }
    let (nom_fichier, type_mime, octets) = fichier;
    corps.extend_from_slice(
        format!(
            "--{frontiere}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{nom_fichier}\"\r\nContent-Type: {type_mime}\r\n\r\n"
        )
        .as_bytes(),
    );
    corps.extend_from_slice(octets);
    corps.extend_from_slice(format!("\r\n--{frontiere}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={frontiere}"), corps)
}
