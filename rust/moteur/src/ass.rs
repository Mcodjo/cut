//! Fichier ASS dessiné par libass dans FFmpeg : sous-titres, habillage et effets de coupe.
//!
//! Tout ce qui se dessine par-dessus l'image passe par ce fichier, sauf le logo (une image).

use crate::montage::{Apparence, Genre, Montage};
use crate::polices::{self, Police};
use crate::sous_titres::{Cote, Legende};
use crate::style::{Animation, Fond, TypeTransition};
use crate::texte::couleur;
use std::fmt::Write;

const NOIR_TEXTE: &str = "#111111";

/// Couleur de style ASS (&HAABBGGRR) ; transparence de 0 (opaque) à 255.
fn couleur_style(hexa: &str, transparence: u8) -> String {
    let (r, g, b) = couleur(hexa).unwrap_or((255, 255, 255));
    format!("&H{transparence:02X}{b:02X}{g:02X}{r:02X}")
}

/// Couleur pour une balise \1c.
fn couleur_balise(hexa: &str) -> String {
    let (r, g, b) = couleur(hexa).unwrap_or((255, 255, 255));
    format!("&H{b:02X}{g:02X}{r:02X}&")
}

/// Une couleur claire appelle un texte sombre.
fn est_claire(hexa: &str) -> bool {
    let (r, g, b) = couleur(hexa).unwrap_or((255, 255, 255));
    0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64 > 150.0
}

/// Heure ASS d'une image. Les centièmes sont arrondis vers le bas : l'image `image` est la première montrée.
pub fn heure(image: u64, ips: u32) -> String {
    let cs = image * 100 / ips.max(1) as u64;
    format!("{}:{:02}:{:02}.{:02}", cs / 360_000, (cs / 6000) % 60, (cs / 100) % 60, cs % 100)
}

/// Texte de l'utilisateur rendu inoffensif : une accolade ou une barre oblique inverse reste du texte,
/// jamais une commande qui déplacerait ou cacherait les sous-titres.
pub fn echapper(texte: &str) -> String {
    let mut s = String::with_capacity(texte.len() + 8);
    for c in texte.chars() {
        match c {
            '{' => s.push_str("\\{"),
            '}' => s.push_str("\\}"),
            '\\' => s.push('/'),
            '\n' | '\r' | '\t' => s.push(' '),
            c if c.is_control() => {}
            c => s.push(c),
        }
    }
    s
}

