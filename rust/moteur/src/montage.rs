//! Montage neutre : tout ce qu'il faut pour fabriquer la vidéo, sans rien savoir de FFmpeg.
//!
//! Il se calcule en quelques millisecondes à partir de l'analyse et du style, et s'enregistre en JSON.
//! Sur PC, FFmpeg le rend ; sur Android, Media3 lira le même fichier.

use crate::analyse::Analyse;
use crate::cadrage;
use crate::decoupe::{self, Correspondance, Retouches};
use crate::erreur::{Erreur, Resultat};
use crate::polices;
use crate::son::IMAGES_PAR_SECONDE;
use crate::sous_titres::{self, Cote, Legende, MiseEnPage};
use crate::style::{Animation, Effets, Etalonnage, Fond, Placement, Style, TypeTransition};
use crate::texte::{couleur, normaliser};
use crate::transcription::Mot;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const VERSION: u32 = 1;
const IPS: f64 = IMAGES_PAR_SECONDE as f64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Format {
    pub largeur: u32,
    pub hauteur: u32,
}

impl Format {
    pub const VERTICAL: Format = Format { largeur: 1080, hauteur: 1920 };
    pub const CARRE: Format = Format { largeur: 1080, hauteur: 1080 };
    pub const PAYSAGE: Format = Format { largeur: 1920, hauteur: 1080 };
    pub const TOUS: [Format; 3] = [Format::VERTICAL, Format::CARRE, Format::PAYSAGE];

    pub fn nom(&self) -> &'static str {
        match (self.largeur, self.hauteur) {
            (1080, 1920) => "vertical",
            (1080, 1080) => "carre",
            (1920, 1080) => "paysage",
            _ => "autre",
        }
    }

    /// « vertical », « carre », « paysage », ou les dimensions comme « 1080x1920 ».
    pub fn depuis_nom(nom: &str) -> Resultat<Format> {
        let n = normaliser(nom);
        Format::TOUS
            .into_iter()
            .find(|f| n == f.nom() || n == format!("{}x{}", f.largeur, f.hauteur) || (n == "916" && f.nom() == "vertical") || (n == "11" && f.nom() == "carre") || (n == "169" && f.nom() == "paysage"))
            .ok_or_else(|| Erreur::Message(format!("Format inconnu : « {nom} ». Choix : vertical (1080x1920), carre (1080x1080), paysage (1920x1080).")))
    }
}

/// Place de la vidéo d'origine dans l'image, en points de l'image.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Toile {
    /// Taille de la vidéo d'origine une fois mise à l'échelle.
    pub largeur: f64,
    pub hauteur: f64,
    /// Coin haut gauche de la vidéo dans l'image (négatif quand elle déborde et se trouve recadrée).
    pub x: f64,
    pub y: f64,
    /// Flou du fond quand la vidéo ne couvre pas toute l'image ; 0 quand elle la couvre.
    pub flou: f64,
    /// Point qui ne bouge pas pendant les zooms (le visage), en fraction de l'image.
    pub centre: [f64; 2],
}

/// Un morceau gardé de la vidéo d'origine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// Images de la vidéo d'origine, comptées à 30 images par seconde : début compris, fin exclue.
    pub source_debut: u64,
    pub source_fin: u64,
    /// Place du plan dans le montage, en images.
    pub debut: u64,
    pub images: u64,
    /// Zoom au début et à la fin du plan (1 : la toile entière).
    pub zoom: [f64; 2],
    pub fin_phrase: bool,
}

/// Apparence des textes, déjà adaptée au format (tailles et positions en points de l'image).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Apparence {
    pub police: String,
    pub taille: f64,
    pub couleur: String,
    pub accent: String,
    pub fond: Fond,
    pub animation: Animation,
    pub majuscules: bool,
    /// Hauteur du milieu des légendes.
    pub y: f64,
    /// Bord intérieur des légendes écrites à gauche et à droite de la personne.
    pub x_gauche: f64,
    pub x_droite: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    Titre,
    AppelAction,
    Etape,
}

/// Texte ajouté par-dessus la vidéo : titre, appel à l'action, numéro d'étape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Incrustation {
    pub genre: Genre,
    pub texte: String,
    pub debut: u64,
    pub fin: u64,
}

