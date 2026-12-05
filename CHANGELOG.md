# Journal des versions

Toutes les modifications visibles de Motivy. Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/)
et les numéros suivent [la gestion sémantique de version](https://semver.org/lang/fr/) : le troisième chiffre pour
une correction, le deuxième pour une nouveauté, le premier pour un changement qui demande une action de ta part.

L'application te prévient au démarrage quand une nouvelle version est publiée, et la met à jour en un clic.

## [Non publié]

- Version Rust en préparation dans `rust/` (moteur, application Tauri, ligne de commande, MCP) ; voir `rust/docs/recette.md`.

## [0.2.1] - 2026-12-02

### Ajouté
- Après ton premier montage réussi, un encart propose une fois de mettre une étoile au dépôt GitHub (« Plus tard »
  le ferme pour de bon). Un lien discret reste dans la barre latérale.
- L'installateur et le README rappellent que Motivy est gratuit et qu'une étoile aide d'autres créateurs à le trouver.

### Sécurité
- Application : toutes les données affichées (titres du radar, noms de projets, messages d'erreur) sont échappées
  avant d'entrer dans la page, et une politique de sécurité du contenu (CSP) bloque tout script extérieur.
- Application : « Ouvrir » n'accepte plus que des dossiers et des fichiers médias ou documents, la fenêtre tourne en
  bac à sable et refuse de naviguer ailleurs ou d'ouvrir de nouvelles fenêtres.
- Le webhook Discord du radar doit être une adresse `https://discord.com/api/webhooks/...`.
- Le récepteur Wi-Fi n'écoute plus que sur l'adresse du réseau local et compare le code d'envoi en temps constant.

### Corrigé
- Un ancien projet (hors moteur motion) donne un message clair au lieu d'une erreur.
- Code mort retiré, erreurs mieux chaînées dans le serveur local, nouveaux tests pour ces protections.

## [0.2.0] - 2026-12-02

### Ajouté
- Écran d'accueil au premier lancement : ton nom, ton style, le dossier de réception, le mode léger et les clés
  facultatives (rangées dans le coffre de Windows). Il se rouvre en cliquant sur ton nom.
- Étape « Ton IA » : l'application détecte Claude Code et Antigravity, branche Motivy en un clic et copie la phrase
  à dire à ton IA.
- Premiers pas guidés sur l'accueil (profil, vidéo reçue, montage demandé).
- Vérification des mises à jour au démarrage, avec les nouveautés et un bouton « Mettre à jour ».
- Script de mise à jour (`installateur/mettre_a_jour.ps1`) et de désinstallation (`installateur/desinstaller.ps1`).
- Guide « Ton premier montage », pas à pas.
- Feuille de route, règles de contribution, politique de sécurité et code de conduite.
- Détection des faux départs dans la recherche de reprises (silence dans un mot que Whisper a étiré).

### Modifié
- Onglet Montage simplifié : trois champs, les réglages techniques sont dans « Réglages avancés ».
- Réglages lisibles : état du branchement de chaque IA au lieu de la configuration brute.
- Les valeurs par défaut du profil ne demandent plus de vrais plans ; les règles strictes restent dans le profil
  d'exemple.
- Visuels et Carrousels sont marqués « bêta ».

### Corrigé
- Le premier lancement plantait en créant la configuration.
- L'analyse cherchait la clé Groq dans un fichier qui n'existe pas chez les utilisateurs ; sans clé, la
  transcription se fait maintenant en local.
- Le rendu plantait quand un profil était utilisé (conflit de nom dans le moteur).
- Le filtre de voix ne trouvait plus son modèle de réduction de bruit.
- Les images de la documentation n'étaient pas envoyées dans le dépôt (règle trop large du `.gitignore`).
- L'écran de réception parlait d'iPhone au lieu de téléphone.
- L'installateur n'installait pas Electron sur les machines réglées en `NODE_ENV=production`, ignorait l'option
  `-Leger` et affichait des accents illisibles.

### Retiré
- Le code de l'ancien moteur vidéo (scènes en Python, aperçu HyperFrames).

## [0.1.0] - 2026-12-01

Première version : moteur de montage face caméra, profil créateur, scènes animées, vrais plans et vrais sons,
radar, récepteur téléphone, branchement MCP sur Claude Code et Antigravity, installateur Windows.

[0.2.1]: https://github.com/rogerfarolix/motivy-studio/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/rogerfarolix/motivy-studio/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/rogerfarolix/motivy-studio/releases/tag/v0.1.0
