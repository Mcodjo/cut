//! Sous-titres : les mots du montage regroupés en légendes courtes, coupées en lignes qui tiennent dans l'image.
//!
//! Les largeurs sont mesurées avec les vraies polices : une ligne ne sort jamais de sa zone,
//! et un mot trop long pour la zone est réduit plutôt que coupé.

use crate::polices::Police;
use crate::son::IMAGES_PAR_SECONDE;
use crate::style::Placement;
use crate::texte::normaliser;
use crate::transcription::Mot;
use serde::{Deserialize, Serialize};

const IPS: f64 = IMAGES_PAR_SECONDE as f64;
/// Une pause plus longue que cela ferme la légende.
const PAUSE_LEGENDE: f64 = 0.7;
/// Temps de lecture laissé après le dernier mot d'une légende.
const TENUE: f64 = 0.5;
/// Durée minimale d'une légende (en images), quand la suivante le permet.
const DUREE_MIN: u64 = 10;
/// Espace insécable, placée avant « ? », « ! », « : », « ; » et « » » comme le veut l'usage français.
const INSECABLE: char = '\u{a0}';

/// Mots trop banals pour être mis en valeur.
const BANALS: [&str; 34] = [
    "comment", "pourquoi", "parce", "beaucoup", "toujours", "quelque", "quelques", "maintenant", "vraiment",
    "simplement", "aujourdhui", "certains", "plusieurs", "pendant", "depuis", "encore", "ensuite", "avant",
    "autres", "entre", "choses", "tellement", "seulement", "souvent", "jamais", "toutes", "personne", "quelquun",
    "quand", "lorsque", "puisque", "pourtant", "cependant", "justement",
];

/// Un mot tel qu'il s'affiche, avec ses images dans le montage (fin exclue).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotAffiche {
    pub texte: String,
    pub debut: u64,
    pub fin: u64,
}

/// Où se place une légende par rapport à la personne.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cote {
    #[default]
    Centre,
    Gauche,
    Droite,
}

/// Ce qui s'affiche d'un bloc à l'écran : une à quatre lignes de quelques mots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Legende {
    /// Première image affichée et image qui suit la dernière (horaires du montage).
    pub debut: u64,
    pub fin: u64,
    pub lignes: Vec<Vec<MotAffiche>>,
    /// Rang du mot mis en valeur quand la légende s'affiche d'un bloc.
    pub cle: Option<usize>,
    pub cote: Cote,
    /// Réduction des lettres quand un mot seul est plus large que la zone (1 sinon).
    pub echelle: f64,
}

impl Legende {
    pub fn mots(&self) -> impl Iterator<Item = &MotAffiche> {
        self.lignes.iter().flatten()
    }

    /// Le texte affiché, une ligne par ligne.
    pub fn texte(&self) -> String {
        let lignes: Vec<String> =
            self.lignes.iter().map(|l| l.iter().map(|m| m.texte.as_str()).collect::<Vec<_>>().join(" ")).collect();
        lignes.join("\n")
    }
}

/// Place disponible et règles de coupe des légendes.
pub struct MiseEnPage<'a> {
    pub police: &'a Police,
    /// Hauteur des lettres, en points de l'image.
    pub taille: f64,
    /// Largeur d'une ligne, en points de l'image.
    pub largeur_max: f64,
    pub lignes_max: usize,
    /// Nombre de mots au plus dans une légende.
    pub mots_par_ligne: usize,
    pub majuscules: bool,
    pub placement: Placement,
    /// Côté de la tête où écrire avec le placement « côté ».
    pub cote: Cote,
    /// Mots à mettre en valeur en priorité, fournis par l'utilisateur ou son IA.
    pub accents: &'a [String],
}

