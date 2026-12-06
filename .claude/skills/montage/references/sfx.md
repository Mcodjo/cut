# Les effets sonores (SFX)

Tous les sons d'un montage sont livrés avec le skill : pas de compte, pas de clé, pas de téléchargement. Trois sources, dans cet ordre :

1. **Le kit du style**, posé tout seul par le moteur sur les bons événements (`sfx.kit`).
2. **Les sons du moteur**, fabriqués par le code pendant le mixage, appelés par leur nom (`sfx.extra`).
3. **Les fichiers livrés** dans `<skill>/assets/sfx/`, posés à la main (`sfx.files`).

Générer un nouveau son avec un service d'IA (les effets sonores d'ElevenLabs, par exemple) : en dernier recours, seulement si l'utilisateur demande un son que rien ici ne couvre, après lui avoir dit que ça utilise ses crédits.

## La règle de la maison

Un son seulement sur un vrai événement. Pas de bruit de mouvement à chaque entrée (whoosh, glissé, clic, série de tapotements) : le public les déteste, et l'utilisateur aussi après une écoute. Pas de montée (riser) avant un moment : garde seulement l'impact dessus. En plus de la musique, une vidéo d'une minute a les sons du kit et 2 à 4 sons posés à la main.

## 1. Le kit (`sfx.kit`)

Le style nomme un fichier par événement. Le moteur trouve les événements dans la spec et y pose le son, sans rien écrire de plus :

| nom | tombe sur | fichier du look plein écran |
|---|---|---|
| `punch` | chaque coup de zoom avant de plus de 4 % (une clé `zoom.keys` sèche, `[t, 1.12, 400]`), loin d'une coupe | `punch.mp3` : un coup sourd et court, 0,36 s |
| `pop` | chaque image, logo ou icône qui entre dans un `board` | `pop.mp3` : un petit pop boisé, 0,22 s |
| `cut` | chaque coupe : changement de cadre, début et fin d'un B-roll, collure d'un saut | aucun dans le look plein écran (trop de sons) |

```json
"sfx": { "swish": 0, "accents": 0, "kit": { "punch": "assets/sfx/punch.mp3", "pop": "assets/sfx/pop.mp3", "gain": { "punch": -12, "pop": -13 } } }
```

- Les chemins partent du dossier du montage : les fichiers sont dans `assets/sfx/` du style, et `init` les copie dans chaque montage.
- `gain` : le niveau en dB sous la voix. Trop forts : descends de 3 dB.
- Un zoom sans son : un zoom plus doux (moins de 4 %) ou une clé lente (sans le `400`).
- `punch.mp3` et `pop.mp3` sont faits par code, sans droits : `node <skill>/engine/tools/sons.mjs` les recrée dans `<skill>/assets/sfx/` (`--out <dossier>` pour les écrire ailleurs).

## 2. Les sons du moteur (`sfx.extra`)

`sfx.extra: [[t, 'thud', gain]]`, en temps SOURCE, `gain` facultatif.

| nom | son | quand |
|---|---|---|
| `thud` | une feuille posée sur un bureau, doux et grave | un chiffre qui tombe, un trait barré, la chute |
| `pop` | petit blip boisé | une vraie arrivée : le logo ou le résultat qui compte, un événement d'une animation |
| `bell` | cloche FM | une réussite, une coche |
| `tap` | clic de pavé tactile | un clic montré à l'écran |
| `tom` | tom grave | un temps fort, une étape |
| `slide`, `swish` | glissé de papier, mouvement de cadre | bruit de mouvement : coupé par défaut (`sfx.swish: 0`) |

Les scènes ajoutent leurs propres sons (un `term` tape avec des clics de clavier, un `counter` cliquette). `sfx.accents` (0 par défaut) ajoute des blips sur les moments clés : laisse-le à 0.

## 3. Les fichiers livrés (`sfx.files`)

Chaque fichier est mis à niveau tout seul dans le mixage : `gain` = dB sous la voix (-10 par défaut). `peak: true` pose l'instant le plus fort pile sur `at` (pour les impacts).

| fichier | durée | pour | dans la spec |
|---|---|---|---|
| `zhhh.mp3` | 1,1 s | la transition de l'accroche vers le contenu, une carte de chapitre, avec un `glitch` au même `t` (une ou deux fois par vidéo) | `{ at, src, peak: true, gain: -8 }` |
| `impact-boom.mp3` | 1,8 s | LA révélation, un gros chiffre, le verdict de l'accroche, avec un `shake` | `{ at, src, peak: true, gain: -8 }` |
| `glass-shatter.mp3` | 1,6 s | un écran ou un logo qui casse (élément `shatter`) | `{ at: <breakAt>, src, peak: true }` |
| `pop-back.mp3` | 1,0 s | une interface qui revient, une fin qui s'efface | `{ at, src, gain: -10 }` |
| `riser.mp3` | 2,6 s | déconseillé : une montée avant un moment sonne faux | `{ endAt: <moment>, src, gain: -12 }` |

`zhhh` et `impact-boom` sont copiés dans le style par les réglages, donc déjà dans `assets/sfx/` de chaque montage. Les autres se copient dans le montage avant usage : `cp <skill>/assets/sfx/glass-shatter.mp3 video-agent/montages/<slug>/assets/sfx/`.

## Exemple

```js
sfx: {
  extra: [[22.71, 'pop', -8], [25.69, 'pop', -6]],          // les événements d'une animation (son τ + son début)
  files: [
    { at: 2.55, src: 'assets/sfx/zhhh.mp3', peak: true, gain: -8 },     // vers la carte « 1 / 2 »
    { at: 13.8, src: 'assets/sfx/impact-boom.mp3', peak: true, gain: -8 },
  ],
},
glitch: { keys: [[2.55, .3, .8]] },
shake: { keys: [[13.8, 24, .5]] },
```

Le `kit` du style s'ajoute à ces sons : inutile de le répéter dans la spec.
