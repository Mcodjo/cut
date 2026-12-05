//! Les commandes que l'écran peut appeler. Chacune rend un texte français en cas d'échec.

use crate::coffre;
use crate::etat::{Etat, Reglages};
use motivy_moteur::erreur::Erreur;
use motivy_moteur::execution::Suivi;
use motivy_moteur::ia::{self, Client};
use motivy_moteur::montage::{Ajouts, Format};
use motivy_moteur::outils_rapides;
use motivy_moteur::projet::{Atelier, Projet};
use motivy_moteur::style::Style;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, State};

type Rep<T> = Result<T, String>;

fn texte(e: Erreur) -> String {
    match e {
        Erreur::Annule => "Opération arrêtée.".into(),
        autre => autre.to_string(),
    }
}

fn verrou(etat: &Etat) -> std::sync::MutexGuard<'_, crate::etat::Interne> {
    etat.interne.lock().unwrap_or_else(|e| e.into_inner())
}

/// Lance un travail long hors du fil de l'écran. Un seul à la fois : un second rendu attendrait la mémoire du premier.
async fn travailler<T: Send + 'static>(
    app: AppHandle,
    etat: &State<'_, Etat>,
    avec_projet: bool,
    travail: impl FnOnce(&Atelier, Option<&mut Projet>, &Suivi, &Reglages) -> Result<T, Erreur> + Send + 'static,
) -> Rep<T> {
    let (reglages, mut projet, suivi, atelier);
    {
        let mut g = verrou(etat);
        if g.occupe {
            return Err("Une autre opération est en cours : attendez qu'elle se termine ou arrêtez-la.".into());
        }
        if avec_projet && g.projet.is_none() {
            return Err("Choisissez d'abord une vidéo.".into());
        }
        reglages = g.reglages.clone();
        atelier = etat.atelier(&reglages)?;
        let app2 = app.clone();
        suivi = Suivi::nouveau(move |p| {
            let _ = app2.emit("progres", (p * 1000.0).round() / 1000.0);
        });
        projet = if avec_projet { g.projet.take() } else { None };
        g.suivi = Some(suivi.clone());
        g.occupe = true;
    }
    let s = suivi.clone();
    let fait = tauri::async_runtime::spawn_blocking(move || {
        let r = travail(&atelier, projet.as_mut(), &s, &reglages);
        (r, projet)
    })
    .await;
    let mut g = verrou(etat);
    g.occupe = false;
    g.suivi = None;
    match fait {
        Ok((r, projet)) => {
            if projet.is_some() {
                g.projet = projet;
            }
            r.map_err(texte)
        }
        Err(_) => Err("Le traitement s'est arrêté de façon inattendue. Le projet reste enregistré.".into()),
    }
}

fn resume(p: &Projet) -> Value {
    let i = &p.analyse().infos;
    json!({
        "nom": motivy_moteur::media::nom(p.source()),
        "chemin": p.source(),
        "duree": i.duree,
        "largeur": i.largeur,
        "hauteur": i.hauteur,
        "a_son": i.a_son,
        "transcrit": p.est_transcrit(),
        "mots": p.mots().len(),
        "texte": p.texte(),
        "style": p.style(),
        "format": p.format().nom(),
        "titre": p.ajouts().titre,
        "appel_action": p.ajouts().appel_action,
        "accents": p.ajouts().accents,
    })
}

fn fournisseurs() -> Value {
    ia::catalogue()
        .iter()
        .map(|f| json!({"id": f.id, "nom": f.nom, "modele": f.modele, "cle_requise": f.cle_requise, "adresse_libre": f.adresse_libre, "adresse": f.adresse, "cle": coffre::lire(f.id).is_some()}))
        .collect()
}