/// Effet visuel posé sur une coupe : il ne change ni la durée ni le son.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    /// Première image du plan qui suit la coupe.
    pub image: u64,
    pub genre: TypeTransition,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReglagesImage {
    pub etalonnage: Etalonnage,
    pub bandes: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Musique {
    pub chemin: PathBuf,
    /// Volume de la musique quand personne ne parle, de 0 à 1.
    pub volume: f64,
}

/// Bruitage livré avec Motivy, posé sur une image du montage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffetSonore {
    pub image: u64,
    /// « pop », « swish », « whoosh », « clic » ou « tic ».
    pub son: String,
    /// Gain en décibels.
    pub niveau: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReglagesSon {
    /// La vidéo d'origine a du son.
    pub voix: bool,
    pub bruit_fond: bool,
    /// Volume visé pour la voix, en LUFS.
    pub sonie: f64,
    pub musique: Option<Musique>,
    pub effets: Vec<EffetSonore>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Montage {
    pub version: u32,
    pub style: String,
    pub source: PathBuf,
    /// Voix déjà extraite de la source (WAV mono 48 000 Hz), pour ne pas la relire.
    #[serde(default)]
    pub voix: Option<PathBuf>,
    pub format: Format,
    pub images_par_seconde: u32,
    /// Nombre d'images du montage.
    pub images: u64,
    /// Vitesse de lecture : 1 pour la vitesse normale.
    pub vitesse: f64,
    pub toile: Toile,
    pub plans: Vec<Plan>,
    pub apparence: Apparence,
    pub legendes: Vec<Legende>,
    pub incrustations: Vec<Incrustation>,
    pub transitions: Vec<Transition>,
    pub image: ReglagesImage,
    pub barre_progression: bool,
    pub logo: Option<PathBuf>,
    pub son: ReglagesSon,
}

impl Montage {
    pub fn duree(&self) -> f64 {
        self.images as f64 / self.images_par_seconde as f64
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn lire(json: &str) -> Resultat<Montage> {
        let m: Montage = serde_json::from_str(json).map_err(|e| Erreur::Message(format!("Montage illisible : {e}.")))?;
        if m.version > VERSION {
            return Err(Erreur::nouvelle("Ce montage vient d'une version plus récente de Motivy."));
        }
        Ok(m)
    }
}

/// La marque de l'utilisateur : elle passe par-dessus le style.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marque {
    pub couleur: Option<String>,
    pub police: Option<String>,
    pub logo: Option<PathBuf>,
    pub nom: Option<String>,
}

/// Ce que l'utilisateur ou son IA ajoute. Rien n'est inventé : sans titre fourni, pas de titre.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajouts {
    pub titre: Option<String>,
    pub appel_action: Option<String>,
    /// Mots à mettre en valeur dans les sous-titres.
    pub accents: Vec<String>,
    pub musique: Option<PathBuf>,
}

/// Tout ce qui décide d'un montage.
pub struct Demande<'a> {
    pub source: &'a Path,
    pub voix: Option<&'a Path>,
    pub analyse: &'a Analyse,
    pub style: &'a Style,
    pub retouches: &'a Retouches,
    pub format: Format,
    pub marque: &'a Marque,
    pub ajouts: &'a Ajouts,
}

/// Horaires d'un mot dans le montage, en secondes ; rien si le mot a été coupé.
fn mot_dans_le_montage(c: &Correspondance, m: &Mot, vitesse: f64) -> Option<Mot> {
    let milieu = c.vers_montage((m.debut + m.fin) / 2.0)?;
    let debut = c.vers_montage(m.debut).unwrap_or_else(|| c.vers_montage_proche(m.debut)).min(milieu);
    let fin = c.vers_montage(m.fin).filter(|f| *f >= milieu).unwrap_or(milieu + (m.fin - m.debut) / 2.0).max(milieu);
    Some(Mot { texte: m.texte.clone(), debut: debut / vitesse, fin: fin / vitesse })
}

fn texte_fourni(t: &Option<String>) -> Option<String> {
    t.as_ref().map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty())
}

const NOMBRES: [(&str, u32); 30] = [
    ("1", 1), ("2", 2), ("3", 3), ("4", 4), ("5", 5), ("6", 6), ("7", 7), ("8", 8), ("9", 9), ("10", 10),
    ("un", 1), ("une", 1), ("deux", 2), ("trois", 3), ("quatre", 4), ("cinq", 5), ("six", 6), ("sept", 7), ("huit", 8), ("neuf", 9),
    ("premier", 1), ("premiere", 1), ("deuxieme", 2), ("second", 2), ("seconde", 2), ("troisieme", 3), ("quatrieme", 4), ("cinquieme", 5), ("sixieme", 6), ("dix", 10),
];

fn nombre(mot: &str) -> Option<u32> {
    let n = normaliser(mot);
    NOMBRES.iter().find(|(t, _)| *t == n).map(|(_, v)| *v)
}

