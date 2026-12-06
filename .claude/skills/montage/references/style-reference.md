# Copier le style d'une vidéo de référence

Le montage d'une autre vidéo marche et l'utilisateur veut le même sur ses rushs. Tu mesures ce montage au lieu de le deviner, tu l'écris sous forme de style, tu le prouves sur un de ses rushs, puis tu l'améliores.

Ce que tu produis :

- `video-agent/styles/<nom>/style.json` : le style que le moteur lit (`--style <nom>` à l'`init`).
- `video-agent/styles/<nom>/STYLE.md` : ce qui a été mesuré, et les règles que le moteur ne sait pas tenir seul (à appliquer dans chaque spec).
- `video-agent/styles/<nom>/stills/` (images clés de la référence) et `assets/` (sons, logos), copiés dans chaque montage qui utilise ce style.
- Le montage test : `video-agent/montages/<slug>-<nom>/output/<slug>-<nom>.mp4`.

Lis la section « Leçons » en bas avant de commencer : chaque règle vient d'une copie refusée.

## Avant de commencer

- `ffmpeg -version` doit répondre (sinon l'étape 0 de SKILL.md).
- `<nom>` : le pseudo du créateur copié, en minuscules avec des tirets, sauf si l'utilisateur choisit un nom.
- Les fichiers de travail vont dans `video-agent/.tmp/ref-<nom>/` (`W` plus bas).
- Tu copies un STYLE (rythme, cadrage, typographie, sons, couleurs), jamais les éléments de la vidéo : ni sa musique, ni ses images, ni ses logos, ni une police qui n'est pas libre.

## 1. Récupérer la référence

- Un fichier local : utilise-le.
- Un lien YouTube : `yt-dlp -o "W/ref.%(ext)s" "<lien>"`.
- Instagram ou TikTok : essaie `yt-dlp`. Si la plateforme demande une connexion, demande à l'utilisateur d'enregistrer la vidéo et de te donner le fichier. Jamais de cookies ni de compte.
- Si tu peux, étudie 2 ou 3 vidéos du même format : une seule peut être l'exception.

## 2. Mesurer

Fais les trois passes. Un style copié depuis les images seules rate la moitié du travail : le son et le rythme.

Avec des sous-agents (Claude Code en a), fais toi-même les planches et `cuts.txt`, puis confie Images, Son et Zooms à trois sous-agents en même temps, chacun avec les chemins absolus, sa section recopiée en entier et un seul fichier à écrire (`W/notes-images.md`, `W/notes-son.md`, `W/notes-zooms.md`, des nombres et des temps). Sinon, fais les passes l'une après l'autre.

### Images et coupes

```bash
mkdir -p W
ffmpeg -v error -y -i W/ref.mp4 -vf "fps=2,scale=270:480,tile=8x3:padding=4:color=black" W/planche-%02d.jpg
ffmpeg -hide_banner -i W/ref.mp4 -vf "scdet=threshold=12" -an -f null - 2>&1 | grep -o "scd.time: [0-9.]*" | cut -d' ' -f2 > W/cuts.txt
ffprobe -v error -show_entries format=duration -of csv=p=0 W/ref.mp4
```

- Chaque planche a 24 cases à 2 images par seconde : la planche N, case i (à partir de 0), montre la seconde 12(N-1) + i/2.
- Secondes par plan = durée / (lignes de `cuts.txt` + 1).

Lis TOUTES les planches et note :

- **Les cadres** : plein écran, écran partagé (où passe la jointure), fond uni avec texte, personne détourée, B-roll, captures d'écran.
- **Les sous-titres, par cadre** : allure de la police (condensée, ronde, à empattements), casse, graisse, taille, position sur le corps, façon d'apparaître (mot à mot, par groupe, en fondu, en coupe), mots mis en valeur et comment.
- **Les titres, icônes et images** : type, bord, taille, moment d'arrivée (sur le mot qui les nomme ?), s'ils s'empilent.
- **L'accroche** (2 premières secondes), **la fin** (3 dernières), **l'étalonnage** (lumineux et plat, ou contrasté et sombre).

Garde 6 à 10 images clés :

```bash
mkdir -p video-agent/styles/<nom>/stills
ffmpeg -v error -y -ss <secondes> -i W/ref.mp4 -frames:v 1 video-agent/styles/<nom>/stills/t<secondes>.jpg
```

### Son

```bash
ffmpeg -v error -y -i W/ref.mp4 -lavfi "showspectrumpic=s=3000x500:legend=0:scale=log:stop=11000" W/spectre.png
```

- L'image fait 3000 px de large : une coupe à t secondes est à x = 3000 × t / durée. Lis-la à côté de `cuts.txt`.
- Un trait vertical fin et clair en haut = un clic. Large et bas = un boum. Une traînée qui monte = un whoosh. Un trou sombre dans la bande régulière de la musique = le rythme qui s'arrête.
- Zoome sur une coupe : `ffmpeg -v error -y -ss <coupe - 1> -t 2 -i W/ref.mp4 -lavfi "showspectrumpic=s=1000x500:legend=0:scale=log:stop=11000" W/coupe-<n>.png`.
- **Le tempo** : compte les traits bas réguliers sur 10 s, multiplie par 6 : ce sont les BPM.
- **Le niveau de la musique sous la voix** : à l'œil sur le spectre. Avec une clé ElevenLabs (`ELEVENLABS_API_KEY` dans `video-agent/.env`, quelques crédits, dis-le avant), son outil d'isolation de la voix permet de le mesurer : niveau de la voix quand elle parle moins niveau du mélange quand la voix se tait. Ne soustrais jamais la voix isolée du mélange : elle n'est pas en phase, le résultat sort plus fort que la voix.

Note où la musique commence et quel événement prend quel son : coupe, titre, zoom, impact.

### Zooms

Sur les planches, mesure la hauteur du visage en part de la hauteur de l'image sur une dizaine de cases, et liste les sauts de taille d'une case à l'autre :

- un saut sur une coupe = un changement de cadrage entre deux plans ;
- un saut dans un même plan = un coup de zoom ;
- une croissance lente dans un plan = une poussée (`zoom.drift`).

Note la fourchette (par exemple visage de 12 à 25 % de l'image), les coups de zoom par 10 s, et s'il y a une poussée. Ces nombres sont le plafond de ta copie.

## 3. Écrire le style

`video-agent/styles/<nom>/STYLE.md`, en français, chaque ligne avec sa valeur et la mesure qui la justifie :

```markdown
# Style : <nom>

Copié de <lien>, mesuré le <date>. S'applique par-dessus references/plein-ecran.md : ce qui n'est pas ici reste comme là-bas.

## Coupes
- coupe franche toutes les 1,4 s en moyenne (35 coupes en 50 s), pas de fondu
## Cadrage
- visage de 12 à 25 % de l'image ; coup de zoom 1.1 au plus, environ toutes les 4 s ; poussée lente 0,6 %/s
## Sous-titres
- ...
## Titres et images
- ...
## Son
- rythme boom bap vers 90 BPM dès l'accroche, 12 dB sous la voix, coupé 0,3 s sur les coups de zoom
- un pop sur chaque icône (assets/sfx/pop.mp3)
## Étalonnage
- ffmpeg : eq=contrast=1.08:saturation=0.9,vignette=PI/5,unsharp=5:5:0.4
## Laissé de côté
- les clics sur chaque entrée : bruit de mouvement (Leçons)
## À faire dans chaque spec
- ce que le moteur ne tient pas seul (une carte de chapitre, une animation HTML, un B-roll)
```

Puis `video-agent/styles/<nom>/style.json`, avec les valeurs les plus proches que le moteur connaît (toutes les clés dans [style-schema.md](style-schema.md)) :

| ce que tu as mesuré | la clé |
|---|---|
| les couleurs (fond des cartes, texte, accent) | `colors.paper`, `colors.ink`, `colors.accent`, `colors.onAccent`, `paper.bg: 'flat'` pour un fond uni |
| la police des titres et des chiffres | `font.family`, `display.font`, `display.weight` (polices livrées : scene-library et style-schema) |
| les sous-titres | `captions.style` (26 looks : `rise`, `hard`, `stack` pour des mots énormes condensés, `band`, `dim`, `mix`...), `size`, `maxWords`, `font`, `upper`, `yKeys` |
| la caméra toujours en plein écran, ou un écran partagé fixe | `layout.seam` (0 = plein écran, 1160 = papier en haut et caméra en bas) |
| des coupes franches partout | `cuts: 'hard'` |
| la poussée lente dans chaque plan | `zoom.drift` (0,6 %/s = `0.006`) |
| le débit | `pace.speed` (et `pace.tighten` pour les respirations gardées) |
| l'étalonnage | `grade` : `true` pour le naturel, sinon une chaîne ffmpeg |
| les sons automatiques | `sfx.kit` (`cut`, `pop`, `punch`, fichiers dans `assets/sfx/` du style), `sfx.kit.gain` |
| la musique qui se coupe sur les zooms | `music.dropOn: 'punch'` |
| ce que le moteur ne tient pas | `notes` (une règle par ligne, suivie dans chaque montage) |

Pars du look le plus proche de [assets/looks.json](../assets/looks.json) : `plein-ecran` pour un face caméra plein cadre, `poster` pour des coupes très rapides avec un mot énorme sur la caméra, `papier` ou `pop` pour un écran partagé avec des cartes.

**Les sons** (dans `video-agent/styles/<nom>/assets/sfx/`) : prends le fichier le plus proche dans `<skill>/assets/sfx/` (`punch`, `pop`, `zhhh`, `impact-boom`, `glass-shatter`, `pop-back` : [sfx.md](sfx.md)), ou un son du moteur dans `sfx.extra` (`thud`, `pop`, `tap`, `bell`, `tom`). Générer un son (ElevenLabs) seulement si rien ne s'en approche et que l'utilisateur est d'accord : ça utilise ses crédits.

**Les logos** : chaque outil nommé à l'écran montre son vrai logo (`assets/logos/`), jamais une lettre dans un rond.

Puis ajoute le style à la liste : `video-agent/style.json` reste `{"default": "<style par défaut>"}`, sauf si l'utilisateur veut que ce nouveau style devienne celui par défaut.

## 4. Le tester

1. Prends le rush donné, sinon un rush de 10 à 20 s de `video-agent/rushs/`.
2. Monte-le avec le style (SKILL.md, étapes 1 à 5), slug `<slug du rush>-<nom>` : `init ... --style <nom>`. La spec ajoute ce que STYLE.md demande dans « À faire dans chaque spec ».

## 5. Comparer avant de montrer

Les aperçus d'abord, puis le rendu, référence en haut et copie en dessous, aux mêmes secondes :

```bash
ffmpeg -v error -y -i W/ref.mp4 -i video-agent/montages/<slug>-<nom>/output/<slug>-<nom>.mp4 -filter_complex "[0:v]fps=1,scale=216:384,trim=end_frame=15,tile=15x1[a];[1:v]fps=1,scale=216:384,trim=end_frame=15,tile=15x1[b];[a][b]vstack" -frames:v 1 W/comparaison.jpg
```

Case par case : taille et graisse des lettres, taille des titres et des logos, étalonnage, pas de fondu là où la référence coupe, sous-titres hors de la bouche, rien à l'envers. Passe le spectre sur la copie aussi : les sons tombent sur les coupes, la musique est au même niveau sous la voix. Mesure le visage : pas plus de zooms que la référence, jamais un visage plus gros. Corrige chaque écart avant de montrer : l'utilisateur ne doit jamais être celui qui le trouve.

## 6. Améliorer

Une fois la copie fidèle, propose ce qui la rend meilleure que la référence, en une ligne chacun, et applique ce qu'il accepte :

- une accroche lisible dès la première image si la référence n'en a pas ;
- les sous-titres sortis de la bouche s'ils la couvrent ;
- des coups de zoom mieux placés (sur les mots forts, au plus 1.15) ;
- moins de bruits de mouvement, un vrai son sur la révélation ;
- une carte de chapitre pour structurer une liste d'astuces ;
- un étalonnage qui garde une peau naturelle.

## 7. Livrer

Ouvre la vidéo test (les aperçus ont été validés avant le rendu, SKILL.md étape 6), puis dis en quelques lignes : ce qui a été mesuré (secondes par plan, BPM, niveau de la musique, zooms), ce qui a été copié, ce qui a été laissé de côté et pourquoi, ce qui a été amélioré, et où vit le style. Ensuite, `/montage <rush> style <nom>` l'utilise. Chaque refus de l'utilisateur s'écrit dans STYLE.md et dans `notes` du style.

## Leçons (ce qui a été refusé, et la correction)

Ces règles viennent d'une vraie copie de style (un créateur face caméra avec des cartes de couleur, des sous-titres « affiche » et des stickers), refusée quatre fois avant d'être gardée.

1. **Copiée depuis les images seulement : « pas de bruitages, pas d'énergie ».** La plupart d'un style ne se voit pas sur les images. Lis le spectre (rythme, clics, boums), compte les coupes (une coupe toutes les 1 à 1,5 s, c'est le rythme), pose les stickers sur le mot qui les nomme, un mot à la fois.
2. **« Les zooms sont beaucoup trop agressifs. »** Mesure la référence au lieu de deviner. Un coup de zoom toutes les 4 s au plus, jamais au-dessus de 1.15, gardé jusqu'à la coupe suivante. Tes nombres restent dans ceux de la référence.
3. **« Ça manque clairement de qualité. »** Lettres d'affiche plus hautes que larges, petits mots dans la même police condensée, chaque mot qui arrive d'un coup. Stickers et logos grands (300 à 460 px sur 1080), pas de petites icônes perdues. Coupes franches partout : un fondu par la couleur du fond clignote entre deux plans. Sous-titres là où la référence les met (souvent sur la poitrine), pas sur la bouche. Rotations en radians : -4 retourne un logo.
4. **« Mets du B-roll à la place des vidéos IA. »** Là où la référence montre des clips générés, utilise les vrais plans de l'utilisateur (0,5 à 1,5 s, plein écran, coupe franche, sur le mot d'action). Sans plan, un titre ou un coup de zoom, jamais un clip d'illustration au hasard.
5. **Les clics d'interface copiés : « un clic toutes les deux secondes, insupportable ».** Ne copie jamais les clics, tics ou whooshes d'entrée, même si la référence en a. Garde seulement les sons des vrais moments (un logo qui casse, le mot du CTA qui s'écrit). Les couleurs peuvent changer : « même style, ma couleur, un fond sombre assorti » est une demande normale.
6. **Montée sonore et étalonnage copiés : « ce bruit est n'importe quoi », « l'étalonnage est moche ».** Pas de montée (riser) avant un moment : garde seulement l'impact dessus. Pour l'étalonnage, éclaircis sans jamais retirer le rouge ou l'orange de la peau : étire les blancs presque pareil sur rouge, vert et bleu, monte un peu les tons moyens, saturation +6 %, une touche de netteté, et compare la couleur du visage avec la référence.

Règles qui restent : les stickers viennent des vraies photos de l'utilisateur, jamais d'un visage généré ; chaque app nommée montre son vrai logo ; copie le son de la référence, pas tes réglages par défaut (pas de musique calme si la référence a un rythme marqué).