#[tauri::command]
pub fn etat(etat: State<'_, Etat>) -> Value {
    let g = verrou(&etat);
    let styles = etat.atelier(&g.reglages).map(|a| a.styles.lister()).unwrap_or_default();
    json!({
        "reglages": g.reglages,
        "fournisseurs": fournisseurs(),
        "styles": styles.iter().map(|s| json!({"id": s.id, "nom": s.nom, "description": s.description, "usage": s.usage, "fourni": motivy_moteur::style::est_fourni(&s.id)})).collect::<Vec<_>>(),
        "projet": g.projet.as_ref().map(resume),
        "occupe": g.occupe,
        "outils": outils_rapides::OUTILS.iter().map(|(n, d)| json!({"nom": n, "description": d})).collect::<Vec<_>>(),
        "dossier": etat.dossier,
        "ffmpeg": etat.atelier(&g.reglages).is_ok(),
    })
}

#[tauri::command]
pub async fn ouvrir_projet(app: AppHandle, etat: State<'_, Etat>, chemin: String) -> Rep<Value> {
    let source = PathBuf::from(chemin.trim().trim_matches('"'));
    if !source.is_file() {
        return Err(format!("Je ne trouve pas ce fichier : {}", source.display()));
    }
    let p = travailler(app, &etat, false, move |a, _, suivi, _| Projet::ouvrir(a, &source, suivi)).await?;
    let r = resume(&p);
    verrou(&etat).projet = Some(p);
    Ok(r)
}

#[tauri::command]
pub async fn transcrire(app: AppHandle, etat: State<'_, Etat>, forcer: bool) -> Rep<Value> {
    travailler(app, &etat, true, move |a, p, suivi, r| {
        let p = p.expect("projet");
        let cle_transcription = match r.moteur {
            motivy_moteur::transcription::Moteur::Locale => None,
            motivy_moteur::transcription::Moteur::Groq => coffre::lire("groq"),
            motivy_moteur::transcription::Moteur::OpenAi => coffre::lire("openai"),
        };
        p.transcrire(a, cle_transcription.as_deref(), forcer, suivi)?;
        Ok(resume(p))
    })
    .await
}

#[tauri::command]
pub fn corriger_texte(etat: State<'_, Etat>, texte: String) -> Rep<Value> {
    let mut g = verrou(&etat);
    let p = g.projet.as_mut().ok_or("Choisissez d'abord une vidéo.")?;
    p.corriger_texte(&texte).map_err(self::texte)?;
    Ok(resume(p))
}

fn client(r: &Reglages) -> Rep<Client> {
    let cle = coffre::lire(&r.ia.fournisseur);
    Client::nouveau(&r.ia, cle.as_deref()).map_err(texte)
}

#[tauri::command]
pub async fn corriger_par_ia(app: AppHandle, etat: State<'_, Etat>) -> Rep<Value> {
    travailler(app, &etat, true, |_, p, suivi, r| {
        let c = client(r).map_err(Erreur::Message)?;
        let p = p.expect("projet");
        p.corriger_par_ia(&c, suivi)?;
        Ok(resume(p))
    })
    .await
}

#[tauri::command]
pub fn choisir_style(etat: State<'_, Etat>, id: String) -> Rep<Value> {
    let mut g = verrou(&etat);
    let a = etat.atelier(&g.reglages)?;
    let p = g.projet.as_mut().ok_or("Choisissez d'abord une vidéo.")?;
    p.choisir_style(&id, &a.styles).map_err(texte)?;
    Ok(resume(p))
}

#[tauri::command]
pub fn choisir_format(etat: State<'_, Etat>, format: String) -> Rep<Value> {
    let mut g = verrou(&etat);
    let p = g.projet.as_mut().ok_or("Choisissez d'abord une vidéo.")?;
    p.choisir_format(Format::depuis_nom(&format).map_err(texte)?).map_err(texte)?;
    Ok(resume(p))
}

