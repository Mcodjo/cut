# Motivy, version Rust : conception

Date : 5 décembre 2026. Choix validé : PC d'abord, code préparé pour Android, sans APK.

## Ce que l'application doit faire

1. Ouvrir une vidéo, choisir un style, obtenir la vidéo montée en un clic, sans clé ni IA.
2. Changer de style sans refaire la transcription.
3. Utiliser, au choix, une IA par clé API : Claude, OpenAI, Gemini, Grok, Manus, Mistral, DeepSeek, Groq, OpenRouter, Ollama ou une adresse personnalisée.
4. Donner des sous-titres corrigeables, un aperçu court, plusieurs formats, et des outils rapides.

L'application Python et Electron actuelle n'est pas modifiée. Tout est dans `rust/`.

## Découpage

| Partie | Rôle | Dépend de |
|---|---|---|
| `rust/moteur` | Bibliothèque sans écran : styles, analyse, découpe, sous-titres, IA, rendu | FFmpeg sur PC |
| `rust/application` | Application Tauri 2 : fenêtre, commandes, coffre à clés | `moteur` |
| `motivy-cli` | Le même moteur en ligne de commande et en serveur MCP | `moteur` |

Le moteur fabrique d'abord un **montage neutre** (images gardées, zooms, textes, sons), sans rien connaître de FFmpeg. Un **moteur de rendu** l'exécute ensuite. Sur PC, c'est FFmpeg. Sur Android, ce sera Media3 Transformer, qui lira le même montage en JSON. C'est ce qui prépare Android sans réécrire la logique.

## Étapes d'un montage

1. **Analyse** (gardée en cache par vidéo) : durée, dimensions, son, silences, position de la personne.
2. **Transcription** (gardée en cache) : Whisper dans FFmpeg, sans internet. En option, Groq ou OpenAI.
3. **Montage neutre** : calculé en quelques millisecondes à partir du style. Changer de style ne refait que cette étape et le rendu.
4. **Rendu** : un seul passage FFmpeg. Image recadrée et étalonnée, textes dessinés par libass, voix traitée, musique baissée sous la voix.
5. **Contrôle** : durée image et son, nombre d'images, aucun mot coupé ni doublé.

## Règles de fond

- Une coupe ne tombe jamais dans un mot. Les silences mesurés commandent, les horaires de mots corrigent.
- Chaque morceau dure un nombre entier d'images, et le son est coupé aux mêmes instants.
- La marque de l'utilisateur (couleur, police, logo, nom) passe par-dessus le style.
- Rien n'est inventé : un titre ou un appel à l'action n'apparaît que si l'utilisateur ou son IA l'a fourni.
- L'IA propose, l'application vérifie. Réponse invalide : message clair, montage inchangé.
- Les clés vont dans le coffre de Windows, jamais dans un fichier ni dans un journal.
- Peu de mémoire : ce PC a 20 Go presque pleins. Un seul rendu à la fois, son traité par morceaux.

## Format des styles

Le format JSON actuel est gardé tel quel et complété par des blocs facultatifs : `sous_titres.police`, `taille`, `couleur`, `accent`, `majuscules`, `habillage`, `transitions`, `cadrage.mouvement`, `image.bandes`. Un style exporté d'une application s'ouvre dans l'autre. Les styles personnels vont dans le dossier de l'utilisateur, jamais dans le code.

## Choix techniques

- Rust 1.100, Tauri 2, écran en HTML, CSS et JavaScript sans dépendance.
- Réseau par `ureq` : chiffrement de Windows sur PC, `rustls` sur Android.
- Aucune bibliothèque C à compiler, pour que l'installation reste simple.
- FFmpeg 9 fourni dans le dossier de l'application (`outils/`), sinon celui du PC.

## Non repris dans cette version

Radar, visuels et carrousels, scènes animées, avatar, suppression du décor par IA. L'application actuelle continue de les fournir.
