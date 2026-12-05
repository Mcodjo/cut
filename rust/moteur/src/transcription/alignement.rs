//! Recale un texte corrigé par l'utilisateur (ou son IA) sur les horaires des mots entendus.
//!
//! Un mot retrouvé, même mal orthographié à l'écoute (« rodger » devenu « Roger »), garde ses horaires.
//! Des mots réécrits prennent la place des mots entendus qu'ils remplacent ; des mots ajoutés se partagent
//! le silence voisin, ou à défaut une part du mot d'à côté ; les mots retirés disparaissent.

use super::Mot;
use crate::texte::normaliser;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pas {
    /// Mot entendu `i` confirmé ou corrigé par le mot écrit `j` (mots proches).
    Paire(usize, usize),
    /// Mot entendu `i` sans équivalent proche dans le texte.
    Retire(usize),
    /// Mot écrit `j` sans équivalent proche à l'écoute.
    Ajoute(usize),
}

/// Découpe un texte en mots ; la ponctuation isolée (« Bonjour ! ») rejoint le mot qui la précède.
pub fn mots_du_texte(texte: &str) -> Vec<String> {
    let mut mots: Vec<String> = Vec::new();
    for morceau in texte.split_whitespace() {
        match mots.last_mut() {
            Some(dernier) if !morceau.chars().any(char::is_alphanumeric) => dernier.push_str(morceau),
            _ => mots.push(morceau.to_string()),
        }
    }
    if mots.len() > 1 && !mots[0].chars().any(char::is_alphanumeric) {
        let tete = mots.remove(0);
        mots[0].insert_str(0, &tete);
    }
    mots
}

/// Deux mots proches : même mot à une faute d'écoute près.
fn proches(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let plus_long = a.len().max(b.len());
    if plus_long < 3 || a.len().abs_diff(b.len()) > plus_long / 3 + 1 {
        return false;
    }
    let mut ligne: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonale = ligne[0];
        ligne[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let suivant = (diagonale + usize::from(ca != cb)).min(ligne[j] + 1).min(ligne[j + 1] + 1);
            diagonale = ligne[j + 1];
            ligne[j + 1] = suivant;
        }
    }
    ligne[b.len()] * 3 <= plus_long
}

/// Coût d'appariement : identique 0, proche 1, différent 3 (plus cher que retirer puis ajouter).
fn cout(a: &str, b: &str) -> u32 {
    if a == b {
        0
    } else if proches(a, b) {
        1
    } else {
        3
    }
}

/// Alignement de deux suites de mots, limité à une bande autour de la diagonale :
/// une heure de parole tient en quelques mégaoctets.
fn aligner_cles(a: &[String], b: &[String]) -> Vec<Pas> {
    let (n, m) = (a.len(), b.len());
    let largeur = 80 + n.abs_diff(m);
    let centre = |i: usize| if n == 0 { 0 } else { i * m / n };
    let bornes: Vec<(usize, usize)> =
        (0..=n).map(|i| (centre(i).saturating_sub(largeur), (centre(i) + largeur).min(m))).collect();
    const LOIN: u32 = u32::MAX / 4;
    let mut couts: Vec<Vec<u32>> = Vec::with_capacity(n + 1);
    let lire = |couts: &Vec<Vec<u32>>, i: usize, j: usize| -> u32 {
        let (l, h) = bornes[i];
        if j < l || j > h { LOIN } else { couts[i][j - l] }
    };
    for i in 0..=n {
        let (lo, hi) = bornes[i];
        let mut ligne = vec![LOIN; hi - lo + 1];
        for j in lo..=hi {
            ligne[j - lo] = if i == 0 {
                j as u32
            } else if j == 0 {
                i as u32
            } else {
                let gauche = if j > lo { ligne[j - 1 - lo] } else { LOIN };
                (lire(&couts, i - 1, j - 1) + cout(&a[i - 1], &b[j - 1])).min(lire(&couts, i - 1, j) + 1).min(gauche + 1)
            };
        }
        couts.push(ligne);
    }
    let (mut i, mut j) = (n, m);
    let mut pas = Vec::with_capacity(n + m);
    while i > 0 || j > 0 {
        let ici = lire(&couts, i, j);
        if i > 0 && j > 0 && cout(&a[i - 1], &b[j - 1]) < 3 && ici == lire(&couts, i - 1, j - 1) + cout(&a[i - 1], &b[j - 1]) {
            pas.push(Pas::Paire(i - 1, j - 1));
            i -= 1;
            j -= 1;
        } else if i > 0 && ici == lire(&couts, i - 1, j) + 1 {
            pas.push(Pas::Retire(i - 1));
            i -= 1;
        } else {
            pas.push(Pas::Ajoute(j - 1));
            j -= 1;
        }
    }
    pas.reverse();
    pas
}

