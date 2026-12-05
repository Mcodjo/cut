//! Traitement du son : silences, coupe au nombre d'images près, piste d'effets.
//!
//! Les fichiers sont lus et écrits par morceaux : une vidéo d'une heure ne remplit pas la mémoire.

use crate::erreur::{Contexte, Erreur, Resultat};
use crate::style::Auto;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

pub const IMAGES_PAR_SECONDE: u32 = 30;
pub const FREQUENCE: u32 = 48_000;
pub const ECHANTILLONS_PAR_IMAGE: usize = (FREQUENCE / IMAGES_PAR_SECONDE) as usize;

const FONDU_ENTREE: usize = FREQUENCE as usize * 8 / 1000;
const FONDU_SORTIE: usize = FREQUENCE as usize * 12 / 1000;
const FENETRE: f64 = 0.02;
const SILENCE_MIN: f64 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Silence {
    pub debut: f64,
    pub fin: f64,
}

/// Niveau de chaque fenêtre de 20 ms, en décibels.
pub fn niveaux(son: &[i16], frequence: u32) -> Vec<f64> {
    let fenetre = (frequence as f64 * FENETRE) as usize;
    let niveau = |f: &[i16]| {
        let energie: f64 = f.iter().map(|v| (*v as f64 / 32768.0).powi(2)).sum();
        20.0 * ((energie / f.len() as f64).sqrt() + 1e-9).log10()
    };
    son.chunks_exact(fenetre.max(1)).map(niveau).collect()
}

/// Le seuil suit le bruit de fond de la prise : 14 dB au-dessus du passage le plus calme,
/// sans jamais monter à moins de 14 dB de la voix.
pub fn seuil(niveaux: &[f64], reglage: Auto) -> f64 {
    if let Auto::Valeur(v) = reglage {
        return v;
    }
    let mut tries = niveaux.to_vec();
    tries.sort_by(f64::total_cmp);
    let rang = |part: f64| tries.get((tries.len() as f64 * part) as usize).copied().unwrap_or(-70.0);
    (rang(0.10) + 14.0).clamp(-70.0, (rang(0.85) - 14.0).max(-45.0))
}

/// Silences d'au moins 0,2 s.
pub fn silences(son: &[i16], frequence: u32, reglage: Auto) -> Vec<Silence> {
    silences_niveaux(&niveaux(son, frequence), reglage, SILENCE_MIN)
}

/// Silences d'au moins `duree_min` secondes, à partir des niveaux par fenêtre de 20 ms.
pub fn silences_niveaux(niveaux: &[f64], reglage: Auto, duree_min: f64) -> Vec<Silence> {
    let seuil = seuil(niveaux, reglage);
    let mut trouves = Vec::new();
    let mut debut = None;
    for (i, calme) in niveaux.iter().map(|n| *n < seuil).chain([false]).enumerate() {
        match (calme, debut) {
            (true, None) => debut = Some(i),
            (false, Some(d)) => {
                let s = Silence { debut: d as f64 * FENETRE, fin: i as f64 * FENETRE };
                if s.fin - s.debut >= duree_min - 1e-9 {
                    trouves.push(s);
                }
                debut = None;
            }
            _ => {}
        }
    }
    trouves
}

/// Niveaux par fenêtre de 20 ms d'un WAV mono, lu par morceaux : une longue vidéo ne remplit pas la mémoire.
pub fn niveaux_wav(chemin: &Path) -> Resultat<Vec<f64>> {
    let action = "Lecture du son";
    let mut f = BufReader::new(File::open(chemin).contexte(action)?);
    let e = entete(&mut f)?;
    let fenetre = ((e.frequence as f64 * FENETRE) as usize).max(1);
    let par_bloc = fenetre * 500;
    let mut niveaux = Vec::with_capacity((e.echantillons as usize / fenetre) + 1);
    let mut restants = e.echantillons as usize;
    while restants >= fenetre {
        let n = restants.min(par_bloc) / fenetre * fenetre;
        let bloc = lire_bloc(&mut f, n).contexte(action)?;
        niveaux.extend(self::niveaux(&bloc, e.frequence));
        restants -= n;
    }
    Ok(niveaux)
}

/// Fréquence et durée (en secondes) d'un WAV mono 16 bits.
pub fn infos_wav(chemin: &Path) -> Resultat<(u32, f64)> {
    let mut f = BufReader::new(File::open(chemin).contexte("Lecture du son")?);
    let e = entete(&mut f)?;
    Ok((e.frequence, e.echantillons as f64 / e.frequence.max(1) as f64))
}

