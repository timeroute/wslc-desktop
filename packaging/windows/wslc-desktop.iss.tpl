; Inno Setup script for WSLc Desktop
#define MyAppName "WSLc Desktop"
#define MyAppVersion "__VERSION__"
#define MyAppPublisher "WSLc Desktop Contributors"
#define MyAppURL "https://github.com/timeroute/wslc-desktop"
#define MyAppExeName "wslc-desktop.exe"
#define MyAppArch "__WIN_ARCH__"
#define MySourceDir "__SOURCE_DIR__"
#define MyOutputDir "__OUTPUT_DIR__"
#define MyOutputBase "__OUTPUT_BASE__"

[Setup]
AppId={{B8D3F9A2-0C5E-4F7B-9D2A-3E6C8B1F0A44}}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
LicenseFile=
OutputDir={#MyOutputDir}
OutputBaseFilename={#MyOutputBase}
SetupIconFile=__ICON_ICO__
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed={#MyAppArch}
ArchitecturesInstallIn64BitMode={#MyAppArch}
UninstallDisplayIcon={app}\wslc-desktop.ico
VersionInfoVersion={#MyAppVersion}.0
VersionInfoProductName={#MyAppName}
SetupLogging=yes

[Languages]
; Chocolatey's Inno Setup package may omit optional language packs.
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#MySourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\wslc-desktop.ico"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\wslc-desktop.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
