# Essai de l'application réelle

`pilote.py` ouvre la vraie application Motivy et la pilote comme une personne : réglage du modèle, choix de la vidéo,
deux styles avec aperçu, texte, export, styles, outil rapide. Il écrit des captures PNG et `resultat.json`.

Il faut `tauri-driver` (`cargo install tauri-driver --locked`), `WebKitWebDriver` et un écran (sous Linux, `Xvfb`).

```bash
cargo build -j 2 -p motivy --features custom-protocol
Xvfb :99 -screen 0 1400x1000x24 &
export DISPLAY=:99 MOTIVY_DONNEES=/tmp/motivy-essai
tauri-driver --native-driver /usr/bin/WebKitWebDriver &
python3 application/essais/pilote.py target/debug/motivy video.mp4 sortie modele.ggml.bin
```

La vidéo exportée est ensuite contrôlée avec `ffprobe` (dimensions, images, durée image et son).