/// Copie les blocs `[debut, fin]` (en secondes) l'un après l'autre, chacun complété de silence
/// jusqu'à `taille` secondes.
pub fn assembler_blocs(depuis: &Path, vers: &Path, blocs: &[(f64, f64)], taille: f64) -> Resultat<()> {
    let action = "Préparation de la voix";
    let mut source = BufReader::new(File::open(depuis).contexte(action)?);
    let e = entete(&mut source)?;
    let par_bloc = (taille * e.frequence as f64).round() as usize;
    let mut sortie = BufWriter::new(File::create(vers).contexte(action)?);
    ecrire_entete(&mut sortie, e.frequence, (par_bloc * blocs.len()) as u64).contexte(action)?;
    for (debut, fin) in blocs {
        let premier = ((debut * e.frequence as f64).round() as u64).min(e.echantillons);
        let dernier = ((fin * e.frequence as f64).round() as u64).min(e.echantillons);
        let n = ((dernier - premier) as usize).min(par_bloc);
        source.seek(SeekFrom::Start(e.position + premier * 2)).contexte(action)?;
        let mut bloc = lire_bloc(&mut source, n).contexte(action)?;
        bloc.resize(par_bloc, 0);
        ecrire_bloc(&mut sortie, &bloc).contexte(action)?;
    }
    sortie.flush().contexte(action)
}

/// Partie gardée, en images : `debut` compris, `fin` exclue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Morceau {
    pub debut: u32,
    pub fin: u32,
}

impl Morceau {
    pub fn images(&self) -> u32 {
        self.fin.saturating_sub(self.debut)
    }
}

struct Entete {
    frequence: u32,
    position: u64,
    echantillons: u64,
}

/// Lit l'en-tête d'un WAV mono 16 bits.
fn entete(f: &mut (impl Read + Seek)) -> Resultat<Entete> {
    let refus = || Erreur::nouvelle("Ce fichier son n'est pas un WAV lisible.");
    let mut tete = [0u8; 12];
    f.read_exact(&mut tete).map_err(|_| refus())?;
    if &tete[..4] != b"RIFF" || &tete[8..] != b"WAVE" {
        return Err(refus());
    }
    let mut frequence = None;
    loop {
        let mut bloc = [0u8; 8];
        f.read_exact(&mut bloc).map_err(|_| refus())?;
        let taille = u32::from_le_bytes([bloc[4], bloc[5], bloc[6], bloc[7]]) as u64;
        if &bloc[..4] == b"data" {
            let position = f.stream_position().contexte("Lecture du son")?;
            let fin = f.seek(SeekFrom::End(0)).contexte("Lecture du son")?;
            // FFmpeg écrit une taille fictive quand la sortie passe par un tube.
            let octets = taille.min(fin - position);
            f.seek(SeekFrom::Start(position)).contexte("Lecture du son")?;
            return Ok(Entete { frequence: frequence.ok_or_else(refus)?, position, echantillons: octets / 2 });
        }
        if &bloc[..4] == b"fmt " && taille >= 16 {
            let mut format = vec![0u8; taille.min(1024) as usize];
            f.read_exact(&mut format).map_err(|_| refus())?;
            if format[2] != 1 || format[14] != 16 {
                return Err(refus());
            }
            frequence = Some(u32::from_le_bytes([format[4], format[5], format[6], format[7]]));
            f.seek(SeekFrom::Current((taille % 2) as i64)).contexte("Lecture du son")?;
        } else {
            f.seek(SeekFrom::Current((taille + taille % 2) as i64)).contexte("Lecture du son")?;
        }
    }
}

fn ecrire_entete(f: &mut impl Write, frequence: u32, echantillons: u64) -> std::io::Result<()> {
    let octets = (echantillons * 2).min(u32::MAX as u64 - 36) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(octets + 36).to_le_bytes())?;
    f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0")?;
    f.write_all(&frequence.to_le_bytes())?;
    f.write_all(&(frequence * 2).to_le_bytes())?;
    f.write_all(b"\x02\0\x10\0data")?;
    f.write_all(&octets.to_le_bytes())
}

fn ecrire_bloc(f: &mut impl Write, bloc: &[i16]) -> std::io::Result<()> {
    let octets: Vec<u8> = bloc.iter().flat_map(|v| v.to_le_bytes()).collect();
    f.write_all(&octets)
}

