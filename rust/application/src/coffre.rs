//! Les clés d'API sont gardées dans le trousseau du système (Windows, macOS, Linux), jamais dans un fichier de Motivy.

const SERVICE: &str = "Motivy";

fn entree(fournisseur: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, fournisseur).map_err(|_| "Le trousseau du système n'est pas disponible sur cet ordinateur.".to_string())
}

pub fn lire(fournisseur: &str) -> Option<String> {
    entree(fournisseur).ok()?.get_password().ok().filter(|c| !c.trim().is_empty())
}

pub fn ecrire(fournisseur: &str, cle: &str) -> Result<(), String> {
    // Le premier accès au trousseau d'une session peut échouer pendant sa création : un second essai suffit.
    ecrire_une_fois(fournisseur, cle).or_else(|_| ecrire_une_fois(fournisseur, cle))
}

fn ecrire_une_fois(fournisseur: &str, cle: &str) -> Result<(), String> {
    entree(fournisseur)?.set_password(cle.trim()).map_err(|_| "Le trousseau du système a refusé d'enregistrer la clé.".to_string())?;
    // Relecture : on ne dit « enregistrée » que si elle est vraiment retrouvée.
    match lire(fournisseur) {
        Some(c) if c == cle.trim() => Ok(()),
        _ => Err("Le trousseau du système n'a pas gardé la clé.".into()),
    }
}

pub fn supprimer(fournisseur: &str) -> Result<(), String> {
    match entree(fournisseur)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err("Le trousseau du système a refusé de supprimer la clé.".into()),
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_cle_va_dans_le_trousseau_et_en_revient() {
        let f = format!("essai-{}", std::process::id());
        if let Err(e) = ecrire(&f, "cle-d-essai-123") {
            // Pas de trousseau sur cette machine (conteneur sans session) : le refus doit alors être clair, sans clé dedans.
            assert!(e.contains("trousseau") && !e.contains("cle-d-essai-123"), "{e}");
            eprintln!("trousseau absent ici : {e}");
            return;
        }
        assert_eq!(lire(&f).as_deref(), Some("cle-d-essai-123"));
        supprimer(&f).unwrap();
        assert_eq!(lire(&f), None);
    }
}
