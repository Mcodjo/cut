"""API HTTP locale (FastAPI) pour l'application Desktop Motivy."""
from __future__ import annotations

from pathlib import Path
from typing import Any

from fastapi import Body, FastAPI, HTTPException, Query
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse, StreamingResponse
from pydantic import BaseModel, Field

from . import workspace

from . import version as _version
app = FastAPI(title="Motivy", version=_version.actuelle())

# Jeton secret : sans lui, n'importe quel site ouvert dans le navigateur pourrait piloter ce serveur
# et piloter le moteur. Écrit dans ~/.motivy/api_token, lu par l'app et le MCP.
import secrets as _secrets
from fastapi import Request
from fastapi.responses import JSONResponse

API_TOKEN = _secrets.token_urlsafe(32)
workspace.TOKEN_FILE.parent.mkdir(parents=True, exist_ok=True)
workspace.TOKEN_FILE.write_text(API_TOKEN, encoding="utf-8")


@app.middleware("http")
async def _verifie_jeton(request: Request, call_next):
    if request.url.path.startswith("/api/") and request.method != "OPTIONS":
        jeton = request.headers.get("x-motivy-token") or request.query_params.get("token")
        if not jeton or not _secrets.compare_digest(jeton, API_TOKEN):
            return JSONResponse({"detail": "Jeton Motivy manquant ou invalide."}, status_code=403)
    return await call_next(request)


app.add_middleware(
    CORSMiddleware,
    # l'interface Electron (file://, origine « null ») et localhost seulement ; le jeton reste obligatoire
    allow_origin_regex=r"^(null|file://.*|https?://(127\.0\.0\.1|localhost)(:\d+)?)$",
    allow_methods=["*"],
    allow_headers=["*"],
)


class CreateProjectPayload(BaseModel):
    name: str = Field(..., min_length=1, max_length=120)
    video_paths: list[str] = Field(default_factory=list)
    format: str = Field("9:16", pattern=r"^(9:16|16:9)$")
    script: str = ""
    palette: str = "orange"
    look: str = "cinema"
    slug: str | None = None
    plage: list[float] | None = None  # [début, fin] : une prise qui contient plusieurs vidéos
    style_mode: str = Field("motion", pattern=r"^(motion|motion_roger)$")  # un seul moteur (motion_roger : ancien nom)
    sfx_level: str = Field("sobre", pattern=r"^(sobre|equilibre|dynamique)$")
    photo_paths: list[str] | None = None
    voiceover_path: str | None = None
    music_path: str | None = None
    style_id: str | None = Field(None, pattern=r"^[A-Za-z0-9_-]{1,64}$")  # identifiant d'un style de montage


class DownloadSfxPayload(BaseModel):
    url: str
    filename: str
    attribution: str = ""


class GenerateSfxPayload(BaseModel):
    description: str
    filename: str = ""
    dur: float | None = None
    seed: int | None = None
    sound: str = ""


class UpdateProjectPayload(BaseModel):
    patch: dict[str, Any]


class RunStepsPayload(BaseModel):
    steps: list[str] | None = None
    redo: list[str] | None = None


class RenderVisualPayload(BaseModel):
    title: str = Field(..., min_length=1, max_length=160)
    subtitle: str = ""
    style_slug: str = "amber_studio"
    platform: str = "portrait_post"
    layout: str = "classic"
    cards: list[str] | None = None
    bubbles: list[str] | None = None
    accent_color: str | None = None
    avatar_path: str | None = None
    series: str | None = None
    series_number: int | None = None
    brand_name: str = ""
    brand_title: str = ""
    signature: str = ""
    qr: bool = False
    outline: str | None = "marker"


class RenderCarouselPayload(BaseModel):
    spec: dict[str, Any]
    prefix: str | None = None


class NotifyPayload(BaseModel):
    type: str
    payload: dict[str, Any] = Field(default_factory=dict)


class ProbePayload(BaseModel):
    path: str


