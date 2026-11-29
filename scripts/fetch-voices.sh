#!/usr/bin/env bash
# Télécharge le modèle vocal dans voices/supertonic-3 (vérifie la somme SHA-256).
# Usage : scripts/fetch-voices.sh
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/voice.env

dest=voices/supertonic-3
if [ -f "$dest/tts.json" ]; then
  echo "Modèle déjà présent dans $dest"
  exit 0
fi
mkdir -p voices
archive="voices/$VOICE_ARCHIVE.tar.bz2"
curl -fL --retry 4 -o "$archive" "$VOICE_URL"
echo "$VOICE_SHA256  $archive" | sha256sum -c -
tar -xjf "$archive" -C voices
rm -rf "$dest"
mv "voices/$VOICE_ARCHIVE" "$dest"
rm -f "$archive"
echo "Modèle installé dans $dest"
