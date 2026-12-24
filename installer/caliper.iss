; Caliper's Windows setup, for Inno Setup 6.6 or newer.
; Build it with installer\package.ps1, which passes the version, the folders and
; the texts.
;
;   setup.exe /VERYSILENT /DIR="X:\Folder"            without questions
;   unins000.exe /VERYSILENT                          keeps the data
;   unins000.exe /VERYSILENT /DELETEDATA              deletes the data too

#ifndef AppVersion
  #error Run installer\package.ps1 instead of compiling this file directly.
#endif

; A check of the setup passes another name and id, to stay apart from an
; installed copy.
#ifndef AppName
  #define AppName "Caliper"
#endif
; Never change this: it is how a newer setup finds and updates an older one.
#ifndef AppGuid
  #define AppGuid "0F9A5C1E-6B7D-4C52-9E38-2D41B7C6A8F3"
#endif
#define AppPublisher "SanX4"
#define AppUrl "https://github.com/SanX4/Caliper"
#define AppExe "caliper.exe"
#define CliExe "caliper-cli.exe"
#define Repo ".."
; Pass /DWizardLook="modern light" (or dark) to preview the other appearance.
#ifndef WizardLook
  #define WizardLook "modern dynamic"
#endif
#define SidePictures "images\wizard-202.png,images\wizard-269.png,images\wizard-336.png,images\wizard-430.png,images\wizard-534.png"
#define SmallPictures "images\wizard-small-58.png,images\wizard-small-77.png,images\wizard-small-97.png,images\wizard-small-124.png,images\wizard-small-159.png"

