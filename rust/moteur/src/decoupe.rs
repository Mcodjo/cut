//! Découpe : quelles images de la vidéo d'origine sont gardées.
//!
//! Une coupe ne tombe jamais dans un mot : la parole est vue comme une suite d'îlots séparés par des
//! silences mesurés, et l'on ne retire que des îlots entiers ou des morceaux de silence. Les mots
//! transcrits servent seulement à décider quels îlots retirer (« euh », reprises).

use crate::analyse::Analyse;
use crate::son::{Silence, IMAGES_PAR_SECONDE};
use crate::style::Style;
use crate::texte::normaliser;
use crate::transcription::Mot;
use serde::{Deserialize, Serialize};

const IPS: f64 = IMAGES_PAR_SECONDE as f64;
/// Silence le plus court qui sépare deux îlots de parole.
const ECART_ILOT: f64 = 0.1;
/// Une pause plus longue termine une phrase.
const PAUSE_PHRASE: f64 = 0.45;

/// Morceau gardé, en images de la vidéo d'origine : `image_debut` compris, `image_fin` exclue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    pub image_debut: u32,
    pub image_fin: u32,
    /// Le morceau termine une phrase : le cadrage peut changer après lui.
    pub fin_phrase: bool,
}

impl Segment {
    pub fn images(&self) -> u32 {
        self.image_fin.saturating_sub(self.image_debut)
    }
}

/// Retouches de l'utilisateur, en secondes de la vidéo d'origine.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Retouches {
    /// Passages retirés à la main.
    pub retirer: Vec<(f64, f64)>,
    /// Passages gardés même si le moteur voulait les couper.
    pub garder: Vec<(f64, f64)>,
    /// Début et fin utiles de la vidéo.
    pub debut: Option<f64>,
    pub fin: Option<f64>,
}

/// Hésitations reconnues dans la transcription.
pub fn est_hesitation(mot: &str) -> bool {
    let n = normaliser(mot);
    let sans_repetition: String = n.chars().fold(String::new(), |mut s, c| {
        if !s.ends_with(c) {
            s.push(c);
        }
        s
    });
    matches!(sans_repetition.as_str(), "euh" | "heu" | "eu" | "hum" | "hm" | "m" | "mh" | "bah" | "ben" | "euhm" | "uh" | "um")
}

/// Mots que l'on répète exprès : « très très », « non non ».
fn insistance(mot: &str) -> bool {
    matches!(
        normaliser(mot).as_str(),
        "tres" | "trop" | "vraiment" | "non" | "oui" | "si" | "bien" | "beaucoup" | "encore" | "jamais" | "toujours" | "plus" | "vite" | "tout"
    )
}

/// Îlots de parole : ce qui se trouve entre deux silences.
fn ilots(silences: &[Silence], debut: f64, fin: f64) -> Vec<(f64, f64)> {
    let mut ilots = Vec::new();
    let mut t = debut;
    for s in silences.iter().filter(|s| s.fin > debut && s.debut < fin) {
        if s.debut > t {
            ilots.push((t, s.debut.min(fin)));
        }
        t = t.max(s.fin);
    }
    if fin > t {
        ilots.push((t, fin));
    }
    ilots
}

fn chevauchement(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.1.min(b.1) - a.0.max(b.0)).max(0.0)
}

/// Îlot qui contient le plus de ce mot.
fn ilot_du_mot(ilots: &[(f64, f64)], m: &Mot) -> Option<usize> {
    let milieu = (m.debut + m.fin) / 2.0;
    ilots
        .iter()
        .enumerate()
        .map(|(i, il)| (i, chevauchement(*il, (m.debut, m.fin)), (il.0 + il.1) / 2.0))
        .filter(|(_, c, _)| *c > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _, _)| i)
        .or_else(|| {
            ilots.iter().enumerate().min_by(|a, b| {
                let d = |il: &(f64, f64)| (milieu - milieu.clamp(il.0, il.1)).abs();
                d(a.1).total_cmp(&d(b.1))
            }).map(|(i, _)| i)
        })
}

