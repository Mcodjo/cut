#!/usr/bin/env python3
"""Ouvre la vraie application Motivy (tauri-driver + WebKitWebDriver) et la pilote comme une personne.

Usage : pilote.py <application> <video> <dossier_sortie> <modele_whisper>
Écrit des captures PNG et un fichier resultat.json dans <dossier_sortie>.
"""
import base64, json, os, subprocess, sys, time, urllib.request

APP, VIDEO, SORTIE, MODELE = sys.argv[1:5]
os.makedirs(SORTIE, exist_ok=True)
BASE = "http://127.0.0.1:4444"


def appel(methode, chemin, corps=None):
    donnees = None if corps is None else json.dumps(corps).encode()
    req = urllib.request.Request(BASE + chemin, data=donnees, method=methode, headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=600) as r:
        return json.loads(r.read() or b"{}").get("value")


class Fenetre:
    def __init__(self):
        v = appel("POST", "/session", {"capabilities": {"alwaysMatch": {"browserName": "wry", "tauri:options": {"application": APP}}}})
        self.sid = v["sessionId"]
        appel("POST", f"/session/{self.sid}/window/rect", {"width": 1280, "height": 860, "x": 0, "y": 0})

    def p(self, chemin):
        return f"/session/{self.sid}{chemin}"

    def js(self, code, *args):
        return appel("POST", self.p("/execute/sync"), {"script": code, "args": list(args)})

    def trouver(self, css):
        e = appel("POST", self.p("/element"), {"using": "css selector", "value": css})
        return list(e.values())[0]

    def cliquer(self, css):
        appel("POST", self.p(f"/element/{self.trouver(css)}/click"), {})

    def ecrire(self, css, texte):
        e = self.trouver(css)
        appel("POST", self.p(f"/element/{e}/clear"), {})
        appel("POST", self.p(f"/element/{e}/value"), {"text": texte})
        self.js("arguments[0].dispatchEvent(new Event('change',{bubbles:true}))", {"element-6066-11e4-a52e-4f735466cecf": e})

    def texte(self, css):
        return self.js("return document.querySelector(arguments[0]).textContent", css)

    def attendre(self, code, delai=300, message=""):
        fin = time.time() + delai
        while time.time() < fin:
            try:
                if self.js("return !!(" + code + ")"):
                    return
            except Exception:
                pass
            time.sleep(0.4)
        bandeau = self.js("return document.getElementById('bandeau-texte').textContent")
        raise SystemExit(f"Délai dépassé : {message or code}. Bandeau : {bandeau}")

    def capture(self, nom):
        png = appel("GET", self.p("/screenshot"))
        chemin = os.path.join(SORTIE, nom + ".png")
        open(chemin, "wb").write(base64.b64decode(png))
        print("capture", chemin, flush=True)

    def fermer(self):
        try:
            appel("DELETE", self.p(""))
        except Exception:
            pass


def principal():
    f = Fenetre()
    res = {}
    try:
        f.attendre("window.motivyPret", 60, "démarrage de l'application")
        f.capture("01-montage-vide")

        # Réglages d'abord : le modèle Whisper local.
        f.cliquer("#nav-reglages")
        f.ecrire("#r-modele", MODELE)
        f.cliquer("#r-enregistrer")
        f.attendre("document.getElementById('r-message').textContent.includes('enregistrés')", 20)
        f.capture("05-reglages")

        f.cliquer("#nav-montage")
        f.ecrire("#chemin-video", VIDEO)
        f.cliquer("#ouvrir-video")
        f.attendre("document.getElementById('resume-video').textContent.includes('demo.mp4')", 120, "ouverture de la vidéo")
        res["resume"] = f.texte("#resume-video")
        f.capture("02-montage-video-ouverte")

        # Style « dynamique » : aperçu (transcrit la voix la première fois).
        f.cliquer('.style[data-id="dynamique"]')
        f.ecrire("#titre", "Gagner du temps")
        f.ecrire("#appel", "Abonnez-vous")
        t0 = time.time()
        f.cliquer("#faire-apercu")
        f.attendre("!document.getElementById('faire-apercu').disabled && (document.getElementById('lecteur').classList.contains('pret') || !document.getElementById('image-apercu').hidden)", 600, "aperçu dynamique")
        res["apercu_1_secondes"] = round(time.time() - t0, 1)
        time.sleep(1.0)
        f.capture("03-apercu-dynamique")

        # Autre style : le texte est déjà là, l'aperçu doit être bien plus rapide.
        f.cliquer('.style[data-id="cinematique"]')
        t0 = time.time()
        f.cliquer("#faire-apercu")
        time.sleep(1.0)
        f.attendre("!document.getElementById('faire-apercu').disabled && (document.getElementById('lecteur').classList.contains('pret') || !document.getElementById('image-apercu').hidden)", 600, "aperçu cinématique")
        res["apercu_2_secondes"] = round(time.time() - t0, 1)
        time.sleep(1.0)
        f.capture("04-apercu-cinematique")

        # Texte
        f.cliquer("#nav-texte")
        f.attendre("document.getElementById('texte-zone').value.length > 20", 20, "texte transcrit")
        res["texte"] = f.js("return document.getElementById('texte-zone').value")
        f.capture("06-texte")

        # Export final avec le style dynamique.
        f.cliquer("#nav-montage")
        f.cliquer('.style[data-id="dynamique"]')
        f.ecrire("#sortie", os.path.join(SORTIE, "export-dynamique.mp4"))
        f.cliquer("#exporter")
        f.attendre("!document.getElementById('resultat').hidden", 900, "export")
        res["export"] = f.texte("#resultat-texte")
        f.capture("07-export")

        # Styles
        f.cliquer("#nav-styles")
        f.attendre("document.querySelectorAll('#styles-liste button').length >= 9", 20, "liste des styles")
        f.capture("08-styles")

        # Outils rapides : recadrer en carré.
        f.cliquer("#nav-outils")
        f.cliquer("#outil-recadrer")
        f.ecrire("#outil-source", VIDEO)
        f.js("document.getElementById('outil-format').value='carre'")
        f.ecrire("#outil-sortie", os.path.join(SORTIE, "recadre-carre.mp4"))
        f.cliquer("#outil-lancer")
        f.attendre("document.getElementById('outil-message').textContent.includes('Fichier écrit')", 300, "outil rapide")
        f.capture("09-outils-rapides")
        res["outil"] = f.texte("#outil-message")
        res["ok"] = True
    finally:
        json.dump(res, open(os.path.join(SORTIE, "resultat.json"), "w"), ensure_ascii=False, indent=2)
        f.fermer()


principal()
