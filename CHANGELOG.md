# Journal des modifications

Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) ; versions selon [SemVer](https://semver.org/lang/fr/).

## [0.4.0] - 2026-11-30

### Ajouté
- Animations dans la fenêtre de réglages :
  - entrée en cascade à l'ouverture ;
  - bande d'onde qui respire au repos, s'anime pendant la lecture et ondule au changement de voix ;
  - effet « touche » sur les boutons, et remplissage de la voix choisie avec un anneau pendant l'écoute ;
  - bouton ▶/⏸ qui pivote, avec un halo pendant la lecture ;
  - pastille glissante dans les sélecteurs, et interrupteur à rebond ;
  - touches du raccourci qui apparaissent une à une, et tremblement si la combinaison est refusée ;
  - dépliage en douceur de « Avancé », et messages qui arrivent par le bas.
- Tout est désactivé si Windows demande de réduire les animations (Accessibilité → Effets visuels).

## [0.3.0] - 2026-11-30

### Modifié
- Nouvelle fenêtre de réglages, refaite selon la charte « Style Paul » : police SN Pro, icônes Papicons,
  papier chaud et terracotta, cartes façon réglages iOS, capsules et interrupteur iOS. Textes au tutoiement.
- La voix actuelle et l'essai d'une phrase sont regroupés en haut ; qualité et mémoire se règlent
  avec des sélecteurs plutôt que des listes.
- Nouvelle icône terracotta, assortie à la charte.

## [0.2.0] - 2026-11-29

### Ajouté
- **Fenêtre de réglages sous Windows** : un clic sur l'icône (ou le menu Démarrer) l'ouvre. On y choisit
  et écoute les 10 voix, on essaie sa propre phrase, on règle vitesse, volume et langue, on capture un
  nouveau raccourci au clavier, et on active le lancement au démarrage. Thème clair ou sombre selon Windows.
- `reader --toggle` fonctionne désormais aussi sous Windows.

### Modifié
- Windows : le clic droit sur l'icône ouvre un menu réduit (Ouvrir Reader, Tester la voix, Quitter).
- Windows : le lancement à l'ouverture de session utilise `--background`, donc aucune fenêtre ne s'ouvre au démarrage.
  Le réglage existant est mis à jour automatiquement.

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
