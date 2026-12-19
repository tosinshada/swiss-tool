; Swiss Tool's installer, for Inno Setup 6. scripts/build-release.ps1 compiles it and passes in:
;
;   /DAppVersion=<version>   the version being released
;   /DStaged=<folder>        the folder holding the same files as the zip
;   /Sswisstool=<command>    the command that signs the installer and its uninstaller
;
; It installs for the current user only and never asks for administrator rights.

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

; For the current user only, in their own programs folder.
PrivilegesRequired=lowest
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

{ With its pages showing, Setup itself asks before closing the app. A silent install has nobody to
  ask, so it stops instead of closing the app and losing what is in it. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if WizardSilent and AppIsOpen then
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

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Settings: String;
begin
  Settings := ExpandConstant('{userappdata}\SwissTool');
  if CurUninstallStep = usUninstall then
    RemoveSettings := DirExists(Settings) and not UninstallSilent and
      (MsgBox('Remove your Swiss Tool settings too?' + #13#10#13#10 +
        'These are your favourites, recent tools, theme and other choices. ' +
        'The portable version of Swiss Tool uses the same settings. ' +
        'Select No to keep them.',
        mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES)
  else if (CurUninstallStep = usPostUninstall) and RemoveSettings then
    DelTree(Settings, True, True, True);
end;
