//! Styles de montage : format JSON, validation et bibliothèque.
//!
//! Le format reprend celui de l'application actuelle et y ajoute des réglages facultatifs.
//! Un style s'ouvre donc dans les deux applications.

use crate::erreur::{Contexte, Erreur, Resultat};
use crate::texte::identifiant;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Styles fournis, dans l'ordre d'affichage.
pub const IDS_SYSTEME: [&str; 9] =
    ["classique", "dynamique", "recit", "epure", "tutoriel", "podcast", "promo", "vlog", "cinematique"];

const FOURNIS: [(&str, &str); 9] = [
    ("classique", include_str!("../styles/classique.json")),
    ("dynamique", include_str!("../styles/dynamique.json")),
    ("recit", include_str!("../styles/recit.json")),
    ("epure", include_str!("../styles/epure.json")),
    ("tutoriel", include_str!("../styles/tutoriel.json")),
    ("podcast", include_str!("../styles/podcast.json")),
    ("promo", include_str!("../styles/promo.json")),
    ("vlog", include_str!("../styles/vlog.json")),
    ("cinematique", include_str!("../styles/cinematique.json")),
];

/// Polices livrées avec l'application.
pub const POLICES: [&str; 8] = [
    "Poppins",
    "Poppins ExtraBold",
    "Poppins Black",
    "Plus Jakarta Sans",
    "Geist",
    "Fredoka",
    "Instrument Serif",
    "IBM Plex Mono",
];

const TAILLE_MAX_FICHIER: u64 = 200_000;

/// Déclare une liste fermée de choix : type, noms JSON et liste des noms.
macro_rules! choix {
    ($nom:ident { $($variante:ident = $json:literal),+ $(,)? } defaut $defaut:ident) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $nom { $(#[serde(rename = $json)] $variante),+ }
        impl $nom { pub const NOMS: &'static [&'static str] = &[$($json),+]; }
        impl Default for $nom { fn default() -> Self { $nom::$defaut } }
    };
}

choix!(Placement { Cou = "cou", Cote = "cote", DeuxCotes = "deux_cotes" } defaut Cou);
choix!(Animation { MotParMot = "mot_par_mot", Ligne = "ligne", Aucune = "aucune" } defaut MotParMot);
choix!(Effets { Sobre = "sobre", Equilibre = "equilibre", Dynamique = "dynamique" } defaut Sobre);
choix!(Etalonnage { Doux = "doux", Marque = "marque", NoirBlanc = "nb", Aucun = "aucun" } defaut Doux);
choix!(Mouvement { Coupe = "coupe", Doux = "doux", Fixe = "fixe" } defaut Coupe);
choix!(Fond { Contour = "contour", Bandeau = "bandeau", Ombre = "ombre" } defaut Contour);
choix!(TypeTransition { Aucune = "aucune", Flash = "flash", Fondu = "fondu", Zoom = "zoom" } defaut Aucune);

/// Un nombre, ou `"auto"` quand l'application choisit.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Auto {
    #[default]
    Auto,
    Valeur(f64),
}

impl Serialize for Auto {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Auto::Auto => s.serialize_str("auto"),
            Auto::Valeur(v) => s.serialize_f64(*v),
        }
    }
}

impl<'de> Deserialize<'de> for Auto {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Value::deserialize(d)?.as_f64().map_or(Auto::Auto, Auto::Valeur))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rythme {
    pub seuil_db: Auto,
    /// Un silence plus court que cela est gardé entier.
    pub pause_min: f64,
    /// Silence laissé dans une phrase, puis entre deux phrases.
    pub garde: [f64; 2],
    pub vitesse: f64,
    pub couper_euh: bool,
    pub couper_reprises: bool,
}

