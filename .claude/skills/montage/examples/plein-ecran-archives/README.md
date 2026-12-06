# Exemple : plein écran dynamique

La référence du look par défaut du skill ([plein-ecran.md](../../references/plein-ecran.md)), testée de bout en bout sur un vrai rush libre de droits : 38,7 s de rush, 26,1 s une fois monté.

## Le rush

« Une étudiante en musicologie parle d'archive », Emma Spinelli, Phonothèque de la Maison méditerranéenne des sciences de l'homme (MMSH), sur archive.org : [archive.org/details/av-017](https://archive.org/details/av-017). Licence CC0 1.0 (domaine public). Fichier `AV_017.mp4`, 1280x720, 38,68 s.

Le rush n'est pas inclus. Pour refaire le montage : télécharge `AV_017.mp4`, lance `init` avec `--source`, remplace `source/spec.js` par celui de cet exemple et copie `source/manuscrit.html`, copie les icônes `script`, `hourglass`, `music`, `search` et `violin` de `<skill>/assets/icons/` dans `assets/icons/` du projet, puis lance `words`, `capture` pour l'animation, `prepare` et `stills`.

## Ce qu'il montre

| moment (temps du montage) | ce qu'on voit | où le lire |
|---|---|---|
| 0 à 0,3 s | une carte d'accroche, le titre déjà écrit à la première image, qui couvre le fondu d'ouverture du rush | `scenes[0]`, `pre: .5` |
| 0,3 à 2,2 s | le visage plein cadre, le titre en haut, une puce jaune sous le titre | `scenes[1]`, `layer: 'over'` |
| 2,2 à 3,4 s | la carte de chapitre « 1 / 2 Définition » : coupe franche, `zhhh` et glitch, elle couvre le carton et le fondu au noir du rush | `hold`, `layout.keys` avec `400`, `glitch` |
| 6 à 10,9 s | des icônes dans les coins du haut (parchemin, sablier), chacune sur son mot, avec le son `pop` du kit | `scenes[3]` |
| 10,9 à 12,2 s | la carte « 2 / 2 En pratique », qui couvre le deuxième carton du rush | `scenes[4]` |
| 12,4 à 16,6 s | une animation sur mesure : une partition ancienne qui tombe, scannée par un faisceau jaune, puis mise en ligne dans un navigateur | `source/manuscrit.html`, `stills/manuscrit-sheet.jpg` |
| 17,8 à 25 s | trois icônes (note de musique, loupe, violon), en alternant les coins | `scenes[6]` |
| tout le long | des coups de zoom secs (1.12, et 1.15 sur le dernier mot fort) avec le son `punch` du kit | `zoom.keys` |
| tout le long | les sous-titres mot à mot sous la bouche (y 1400), les mots clés en jaune, cachés sur les cartes | `captions` |
| tout le long | la musique `enquete`, démarrée sur sa pulsation (`offset: 10.7`) | `music` |

## Les fichiers

- `source/spec.js` : tout le montage, avec le plan des temps forts en commentaire en haut. Tous les temps sont des secondes SOURCE.
- `source/style.json` : le style plein écran tel que `init` l'a copié.
- `source/manuscrit.html` : l'animation (`window.setT(t)`), capturée avec `short.mjs capture ... --dur 4.2 --alpha --out assets/manuscrit.mov`.
- `words.md` : la transcription, avec le temps source et le temps du montage de chaque mot. Lis chaque `at` de la spec à côté du mot sur lequel il tombe.
- `stills/contact.jpg` : la planche des aperçus. `stills/manuscrit-sheet.jpg` : la planche de l'animation. C'est le niveau de finition à viser.

## Ce qui n'est pas inclus

Le rush, les icônes (Noto Emoji, licence Apache 2.0, dessinées par le setup dans `<skill>/assets/icons/`), les sons (dans `<skill>/assets/sfx/`, copiés par le style) et le clip de l'animation (à recapturer).
