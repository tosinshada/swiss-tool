; Swiss Tool's installer, for Inno Setup 6. scripts/build-release.ps1 compiles it and passes in:
;
;   /DAppVersion=<version>   the version being released
;   /DStaged=<folder>        the folder holding the same files as the zip
;   /Sswisstool=<command>    the command that signs the installer and its uninstaller
;
; It asks whether to install for all users, which needs administrator rights, or for the current user
; only, which does not.

#ifndef AppVersion
  #error AppVersion is not set; build the installer with scripts/build-release.ps1
#endif
#ifndef Staged
  #error Staged is not set; build the installer with scripts/build-release.ps1
#endif

[Setup]
; Identifies Swiss Tool to Windows. Never change it: a new version finds the old one by it.
AppId={{1B0ADC55-648F-4C49-BE37-1F8D2FF3954A}
AppName=Swiss Tool
AppVersion={#AppVersion}
AppVerName=Swiss Tool {#AppVersion}
AppPublisher=Tosin Shada
AppPublisherURL=https://github.com/tosinshada/swiss-tool
AppSupportURL=https://github.com/tosinshada/swiss-tool/issues
AppUpdatesURL=https://github.com/tosinshada/swiss-tool/releases
AppCopyright=Copyright (c) 2026 Tosin Shada
VersionInfoVersion={#AppVersion}
VersionInfoDescription=Swiss Tool installer

; Ask who to install for, before anything else: all users (the default) in Program Files, or the
; current user only in their own programs folder. {autopf}, {autoprograms} and {autodesktop} follow
; the choice. An upgrade keeps the earlier choice and does not ask. /ALLUSERS or /CURRENTUSER
; answers for a silent install.
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\Swiss Tool
DisableProgramGroupPage=yes

; 64-bit x64 Windows 11, the only system this version supports.
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0.22000

; When the app is open, ask to close it. The last page offers to open it again.
CloseApplications=yes
RestartApplications=no

SetupIconFile=..\assets\logo\swiss-tool.ico
UninstallDisplayIcon={app}\SwissTool.exe
UninstallDisplayName=Swiss Tool
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes

SignTool=swisstool
SignedUninstaller=yes

[Messages]
; Windows lists the open app by its description, so say which app that is.
ApplicationsFound=Swiss Tool is open and has to close before it can be replaced. Windows lists it here by its description. Anything you have typed or opened in it will be lost when it closes.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Staged}\SwissTool.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Staged}\README.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Staged}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Staged}\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Staged}\SwissTool-signing.cer"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Swiss Tool"; Filename: "{app}\SwissTool.exe"
Name: "{autodesktop}\Swiss Tool"; Filename: "{app}\SwissTool.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\SwissTool.exe"; Description: "{cm:LaunchProgram,Swiss Tool}"; Flags: nowait postinstall skipifsilent

[Code]
var
  RemoveSettings: Boolean;

{ Windows keeps a running .exe locked, so if the installed one can't be opened for writing, the
  app is open. }
function AppIsOpen: Boolean;
var
  Path: String;
  Stream: TFileStream;
begin
  Result := False;
  Path := ExpandConstant('{app}\SwissTool.exe');
  if not FileExists(Path) then
    Exit;
  try
    Stream := TFileStream.Create(Path, fmOpenReadWrite or fmShareDenyNone);
    Stream.Free;
  except
    Result := True;
  end;
end;

{ Whether files can be created in Folder, or Folder itself created if it does not exist yet. Tries it
  in the closest folder that exists, and leaves nothing behind. }
function CanWriteTo(Folder: String): Boolean;
var
  Existing, Probe: String;
begin
  Folder := RemoveBackslashUnlessRoot(Folder);
  Existing := Folder;
  while not DirExists(Existing) and (ExtractFileDir(Existing) <> Existing) do
    Existing := ExtractFileDir(Existing);
  Result := True;
  if not DirExists(Existing) then
    Exit; { No such drive, or not a full path: Setup says so itself. }
  Probe := GenerateUniqueName(Existing, '.tmp');
  if Existing = Folder then
  begin
    Result := SaveStringToFile(Probe, '', False);
    DeleteFile(Probe);
  end
  else
  begin
    Result := CreateDir(Probe);
    RemoveDir(Probe);
  end;
end;

{ Why Swiss Tool can't go in the chosen folder, or '' if it can. Installing for the current user only
  has no administrator rights, so Windows refuses folders such as Program Files. }
function FolderProblem: String;
begin
  Result := '';
  if not IsAdminInstallMode and not CanWriteTo(WizardDirValue) then
    Result := 'Swiss Tool is being installed for you only, so it can''t be put in this folder, ' +
      'which needs administrator rights:' + #13#10#13#10 + WizardDirValue + #13#10#13#10 +
      'To install it there, run this installer again and choose to install for all users. ' +
      'If Swiss Tool is already installed, uninstall it first.';
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Problem: String;
begin
  Result := True;
  if CurPageID <> wpSelectDir then
    Exit;
  Problem := FolderProblem;
  if Problem <> '' then
  begin
    Result := False;
    SuppressibleMsgBox(Problem + #13#10#13#10 + 'Otherwise, choose another folder.',
      mbError, MB_OK, IDOK);
  end;
end;

{ An upgrade skips the folder page, so the folder is checked again here.

  With its pages showing, Setup itself asks before closing the app. A silent install has nobody to
  ask, so it stops instead of closing the app and losing what is in it. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := FolderProblem;
  if (Result = '') and WizardSilent and AppIsOpen then
    Result := 'Swiss Tool is open. Close it and run the installer again.';
end;

{ Nothing is removed while the app is open, so it is never left partly removed. }
function InitializeUninstall: Boolean;
begin
  Result := True;
  while Result and AppIsOpen do
  begin
    if UninstallSilent then
    begin
      Log('Swiss Tool is open, so nothing was removed.');
      Result := False;
    end
    else
      Result := MsgBox('Swiss Tool is open. Close it, then select Retry to uninstall it.',
        mbError, MB_RETRYCANCEL) = IDRETRY;
  end;
end;

{ Settings belong to each person. Uninstalling for all users can run as an administrator other than
  the person who is signed in, so the question names the account whose settings it would remove. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Settings: String;
begin
  Settings := ExpandConstant('{userappdata}\SwissTool');
  if CurUninstallStep = usUninstall then
    RemoveSettings := DirExists(Settings) and not UninstallSilent and
      (MsgBox('Remove the Swiss Tool settings of ' + GetUserNameString + ' too?' + #13#10#13#10 +
        'These are the favourites, recent tools, theme and other choices of that account only. ' +
        'The portable version of Swiss Tool uses the same settings. ' +
        'Select No to keep them.',
        mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES)
  else if (CurUninstallStep = usPostUninstall) and RemoveSettings then
    DelTree(Settings, True, True, True);
end;
