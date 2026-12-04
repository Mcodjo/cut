"""Génère une image d'aperçu 320x568 pour chaque style de montage.

Usage : python publisher/videos/styles/generer_apercus.py

Crée publisher/videos/styles/aperçus/<id>.png pour chaque style trouvé.
Dépendance : Pillow (déjà présent dans le projet).
"""
import json
import sys
from pathlib import Path

try:
    from PIL import Image, ImageDraw, ImageFont
except ImportError:
    print("Pillow est requis : pip install pillow")
    sys.exit(1)

STYLES_DIR = Path(__file__).resolve().parent
APERCUS_DIR = STYLES_DIR / "aperçus"
APERCUS_DIR.mkdir(exist_ok=True)

W, H = 320, 568

# Couleur distinctive par style
COULEURS = {
    "classique":   ((30,  30,  40),  (220, 180, 80)),
    "dynamique":   ((20,  10,  10),  (230, 60,  60)),
    "recit":       ((15,  25,  35),  (80,  160, 220)),
    "epure":       ((245, 245, 245), (40,  40,  40)),
    "tutoriel":    ((15,  35,  25),  (60,  200, 120)),
    "podcast":     ((25,  20,  35),  (160, 100, 220)),
    "promo":       ((10,  10,  10),  (255, 140, 0)),
    "vlog":        ((20,  30,  20),  (100, 210, 100)),
    "cinematique": ((8,   8,   12),  (180, 160, 220)),
}

ETIQUETTES_RYTHME = {
    "classique":   "Rythme : equilibre",
    "dynamique":   "Rythme : serre",
    "recit":       "Rythme : pose",
    "epure":       "Rythme : neutre",
    "tutoriel":    "Rythme : pedagogique",
    "podcast":     "Rythme : fluide",
    "promo":       "Rythme : tres serre",
    "vlog":        "Rythme : spontane",
    "cinematique": "Rythme : ample",
}


def charger_police(taille):
    """Tente de charger une police systeme ; retourne la police par defaut sinon."""
    for nom in ("arialbd.ttf", "DejaVuSans-Bold.ttf", "LiberationSans-Bold.ttf", "FreeSansBold.ttf"):
        for dossier in (Path("C:/Windows/Fonts"), Path("/usr/share/fonts/truetype/liberation"),
                        Path("/usr/share/fonts/truetype/freefont"), Path("/usr/share/fonts")):
            p = dossier / nom
            if p.exists():
                try:
                    return ImageFont.truetype(str(p), taille)
                except Exception:
                    pass
    return ImageFont.load_default()


def dessiner_apercu(style: dict, sortie: Path) -> None:
    sid = style.get("id", sortie.stem)
    bg, accent = COULEURS.get(sid, ((30, 30, 40), (200, 200, 200)))

    img = Image.new("RGB", (W, H), bg)
    draw = ImageDraw.Draw(img)

    # Bande d'accent en haut
    draw.rectangle([0, 0, W, 8], fill=accent)

    # Nom du style
    f_titre = charger_police(26)
    draw.text((W // 2, 50), style.get("nom", sid), font=f_titre, fill=accent, anchor="mm")

    # Séparateur
    draw.rectangle([40, 72, W - 40, 74], fill=(*accent, 180))

    # Description (deux lignes max)
    f_desc = charger_police(14)
    desc = style.get("description", "")
    mots = desc.split()
    lignes, ligne = [], []
    for mot in mots:
        if f_desc.getlength(" ".join(ligne + [mot])) < W - 60:
            ligne.append(mot)
        else:
            if ligne:
                lignes.append(" ".join(ligne))
            ligne = [mot]
        if len(lignes) == 2:
            break
    if ligne and len(lignes) < 2:
        lignes.append(" ".join(ligne))
    y = 90
    fg_desc = (180, 180, 180) if bg[0] < 128 else (80, 80, 80)
    for ln in lignes[:2]:
        draw.text((W // 2, y), ln, font=f_desc, fill=fg_desc, anchor="mm")
        y += 20

    # Parametres cles
    f_param = charger_police(13)
    r = style.get("rythme", {})
    c = style.get("cadrage", {})
    s = style.get("son", {})
    st = style.get("sous_titres", {})
    zoom = c.get("zoom", [1.0, 1.0])

    params = [
        ("Coupes",       ETIQUETTES_RYTHME.get(sid, f"pause min {r.get('pause_min', 0.2)} s")),
        ("Zoom",         f"{zoom[0]:.2f} a {zoom[1]:.2f}x"),
        ("Sous-titres",  st.get("placement", "cou") + f", {st.get('mots_par_ligne', 6)} mots/ligne"),
        ("Effets",       s.get("sfx_level", "sobre")),
        ("Etalonnage",   style.get("image", {}).get("etalonnage", "doux")),
        ("Couper euh",   "oui" if r.get("couper_euh", True) else "non"),
    ]
    y = H // 2 - 60
    fg_label = (140, 140, 140) if bg[0] < 128 else (100, 100, 100)
    fg_val = (230, 230, 230) if bg[0] < 128 else (30, 30, 30)
    for label, valeur in params:
        draw.text((50, y), f"{label} :", font=f_param, fill=fg_label, anchor="lm")
        draw.text((W - 50, y), valeur, font=f_param, fill=fg_val, anchor="rm")
        draw.rectangle([50, y + 10, W - 50, y + 11], fill=(*bg[:3], 60) if len(bg) == 3 else (60, 60, 60))
        y += 28

    # Usage conseille
    f_usage = charger_police(13)
    usage = style.get("usage", "")
    draw.rectangle([0, H - 60, W, H], fill=tuple(max(0, v - 15) for v in bg[:3]))
    draw.text((W // 2, H - 32), usage[:48], font=f_usage, fill=accent, anchor="mm")

    img.save(sortie, "PNG")
    print(f"  {sortie.name}")


def main():
    fichiers = sorted(STYLES_DIR.glob("*.json"))
    if not fichiers:
        print(f"Aucun style trouve dans {STYLES_DIR}")
        return
    print(f"Generation de {len(fichiers)} apercu(s) dans {APERCUS_DIR}")
    for f in fichiers:
        try:
            style = json.loads(f.read_text(encoding="utf-8"))
            sortie = APERCUS_DIR / f"{f.stem}.png"
            dessiner_apercu(style, sortie)
        except Exception as e:
            print(f"  Erreur {f.name} : {e}")
    print("Termine.")


if __name__ == "__main__":
    main()