[Setup]
AppId={{{#AppGuid}}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}/issues
AppUpdatesURL={#AppUrl}/releases
AppCopyright=Copyright (c) 2026 {#AppPublisher}. GPL-3.0-only.
VersionInfoVersion={#AppVersion}
VersionInfoCompany={#AppPublisher}
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}

; For one person, without administrator rights: tasks belong to a person too.
PrivilegesRequired=lowest
DefaultDirName={code:DefaultFolder}
; Ask where to install every time, also when updating, with the folder used
; before filled in.
DisableDirPage=no
DirExistsWarning=no
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763

; Look. "dynamic" follows the Windows light or dark setting. Dark mode has its
; own picture settings: without them it shows Inno Setup's default pictures.
WizardStyle={#WizardLook}
DisableWelcomePage=no
WizardImageFile={#SidePictures}
WizardImageFileDynamicDark={#SidePictures}
WizardImageBackColor=#0a1426
WizardImageBackColorDynamicDark=#0a1426
WizardSmallImageFile={#SmallPictures}
WizardSmallImageFileDynamicDark={#SmallPictures}
; Keeps the icon's rounded corners see-through.
WizardSmallImageBackColor=none
WizardSmallImageBackColorDynamicDark=none
SetupIconFile={#Repo}\src-tauri\icons\icon.ico
LicenseFile={#Repo}\LICENSE
ShowLanguageDialog=yes

UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}
; The [Code] below closes the app itself, and lets AI apps go on.
CloseApplications=no

Compression=lzma2/ultra64
SolidCompression=yes
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
; The licence once more, marked as written from left to right.
Name: "farsi"; MessagesFile: "Farsi.isl"; LicenseFile: "{#LicenseLtr}"

; From the app's own translations.
#include WordsFile

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
Type: files; Name: "{app}\THIRD-PARTY-NOTICES"

[Files]
Source: "{#SourceDir}\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\{#CliExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\README.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:setup_run}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\*.exe.old*"
; Also when the folder was there before Setup.
Type: dirifempty; Name: "{app}"

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\';
  OwnKey = UninstallKey + '{{#AppGuid}}_is1';
  // Setups up to 0.2.0 were made with another tool and used this one.
  FormerKey = UninstallKey + '{#AppName}';

var
  Aside: String;
  Finished: Boolean;

function SameFolder(A, B: String): Boolean;
begin
  Result := CompareText(RemoveBackslashUnlessRoot(A), RemoveBackslashUnlessRoot(B)) = 0;
end;

function DefaultFolder(Param: String): String;
begin
  if not RegQueryStringValue(HKCU, FormerKey, 'InstallLocation', Result) then
    Result := ExpandConstant('{autopf}\{#AppName}');
end;

// Asks a running app to leave. It answers when its data is safe.
function AskToQuit(Exe: String): Boolean;
var
  Code: Integer;
begin
  Result := Exec(Exe, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Folder, Uninstaller: String;
  Code: Integer;
begin
  Result := '';
  // The new program asks, wherever the running one is.
  ExtractTemporaryFile('{#AppExe}');
  while not AskToQuit(ExpandConstant('{tmp}\{#AppExe}')) do
    if SuppressibleMsgBox(CustomMessage('setup_running'), mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY then begin
      Result := CustomMessage('setup_running');
      Exit;
    end;
  // When an update goes to another folder, the copy in the old one is removed
  // first. That leaves the tasks where they are.
  if RegQueryStringValue(HKCU, OwnKey, 'Inno Setup: App Path', Folder) and
     not SameFolder(Folder, ExpandConstant('{app}')) and
     RegQueryStringValue(HKCU, OwnKey, 'UninstallString', Uninstaller) then
    Exec(RemoveQuotes(Uninstaller), '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if RegQueryStringValue(HKCU, FormerKey, 'InstallLocation', Folder) and
     not SameFolder(Folder, ExpandConstant('{app}')) then
    Exec(AddBackslash(Folder) + 'uninstall.exe', '/S', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

// AI apps keep the command line program running for days. Windows lets a
// running program be renamed: it goes on, sees the new one in its old place and
// hands its connection over. The app deletes the old file when it next starts.
procedure MoveAside(Name: String);
var
  Path: String;
begin
  Path := ExpandConstant('{app}\') + Name;
  if FileExists(Path) and not DeleteFile(Path) then
    RenameFile(Path, Path + '.old' + Aside);
end;

procedure PutBack(Name: String);
var
  Path: String;
begin
  Path := ExpandConstant('{app}\') + Name;
  if FileExists(Path + '.old' + Aside) and not FileExists(Path) then
    RenameFile(Path + '.old' + Aside, Path);
end;

function HasWebView: Boolean;
var
  Key, Version: String;
begin
  Key := 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  Result := (RegQueryStringValue(HKLM32, Key, 'pv', Version) or RegQueryStringValue(HKCU, Key, 'pv', Version)) and
    (Version <> '') and (Version <> '0.0.0.0');
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Folder: String;
  Code: Integer;
begin
  if Step = ssInstall then begin
    Aside := GetDateTimeString('yyyymmddhhnnss', #0, #0);
    MoveAside('{#CliExe}');
    MoveAside('{#AppExe}');
  end;
  if Step = ssPostInstall then begin
    Finished := True;
    // An AI may have opened the old one again meanwhile.
    AskToQuit(ExpandConstant('{app}\{#AppExe}'));
    if RegQueryStringValue(HKCU, FormerKey, 'InstallLocation', Folder) and SameFolder(Folder, ExpandConstant('{app}')) then begin
      DeleteFile(ExpandConstant('{app}\uninstall.exe'));
      RegDeleteKeyIncludingSubkeys(HKCU, FormerKey);
    end;
    if not HasWebView then
      if SuppressibleMsgBox(CustomMessage('setup_webview'), mbConfirmation, MB_YESNO, IDNO) = IDYES then
        ShellExec('open', 'https://developer.microsoft.com/microsoft-edge/webview2/consumer/', '', '', SW_SHOWNORMAL, ewNoWait, Code);
  end;
end;

procedure DeinitializeSetup;
begin
  if (Aside <> '') and not Finished then begin
    PutBack('{#CliExe}');
    PutBack('{#AppExe}');
  end;
end;

function DeletesData: Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), '/DELETEDATA') = 0 then
      Result := True;
  if not Result and not UninstallSilent then
    case TaskDialogMsgBox(CustomMessage('setup_data_title'), CustomMessage('setup_data_keep'), mbConfirmation,
      MB_YESNOCANCEL, [CustomMessage('setup_data_yes'), CustomMessage('setup_data_no')], 0) of
      IDYES: Result := False;
      IDNO: Result := True;
    else
      Abort;
    end;
end;

// The app itself takes away what it has left outside its folder.
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Exe, Way: String;
  Code: Integer;
begin
  if Step <> usUninstall then
    Exit;
  Way := '--uninstall';
  if DeletesData then
    Way := '--uninstall-with-data';
  Exe := ExpandConstant('{app}\{#AppExe}');
  while FileExists(Exe) and not (Exec(Exe, Way, '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0)) do
    if SuppressibleMsgBox(CustomMessage('setup_running'), mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY then
      Abort;
end;
