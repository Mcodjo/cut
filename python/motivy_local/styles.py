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

# Styles livrés avec Motivy — protégés contre la modification et la suppression
_SYSTEME = frozenset({"classique", "dynamique", "recit", "epure", "tutoriel", "podcast", "promo", "vlog", "cinematique"})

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
            sid = d.get("id", fichier.stem)
            apercu = STYLES_DIR / "aperçus" / f"{fichier.stem}.png"
            styles.append({
                "id": sid,
                "nom": d.get("nom", fichier.stem),
                "description": d.get("description", ""),
                "usage": d.get("usage", ""),
                "apercu": str(apercu) if apercu.exists() else None,
                "systeme": sid in _SYSTEME,
                "fichier": str(fichier),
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


def _slugifier(nom: str) -> str:
    """Transforme un nom lisible en identifiant valide (ASCII, sans espace)."""
    slug = re.sub(r"[^A-Za-z0-9]+", "_", nom.strip()).strip("_").lower()
    return slug[:32] or "style_perso"


def ecrire(data: dict[str, Any], *, forcer_id: str | None = None) -> dict[str, Any]:
    """Crée ou écrase un style personnalisé. Refuse de toucher aux styles système.

    data doit contenir au minimum « nom » et « description ». Les sections
    manquantes prennent les valeurs du style « classique » comme référence.
    """
    # Merge sur base « classique » pour les champs absents
    base_id = data.get("base_style_id") or "classique"
    try:
        base = lire(base_id) if base_id in _SYSTEME else {}
    except Exception:
        base = {}

    import copy
    merged = copy.deepcopy(base)
    for section in ("rythme", "cadrage", "sous_titres", "son", "image"):
        if section in data:
            merged.setdefault(section, {}).update(data[section])
    for top in ("nom", "description", "usage"):
        if top in data:
            merged[top] = data[top]

    # Génération / validation de l'identifiant
    if forcer_id:
        style_id = forcer_id
    else:
        style_id = data.get("id") or _slugifier(merged.get("nom", ""))
    if not _ID_RE.fullmatch(style_id):
        raise ValueError(f"Identifiant généré invalide : {style_id!r}")
    if style_id in _SYSTEME:
        raise PermissionError(f"Le style « {style_id} » est un style système et ne peut pas être modifié.")

    merged["id"] = style_id
    merged.pop("base_style_id", None)

    valider(merged)

    STYLES_DIR.mkdir(parents=True, exist_ok=True)
    chemin = (STYLES_DIR / f"{style_id}.json").resolve()
    if chemin.parent != STYLES_DIR.resolve():
        raise PermissionError("Chemin hors du répertoire des styles.")
    chemin.write_text(json.dumps(merged, ensure_ascii=False, indent=2), encoding="utf-8")

    # Aperçu (optionnel — Pillow peut être absent)
    try:
        import sys as _sys
        _generer = str(STYLES_DIR / "generer_apercus.py")
        import importlib.util as _ilu
        spec = _ilu.spec_from_file_location("_generer_apercus", _generer)
        mod = _ilu.module_from_spec(spec)  # type: ignore[arg-type]
        spec.loader.exec_module(mod)  # type: ignore[union-attr]
        sortie = STYLES_DIR / "aperçus" / f"{style_id}.png"
        mod.dessiner_apercu(merged, sortie)
    except Exception:
        pass

    return lire(style_id)


def supprimer(style_id: str) -> None:
    """Supprime un style personnalisé. Lève PermissionError sur les styles système."""
    if not isinstance(style_id, str) or not _ID_RE.fullmatch(style_id):
        raise ValueError(f"Identifiant invalide : {style_id!r}")
    if style_id in _SYSTEME:
        raise PermissionError(f"Le style « {style_id} » est un style système et ne peut pas être supprimé.")
    base = STYLES_DIR.resolve()
    chemin = (base / f"{style_id}.json").resolve()
    if chemin.parent != base:
        raise PermissionError("Chemin hors du répertoire des styles.")
    if not chemin.exists():
        raise FileNotFoundError(f"Style introuvable : {style_id!r}")
    chemin.unlink()
    apercu = base / "aperçus" / f"{style_id}.png"
    if apercu.exists():
        apercu.unlink()
