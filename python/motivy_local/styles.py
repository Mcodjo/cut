"""Bibliothèque de styles de montage.

Un style est un fichier JSON dans publisher/videos/styles/.
Il décrit une recette complète appliquée par le moteur lors de la création d'un projet.
Le profil créateur s'applique par-dessus (couleurs, logo, règles).
"""
from __future__ import annotations

import json
from pathlib import Path
from typing import Any

import re

ROOT_DIR = Path(__file__).resolve().parent.parent.parent
STYLES_DIR = ROOT_DIR / "publisher" / "videos" / "styles"

_ID_RE = re.compile(r"^[A-Za-z0-9_-]{1,64}$")

# Contraintes de validation : (min, max) pour les nombres, ensemble pour les chaînes
_PLACEMENTS = {"cou", "cote", "deux_cotes"}
_SFX_LEVELS = {"sobre", "equilibre", "dynamique"}
_ETALONNAGES = {"doux", "marque", "nb", "aucun"}
_ANIMATIONS_ST = {"mot_par_mot", "ligne", "aucune"}


def valider(d: dict[str, Any]) -> None:
    """Valide un style. Lève ValueError avec un message lisible si invalide."""
    erreurs = []

    def _req(chemin: str, valeur: Any) -> bool:
        if valeur is None:
            erreurs.append(f"Champ obligatoire manquant : {chemin}")
            return False
        return True

    def _intervalle(chemin: str, valeur: Any, mini: float, maxi: float) -> None:
        if not isinstance(valeur, (int, float)):
            erreurs.append(f"{chemin} doit être un nombre (reçu : {valeur!r})")
        elif not (mini <= valeur <= maxi):
            erreurs.append(f"{chemin} doit être entre {mini} et {maxi} (reçu : {valeur})")

    def _choix(chemin: str, valeur: Any, ensemble: set) -> None:
        if valeur not in ensemble:
            erreurs.append(f"{chemin} doit être l'une des valeurs {sorted(ensemble)} (reçu : {valeur!r})")

    # Identité
    if not _req("id", d.get("id")):
        pass
    elif not isinstance(d["id"], str) or not d["id"].replace("-", "").replace("_", "").isalnum():
        erreurs.append("id doit être alphanumérique (tirets et underscores autorisés)")

    if not _req("nom", d.get("nom")):
        pass
    elif not (1 <= len(str(d["nom"])) <= 60):
        erreurs.append("nom doit faire entre 1 et 60 caractères")

    if not _req("description", d.get("description")):
        pass
    elif not (1 <= len(str(d["description"])) <= 300):
        erreurs.append("description doit faire entre 1 et 300 caractères")

    # Rythme
    r = d.get("rythme") or {}
    seuil = r.get("seuil_db", "auto")
    if seuil != "auto":
        _intervalle("rythme.seuil_db", seuil, -70, -10)
    _intervalle("rythme.pause_min", r.get("pause_min", 0.2), 0.05, 3.0)
    garde = r.get("garde", [0.12, 0.24])
    if not (isinstance(garde, list) and len(garde) == 2):
        erreurs.append("rythme.garde doit être une liste de 2 nombres [avant, après]")
    else:
        _intervalle("rythme.garde[0]", garde[0], 0.0, 1.0)
        _intervalle("rythme.garde[1]", garde[1], 0.0, 1.0)
    _intervalle("rythme.vitesse", r.get("vitesse", 1.0), 0.5, 2.0)
    if not isinstance(r.get("couper_euh", True), bool):
        erreurs.append("rythme.couper_euh doit être true ou false")

    # Cadrage
    c = d.get("cadrage") or {}
    zoom = c.get("zoom", [1.0, 1.26])
    if not (isinstance(zoom, list) and len(zoom) == 2):
        erreurs.append("cadrage.zoom doit être une liste [min, max]")
    else:
        _intervalle("cadrage.zoom[0]", zoom[0], 1.0, 1.5)
        _intervalle("cadrage.zoom[1]", zoom[1], 1.0, 2.0)
        if isinstance(zoom[0], (int, float)) and isinstance(zoom[1], (int, float)) and zoom[0] > zoom[1]:
            erreurs.append("cadrage.zoom[0] (min) doit être <= zoom[1] (max)")
    flou = c.get("flou_fond", "auto")
    if flou != "auto" and not isinstance(flou, (int, float)):
        erreurs.append("cadrage.flou_fond doit être 'auto' ou un nombre")

    # Sous-titres
    st = d.get("sous_titres") or {}
    _choix("sous_titres.placement", st.get("placement", "cou"), _PLACEMENTS)
    _intervalle("sous_titres.mots_par_ligne", st.get("mots_par_ligne", 6), 1, 12)
    _choix("sous_titres.animation", st.get("animation", "mot_par_mot"), _ANIMATIONS_ST)

    # Son
    s = d.get("son") or {}
    _choix("son.sfx_level", s.get("sfx_level", "sobre"), _SFX_LEVELS)
    if not isinstance(s.get("bruit_fond", True), bool):
        erreurs.append("son.bruit_fond doit être true ou false")
    if not isinstance(s.get("musique", False), bool):
        erreurs.append("son.musique doit être true ou false")

    # Image
    img = d.get("image") or {}
    _choix("image.etalonnage", img.get("etalonnage", "doux"), _ETALONNAGES)

    if erreurs:
        raise ValueError("Style invalide :\n" + "\n".join(f"  - {e}" for e in erreurs))