/// Îlots à retirer : hésitations, puis premières prises d'une phrase recommencée.
fn ilots_retires(ilots: &[(f64, f64)], mots: &[Mot], style: &Style) -> Vec<bool> {
    let mut retire = vec![false; ilots.len()];
    let rang: Vec<Option<usize>> = mots.iter().map(|m| ilot_du_mot(ilots, m)).collect();
    let mut par_ilot: Vec<Vec<usize>> = vec![Vec::new(); ilots.len()];
    for (k, r) in rang.iter().enumerate() {
        if let Some(i) = r {
            par_ilot[*i].push(k);
        }
    }
    if style.rythme.couper_euh {
        for (i, il) in ilots.iter().enumerate() {
            let contenu = &par_ilot[i];
            let que_des_hesitations = !contenu.is_empty() && contenu.iter().all(|&k| est_hesitation(&mots[k].texte));
            // Un bruit de bouche ou un « euh » que la transcription a ignoré : court et sans aucun mot.
            let sans_mot = contenu.is_empty()
                && il.1 - il.0 <= 0.9
                && !mots.iter().any(|m| chevauchement(*il, (m.debut - 0.3, m.fin + 0.3)) > 0.0);
            retire[i] = que_des_hesitations || sans_mot;
        }
    }
    if style.rythme.couper_reprises {
        let gardes: Vec<usize> = (0..mots.len()).filter(|&k| !est_hesitation(&mots[k].texte)).collect();
        let cles: Vec<String> = gardes.iter().map(|&k| normaliser(&mots[k].texte)).collect();
        let fin_de_phrase = |k: usize| mots[k].texte.trim_end().ends_with(['.', '!', '?', '…']);
        let mut a = 0;
        while a < gardes.len() {
            let mut trouve = None;
            // Reprise : les mots a.. reviennent un peu plus loin, après une pause, la première prise étant
            // abandonnée (au plus 3 mots de plus, sans point final).
            'cherche: for n in (1..=8).rev() {
                for abandon in 0..=3 {
                    let b = a + n + abandon;
                    if b + n > gardes.len() || cles[a..a + n] != cles[b..b + n] || cles[a..a + n].iter().any(|c| c.is_empty()) {
                        continue;
                    }
                    let (premier, reprise) = (gardes[a], gardes[b]);
                    let dernier_abandonne = gardes[b - 1];
                    let pause = mots[reprise].debut - mots[dernier_abandonne].fin;
                    // Un seul mot répété ne compte que s'il est bégayé (« je... je »), jamais par insistance.
                    let seul_mot = n == 1;
                    if fin_de_phrase(dernier_abandonne)
                        || pause < 0.2
                        || (seul_mot && (abandon > 0 || insistance(&mots[premier].texte) || pause < 0.25))
                    {
                        continue;
                    }
                    if let (Some(i0), Some(i1)) = (rang[premier], rang[reprise]) {
                        // La reprise doit commencer un îlot, sinon on couperait dans la parole.
                        if i1 > i0 && par_ilot[i1].first() == Some(&reprise) {
                            trouve = Some((i0, i1, b));
                            break 'cherche;
                        }
                    }
                }
            }
            match trouve {
                Some((i0, i1, b)) => {
                    retire[i0..i1].iter_mut().for_each(|r| *r = true);
                    a = b;
                }
                None => a += 1,
            }
        }
    }
    retire
}

