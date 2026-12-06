---
name: montage
description: Monte une vidéo face caméra de A à Z, comme un monteur pro, avec son propre moteur de rendu gratuit et hors ligne (Node, Chrome, ffmpeg, Windows, macOS ou Linux). Coupe les silences et les ratés, cadre le visage en plein écran, ajoute les coups de zoom, les sous-titres mot à mot, les titres et icônes animés, les animations sur mesure, les B-roll, les effets (glitch, flash, secousse), les SFX et la musique, mixe à -14 LUFS, et livre le mp4 et le .srt. Sait aussi analyser une vidéo de référence pour copier son style de montage et l'appliquer, en mieux, à tes rushs. Utilise ce skill dès que l'utilisateur envoie un rush ou une vidéo à monter, parle de montage, de cuts, de zooms, de sous-titres, d'effets, de SFX, d'animations, de short, de reel ou de TikTok, ou veut reprendre le style d'une autre vidéo, même s'il ne dit pas le mot « montage ».
argument-hint: "<rush> [9:16 | 1:1 | 16:9] [style <nom>] [ref <vidéo de référence>] [consignes] | réglages"
allowed-tools: Bash(node *) Bash(ffmpeg *) Bash(ffprobe *)
---

# Montage

Un rush face caméra en entrée, une vidéo montée en sortie : `video-agent/montages/<slug>/output/<slug>.mp4`, avec son `.srt`.

