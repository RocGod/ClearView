; Per-user installer (no admin needed). Built in CI: ISCC /DAppVersion=0.1.2 installer.iss
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
[Setup]
AppId={{B7C1E2A4-5D3F-4E8A-9C61-2F0A7D4E1B35}
AppName=Clear View
AppVersion={#AppVersion}
AppPublisher=Clear View
DefaultDirName={autopf}\Clear View
DefaultGroupName=Clear View
PrivilegesRequired=lowest
OutputDir=.
OutputBaseFilename=ClearView-Setup
SetupIconFile=assets\icon.ico
UninstallDisplayIcon={app}\ClearView.exe
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "ClearView.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Clear View"; Filename: "{app}\ClearView.exe"
Name: "{autodesktop}\Clear View"; Filename: "{app}\ClearView.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\ClearView.exe"; Description: "Launch Clear View"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}"