impl Default for Rythme {
    fn default() -> Self {
        Rythme { seuil_db: Auto::Auto, pause_min: 0.2, garde: [0.12, 0.24], vitesse: 1.0, couper_euh: true, couper_reprises: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cadrage {
    pub zoom: [f64; 2],
    pub flou_fond: Auto,
    pub mouvement: Mouvement,
}

impl Default for Cadrage {
    fn default() -> Self {
        Cadrage { zoom: [1.0, 1.26], flou_fond: Auto::Auto, mouvement: Mouvement::Coupe }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SousTitres {
    pub placement: Placement,
    pub mots_par_ligne: u32,
    pub animation: Animation,
    pub police: String,
    /// Hauteur des lettres, pour une image haute de 1920 points.
    pub taille: f64,
    pub couleur: String,
    pub accent: String,
    pub majuscules: bool,
    pub fond: Fond,
    /// Hauteur du texte dans l'image : 0 en haut, 1 en bas.
    pub position: f64,
}

impl Default for SousTitres {
    fn default() -> Self {
        SousTitres {
            placement: Placement::Cou,
            mots_par_ligne: 6,
            animation: Animation::MotParMot,
            police: "Poppins".into(),
            taille: 76.0,
            couleur: "#FFFFFF".into(),
            accent: "#FF5A36".into(),
            majuscules: false,
            fond: Fond::Contour,
            position: 0.62,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transitions {
    #[serde(rename = "type")]
    pub genre: TypeTransition,
    /// Part des fins de phrase qui reçoivent la transition.
    pub frequence: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habillage {
    pub titre_intro: bool,
    pub barre_progression: bool,
    pub appel_action: bool,
    pub logo: bool,
    /// Numérote les étapes annoncées à l'oral (« premièrement », « étape deux »).
    pub etapes: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sonorisation {
    pub sfx_level: Effets,
    /// Réduit le bruit de fond de la prise de son.
    pub bruit_fond: bool,
    pub musique: bool,
    pub volume_musique: f64,
}

impl Default for Sonorisation {
    fn default() -> Self {
        Sonorisation { sfx_level: Effets::Sobre, bruit_fond: true, musique: false, volume_musique: 0.14 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Image {
    pub etalonnage: Etalonnage,
    /// Bandes noires de cinéma en haut et en bas.
    pub bandes: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub id: String,
    pub nom: String,
    pub description: String,
    #[serde(default)]
    pub usage: String,
    #[serde(default)]
    pub rythme: Rythme,
    #[serde(default)]
    pub cadrage: Cadrage,
    #[serde(default)]
    pub sous_titres: SousTitres,
    #[serde(default)]
    pub transitions: Transitions,
    #[serde(default)]
    pub habillage: Habillage,
    #[serde(default)]
    pub son: Sonorisation,
    #[serde(default)]
    pub image: Image,
}

/// Parcourt un style et note toutes les erreurs, avec le nom du réglage en cause.
struct Controle<'a> {
    style: &'a Value,
    erreurs: Vec<String>,
}

impl<'a> Controle<'a> {
    fn valeur(&self, chemin: &str) -> Option<&'a Value> {
        chemin.split('.').try_fold(self.style, |v, cle| v.get(cle)).filter(|v| !v.is_null())
    }

    fn refuser(&mut self, texte: String) {
        self.erreurs.push(texte);
    }

    fn dans(&mut self, chemin: &str, v: Option<&Value>, min: f64, max: f64) {
        match v.map(|v| v.as_f64()) {
            Some(Some(n)) if (min..=max).contains(&n) => {}
            Some(_) => self.refuser(format!("{chemin} doit être un nombre entre {min} et {max}")),
            None => {}
        }
    }

    fn nombre(&mut self, chemin: &str, min: f64, max: f64) {
        self.dans(chemin, self.valeur(chemin), min, max);
    }

    fn auto(&mut self, chemin: &str, min: f64, max: f64) {
        if self.valeur(chemin).and_then(Value::as_str) != Some("auto") {
            self.nombre(chemin, min, max);
        }
    }

    fn couple(&mut self, chemin: &str, min: f64, max: f64, croissant: bool) {
        let Some(v) = self.valeur(chemin) else { return };
        match v.as_array().filter(|a| a.len() == 2) {
            None => self.refuser(format!("{chemin} doit contenir deux nombres")),
            Some(a) => {
                a.iter().for_each(|n| self.dans(chemin, Some(n), min, max));
                if croissant && a[0].as_f64() > a[1].as_f64() {
                    self.refuser(format!("{chemin} : la première valeur doit être la plus petite"));
                }
            }
        }
    }

    fn choix(&mut self, chemin: &str, possibles: &[&str]) {
        if let Some(v) = self.valeur(chemin) {
            if !v.as_str().is_some_and(|s| possibles.contains(&s)) {
                self.refuser(format!("{chemin} doit être l'un de ces choix : {}", possibles.join(", ")));
            }
        }
    }

    fn oui_non(&mut self, chemin: &str) {
        if self.valeur(chemin).is_some_and(|v| !v.is_boolean()) {
            self.refuser(format!("{chemin} doit être true ou false"));
        }
    }

    fn couleur(&mut self, chemin: &str) {
        if let Some(v) = self.valeur(chemin) {
            if !v.as_str().is_some_and(|s| crate::texte::couleur(s).is_some()) {
                self.refuser(format!("{chemin} doit être une couleur comme #FF5A36"));
            }
        }
    }

    fn texte(&mut self, chemin: &str, max: usize, obligatoire: bool) {
        let longueur = self.valeur(chemin).map(|v| v.as_str().map(|s| s.trim().chars().count()));
        match longueur {
            Some(Some(n)) if n <= max && (n > 0 || !obligatoire) => {}
            None if !obligatoire => {}
            _ => self.refuser(format!("{chemin} doit être un texte de 1 à {max} caractères")),
        }
    }
}

/// Toutes les erreurs d'un style, vide s'il est valide.
pub fn erreurs(style: &Value) -> Vec<String> {
    let mut c = Controle { style, erreurs: Vec::new() };
    if !style.is_object() {
        return vec!["le fichier ne décrit pas un style de montage".into()];
    }
    c.texte("id", 64, true);
    c.texte("nom", 60, true);
    c.texte("description", 300, true);
    c.texte("usage", 300, false);
    for bloc in ["rythme", "cadrage", "sous_titres", "transitions", "habillage", "son", "image"] {
        if c.valeur(bloc).is_some_and(|v| !v.is_object()) {
            c.refuser(format!("{bloc} doit être un groupe de réglages"));
        }
    }
    c.auto("rythme.seuil_db", -70.0, -10.0);
    c.nombre("rythme.pause_min", 0.05, 3.0);
    c.couple("rythme.garde", 0.0, 1.0, false);
    c.nombre("rythme.vitesse", 0.5, 2.0);
    c.oui_non("rythme.couper_euh");
    c.oui_non("rythme.couper_reprises");
    c.couple("cadrage.zoom", 1.0, 2.0, true);
    c.auto("cadrage.flou_fond", 0.0, 40.0);
    c.choix("cadrage.mouvement", Mouvement::NOMS);
    c.choix("sous_titres.placement", Placement::NOMS);
    c.nombre("sous_titres.mots_par_ligne", 1.0, 12.0);
    c.choix("sous_titres.animation", Animation::NOMS);
    c.choix("sous_titres.police", &POLICES);
    c.nombre("sous_titres.taille", 24.0, 180.0);
    c.couleur("sous_titres.couleur");
    c.couleur("sous_titres.accent");
    c.oui_non("sous_titres.majuscules");
    c.choix("sous_titres.fond", Fond::NOMS);
    c.nombre("sous_titres.position", 0.05, 0.95);
    c.choix("transitions.type", TypeTransition::NOMS);
    c.nombre("transitions.frequence", 0.0, 1.0);
    for cle in ["titre_intro", "barre_progression", "appel_action", "logo", "etapes"] {
        c.oui_non(&format!("habillage.{cle}"));
    }
    c.choix("son.sfx_level", Effets::NOMS);
    c.oui_non("son.bruit_fond");
    c.oui_non("son.musique");
    c.nombre("son.volume_musique", 0.0, 1.0);
    c.choix("image.etalonnage", Etalonnage::NOMS);
    c.oui_non("image.bandes");
    c.erreurs
}

impl Style {
    /// Lit et valide un style écrit en JSON.
    pub fn lire(json: &str) -> Resultat<Style> {
        let v: Value = serde_json::from_str(json).map_err(|_| Erreur::nouvelle("Ce fichier n'est pas un style Motivy."))?;
        let erreurs = erreurs(&v);
        if !erreurs.is_empty() {
            return Err(Erreur::Message(format!("Style refusé : {}.", erreurs.join(" ; "))));
        }
        serde_json::from_value(v).map_err(|_| Erreur::nouvelle("Style refusé : un réglage n'a pas la bonne forme."))
    }

    fn controler(&self) -> Resultat<String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| Erreur::Message(e.to_string()))?;
        Style::lire(&json)?;
        Ok(json)
    }
}

pub fn est_fourni(id: &str) -> bool {
    IDS_SYSTEME.contains(&id)
}

/// Les styles fournis, plus ceux de l'utilisateur rangés dans son dossier.
#[derive(Clone, Debug)]
pub struct Bibliotheque {
    dossier: PathBuf,
}

impl Bibliotheque {
    pub fn nouvelle(dossier: impl Into<PathBuf>) -> Self {
        Bibliotheque { dossier: dossier.into() }
    }

    fn fichier(&self, id: &str) -> Resultat<PathBuf> {
        if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(Erreur::Message(format!("Nom de style refusé : « {id} ».")));
        }
        Ok(self.dossier.join(format!("{id}.json")))
    }

    fn fichiers_perso(&self) -> Vec<PathBuf> {
        let mut f: Vec<PathBuf> = std::fs::read_dir(&self.dossier)
            .into_iter()
            .flatten()
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")))
            .collect();
        f.sort();
        f
    }

    pub fn lister(&self) -> Vec<Style> {
        let fournis = FOURNIS.iter().filter_map(|(_, json)| Style::lire(json).ok());
        let perso = self.fichiers_perso();
        fournis.chain(perso.iter().filter_map(|p| lire_fichier(p).ok())).collect()
    }

    /// Fichiers de styles personnels que l'application n'arrive pas à lire.
    pub fn illisibles(&self) -> Vec<String> {
        let casses = self.fichiers_perso().into_iter().filter(|p| lire_fichier(p).is_err());
        casses.filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned())).collect()
    }

    pub fn lire(&self, id: &str) -> Resultat<Style> {
        if let Some((_, json)) = FOURNIS.iter().find(|(nom, _)| *nom == id) {
            return Style::lire(json);
        }
        let fichier = self.fichier(id)?;
        if !fichier.is_file() {
            return Err(Erreur::Message(format!("Le style « {id} » n'existe pas.")));
        }
        lire_fichier(&fichier)
    }

    /// Crée le style si son identifiant est vide, sinon remplace le style personnel du même identifiant.
    pub fn enregistrer(&self, mut style: Style) -> Resultat<Style> {
        if style.id.is_empty() {
            style.id = self.identifiant_libre(&style.nom);
        } else if est_fourni(&style.id) {
            return Err(Erreur::nouvelle("Ce style est fourni avec Motivy. Enregistrez-le sous un autre nom pour le modifier."));
        }
        let fichier = self.fichier(&style.id)?;
        let json = style.controler()?;
        std::fs::create_dir_all(&self.dossier).contexte("Création du dossier des styles")?;
        std::fs::write(&fichier, json).contexte("Enregistrement du style")?;
        Ok(style)
    }

    fn identifiant_libre(&self, nom: &str) -> String {
        let base = identifiant(nom).unwrap_or_else(|| "style".into());
        let libre = |id: &String| !est_fourni(id) && !self.dossier.join(format!("{id}.json")).exists();
        std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}-{n}"))).find(libre).unwrap_or(base)
    }

    pub fn supprimer(&self, id: &str) -> Resultat<()> {
        if est_fourni(id) {
            return Err(Erreur::nouvelle("Les styles fournis avec Motivy ne se suppriment pas."));
        }
        std::fs::remove_file(self.fichier(id)?).contexte("Suppression du style")
    }

    pub fn exporter(&self, id: &str, vers: &Path) -> Resultat<()> {
        std::fs::write(vers, self.lire(id)?.controler()?).contexte("Export du style")
    }

    /// Ajoute un style reçu d'une autre personne, sans jamais remplacer un style existant.
    pub fn importer(&self, depuis: &Path) -> Resultat<Style> {
        let mut style = lire_fichier(depuis)?;
        style.id = self.identifiant_libre(&style.id);
        self.enregistrer(style)
    }
}

fn lire_fichier(chemin: &Path) -> Resultat<Style> {
    let taille = std::fs::metadata(chemin).contexte("Lecture du style")?.len();
    if taille > TAILLE_MAX_FICHIER {
        return Err(Erreur::nouvelle("Ce fichier est trop gros pour être un style."));
    }
    Style::lire(&std::fs::read_to_string(chemin).contexte("Lecture du style")?)
}