/// Les morceaux gardés, en images de la vidéo d'origine.
pub fn segments(analyse: &Analyse, style: &Style, retouches: &Retouches) -> Vec<Segment> {
    let duree = analyse.duree();
    let total = (duree * IPS).round() as u32;
    let debut_utile = retouches.debut.unwrap_or(0.0).clamp(0.0, duree);
    let fin_utile = retouches.fin.unwrap_or(duree).clamp(debut_utile, duree);
    let entiere = |a: f64, b: f64| {
        let (d, f) = ((a * IPS).round() as u32, ((b * IPS).round() as u32).min(total));
        if f > d { vec![Segment { image_debut: d, image_fin: f, fin_phrase: true }] } else { Vec::new() }
    };
    let r = &style.rythme;
    if analyse.sans_parole(r.seuil_db) {
        return entiere(debut_utile, fin_utile);
    }
    let silences = analyse.silences(r.seuil_db, ECART_ILOT.min(r.pause_min));
    let ilots = ilots(&silences, 0.0, duree);
    if ilots.is_empty() {
        return entiere(debut_utile, fin_utile);
    }
    let retire = ilots_retires(&ilots, &analyse.mots, style);
    let mots = &analyse.mots;
    let termine_phrase = |il: (f64, f64)| {
        mots.iter().filter(|m| chevauchement(il, (m.debut, m.fin)) > 0.0).last().is_some_and(|m| m.texte.trim_end().ends_with(['.', '!', '?', '…']))
    };

    // Parties retirées : silences raccourcis, îlots retirés, retouches.
    let mut coupes: Vec<(f64, f64, bool)> = Vec::new();
    let gardes: Vec<usize> = (0..ilots.len()).filter(|&i| !retire[i]).collect();
    if gardes.is_empty() {
        return entiere(debut_utile, fin_utile);
    }
    let (premier, dernier) = (ilots[gardes[0]], ilots[*gardes.last().unwrap()]);
    let [garde_mot, garde_phrase] = r.garde;
    coupes.push((0.0, (premier.0 - garde_mot / 2.0).max(0.0), true));
    coupes.push(((dernier.1 + garde_phrase / 2.0).min(duree), duree, true));
    for paire in gardes.windows(2) {
        let (avant, apres) = (ilots[paire[0]], ilots[paire[1]]);
        let pause = apres.0 - avant.1;
        // Une pause qui contenait des îlots retirés n'est jamais gardée entière.
        let retrait = paire[1] - paire[0] > 1;
        if pause < r.pause_min && !retrait {
            continue;
        }
        let phrase = pause >= PAUSE_PHRASE || termine_phrase(avant);
        let garde = if phrase { garde_phrase } else { garde_mot }.min(pause);
        coupes.push((avant.1 + garde / 2.0, apres.0 - garde / 2.0, phrase));
    }
    coupes.extend(retouches.retirer.iter().map(|&(a, b)| (a.min(b), a.max(b), true)));
    coupes.retain(|c| c.1 - c.0 > 0.0);
    // Les passages à garder retirent les coupes qui les touchent.
    for &(a, b) in &retouches.garder {
        coupes.retain(|c| chevauchement((c.0, c.1), (a, b)) <= 0.0);
    }
    coupes.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Parties gardées entre les coupes, limitées au début et à la fin utiles.
    let mut morceaux: Vec<(f64, f64, bool)> = Vec::new();
    let mut t = debut_utile;
    for (a, b, phrase) in coupes {
        if b <= t {
            continue;
        }
        if a > t {
            morceaux.push((t, a.min(fin_utile), phrase));
        }
        t = t.max(b);
        if t >= fin_utile {
            break;
        }
    }
    if fin_utile > t {
        morceaux.push((t, fin_utile, true));
    }

    // En images entières ; deux morceaux séparés d'une seule image sont réunis.
    let mut segments: Vec<Segment> = Vec::new();
    for (a, b, phrase) in morceaux {
        let (d, f) = ((a * IPS).round() as u32, ((b * IPS).round() as u32).min(total));
        if f <= d {
            continue;
        }
        match segments.last_mut() {
            Some(s) if d <= s.image_fin + 1 => {
                s.image_fin = f.max(s.image_fin);
                s.fin_phrase = phrase;
            }
            _ => segments.push(Segment { image_debut: d, image_fin: f, fin_phrase: phrase }),
        }
    }
    segments.retain(|s| s.images() >= 2);
    if let Some(s) = segments.last_mut() {
        s.fin_phrase = true;
    }
    segments
}

/// Passage du temps d'origine au temps du montage, et retour.
#[derive(Clone, Debug)]
pub struct Correspondance {
    segments: Vec<Segment>,
    departs: Vec<u32>,
    pub images: u32,
}

impl Correspondance {
    pub fn nouvelle(segments: &[Segment]) -> Correspondance {
        let mut departs = Vec::with_capacity(segments.len());
        let mut images = 0;
        for s in segments {
            departs.push(images);
            images += s.images();
        }
        Correspondance { segments: segments.to_vec(), departs, images }
    }

    /// Temps du montage pour un instant de la vidéo d'origine ; None s'il est coupé.
    pub fn vers_montage(&self, t: f64) -> Option<f64> {
        let image = t * IPS;
        self.segments.iter().zip(&self.departs).find_map(|(s, depart)| {
            (image >= s.image_debut as f64 && image <= s.image_fin as f64)
                .then(|| (*depart as f64 + image - s.image_debut as f64) / IPS)
        })
    }

    /// Comme `vers_montage`, mais un instant coupé est ramené au début du morceau gardé suivant.
    pub fn vers_montage_proche(&self, t: f64) -> f64 {
        self.vers_montage(t).unwrap_or_else(|| {
            let image = t * IPS;
            self.segments
                .iter()
                .zip(&self.departs)
                .find(|(s, _)| s.image_debut as f64 > image)
                .map_or(self.images as f64 / IPS, |(_, d)| *d as f64 / IPS)
        })
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    pub fn departs(&self) -> &[u32] {
        &self.departs
    }
}
