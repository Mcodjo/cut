"""Mode « Motion » : branche l'app Desktop / le MCP sur le moteur validé de publisher/videos
(tuto_vertical.py + reprises.py + controle_regles.py + verif_livrable.py + miniature_pro.py).

Un projet de ce mode a deux fichiers :
  vidéos/<slug>/projet.json                 : fiche de l'app (style_mode = motion, pointeur vers le projet moteur)
  publisher/videos/projets/<slug>.json      : projet du moteur (coupes, évènements, script…), copie du modèle validé
Le travail et les rendus restent dans vidéos/<slug>/ (work/, rendus/) pour que l'app puisse les afficher."""
from __future__ import annotations

import copy
import json
import subprocess
import sys
from pathlib import Path

from . import config as _cfg
from typing import Any

ROOT_DIR = Path(__file__).resolve().parent.parent.parent
MOTEUR = ROOT_DIR / "publisher" / "videos"
PROJETS = MOTEUR / "projets"
MODELE = PROJETS / "_modele.json"  # projet vierge, copié à chaque nouveau projet
MODE = "motion"
ETAPES = ["analyse", "rendu", "verification", "miniature"]
# clés qu'un agent (MCP) ou l'app peut modifier dans le projet moteur
CLES = {"script", "parties", "medias", "corrections"}
CLES_FACE = {"supprimer", "miroir", "visage", "corrections", "zoom", "seuil_db", "pause_min", "garde", "vitesse", "flou_fond"}


def chemin_moteur(slug: str) -> Path:
    return PROJETS / f"{slug}.json"


def creer(pdir: Path, slug: str, titre: str, videos: list[Path], script: str,
          plage: list[float] | None = None, profil: str = "",
          style_id: str | None = None) -> dict[str, Any]:
    """plage = [début, fin] en secondes : une prise qui contient plusieurs vidéos (une par projet)."""
    if not videos:
        raise ValueError("Le mode Motion demande une vidéo face caméra.")
    src = videos[0]
    duree = float(subprocess.run(['ffprobe', '-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', str(src)],
                                 capture_output=True, text=True).stdout or 0)
    m = json.loads(MODELE.read_text(encoding="utf-8"))
    c = copy.deepcopy(m)
    c["face"]["source"] = str(src).replace("\\", "/")
    c["face"]["supprimer"] = []
    c["face"]["seuil_db"] = "auto"      # adapté au niveau de chaque rush
    c["face"]["vitesse"] = 1.0          # débit naturel (1.05 donnait une impression de précipitation)
    c["face"]["garde"] = [0.12, 0.24]   # marge autour des mots : on ne rogne pas les fins de mots
    c["face"]["flou_fond"] = "auto"
    c["profil"] = profil or _cfg.valeur("profil")  # style du créateur (profils/<nom>) : couleurs, sous-titres, règles
    c["face"]["corrections"] = {}
    c["face"]["visage"] = [540, 800]  # centre par défaut : l'agent le règle sur une image du rush
    c["travail"] = str(pdir / "work").replace("\\", "/")
    c["sortie"] = str(pdir / "rendus" / f"{slug}.mp4").replace("\\", "/")
    c["script"] = script
    c["medias"] = {}
    for p in c["parties"]:
        p["evenements"] = []
        if "face" in p:
            p["face"] = [float(plage[0]), float(plage[1])] if plage else [0.0, round(duree, 2)]
        if p.get("fin"):
            p["mots"] = ["À vous", "la", "parole."]
            p["acc"] = 2
    if style_id:
        from . import styles as _styles
        _styles.appliquer_sur_projet(c, style_id)
    chemin_moteur(slug).write_text(json.dumps(c, ensure_ascii=False, indent=2), encoding="utf-8")
    fiche = {"name": slug, "title": titre, "style_mode": MODE, "format": "9:16", "profil": profil or _cfg.valeur("profil"),
             "takes": [{"id": str(i + 1), "file": str(v)} for i, v in enumerate(videos)],
             "script": script, "projet_moteur": str(chemin_moteur(slug)),
             "style_id": style_id or ""}
    (pdir / "projet.json").write_text(json.dumps(fiche, ensure_ascii=False, indent=2), encoding="utf-8")
    return fiche


def lire(slug: str) -> dict[str, Any]:
    return json.loads(chemin_moteur(slug).read_text(encoding="utf-8"))


def modifier(slug: str, patch: dict[str, Any]) -> dict[str, Any]:
    """Applique un patch au projet moteur : script, parties (évènements), medias, et face.{supprimer, miroir…}."""
    c = lire(slug)
    for k, v in patch.items():
        if v is None:
            continue
        if k in CLES and k != "corrections":
            c[k] = v
        elif k == "face" and isinstance(v, dict):
            for fk, fv in v.items():
                if fk in CLES_FACE:
                    c["face"][fk] = fv
        elif k in CLES_FACE:
            c["face"][k] = v
    chemin_moteur(slug).write_text(json.dumps(c, ensure_ascii=False, indent=2), encoding="utf-8")
    return c