/// Les mots du texte corrigé, avec les horaires des mots entendus.
pub fn aligner(entendus: &[Mot], texte: &str) -> Vec<Mot> {
    let ecrits = mots_du_texte(texte);
    let cles_a: Vec<String> = entendus.iter().map(|m| normaliser(&m.texte)).collect();
    let cles_b: Vec<String> = ecrits.iter().map(|m| normaliser(m)).collect();
    let pas = aligner_cles(&cles_a, &cles_b);
    let mut places: Vec<(String, Option<(f64, f64)>)> = Vec::with_capacity(ecrits.len());
    let mut k = 0;
    while k < pas.len() {
        if let Pas::Paire(i, j) = pas[k] {
            places.push((ecrits[j].clone(), Some((entendus[i].debut, entendus[i].fin))));
            k += 1;
            continue;
        }
        // Bloc réécrit : les mots écrits se partagent le temps des mots entendus qu'ils remplacent.
        let fin_bloc = (k..pas.len()).find(|&x| matches!(pas[x], Pas::Paire(..))).unwrap_or(pas.len());
        let retires: Vec<usize> = pas[k..fin_bloc].iter().filter_map(|p| if let Pas::Retire(i) = p { Some(*i) } else { None }).collect();
        let ajoutes: Vec<usize> = pas[k..fin_bloc].iter().filter_map(|p| if let Pas::Ajoute(j) = p { Some(*j) } else { None }).collect();
        match (retires.first(), retires.last()) {
            (Some(&premier), Some(&dernier)) if !ajoutes.is_empty() => {
                let (debut, fin) = (entendus[premier].debut, entendus[dernier].fin);
                let poids: Vec<f64> = ajoutes.iter().map(|&j| ecrits[j].chars().count().max(1) as f64).collect();
                let total: f64 = poids.iter().sum();
                let mut t = debut;
                for (&j, p) in ajoutes.iter().zip(&poids) {
                    let d = (fin - debut) * p / total;
                    places.push((ecrits[j].clone(), Some((t, t + d))));
                    t += d;
                }
            }
            _ => places.extend(ajoutes.iter().map(|&j| (ecrits[j].clone(), None))),
        }
        k = fin_bloc;
    }
    dater_les_ajouts(places)
}

/// Donne un horaire aux mots ajoutés : le silence voisin s'il y en a, sinon une part du mot d'à côté.
fn dater_les_ajouts(mut places: Vec<(String, Option<(f64, f64)>)>) -> Vec<Mot> {
    let poids: Vec<f64> = places.iter().map(|p| p.0.chars().count().max(1) as f64).collect();
    let mut i = 0;
    while i < places.len() {
        if places[i].1.is_some() {
            i += 1;
            continue;
        }
        let fin_serie = (i..places.len()).find(|&k| places[k].1.is_some()).unwrap_or(places.len());
        let avant = i.checked_sub(1);
        let apres = (fin_serie < places.len()).then_some(fin_serie);
        let (debut, fin, partage) = match (avant.and_then(|k| places[k].1), apres.and_then(|k| places[k].1)) {
            (Some((_, pf)), Some((sd, _))) if sd - pf >= 0.08 * (fin_serie - i) as f64 => (pf, sd, None),
            (Some((pd, pf)), _) => (pd, pf, avant),
            (None, Some((sd, sf))) => (sd, sf, apres),
            (None, None) => (0.0, 0.3 * (fin_serie - i) as f64, None),
        };
        // Le mot d'à côté partage sa durée avec les ajouts, au prorata des lettres.
        let mut membres: Vec<usize> = (i..fin_serie).collect();
        match partage {
            Some(k) if k < i => membres.insert(0, k),
            Some(k) => membres.push(k),
            None => {}
        }
        let total: f64 = membres.iter().map(|&k| poids[k]).sum();
        let mut t = debut;
        for k in membres {
            let d = (fin - debut) * poids[k] / total;
            places[k].1 = Some((t, t + d));
            t += d;
        }
        i = fin_serie;
    }
    places
        .into_iter()
        .map(|(texte, h)| {
            let (debut, fin) = h.unwrap_or((0.0, 0.0));
            Mot { texte, debut, fin }
        })
        .collect()
}