fn lire_bloc(f: &mut impl Read, nombre: usize) -> std::io::Result<Vec<i16>> {
    let mut octets = vec![0u8; nombre * 2];
    f.read_exact(&mut octets)?;
    Ok(octets.chunks_exact(2).map(|o| i16::from_le_bytes([o[0], o[1]])).collect())
}

pub fn ecrire_wav(vers: &Path, frequence: u32, son: &[i16]) -> Resultat<()> {
    let action = "Écriture du son";
    let mut f = BufWriter::new(File::create(vers).contexte(action)?);
    ecrire_entete(&mut f, frequence, son.len() as u64).contexte(action)?;
    ecrire_bloc(&mut f, son).contexte(action)?;
    f.flush().contexte(action)
}

/// Fréquence et échantillons d'un WAV mono 16 bits.
pub fn lire_wav(depuis: &Path) -> Resultat<(u32, Vec<i16>)> {
    let mut f = BufReader::new(File::open(depuis).contexte("Lecture du son")?);
    let e = entete(&mut f)?;
    Ok((e.frequence, lire_bloc(&mut f, e.echantillons as usize).contexte("Lecture du son")?))
}

/// Met bout à bout les morceaux gardés, avec un fondu très court à chaque raccord.
pub fn couper_wav(depuis: &Path, vers: &Path, morceaux: &[Morceau]) -> Resultat<()> {
    let action = "Coupe du son";
    let mut source = BufReader::new(File::open(depuis).contexte(action)?);
    let e = entete(&mut source)?;
    if e.frequence != FREQUENCE {
        return Err(Erreur::nouvelle("Coupe du son : fréquence inattendue."));
    }
    let total: u64 = morceaux.iter().map(|m| m.images() as u64).sum::<u64>() * ECHANTILLONS_PAR_IMAGE as u64;
    let mut sortie = BufWriter::new(File::create(vers).contexte(action)?);
    ecrire_entete(&mut sortie, FREQUENCE, total).contexte(action)?;
    for m in morceaux {
        let longueur = m.images() as usize * ECHANTILLONS_PAR_IMAGE;
        let debut = m.debut as u64 * ECHANTILLONS_PAR_IMAGE as u64;
        let disponibles = e.echantillons.saturating_sub(debut).min(longueur as u64) as usize;
        source.seek(SeekFrom::Start(e.position + debut * 2)).contexte(action)?;
        let mut faits = 0;
        while faits < longueur {
            let taille = (longueur - faits).min(FREQUENCE as usize);
            let a_lire = disponibles.saturating_sub(faits).min(taille);
            let mut bloc = lire_bloc(&mut source, a_lire).contexte(action)?;
            for (i, v) in bloc.iter_mut().enumerate() {
                let position = faits + i;
                let monte = (position as f32 / FONDU_ENTREE as f32).min(1.0);
                let descend = ((disponibles - 1 - position) as f32 / FONDU_SORTIE as f32).min(1.0);
                *v = (*v as f32 * monte.min(descend)) as i16;
            }
            bloc.resize(taille, 0);
            ecrire_bloc(&mut sortie, &bloc).contexte(action)?;
            faits += taille;
        }
    }
    sortie.flush().contexte(action)
}

/// Un effet sonore posé à un instant du montage.
pub struct Effet<'a> {
    pub instant: f64,
    pub niveau: f32,
    pub son: &'a [i16],
}

/// Écrit la piste des effets sonores, calculée seconde par seconde.
pub fn piste_effets(vers: &Path, duree: f64, effets: &[Effet]) -> Resultat<()> {
    let action = "Écriture des effets sonores";
    let total = (duree * FREQUENCE as f64).round() as usize;
    let mut sortie = BufWriter::new(File::create(vers).contexte(action)?);
    ecrire_entete(&mut sortie, FREQUENCE, total as u64).contexte(action)?;
    for debut in (0..total).step_by(FREQUENCE as usize) {
        let fin = (debut + FREQUENCE as usize).min(total);
        let mut bloc = vec![0f32; fin - debut];
        for e in effets {
            let depart = (e.instant.max(0.0) * FREQUENCE as f64).round() as usize;
            for i in depart.max(debut)..(depart + e.son.len()).min(fin).max(depart.max(debut)) {
                bloc[i - debut] += e.son[i - depart] as f32 * e.niveau;
            }
        }
        let bloc: Vec<i16> = bloc.iter().map(|v| v.clamp(-32768.0, 32767.0) as i16).collect();
        ecrire_bloc(&mut sortie, &bloc).contexte(action)?;
    }
    sortie.flush().contexte(action)
}

