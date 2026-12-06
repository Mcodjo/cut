# La musique

Chaque montage prend une piste de `<skill>/assets/music/` : 8 nappes calmes, générées par code, gardées à l'oreille sur 18 essais. Pas de droits à payer ni à déclarer : elles passent partout, YouTube compris. Chacune dure environ 2 min 30, masterisée à -16 LUFS. `tracks.json` donne pour chacune l'id, le nom, le tempo (BPM), une description et la durée. Le setup les fabrique sur l'ordinateur.

```js
music: { bed: '<id>', offset: <s> },   // <skill>/assets/music/<id>.mp3, sur n'importe quel ordinateur
```

- `bed` choisit une piste par son id. `offset` : la seconde du fichier où elle démarre (plus bas).
- `src` prend un autre fichier à la place : une musique dont l'utilisateur a les droits (la sienne, achetée, ou sous licence libre). Copie-la dans `assets/` du montage et écris `music: { src: 'assets/<fichier>.mp3', offset: 0 }`. Un `music.src` dans son style passe avant la bibliothèque pour toutes ses vidéos.
- `mute: true` : pas de musique.
- Jamais une chanson du commerce dans le montage. Pour un son à la mode sur Instagram ou TikTok, il l'ajoute dans l'appli au moment de publier : livre alors la vidéo avec `music: { mute: true }`, ou avec une nappe très basse.
- La musique générée par le moteur (ni `bed` ni `src`) : seulement si la vidéo a besoin des coupures de batterie (`music.breaks`) ou de l'arrêt façon cassette (`pause`), qu'une nappe ne fait pas. Ou si l'utilisateur la demande.
- Format long (`format: 'youtube'`) : `music: { chapters: [[at, '<id>'], ...] }` (temps source) joue une nappe par chapitre, avec un fondu enchaîné de 2 s centré sur chaque `at`. Sans ça, une seule nappe tient toute la vidéo.
- Les nappes restent calmes sous la voix exprès. Des musiques plus chargées ont été essayées et refusées : trop présentes sous une voix.

## Choisir selon ce que la personne doit ressentir à l'accroche

| piste (`id`) | BPM | énergie | ce qu'on entend | parfaite pour | à éviter pour |
|---|---|---|---|---|---|
| Enquête (`enquete`) | 90 | 2 | drone grave, pulsation filtrée, battement de cœur, piano feutré | les révélations et les coulisses : « j'ai découvert », ce que personne ne montre, une histoire. **Par défaut si tu hésites** | les tutoriels enjoués |
| Thriller (`thriller`) | 84 | 3 | ostinato 3-3-2 piqué, impacts graves lointains, piano sombre | les mises en garde : « arrête de faire ça », une arnaque, une faille, une polémique | les bonnes nouvelles |
| Filature (`filature`) | 92 | 3 | pizzicato feutré, contrebasse qui rôde, vibraphone de film noir | les astuces cachées, les fonctions secrètes, « ils ne veulent pas que tu saches ». Un peu joueuse | les sujets lourds ou émouvants. Son coup de balai toutes les 1,3 s peut sonner comme un bruitage sous les animations |
| Arpège sombre (`arpege`) | 96 | 3 | arpège de synthé qui s'ouvre lentement, basse pulsée, lead lointain | la tech et les outils : un nouvel outil, comment ça marche, une démo. **Par défaut pour la tech** | les histoires personnelles |
| Code noir (`code-noir`) | 98 | 4 | techno minimale feutrée, kick doux, accords dub en écho | construire, coder, automatiser : une méthode pas à pas, un écran, un « je l'ai fait en 1 jour » | le drame |
| Néon (`neon`) | 104 | 5, la plus énergique | arpège en 16e qui pompe, basse en octaves, ville de nuit | les victoires et les annonces : un résultat, un lancement, un avant après | les sujets sérieux ou tristes |
| Compte à rebours (`compte-a-rebours`) | 100 | 4, monte | tic-tac, basse pulsée qui s'ouvre, nappe qui monte, impacts | les vidéos sans visage avec un verdict (qui gagne ?). **Refusée sous une voix** : le tic-tac couvre tout, jamais en face caméra | toute vidéo face caméra |
| Sonar (`sonar`) | 80 | 1, la plus calme | pings de sonar en écho, drone grave, pulsation lente | les vidéos sans voix seulement. **Refusée sous une voix** : ses pings sonnent comme des bruits bizarres | toute vidéo face caméra |

Choix rapide, pour une vidéo face caméra :

