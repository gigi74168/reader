; Installeur Windows de Reader (Inno Setup 6).
; Compilé par la CI : iscc /DAppVersion=x.y.z installer\reader.iss
; Attend : target\release\reader.exe et voices\supertonic-3\ (modèle vocal).

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{6F1C2B9E-4D3A-4E8F-9B7C-52A1D0E6C3F4}
AppName=Reader
AppVersion={#AppVersion}
AppVerName=Reader {#AppVersion}
AppPublisher=Reader (logiciel libre, licence MIT)
AppPublisherURL=https://github.com/gigi74168/reader
DefaultDirName={autopf}\Reader
DefaultGroupName=Reader
DisableProgramGroupPage=yes
; Installation pour l'utilisateur courant, sans droits administrateur (modifiable).
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Reader-Setup-{#AppVersion}-x64
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\reader.exe
UninstallDisplayName=Reader
LicenseFile=..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Ferme Reader s'il tourne pendant une mise à jour.
CloseApplications=force

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
fr.Autostart=Lancer Reader à l'ouverture de session
en.Autostart=Start Reader when I sign in
fr.LaunchNow=Lancer Reader et ouvrir ses réglages
en.LaunchNow=Launch Reader and open its settings

[Tasks]
Name: "autostart"; Description: "{cm:Autostart}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\target\release\reader.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\voices\supertonic-3\*"; DestDir: "{app}\voices\supertonic-3"; Flags: ignoreversion recursesubdirs
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"
Source: "..\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"
Source: "..\licenses\*"; DestDir: "{app}\licenses"
Source: "..\assets\fonts\OFL.txt"; DestDir: "{app}\licenses"; DestName: "Atkinson-Hyperlegible-Next-OFL.txt"
Source: "..\README.md"; DestDir: "{app}"

[Icons]
Name: "{autoprograms}\Reader"; Filename: "{app}\reader.exe"
Name: "{autodesktop}\Reader"; Filename: "{app}\reader.exe"; Tasks: desktopicon

[Registry]
; Même valeur que celle écrite par le menu « Lancer au démarrage » de l'appli.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Reader"; \
  ValueData: """{app}\reader.exe"" --background"; Tasks: autostart; Flags: uninsdeletevalue

[Run]
; Sans option : démarre Reader et ouvre sa fenêtre de réglages.
Filename: "{app}\reader.exe"; Description: "{cm:LaunchNow}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Arrête Reader avant de supprimer ses fichiers.
Filename: "{sys}\taskkill.exe"; Parameters: "/IM reader.exe /F"; Flags: runhidden; RunOnceId: "StopReader"

[UninstallDelete]
; Réglages et journal (%APPDATA%\Reader).
Type: filesandordirs; Name: "{userappdata}\Reader"
; Données de la fenêtre de réglages (WebView2).
Type: filesandordirs; Name: "{localappdata}\Reader"

[Code]
// Retire aussi la valeur de démarrage si elle a été créée depuis le menu de l'appli.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Reader');
end;
