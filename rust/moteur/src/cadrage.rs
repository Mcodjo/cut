//! Cadrage : où la vidéo d'origine se place dans l'image, et de combien chaque plan zoome.
//!
//! La personne reste dans l'image : la vidéo est recadrée autour d'elle, et les zooms
//! se font vers son visage, qui ne bouge donc pas à l'écran quand le plan change.

use crate::analyse::Personne;
use crate::media::InfosMedia;
use crate::montage::{Format, Plan, Toile};
use crate::style::{Auto, Cadrage, Mouvement};
use serde::{Deserialize, Serialize};

/// Hauteur des yeux dans l'image quand la vidéo est recadrée : un peu au-dessus du tiers.
const HAUTEUR_VISAGE: f64 = 0.36;
/// Flou du fond, pour une image de 1080 points de large, quand le style laisse choisir.
const FLOU_AUTO: f64 = 36.0;
/// Un plan plus court garde le zoom du précédent : alterner si vite ferait sauter l'image.
const PLAN_COURT: u64 = 18;

/// Ce que le cadrage a décidé, pour l'expliquer à l'utilisateur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choix {
    /// La vidéo couvre toute l'image, recadrée autour de la personne.
    Recadree,
    /// La vidéo entière au centre, sur un fond flouté tiré d'elle-même.
    FondFlou,
}

/// Place de la vidéo d'origine dans l'image du format demandé.
pub fn toile(infos: &InfosMedia, personne: &Personne, format: Format, flou_fond: Auto) -> Toile {
    let (sw, sh) = (infos.largeur.max(1) as f64, infos.hauteur.max(1) as f64);
    let (w, h) = (format.largeur as f64, format.hauteur as f64);
    let ecart = (sw / sh) / (w / h);
    let differe = !(1.0 / 1.01..=1.01).contains(&ecart);
    let connue = personne.certitude >= 0.3;
    let flou = match flou_fond {
        Auto::Valeur(v) if v <= 0.0 => None,
        Auto::Valeur(v) => differe.then_some(v),
        // Sans personne repérée, une vidéo très différente du format est montrée entière.
        Auto::Auto => (!(1.0 / 1.3..=1.3).contains(&ecart) && !connue).then_some(FLOU_AUTO),
    };
    let (px, py) = (personne.x.clamp(0.0, 1.0), personne.y.clamp(0.0, 1.0));
    match flou {
        None => {
            let k = (w / sw).max(h / sh);
            let (lw, lh) = (sw * k, sh * k);
            let x = -(px * lw - w * 0.5).clamp(0.0, lw - w);
            let y = -(py * lh - h * HAUTEUR_VISAGE).clamp(0.0, lh - h);
            Toile { largeur: lw, hauteur: lh, x, y, flou: 0.0, centre: centre((px * lw + x) / w, (py * lh + y) / h) }
        }
        Some(f) => {
            let k = (w / sw).min(h / sh);
            let (lw, lh) = (sw * k, sh * k);
            let (x, y) = ((w - lw) / 2.0, (h - lh) / 2.0);
            let flou = f * w.min(h) / 1080.0;
            Toile { largeur: lw, hauteur: lh, x, y, flou, centre: centre((x + px * lw) / w, (y + py * lh) / h) }
        }
    }
}

/// Point fixe des zooms, gardé loin des bords pour que le zoom reste dans la vidéo.
fn centre(x: f64, y: f64) -> [f64; 2] {
    [x.clamp(0.2, 0.8), y.clamp(0.2, 0.8)]
}

pub fn choix(toile: &Toile) -> Choix {
    if toile.flou > 0.0 { Choix::FondFlou } else { Choix::Recadree }
}

/// Donne à chaque plan son zoom de début et de fin, selon le mouvement du style.
pub fn zooms(plans: &mut [Plan], cadrage: &Cadrage) {
    let [z0, z1] = cadrage.zoom;
    match cadrage.mouvement {
        Mouvement::Fixe => plans.iter_mut().for_each(|p| p.zoom = [z0, z0]),
        Mouvement::Coupe => {
            // Un plan sur deux est plus serré : la coupe se voit moins.
            let mut serre = false;
            for (i, p) in plans.iter_mut().enumerate() {
                if i > 0 && p.images >= PLAN_COURT {
                    serre = !serre;
                }
                let z = if serre { z1 } else { z0 };
                p.zoom = [z, z];
            }
        }
        Mouvement::Doux => {
            // Lente avancée vers le visage pendant chaque phrase, puis retour au plan large.
            let mut debut = 0;
            while debut < plans.len() {
                let fin = (debut..plans.len()).find(|&i| plans[i].fin_phrase).map_or(plans.len(), |i| i + 1);
                let premiere = plans[debut].debut;
                let duree = (plans[fin - 1].debut + plans[fin - 1].images - premiere).max(1) as f64;
                for p in &mut plans[debut..fin] {
                    let a = (p.debut - premiere) as f64 / duree;
                    let b = (p.debut + p.images - premiere) as f64 / duree;
                    p.zoom = [z0 + (z1 - z0) * a, z0 + (z1 - z0) * b];
                }
                debut = fin;
            }
        }
    }
}
