; win2ap per-user installer — compile with /DMyAppVersion=x.y.z
#ifndef MyAppVersion
  #define MyAppVersion "0.0.0-dev"
#endif

#define MyAppName "win2ap"
#define MyAppPublisher "win2ap contributors"
#define MyAppURL "https://github.com/nicolasstelter/win2ap"
#define MyAppExeName "win2ap.exe"

[Setup]
AppId={{A7E2F9C4-1B3D-4E8A-9F0C-2D6E5A8B1C4F}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={localappdata}\Programs\win2ap
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=win2ap-{#MyAppVersion}-x64-setup
SetupIconFile=..\crates\win2ap\assets\tray.ico
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UsePreviousAppDir=yes
CloseApplications=force
CloseApplicationsFilter={#MyAppExeName}
LicenseFile=..\dist\staging\LICENSE
InfoAfterFile=..\dist\staging\SOURCE_OFFER.txt
UninstallDisplayIcon={app}\{#MyAppExeName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional icons:"; Flags: checkedonce
Name: "vbcable"; Description: "Install &VB-Audio Virtual Cable (recommended; separate driver, Administrator approval)"; GroupDescription: "Optional components:"; Flags: checkedonce

[Files]
Source: "..\dist\staging\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\staging\scripts\*"; DestDir: "{app}\scripts"; Flags: ignoreversion recursesubdirs
Source: "..\dist\staging\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\staging\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\staging\SOURCE_OFFER.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\staging\GPL-3.0.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\staging\thirdparty\VBCABLE_Setup_x64.exe"; DestDir: "{tmp}"; DestName: "VBCABLE_Setup_x64.exe"; Flags: deleteafterinstall; Tasks: vbcable

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{tmp}\VBCABLE_Setup_x64.exe"; Description: "Install VB-Audio Virtual Cable"; StatusMsg: "Installing VB-Audio Virtual Cable..."; Flags: postinstall skipifsilent runasadmin; Tasks: vbcable
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'win2ap');
end;