/// Étapes annoncées à l'oral : « premièrement », « étape deux », « troisième étape ».
pub fn etapes(mots: &[Mot]) -> Vec<(u32, f64)> {
    let cles: Vec<String> = mots.iter().map(|m| normaliser(&m.texte)).collect();
    let mut trouvees: Vec<(u32, f64)> = Vec::new();
    for (i, c) in cles.iter().enumerate() {
        let rang = match c.as_str() {
            "premierement" => Some(1),
            "deuxiemement" | "secondement" => Some(2),
            "troisiemement" => Some(3),
            "quatriemement" => Some(4),
            "cinquiemement" => Some(5),
            // « l'étape 2 » arrive collé : « letape ».
            "etape" | "letape" => cles.get(i + 1).and_then(|s| nombre(s)),
            _ if cles.get(i + 1).is_some_and(|s| s == "etape") => nombre(c).filter(|_| c.ends_with("ieme") || c.starts_with("premi")),
            _ => None,
        };
        if let Some(n) = rang {
            let t = mots[i].debut;
            if !trouvees.iter().any(|(r, d)| *r == n && t - d < 10.0) {
                trouvees.push((n, t));
            }
        }
    }
    trouvees
}

fn images(t: f64) -> u64 {
    (t.max(0.0) * IPS).round() as u64
}

