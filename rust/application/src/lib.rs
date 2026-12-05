//! Application Motivy : fenêtre Tauri au-dessus du moteur. Tout le travail vidéo est fait par `motivy-moteur`.

mod coffre;
mod commandes;
mod etat;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn lancer() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(etat::Etat::nouveau())
        .invoke_handler(tauri::generate_handler![
            commandes::etat,
            commandes::ouvrir_projet,
            commandes::transcrire,
            commandes::corriger_texte,
            commandes::corriger_par_ia,
            commandes::choisir_style,
            commandes::choisir_format,
            commandes::definir_ajouts,
            commandes::apercu,
            commandes::exporter,
            commandes::ecrire_texte,
            commandes::annuler,
            commandes::styles,
            commandes::enregistrer_style,
            commandes::supprimer_style,
            commandes::importer_style,
            commandes::exporter_style,
            commandes::outil_rapide,
            commandes::enregistrer_reglages,
            commandes::enregistrer_cle,
            commandes::supprimer_cle,
            commandes::modeles_ia,
        ])
        .run(tauri::generate_context!())
        .expect("impossible d'ouvrir la fenêtre de Motivy");
}
