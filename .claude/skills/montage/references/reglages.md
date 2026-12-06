# Réglages

Une fois, environ 10 minutes, plus le téléchargement du moteur. À la fin, l'utilisateur a :

- Node et ffmpeg installés et vérifiés ;
- le moteur prêt (Chrome ou Edge, whisper.cpp et son modèle, les 8 musiques, les icônes) ;
- le dossier `video-agent/` dans son dossier de travail, avec son style « plein écran dynamique » réglé à son goût ;
- s'il le veut : les autorisations, pour que Claude lance ffmpeg et le moteur sans demander à chaque fois, et une clé ElevenLabs.

`/montage réglages` relance tout. `/montage réglages style` va directement à l'étape 5 (couleur, police, sous-titres, vitesse).

## Comment le mener

- Parle simplement, tutoie, une question par message. Propose des choix, le conseillé en premier. « Par défaut » ou « passe » sont toujours de bonnes réponses.
- N'invente rien sur la personne : ce que tu ne sais pas devient une question.
- Ce qui est déjà en place (un outil installé, un dossier qui existe) se dit en une ligne et se saute.

## 1. Le dossier de travail

Toutes les commandes partent du dossier ouvert dans Claude Code. Il faut un dossier dédié aux vidéos, par exemple `C:/Users/<toi>/Videos/montage` sur Windows ou `~/Movies/montage` sur Mac.

Pas le dossier personnel lui-même (`C:/Users/<toi>` ou `~`) : le moteur cherche `video-agent/` dans le dossier de travail puis dans ses parents, mais jamais dans le dossier personnel. Si Claude Code est ouvert là, demande-lui de créer un dossier `montage` et de rouvrir Claude Code dedans.

## 2. Les outils

```bash
node -v
ffmpeg -version
git --version
yt-dlp --version
```

Montre une ligne par outil : la version, ou « manquant ».

| outil | à quoi il sert | Windows | macOS | Linux |
|---|---|---|---|---|
| Node 20 ou plus (22 LTS conseillé) | le moteur de rendu | `winget install OpenJS.NodeJS.LTS` | `brew install node` | nodejs.org ou le gestionnaire de paquets |
| ffmpeg | tout le travail sur l'image et le son | `winget install Gyan.FFmpeg` | `brew install ffmpeg` | `sudo apt install ffmpeg` |
| Git, avec Git Bash | Claude Code s'en sert pour lancer les commandes sur Windows | `winget install Git.Git` | `xcode-select --install` | `sudo apt install git` |
| yt-dlp (facultatif) | télécharger une vidéo de référence ou un rush en ligne | `winget install yt-dlp.yt-dlp` | `brew install yt-dlp` | `pipx install "yt-dlp[default]"` |
| deno (facultatif) | yt-dlp en a besoin pour YouTube | `winget install DenoLand.Deno` | installé avec yt-dlp | voir deno.com |

- Donne les commandes de ce qui manque. Lance-les toi-même seulement s'il te le demande.
- Windows : après `winget`, il faut fermer et rouvrir Claude Code, sinon les nouvelles commandes restent introuvables. Dis-le-lui avant, et qu'il relance `/montage réglages` ensuite : les étapes déjà faites seront sautées.
- Le navigateur : le moteur utilise Chrome, sinon Edge (toujours présent sur Windows), sinon Brave. Rien à installer.
- Quand yt-dlp échoue sur un lien qui marche dans le navigateur, mets-le à jour (`winget upgrade yt-dlp.yt-dlp`, `brew upgrade yt-dlp`, `pipx upgrade yt-dlp`).

## 3. Le moteur

```bash
node <skill>/engine/setup.mjs --check || node <skill>/engine/setup.mjs
```

Avant de lancer, dis ce qui va se télécharger : les paquets du moteur (15 Mo), un Chromium seulement si aucun Chrome ni Edge n'est trouvé (100 Mo), whisper.cpp et son modèle de transcription (0,5 Go), les 8 musiques. Les icônes sont dessinées sur l'ordinateur. Compte 3 à 6 minutes, une seule fois. Tout va dans `<skill>/.runtime/`, `<skill>/assets/music/` et `<skill>/assets/icons/`.

Si le setup signale une erreur, lis son message : il donne la commande qui répare (un outil manquant, un téléchargement coupé à relancer).

## 4. Le dossier `video-agent/`

```text
video-agent/
├── rushs/          tes vidéos brutes, un nom simple par fichier (astuce-excel-01.mp4)
├── montages/       un dossier par vidéo montée : source/spec.js, output/<slug>.mp4, le .srt, les aperçus
├── styles/
│   └── plein-ecran/
│       ├── style.json      ton look (étape 5)
│       └── assets/sfx/     les sons du style, copiés dans chaque montage
├── style.json      {"default": "plein-ecran"} : le style de chaque montage
├── .env            tes clés (facultatif, étape 7), jamais partagé
└── .tmp/           fichiers de travail, effacés après usage
```

