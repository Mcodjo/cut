"""Tests pour motivy_mcp et motivy_local (FastAPI + workspace)."""
from __future__ import annotations

import os
import tempfile as _tf
os.environ.setdefault("MOTIVY_TOKEN_FILE", os.path.join(_tf.gettempdir(), "motivy_test_token"))  # ne pas écraser le jeton réel

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from fastapi.testclient import TestClient

PYTHON_DIR = Path(__file__).resolve().parent.parent
if str(PYTHON_DIR) not in sys.path:
    sys.path.insert(0, str(PYTHON_DIR))

import motivy_mcp
from motivy_local import server, workspace


class MotivyLocalTests(unittest.TestCase):
    def test_mcp_initialize_and_list_tools(self):
        init_resp = motivy_mcp.handle_message({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion": "2024-11-05"},
        })
        self.assertEqual(init_resp["result"]["serverInfo"]["name"], "motivy-mcp")

        list_resp = motivy_mcp.handle_message({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        names = [t["name"] for t in list_resp["result"]["tools"]]
        self.assertIn("motivy_create_video_project", names)
        self.assertIn("motivy_render_visual", names)
        self.assertIn("motivy_render_carousel", names)
        self.assertIn("motivy_get_radar_alerts", names)
        self.assertIn("motivy_render_contact_sheet", names)
        self.assertIn("motivy_get_rules", names)
        self.assertIn("motivy_search_sfx", names)
        self.assertIn("motivy_download_sfx", names)
        self.assertIn("motivy_generate_sfx", names)
        self.assertIn("motivy_inspect_audio", names)

    def test_rules_and_local_sfx_list(self):
        rules = workspace.get_rules("roger")
        self.assertEqual(rules["profil"]["sous_titres"]["style"], "cou")
        self.assertIn("Guide de montage", rules["guide_profil"])
        self.assertTrue(rules["video_rules"])
        sfx = workspace.list_local_sfx()
        self.assertGreater(len(sfx), 0)

    def test_earshot_generate_and_measure_sfx(self):
        with tempfile.TemporaryDirectory() as tmp:
            orig_sfx = workspace.SFX_BUNDLED_DIR
            try:
                workspace.SFX_BUNDLED_DIR = Path(tmp)
                gen = workspace.generate_earshot_sfx("soft wooden desk tap", filename="test-tap.wav")
                self.assertEqual(gen["name"], "test-tap.wav")
                self.assertTrue(Path(gen["path"]).exists())
                listed = workspace.list_local_sfx()
                self.assertEqual([x["name"] for x in listed], ["test-tap.wav"])
                measured = workspace.inspect_audio_earshot(gen["path"])
                self.assertIn("measurements", measured)
            finally:
                workspace.SFX_BUNDLED_DIR = orig_sfx

    def test_motion_branche_le_moteur_valide(self):
        import subprocess
        from motivy_local import motion
        with tempfile.TemporaryDirectory() as tmp:
            orig_videos, orig_projets = workspace.VIDEOS_DIR, motion.PROJETS
            try:
                tmp_path = Path(tmp)
                workspace.VIDEOS_DIR = tmp_path / "videos"
                motion.PROJETS = tmp_path / "projets"
                motion.PROJETS.mkdir()
                rush = tmp_path / "rush.mp4"
                subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "color=c=black:s=108x192:d=2",
                                "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo", "-t", "2", str(rush)], check=True)
                proj = workspace.create_video_project(name="Test motion", video_paths=[str(rush)],
                                                      style_mode="motion", script="Bonjour.")
                self.assertEqual(proj["style_mode"], "motion")
                self.assertFalse(any(proj["steps"].values()))
                cfg = proj["config"]
                self.assertIn("profil", cfg)  # couleurs et sous-titres viennent du profil au rendu
                self.assertNotIn("palette", cfg)
                self.assertEqual(cfg["parties"][0]["face"][1], 2.0)
                # les coupes et les évènements passent par update_video_config
                workspace.update_video_config(proj["slug"], {"face": {"supprimer": [[0.1, 0.4]], "source": "x"},
                                                             "parties": cfg["parties"]})
                cfg2 = workspace.get_project(proj["slug"])["config"]
                self.assertEqual(cfg2["face"]["supprimer"], [[0.1, 0.4]])
                self.assertEqual(cfg2["face"]["source"], str(rush).replace("\\", "/"))  # clé non autorisée ignorée
                # les étapes lancent bien le moteur validé
                cmds = motion.commandes(workspace._project_dir(proj["slug"]), ["analyse", "rendu", "verification"])
                textes = " ".join(" ".join(c) for _, c in cmds)
                for outil in ("phrases.py", "reprises.py", "controle_regles.py", "tuto_vertical.py", "verif_livrable.py"):
                    self.assertIn(outil, textes)
            finally:
                workspace.VIDEOS_DIR, motion.PROJETS = orig_videos, orig_projets

    def test_un_seul_moteur(self):
        with self.assertRaises(ValueError):
            workspace.create_video_project(name="x", video_paths=[], style_mode="vlog")
    def test_mcp_returns_image_preview_on_visual_render(self):
        with tempfile.TemporaryDirectory() as tmp:
            orig_outputs = workspace.OUTPUTS_DIR
            orig_history = workspace.HISTORY_FILE
            import graphic_engine as ge
            orig_ge_outputs = ge.OUTPUTS_DIR
            try:
                tmp_path = Path(tmp)
                workspace.OUTPUTS_DIR = tmp_path
                workspace.HISTORY_FILE = tmp_path / "history.json"
                ge.OUTPUTS_DIR = tmp_path

                resp = motivy_mcp.handle_message({
                    "jsonrpc": "2.0",
                    "id": 3,
                    "method": "tools/call",
                    "params": {
                        "name": "motivy_render_visual",
                        "arguments": {"title": "Vision MCP", "platform": "square_post", "style_slug": "amber_studio"},
                    },
                })
                content = resp["result"]["content"]
                self.assertEqual(content[0]["type"], "text")
                self.assertEqual(content[1]["type"], "image")
                self.assertEqual(content[1]["mimeType"], "image/jpeg")
            finally:
                workspace.OUTPUTS_DIR = orig_outputs
                workspace.HISTORY_FILE = orig_history
                ge.OUTPUTS_DIR = orig_ge_outputs

    def test_mcp_stdio_roundtrip_list_assets(self):
        reqs = "\n".join([
            json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
            json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json.dumps({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "motivy_list_assets", "arguments": {}}}),
        ]) + "\n"
        proc = subprocess.run(
            [sys.executable, "-u", str(PYTHON_DIR / "motivy_mcp.py")],
            input=reqs, capture_output=True, text=True, encoding="utf-8", check=True,
        )
        lines = [json.loads(l) for l in proc.stdout.strip().splitlines() if l.strip()]
        self.assertEqual(len(lines), 2)
        payload = json.loads(lines[1]["result"]["content"][0]["text"])
        self.assertIn("portrait_post", payload["graphic_platforms"])
        self.assertIn("orange", payload["video_palettes"])

    def test_fastapi_endpoints_and_visual_render(self):
        anonyme = TestClient(server.app)
        self.assertEqual(anonyme.get("/health").json()["ok"], True)
        # sans jeton : refusé (un site web ne doit pas pouvoir piloter le moteur local)
        self.assertEqual(anonyme.get("/api/desktop/overview").status_code, 403)
        self.assertEqual(anonyme.post("/api/desktop/notify", json={"type": "ping"}).status_code, 403)
        client = TestClient(server.app, headers={"X-Motivy-Token": server.API_TOKEN})
        self.assertEqual(client.post("/api/desktop/notify", json={"type": "ping"}).json()["ok"], True)
        self.assertIn("counts", client.get("/api/desktop/overview").json())
        self.assertIn("mcp_config_snippet", client.get("/api/desktop/diagnostics").json())

        assets = client.get("/api/desktop/assets").json()
        self.assertIn("amber_studio", assets["graphic_styles"])

        with tempfile.TemporaryDirectory() as tmp:
            orig_outputs = workspace.OUTPUTS_DIR
            orig_history = workspace.HISTORY_FILE
            import graphic_engine as ge
            orig_ge_outputs = ge.OUTPUTS_DIR
            try:
                tmp_path = Path(tmp)
                workspace.OUTPUTS_DIR = tmp_path
                workspace.HISTORY_FILE = tmp_path / "history.json"
                ge.OUTPUTS_DIR = tmp_path

                res = client.post("/api/desktop/visuals", json={
                    "title": "Test **Desktop**",
                    "subtitle": "Aperçu généré",
                    "style_slug": "amber_studio",
                    "platform": "square_post",
                    "layout": "classic",
                })
                self.assertEqual(res.status_code, 200)
                data = res.json()
                self.assertTrue(Path(data["file_path"]).exists())
            finally:
                workspace.OUTPUTS_DIR = orig_outputs
                workspace.HISTORY_FILE = orig_history
                ge.OUTPUTS_DIR = orig_ge_outputs


