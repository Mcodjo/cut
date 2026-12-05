//! Rendu : fabrique la vidéo d'un montage neutre.
//!
//! Sur PC, un seul passage FFmpeg : images gardées, recadrage et zooms, étalonnage, textes dessinés
//! par libass, voix coupée à l'échantillon près, bruitages et musique baissée sous la voix.
//! Le fichier n'apparaît qu'une fois complet et contrôlé.

use crate::analyse::VOIX;
use crate::ass::fichier_ass;
use crate::erreur::{Contexte, Erreur, Resultat};
use crate::execution::{lancer_ffmpeg, vers_fichier, Suivi};
use crate::media::{self, arguments};
use crate::montage::{Montage, Toile};
use crate::outils::{commande, Outils};
use crate::polices;
use crate::son::{self, Effet, Morceau, ECHANTILLONS_PAR_IMAGE, FREQUENCE};
use crate::style::{Etalonnage, TypeTransition};
use serde::Serialize;
use serde_json::Value;
use std::ffi::OsString;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Un seul rendu à la fois : la mémoire du PC ne permet pas plus.
static UN_SEUL_RENDU: Mutex<()> = Mutex::new(());

/// Exécute un montage neutre. FFmpeg sur PC ; Media3 sur Android plus tard.
pub trait MoteurRendu {
    fn rendre(&self, montage: &Montage, sortie: &Path, suivi: &Suivi) -> Resultat<Controle>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qualite {
    Finale,
    /// Rendu rapide et léger, pour se faire une idée.
    Apercu,
}

/// Mesures de la vidéo produite.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Controle {
    pub images: u64,
    pub largeur: u32,
    pub hauteur: u32,
    pub duree_image: f64,
    pub duree_son: f64,
}

pub struct RenduFfmpeg {
    pub outils: Outils,
    /// Dossier de travail : voix coupée, sous-titres, polices.
    pub dossier: PathBuf,
    pub qualite: Qualite,
    /// Nombre d'images rendues au plus (aperçu court) ; tout le montage sinon.
    pub limite: Option<u64>,
}

