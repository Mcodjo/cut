# Recette de la version Rust

Mesures faites avec `recette/recette.py` sur le CLI compilé en release, 2 coeurs, modèle Whisper `small`, voix de synthèse (espeak-ng) sur des images de mire. Aucune vidéo de personne réelle : le cadrage sur le visage n'est donc pas évalué ici.

## Quatre vidéos (style classique)

| Vidéo | Entrée | Sortie | Durée de traitement | Gain de durée | Image / son | Mots (source / montée / retrouvés) |
|---|---|---|---|---|---|---|
| 01-paysage-parole | 1920x1080, 28.433 s | 1080x1920, 552 images, 18.4 s | 43.0 s | 35.3 % | 0 ms d'écart | 59 / 60 / 88.3 % |
| 02-vertical-hesitations | 1080x1920, 14.133 s | 1080x1920, 264 images, 8.8 s | 22.2 s | 37.7 % | 0 ms d'écart | 34 / 34 / 100.0 % |
| 03-carre-court | 1080x1080, 5.4 s | 1080x1080, 112 images, 3.733 s | 9.9 s | 30.9 % | 0 ms d'écart | 11 / 11 / 100.0 % |
| 04-sans-son | 1280x720, 10.0 s | 1920x1080, 300 images, 10.0 s | 17.1 s | sans son % | 0 ms d'écart | - / - / - % |

Le pic de mémoire mesuré (CLI et FFmpeg compris) est de 701 Mo.

## Neuf styles sur la même vidéo

![Planche des neuf styles](captures/10-planche-styles.png)

| Style | Durée de traitement | Durée de la vidéo |
|---|---|---|
| classique | 31.3 s | 18.4 s |
| dynamique | 30.4 s | 17.167 s |
| recit | 40.5 s | 19.333 s |
| epure | 7.5 s | 18.8 s |
| tutoriel | 31.1 s | 19.067 s |
| podcast | 35.6 s | 20.467 s |
| promo | 36.0 s | 17.0 s |
| vlog | 38.6 s | 18.1 s |
| cinematique | 56.0 s | 19.167 s |

Aperçu de 8 secondes : 12.1 s.

## Défaut trouvé et corrigé pendant la recette

Après une longue pause, Whisper date les premiers mots de la phrase dans le silence. Le filtre anti-invention les écartait : 44 mots sur 59 étaient retrouvés. Les mots qui s'enchaînent avec la parole suivante sont maintenant gardés et répartis sur la parole mesurée (test `les_premiers_mots_apres_une_pause_ne_sont_pas_perdus`). Résultat : 59 mots sur 60 retrouvés.

## Application réelle

Pilotée par `application/essais/pilote.py` (tauri-driver, WebKitWebDriver, Xvfb) : captures dans `docs/captures/app-*.png`.

## Limites connues

- `aarch64-linux-android` : la vérification s'arrête à `ring`, qui demande le compilateur C du NDK Android, absent de cet environnement. Le reste du moteur est du Rust pur.
- Le lecteur intégré de cet environnement Linux ne lit pas le H.264 : l'aperçu y montre une image fixe, la vidéo se lit sous Windows et macOS.
- Le trousseau du système est vérifié par un essai d'écriture, de lecture et de suppression ; l'interface de saisie de clé n'a pas été pilotée.