def _lire_fichier(chemin: Path) -> dict[str, Any]:
    d = json.loads(chemin.read_text(encoding="utf-8"))
    valider(d)
    return d


def lister() -> list[dict[str, Any]]:
    """Retourne la liste des styles disponibles (sans validation lourde, champs identité seulement)."""
    styles = []
    if not STYLES_DIR.exists():
        return styles
    for fichier in sorted(STYLES_DIR.glob("*.json")):
        try:
            d = json.loads(fichier.read_text(encoding="utf-8"))
            apercu = STYLES_DIR / "aperçus" / f"{fichier.stem}.png"
            styles.append({
                "id": d.get("id", fichier.stem),
                "nom": d.get("nom", fichier.stem),
                "description": d.get("description", ""),
                "usage": d.get("usage", ""),
                "apercu": str(apercu) if apercu.exists() else None,
            })
        except Exception:
            pass
    return styles


def lire(style_id: str) -> dict[str, Any]:
    """Charge et valide un style par son identifiant. Lève ValueError si invalide, FileNotFoundError si absent."""
    if not isinstance(style_id, str) or not _ID_RE.fullmatch(style_id):
        raise ValueError(f"Identifiant de style invalide : {style_id!r} (alphanumérique, tirets, underscores, 1-64 car.)")
    base = STYLES_DIR.resolve()
    fichier = (base / f"{style_id}.json").resolve()
    if fichier.parent != base or not fichier.is_file():
        raise FileNotFoundError(f"Style introuvable : {style_id!r}")
    return _lire_fichier(fichier)


def appliquer_sur_projet(projet: dict, style_id: str) -> dict:
    """Fusionne les paramètres du style dans le projet moteur. Retourne le projet modifié."""
    s = lire(style_id)
    r = s.get("rythme", {})
    c = s.get("cadrage", {})
    st = s.get("sous_titres", {})
    son = s.get("son", {})

    face = projet.setdefault("face", {})

    if "seuil_db" in r:
        face["seuil_db"] = r["seuil_db"]
    if "pause_min" in r:
        face["pause_min"] = r["pause_min"]
    if "garde" in r:
        face["garde"] = r["garde"]
    if "vitesse" in r:
        face["vitesse"] = r["vitesse"]
    if "zoom" in c:
        face["zoom"] = c["zoom"]
    if "flou_fond" in c:
        face["flou_fond"] = c["flou_fond"]

    if "placement" in st:
        projet["sous_titres"] = st["placement"]
    if "mots_par_ligne" in st:
        projet["mots_par_ligne"] = st["mots_par_ligne"]

    if "sfx_level" in son:
        projet["sfx_level"] = son["sfx_level"]

    # Paramètres lus par le moteur depuis la config face (tuto_vertical + face_edit)
    img = s.get("image", {})
    if "etalonnage" in img:
        face["etalonnage"] = img["etalonnage"]
    if "couper_euh" in r:
        face["couper_euh"] = r["couper_euh"]

    projet["style_id"] = style_id
    return projet
