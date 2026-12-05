#!/usr/bin/env python3
"""Recette de Motivy : quatre vidéos, neuf styles sur la même vidéo, planche comparative, temps, mémoire, mots.

Usage : recette.py <motivy-cli> <dossier_videos> <dossier_sortie> <modele_whisper>
"""
import difflib, json, os, re, shutil, subprocess, sys, time, unicodedata

CLI, VIDEOS, SORTIE, MODELE = sys.argv[1:5]
os.makedirs(SORTIE, exist_ok=True)
ENV = dict(os.environ, MOTIVY_DOSSIER=os.path.join(SORTIE, "travail"), MOTIVY_STYLES=os.path.join(SORTIE, "styles"), MOTIVY_MODELE=MODELE)
STYLES = ["classique", "dynamique", "recit", "epure", "tutoriel", "podcast", "promo", "vlog", "cinematique"]


def lancer(*args):
    """Lance le CLI et rend (secondes, pic de mémoire en Mo, sortie texte)."""
    t0 = time.time()
    p = subprocess.Popen([CLI, *args], env=ENV, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    sortie, erreur = p.communicate()
    return round(time.time() - t0, 1), p.returncode, sortie.strip(), erreur.strip().splitlines()[-1] if erreur.strip() else ""


def mesurer(*args):
    """Comme lancer, avec le pic de mémoire du CLI et de ses descendants (FFmpeg compris)."""
    import resource
    avant = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    r = lancer(*args)
    apres = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    return r + (round(max(apres, avant) / 1024),)


def sonde(chemin):
    j = json.loads(subprocess.check_output(["ffprobe", "-v", "error", "-count_frames", "-show_entries", "stream=codec_type,width,height,nb_read_frames,duration,sample_rate,r_frame_rate", "-of", "json", chemin]))
    v = next(s for s in j["streams"] if s["codec_type"] == "video")
    a = next((s for s in j["streams"] if s["codec_type"] == "audio"), None)
    return {"largeur": v["width"], "hauteur": v["height"], "images": int(v["nb_read_frames"]), "cadence": v["r_frame_rate"], "duree_image": round(float(v["duration"]), 3),
            "duree_son": round(float(a["duration"]), 3) if a else None, "frequence": int(a["sample_rate"]) if a else None}


def mots(texte):
    t = unicodedata.normalize("NFKD", texte.lower())
    t = "".join(c for c in t if not unicodedata.combining(c))
    return re.findall(r"[a-z0-9]+", t)


def frame(video, t, vers):
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", str(t), "-i", video, "-frames:v", "1", vers], check=True)


res = {"videos": [], "styles": []}
videos = sorted(f for f in os.listdir(VIDEOS) if f.endswith(".mp4"))
formats = {"01-paysage-parole": "vertical", "02-vertical-hesitations": "vertical", "03-carre-court": "carre", "04-sans-son": "paysage"}

# --- 1. Quatre vidéos, style classique.
for nom in videos:
    base = nom[:-4]
    src = os.path.join(VIDEOS, nom)
    out = os.path.join(SORTIE, base + "-classique.mp4")
    secondes, code, sortie, derniere, mem = mesurer("monter", src, "-o", out, "--style", "classique", "--format", formats[base])
    ligne = {"video": base, "format": formats[base], "secondes": secondes, "code": code, "memoire_mo": mem}
    entree = sonde(src)
    ligne["entree"] = entree
    if code == 0 and os.path.isfile(out):
        ligne["sortie"] = sonde(out)
        s = ligne["sortie"]
        ligne["image_son_ecart_ms"] = None if s["duree_son"] is None else round(abs(s["duree_image"] - s["duree_son"]) * 1000)
        if entree["duree_son"]:
            ligne["gain_duree_pct"] = round(100 * (1 - s["duree_image"] / entree["duree_image"]), 1)
        if entree["duree_son"]:
            # Les mots du résultat : on retranscrit la vidéo montée et on la compare au texte de la source.
            a = os.path.join(SORTIE, base + "-source.txt")
            b = os.path.join(SORTIE, base + "-montee.txt")
            lancer("sous-titres", src, "-o", a)
            lancer("sous-titres", out, "-o", b)
            ma, mb = mots(open(a).read()), mots(open(b).read())
            sm = difflib.SequenceMatcher(None, ma, mb, autojunk=False)
            communs = sum(t.size for t in sm.get_matching_blocks())
            ligne["mots_source"], ligne["mots_montee"] = len(ma), len(mb)
            ligne["mots_montee_trouves_dans_source_pct"] = round(100 * communs / max(1, len(mb)), 1)
    else:
        ligne["erreur"] = derniere or sortie
    res["videos"].append(ligne)
    print(json.dumps(ligne, ensure_ascii=False), flush=True)

# --- 2. Neuf styles sur la même vidéo.
src = os.path.join(VIDEOS, "01-paysage-parole.mp4")
cases = []
for sid in STYLES:
    out = os.path.join(SORTIE, f"style-{sid}.mp4")
    (secondes, code, sortie, derniere, mem) = mesurer("monter", src, "-o", out, "--style", sid, "--format", "vertical")
    ligne = {"style": sid, "secondes": secondes, "memoire_mo": mem, "code": code}
    if code == 0:
        ligne["sortie"] = sonde(out)
        png = os.path.join(SORTIE, f"style-{sid}.png")
        frame(out, 3.0, png)
        cases.append((sid, png))
    else:
        ligne["erreur"] = derniere
    res["styles"].append(ligne)
    print(json.dumps(ligne, ensure_ascii=False), flush=True)

# --- 3. Planche comparative 3 x 3.
from PIL import Image, ImageDraw, ImageFont
L, H, M = 360, 640, 14
planche = Image.new("RGB", (3 * L + 4 * M, 3 * (H + 30) + 4 * M), (18, 20, 28))
d = ImageDraw.Draw(planche)
police = ImageFont.truetype(os.path.join(os.path.dirname(CLI), "..", "..", "moteur", "polices", "Poppins-Bold.ttf"), 20)
for i, (sid, png) in enumerate(cases):
    x, y = M + (i % 3) * (L + M), M + (i // 3) * (H + 30 + M)
    im = Image.open(png).convert("RGB").resize((L, H))
    planche.paste(im, (x, y + 30))
    d.text((x, y + 2), sid, fill=(255, 225, 77), font=police)
planche.save(os.path.join(SORTIE, "planche-styles.png"))

# --- 4. Aperçu rapide : on mesure le temps d'un aperçu de 8 secondes.
secondes, code, sortie, derniere, mem = mesurer("apercu", src, "-o", os.path.join(SORTIE, "apercu.mp4"), "--style", "dynamique", "--secondes", "8")
res["apercu"] = {"secondes": secondes, "memoire_mo": mem, "code": code}
json.dump(res, open(os.path.join(SORTIE, "recette.json"), "w"), ensure_ascii=False, indent=2)
print("fini", flush=True)
