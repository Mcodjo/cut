# Motivy, version Rust : plan d'exécution

> **Pour un agent :** exécuter avec `superpowers:executing-plans`, tâche par tâche, test d'abord.

**But :** une application Windows qui monte une vidéo verticale en un clic, avec l'IA de son choix en option.

**Architecture :** moteur Rust sans écran qui calcule un montage neutre, rendu par FFmpeg, piloté par une application Tauri 2 et une ligne de commande.

**Outils :** Rust 1.100 (`x86_64-pc-windows-gnullvm`), Tauri 2, FFmpeg 9, `serde`, `ureq`.

**Conception :** [conception.md](conception.md)

## Contraintes valables partout

- Textes, messages et documents en français, sans emojis. `VERSION` et la licence ne changent pas.
- Rien hors de `rust/`, sauf une ligne dans `CHANGELOG.md`. Aucun envoi vers GitHub.
- 30 images par seconde, son à 48 000 Hz : 1 600 échantillons par image, jamais de fraction.
- Formats : 1080x1920, 1080x1080, 1920x1080.
- Aucune clé API dans un fichier, un journal ou un message d'erreur.
- Un seul rendu à la fois. Compilation limitée à 2 tâches (`-j 2`), car la mémoire du PC est presque pleine.

## Points que les tests doivent couvrir en plus du cas normal

1. Vidéo de téléphone tournée (rotation dans les métadonnées) : l'image sort à l'endroit.
2. Nom de fichier avec espaces, accents et apostrophe : le montage marche.
3. Vidéo sans son, ou sans parole : message clair ou vidéo entière, jamais un fichier vide.
4. Cadence variable : image et son restent calés.
5. Rendu annulé ou en échec : aucun fichier à moitié écrit, message compréhensible.

## Tâches

### 1. Socle : outils, erreurs, médias
`moteur/src/{erreur,outils,execution,media}.rs`
- Produit : `Outils::trouver()`, `lancer(cmd, &Suivi)`, `sonder(&Path) -> InfosMedia { duree, largeur, hauteur, rotation, ips, a_son }`.
- Tests : rotation lue, fichier illisible refusé, annulation qui arrête FFmpeg.

### 2. Styles
`moteur/src/style.rs`, `moteur/styles/*.json`
- Produit : `Style::lire(&str) -> Resultat<Style>`, `Bibliotheque::{lister, lire, enregistrer, supprimer, importer, exporter}`.
- Tests : chaque réglage hors limites est refusé avec le nom du champ, les 9 styles ont les mêmes valeurs de base que l'application actuelle, deux noms proches ne s'écrasent pas, un nom accentué reste lisible.

### 3. Son et silences
`moteur/src/son.rs`
- Produit : `Silence { debut, fin }`, `silences(&[i16], u32, Seuil) -> Vec<Silence>`, `couper_wav(...)`, `piste_effets(...)`.
- Tests : silences d'un signal connu, durée exacte après coupe, aucun claquement aux raccords.

### 4. Transcription et alignement
`moteur/src/transcription/{mod,locale,api,alignement}.rs`
- Produit : `Mot { texte, debut, fin }`, `transcrire(...) -> Vec<Mot>`, `aligner(&[Mot], &str) -> Vec<Mot>`.
- Tests : texte corrigé qui garde les horaires, mots inventés sur un silence écartés, réponses Groq et OpenAI lues.

### 5. Découpe
`moteur/src/decoupe.rs`
- Produit : `segments(&Analyse, &Style, &Retouches) -> Vec<Segment { image_debut, image_fin, fin_phrase }>`.
- Tests : `pause_min` et `garde` respectés, aucun mot coupé, « euh » et reprises retirés, « très très » gardé.

### 6. Sous-titres et habillage
`moteur/src/{sous_titres,ass,srt}.rs`
- Produit : `grouper(...) -> Vec<Legende>`, `fichier_ass(&Montage) -> String`, `srt`, `vtt`.
- Tests : élisions collées, longueur maximale, mot prononcé mis en valeur, accolades du texte neutralisées.

### 7. Montage neutre et rendu
`moteur/src/{montage,cadrage,rendu}.rs`
- Produit : `Montage` en JSON, `MoteurRendu::rendre(&Montage, &Suivi)`, `RenduFfmpeg`.
- Tests : les 5 points ci-dessus, durée image égale durée son à une image près, deux styles donnent deux images différentes.

### 8. IA par clé
`moteur/src/ia/{fournisseurs,client,assistant}.rs`
- Produit : `catalogue()`, `Client::demander(consigne, schema) -> Value`, `Client::modeles()`, `assistant::{corriger, proposer}`.
- Tests contre un faux serveur local : format exact de chaque fournisseur, clé absente des erreurs, refus, réponse invalide, quota dépassé, Manus en attente puis terminé.

### 9. Projet, outils rapides, ligne de commande, MCP
`moteur/src/{projet,outils_rapides,mcp}.rs`, `moteur/src/bin/motivy-cli.rs`
- Produit : `Projet::ouvrir(&Path)`, `apercu`, `exporter`, cache de transcription.
- Tests : changer de style ne relance pas la transcription et change bien l'image.

### 10. Application Tauri
`application/`
- Écrans : Montage, Texte, Styles, Outils rapides, Réglages.
- Tests : l'application réelle est ouverte et pilotée (choix de la vidéo, style, aperçu, export), puis la vidéo produite est contrôlée.

### 11. Recette et livraison
- 4 vidéos de test, 9 styles sur la même vidéo, planche comparative, temps et mémoire mesurés, contrôle des mots par nouvelle transcription.
- Moteur vérifié pour `aarch64-linux-android`. Dossier portable prêt à lancer.