```bash
mkdir -p video-agent/rushs video-agent/montages video-agent/styles/plein-ecran/assets/sfx
cp <skill>/assets/sfx/punch.mp3 <skill>/assets/sfx/pop.mp3 <skill>/assets/sfx/zhhh.mp3 <skill>/assets/sfx/impact-boom.mp3 video-agent/styles/plein-ecran/assets/sfx/
```

`punch` (sur les coups de zoom) et `pop` (sur les icônes) forment le kit : le moteur les place tout seul. `zhhh` (transition) et `impact-boom` (révélation) sont là pour que chaque montage les ait sous la main. Si `punch.mp3` ou `pop.mp3` manque dans `<skill>/assets/sfx/`, recrée-les : `node <skill>/engine/tools/sons.mjs`.

Un dossier `video-agent/` existe déjà : garde tout ce qu'il contient et ajoute seulement ce qui manque.

## 5. Le style

Pars du style de [plein-ecran.md](plein-ecran.md) (le bloc JSON du début), puis rends-le sien. Dis-le en une ligne : « Le style est déjà prêt. Je te pose 6 questions rapides pour qu'il te ressemble, puis je te le montre sur ta vidéo. » Une question par message :

1. **La langue de tes vidéos** : français (conseillé si tu parles français), anglais, espagnol... Le code va dans `creator.lang` (`fr`, `en`, `es`) : c'est la langue de la transcription.
2. **Ta couleur** : « Jaune vif (conseillé : il se lit sur le fond sombre et ne se confond pas avec la peau), ou ta couleur de marque ? Un code hex ou une couleur en mots. » Elle va dans `colors.accent`. Elle marque le mot prononcé, les titres et les cartes, donc elle doit être franche, jamais pastel. `colors.onAccent` (le texte posé dessus) : `#111111` sur une couleur claire, `#FFFFFF` sur une foncée.
3. **La police** : « Bricolage Grotesque (moderne et serrée, conseillée), Poppins (ronde et amicale), Montserrat (classique et solide), Archivo (épaisse et condensée) ou Inter (neutre) ? » Elle va dans `font.family`, `display.font` et `display.text`. Sa propre police : copie le fichier dans `video-agent/styles/plein-ecran/fonts/`, mets son nom dans `font.family` et son chemin depuis la racine du projet dans `font.src` (`video-agent/styles/plein-ecran/fonts/MaPolice.ttf`).
4. **Les sous-titres** : « Mot à mot, le mot prononcé sur un bloc de ta couleur (conseillé), ombre dure blanche (`hard`), ou bande noire en lettres capitales (`band`) ? » Puis : « Taille normale ou plus grands ? » (plus grands : `captions.size` 96). En capitales : `captions.upper: true`.
5. **Le rythme** : « Rapide, 1.1 (conseillé), très rapide, 1.15, calme, 1.05, ou naturel, 1 ? » Il va dans `pace.speed`.
6. **Ta fin de vidéo** : « Que dis-tu d'habitude à la fin ? Abonne-toi, commente un mot (GUIDE, LIEN), rien ? Et ton nom ou ton pseudo ? » Le nom va dans `creator.name`, le pseudo dans `creator.handle`, la consigne dans `notes` (`"Mot à commenter : GUIDE"`). Ajoute aussi dans `notes` une phrase sur son sujet et son public s'il la donne (`"Astuces Excel pour les comptables"`) : elle aide à trouver les titres et les accroches.

Écris `video-agent/styles/plein-ecran/style.json` (le JSON de [plein-ecran.md](plein-ecran.md) avec ses réponses, `"version": 1` et `"name": "Plein écran dynamique"` gardés) et `video-agent/style.json` :

```json
{ "default": "plein-ecran" }
```

Vérifie que le fichier se lit :

```bash
node -e 'JSON.parse(require("fs").readFileSync("video-agent/styles/plein-ecran/style.json","utf8")); console.log("style ok")'
```

Toutes les clés possibles : [style-schema.md](style-schema.md).

### L'aperçu sur sa vidéo

Quand le moteur est prêt et qu'il a un rush de 10 secondes ou plus dans `video-agent/rushs/` :

```bash
node <skill>/engine/short.mjs init video-agent/montages/essai-style --source "<rush>"
node <skill>/engine/short.mjs words video-agent/montages/essai-style <lang>
node <skill>/engine/short.mjs prepare video-agent/montages/essai-style
```