class StylesMontageTests(unittest.TestCase):
    def test_lister_retourne_les_9_styles(self):
        from motivy_local import styles
        liste = styles.lister()
        ids = [s["id"] for s in liste]
        for attendu in ("classique", "dynamique", "recit", "epure", "tutoriel", "podcast", "promo", "vlog", "cinematique"):
            self.assertIn(attendu, ids, f"Style manquant : {attendu}")

    def test_lire_style_valide(self):
        from motivy_local import styles
        s = styles.lire("classique")
        self.assertEqual(s["id"], "classique")
        self.assertIn("rythme", s)
        self.assertIn("cadrage", s)
        self.assertIn("sous_titres", s)
        self.assertIn("son", s)
        self.assertIn("image", s)

    def test_style_invalide_refuse_avec_message_clair(self):
        from motivy_local import styles
        cas_invalides = [
            ({}, "Champ obligatoire manquant"),
            ({"id": "x", "nom": "X", "description": "d", "cadrage": {"zoom": [1.5, 1.0]}}, "zoom[0]"),
            ({"id": "x", "nom": "X", "description": "d", "rythme": {"pause_min": 99}}, "pause_min"),
            ({"id": "x", "nom": "X", "description": "d", "sous_titres": {"placement": "milieu"}}, "placement"),
            ({"id": "x", "nom": "X", "description": "d", "son": {"sfx_level": "maximal"}}, "sfx_level"),
            ({"id": "x", "nom": "X", "description": "d", "image": {"etalonnage": "sepia"}}, "etalonnage"),
        ]
        for d, fragment in cas_invalides:
            with self.assertRaises(ValueError) as ctx:
                styles.valider(d)
            self.assertIn(fragment, str(ctx.exception), f"Message attendu contenant '{fragment}' pour {d}")

    def test_style_introuvable_leve_filenotfounderror(self):
        from motivy_local import styles
        with self.assertRaises(FileNotFoundError):
            styles.lire("inexistant")

    def test_traversee_de_chemin_refusee(self):
        from motivy_local import styles
        for id_malveillant in ("../profils/roger/profil", "../../secrets", "a/b", "x" * 65, ""):
            with self.assertRaises((ValueError, FileNotFoundError)):
                styles.lire(id_malveillant)

    def test_appliquer_style_sur_projet_injecte_les_parametres(self):
        from motivy_local import styles
        projet = {"face": {"seuil_db": "auto", "garde": [0.12, 0.24], "vitesse": 1.0}}
        styles.appliquer_sur_projet(projet, "dynamique")
        self.assertEqual(projet["style_id"], "dynamique")
        self.assertEqual(projet["face"]["garde"], [0.06, 0.14])
        self.assertEqual(projet["face"]["pause_min"], 0.12)
        self.assertEqual(projet["sfx_level"], "dynamique")

    def test_api_liste_styles(self):
        client = TestClient(server.app, headers={"X-Motivy-Token": server.API_TOKEN})
        res = client.get("/api/desktop/styles")
        self.assertEqual(res.status_code, 200)
        ids = [s["id"] for s in res.json()["styles"]]
        self.assertIn("classique", ids)
        self.assertIn("dynamique", ids)

    def test_api_get_style_connu(self):
        client = TestClient(server.app, headers={"X-Motivy-Token": server.API_TOKEN})
        res = client.get("/api/desktop/styles/epure")
        self.assertEqual(res.status_code, 200)
        self.assertEqual(res.json()["id"], "epure")

    def test_api_get_style_inconnu_retourne_404(self):
        client = TestClient(server.app, headers={"X-Motivy-Token": server.API_TOKEN})
        res = client.get("/api/desktop/styles/inexistant")
        self.assertEqual(res.status_code, 404)

    def test_tous_les_styles_ont_une_image_apercu(self):
        from motivy_local import styles
        from pathlib import Path
        for s in styles.lister():
            self.assertIsNotNone(s["apercu"], f"Pas d'apercu pour {s['id']}")
            self.assertTrue(Path(s["apercu"]).exists(), f"Image absente : {s['apercu']}")

    def test_grade_doux_retourne_grade_par_defaut(self):
        import sys
        from pathlib import Path
        sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "publisher" / "videos"))
        import face_edit as fe
        self.assertEqual(fe.grade({}), fe.GRADE)
        self.assertEqual(fe.grade({"etalonnage": "doux"}), fe.GRADE)

    def test_grade_aucun_retourne_chaine_vide(self):
        import sys
        from pathlib import Path
        sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "publisher" / "videos"))
        import face_edit as fe
        self.assertEqual(fe.grade({"etalonnage": "aucun"}), "")

    def test_grade_nb_contient_hue(self):
        import sys
        from pathlib import Path
        sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "publisher" / "videos"))
        import face_edit as fe
        self.assertIn("hue=s=0", fe.grade({"etalonnage": "nb"}))

    def test_appliquer_style_podcast_desactive_couper_euh(self):
        from motivy_local import styles
        projet = {"face": {}}
        styles.appliquer_sur_projet(projet, "podcast")
        self.assertFalse(projet["face"].get("couper_euh", True))

    def test_appliquer_style_dynamique_active_couper_euh(self):
        from motivy_local import styles
        projet = {"face": {}}
        styles.appliquer_sur_projet(projet, "dynamique")
        self.assertTrue(projet["face"]["couper_euh"])

    def test_appliquer_style_epure_etalonnage_aucun(self):
        from motivy_local import styles
        projet = {"face": {}}
        styles.appliquer_sur_projet(projet, "epure")
        self.assertEqual(projet["face"]["etalonnage"], "aucun")

    def test_appliquer_style_cinematique_etalonnage_marque(self):
        from motivy_local import styles
        projet = {"face": {}}
        styles.appliquer_sur_projet(projet, "cinematique")
        self.assertEqual(projet["face"]["etalonnage"], "marque")

    def test_changer_style_met_a_jour_projet_moteur(self):
        """changer_style() re-applique le style sur le projet moteur sans toucher aux fichiers de travail."""
        import copy
        import tempfile
        from pathlib import Path
        from motivy_local import motion, styles, workspace

        with tempfile.TemporaryDirectory() as tmp:
            pdir = Path(tmp) / "test-changestyle"
            pdir.mkdir()
            (pdir / "work").mkdir()
            (pdir / "rendus").mkdir()

            # Projet moteur minimal (imite _modele.json)
            modele = json.loads((workspace.ROOT_DIR / "publisher" / "videos" / "projets" / "_modele.json").read_text(encoding="utf-8"))
            cfg = copy.deepcopy(modele)
            cfg["face"]["source"] = str(pdir / "rush.mp4").replace("\\", "/")
            cfg["travail"] = str(pdir / "work").replace("\\", "/")
            cfg["sortie"] = str(pdir / "rendus" / "test-changestyle.mp4").replace("\\", "/")
            cfg["script"] = "Test changement de style."

            moteur_path = workspace.ROOT_DIR / "publisher" / "videos" / "projets" / "test-changestyle.json"
            moteur_path.write_text(json.dumps(cfg, ensure_ascii=False, indent=2), encoding="utf-8")

            fiche = {"name": "test-changestyle", "title": "Test", "style_mode": "motion",
                     "format": "9:16", "profil": "", "takes": [], "script": "", "style_id": "",
                     "projet_moteur": str(moteur_path)}
            (pdir / "projet.json").write_text(json.dumps(fiche, ensure_ascii=False), encoding="utf-8")

            old_videos_dir = workspace.VIDEOS_DIR
            workspace.VIDEOS_DIR = Path(tmp)
            try:
                workspace.changer_style("test-changestyle", "podcast")
                cfg2 = json.loads(moteur_path.read_text(encoding="utf-8"))
                self.assertFalse(cfg2["face"].get("couper_euh", True), "podcast doit désactiver couper_euh")
                fiche2 = json.loads((pdir / "projet.json").read_text(encoding="utf-8"))
                self.assertEqual(fiche2["style_id"], "podcast")

                # Passage à Aucun : style_id effacé, moteur inchangé
                workspace.changer_style("test-changestyle", None)
                fiche3 = json.loads((pdir / "projet.json").read_text(encoding="utf-8"))
                self.assertEqual(fiche3["style_id"], "")
                cfg3 = json.loads(moteur_path.read_text(encoding="utf-8"))
                self.assertFalse(cfg3["face"].get("couper_euh", True), "les params moteur restent apres passage a Aucun")
            finally:
                workspace.VIDEOS_DIR = old_videos_dir
                moteur_path.unlink(missing_ok=True)

    def test_api_changer_style_retourne_200(self):
        """POST /api/desktop/projects/{slug}/style sur un projet inexistant retourne 404."""
        client = TestClient(server.app, headers={"X-Motivy-Token": server.API_TOKEN})
        res = client.post("/api/desktop/projects/projet-inexistant/style",
                          json={"style_id": "classique"})
        self.assertEqual(res.status_code, 404)

    def test_api_changer_style_id_invalide_retourne_422(self):
        client = TestClient(server.app, headers={"X-Motivy-Token": server.API_TOKEN})
        res = client.post("/api/desktop/projects/mon-projet/style",
                          json={"style_id": "../traversee"})
        self.assertEqual(res.status_code, 422)

    def test_ecrire_style_perso_valide(self):
        from motivy_local import styles
        data = {
            "nom": "Test unitaire rapide",
            "description": "Style cree par le test, doit etre supprime apres.",
            "base_style_id": "classique",
            "rythme": {"pause_min": 0.15, "couper_euh": False},
            "image": {"etalonnage": "nb"},
        }
        try:
            s = styles.ecrire(data)
            self.assertEqual(s["id"], "test_unitaire_rapide")
            self.assertEqual(s["image"]["etalonnage"], "nb")
            self.assertFalse(s["rythme"]["couper_euh"])
            # verifie que le fichier existe
            self.assertTrue((styles.STYLES_DIR / "test_unitaire_rapide.json").exists())
            # verifie que lister() le retourne avec systeme=False
            ids = {st["id"]: st for st in styles.lister()}
            self.assertIn("test_unitaire_rapide", ids)
            self.assertFalse(ids["test_unitaire_rapide"]["systeme"])
        finally:
            try:
                styles.supprimer("test_unitaire_rapide")
            except Exception:
                pass

    def test_ecrire_refuse_style_systeme(self):
        from motivy_local import styles
        with self.assertRaises(PermissionError):
            styles.ecrire({"nom": "classique", "description": "tentative", "id": "classique"})

    def test_supprimer_refuse_style_systeme(self):
        from motivy_local import styles
        with self.assertRaises(PermissionError):
            styles.supprimer("dynamique")

    def test_api_sauvegarder_et_supprimer_style(self):
        client = TestClient(server.app, headers={"X-Motivy-Token": server.API_TOKEN})
        payload = {
            "nom": "Style API Test",
            "description": "Cree via API pour le test.",
            "base_style_id": "epure",
            "rythme": {"pause_min": 0.3},
            "image": {"etalonnage": "marque"},
        }
        try:
            res = client.post("/api/desktop/styles", json=payload)
            self.assertEqual(res.status_code, 200, res.text)
            sid = res.json()["id"]
            self.assertEqual(res.json()["image"]["etalonnage"], "marque")
            # supprimer
            del_res = client.delete(f"/api/desktop/styles/{sid}")
            self.assertEqual(del_res.status_code, 200)
        finally:
            from motivy_local import styles
            try:
                styles.supprimer("style_api_test")
            except Exception:
                pass

    def test_api_supprimer_style_systeme_retourne_403(self):
        client = TestClient(server.app, headers={"X-Motivy-Token": server.API_TOKEN})
        res = client.delete("/api/desktop/styles/classique")
        self.assertEqual(res.status_code, 403)

    def test_lister_expose_champ_systeme(self):
        from motivy_local import styles
        par_id = {s["id"]: s for s in styles.lister()}
        self.assertTrue(par_id["classique"]["systeme"])
        self.assertTrue(par_id["dynamique"]["systeme"])