fn nombre(v: f64) -> String {
    let t = format!("{v:.4}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn pair(v: f64) -> u64 {
    ((v / 2.0).round() as u64).max(1) * 2
}

/// Images gardées : celles des plans, en nombre d'images de la source à 30 images par seconde.
fn selection(m: &Montage) -> String {
    let termes: Vec<String> =
        m.plans.iter().map(|p| format!("between(n,{},{})", p.source_debut, p.source_fin.saturating_sub(1))).collect();
    format!("select='{}'", termes.join("+"))
}

/// La vidéo d'origine posée dans l'image : recadrée, ou entière sur un fond flouté.
fn toile(t: &Toile, w: u32, h: u32) -> String {
    let (lw, lh) = (pair(t.largeur), pair(t.hauteur));
    if t.flou <= 0.0 {
        let x = (-t.x).round().clamp(0.0, (lw.saturating_sub(w as u64)) as f64);
        let y = (-t.y).round().clamp(0.0, (lh.saturating_sub(h as u64)) as f64);
        return format!("scale={lw}:{lh},crop={w}:{h}:{}:{},setsar=1", x as u64, y as u64);
    }
    // Fond : la même vidéo agrandie jusqu'à couvrir l'image, floutée, calculée en quart de taille pour aller vite.
    let ratio = t.largeur / t.hauteur.max(1.0);
    let (cw, ch) = if ratio > w as f64 / h as f64 { (h as f64 * ratio, h as f64) } else { (w as f64, w as f64 / ratio) };
    let (qw, qh) = (pair(w as f64 / 4.0), pair(h as f64 / 4.0));
    let (fw, fh) = (pair(cw / 4.0).max(qw), pair(ch / 4.0).max(qh));
    format!(
        "split=2[fond0][avant0];[fond0]scale={fw}:{fh},crop={qw}:{qh},gblur=sigma={},eq=brightness=-0.05:saturation=0.9,scale={w}:{h},setsar=1[fond1];\
         [avant0]scale={lw}:{lh},setsar=1[avant1];[fond1][avant1]overlay={}:{}",
        nombre((t.flou / 4.0).max(1.0)),
        t.x.round() as i64,
        t.y.round() as i64
    )
}

/// Zoom de chaque image du montage (variable `i`, à partir de 0) ; rien quand l'image ne zoome jamais.
/// Le second élément dit si le zoom bouge pendant un plan (il faut alors un zoom au point près).
fn zoom(m: &Montage, i: &str) -> Option<(String, bool)> {
    let mut termes: Vec<String> = Vec::new();
    let mut bouge = false;
    for p in &m.plans {
        let (a, b) = (p.debut, p.debut + p.images.max(1) - 1);
        let [z0, z1] = p.zoom;
        if (z1 - z0).abs() > 1e-6 {
            bouge = true;
            let pente = (z1 - z0) / p.images.max(1) as f64;
            termes.push(format!("between({i},{a},{b})*({}+{}*({i}-{a}))", nombre(z0 - 1.0), nombre(pente)));
        } else if (z0 - 1.0).abs() > 1e-6 {
            termes.push(format!("between({i},{a},{b})*{}", nombre(z0 - 1.0)));
        }
    }
    // Transition « zoom » : l'image arrive plus serrée et se pose en 8 images.
    let coups: Vec<String> = m
        .transitions
        .iter()
        .filter(|t| t.genre == TypeTransition::Zoom)
        .map(|t| format!("between({i},{},{})*0.14*pow(1-({i}-{})/8,2)", t.image, t.image + 7, t.image))
        .collect();
    if termes.is_empty() && coups.is_empty() {
        return None;
    }
    let mut z = format!("(1+{})", if termes.is_empty() { "0".into() } else { termes.join("+") });
    if !coups.is_empty() {
        bouge = true;
        let _ = write!(z, "*(1+{})", coups.join("+"));
    }
    Some((z, bouge))
}

fn filtre_zoom(m: &Montage) -> Option<String> {
    let (w, h) = (m.format.largeur as f64, m.format.hauteur as f64);
    let (cx, cy) = (nombre(m.toile.centre[0] * w), nombre(m.toile.centre[1] * h));
    let (_, bouge) = zoom(m, "in")?;
    if !bouge {
        // Zoom fixe pendant chaque plan : un simple recadrage suffit.
        let (z, _) = zoom(m, "in")?;
        return Some(format!(
            "zoompan=z='{z}':x='{cx}*(1-1/zoom)':y='{cy}*(1-1/zoom)':d=1:s={}x{}:fps={}",
            m.format.largeur, m.format.hauteur, m.images_par_seconde
        ));
    }
    // Zoom qui avance pendant le plan : la perspective place le cadre au point près, sans tremblement.
    // Son compteur d'images commence à 1.
    let (z, _) = zoom(m, "(in-1)")?;
    let gauche = format!("{cx}*(1-1/{z})");
    let haut = format!("{cy}*(1-1/{z})");
    let droite = format!("{gauche}+{}/{z}", nombre(w));
    let bas = format!("{haut}+{}/{z}", nombre(h));
    Some(format!(
        "perspective=x0='{gauche}':y0='{haut}':x1='{droite}':y1='{haut}':x2='{gauche}':y2='{bas}':x3='{droite}':y3='{bas}':eval=frame:interpolation=linear"
    ))
}

/// Étalonnages de l'application actuelle, repris tels quels.
fn etalonnage(e: Etalonnage) -> Option<&'static str> {
    match e {
        Etalonnage::Doux => Some("curves=all='0/0 0.18/0.15 0.5/0.5 0.82/0.85 1/1',eq=saturation=1.1,colorbalance=rm=0.015:bm=-0.015,vignette=PI/6"),
        Etalonnage::Marque => Some("curves=all='0/0 0.12/0.08 0.5/0.5 0.88/0.92 1/1',eq=saturation=1.3,colorbalance=rm=0.03:gm=-0.01:bm=-0.02,vignette=PI/5"),
        Etalonnage::NoirBlanc => Some("hue=s=0,curves=all='0/0 0.18/0.15 0.5/0.5 0.82/0.85 1/1',vignette=PI/6"),
        Etalonnage::Aucun => None,
    }
}

