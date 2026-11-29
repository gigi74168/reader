# Télécharge le modèle vocal dans voices\supertonic-3 (vérifie la somme SHA-256).
# Usage : powershell -ExecutionPolicy Bypass -File scripts\fetch-voices.ps1
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

$cfg = @{}
Get-Content scripts/voice.env | Where-Object { $_ -match '^\s*([A-Z_0-9]+)=(.*)$' } | ForEach-Object {
    $cfg[$Matches[1]] = $Matches[2].Trim()
}

$dest = 'voices/supertonic-3'
function Get-ModelLicense {
    if (Test-Path "$dest/MODEL_LICENSE") { return }
    foreach ($url in @($cfg.VOICE_LICENSE_URL, $cfg.VOICE_LICENSE_URL_ALT)) {
        try {
            Invoke-WebRequest -Uri $url -OutFile "$dest/MODEL_LICENSE"
            if ((Get-Content -Raw "$dest/MODEL_LICENSE") -match 'rail') { Write-Host "Licence du modèle récupérée ($url)"; return }
        } catch { }
    }
    Remove-Item -ErrorAction SilentlyContinue "$dest/MODEL_LICENSE"
    Write-Warning "Licence du modèle non téléchargée (nécessaire pour publier une release)"
}
if (Test-Path "$dest/tts.json") { Write-Host "Modèle déjà présent dans $dest"; Get-ModelLicense; exit 0 }
New-Item -ItemType Directory -Force voices | Out-Null
$archive = "voices/$($cfg.VOICE_ARCHIVE).tar.bz2"
Invoke-WebRequest -Uri $cfg.VOICE_URL -OutFile $archive
$hash = (Get-FileHash $archive -Algorithm SHA256).Hash.ToLower()
if ($hash -ne $cfg.VOICE_SHA256) { throw "Somme SHA-256 incorrecte : $hash" }
tar -xjf $archive -C voices   # tar.exe est fourni avec Windows 10 et 11
if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
Move-Item "voices/$($cfg.VOICE_ARCHIVE)" $dest
Remove-Item $archive
Get-ModelLicense
Write-Host "Modèle installé dans $dest"