| la personne doit se sentir... | piste |
|---|---|
| curieuse d'un secret | Enquête, ou Filature si c'est une astuce |
| inquiète ou indignée | Thriller |
| impressionnée par un outil | Arpège sombre |
| prête à s'y mettre | Code noir |
| enthousiaste | Néon |
| pensive | Enquête |

Pour départager :

- **Le débit** : quelqu'un qui parle vite et dense, une piste plus calme (Enquête). Une voix posée avec beaucoup de visuels, une piste plus vive (Code noir, Néon).
- **La rotation** : jamais la piste de la vidéo précédente. Vérifie les dernières :
  ```bash
  ls -t video-agent/montages/*/source/spec.js | head -5 | xargs grep -hoE "bed: '[a-z-]+'"
  ```
- **Dis quelle piste et pourquoi**, en une ligne, en livrant la vidéo : il peut en demander une autre.

## Choisir le moment (`offset`)

Chaque piste suit le même arc :

1. `intro` : 4 mesures clairsemées.
2. `a` : la pulsation ou la basse entre.
3. `b` : le groove le plus plein avant la pause.
4. `brk` : la batterie et la basse sortent (8 mesures, 4 pour arpege et sonar).
5. `c` : tout revient, avec une couche aiguë en plus.
6. `out` : la fin.

Les temps sont des secondes du FICHIER :

| id | a | b (ce qui entre) | brk | c | out |
|---|---|---|---|---|---|
| enquete | 10.7 | 42.7 (battement, claviers) | 85.3 | 106.7 | 138.7 |
| arpege | 10.0 | 40.0 (kick) | 80.0 | 90.0 | 130.0 |
| filature | 10.4 | 41.7 (vibraphone, charleston) | 83.5 | 104.3 | 135.7 |
| compte-a-rebours | 9.6 | 38.4 (piano, impacts) | 76.8 | 96.0 | 134.4 |
| sonar | 12.0 | 48.0 (arpège) | 84.0 | 96.0 | 132.0 |
| code-noir | 9.8 | 39.2 (kick, charleston) | 78.4 | 98.0 | 137.1 |
| thriller | 11.4 | 45.7 (piano) | 80.0 | 102.9 | 137.1 |
| neon | 9.2 | 36.9 (kick, charleston) | 73.8 | 92.3 | 138.5 |

`offset` se compte dans le fichier. P et E plus bas sont des temps de la vidéo montée (la colonne « short » de `files/words.md`).

- **Par défaut** : `offset` = le temps `a`. Une vidéo courte n'a pas la place pour 10 s d'intro : la pulsation est là dès la première image, et `b` relance l'énergie une trentaine de secondes plus loin.
- **Une grosse chute** (une révélation, un chiffre, le verdict) au temps P : `offset = c - P`. La pause ouvre 10 à 20 s d'air juste avant, et tout revient sur la chute. Idéal avec Néon et Code noir.
- **Une phrase forte dite les yeux dans l'objectif** au temps E : `offset = brk - E`. La batterie sort pile quand il parle.
- **Ne dépasse jamais `out`** : `offset` + durée de la vidéo doit rester sous le `out` de la piste. Après, elle s'éteint et repart sur son intro.
- L'étape `audio` fait entrer la musique en fondu (0,4 s), la fait sortir sur la dernière 1,2 s et la baisse sous la voix. Le style plein écran la règle à -27 LUFS (`mix.music`), baisse 0,5 sous la voix (`mix.duck`), sortie à -14 LUFS.

## Recréer ou ajouter une piste

- **Les fichiers ont disparu** : `node <skill>/engine/music.mjs` (en arrière-plan, quelques minutes) recrée les 8 pistes dans `<skill>/assets/music/` avec les mêmes notes et le même arrangement.
- **Une nouvelle piste** : elle s'écrit dans `engine/lib/chill-styles.js`.
  1. Fais-la dans un dossier de travail : `node <skill>/engine/music.mjs <id> --out video-agent/.tmp/musique`.
  2. Fais-la écouter à l'utilisateur.
  3. Seulement s'il la garde : ajoute l'id à `LIBRARY` dans `engine/music.mjs` et une ligne dans les deux tableaux de cette page.
- **Les styles gardés dans le code mais pas dans la bibliothèque** : `lofi-nuit`, `nappe`, `piano-feutre`, `dub`, `trip-hop`, `nostalgie`, `bali`, `jazz-feutre` (calmes), `labo`, `nuit-blanche` (tension). `node <skill>/engine/music.mjs --all --out <dossier>` les fait toutes les 18.
