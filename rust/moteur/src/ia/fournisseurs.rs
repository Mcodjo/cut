//! Les fournisseurs d'IA reconnus : adresse, façon de parler et modèle proposé par défaut.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocole {
    /// API Messages d'Anthropic.
    Anthropic,
    /// API « chat completions », reprise par la plupart des fournisseurs.
    OpenAi,
    /// API generateContent de Google.
    Gemini,
    /// Agent asynchrone : on crée une tâche puis on attend son résultat.
    Manus,
}

/// Comment demander du JSON à un fournisseur compatible OpenAI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SortieJson {
    /// Le schéma est imposé par le fournisseur.
    Schema,
    /// Le fournisseur garantit seulement un objet JSON : le schéma est donné dans la consigne.
    Objet,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Fournisseur {
    pub id: &'static str,
    pub nom: &'static str,
    pub protocole: Protocole,
    pub adresse: &'static str,
    /// Modèle proposé au départ ; la liste réelle vient de `Client::modeles`.
    pub modele: &'static str,
    pub cle_requise: bool,
    /// L'utilisateur donne l'adresse (Ollama sur un autre PC, serveur maison).
    pub adresse_libre: bool,
    pub sortie: SortieJson,
}

const fn f(
    id: &'static str,
    nom: &'static str,
    protocole: Protocole,
    adresse: &'static str,
    modele: &'static str,
    sortie: SortieJson,
) -> Fournisseur {
    Fournisseur { id, nom, protocole, adresse, modele, cle_requise: true, adresse_libre: false, sortie }
}

static CATALOGUE: [Fournisseur; 11] = [
    f("claude", "Claude (Anthropic)", Protocole::Anthropic, "https://api.anthropic.com/v1", "claude-opus-5-5", SortieJson::Schema),
    f("openai", "OpenAI", Protocole::OpenAi, "https://api.openai.com/v1", "gpt-5", SortieJson::Schema),
    f("gemini", "Gemini (Google)", Protocole::Gemini, "https://generativelanguage.googleapis.com/v1beta", "gemini-2.5-pro", SortieJson::Schema),
    f("grok", "Grok (xAI)", Protocole::OpenAi, "https://api.x.ai/v1", "grok-4", SortieJson::Schema),
    f("manus", "Manus", Protocole::Manus, "https://api.manus.ai/v2", "", SortieJson::Schema),
    f("mistral", "Mistral", Protocole::OpenAi, "https://api.mistral.ai/v1", "mistral-large-latest", SortieJson::Schema),
    f("deepseek", "DeepSeek", Protocole::OpenAi, "https://api.deepseek.com", "deepseek-chat", SortieJson::Objet),
    f("groq", "Groq", Protocole::OpenAi, "https://api.groq.com/openai/v1", "llama-3.3-70b-versatile", SortieJson::Objet),
    f("openrouter", "OpenRouter", Protocole::OpenAi, "https://openrouter.ai/api/v1", "openrouter/auto", SortieJson::Objet),
    Fournisseur {
        id: "ollama",
        nom: "Ollama (sur ce PC)",
        protocole: Protocole::OpenAi,
        adresse: "http://localhost:11434/v1",
        modele: "llama3.1",
        cle_requise: false,
        adresse_libre: true,
        sortie: SortieJson::Objet,
    },
    Fournisseur {
        id: "personnalise",
        nom: "Adresse personnalisée (compatible OpenAI)",
        protocole: Protocole::OpenAi,
        adresse: "",
        modele: "",
        cle_requise: false,
        adresse_libre: true,
        sortie: SortieJson::Objet,
    },
];

pub fn catalogue() -> &'static [Fournisseur] {
    &CATALOGUE
}

pub fn trouver(id: &str) -> Option<&'static Fournisseur> {
    CATALOGUE.iter().find(|f| f.id == id)
}
