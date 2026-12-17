; Instalador de Windows (Inno Setup 6). Lo compila el workflow de GitHub Actions.
#define AppVersion GetEnv("TINTA_VERSION")

[Setup]
AppId={{8F3C2A51-6B7E-4D3A-9C1F-2E5B7A9D4C10}
AppName=Tinta
AppVersion={#AppVersion}
AppPublisher=Tinta
DefaultDirName={localappdata}\Programs\Tinta
DefaultGroupName=Tinta
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\build
OutputBaseFilename=Tinta-windows-setup
SetupIconFile=..\..\Resources\Tinta.ico
UninstallDisplayIcon={app}\Tinta.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\target\release\tinta.exe"; DestDir: "{app}"; DestName: "Tinta.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Tinta"; Filename: "{app}\Tinta.exe"
Name: "{autodesktop}\Tinta"; Filename: "{app}\Tinta.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Tinta.exe"; Description: "{cm:LaunchProgram,Tinta}"; Flags: nowait postinstall skipifsilent
