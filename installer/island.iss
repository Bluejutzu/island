; Made into Island-Setup.exe by tools\package.ps1, which says which version it is.
; It installs for one person, so it never asks for an administrator.

#define Version GetEnv("ISLAND_VERSION")
#define Site "https://github.com/bluejutzu/island"

[Setup]
AppId={{5B1E1C6E-7D0B-4C53-9B1C-2C8E7B5D1A90}
AppName=Island
AppVersion={#Version}
AppVerName=Island {#Version}
AppPublisher=bluejutzu
AppPublisherURL={#Site}
AppSupportURL={#Site}/issues/new/choose
AppUpdatesURL={#Site}/releases
VersionInfoVersion={#Version}
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Island
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
MinVersion=10.0.17763
OutputBaseFilename=Island-Setup
SetupIconFile=..\assets\island.ico
UninstallDisplayIcon={app}\island.exe
UninstallDisplayName=Island
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
ChangesEnvironment=yes
; it's asked nicely below instead
CloseApplications=no
#ifdef Signed
SignTool=own
SignedUninstaller=yes
#endif

[Tasks]
Name: path; Description: "Use the island command in every terminal"

[Files]
Source: "{#Programs}\island.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Programs}\island-command.exe"; DestDir: "{app}\bin"; DestName: "island.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Island"; Filename: "{app}\island.exe"

[Registry]
; links such as island://connect/spotify
Root: HKCU; Subkey: "Software\Classes\island"; ValueType: string; ValueData: "URL:Island"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\island"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\island\DefaultIcon"; ValueType: string; ValueData: "{app}\island.exe"
Root: HKCU; Subkey: "Software\Classes\island\shell\open\command"; ValueType: string; ValueData: """{app}\island.exe"" ""%1"""

[Run]
Filename: "{app}\island.exe"; Description: "Start Island"; Flags: nowait postinstall skipifsilent
Filename: "{app}\island.exe"; Parameters: "{code:Greeting}"; Flags: nowait skipifnotsilent

[UninstallDelete]
; only what can be downloaded again
Type: filesandordirs; Name: "{localappdata}\Island\update"
Type: filesandordirs; Name: "{localappdata}\Island\lyrics"
Type: filesandordirs; Name: "{localappdata}\Island\pictures"
Type: dirifempty; Name: "{localappdata}\Island"

[Code]
const
  Running = 'Local\IslandIsRunning';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

var
  Updating, Stopped, Done: Boolean;

function Greeting(Param: String): String;
begin
  if Updating then Result := '--updated' else Result := '';
end;

{ Lets a running island finish and leave. }
function Leaves(Exe: String): Boolean;
var
  Code, I: Integer;
begin
  Result := not CheckForMutexes(Running);
  if Result then exit;
  if FileExists(Exe) then
    Exec(Exe, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  for I := 1 to 60 do begin
    Result := not CheckForMutexes(Running);
    if Result then break;
    Sleep(100);
  end;
  Stopped := Result;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  Updating := FileExists(ExpandConstant('{app}\island.exe'));
  { also one that was only downloaded, so the new one does the asking }
  ExtractTemporaryFile('island.exe');
  while not Leaves(ExpandConstant('{tmp}\island.exe')) do begin
    if WizardSilent() or (MsgBox('An island is still running. Right-click it and choose Quit, then try again.', mbInformation, MB_RETRYCANCEL) <> IDRETRY) then begin
      Result := 'An island is still running.';
      exit;
    end;
  end;
end;

procedure DeinitializeSetup();
var
  Code: Integer;
begin
  { something went wrong after it was asked to leave, so it comes back }
  if Stopped and not Done and FileExists(ExpandConstant('{app}\island.exe')) then
    Exec(ExpandConstant('{app}\island.exe'), '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

{ The list of folders with commands, without ours. }
function PathWithout(): String;
var
  Path, Part, Ours: String;
  At: Integer;
begin
  Result := '';
  Ours := ExpandConstant('{app}\bin');
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Path) then exit;
  while Path <> '' do begin
    At := Pos(';', Path);
    if At = 0 then At := Length(Path) + 1;
    Part := Copy(Path, 1, At - 1);
    Delete(Path, 1, At);
    if (Part <> '') and (CompareText(RemoveBackslash(Part), Ours) <> 0) then begin
      if Result <> '' then Result := Result + ';';
      Result := Result + Part;
    end;
  end;
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Path: String;
begin
  if Step <> ssPostInstall then exit;
  Done := True;
  if WizardIsTaskSelected('path') then begin
    Path := PathWithout();
    if Path <> '' then Path := Path + ';';
    RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Path + ExpandConstant('{app}\bin'));
  end;
end;

function InitializeUninstall(): Boolean;
begin
  Result := True;
  while not Leaves(ExpandConstant('{app}\island.exe')) do
    if UninstallSilent() or (MsgBox('The island is still running. Right-click it and choose Quit, then try again.', mbInformation, MB_RETRYCANCEL) <> IDRETRY) then begin
      Result := False;
      exit;
    end;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Path, Before, Start: String;
begin
  if Step <> usPostUninstall then exit;
  if RegQueryStringValue(HKCU, 'Environment', 'Path', Before) then begin
    Path := PathWithout();
    if Path <> Before then RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Path);
  end;
  if RegQueryStringValue(HKCU, RunKey, 'Island', Start) and (Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(Start)) > 0) then
    RegDeleteValue(HKCU, RunKey, 'Island');
  if not UninstallSilent() and DirExists(ExpandConstant('{userappdata}\Island')) then
    if MsgBox('Should your settings, the history and the list of files on the shelf go too? The files themselves stay where they are.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(ExpandConstant('{userappdata}\Island'), True, True, True);
end;