/// Calcule le montage. Rapide : changer de style ne refait que ceci et le rendu.
pub fn composer(d: &Demande) -> Montage {
    let style = d.style;
    let (w, h) = (d.format.largeur as f64, d.format.hauteur as f64);
    let vitesse = style.rythme.vitesse.clamp(0.5, 2.0);
    let segments = decoupe::segments(d.analyse, style, d.retouches);
    let c = Correspondance::nouvelle(&segments);

    // Plans : chaque morceau gardé, à la vitesse du style.
    let mut plans: Vec<Plan> = Vec::with_capacity(segments.len());
    let mut depart = 0u64;
    let mut cumul = 0.0f64;
    for s in &segments {
        cumul += s.images() as f64 / vitesse;
        let fin = cumul.round() as u64;
        if fin > depart {
            plans.push(Plan {
                source_debut: s.image_debut as u64,
                source_fin: s.image_fin as u64,
                debut: depart,
                images: fin - depart,
                zoom: [1.0, 1.0],
                fin_phrase: s.fin_phrase,
            });
            depart = fin;
        }
    }
    let total = depart;
    let toile = cadrage::toile(&d.analyse.infos, &d.analyse.personne, d.format, style.cadrage.flou_fond);
    cadrage::zooms(&mut plans, &style.cadrage);

    // Apparence : la marque passe par-dessus le style.
    let st = &style.sous_titres;
    let echelle = w.min(h) / 1080.0;
    let police = d.marque.police.as_deref().filter(|p| crate::style::POLICES.contains(p)).unwrap_or(&st.police);
    let accent = d.marque.couleur.as_deref().filter(|c| couleur(c).is_some()).unwrap_or(&st.accent);
    let taille = st.taille * echelle;
    let marge = 0.05 * w;
    let ecart = 0.16 * w.min(h);
    let visage = toile.centre[0] * w;
    let (place_gauche, place_droite) = (visage - ecart - marge, w - marge - (visage + ecart));
    let (largeur_max, lignes_max, cote) = match st.placement {
        Placement::Cou => (w * if w > h { 0.62 } else { 0.80 }, 1, Cote::Centre),
        Placement::Cote if place_gauche > place_droite => (place_gauche.max(0.24 * w), 4, Cote::Gauche),
        Placement::Cote => (place_droite.max(0.24 * w), 4, Cote::Droite),
        Placement::DeuxCotes => (place_gauche.min(place_droite).max(0.22 * w), 4, Cote::Centre),
    };
    let apparence = Apparence {
        police: polices::police(police).nom.to_string(),
        taille,
        couleur: st.couleur.clone(),
        accent: accent.to_string(),
        fond: st.fond,
        animation: st.animation,
        majuscules: st.majuscules,
        y: st.position * h,
        // Le texte reste dans l'image même quand la personne est près d'un bord.
        x_gauche: (visage - ecart).max(marge + largeur_max),
        x_droite: (visage + ecart).min(w - marge - largeur_max),
    };

    // Sous-titres : les mots gardés, aux horaires du montage.
    let mots: Vec<Mot> = d.analyse.mots.iter().filter_map(|m| mot_dans_le_montage(&c, m, vitesse)).collect();
    let page = MiseEnPage {
        police: polices::police(&apparence.police),
        taille,
        largeur_max,
        lignes_max,
        mots_par_ligne: st.mots_par_ligne as usize,
        majuscules: st.majuscules,
        placement: st.placement,
        cote,
        accents: &d.ajouts.accents,
    };
    let legendes = sous_titres::grouper(&mots, &page);

    // Habillage : seulement ce que l'utilisateur a fourni ou ce que la parole annonce.
    let hab = &style.habillage;
    let mut incrustations = Vec::new();
    if let (true, Some(titre)) = (hab.titre_intro, texte_fourni(&d.ajouts.titre)) {
        incrustations.push(Incrustation { genre: Genre::Titre, texte: titre, debut: 0, fin: total.min(images(2.6)) });
    }
    if hab.etapes {
        for (n, t) in etapes(&mots) {
            let debut = images(t);
            incrustations.push(Incrustation { genre: Genre::Etape, texte: format!("Étape {n}"), debut, fin: (debut + images(2.5)).min(total) });
        }
    }
    if let (true, Some(appel)) = (hab.appel_action, texte_fourni(&d.ajouts.appel_action)) {
        incrustations.push(Incrustation { genre: Genre::AppelAction, texte: appel, debut: total.saturating_sub(images(3.0)), fin: total });
    }
    incrustations.retain(|i| i.fin > i.debut);

    // Transitions : sur une part des fins de phrase, régulièrement espacées.
    let mut transitions = Vec::new();
    if style.transitions.genre != TypeTransition::Aucune && style.transitions.frequence > 0.0 {
        let mut reserve = 0.0;
        let mut derniere: Option<u64> = None;
        for p in plans.iter().take(plans.len().saturating_sub(1)).filter(|p| p.fin_phrase) {
            reserve += style.transitions.frequence;
            let image = p.debut + p.images;
            let loin = derniere.is_none_or(|d| image - d >= images(2.0));
            if reserve >= 1.0 - 1e-9 && loin && image >= images(1.0) && image + images(1.0) <= total {
                reserve -= 1.0;
                transitions.push(Transition { image, genre: style.transitions.genre });
                derniere = Some(image);
            }
        }
    }

    // Bruitages, selon le niveau choisi dans le style.
    let mut effets = Vec::new();
    if style.son.sfx_level != Effets::Sobre && d.analyse.infos.a_son {
        for t in &transitions {
            effets.push(EffetSonore { image: t.image.saturating_sub(6), son: "whoosh".into(), niveau: -15.0 });
        }
        for i in &incrustations {
            let (son, niveau) = if i.genre == Genre::Etape { ("clic", -12.0) } else { ("pop", -13.0) };
            effets.push(EffetSonore { image: i.debut, son: son.into(), niveau });
        }
        if style.son.sfx_level == Effets::Dynamique {
            let mut dernier: Option<u64> = None;
            for (k, l) in legendes.iter().enumerate().skip(1) {
                let phrase = legendes[k - 1].mots().last().is_some_and(|m| m.texte.ends_with(['?', '!']))
                    || l.debut.saturating_sub(legendes[k - 1].fin) >= images(0.4);
                if phrase && dernier.is_none_or(|d| l.debut - d >= images(2.0)) {
                    effets.push(EffetSonore { image: l.debut, son: "pop".into(), niveau: -17.0 });
                    dernier = Some(l.debut);
                }
            }
        }
        effets.sort_by_key(|e| e.image);
    }

    Montage {
        version: VERSION,
        style: style.id.clone(),
        source: d.source.to_path_buf(),
        voix: d.voix.map(Path::to_path_buf),
        format: d.format,
        images_par_seconde: IMAGES_PAR_SECONDE,
        images: total,
        vitesse,
        toile,
        plans,
        apparence,
        legendes,
        incrustations,
        transitions,
        image: ReglagesImage { etalonnage: style.image.etalonnage, bandes: style.image.bandes },
        barre_progression: hab.barre_progression,
        logo: if hab.logo { d.marque.logo.clone().filter(|l| l.is_file()) } else { None },
        son: ReglagesSon {
            voix: d.analyse.infos.a_son,
            bruit_fond: style.son.bruit_fond,
            sonie: -14.0,
            musique: match (&d.ajouts.musique, style.son.musique) {
                (Some(chemin), true) if chemin.is_file() => Some(Musique { chemin: chemin.clone(), volume: style.son.volume_musique }),
                _ => None,
            },
            effets,
        },
    }
}