/// Bruitages livrés avec Motivy (mono, 16 bits, 48 000 Hz).
const BRUITAGES: [(&str, &[u8]); 5] = [
    ("pop", include_bytes!("../sons/pop.wav")),
    ("swish", include_bytes!("../sons/swish.wav")),
    ("whoosh", include_bytes!("../sons/whoosh.wav")),
    ("clic", include_bytes!("../sons/clic.wav")),
    ("tic", include_bytes!("../sons/tic.wav")),
];

/// Échantillons d'un bruitage livré, ou rien si le nom est inconnu.
pub fn bruitage(nom: &str) -> Option<Vec<i16>> {
    let (_, octets) = BRUITAGES.iter().find(|(n, _)| *n == nom)?;
    let mut f = std::io::Cursor::new(*octets);
    let e = entete(&mut f).ok()?;
    f.seek(SeekFrom::Start(e.position)).ok()?;
    lire_bloc(&mut f, e.echantillons as usize).ok()
}

/// Écrit un silence de `echantillons` échantillons à 48 000 Hz.
pub fn silence_wav(vers: &Path, echantillons: u64) -> Resultat<()> {
    let action = "Écriture du son";
    let mut f = BufWriter::new(File::create(vers).contexte(action)?);
    ecrire_entete(&mut f, FREQUENCE, echantillons).contexte(action)?;
    let bloc = vec![0i16; FREQUENCE as usize];
    let mut restants = echantillons as usize;
    while restants > 0 {
        let n = restants.min(bloc.len());
        ecrire_bloc(&mut f, &bloc[..n]).contexte(action)?;
        restants -= n;
    }
    f.flush().contexte(action)
}

/// Filtre biquadratique, pour la pondération K de la mesure de sonie.
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Biquad {
    fn passer(&mut self, v: f64) -> f64 {
        let s = self.b[0] * v + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [v, self.x[0]];
        self.y = [s, self.y[0]];
        s
    }
}

/// Sonie intégrée d'un WAV mono à 48 000 Hz, en LUFS (norme UIT-R BS.1770) ; rien pour un silence.
pub fn sonie(chemin: &Path) -> Resultat<Option<f64>> {
    let action = "Mesure du volume";
    let mut f = BufReader::new(File::open(chemin).contexte(action)?);
    let e = entete(&mut f)?;
    if e.frequence != FREQUENCE {
        return Err(Erreur::nouvelle("Mesure du volume : fréquence inattendue."));
    }
    let mut etage1 = Biquad {
        b: [1.535_124_859_586_97, -2.691_696_189_406_38, 1.198_392_810_852_85],
        a: [-1.690_659_293_182_41, 0.732_480_774_215_85],
        x: [0.0; 2],
        y: [0.0; 2],
    };
    let mut etage2 = Biquad { b: [1.0, -2.0, 1.0], a: [-1.990_047_454_833_98, 0.990_072_250_366_21], x: [0.0; 2], y: [0.0; 2] };
    // Énergie de chaque tranche de 100 ms ; un bloc de mesure couvre 4 tranches (400 ms, pas de 100 ms).
    let tranche = FREQUENCE as usize / 10;
    let mut energies: Vec<f64> = Vec::new();
    let mut restants = e.echantillons as usize;
    while restants > 0 {
        let n = restants.min(tranche);
        let bloc = lire_bloc(&mut f, n).contexte(action)?;
        let somme: f64 = bloc.iter().map(|v| etage2.passer(etage1.passer(*v as f64 / 32768.0)).powi(2)).sum();
        energies.push(somme);
        restants -= n;
    }
    let blocs: Vec<f64> = energies.windows(4).map(|w| w.iter().sum::<f64>() / (4 * tranche) as f64).collect();
    let sonie_de = |z: f64| -0.691 + 10.0 * z.log10();
    let absolus: Vec<f64> = blocs.into_iter().filter(|z| *z > 0.0 && sonie_de(*z) > -70.0).collect();
    if absolus.is_empty() {
        return Ok(None);
    }
    let relatif = sonie_de(absolus.iter().sum::<f64>() / absolus.len() as f64) - 10.0;
    let gardes: Vec<f64> = absolus.into_iter().filter(|z| sonie_de(*z) > relatif).collect();
    Ok(Some(sonie_de(gardes.iter().sum::<f64>() / gardes.len().max(1) as f64)))
}