fn nombre(v: f64) -> String {
    let t = format!("{v:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Coupe un texte en lignes qui tiennent dans `largeur`.
fn couper(texte: &str, police: &Police, taille: f64, largeur: f64) -> Vec<String> {
    let mut lignes: Vec<String> = Vec::new();
    for mot in texte.split_whitespace() {
        match lignes.last_mut() {
            Some(l) if police.largeur(&format!("{l} {mot}"), taille) <= largeur => {
                l.push(' ');
                l.push_str(mot);
            }
            _ => lignes.push(mot.to_string()),
        }
    }
    lignes
}

struct Ecriture {
    texte: String,
    ips: u32,
}

impl Ecriture {
    fn evenement(&mut self, couche: u32, debut: u64, fin: u64, style: &str, texte: &str) {
        if fin > debut {
            let _ = writeln!(self.texte, "Dialogue: {couche},{},{},{style},,0,0,0,,{texte}", heure(debut, self.ips), heure(fin, self.ips));
        }
    }
}

/// Lignes d'une légende, avec le mot `actif` (rang dans la légende) écrit en couleur d'accent.
fn texte_legende(l: &Legende, actif: Option<usize>, app: &Apparence) -> String {
    let (accent, base) = (couleur_balise(&app.accent), couleur_balise(&app.couleur));
    let mut rang = 0;
    let lignes: Vec<String> = l
        .lignes
        .iter()
        .map(|ligne| {
            let mots: Vec<String> = ligne
                .iter()
                .map(|m| {
                    let t = echapper(&m.texte);
                    let r = rang;
                    rang += 1;
                    if Some(r) == actif { format!("{{\\1c{accent}}}{t}{{\\1c{base}}}") } else { t }
                })
                .collect();
            mots.join(" ")
        })
        .collect();
    lignes.join("\\N")
}

fn position(l: &Legende, m: &Montage) -> String {
    let app = &m.apparence;
    let (x, an) = match l.cote {
        Cote::Centre => (m.format.largeur as f64 / 2.0, 5),
        Cote::Gauche => (app.x_gauche, 6),
        Cote::Droite => (app.x_droite, 4),
    };
    let mut p = format!("\\an{an}\\pos({},{})", nombre(x), nombre(app.y));
    if l.echelle < 0.999 {
        let e = nombre(l.echelle * 100.0);
        let _ = write!(p, "\\fscx{e}\\fscy{e}");
    }
    if app.fond == Fond::Ombre {
        let _ = write!(p, "\\blur{}", nombre((app.taille * 0.05).max(1.0)));
    }
    p
}

fn style_legende(app: &Apparence, police: &Police) -> String {
    let t = app.taille;
    let (bord, contour, ombre, couleur_bord, couleur_ombre) = match app.fond {
        Fond::Contour => (1, t * 0.075, t * 0.035, couleur_style("#000000", 0x10), couleur_style("#000000", 0x70)),
        Fond::Bandeau => (3, t * 0.2, 0.0, couleur_style("#000000", 0x48), couleur_style("#000000", 0xFF)),
        Fond::Ombre => (1, t * 0.02, t * 0.05, couleur_style("#000000", 0x60), couleur_style("#000000", 0x50)),
    };
    format!(
        "Style: Legende,{},{},{},{},{},{},{},{},0,0,100,100,0,0,{bord},{},{},5,0,0,0,1",
        police.famille,
        nombre(police.taille_ass(t)),
        couleur_style(&app.couleur, 0),
        couleur_style(&app.accent, 0),
        couleur_bord,
        couleur_ombre,
        if police.gras { -1 } else { 0 },
        if police.italique { -1 } else { 0 },
        nombre(contour),
        nombre(ombre),
    )
}

fn style_habillage(app: &Apparence, police: &Police) -> String {
    let t = app.taille * 0.8;
    let texte = if est_claire(&app.accent) { NOIR_TEXTE } else { "#FFFFFF" };
    format!(
        "Style: Habillage,{},{},{},{},{},{},{},{},0,0,100,100,0,0,3,{},0,5,0,0,0,1",
        police.famille,
        nombre(police.taille_ass(t)),
        couleur_style(texte, 0),
        couleur_style(texte, 0),
        couleur_style(&app.accent, 0),
        couleur_style("#000000", 0xFF),
        if police.gras { -1 } else { 0 },
        if police.italique { -1 } else { 0 },
        nombre(t * 0.28),
    )
}

/// Rectangle plein, dessiné en coordonnées de l'image.
fn rectangle(x: f64, y: f64, l: f64, h: f64) -> String {
    let (x2, y2) = (x + l, y + h);
    format!("m {} {} l {} {} {} {} {} {}", nombre(x), nombre(y), nombre(x2), nombre(y), nombre(x2), nombre(y2), nombre(x), nombre(y2))
}

fn forme(dessin: &str, reglages: &str) -> String {
    format!("{{\\an7\\pos(0,0)\\bord0\\shad0{reglages}\\p1}}{dessin}{{\\p0}}")
}

/// Le fichier ASS complet d'un montage.
pub fn fichier_ass(m: &Montage) -> String {
    let app = &m.apparence;
    let police = polices::police(&app.police);
    let (w, h) = (m.format.largeur as f64, m.format.hauteur as f64);
    let mut e = Ecriture { texte: String::new(), ips: m.images_par_seconde };
    let _ = write!(
        e.texte,
        "[Script Info]\n; Fabriqué par Motivy\nScriptType: v4.00+\nPlayResX: {}\nPlayResY: {}\nWrapStyle: 2\nScaledBorderAndShadow: yes\nYCbCr Matrix: None\n\n\
         [V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
         {}\n{}\nStyle: Forme,{},20,&H00FFFFFF,&H00FFFFFF,&H00000000,&HFF000000,0,0,0,0,100,100,0,0,1,0,0,7,0,0,0,1\n\n\
         [Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
        m.format.largeur,
        m.format.hauteur,
        style_legende(app, police),
        style_habillage(app, police),
        police.famille,
    );

    if m.image.bandes {
        let bande = (h * 0.07).round();
        let dessin = format!("{} {}", rectangle(0.0, 0.0, w, bande), rectangle(0.0, h - bande, w, bande));
        e.evenement(0, 0, m.images, "Forme", &forme(&dessin, "\\1c&H000000&"));
    }

    for l in &m.legendes {
        let pos = position(l, m);
        match app.animation {
            Animation::MotParMot => {
                let mots: Vec<_> = l.mots().collect();
                for (k, mot) in mots.iter().enumerate() {
                    let debut = if k == 0 { l.debut } else { mot.debut };
                    let fin = mots.get(k + 1).map_or(l.fin, |s| s.debut);
                    e.evenement(1, debut, fin, "Legende", &format!("{{{pos}}}{}", texte_legende(l, Some(k), app)));
                }
            }
            Animation::Ligne => {
                let texte = format!("{{{pos}\\fad(90,0)}}{}", texte_legende(l, l.cle, app));
                e.evenement(1, l.debut, l.fin, "Legende", &texte);
            }
            Animation::Aucune => e.evenement(1, l.debut, l.fin, "Legende", &format!("{{{pos}}}{}", texte_legende(l, None, app))),
        }
    }

    for i in &m.incrustations {
        let texte = if app.majuscules { i.texte.to_uppercase() } else { i.texte.clone() };
        let (taille, largeur, place) = match i.genre {
            Genre::Titre => (app.taille * 0.8, w * 0.84, format!("\\an8\\pos({},{})\\fad(150,250)", nombre(w / 2.0), nombre(h * 0.1))),
            Genre::AppelAction => {
                let y = if app.y > h * 0.7 { h * 0.2 } else { h * 0.86 };
                (app.taille * 0.8, w * 0.84, format!("\\an5\\pos({},{})\\fad(200,0)", nombre(w / 2.0), nombre(y)))
            }
            Genre::Etape => {
                let t = app.taille * 0.5;
                (t, w * 0.5, format!("\\an7\\pos({},{})\\fs{}\\bord{}\\fad(120,200)", nombre(w * 0.06), nombre(h * 0.08), nombre(police.taille_ass(t)), nombre(t * 0.3)))
            }
        };
        let lignes: Vec<String> = couper(&texte, police, taille, largeur).iter().map(|l| echapper(l)).collect();
        e.evenement(2, i.debut, i.fin, "Habillage", &format!("{{{place}}}{}", lignes.join("\\N")));
    }

    if m.barre_progression && m.images > 0 {
        let hauteur = (h * 0.006).round().max(6.0);
        let duree_ms = m.images * 1000 / m.images_par_seconde as u64;
        let reglages = format!("\\1c{}\\fscx0\\t(0,{duree_ms},\\fscx100)", couleur_balise(&app.accent));
        e.evenement(3, 0, m.images, "Forme", &forme(&rectangle(0.0, 0.0, w, hauteur), &reglages));
    }

    let ecran = rectangle(0.0, 0.0, w, h);
    for t in &m.transitions {
        match t.genre {
            TypeTransition::Flash => {
                e.evenement(4, t.image, t.image + 5, "Forme", &forme(&ecran, "\\1c&HFFFFFF&\\1a&H30&\\t(0,160,\\1a&HFF&)"));
            }
            TypeTransition::Fondu => {
                let avant = t.image.saturating_sub(5);
                e.evenement(4, avant, t.image, "Forme", &forme(&ecran, "\\1c&H000000&\\1a&HFF&\\t(0,160,\\1a&H00&)"));
                e.evenement(4, t.image, t.image + 6, "Forme", &forme(&ecran, "\\1c&H000000&\\1a&H00&\\t(0,200,\\1a&HFF&)"));
            }
            // Le zoom se fait sur l'image elle-même, au rendu.
            TypeTransition::Zoom | TypeTransition::Aucune => {}
        }
    }
    e.texte
}