#[tauri::command]
pub fn definir_ajouts(etat: State<'_, Etat>, titre: String, appel_action: String, accents: String) -> Rep<Value> {
    let mut g = verrou(&etat);
    let p = g.projet.as_mut().ok_or("Choisissez d'abord une vidéo.")?;
    let vide = |t: String| Some(t.trim().to_string()).filter(|t| !t.is_empty());
    let accents = accents.split([',', ';', '\n']).map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect();
    p.definir_ajouts(Ajouts { titre: vide(titre), appel_action: vide(appel_action), accents, musique: p.ajouts().musique.clone() }).map_err(texte)?;
    Ok(resume(p))
}

#[tauri::command]
pub async fn apercu(app: AppHandle, etat: State<'_, Etat>, secondes: f64) -> Rep<Value> {
    travailler(app, &etat, true, move |a, p, suivi, r| {
        let p = p.expect("projet");
        let cle = match r.moteur {
            motivy_moteur::transcription::Moteur::Locale => None,
            motivy_moteur::transcription::Moteur::Groq => coffre::lire("groq"),
            motivy_moteur::transcription::Moteur::OpenAi => coffre::lire("openai"),
        };
        // Le texte est lu une seule fois, puis gardé : changer de style ne le refait pas.
        p.transcrire_si_possible(a, cle.as_deref(), &suivi.etape(0.0, 0.5))?;
        let video = p.apercu(a, secondes, &suivi.etape(0.5, 1.0))?;
        // Une image fixe accompagne la vidéo : certains systèmes ne lisent pas le H.264 dans la fenêtre.
        let image = video.with_extension("jpg");
        let milieu = (secondes / 3.0).clamp(0.5, 3.0);
        let image = motivy_moteur::media::image(&a.outils, &video, milieu, &image).ok().map(|_| image);
        Ok(json!({"video": video, "image": image}))
    })
    .await
}

#[tauri::command]
pub async fn exporter(app: AppHandle, etat: State<'_, Etat>, sortie: String) -> Rep<Value> {
    let sortie = PathBuf::from(sortie.trim().trim_matches('"'));
    travailler(app, &etat, true, move |a, p, suivi, r| {
        let p = p.expect("projet");
        let cle = match r.moteur {
            motivy_moteur::transcription::Moteur::Locale => None,
            motivy_moteur::transcription::Moteur::Groq => coffre::lire("groq"),
            motivy_moteur::transcription::Moteur::OpenAi => coffre::lire("openai"),
        };
        p.transcrire_si_possible(a, cle.as_deref(), &suivi.etape(0.0, 0.3))?;
        let c = p.exporter(a, &sortie, &suivi.etape(0.3, 1.0))?;
        Ok(json!({"chemin": sortie, "images": c.images, "largeur": c.largeur, "hauteur": c.hauteur, "duree": c.duree_image, "duree_son": c.duree_son}))
    })
    .await
}