@app.get("/health")
def health():
    return {"ok": True, "service": "motivy-desktop-engine"}


@app.get("/api/desktop/overview")
def api_overview():
    return workspace.get_overview()


class ConfigPayload(BaseModel):
    nom: str | None = Field(None, max_length=80)
    signature: str | None = Field(None, max_length=120)
    profil: str | None = Field(None, max_length=80)
    dossier_reception: str | None = Field(None, max_length=400)
    leger: bool | None = None


class SecretPayload(BaseModel):
    nom: str = Field(..., max_length=40)
    valeur: str = Field("", max_length=400)


class ProfilPayload(BaseModel):
    nom: str = Field(..., min_length=1, max_length=80)
    profil: dict = Field(default_factory=dict)
    guide: str = Field("", max_length=40000)


@app.get("/api/desktop/config")
def api_config():
    from . import config, profils
    c = config.lire()
    return {"config": c, "profils": [x["nom"] for x in profils.lister()], "secrets": config.secrets_presents(),
            "accueil_fait": bool(c.get("nom") and c.get("profil")), "avatar": str(config.DOSSIER / "avatar" / "photo.png")}


@app.post("/api/desktop/config")
def api_config_ecrire(payload: ConfigPayload):
    from . import config
    return {"config": config.ecrire(payload.model_dump(exclude_none=True))}


@app.post("/api/desktop/secret")
def api_secret(payload: SecretPayload):
    from . import config
    try:
        config.ranger_secret(payload.nom, payload.valeur)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return {"secrets": config.secrets_presents()}


@app.post("/api/desktop/profils")
def api_profil(payload: ProfilPayload):
    from . import profils
    try:
        r = profils.enregistrer(payload.nom, payload.profil, payload.guide)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return {"nom": r["nom"], "dossier": r["dossier"]}


def _etat_ia() -> dict:
    """Claude Code et Antigravity : installés ? Motivy y est-il branché (serveur MCP + skill) ?"""
    import json as _json
    import shutil as _shutil
    maison = Path.home()

    def mcp_dans(fichier: Path) -> bool:
        try:
            return "motivy" in (_json.loads(fichier.read_text(encoding="utf-8") or "{}").get("mcpServers") or {})
        except Exception:
            return False

    claude_installe = bool(_shutil.which("claude")) or (maison / ".claude").exists()
    gemini_installe = (maison / ".gemini").exists() or bool(_shutil.which("antigravity"))
    return {
        "claude": {"installe": claude_installe, "branche": mcp_dans(maison / ".claude.json"),
                   "skill": (maison / ".claude" / "skills" / "motivy-montage" / "SKILL.md").exists()},
        "antigravity": {"installe": gemini_installe, "branche": mcp_dans(maison / ".gemini" / "config" / "mcp_config.json"),
                        "skill": (maison / ".gemini" / "skills" / "motivy-montage" / "SKILL.md").exists()},
        "phrase": "Monte la vidéo que je viens d'envoyer avec Motivy. Voici mon script : ",
    }


@app.get("/api/desktop/ia")
def api_ia():
    return _etat_ia()


@app.post("/api/desktop/ia/brancher")
def api_ia_brancher():
    from . import brancher_ia
    return {"fait": brancher_ia.brancher(), **_etat_ia()}


@app.get("/api/desktop/progression")
def api_progression():
    """Premiers pas : profil fait, vidéo reçue, montage lancé."""
    from . import config
    c = config.lire()
    dossier = Path(c.get("dossier_reception") or "")
    videos = [f for f in dossier.glob("*") if f.suffix.lower() in {".mov", ".mp4", ".m4v", ".mkv", ".webm"}] if dossier.exists() else []
    projets = workspace.list_projects() if hasattr(workspace, "list_projects") else []
    return {"profil": bool(c.get("nom") and c.get("profil")), "video": bool(videos or projets), "montage": bool(projets)}


@app.get("/api/desktop/version")
def api_version(forcer: bool = False):
    from . import version
    return version.etat(forcer)


