//! Polices livrées avec Motivy (licence SIL OFL 1.1).
//!
//! Elles sont incluses dans le moteur : mesurées pour couper les lignes des sous-titres à la bonne largeur,
//! puis écrites dans le dossier de travail pour que libass dessine exactement les mêmes lettres.

use crate::erreur::{Contexte, Resultat};
use std::path::Path;
use std::sync::OnceLock;

pub struct Police {
    /// Nom employé dans les styles.
    pub nom: &'static str,
    /// Nom de famille que libass cherche dans le fichier.
    pub famille: &'static str,
    /// Demande du gras à libass (la police n'existe qu'en un seul poids : il est épaissi).
    pub gras: bool,
    pub italique: bool,
    pub fichier: &'static str,
    octets: &'static [u8],
    lue: OnceLock<ttf_parser::Face<'static>>,
}

macro_rules! police {
    ($nom:literal, $famille:literal, $gras:literal, $italique:literal, $fichier:literal) => {
        Police {
            nom: $nom,
            famille: $famille,
            gras: $gras,
            italique: $italique,
            fichier: $fichier,
            octets: include_bytes!(concat!("../polices/", $fichier)),
            lue: OnceLock::new(),
        }
    };
}

/// Une police par nom de style, dans l'ordre de `style::POLICES`.
pub static POLICES: [Police; 8] = [
    police!("Poppins", "Poppins", true, false, "Poppins-Bold.ttf"),
    police!("Poppins ExtraBold", "Poppins ExtraBold", false, false, "Poppins-ExtraBold.ttf"),
    police!("Poppins Black", "Poppins Black", false, false, "Poppins-Black.ttf"),
    police!("Plus Jakarta Sans", "Plus Jakarta Sans", true, false, "PlusJakartaSans.ttf"),
    police!("Geist", "Geist", true, false, "Geist.ttf"),
    police!("Fredoka", "Fredoka", true, false, "Fredoka.ttf"),
    police!("Instrument Serif", "Instrument Serif", false, true, "InstrumentSerif-Italic.ttf"),
    police!("IBM Plex Mono", "IBM Plex Mono SemiBold", false, false, "IBMPlexMono-SemiBold.ttf"),
];

const LICENCES: [(&str, &str); 6] = [
    ("OFL-Poppins.txt", include_str!("../polices/OFL-Poppins.txt")),
    ("OFL-PlusJakartaSans.txt", include_str!("../polices/OFL-PlusJakartaSans.txt")),
    ("OFL-Geist.txt", include_str!("../polices/OFL-Geist.txt")),
    ("OFL-Fredoka.txt", include_str!("../polices/OFL-Fredoka.txt")),
    ("OFL-InstrumentSerif.txt", include_str!("../polices/OFL-InstrumentSerif.txt")),
    ("OFL-IBMPlexMono.txt", include_str!("../polices/OFL-IBMPlexMono.txt")),
];

/// La police d'un style ; une police inconnue est remplacée par Poppins.
pub fn police(nom: &str) -> &'static Police {
    POLICES.iter().find(|p| p.nom.eq_ignore_ascii_case(nom)).unwrap_or(&POLICES[0])
}

impl Police {
    fn face(&self) -> &ttf_parser::Face<'static> {
        // Les fichiers sont livrés avec le moteur et vérifiés par les essais : la lecture ne peut pas échouer.
        self.lue.get_or_init(|| ttf_parser::Face::parse(self.octets, 0).expect("police livrée illisible"))
    }

    /// Taille à donner à libass pour des lettres de `em` points : libass compte la hauteur
    /// totale de la police (montant et descendant Windows), pas la hauteur des lettres.
    pub fn taille_ass(&self, em: f64) -> f64 {
        let face = self.face();
        let (montant, descendant) = match face.tables().os2 {
            Some(os2) if os2.windows_ascender() as i32 - (os2.windows_descender() as i32) > 0 => {
                (os2.windows_ascender() as f64, -(os2.windows_descender() as f64))
            }
            _ => (face.ascender() as f64, -(face.descender() as f64)),
        };
        em * (montant + descendant) / face.units_per_em() as f64
    }

    /// Largeur d'un texte en points pour des lettres de `em` points, gras ajouté compris.
    pub fn largeur(&self, texte: &str, em: f64) -> f64 {
        let face = self.face();
        let unites = face.units_per_em() as f64;
        let repli = face.glyph_index('n').and_then(|g| face.glyph_hor_advance(g)).unwrap_or((unites * 0.55) as u16);
        let total: f64 = texte
            .chars()
            .map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).unwrap_or(repli) as f64)
            .sum();
        // libass épaissit chaque lettre d'environ 1/64 de sa taille quand il fabrique le gras.
        let epaississement = if self.gras && face.weight().to_number() < 600 { em / 64.0 } else { 0.0 };
        total * em / unites + epaississement * texte.chars().count() as f64
    }

    pub fn octets(&self) -> &'static [u8] {
        self.octets
    }
}

/// Écrit les polices et leurs licences dans `dossier`, pour libass.
pub fn ecrire(dossier: &Path) -> Resultat<()> {
    let action = "Préparation des polices";
    std::fs::create_dir_all(dossier).contexte(action)?;
    for p in &POLICES {
        let chemin = dossier.join(p.fichier);
        if std::fs::metadata(&chemin).ok().map(|m| m.len() as usize) != Some(p.octets.len()) {
            std::fs::write(&chemin, p.octets).contexte(action)?;
        }
    }
    for (nom, texte) in LICENCES {
        let chemin = dossier.join(nom);
        if !chemin.exists() {
            std::fs::write(chemin, texte).contexte(action)?;
        }
    }
    Ok(())
}