/// Entrées de FFmpeg, dans l'ordre : vidéo, voix coupée, puis bruitages, musique et logo s'il y en a.
struct Entrees {
    arguments: Vec<OsString>,
    effets: Option<usize>,
    musique: Option<usize>,
    logo: Option<usize>,
}

impl RenduFfmpeg {
    pub fn nouveau(outils: Outils, dossier: impl Into<PathBuf>) -> RenduFfmpeg {
        RenduFfmpeg { outils, dossier: dossier.into(), qualite: Qualite::Finale, limite: None }
    }

    /// Voix du montage : coupée aux mêmes images que la vidéo, au nombre d'échantillons près.
    fn preparer_voix(&self, m: &Montage, suivi: &Suivi) -> Resultat<PathBuf> {
        let coupee = self.dossier.join("voix_montee.wav");
        let morceaux: Vec<Morceau> =
            m.plans.iter().map(|p| Morceau { debut: p.source_debut as u32, fin: p.source_fin as u32 }).collect();
        if !m.son.voix {
            let total: u64 = morceaux.iter().map(|p| p.images() as u64).sum::<u64>() * ECHANTILLONS_PAR_IMAGE as u64;
            son::silence_wav(&coupee, total)?;
            return Ok(coupee);
        }
        let voix = match &m.voix {
            Some(v) if v.is_file() => v.clone(),
            _ => {
                let v = self.dossier.join(VOIX);
                if !v.is_file() {
                    media::extraire_voix(&self.outils, &m.source, &v, FREQUENCE, suivi)?;
                }
                v
            }
        };
        son::couper_wav(&voix, &coupee, &morceaux)?;
        Ok(coupee)
    }

    fn preparer_effets(&self, m: &Montage) -> Resultat<Option<PathBuf>> {
        let sons: Vec<(f64, f32, Vec<i16>)> = m
            .son
            .effets
            .iter()
            .filter_map(|e| Some((e.image as f64 / m.images_par_seconde as f64, 10f64.powf(e.niveau / 20.0) as f32, son::bruitage(&e.son)?)))
            .collect();
        if sons.is_empty() {
            return Ok(None);
        }
        let chemin = self.dossier.join("effets.wav");
        let effets: Vec<Effet> = sons.iter().map(|(t, n, s)| Effet { instant: *t, niveau: *n, son: s }).collect();
        son::piste_effets(&chemin, m.duree(), &effets)?;
        Ok(Some(chemin))
    }

    fn entrees(&self, m: &Montage, voix: &Path, effets: Option<&Path>) -> Entrees {
        let mut a = arguments(["-i"]);
        a.push(m.source.clone().into());
        a.extend(arguments(["-i"]));
        a.push(voix.into());
        let mut suivante = 2;
        let mut prendre = || {
            suivante += 1;
            suivante - 1
        };
        let effets = effets.map(|e| {
            a.extend(arguments(["-i"]));
            a.push(e.into());
            prendre()
        });
        let musique = m.son.musique.as_ref().filter(|mu| mu.chemin.is_file()).map(|mu| {
            a.extend(arguments(["-stream_loop", "-1", "-i"]));
            a.push(mu.chemin.clone().into());
            prendre()
        });
        let logo = m.logo.as_ref().filter(|l| l.is_file()).map(|l| {
            a.extend(arguments(["-i"]));
            a.push(l.into());
            prendre()
        });
        Entrees { arguments: a, effets, musique, logo }
    }