def statut(pdir: Path, fiche: dict[str, Any]) -> dict[str, Any]:
    slug = pdir.name
    try:
        c = lire(slug)
    except FileNotFoundError:
        c = {}
    work = pdir / "work"
    sortie = Path(c.get("sortie", pdir / "rendus" / f"{slug}.mp4"))
    verif = sortie.with_name(f"VERIF_{sortie.stem}.md")
    verdict = None
    if verif.exists():
        txt = verif.read_text(encoding="utf-8")
        verdict = txt.rsplit("## Verdict", 1)[-1].strip() if "## Verdict" in txt else None
    planche = sortie.with_name(f"planche_{sortie.stem}.jpg")
    mini = pdir / "rendus" / "miniature.png"
    return {
        "steps": {
            "analyse": (work / "phrases.json").exists() and (work / "transcript.json").exists() and (work / "reprises.txt").exists(),
            "rendu": sortie.exists(),
            "verification": verif.exists(),
            "miniature": mini.exists(),
        },
        "final_mp4": str(sortie) if sortie.exists() else None,
        "contact_sheet": str(planche) if planche.exists() else None,
        "controle": {"verdict": verdict} if verdict else None,
        "plan": {"evenements": sum(len(p.get("evenements", [])) for p in c.get("parties", [])),
                 "coupes": len(c.get("face", {}).get("supprimer", []))} if c else None,
        "projet_moteur": str(chemin_moteur(slug)),
    }


def transcription(pdir: Path) -> dict[str, Any]:
    work = pdir / "work"
    lire_json = lambda f: json.loads(f.read_text(encoding="utf-8")) if f.exists() else None
    rep = work / "reprises.txt"
    return {"phrases": lire_json(work / "phrases.json"),
            "mots": (lire_json(work / "transcript.json") or {}).get("words"),
            "reprises": rep.read_text(encoding="utf-8") if rep.exists() else None}


def commandes(pdir: Path, etapes: list[str]) -> list[tuple[str, list[str] | None]]:
    """Commandes du moteur, dans l'ordre. (étiquette, commande) ; commande None = étape faite en Python ici."""
    slug = pdir.name
    projet = str(chemin_moteur(slug))
    c = lire(slug)
    work = Path(c["travail"])
    work.mkdir(parents=True, exist_ok=True)
    py = [sys.executable, "-X", "utf8"]
    out: list[tuple[str, list[str] | None]] = []
    etapes = [e for e in (etapes or ETAPES) if e in ETAPES]
    # même rush déjà analysé par un autre projet (prise à plusieurs vidéos) : on réutilise sa transcription
    if "analyse" in etapes and not (work / "transcript.json").exists():
        import shutil
        for autre in PROJETS.glob("*.json"):
            if autre == chemin_moteur(slug):
                continue
            try:
                a = json.loads(autre.read_text(encoding="utf-8"))
            except Exception:
                continue
            aw = Path(a.get("travail", ""))
            if a.get("face", {}).get("source") == c["face"]["source"] and all(
                    (aw / f).exists() for f in ("voix.wav", "silences.json", "phrases.json", "transcript.json")):
                for f in ("voix.wav", "silences.json", "phrases.json", "transcript.json"):
                    shutil.copy(aw / f, work / f)
                break
    if "analyse" in etapes and (work / "transcript.json").exists() and (work / "phrases.json").exists():
        out += [("analyse : silences (seuil automatique)", py + [str(MOTEUR / "phrases.py"), projet, "auto", "0.2",
                                                                 "--silences-seulement"]),
                ("analyse : reprises (transcription réutilisée)", py + [str(MOTEUR / "reprises.py"), projet])]
        etapes = [e for e in etapes if e != "analyse"]
    if "analyse" in etapes:
        out += [("analyse : voix", ["ffmpeg", "-v", "error", "-y", "-i", c["face"]["source"], "-vn", "-ac", "2", "-ar", "48000",
                                     str(work / "voix.wav")]),
                ("analyse : phrases", py + [str(MOTEUR / "phrases.py"), projet, "auto", "0.2"]),
                ("analyse : transcription mot à mot", py + ["-c", (
                    "import json,sys;from pathlib import Path;sys.path.insert(0,r'%s');import face_edit as fe;"
                    "c=json.load(open(r'%s',encoding='utf-8'));fe.transcribe(dict(c['face'],travail=c['travail']),Path(c['travail']));print('ok')"
                    % (MOTEUR, projet))]),
                ("analyse : reprises", py + [str(MOTEUR / "reprises.py"), projet])]
    if "rendu" in etapes:
        out += [("rendu : contrôle des règles", py + [str(MOTEUR / "controle_regles.py"), projet]),
                ("rendu : montage", py + [str(MOTEUR / "tuto_vertical.py"), projet])]
    if "verification" in etapes:
        out += [("vérification", py + [str(MOTEUR / "verif_livrable.py"), projet, c["sortie"]])]
    if "miniature" in etapes and (pdir / "miniature_pro.json").exists():
        out += [("miniature", py + [str(MOTEUR / "miniature_pro.py"), str(pdir / "miniature_pro.json")])]
    return out
