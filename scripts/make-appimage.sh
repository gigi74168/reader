#!/usr/bin/env bash
# Construit Reader-x86_64.AppImage à partir de target/release/reader et du modèle vocal.
# Usage : scripts/make-appimage.sh <version>
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1:?version manquante}

appdir=target/appimage/Reader.AppDir
rm -rf target/appimage
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/reader/voices" "$appdir/usr/share/applications" \
         "$appdir/usr/share/icons/hicolor/256x256/apps"

install -m755 target/release/reader "$appdir/usr/bin/reader"
cp -r voices/supertonic-3 "$appdir/usr/share/reader/voices/"
cp packaging/io.github.gigi74168.Reader.desktop "$appdir/usr/share/applications/"
cp packaging/io.github.gigi74168.Reader.desktop "$appdir/"
cp assets/icon.png "$appdir/usr/share/icons/hicolor/256x256/apps/io.github.gigi74168.Reader.png"
cp assets/icon.png "$appdir/io.github.gigi74168.Reader.png"
cp -r LICENSE THIRD_PARTY_LICENSES.md licenses "$appdir/usr/share/reader/"

# Point d'entrée : lance le binaire en transmettant les arguments (--toggle, --quit…).
cat > "$appdir/AppRun" <<'RUN'
#!/bin/sh
here="$(dirname "$(readlink -f "$0")")"
exec "$here/usr/bin/reader" "$@"
RUN
chmod +x "$appdir/AppRun"

tool=target/appimage/appimagetool
curl -fL --retry 4 -o "$tool" \
  https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
chmod +x "$tool"
mkdir -p dist
# Pas de FUSE sur les machines de CI : on laisse l'outil s'extraire.
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 VERSION="$version" "$tool" --no-appstream "$appdir" "dist/Reader-$version-x86_64.AppImage"
echo "AppImage : dist/Reader-$version-x86_64.AppImage"
