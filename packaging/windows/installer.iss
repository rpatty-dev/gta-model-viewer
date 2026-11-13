; Inno Setup script. Build: iscc /DVersion=x.y.z packaging\windows\installer.iss
#ifndef Version
  #define Version "0.0.0"
#endif

[Setup]
AppId={{6B0F3A4E-8E6B-4C1F-9C55-7A1C2E3D4F50}
AppName=GTA Model Viewer
AppVersion={#Version}
AppPublisher=nitech
AppPublisherURL=https://nitech.dev
DefaultDirName={autopf}\GTA Model Viewer
DefaultGroupName=GTA Model Viewer
UninstallDisplayIcon={app}\gta-model-viewer.exe
SetupIconFile=..\..\assets\icon.ico
OutputDir=..\..\dist
OutputBaseFilename=gta-model-viewer-{#Version}-windows-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequiredOverridesAllowed=dialog
ChangesAssociations=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "assoc"; Description: "Open .ydr .yft .ydd .ytd files with GTA Model Viewer"

[Files]
Source: "..\..\target\release\gta-model-viewer.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\GTA Model Viewer"; Filename: "{app}\gta-model-viewer.exe"; IconFilename: "{app}\icon.ico"
Name: "{autodesktop}\GTA Model Viewer"; Filename: "{app}\gta-model-viewer.exe"; IconFilename: "{app}\icon.ico"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\GTAModelViewer.Resource"; ValueType: string; ValueData: "GTA V Resource"; Flags: uninsdeletekey; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\GTAModelViewer.Resource\DefaultIcon"; ValueType: string; ValueData: "{app}\icon.ico"; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\GTAModelViewer.Resource\shell\open\command"; ValueType: string; ValueData: """{app}\gta-model-viewer.exe"" ""%1"""; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.ydr\OpenWithProgids"; ValueType: string; ValueName: "GTAModelViewer.Resource"; Flags: uninsdeletevalue; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.yft\OpenWithProgids"; ValueType: string; ValueName: "GTAModelViewer.Resource"; Flags: uninsdeletevalue; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.ydd\OpenWithProgids"; ValueType: string; ValueName: "GTAModelViewer.Resource"; Flags: uninsdeletevalue; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.ytd\OpenWithProgids"; ValueType: string; ValueName: "GTAModelViewer.Resource"; Flags: uninsdeletevalue; Tasks: assoc

[Run]
Filename: "{app}\gta-model-viewer.exe"; Description: "Launch GTA Model Viewer"; Flags: nowait postinstall skipifsilent