@app.post("/api/desktop/mettre-a-jour")
def api_mettre_a_jour():
    from . import version
    try:
        return version.lancer_mise_a_jour()
    except RuntimeError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc


@app.get("/api/desktop/diagnostics")
def api_diagnostics():
    return workspace.get_diagnostics()


@app.post("/api/desktop/probe")
def api_probe(body: ProbePayload):
    try:
        return workspace.probe_local_video(body.path)
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e
    except Exception as e:
        raise HTTPException(422, str(e)) from e


@app.post("/api/desktop/notify")
def api_notify(body: NotifyPayload):
    workspace.emit_event(body.type, body.payload, forward_http=False)
    return {"ok": True}


@app.get("/api/desktop/events")
def api_events(since: int = 0):
    def _stream():
        seq = since
        while True:
            events = workspace.wait_events(seq, timeout=15.0)
            if events:
                for ev in events:
                    seq = max(seq, ev["seq"])
                    yield f"data: {__import__('json').dumps(ev)}\n\n"
            else:
                yield ": keepalive\n\n"

    return StreamingResponse(_stream(), media_type="text/event-stream")


@app.get("/api/desktop/styles")
def api_list_styles():
    return {"styles": workspace.list_styles()}


@app.post("/api/desktop/styles")
def api_sauvegarder_style(payload: dict = Body(...)):
    try:
        return workspace.sauvegarder_style(payload)
    except PermissionError as e:
        raise HTTPException(403, str(e)) from e
    except ValueError as e:
        raise HTTPException(422, str(e)) from e
    except Exception as e:
        raise HTTPException(400, str(e)) from e


@app.delete("/api/desktop/styles/{style_id}")
def api_supprimer_style(style_id: str):
    try:
        workspace.supprimer_style(style_id)
        return {"ok": True}
    except PermissionError as e:
        raise HTTPException(403, str(e)) from e
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e
    except ValueError as e:
        raise HTTPException(422, str(e)) from e


@app.get("/api/desktop/styles/{style_id}")
def api_get_style(style_id: str):
    try:
        return workspace.get_style(style_id)
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e
    except ValueError as e:
        raise HTTPException(422, str(e)) from e


class ChangeStylePayload(BaseModel):
    style_id: str | None = Field(None, pattern=r"^[A-Za-z0-9_-]{1,64}$")


@app.post("/api/desktop/projects/{slug}/style")
def api_changer_style(slug: str, payload: ChangeStylePayload):
    try:
        return workspace.changer_style(slug, payload.style_id)
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e
    except ValueError as e:
        raise HTTPException(422, str(e)) from e
    except Exception as e:
        raise HTTPException(400, str(e)) from e


@app.get("/api/desktop/assets")
def api_assets():
    return workspace.list_assets()


@app.get("/api/desktop/history")
def api_history():
    return workspace.list_history()


@app.get("/api/desktop/projects")
def api_list_projects():
    return workspace.list_projects()


@app.post("/api/desktop/projects")
def api_create_project(payload: CreateProjectPayload):
    try:
        return workspace.create_video_project(
            name=payload.name,
            video_paths=payload.video_paths,
            fmt=payload.format,
            script=payload.script,
            palette=payload.palette,
            look=payload.look,
            slug=payload.slug,
            plage=payload.plage,
            style_mode=payload.style_mode,
            sfx_level=payload.sfx_level,
            photo_paths=payload.photo_paths,
            voiceover_path=payload.voiceover_path,
            music_path=payload.music_path,
            style_id=payload.style_id,
        )
    except Exception as e:
        raise HTTPException(400, str(e)) from e


@app.get("/api/desktop/sfx")
def api_list_or_search_sfx(q: str = ""):
    if q.strip():
        return workspace.search_openverse_sfx(q)
    return {"local": workspace.list_local_sfx(), "openverse": []}


