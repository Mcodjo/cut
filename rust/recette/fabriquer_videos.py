#!/usr/bin/env python3
"""Fabrique les quatre vidéos de la recette : voix de synthèse française (espeak-ng) sur des images de mire.

Usage : fabriquer_videos.py <dossier>
"""
import os, subprocess, sys

D = sys.argv[1]
os.makedirs(D, exist_ok=True)


def sh(*args):
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def voix(phrases, nom, vitesse=150):
    """Une phrase = (texte, silence_apres_en_secondes). Rend un WAV 48 kHz mono."""
    morceaux = []
    for i, (texte, pause) in enumerate(phrases):
        w = os.path.join(D, f"{nom}-{i}.wav")
        sh("espeak-ng", "-v", "mb-fr1", "-s", str(vitesse), "-w", w, texte)
        morceaux.append((w, pause))
    liste = []
    for w, pause in morceaux:
        liste += ["-i", w]
    filtre = ""
    for i, (_, pause) in enumerate(morceaux):
        filtre += f"[{i}:a]aresample=48000,aformat=channel_layouts=mono,apad=pad_dur={pause}[a{i}];"
    filtre += "".join(f"[a{i}]" for i in range(len(morceaux))) + f"concat=n={len(morceaux)}:v=0:a=1[s]"
    sortie = os.path.join(D, nom + ".wav")
    sh("ffmpeg", "-y", *liste, "-filter_complex", filtre, "-map", "[s]", sortie)
    return sortie


def video(nom, taille, secondes_image, wav=None, extra=()):
    sortie = os.path.join(D, nom + ".mp4")
    entree = ["-f", "lavfi", "-i", f"testsrc2=s={taille}:r=30:d={secondes_image}"]
    if wav:
        entree += ["-i", wav]
    codec = ["-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p"] + (["-c:a", "aac", "-b:a", "128k", "-shortest"] if wav else ["-an"])
    sh("ffmpeg", "-y", *entree, *codec, *extra, sortie)
    return sortie


# 1. Paysage, parole posée avec de vraies pauses.
w1 = voix([
    ("Bonjour à tous, bienvenue dans cette courte présentation.", 1.2),
    ("Aujourd'hui, je vais vous montrer comment gagner du temps chaque matin.", 1.6),
    ("Premièrement, préparez votre journée la veille au soir.", 1.0),
    ("Deuxièmement, commencez par la tâche la plus difficile.", 1.4),
    ("Troisièmement, coupez toutes les notifications pendant une heure.", 1.8),
    ("Voilà, c'est tout simple. Essayez dès demain, et dites-moi ce que vous en pensez.", 0.8),
], "paysage")
video("01-paysage-parole", "1920x1080", 42, w1)

# 2. Vertical de téléphone, avec des hésitations et des reprises.
w2 = voix([
    ("Alors euh bonjour tout le monde.", 0.8),
    ("Aujourd'hui je je veux vous parler de de mon projet.", 1.0),
    ("C'est euh un outil qui coupe les silences automatiquement.", 1.2),
    ("Et franchement euh ça change tout.", 0.7),
    ("Merci d'avoir regardé, à bientôt.", 0.5),
], "vertical", 165)
video("02-vertical-hesitations", "1080x1920", 30, w2)

# 3. Carré court.
w3 = voix([("Une idée simple pour finir la semaine.", 0.9), ("Respirez, et recommencez lundi.", 0.4)], "carre")
video("03-carre-court", "1080x1080", 14, w3)

# 4. Sans son du tout.
video("04-sans-son", "1280x720", 10)
print("ok")
