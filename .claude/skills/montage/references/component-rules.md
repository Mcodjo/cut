# Règles d'un composant animé

Une animation sur mesure (une interface, un document qu'on scanne, une liste qui se coche, un graphique qui se trace) est une page HTML que `short.mjs capture` transforme en clip. Ce fichier se copie dans `<projet>/files/beats/RULES.md`. Le superviseur remplit la première partie. Chaque sous-agent (ou le superviseur, s'il construit le composant lui-même) le lit en entier avant de commencer.

Exemple complet : `<skill>/examples/plein-ecran-archives/source/manuscrit.html`.

## 1. À remplir par le superviseur

- **Projet** : `<chemin absolu du montage>` (les chemins plus bas partent de là).
- **Moteur** : `node <chemin absolu du skill>/engine/short.mjs`
- **Style** : `source/style.json`. En clair : fond des cartes `<paper>`, texte `<ink>`, accent `<accent>`, texte posé sur l'accent `<onAccent>`, police des titres `<display.font>` (graisse `<display.weight>`), police du texte `<font.family>`.
- **Scène** : `1080x1920`, fond transparent (`--alpha`), posée par-dessus la caméra plein écran. Autre taille si c'est une carte.
- **Zones à laisser libres** : le visage (les yeux vers y `<...>`, la bouche vers y `<...>`), les sous-titres (y 1300 à 1500 dans le look plein écran), la bande de droite (140 px, de y 900 à 1700 : les boutons des applis). Le haut de l'image (y 200 à 800) est la zone des animations.
- **Les vraies données** : les noms, chiffres et textes exacts à montrer, tels que la personne les dit.
- **Les fichiers** : logos dans `assets/logos/`, icônes dans `assets/icons/`, images de référence d'une vraie interface (à reconstruire, jamais à coller).

## 2. Le contrat de la page

- Un seul fichier, `source/<id>.html`. Pour un composant par-dessus la caméra : `html, body { margin: 0; background: transparent; }` et `body { width: 1080px; height: 1920px; overflow: hidden; }`.
- **Tout dépend de `t`**, et seulement de `t` : `window.setT = function (t) { ... }` règle chaque style à partir du temps `t` (secondes depuis le début du composant). Pas d'animation CSS, pas de `transition`, pas de `setTimeout`, pas de `requestAnimationFrame`, pas de `Date.now()`, pas de hasard sans graine fixe. Appelle `window.setT(0)` à la fin du script. La capture appelle `setT` pour chaque image, pas forcément dans l'ordre.
- **Tout est dans la page ou dans le projet** : pas de réseau (pas de CDN, pas de Google Fonts). Les images sont des fichiers du projet (`../assets/...`) ou sont dessinées en SVG et CSS.
- **Les polices** se chargent par leur nom. Le moteur ajoute à la page : Archivo, Archivo Black, Bowlby One SC, Bricolage Grotesque, DM Sans, Geist Pixel, IBM Plex Sans Italic, Instrument Serif, Inter, JetBrains Mono, Montserrat, Nunito, Playfair Display, Poppins. Les autres ne sont pas garanties : les polices Apple (SF Pro) n'existent que sur Mac.
- **Le mouvement** : des ressorts amortis qui ne rebondissent pas, `S(x, w) = 1 - (1 + w·x)·e^(-w·x)` (`x` = temps depuis le début du geste, `w` de 14 à 26), et un lissage `x²(3 - 2x)` pour les balayages. Une entrée dure 0,15 à 0,3 s. Chaque action tombe sur son mot (son τ). Quelque chose bouge ou change toutes les 2 à 3 s au plus.
- **Lisible sur un téléphone** : texte de 40 px au moins, titres de 80 px et plus, contraste franc, rien dans les zones libres.
- **La sortie** : les 0,2 à 0,3 dernières secondes, le composant rétrécit un peu et s'efface, sauf si le superviseur coupe dessus.
- **Une mise en scène** : 2 ou 3 actes avec un retournement (la page vieillie, puis scannée, puis en ligne), plutôt qu'un seul objet qui glisse.

## 3. Capturer et vérifier

```bash
node <moteur> capture <projet> source/<id>.html --dur <durée> --alpha --out assets/<id>.mov
```

Puis lis `stills/<id>-sheet.jpg` (8 images réparties sur la durée ; `--at 0.1,1.5,2.9` choisit les temps). Vérifie : rien de coupé aux bords, tous les textes lisibles, chaque action sur son τ, pas d'image vide ou noire, fond transparent autour du contenu, aucune erreur `pageerror` ou `missing:` dans la sortie de la commande. Corrige et recapture jusqu'à ce que ce soit bon.

## 4. Ce que tu ne fais pas

Tu ne touches ni à `source/spec.js`, ni à `source/style.json`, ni au moteur, ni aux fichiers d'un autre composant. Tu ne lances ni `prepare`, ni `render`, ni `audio`, ni `final`.

## 5. Le rapport

Quelques lignes : les fichiers (`source/<id>.html`, `assets/<id>.mov`, `stills/<id>-sheet.jpg`), la durée, et les événements avec leur τ pour les sons (« τ 0.08 la page tombe, τ 2.80 le badge apparaît, τ 3.14 la fenêtre du navigateur arrive »), puis ce qui reste à décider.