Ajoute dans `source/spec.js` un titre au début (un `label` avec `pre`, comme l'accroche de [plein-ecran.md](plein-ecran.md)) et un coup de zoom sur un mot fort, puis :

```bash
node <skill>/engine/short.mjs stills video-agent/montages/essai-style 0.05 2 5
```

Regarde d'abord les images toi-même : le titre lisible, le mot prononcé lisible sur son bloc, les sous-titres sous la bouche, le visage bien cadré et bien éclairé. Corrige ce qui ne va pas, puis montre-les et demande : « On garde, ou on change une chose ? » Un changement : modifie `style.json`, efface `video-agent/montages/essai-style`, refais `init` (il recopie le style) et de nouveaux aperçus. Une fois validé, efface `video-agent/montages/essai-style`.

Pas encore de rush : décris le look en 3 lignes, le premier montage le montrera.

## 6. Les autorisations (facultatif)

Le skill lance souvent les mêmes commandes. Propose de les autoriser pour ce dossier : montre les règles, demande, puis **ajoute-les** à `.claude/settings.local.json` (personnel) en gardant tout ce qui y est déjà. Crée le fichier s'il manque.

```json
{
  "permissions": {
    "allow": [
      "Bash(ffmpeg *)",
      "Bash(ffprobe *)",
      "Bash(yt-dlp *)",
      "Bash(node <skill>/engine/*)"
    ]
  }
}
```

- `<skill>` : le chemin du skill tel que Claude Code l'affiche au chargement.
- Seulement celles-là. Jamais `Bash(*)`, `Bash(rm *)`, `Bash(curl *)`, ni une règle pour tout un langage (`Bash(node *)`, `Bash(python *)`).
- Pendant que le skill tourne, ses propres `allowed-tools` couvrent déjà ces commandes. Ces règles servent aux autres moments.

## 7. ElevenLabs (facultatif)

Une clé ElevenLabs rend la transcription plus précise : les reprises, les faux départs et les noms propres sont mieux entendus, donc mieux coupés. Elle sert aussi à mesurer le niveau de la musique d'une vidéo de référence. Elle utilise les crédits de son compte ElevenLabs (quelques centimes par rush). Sans clé, tout marche avec whisper.cpp, gratuit.

S'il la veut :

1. Il crée une clé sur elevenlabs.io (réglages du compte, « API Keys »).
2. Crée le fichier vide et ouvre-le pour lui : `touch video-agent/.env`, puis `notepad video-agent/.env` (Windows), `open -e video-agent/.env` (macOS) ou `xdg-open video-agent/.env` (Linux).
3. Il colle lui-même une ligne `ELEVENLABS_API_KEY=sa_cle` et enregistre.
4. Vérifie sans l'afficher : `grep -c ELEVENLABS_API_KEY video-agent/.env` doit répondre `1`.

Ne demande jamais la clé dans la conversation. S'il la colle quand même, dis-lui de la supprimer sur elevenlabs.io et d'en créer une nouvelle.

## 8. Git (si le dossier est suivi par git)

Les vidéos sont lourdes et la clé est secrète. Ajoute ces lignes au `.gitignore` du dossier de travail :

```gitignore
video-agent/rushs/
video-agent/montages/**/assets/
video-agent/montages/**/stills/
video-agent/montages/**/*.mp4
video-agent/.tmp/
video-agent/.env
.claude/skills/montage/.runtime/
.claude/skills/montage/engine/node_modules/
.claude/skills/montage/assets/music/*.mp3
.claude/skills/montage/assets/icons/*.png
.claude/skills/montage/assets/icons/glyph/
```

`video-agent/.env` doit être ignoré même s'il saute le reste. Les trois dernières lignes ne servent que si le skill est rangé dans le projet.

## 9. Pour finir

Une ligne par étape : prêt, ou passé. Puis la marche à suivre :

1. Filme une astuce. Téléphone en vertical, 1080p ou plus, lumière de face (une fenêtre devant toi), micro proche (un micro-cravate change tout), regard dans l'objectif. Tu t'es trompé ? Fais une pause et reprends toute la phrase : le montage garde la dernière prise complète.
2. Mets le fichier dans `video-agent/rushs/`, puis tape `/montage`. Ou tape `/montage` suivi du chemin de ta vidéo.
3. Valide les aperçus, reçois la vidéo montée et son `.srt`.

Et plus tard :

- `/montage ref <vidéo>` copie le style d'une vidéo que tu aimes.
- `/montage réglages style` change ta couleur, ta police, tes sous-titres ou ton rythme.
- Une demande pour toutes tes vidéos (« sous-titres plus gros », « moins de musique ») se range dans ton style, pas seulement dans une vidéo.
