# Le look plein écran dynamique

Le visage en grand du début à la fin. Des coups de zoom secs sur les mots forts, des sous-titres mot à mot sous la bouche, un titre jaune pour l'idée clé, des icônes et des animations par-dessus, des cartes de chapitre franches, un son court sur chaque événement et une musique discrète. Fait pour les vidéos d'astuces où l'on parle à la caméra.

Exemple complet, testé de bout en bout : [examples/plein-ecran-archives/](../examples/plein-ecran-archives/).

## Le style

`video-agent/styles/plein-ecran/style.json` (c'est aussi le look `plein-ecran` de [assets/looks.json](../assets/looks.json)) :

```json
{
  "version": 1,
  "name": "Plein écran dynamique",
  "creator": { "lang": "fr" },
  "colors": { "paper": "#141414", "ink": "#FFFFFF", "accent": "#FFD21F", "onAccent": "#111111" },
  "paper": { "bg": "flat" },
  "display": { "font": "Bricolage Grotesque", "weight": 800, "text": "Bricolage Grotesque", "title": "ink", "flat": true },
  "font": { "family": "Bricolage Grotesque" },
  "captions": { "style": "rise", "size": 86, "maxWords": 3, "yKeys": [[0, 1400]] },
  "layout": { "seam": 0 },
  "cuts": "hard",
  "zoom": { "drift": 0.008 },
  "grade": true,
  "pace": { "speed": 1.1 },
  "sfx": { "swish": 0, "accents": 0, "kit": { "punch": "assets/sfx/punch.mp3", "pop": "assets/sfx/pop.mp3", "gain": { "punch": -12, "pop": -13 } } },
  "mix": { "music": -27, "sfx": -28.5, "duck": 0.5 }
}
```

Avec, dans `video-agent/styles/plein-ecran/assets/sfx/`, les sons copiés par les réglages depuis `<skill>/assets/sfx/` : `punch` et `pop` (le kit), `zhhh` et `impact-boom`. `init` les copie dans chaque projet.

| clé | ce qu'elle fait |
|---|---|
| `colors` | le papier sert seulement aux cartes : noir mat (`paper.bg: "flat"`), textes blancs (`ink`), accent jaune avec du texte noir dessus (`onAccent`) |
| `captions` | `rise` : mots blancs, le mot prononcé sur un bloc jaune. Posés à y 1400, sous la bouche |
| `layout.seam: 0` | `init` écrit `layout: { keys: [[0, 0]] }` : plein écran dès la première image |
| `cuts: "hard"` | titres, icônes et B-roll entrent et sortent en coupe franche |
| `zoom.drift` | chaque plan avance doucement (0,8 % par seconde) : l'image ne reste jamais figée |
| `grade` | corrige la balance des blancs et éclaire un visage sombre, sans changer la peau |
| `pace.speed` | 1.1 : vif mais naturel. 1.15 pour un débit plus nerveux |
| `sfx.kit` | `punch` sur chaque coup de zoom, `pop` sur chaque icône ou logo, automatiquement |

Les sons du kit sont générés par code, sans droits : `node <skill>/engine/tools/sons.mjs` les refait dans `<skill>/assets/sfx/`.

## Le cadre

- `layout: { keys: [[0, 0]] }` : plein écran. Une carte (papier plein cadre) : `[t, 1920, 400]`. Retour au visage : `[t, 0, 400]`.
- Le troisième nombre, 400, rend la coupe franche. Sans lui, la jointure glisse en 0,5 s et montre la caméra en bandeau sous le papier : à éviter dans ce look.
- La caméra se centre sur les yeux (`cam.eyes`). Vérifie le cadrage sur le premier aperçu.

## L'accroche

Deux recettes, selon le début du rush :

**Le rush démarre net.** Un titre jaune en haut dès la première image (`pre` le fait entrer avant 0), le visage dessous :

```js
{ type: 'board', layer: 'over', from: 0, to: 2.4, hard: true, push: 0, items: [
  { k: 'label', text: "3 raccourcis\nque personne ne connaît", size: 96, y: 330, pre: .3 },
] },
```

**Le rush démarre sur un fondu, un noir ou une image faible.** Une carte d'accroche plein cadre pendant les 0,4 à 0,8 premières secondes, la voix démarre dessous, puis coupe franche sur le visage et le titre se pose en haut :

```js
layout: { keys: [[0, 1920], [0.5, 0, 400]] },
scenes: [
  { type: 'board', from: 0, to: 0.5, hard: true, push: .04, items: [
    { k: 'label', text: "C'est quoi,\nune archive ?", size: 170, y: 900, pre: .5 },
  ] },
  { type: 'board', layer: 'over', from: 0.5, to: 2.55, hard: true, push: 0, items: [
    { k: 'label', text: "C'est quoi,\nune archive ?", size: 104, y: 330, at: .5 },
    { k: 'chip', text: 'Emma, étudiante en musicologie', size: 42, blue: true, y: 540, at: .8 },
  ] },
],
```

Un `chip` sous le titre présente la personne ou la source. L'accroche ne répète pas la phrase dite : elle annonce la promesse.

## Les coups de zoom

```js
zoom: { keys: [[0, 1], [10.59, 1.12, 400], [11.74, 1, 400], [13.80, 1.12, 400]] },
```

- `[t, 1.12, 400]` : zoom sec sur un mot fort (un chiffre, le bénéfice, « attention », le nom de l'astuce). 1.15 au plus.
- Environ un toutes les 4 à 5 s, jamais deux à moins de 3 s. Retour à 1 (`[t, 1, 400]`) au début de la phrase suivante.
- Jamais un zoom moins de 0,3 s après une coupe : mets plutôt le niveau de zoom sur la coupe elle-même.
- Un zoom final un peu plus fort (1.15) sur la dernière phrase donne une vraie fin.

## Les cartes de chapitre

Pour une liste d'astuces (« astuce 1, 2, 3 »), une question, un changement de partie. 0,8 à 1,5 s, un ou deux mots énormes :

```js
layout: { keys: [[0, 0], [20.9, 1920, 400], [22.35, 0, 400]] },
hold: [[20.9, 21.44]],                      // garde un silence pour laisser lire la carte
scenes: [
  { type: 'board', from: 20.9, to: 22.35, hard: true, push: .04, items: [
    { k: 'chip', text: '2 / 2', size: 46, blue: true, y: 700, pre: .3 },
    { k: 'label', text: 'En pratique', size: 190, y: 900, pre: .3 },
  ] },
],
sfx: { files: [{ at: 20.9, src: 'assets/sfx/zhhh.mp3', peak: true, gain: -8 }] },
glitch: { keys: [[20.9, .3, .8]] },
captions: { hide: [[20.9, 22.35]] },
```

- `zhhh.mp3` est déjà dans `assets/sfx/` du projet (le style l'y copie). Sinon, copie-le de `<skill>/assets/sfx/`.
- La voix peut démarrer sous la carte : on coupe sur le visage au bout d'une demi-seconde de phrase. C'est plus vivant qu'un silence.
- `hold: [[a, b]]` garde un bout de silence que le coupeur aurait retiré : la carte a le temps d'être lue.

### Couvrir un fondu, un carton ou un noir du rush

Repère-les sur la planche du rush, puis mesure où l'image redevient claire :

```bash
ffmpeg -v error -ss 6.6 -to 8.0 -i "<rush>" -vf "scale=64:36,signalstats,metadata=print:key=lavfi.signalstats.YAVG:file=-" -f null - | grep -o "YAVG=[0-9.]*"
```

Une valeur par image (25 ou 30 par seconde) : la luminosité monte de 16 (noir) à 130 environ (image normale). La carte commence là où le fondu commence et s'arrête là où l'image est revenue (luminosité stable). Si le passage n'a pas de parole, `cut: [[a, b]]` le retire simplement.

## Les titres sur le visage

- `label` : le titre jaune penché, en haut (y 300 à 560), deux lignes au plus, taille 90 à 110.
- `chip` avec `blue: true` : un nom, une source, un chiffre, taille 42 à 46.
- Un seul titre à la fois, jamais sur la bouche ni sur les sous-titres.

## Les icônes

337 icônes emoji (Noto, licence Apache 2.0) dans `<skill>/assets/icons/` (`ls <skill>/assets/icons`). Copie celles que tu utilises dans le projet :

```bash
mkdir -p video-agent/montages/<slug>/assets/icons && cp <skill>/assets/icons/{search,hourglass}.png video-agent/montages/<slug>/assets/icons/
```

```js
{ type: 'board', layer: 'over', from: 10.83, to: 16.3, hard: true, push: 0, items: [
  { k: 'img', img: 'assets/icons/script.png', s: 250, x: 880, y: 420, at: 10.83, to: 13.0, pop: .6, rot: .1, shadow: false },
  { k: 'img', img: 'assets/icons/hourglass.png', s: 250, x: 200, y: 420, at: 14.48, to: 16.3, pop: .6, rot: -.1, shadow: false },
] },
```

- Dans les coins du haut, à côté de la tête : x 880 puis 200, en alternant, y 420. Taille 250, entrée en rebond (`pop: .6`), légère inclinaison.
- Une à la fois, sur un mot concret (un objet, un outil, une émotion), 2 à 3 s à l'écran, au plus une toutes les 3 s.
- Un outil ou une app nommés : son vrai logo (`k: 'logo'`, fichier dans `assets/logos/`), jamais une icône approchante.

## Les animations sur mesure

Une page HTML capturée en clip transparent (SKILL.md, étape 3b), posée avec une scène `overlay`.

- Dans la moitié haute (y 200 à 800) pour laisser la bouche et les sous-titres libres. En plein cadre, seulement 2 à 4 s, avec `captions.yKeys` pour poser les sous-titres hors de l'animation.
- 3 à 5 s, deux ou trois actions, chacune sur un mot (le manuscrit de l'exemple : la page arrive, se fait scanner, s'affiche en ligne).
- Idées pour des astuces : une liste qui se coche, un avant / après, un chiffre qui monte, une notification de téléphone, l'interface de l'app qui montre le geste, les touches d'un raccourci clavier qui s'enfoncent, un minuteur.
- Polices disponibles dans la page, par leur nom : Bricolage Grotesque, Inter, DM Sans, Montserrat, Poppins, Nunito, Archivo, Archivo Black, Playfair Display, Instrument Serif, JetBrains Mono.
- Ses événements prennent un son : `sfx.extra: [[t, 'pop', -8]]` (temps source).

## Le B-roll

Les plans de l'utilisateur (capture d'écran du téléphone, le produit, le lieu dont il parle), jamais des images d'illustration au hasard. Copie-les dans le projet (`assets/broll/`) : les chemins de `media` partent du dossier du montage.

```js
media: { ecran: { src: 'assets/broll/capture-ecran.mp4', from: 3, dur: 6, fill: true } },
broll: [{ media: 'ecran', from: 31.0, to: 34.2 }],
```

2 à 5 s, à partir du mot qui le nomme, au moins 5 s de visage entre deux B-roll. Les sous-titres restent par-dessus. Une capture horizontale se montre mieux en animation (une fenêtre posée en haut) qu'en plein cadre. Relance `prepare` après chaque ajout.

## Les sous-titres

- `rise`, taille 86, 3 mots au plus, à y 1400. Si le visage est petit dans le cadre (plan large), remonte-les sous le menton (`captions.yKeys: [[0, 1300]]` dans la spec).
- `captions.emph` : 4 à 8 mots clés.
- `captions.hide` sur les cartes et sur une animation qui écrit les mêmes mots.
- `captions.replace` pour les mots mal entendus et les nombres en chiffres (`[['dix', '10']]`).

## Les effets

| effet | spec | quand |
|---|---|---|
| glitch | `glitch: { keys: [[t, .3, .8]] }` + `zhhh` au même `t` | une ou deux transitions : l'accroche vers le contenu, un nouveau chapitre |
| secousse | `shake: { keys: [[t, 24, .5]] }` + `impact-boom` | LA révélation, une fois |
| flash | `fx: { keys: [[t - .01, {}], [t, { bloom: .8, bright: 1.25 }], [t + .25, {}]] }` | un résultat qui apparaît, rarement |

## Le son

- Le kit (automatique) : `punch` sur les zooms avant, `pop` sur les icônes et logos.
- Les fichiers : `zhhh` (transition) et `impact-boom` (révélation) sont déjà dans `assets/sfx/` du projet. `glass-shatter` (quelque chose qui casse) et `pop-back` (un élément qui revient) sont à copier de `<skill>/assets/sfx/` si besoin. Pas de `riser` : une montée avant un moment sonne faux, garde seulement l'impact dessus. Détails : [sfx.md](sfx.md).
- Les sons du moteur, sans fichier : `sfx.extra: [[t, 'pop' | 'thud' | 'bell' | 'tap', gain]]`.
- Des sons seulement sur de vrais événements. Pas de whoosh, pas de clic sur chaque mouvement.
- La musique : une piste de [music.md](music.md) à -27 LUFS (`mix.music`), baissée sous la voix.

## La barre de qualité (sur chaque planche)

- La première image montre l'accroche (titre ou carte), jamais une image noire ou sombre.
- Le visage est toujours bien cadré et éclairé (`stills/grade.jpg` : peau naturelle, jamais grise).
- Aucun carton, fondu ou noir du rush ne reste visible : une carte le couvre ou `cut` le retire.
- Quelque chose change toutes les 2 à 4 s, jamais plus de 5 s sans rien.
- Les sous-titres ne touchent ni la bouche, ni un titre, ni une icône. Rien d'important sous y 1500, ni dans les 140 px de droite entre y 900 et 1700 (les boutons des applis).
- Un titre et une icône au plus à la fois. Les cartes se lisent en moins d'une seconde.
- Zoom 1.15 au plus, jamais deux coups de zoom à moins de 3 s.
- Le son : la voix devant, la musique qui respire entre les phrases, un son seulement sur un vrai événement.

## Ce que l'utilisateur dit, la clé à changer

| demande | clé (dans son style pour toutes ses vidéos, dans la spec pour une seule) |
|---|---|
| « plus rapide », « plus lent » | `pace.speed` (1.1 par défaut, 1.0 à 1.2) |
| « sous-titres plus gros » | `captions.size` (86, jusqu'à 100) |
| « une autre couleur » | `colors.accent` (et `onAccent` : `#111111` sur une couleur claire, `#FFFFFF` sur une foncée) |
| « une autre police » | `font.family`, `display.font`, `captions.font` |
| « pas de musique » | `music: { mute: true }` |
| « moins de zooms » | moins de `zoom.keys`, ou 1.08 au lieu de 1.12 |
| « les bruitages trop forts » | `sfx.kit.gain` (-12 et -13 : descends de 3 dB) |
