<p align="center"><img src="assets/icon.png" width="96" alt=""></p>

# Reader

**Sélectionnez un texte n'importe où, appuyez sur AltGr+Shift : une voix naturelle vous le lit.**
Un second appui arrête la lecture.

- Voix neuronale **locale** (Supertonic 3), en français et en anglais, avec 10 voix au choix.
- **Hors ligne** : aucun compte, aucune clé API, aucune télémétrie, aucun appel réseau.
- **Rien à installer à côté** : le moteur et la voix sont dans l'installeur.
- **Discret** : juste une icône dans la zone de notification.
- Windows 10/11 et Linux (X11 et Wayland), logiciel libre sous licence MIT.

## Installation

Téléchargez la dernière version sur la page [Releases](https://github.com/gigi74168/reader/releases).

### Windows

1. Lancez `Reader-Setup-x.y.z-x64.exe`. Aucun droit administrateur n'est demandé par défaut.
2. L'installeur ne sera pas signé (la signature est payante). Windows SmartScreen peut afficher
   « Windows a protégé votre ordinateur » : cliquez sur **Informations complémentaires**, puis **Exécuter quand même**.
3. Cochez « Lancer Reader à l'ouverture de session » si vous le souhaitez.

Pour désinstaller : *Paramètres → Applications → Reader → Désinstaller*. Les réglages et le
démarrage automatique sont supprimés aussi.

### Linux

**AppImage** (toutes distributions) :

```bash
chmod +x Reader-*-x86_64.AppImage
```

```bash
./Reader-*-x86_64.AppImage
```

**Debian / Ubuntu** :

```bash
sudo apt install ./reader_*_amd64.deb
```

Sous **GNOME**, l'icône de notification nécessite l'extension *AppIndicator* :
elle est incluse dans Ubuntu ; sous Fedora et Debian, installez « AppIndicator and KStatusNotifierItem Support ».
Sans elle, Reader fonctionne quand même, mais sans menu (pour quitter : `reader --quit`).

## Utilisation

1. Sélectionnez du texte : navigateur, traitement de texte, PDF, Discord…
2. Appuyez sur **AltGr+Shift**, puis relâchez. La lecture commence.
3. Appuyez de nouveau pour l'arrêter.

Le raccourci se déclenche au **relâchement**, et seulement si aucune autre touche n'a été
pressée entre-temps. AltGr garde donc son rôle habituel : **@ # € { } [ ]** se tapent normalement.

### Fenêtre de réglages (Windows)

Cliquez sur l'icône de Reader dans la zone de notification, ou lancez Reader depuis le menu Démarrer.

<p align="center">
  <img src="docs/reglages-clair.png" width="340" alt="Fenêtre de réglages de Reader, thème clair">
  <img src="docs/reglages-sombre.png" width="340" alt="Fenêtre de réglages de Reader, thème sombre">
</p>

- **Voix** : 5 voix féminines et 5 masculines. Un clic sur une voix la choisit et vous la fait entendre.
  Tapez votre propre phrase pour l'essayer, puis cliquez sur **Écouter** (ou **Arrêter**).
- **Vitesse**, **volume** et **langue** (détection automatique, français ou anglais) : appliqués immédiatement.
- **Raccourci** : cliquez sur **Modifier**, puis appuyez sur la combinaison voulue.
- **Lancer Reader à l'ouverture de session** : Reader démarre alors discrètement, sans ouvrir de fenêtre.
- **Options avancées** : qualité de la voix, libération de la mémoire, dossier des réglages, journal.

La fenêtre suit la charte graphique « Style Paul » (police SN Pro, icônes Papicons, papier chaud et terracotta)
et le thème clair ou sombre de Windows. Elle utilise WebView2, déjà présent dans Windows 10 et 11.
Elle ne consomme de la mémoire que lorsqu'elle est ouverte.

Le clic droit sur l'icône ouvre un petit menu : *Ouvrir Reader*, *Tester la voix*, *Quitter*.

### Menu de l'icône (Linux)

Clic droit ou gauche sur l'icône :

| Entrée | Rôle |
|---|---|
| Voix | 5 voix féminines (F1–F5) et 5 masculines (M1–M5), avec **Tester la voix** |
| Vitesse | de 0,75× à 2× |
| Volume | 25 % à 100 % |
| Langue | Automatique (détection FR/EN), Français ou English |
| Raccourci | AltGr+Shift, Ctrl+Shift, Ctrl+Alt+Space… |
| Lancer au démarrage | fichier `~/.config/autostart/reader.desktop` |
| Ouvrir le dossier des réglages | `settings.json` et le journal `reader.log` |

### Réglages (`settings.json`)

- Windows : `%APPDATA%\Reader\config\settings.json`
- Linux : `~/.config/reader/settings.json`

```json
{
  "voice": 8,
  "speed": 1.0,
  "volume": 1.0,
  "language": "auto",
  "hotkey": "AltGr+Shift",
  "quality_steps": 8,
  "unload_after_minutes": 10,
  "linux_backend": "auto",
  "clipboard_fallback": false
}
```

| Clé | Valeurs |
|---|---|
| `hotkey` | Au moins 2 modificateurs (`Ctrl`, `Alt`, `AltGr`, `Shift`, `Super`), ou des modificateurs + une touche (`A`–`Z`, `0`–`9`, `Space`, `F1`–`F24`) ; ex. `"Ctrl+Alt+R"` |
| `quality_steps` | 2 à 16 : plus haut = un peu plus naturel mais plus lent (8 par défaut) |
| `unload_after_minutes` | Libère la voix de la mémoire après N minutes sans lecture (0 = jamais) |
| `linux_backend` | `auto`, `x11`, `evdev`, `portal` ou `none` (voir ci-dessous) |
| `clipboard_fallback` | Linux : lire le presse-papier si la sélection primaire est vide |

Les valeurs invalides sont ramenées aux valeurs par défaut. Pour appliquer `hotkey` ou
`linux_backend` modifiés à la main, relancez Reader.

## Linux : X11, Wayland et GNOME

| Session | Raccourci AltGr+Shift | Lecture de la sélection |
|---|---|---|
| X11 | ✅ natif (XInput2, écoute passive) | ✅ sélection PRIMARY |
| Wayland KDE / Sway / Hyprland | portail, `evdev` ou `reader --toggle` | ✅ protocole data-control |
| **Wayland GNOME** | voir ci-dessous | ✅ via XWayland (à confirmer selon les applis) |

Wayland interdit volontairement aux applications d'écouter tout le clavier. Sous Wayland,
Reader choisit automatiquement la meilleure option disponible :

1. **Mode evdev : vrai AltGr+Shift (recommandé si vous tenez à ce raccourci).**
   Reader lit directement les claviers dans `/dev/input`, sans rien bloquer. Il faut faire partie du groupe `input` :

   ```bash
   sudo usermod -aG input "$USER"
   ```

   Déconnectez-vous puis reconnectez-vous. ⚠️ Membre de ce groupe, n'importe quel programme
   lancé par votre compte peut techniquement lire vos frappes. Reader n'examine que les touches
   du raccourci (le code est ouvert), mais c'est un choix de sécurité à faire en connaissance de cause.
2. **Portail XDG GlobalShortcuts** (GNOME 48+, KDE) : au premier lancement, le bureau propose
   d'enregistrer un raccourci (par défaut **Super+Shift+L**). Le portail n'accepte pas un raccourci
   composé uniquement de modificateurs comme AltGr+Shift.
3. **Raccourci du bureau** : la solution qui marche partout. Exemple sous GNOME :
   *Paramètres → Clavier → Raccourcis clavier → Raccourcis personnalisés → +*,
   commande `reader --toggle`. Avec l'AppImage, indiquez le chemin complet du fichier `.AppImage` suivi de `--toggle`.

La ligne grisée en haut du menu indique le mode actif.

## Performances

Mesures sur un processeur de bureau (4 cœurs) :

- Délai avant le début de la voix : **~0,6 s** (modèle déjà chargé). Le modèle est préchargé au démarrage,
  ce qui ajoute ~0,5 s s'il a été libéré.
- Synthèse environ 4× plus rapide que le temps réel. Les longs textes sont découpés en phrases et
  lus pendant que la suite se génère.
- Mémoire : ~25 Mo au repos sans le modèle, ~200 Mo avec le modèle chargé. Celui-ci est libéré
  automatiquement après 10 min sans lecture (réglable).

## Limites connues

- **Windows** : le raccourci ne fonctionne pas quand une fenêtre lancée **en administrateur** a le focus
  (restriction de Windows pour les applis non administrateur).
- **Windows** : si UI Automation ne donne pas la sélection, Reader simule Ctrl+C puis restaure le
  presse-papier à l'identique. Les gestionnaires d'historique (Win+V) peuvent voir passer ce texte.
  Rien n'est simulé dans les terminaux, où Ctrl+C interromprait le programme.
- **GNOME Wayland** : la lecture de la sélection passe par XWayland. Si une appli Wayland native ne
  la transmet pas, activez `clipboard_fallback`, faites Ctrl+C, puis le raccourci.
- **Mode evdev** : les raccourcis avec une lettre utilisent la position physique QWERTY de la touche
  (AltGr+Shift n'est pas concerné).
- Le français et l'anglais sont reconnus automatiquement ; les autres langues sont lues avec l'accent français.

## Compiler soi-même

Prérequis : [Rust](https://rustup.rs) stable ; sous Linux, `libasound2-dev` et `pkg-config`.

```bash
git clone https://github.com/gigi74168/reader && cd reader
```

```bash
scripts/fetch-voices.sh
```

(Windows : `powershell -ExecutionPolicy Bypass -File scripts\fetch-voices.ps1`)

```bash
cargo run --release
```

```bash
cargo test --release
```

Autres commandes utiles :

- `reader --settings` : ouvre la fenêtre de réglages (Windows) ; `reader --background` : démarre sans fenêtre ;
- `reader --speak-test sortie.wav --voice 3 --lang en --text "Hello"` : synthèse dans un fichier, sans carte son ;
- `scripts/make-appimage.sh 0.1.0` : construit l'AppImage ;
- `cargo deb --no-build` : construit le .deb (avec [cargo-deb](https://crates.io/crates/cargo-deb)) ;
- `iscc /DAppVersion=0.1.0 installer\reader.iss` : construit l'installeur Windows ([Inno Setup](https://jrsoftware.org/isinfo.php)).

### Intégration continue

- `.github/workflows/ci.yml` : à chaque push et pull request, formatage, Clippy et tests sous Windows et Linux,
  puis génération d'un `.wav` d'exemple par voix (artefact `echantillons-audio-*` à télécharger depuis l'onglet Actions).
- `.github/workflows/release.yml` : à chaque tag `vX.Y.Z`, construction de l'installeur Windows, de l'AppImage
  et du .deb, puis publication d'une Release avec les notes du `CHANGELOG.md` et les sommes SHA-256.

Le modèle vocal n'est pas versionné dans le dépôt : il est téléchargé pendant le build (somme SHA-256 vérifiée)
et mis en cache.

### Organisation du code

```
src/
  text.rs          nettoyage, découpe en phrases, détection FR/EN
  settings.rs      réglages JSON
  tts.rs           synthèse (sherpa-onnx + Supertonic 3)
  speaker.rs       lecture en streaming (synthèse et audio en parallèle)
  controller.rs    « raccourci pressé » → lire ou arrêter
  hotkey/chord.rs  détection du raccourci, commune à toutes les plateformes
  hotkey/          windows (hook bas niveau), x11, evdev, portal
  selection/       windows (UI Automation, presse-papier), linux (PRIMARY)
  tray/            menu commun + icône Windows / Linux
  gui/             fenêtre de réglages Windows (WebView2) : protocol.rs + ui/ (HTML, CSS, JS)
  platform/        démarrage et boucle d'événements par système
```

## Licences

- Reader : **MIT** (voir [LICENSE](LICENSE)).
- Modèle vocal **Supertonic 3** de Supertone Inc. : poids sous licence **OpenRAIL-M**. Ils sont gratuits et
  redistribuables, mais avec des restrictions d'usage (pas d'usurpation d'identité, de deepfake trompeur,
  d'usage illégal…). Texte complet : [licenses/Supertonic-3-OpenRAIL-M.txt](licenses/Supertonic-3-OpenRAIL-M.txt).
  Ces restrictions font partie des conditions d'utilisation de Reader (voir la fin de [LICENSE](LICENSE)).
- Moteur **sherpa-onnx** : Apache-2.0 ; **ONNX Runtime** : MIT.
- Fenêtre de réglages : police **SN Pro** (OFL) et icônes **Papicons** (MIT).
- Détail de toutes les dépendances : [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

Pourquoi pas les voix Piper ? sherpa-onnx 2.x ne les phonétise plus lui-même : il faudrait embarquer
espeak-ng, qui est sous licence GPL-3 et aurait imposé la GPL à Reader. Supertonic n'a pas besoin de phonétiseur.