Le moteur est dans ce dossier (`<skill>` plus bas : le dossier de ce skill, Claude Code l'affiche au chargement). C'est un moteur de rendu image par image piloté par UN fichier par vidéo, `source/spec.js`. Tout tourne sur l'ordinateur de l'utilisateur : rien à payer, aucune clé obligatoire.

## Les trois façons de l'appeler

| demande | ce que tu fais |
|---|---|
| `/montage <rush>` ou « monte cette vidéo » | le montage complet, étapes 0 à 8, avec le style par défaut (« plein écran dynamique » si rien d'autre n'est réglé) |
| `/montage ref <vidéo> [<rush>]` ou « copie le style de cette vidéo » | analyse la vidéo de référence, crée un style à partir d'elle, puis monte le rush avec : [references/style-reference.md](references/style-reference.md) |
| `/montage réglages` ou premier lancement | installe le moteur et crée le dossier `video-agent/` avec le style plein écran et le profil : [references/reglages.md](references/reglages.md). `/montage réglages style` change seulement le look (couleur, police, sous-titres, rythme) |

## À lire avant d'écrire une spec

- [references/plein-ecran.md](references/plein-ecran.md) : le look par défaut, sa grammaire (cadre, zooms, cartes, icônes, sous-titres, sons) et la barre de qualité. Toujours, pour ce look.
- [references/scene-library.md](references/scene-library.md) : chaque scène, chaque élément et chaque paramètre du moteur (en anglais), et les règles des temps.
- [references/shorts-codes.md](references/shorts-codes.md) : format, zones sûres, accroche, rythme.
- [references/music.md](references/music.md) et [references/sfx.md](references/sfx.md) : les 8 musiques et les sons livrés.
- [examples/](examples/README.md) : de vrais montages faits avec ce moteur. `examples/plein-ecran-archives/` est la référence du look plein écran : ouvre sa spec et sa planche avant de planifier.

## Règles de conduite

- Parle la langue de l'utilisateur (le français par défaut) et tutoie. Avant chaque étape longue, dis en une ligne ce qu'elle fait et combien de temps elle prend.
- Toutes les commandes partent de la racine du projet : le dossier qui contient `video-agent/`. S'il n'existe pas encore, c'est le dossier ouvert dans Claude Code, et tu fais d'abord les réglages.
- Windows : Claude Code lance les commandes dans Git Bash, donc les commandes de ce skill marchent telles quelles. Écris les chemins avec des `/` (`C:/Users/Lea/Videos/rush.mp4`) et mets-les entre guillemets.
- `<slug>` : minuscules et tirets, sans espace ni point (`astuce-excel-01`).
- Ne demande jamais une clé d'API dans la conversation et n'en affiche jamais une.
- Pas de tiret cadratin dans les textes à l'écran.
- **Validation avant le rendu final.** Montre toujours la planche d'aperçus et les images clés, et attends le feu vert de l'utilisateur avant l'étape 7. Les aperçus coûtent quelques secondes, un rendu coûte des minutes.

## 0. Le moteur (une fois, puis une vérification d'une seconde)

```bash
node <skill>/engine/setup.mjs --check || node <skill>/engine/setup.mjs
```

Il installe ce qui manque : les paquets du moteur (15 Mo), un Chromium si aucun Chrome ou Edge n'est trouvé (100 Mo), whisper.cpp et son modèle de transcription (0,5 Go, une seule fois), les 8 musiques et les icônes, générées sur l'ordinateur. Le premier lancement prend 3 à 6 minutes. S'il manque Node ou ffmpeg, il le dit : sur Windows, `winget install OpenJS.NodeJS.LTS` et `winget install Gyan.FFmpeg` (avec l'accord de l'utilisateur), puis ferme et rouvre Claude Code et relance le setup.

Pas de dossier `video-agent/styles/` : fais d'abord les réglages ([references/reglages.md](references/reglages.md)). C'est rapide et c'est là que naît le style plein écran.

## 1. Le rush

- Prends le fichier donné, sinon le plus récent de `video-agent/rushs/`. Un lien (YouTube, Drive, mp4 direct) : seulement si la vidéo est à l'utilisateur ou libre de droits, avec `yt-dlp -f "bv*+ba/b" --merge-output-format mp4 -o "video-agent/rushs/<slug>.%(ext)s" "<lien>"`.
- Plusieurs rushs pour une seule vidéo : colle-les dans l'ordre avant tout (`ffmpeg -f concat -safe 0 -i liste.txt -c copy video-agent/rushs/<slug>.mp4`, une ligne `file '<chemin>'` par rush dans `liste.txt` ; s'ils n'ont pas le même format, réencode avec `-c:v libx264 -crf 18 -c:a aac`).
- Vérifie le fichier : `ffprobe -v error -show_entries format=duration:stream=codec_type,width,height,r_frame_rate -of compact "<rush>"`. Sans piste audio : arrête-toi et dis-le.
- **Regarde le rush avant de planifier.** Une planche : `ffmpeg -v error -i "<rush>" -vf "fps=1,scale=240:-1,tile=8x8" -frames:v 1 video-agent/rushs/<slug>-planche.jpg`, puis lis-la. Note le cadrage, les cartons ou titres déjà incrustés, les fondus au noir, les écrans noirs, les changements de lumière, les gestes qui sortent du cadre. Un fondu ou un carton se traite à l'étape 3 (une carte de chapitre le couvre, ou `cut` le retire).
- Crée le projet :

```bash
node <skill>/engine/short.mjs init video-agent/montages/<slug> --source "<rush>" [--style <nom>]
```

`init` crée `assets/ files/ source/ output/ stills/`, copie le rush dans `assets/source.mp4`, cadre la caméra sur le visage, écrit la spec de départ et copie le style dans `source/style.json` (avec les sons du style dans `assets/sfx/`). Sans `--style`, c'est le style par défaut (`video-agent/style.json` le nomme). Format : 9:16 par défaut, `format: 'square'` dans la spec pour du 1:1, `format: 'wide'` pour du 16:9.

## 2. Les mots

```bash
node <skill>/engine/short.mjs words video-agent/montages/<slug> fr
```

whisper.cpp sur l'ordinateur, environ le temps réel (un rush de 60 s, une minute), gratuit. Avec une clé ElevenLabs dans `video-agent/.env` (`ELEVENLABS_API_KEY=`), il passe par ElevenLabs Scribe, plus précis sur les ratés et les noms propres (quelques centimes par rush) : propose-le une fois si le rush a beaucoup de reprises.

Lance ensuite `prepare` une première fois (étape 4) : il écrit `files/words.md`, chaque mot avec son temps SOURCE et le temps où il tombe dans la vidéo montée. Un mot mal entendu se corrige avec `captions.replace: [['clic droit', 'clic-droit']]`, jamais en touchant aux temps.

## 3. Le plan, puis la spec

Écris `source/spec.js` à partir de `files/words.md`, de la spec de départ et de l'exemple le plus proche. Tous les temps sont des secondes SOURCE : le moteur les replace sur la vidéo montée. Commence par le plan des temps forts, en commentaire en haut de la spec. Pour le look plein écran, suis [references/plein-ecran.md](references/plein-ecran.md) ; en résumé :

- **L'accroche (1 à 2 s)** se lit sur la première image : un titre fort ou une carte. Elle ajoute à ce qui est dit, elle ne le répète pas.
- **Quelque chose change toutes les 2 à 4 s** : un coup de zoom, une icône, un titre, une animation, une carte de chapitre, un B-roll. Chaque changement tombe sur le mot qu'il illustre (`at` = le temps de ce mot).
- **Les zooms** : un coup de zoom sec (`[t, 1.12, 400]`) sur les mots forts, 1.15 au plus, environ un toutes les 4 à 5 s, retour à 1 au début de la phrase suivante.
- **Les visuels** : une icône (`assets/icons/`, à copier dans le projet) sur un mot concret, un titre jaune pour l'idée clé, une animation HTML (étape 3b) pour ce qui mérite d'être montré (une interface, une liste, un chiffre qui monte), les B-roll de l'utilisateur en plein écran. Jamais une capture d'écran collée telle quelle.
- **Les sous-titres** : mot à mot, sous la bouche, les mots clés dans `captions.emph`, cachés quand une carte dit déjà la même chose (`captions.hide`).
- **Le son** : les sons du kit tombent tout seuls sur les zooms et les icônes. Ajoute `zhhh` + `glitch` sur une ou deux transitions, `impact-boom` (+ `shake`) sur LA révélation. Pas de whoosh, pas de clic sur chaque mouvement.
- **La musique** : une seule piste de [music.md](references/music.md), choisie selon l'émotion de l'accroche, `music: { bed: '<id>', offset }`. Jamais la même que la vidéo précédente.
- **Les ratés** : `cut: [[a, b]]` (temps source) retire une reprise ou un faux départ. Garde la dernière prise complète de chaque phrase.
- **L'appel à l'action** : seulement si la personne en dit un (« abonne-toi », « commente GUIDE »). Le mot à commenter est dans les `notes` du style.

### 3b. Les animations sur mesure (composants HTML)

Ce que la bibliothèque ne dessine pas bien (une vraie interface, une liste qui se coche, un document qu'on scanne, un graphique qui se trace) devient une page HTML de 1080 px de large où toute l'animation dépend de `t`, réglé par `window.setT(t)` (pas d'animation CSS, pas de minuteur), sur fond transparent. Le contrat de page et la façon de les faire construire en parallèle : [references/sub-agents.md](references/sub-agents.md). Exemple complet : `examples/plein-ecran-archives/source/manuscrit.html`.

```bash
node <skill>/engine/short.mjs capture video-agent/montages/<slug> source/<nom>.html --dur 4.2 --alpha --out assets/<nom>.mov
```

Lis `stills/<nom>-sheet.jpg`, puis branche-la : `media: { <nom>: { src: 'assets/<nom>.mov', width: 1080, alpha: true } }` et une scène `{ type: 'overlay', layer: 'over', media: '<nom>', from, to }`. Ses événements (une page qui tombe, un badge) prennent un son avec `sfx.extra`. Avant le rendu, `node <skill>/engine/tools/overlap-check.mjs video-agent/montages/<slug>` doit afficher `0 double-drawn`.

## 4. Prepare

```bash
node <skill>/engine/short.mjs prepare video-agent/montages/<slug>
```

Coupe chaque micro silence, applique la vitesse du style, colle la voix, extrait les images de la caméra et des médias (en cache) et réécrit `files/words.md`. Relance-le après chaque changement de `cut`, `hold`, `cam`, `media` ou d'une animation recapturée.

## 5. Les aperçus, la critique, les corrections (la boucle principale)

```bash
node <skill>/engine/short.mjs stills video-agent/montages/<slug> 0.05 2.9s 6.4s 9s 12.9s
```

Un nombre seul = temps de la vidéo montée, un `s` à la fin = temps source. Prends une image par temps fort (le moment où il est complet), plus la toute première image et la dernière seconde. Lis `stills/contact.jpg`, ouvre les images en grand, vérifie la barre de qualité de [plein-ecran.md](references/plein-ecran.md), corrige la spec, recommence. Itère ici, pas au rendu.

## 6. La validation (obligatoire)

Envoie à l'utilisateur `stills/contact.jpg` et 2 à 4 images clés en grand (l'accroche, une animation, une carte), avec en quelques lignes : la durée, ce qui a été coupé, la musique et pourquoi, les temps forts. Demande son feu vert ou ses corrections. S'il veut voir le mouvement avant de valider, fais un brouillon en demi-définition : `render video-agent/montages/<slug> --scale .5`, puis `audio` et `final` (même commande `node <skill>/engine/short.mjs`), qui donnent `output/<slug>-draft.mp4`. Ne lance pas l'étape 7 sans son accord.

## 7. Rendu, son, final

```bash
node <skill>/engine/short.mjs all video-agent/montages/<slug>
```

Rendu, son (voix, musique baissée sous la voix, SFX) et final (assemblage, image de couverture, contrôle) en une fois. Sur un PC récent, compte une à trois minutes pour une minute de vidéo : lance-le en arrière-plan et donne la durée. Après un changement de son seulement, relance `audio` puis `final`. La ligne de contrôle doit indiquer `h264 1080 1920` (ou `1080 1080`, `1920 1080`), une durée égale à la timeline, environ -14 LUFS et un pic vrai à -1 dBTP ou moins (sinon `mix: { ceil: -2.2 }` dans la spec, puis `audio` et `final`).

## 8. La livraison

```bash
node <skill>/engine/tools/srt.mjs video-agent/montages/<slug>
```

Dans `video-agent/montages/<slug>/output/` : `<slug>.mp4`, `<slug>-poster.jpg` et `<slug>.srt`. Ouvre la vidéo pour qu'il la regarde tout de suite : `start "" "<mp4>"` (Windows), `open "<mp4>"` (macOS), `xdg-open "<mp4>"` (Linux). Dis la durée, ce qui a été coupé, la musique, et propose UNE amélioration (une autre accroche, une animation sur un autre mot, une carte de plus). Une correction = la spec, des aperçus, `all` à nouveau. Une préférence pour toutes ses vidéos (couleur, police, sous-titres, vitesse, son) va dans son style (`video-agent/styles/<nom>/style.json`, clés dans [style-schema.md](references/style-schema.md)), pas seulement dans cette spec.

## Copier le style d'une vidéo de référence

Tout est dans [references/style-reference.md](references/style-reference.md). En bref : planche de la référence, mesure des coupes, des zooms, des sous-titres, des titres, des sons et de la musique, une fiche style, un nouveau dossier `video-agent/styles/<nom>/`, un essai sur le rush comparé côte à côte avec la référence, puis le montage complet. Tu copies le style, jamais les éléments : ni la musique, ni les images, ni les logos de la référence. Et tu l'améliores avec les leçons de ce skill (accroche sur la première image, zooms mesurés, pas de whoosh, sous-titres hors de la bouche).

## Autres looks et autres outils

- Le look d'origine du moteur (papier texturé en haut, caméra en bas, cartes animées sur le papier) reste disponible : [references/style.md](references/style.md) et [references/looks.md](references/looks.md). Les exemples autres que `plein-ecran-archives` l'utilisent.
- Il préfère finir dans CapCut ou Premiere : fais les étapes 0 à 4 sans scène, puis `node <skill>/engine/short.mjs rough video-agent/montages/<slug>` écrit `output/<slug>-rough.mp4` (tous les silences coupés, plein cadre, sans habillage) à importer avec le `.srt`.

## Limites honnêtes

- whisper.cpp se trompe sur les noms propres et le jargon : corrige avec `captions.replace` et vérifie les chiffres à l'œil.
- Une coupe peut manger une respiration ou une syllabe finale très douce : regarde le résultat une fois avant de publier.
- Claude n'entend pas le rush : il se fie aux temps des mots. Un son difficile (musique, écho, deux voix) les rend moins précis.
- Le cadrage du visage est exact sur Mac (Apple Vision). Sur Windows et Linux, il passe par MediaPipe dans Chrome : vérifie `cam` sur le premier aperçu.
- Un rush de faible définition (webcam 720p) reste flou une fois agrandi en 9:16 : filme en 1080p ou plus, idéalement en vertical.

## Origine

Ce skill est construit sur le moteur `short-editing` du pack libre [video-agent-skills](https://github.com/Melvynx/video-agent-skills) (licence MIT, fichier `LICENSE` de ce dossier). Ajouts : le look plein écran dynamique, les sons `punch` et `pop` générés par code (`engine/tools/sons.mjs`), le mode copie de style, l'outil `.srt` et les instructions en français.
