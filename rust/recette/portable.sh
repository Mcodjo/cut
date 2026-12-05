#!/usr/bin/env bash
# Prépare le dossier portable de Motivy : l'application, la ligne de commande, FFmpeg et le modèle de transcription.
# Usage : portable.sh <dossier_destination> <dossier_ffmpeg> <modele_whisper.bin>
set -euo pipefail
dest="$1"; ffmpeg_dir="$2"; modele="$3"
racine="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$dest/outils" "$dest/modeles"
cp "$racine/target/release/motivy" "$racine/target/release/motivy-cli" "$dest/"
cp "$ffmpeg_dir/ffmpeg" "$ffmpeg_dir/ffprobe" "$dest/outils/"
cp "$modele" "$dest/modeles/"
cat > "$dest/motivy.sh" <<'LANCE'
#!/usr/bin/env bash
ici="$(cd "$(dirname "$0")" && pwd)"
export MOTIVY_DONNEES="$ici/donnees" MOTIVY_MODELE="$ici/modeles/$(ls "$ici/modeles" | head -1)"
exec "$ici/motivy" "$@"
LANCE
chmod +x "$dest/motivy.sh"
cat > "$dest/LISEZMOI.txt" <<'TXT'
Motivy, version portable.
Lancez motivy.sh (ou motivy-cli aide). Tout reste dans ce dossier : donnees, outils et modeles.
La licence de Motivy est dans le depot ; celles de FFmpeg et des polices accompagnent leurs fichiers.
TXT
echo "Dossier portable prêt : $dest"