@app.post("/api/desktop/sfx/download")
def api_download_sfx(payload: DownloadSfxPayload):
    try:
        return workspace.download_openverse_sfx(payload.url, payload.filename, payload.attribution)
    except Exception as e:
        raise HTTPException(422, str(e)) from e


@app.post("/api/desktop/sfx/generate")
def api_generate_sfx(payload: GenerateSfxPayload):
    try:
        return workspace.generate_earshot_sfx(
            description=payload.description,
            filename=payload.filename,
            dur=payload.dur,
            seed=payload.seed,
            sound=payload.sound,
        )
    except Exception as e:
        raise HTTPException(422, str(e)) from e


@app.get("/api/desktop/audio/measure")
def api_measure_audio(path: str = Query(...)):
    try:
        return workspace.inspect_audio_earshot(path)
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e
    except Exception as e:
        raise HTTPException(422, str(e)) from e


@app.get("/api/desktop/projects/{slug}")
def api_get_project(slug: str):
    try:
        return workspace.get_project(slug)
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e
    except ValueError as e:
        raise HTTPException(400, str(e)) from e


@app.patch("/api/desktop/projects/{slug}")
def api_update_project(slug: str, payload: UpdateProjectPayload):
    try:
        return workspace.update_video_config(slug, payload.patch)
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e
    except Exception as e:
        raise HTTPException(400, str(e)) from e


@app.get("/api/desktop/projects/{slug}/transcript")
def api_get_transcript(slug: str):
    try:
        return workspace.get_transcript(slug)
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e


@app.post("/api/desktop/projects/{slug}/run")
def api_run_steps(slug: str, payload: RunStepsPayload):
    try:
        return workspace.start_video_job(slug, payload.steps, payload.redo)
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e
    except Exception as e:
        raise HTTPException(400, str(e)) from e


@app.post("/api/desktop/projects/{slug}/contact-sheet")
def api_contact_sheet(slug: str):
    try:
        return workspace.render_contact_sheet(slug)
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e
    except Exception as e:
        raise HTTPException(422, str(e)) from e


@app.delete("/api/desktop/projects/{slug}")
def api_delete_project(slug: str):
    try:
        return workspace.delete_project(slug)
    except FileNotFoundError as e:
        raise HTTPException(404, str(e)) from e
    except Exception as e:
        raise HTTPException(400, str(e)) from e


@app.get("/api/desktop/jobs")
def api_list_jobs(slug: str | None = None):
    return workspace.list_jobs(slug)


@app.get("/api/desktop/jobs/{job_id}")
def api_get_job(job_id: str):
    try:
        return workspace.get_job(job_id)
    except KeyError as e:
        raise HTTPException(404, str(e)) from e


@app.post("/api/desktop/visuals")
def api_render_visual(payload: RenderVisualPayload):
    try:
        return workspace.render_visual(**payload.model_dump())
    except Exception as e:
        raise HTTPException(422, str(e)) from e


@app.post("/api/desktop/carousels")
def api_render_carousel(payload: RenderCarouselPayload):
    try:
        return workspace.render_carousel(payload.spec, payload.prefix)
    except Exception as e:
        raise HTTPException(422, str(e)) from e


@app.get("/api/desktop/radar")
def api_radar(limit: int = Query(12, ge=1, le=30)):
    try:
        return workspace.get_radar_alerts(limit)
    except Exception as e:
        raise HTTPException(502, str(e)) from e


@app.post("/api/desktop/recepteur")
def api_start_recepteur():
    try:
        return workspace.start_recepteur()
    except Exception as e:
        raise HTTPException(500, str(e)) from e


@app.delete("/api/desktop/recepteur")
def api_stop_recepteur():
    return workspace.stop_recepteur()


@app.get("/api/desktop/file")
def api_file(path: str):
    target = Path(path)
    if not target.exists() or not target.is_file():
        raise HTTPException(404, "Fichier introuvable")
    if not workspace.is_allowed_workspace_file(target):
        raise HTTPException(403, "Chemin hors du workspace Motivy")
    return FileResponse(target)
