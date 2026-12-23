[Setup]
AppId={{7C1B5E0A-93D4-4F0E-A6B1-2E8D5B7F4C31}
AppName=RoseRS
AppVersion=1.2.2
AppPublisher=RoseRS
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
DefaultDirName={autopf}\RoseRS
DefaultGroupName=RoseRS
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
; Always ask "for me only" or "for all users", also when RoseRS is already installed.
UsePreviousPrivileges=no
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

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C1B5E0A-93D4-4F0E-A6B1-2E8D5B7F4C31}_is1';

{ A value of the copy installed the other way: for this user while installing for all, or for all while installing for this user. }
function OtherCopy(const Name: String): String;
var
  Root: Integer;
begin
  if IsAdminInstallMode then
    Root := HKCU
  else
    Root := HKLM;
  if not RegQueryStringValue(Root, UninstallKey, Name, Result) then
    Result := '';
end;

procedure RegisterExtraCloseApplicationsResources;
var
  Dir: String;
begin
  Dir := OtherCopy('InstallLocation');
  if Dir <> '' then
    RegisterExtraCloseApplicationsResource(False, AddBackslash(Dir) + 'RoseRS.exe');
end;

{ Leaves one copy only. Settings are in the user profile and stay. }
procedure CurStepChanged(CurStep: TSetupStep);
var
  Uninstaller: String;
  Code: Integer;
begin
  if CurStep <> ssPostInstall then
    exit;
  Uninstaller := RemoveQuotes(OtherCopy('UninstallString'));
  if (Uninstaller <> '') and FileExists(Uninstaller) then
    Exec(Uninstaller, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;