    /// Le graphe de filtres complet, images et son.
    fn graphe(&self, m: &Montage, e: &Entrees, gain: f64, images: u64) -> String {
        let (w, h) = (m.format.largeur, m.format.hauteur);
        let ips = m.images_par_seconde;
        let mut chaine = vec![format!("fps={ips}:start_time=0"), selection(m), format!("setpts=N/{ips}/TB")];
        if (m.vitesse - 1.0).abs() > 1e-6 {
            chaine.push(format!("setpts=PTS/{},fps={ips}", nombre(m.vitesse)));
        }
        // Une source plus courte que prévu est prolongée par sa dernière image : jamais d'image manquante.
        chaine.push("tpad=stop=-1:stop_mode=clone".into());
        chaine.push(toile(&m.toile, w, h));
        chaine.extend(filtre_zoom(m));
        chaine.extend(etalonnage(m.image.etalonnage).map(String::from));
        chaine.push("subtitles=f=sous_titres.ass:fontsdir=polices".into());
        let mut graphe = format!("[0:v]{}", chaine.join(","));
        if let Some(n) = e.logo {
            let lw = pair(w as f64 * 0.14);
            let _ = write!(
                graphe,
                "[image0];[{n}:v]format=rgba,scale={lw}:-1,colorchannelmixer=aa=0.92[logo];[image0][logo]overlay=x={}:y={}:format=auto",
                (w as f64 * 0.95) as u64 - lw,
                (h as f64 * 0.035) as u64
            );
        }
        if self.qualite == Qualite::Apercu {
            let _ = write!(graphe, ",scale={}:{}", pair(w as f64 / 2.0), pair(h as f64 / 2.0));
        }
        graphe.push_str(",format=yuv420p[v];");

        // Son : voix nettoyée et mise au bon volume, bruitages, musique qui s'efface sous la voix.
        let mut voix = String::from("[1:a]highpass=f=70");
        if m.son.bruit_fond && m.son.voix {
            voix.push_str(",afftdn=nr=12:nf=-45:tn=1");
        }
        let _ = write!(voix, ",volume={}dB,acompressor=threshold=-18dB:ratio=3:attack=5:release=150", nombre(gain));
        if (m.vitesse - 1.0).abs() > 1e-6 {
            let _ = write!(voix, ",atempo={}", nombre(m.vitesse));
        }
        let mut melange = vec!["[voix]".to_string()];
        match e.musique {
            Some(n) => {
                let volume = m.son.musique.as_ref().map_or(0.14, |mu| mu.volume);
                let _ = write!(
                    graphe,
                    "{voix},asplit=2[voix][cle];[{n}:a]aresample={FREQUENCE},aformat=channel_layouts=mono,volume={}[musique0];\
                     [musique0][cle]sidechaincompress=threshold=0.02:ratio=8:attack=20:release=400[musique];",
                    nombre(volume)
                );
                melange.push("[musique]".into());
            }
            None => {
                let _ = write!(graphe, "{voix}[voix];");
            }
        }
        if let Some(n) = e.effets {
            melange.push(format!("[{n}:a]"));
        }
        let echantillons = images * ECHANTILLONS_PAR_IMAGE as u64;
        let final_son = format!(
            "alimiter=limit=0.89:level=0,aformat=sample_rates={FREQUENCE}:channel_layouts=stereo,apad=whole_len={echantillons},atrim=end_sample={echantillons}[a]"
        );
        if melange.len() == 1 {
            let _ = write!(graphe, "[voix]{final_son}");
        } else {
            let _ = write!(graphe, "{}amix=inputs={}:duration=first:normalize=0,{final_son}", melange.join(""), melange.len());
        }
        graphe
    }
}

impl MoteurRendu for RenduFfmpeg {
    fn rendre(&self, m: &Montage, sortie: &Path, suivi: &Suivi) -> Resultat<Controle> {
        let _seul = UN_SEUL_RENDU.lock().unwrap_or_else(|e| e.into_inner());
        if m.images == 0 || m.plans.is_empty() {
            return Err(Erreur::nouvelle("Rien à rendre : le montage ne garde aucune image."));
        }
        if !m.source.is_file() {
            return Err(Erreur::Message(format!("Vidéo introuvable : « {} ».", media::nom(&m.source))));
        }
        self.outils.verifier_rendu()?;
        // FFmpeg travaille dans le dossier de travail : tous les chemins qu'il reçoit sont complets.
        let complet = |p: &Path| std::path::absolute(p).contexte("Chemin du fichier");
        let dossier = complet(&self.dossier)?;
        let sortie = &complet(sortie)?;
        let mut m = m.clone();
        m.source = complet(&m.source)?;
        if let Some(v) = &m.voix {
            m.voix = Some(complet(v)?);
        }
        if let Some(mu) = &mut m.son.musique {
            mu.chemin = complet(&mu.chemin)?;
        }
        if let Some(l) = &m.logo {
            m.logo = Some(complet(l)?);
        }
        let m = &m;
        let ici = RenduFfmpeg { outils: self.outils.clone(), dossier, qualite: self.qualite, limite: self.limite };
        ici.rendre_dans_le_dossier(m, sortie, suivi)
    }
}