impl MiseEnPage<'_> {
    fn largeur(&self, texte: &str) -> f64 {
        self.police.largeur(texte, self.taille)
    }

    /// Largeur d'une ligne de mots, espaces comprises.
    fn largeur_ligne(&self, mots: &[MotAffiche]) -> f64 {
        let texte: Vec<&str> = mots.iter().map(|m| m.texte.as_str()).collect();
        self.largeur(&texte.join(" "))
    }

    /// Nombre de lignes nécessaires pour ces mots, en remplissant chaque ligne au plus.
    fn lignes_necessaires(&self, mots: &[MotAffiche]) -> usize {
        let mut lignes = 0;
        let mut debut = 0;
        while debut < mots.len() {
            let mut fin = debut + 1;
            while fin < mots.len() && self.largeur_ligne(&mots[debut..=fin]) <= self.largeur_max {
                fin += 1;
            }
            lignes += 1;
            debut = fin;
        }
        lignes
    }

    /// Répartit les mots sur le moins de lignes possible, les plus égales possible.
    fn repartir(&self, mots: Vec<MotAffiche>) -> Vec<Vec<MotAffiche>> {
        let n = mots.len();
        let lignes = self.lignes_necessaires(&mots).max(1);
        if lignes == 1 || n <= 1 {
            return vec![mots];
        }
        // meilleur[k][i] : plus grande largeur de ligne en plaçant les i premiers mots sur k lignes.
        let mut meilleur = vec![vec![f64::INFINITY; n + 1]; lignes + 1];
        let mut coupe = vec![vec![0usize; n + 1]; lignes + 1];
        meilleur[0][0] = 0.0;
        for k in 1..=lignes {
            for i in 1..=n {
                for j in (k - 1)..i {
                    let w = self.largeur_ligne(&mots[j..i]);
                    let pire = meilleur[k - 1][j].max(if w <= self.largeur_max || i - j == 1 { w } else { f64::INFINITY });
                    if pire < meilleur[k][i] {
                        meilleur[k][i] = pire;
                        coupe[k][i] = j;
                    }
                }
            }
        }
        let mut bornes = vec![n];
        let mut i = n;
        for k in (1..=lignes).rev() {
            i = coupe[k][i];
            bornes.push(i);
        }
        bornes.reverse();
        bornes.windows(2).map(|b| mots[b[0]..b[1]].to_vec()).collect()
    }
}

/// Hésitation à ne jamais écrire. « eu » (j'ai eu) et « ben » restent : ce sont aussi de vrais mots.
fn est_hesitation(mot: &str) -> bool {
    let n = normaliser(mot);
    let mut court = String::new();
    for c in n.chars() {
        if !court.ends_with(c) {
            court.push(c);
        }
    }
    matches!(court.as_str(), "euh" | "heu" | "hum" | "hm" | "mh" | "euhm" | "uh" | "um" | "bah")
}

fn est_apostrophe(c: char) -> bool {
    c == '\'' || c == '’'
}

/// Insère l'espace insécable française avant la ponctuation haute qui termine un mot.
fn typographie(mot: &str) -> String {
    let lettres: Vec<char> = mot.chars().collect();
    let mut debut_fin = lettres.len();
    while debut_fin > 0 && "?!:;»…".contains(lettres[debut_fin - 1]) {
        debut_fin -= 1;
    }
    let mut texte: String = lettres[..debut_fin].iter().collect();
    let fin: String = lettres[debut_fin..].iter().collect();
    if !fin.is_empty() && !fin.starts_with('…') && texte.chars().last().is_some_and(char::is_alphanumeric) {
        texte.push(INSECABLE);
    }
    texte.push_str(&fin);
    if let Some(reste) = texte.strip_prefix('«') {
        if !reste.starts_with(INSECABLE) {
            texte = format!("«{INSECABLE}{}", reste.trim_start());
        }
    }
    texte
}

/// Mots prêts à afficher : élisions et ponctuation collées au bon mot, hésitations retirées.
pub fn preparer(mots: &[Mot], majuscules: bool) -> Vec<Mot> {
    let mut sortie: Vec<Mot> = Vec::new();
    let mut coller_suivant = false;
    let mut prefixe = String::new();
    for m in mots {
        let texte: String = m.texte.chars().filter(|c| !c.is_control()).collect::<String>().split_whitespace().collect();
        if texte.is_empty() || est_hesitation(&texte) {
            continue;
        }
        let ponctuation = !texte.chars().any(char::is_alphanumeric);
        if ponctuation && ["«", "(", "[", "“"].contains(&texte.as_str()) {
            prefixe.push_str(&texte);
            continue;
        }
        let elision = texte.starts_with(est_apostrophe)
            || (texte.starts_with('-') && texte.chars().nth(1).is_some_and(char::is_alphabetic));
        match sortie.last_mut() {
            Some(dernier) if coller_suivant || ponctuation || elision => {
                dernier.texte.push_str(&prefixe);
                dernier.texte.push_str(&texte);
                dernier.fin = dernier.fin.max(m.fin);
            }
            _ => sortie.push(Mot { texte: format!("{prefixe}{texte}"), debut: m.debut, fin: m.fin.max(m.debut) }),
        }
        prefixe.clear();
        coller_suivant = texte.ends_with(est_apostrophe) && texte.chars().any(char::is_alphabetic);
    }
    for m in &mut sortie {
        m.texte = typographie(&m.texte);
        if majuscules {
            m.texte = m.texte.to_uppercase();
        }
    }
    sortie
}

/// Texte affiché d'un mot : sans virgule ni point final, qui chargent l'écran sans aider à lire.
fn sans_ponctuation_finale(mot: &str) -> String {
    let t = mot.trim_end_matches(|c: char| ",.;:".contains(c) || c == INSECABLE);
    if t.is_empty() { mot.to_string() } else { t.to_string() }
}

