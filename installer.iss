[Setup]
AppId={{7C1B5E0A-93D4-4F0E-A6B1-2E8D5B7F4C31}
AppName=RoseRS
AppVersion=1.1.0
AppPublisher=RoseRS
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
DefaultDirName={autopf}\RoseRS
DefaultGroupName=RoseRS
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
CloseApplications=yes
OutputDir=dist
OutputBaseFilename=RoseRS-setup
SetupIconFile=assets\rose.ico
UninstallDisplayIcon={app}\RoseRS.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "dist\RoseRS.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\RoseRS"; Filename: "{app}\RoseRS.exe"
Name: "{autodesktop}\RoseRS"; Filename: "{app}\RoseRS.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\RoseRS.exe"; Description: "{cm:LaunchProgram,RoseRS}"; Flags: nowait postinstall skipifsilent
