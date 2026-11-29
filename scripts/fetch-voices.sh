#!/usr/bin/env bash
# Télécharge le modèle vocal dans voices/supertonic-3 (vérifie la somme SHA-256).
# Usage : scripts/fetch-voices.sh
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/voice.env

dest=voices/supertonic-3
fetch_license() {
  [ -s "$dest/MODEL_LICENSE" ] && return 0
  for url in "$VOICE_LICENSE_URL" "$VOICE_LICENSE_URL_ALT"; do
    if curl -fsL --retry 3 -o "$dest/MODEL_LICENSE" "$url" && grep -qi "rail" "$dest/MODEL_LICENSE"; then
      echo "Licence du modèle récupérée ($url)"
      return 0
    fi
  done
  rm -f "$dest/MODEL_LICENSE"
  echo "ATTENTION : licence du modèle non téléchargée (nécessaire pour publier une release)" >&2
}

if [ -f "$dest/tts.json" ]; then
  echo "Modèle déjà présent dans $dest"
  fetch_license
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
fetch_license
echo "Modèle installé dans $dest"