fn image(t: f64) -> u64 {
    (t.max(0.0) * IPS).round() as u64
}

/// Mot à mettre en valeur dans une légende : un mot demandé, sinon le mot long le plus parlant.
fn mot_cle(mots: &[MotAffiche], accents: &[String]) -> Option<usize> {
    let demandes: Vec<String> = accents.iter().map(|a| normaliser(a)).filter(|a| !a.is_empty()).collect();
    if let Some(i) = mots.iter().position(|m| demandes.contains(&normaliser(&m.texte))) {
        return Some(i);
    }
    if mots.len() < 2 {
        return None;
    }
    let candidats = mots.iter().enumerate().filter_map(|(i, m)| {
        let n = normaliser(&m.texte);
        (n.chars().count() >= 6 && !BANALS.contains(&n.as_str())).then_some((n.chars().count(), usize::MAX - i))
    });
    candidats.max().map(|(_, i)| usize::MAX - i)
}

/// Regroupe les mots du montage (horaires en secondes du montage) en légendes.
pub fn grouper(mots: &[Mot], page: &MiseEnPage) -> Vec<Legende> {
    let mots = preparer(mots, page.majuscules);
    let par_legende = page.mots_par_ligne.max(1);
    let mut groupes: Vec<Vec<MotAffiche>> = Vec::new();
    let mut courant: Vec<MotAffiche> = Vec::new();
    for (i, m) in mots.iter().enumerate() {
        let affiche = MotAffiche { texte: sans_ponctuation_finale(&m.texte), debut: image(m.debut), fin: image(m.fin) };
        // Un mot plus large que la zone s'affiche seul, réduit : les autres gardent leur taille.
        let trop_large = page.largeur(&affiche.texte) > page.largeur_max;
        if !courant.is_empty() {
            let mut essai = courant.clone();
            essai.push(affiche.clone());
            if trop_large || courant.len() >= par_legende || page.lignes_necessaires(&essai) > page.lignes_max.max(1) {
                groupes.push(std::mem::take(&mut courant));
            }
        }
        courant.push(affiche);
        if trop_large {
            groupes.push(std::mem::take(&mut courant));
            continue;
        }
        let ponctuee = m.texte.trim_end_matches(INSECABLE).ends_with(|c: char| ".?!…,;:".contains(c));
        let pause = mots.get(i + 1).is_none_or(|s| s.debut - m.fin >= PAUSE_LEGENDE);
        if ponctuee || pause {
            groupes.push(std::mem::take(&mut courant));
        }
    }
    if !courant.is_empty() {
        groupes.push(courant);
    }

    let fins_mots: Vec<f64> = {
        // Fin réelle du dernier mot de chaque groupe, pour le temps de lecture.
        let mut fins = Vec::with_capacity(groupes.len());
        let mut rang = 0;
        for g in &groupes {
            rang += g.len();
            fins.push(mots[rang - 1].fin);
        }
        fins
    };
    let debuts: Vec<u64> = groupes.iter().map(|g| g[0].debut).collect();
    let mut legendes = Vec::with_capacity(groupes.len());
    for (k, mut groupe) in groupes.into_iter().enumerate() {
        let debut = debuts[k];
        let suivante = debuts.get(k + 1).copied();
        let fin_mot = image(fins_mots[k]).max(debut + 1);
        let mut fin = image(fins_mots[k] + TENUE).max(fin_mot);
        if let Some(s) = suivante {
            fin = fin.min(s.max(debut + 1));
        }
        if fin - debut < DUREE_MIN {
            fin = (debut + DUREE_MIN).min(suivante.unwrap_or(u64::MAX)).max(fin);
        }
        // Images des mots : dans la légende, dans l'ordre, chacun au moins une image.
        let mut avant = debut;
        for m in &mut groupe {
            m.debut = m.debut.clamp(avant, fin - 1);
            m.fin = m.fin.clamp(m.debut + 1, fin);
            avant = m.debut;
        }
        let cle = mot_cle(&groupe, page.accents);
        let lignes = page.repartir(groupe);
        let plus_large = lignes.iter().map(|l| page.largeur_ligne(l)).fold(0.0, f64::max);
        let echelle = if plus_large > page.largeur_max { page.largeur_max / plus_large } else { 1.0 };
        let cote = match page.placement {
            Placement::Cou => Cote::Centre,
            Placement::Cote if page.cote == Cote::Gauche => Cote::Gauche,
            Placement::Cote => Cote::Droite,
            Placement::DeuxCotes if k % 2 == 0 => Cote::Gauche,
            Placement::DeuxCotes => Cote::Droite,
        };
        legendes.push(Legende { debut, fin, lignes, cle, cote, echelle });
    }
    legendes
}