#[tauri::command]
pub fn ecrire_texte(etat: State<'_, Etat>, genre: String, sortie: String) -> Rep<String> {
    let g = verrou(&etat);
    let a = etat.atelier(&g.reglages)?;
    let p = g.projet.as_ref().ok_or("Choisissez d'abord une vidéo.")?;
    let sortie = PathBuf::from(sortie.trim().trim_matches('"'));
    if genre == "txt" {
        std::fs::write(&sortie, p.texte()).map_err(|_| "Impossible d'écrire ce fichier.".to_string())?;
    } else {
        p.sous_titres(&a, &genre, &sortie).map_err(texte)?;
    }
    Ok(sortie.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn annuler(etat: State<'_, Etat>) {
    if let Some(s) = &verrou(&etat).suivi {
        s.arreter();
    }
}

#[tauri::command]
pub fn styles(etat: State<'_, Etat>) -> Rep<Value> {
    let g = verrou(&etat);
    let a = etat.atelier(&g.reglages)?;
    Ok(json!({
        "styles": a.styles.lister().iter().map(|s| json!({"id": s.id, "fourni": motivy_moteur::style::est_fourni(&s.id), "json": serde_json::to_string_pretty(s).unwrap_or_default(), "nom": s.nom, "description": s.description})).collect::<Vec<_>>(),
        "illisibles": a.styles.illisibles(),
    }))
}

#[tauri::command]
pub fn enregistrer_style(etat: State<'_, Etat>, json: String) -> Rep<String> {
    let g = verrou(&etat);
    let a = etat.atelier(&g.reglages)?;
    let style = Style::lire(&json).map_err(texte)?;
    Ok(a.styles.enregistrer(style).map_err(texte)?.id)
}

#[tauri::command]
pub fn supprimer_style(etat: State<'_, Etat>, id: String) -> Rep<()> {
    let g = verrou(&etat);
    etat.atelier(&g.reglages)?.styles.supprimer(&id).map_err(texte)
}

#[tauri::command]
pub fn importer_style(etat: State<'_, Etat>, chemin: String) -> Rep<String> {
    let g = verrou(&etat);
    Ok(etat.atelier(&g.reglages)?.styles.importer(Path::new(chemin.trim())).map_err(texte)?.id)
}

#[tauri::command]
pub fn exporter_style(etat: State<'_, Etat>, id: String, chemin: String) -> Rep<()> {
    let g = verrou(&etat);
    etat.atelier(&g.reglages)?.styles.exporter(&id, Path::new(chemin.trim())).map_err(texte)
}

#[tauri::command]
pub async fn outil_rapide(app: AppHandle, etat: State<'_, Etat>, outil: String, source: String, sortie: String, format: String) -> Rep<String> {
    let (source, sortie) = (PathBuf::from(source.trim().trim_matches('"')), PathBuf::from(sortie.trim().trim_matches('"')));
    if !source.is_file() {
        return Err(format!("Je ne trouve pas ce fichier : {}", source.display()));
    }
    travailler(app, &etat, false, move |a, _, suivi, r| {
        match outil.as_str() {
            "couper-silences" => outils_rapides::couper_silences(a, &source, "classique", &sortie, suivi).map(|_| ())?,
            "recadrer" => outils_rapides::recadrer(a, &source, Format::depuis_nom(&format)?, &sortie, suivi).map(|_| ())?,
            "ameliorer-son" => outils_rapides::ameliorer_son(a, &source, &sortie, suivi)?,
            "extraire-audio" => outils_rapides::extraire_audio(a, &source, &sortie, suivi)?,
            "sous-titres" => {
                let cle = match r.moteur {
                    motivy_moteur::transcription::Moteur::Locale => None,
                    motivy_moteur::transcription::Moteur::Groq => coffre::lire("groq"),
                    motivy_moteur::transcription::Moteur::OpenAi => coffre::lire("openai"),
                };
                outils_rapides::ecrire_texte(a, &source, &sortie, cle.as_deref(), suivi)?
            }
            autre => return Err(Erreur::Message(format!("Outil inconnu : « {autre} »."))),
        }
        Ok(sortie.to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command]
pub fn enregistrer_reglages(etat: State<'_, Etat>, reglages: Reglages) -> Rep<()> {
    let mut g = verrou(&etat);
    etat.enregistrer_reglages(&reglages)?;
    g.reglages = reglages;
    Ok(())
}

#[tauri::command]
pub fn enregistrer_cle(fournisseur: String, cle: String) -> Rep<()> {
    if cle.trim().is_empty() {
        return Err("La clé est vide.".into());
    }
    coffre::ecrire(&fournisseur, &cle)
}

#[tauri::command]
pub fn supprimer_cle(fournisseur: String) -> Rep<()> {
    coffre::supprimer(&fournisseur)
}

#[tauri::command]
pub async fn modeles_ia(app: AppHandle, etat: State<'_, Etat>) -> Rep<Vec<String>> {
    travailler(app, &etat, false, |_, _, _, r| client(r).map_err(Erreur::Message)?.modeles()).await
}
