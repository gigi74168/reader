# Journal des modifications

Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) ; versions selon [SemVer](https://semver.org/lang/fr/).

## [0.1.0] - 2026-11-29

Première version.

### Ajouté
- Lecture à voix haute du texte sélectionné dans n'importe quelle application, avec le raccourci
  **AltGr+Shift** (configurable). Un second appui arrête la lecture.
- Voix neuronale locale **Supertonic 3** (10 voix, français et anglais, détection automatique de la langue),
  entièrement hors ligne, embarquée dans l'installeur.
- Lecture en streaming : la voix démarre dès la première phrase générée.
- Windows : hook clavier qui n'intercepte jamais AltGr (@, #, € restent utilisables), lecture de la sélection
  par UI Automation, sinon par Ctrl+C avec restauration complète du presse-papier.
- Linux : sélection primaire (X11, XWayland, data-control Wayland) sans toucher au presse-papier ;
  raccourci via X11, evdev (groupe `input`) ou portail XDG ; commandes `reader --toggle` et `reader --quit`.
- Icône dans la zone de notification : voix et test, vitesse, volume, langue, raccourci,
  lancement au démarrage, dossier des réglages, quitter.
- Installeur Windows (Inno Setup), AppImage et paquet .deb pour Linux.