class ProtectionsTests(unittest.TestCase):
    def test_webhook_discord_refuse_une_autre_adresse(self):
        from motivy_local import config
        with self.assertRaises(ValueError):
            config.ranger_secret("discord_webhook", "file:///C:/Windows/win.ini")
        with self.assertRaises(ValueError):
            config.ranger_secret("discord_webhook", "https://exemple.com/api/webhooks/1/abc")

    def test_cle_inconnue_refusee(self):
        from motivy_local import config
        with self.assertRaises(ValueError):
            config.ranger_secret("mot_de_passe", "x")

    def test_slug_de_projet_hors_dossier_refuse(self):
        for slug in ("../secret", "..", "a/b", ""):
            with self.assertRaises(ValueError):
                workspace._project_dir(slug)

    def test_ancien_projet_refuse_sans_planter(self):
        with tempfile.TemporaryDirectory() as tmp:
            orig = workspace.VIDEOS_DIR
            try:
                workspace.VIDEOS_DIR = Path(tmp)
                (Path(tmp) / "ancien").mkdir()
                (Path(tmp) / "ancien" / "projet.json").write_text('{"style_mode": "ancien"}', encoding="utf-8")
                with self.assertRaisesRegex(RuntimeError, "ancien moteur"):
                    workspace.start_video_job("ancien", ["rendu"])
            finally:
                workspace.VIDEOS_DIR = orig


if __name__ == "__main__":
    unittest.main()
