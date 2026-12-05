//! Petites opérations sur le texte, partagées par tout le moteur.

/// Remplace une lettre accentuée par sa lettre simple, en minuscule.
pub fn sans_accent(c: char) -> &'static str {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => "a",
        'ç' => "c",
        'é' | 'è' | 'ê' | 'ë' => "e",
        'î' | 'ï' | 'í' | 'ì' => "i",
        'ô' | 'ö' | 'ó' | 'ò' | 'õ' => "o",
        'ù' | 'û' | 'ü' | 'ú' => "u",
        'ÿ' | 'ý' => "y",
        'ñ' => "n",
        'œ' => "oe",
        'æ' => "ae",
        _ => "",
    }
}

/// Texte en minuscules, sans accent ni ponctuation, pour comparer deux mots.
pub fn normaliser(mot: &str) -> String {
    let mut s = String::new();
    for c in mot.to_lowercase().chars() {
        match sans_accent(c) {
            "" if c.is_alphanumeric() => s.push(c),
            simple => s.push_str(simple),
        }
    }
    s
}

/// « Épuré d'été » devient « epure-d-ete ». Rien si le nom n'a aucune lettre latine.
pub fn identifiant(nom: &str) -> Option<String> {
    let mots: Vec<String> = nom
        .split(|c: char| !c.is_alphanumeric())
        .map(|m| normaliser(m).chars().filter(char::is_ascii_alphanumeric).collect::<String>())
        .filter(|m| !m.is_empty())
        .collect();
    let id: String = mots.join("-").chars().take(48).collect();
    Some(id.trim_matches('-').to_string()).filter(|id| !id.is_empty())
}

/// « #FF5A36 » donne (255, 90, 54).
pub fn couleur(hexa: &str) -> Option<(u8, u8, u8)> {
    let h = hexa.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let n = u32::from_str_radix(h, 16).ok()?;
    Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
}