impl RenduFfmpeg {
    fn rendre_dans_le_dossier(&self, m: &Montage, sortie: &Path, suivi: &Suivi) -> Resultat<Controle> {
        std::fs::create_dir_all(&self.dossier).contexte("Création du dossier de travail")?;
        let images = self.limite.map_or(m.images, |l| l.min(m.images)).max(1);

        let voix = self.preparer_voix(m, &suivi.etape(0.0, 0.05))?;
        suivi.verifier()?;
        let mesure = son::sonie(&voix)?;
        let gain = mesure.map_or(0.0, |s| (m.son.sonie - s).clamp(-20.0, 24.0));
        let effets = self.preparer_effets(m)?;
        std::fs::write(self.dossier.join("sous_titres.ass"), fichier_ass(m)).contexte("Écriture des sous-titres")?;
        polices::ecrire(&self.dossier.join("polices"))?;

        let entrees = self.entrees(m, &voix, effets.as_deref());
        // Le graphe peut être long (un terme par plan) : il passe par un fichier.
        std::fs::write(self.dossier.join("graphe.txt"), self.graphe(m, &entrees, gain, images)).contexte("Écriture du graphe")?;
        let (preset, crf) = match self.qualite {
            Qualite::Finale => ("medium", "18"),
            Qualite::Apercu => ("veryfast", "26"),
        };
        let images_texte = images.to_string();
        let ips = m.images_par_seconde.to_string();
        let duree = images as f64 / m.images_par_seconde as f64;
        let etape = suivi.etape(0.05, 0.98);
        vers_fichier(sortie, |provisoire| {
            let mut args = entrees.arguments.clone();
            args.extend(arguments([
                "-/filter_complex", "graphe.txt", "-map", "[v]", "-map", "[a]",
                "-c:v", "libx264", "-preset", preset, "-crf", crf, "-pix_fmt", "yuv420p",
                "-r", &ips, "-fps_mode", "cfr", "-frames:v", &images_texte,
                "-c:a", "aac", "-b:a", "192k", "-ar", "48000",
                "-movflags", "+faststart", "-f", "mp4",
            ]));
            args.push(provisoire.into());
            lancer_ffmpeg(&self.outils, Some(&self.dossier), &args, duree, &etape)?;
            let c = controler(&self.outils, provisoire)?;
            let ecart = (c.duree_image - c.duree_son).abs();
            if c.images != images || ecart > 1.0 / m.images_par_seconde as f64 + 1e-3 {
                return Err(Erreur::Message(format!(
                    "Contrôle de la vidéo : {} images au lieu de {images}, image {:.3} s et son {:.3} s.",
                    c.images, c.duree_image, c.duree_son
                )));
            }
            Ok(c)
        })
        .inspect(|_| suivi.avancer(1.0))
    }
}

/// Mesure une vidéo produite : nombre d'images, durées de l'image et du son.
pub fn controler(outils: &Outils, video: &Path) -> Resultat<Controle> {
    let sortie = commande(&outils.ffprobe)
        .args(["-v", "error", "-count_packets", "-show_entries", "stream=codec_type,nb_read_packets,duration,width,height", "-of", "json"])
        .arg(video)
        .output()
        .contexte("Contrôle de la vidéo")?;
    let json: Value = serde_json::from_slice(&sortie.stdout).map_err(|_| Erreur::nouvelle("Contrôle de la vidéo : FFprobe n'a rien rendu de lisible."))?;
    let flux = json["streams"].as_array().cloned().unwrap_or_default();
    let image = flux.iter().find(|f| f["codec_type"] == "video").ok_or_else(|| Erreur::nouvelle("Contrôle de la vidéo : aucune image."))?;
    let son = flux.iter().find(|f| f["codec_type"] == "audio");
    let nombre = |v: &Value| v.as_f64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0.0);
    Ok(Controle {
        images: nombre(&image["nb_read_packets"]) as u64,
        largeur: nombre(&image["width"]) as u32,
        hauteur: nombre(&image["height"]) as u32,
        duree_image: nombre(&image["duration"]),
        duree_son: son.map_or(0.0, |s| nombre(&s["duration"])),
    })
}
