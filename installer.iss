[Setup]
AppId={{7C1B5E0A-93D4-4F0E-A6B1-2E8D5B7F4C31}
AppName=RoseRS
AppVersion=1.3.0
AppPublisher=RoseRS
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
DefaultDirName={autopf}\RoseRS
DefaultGroupName=RoseRS
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
; A new install asks "for me only" or "for all users"; an update keeps that choice.
CloseApplications=no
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

[Registry]
; Written by RoseRS itself for the popup while it is closed.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "RoseRS"; Flags: uninsdeletevalue dontcreatekey

[Run]
; Waits for connections again after an update. Ends at once when the popup is turned off.
Filename: "{app}\RoseRS.exe"; Parameters: "--watch"; Flags: nowait runasoriginaluser
Filename: "{app}\RoseRS.exe"; Description: "{cm:LaunchProgram,RoseRS}"; Flags: nowait postinstall skipifsilent

[Code]
{ Asks RoseRS to close, then ends it if it is still running. }
procedure StopRunningRoseRS();
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM RoseRS.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if Code = 0 then
    Sleep(1500);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM RoseRS.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if Code = 0 then
    Sleep(500);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopRunningRoseRS();
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    StopRunningRoseRS();
end;
