#define MyAppName "Zaslop"
; Sentinel default: CI injects the real version from Cargo.toml at build time via
;   powershell -File packaging/windows/get-app-runtime.ps1
;   iscc /DMyAppVersion=<version> /DMyAppNumericVersion=<numeric-version> packaging/windows/installer.iss
; A local build without that flag intentionally gets 0.0.0 instead of a stale version.
#ifndef MyAppVersion
#define MyAppVersion "0.0.0"
#endif
#ifndef MyAppNumericVersion
#define MyAppNumericVersion MyAppVersion
#endif
#define MyAppPublisher "Zaslop"
#define MyAppURL "https://github.com/hian699/zaslop"
#define MyAppExeName "zaslop.exe"

[Setup]
AppId={{7C4B9E21-5A8D-4F32-B6E1-9D2A8C4F3E17}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\..\dist
OutputBaseFilename=zaslop-setup-windows-x86_64
SetupIconFile=..\..\src\assets\app_icon.ico
; Use standard ZIP/DEFLATE non-solid packaging instead of solid LZMA2 streams and
; embed complete PE VersionInfo metadata so unsigned Inno Setup installers do not
; trigger Microsoft Defender ML Trojan false positives (#58).
Compression=zip/9
SolidCompression=no
SignedUninstaller=no
VersionInfoVersion={#MyAppNumericVersion}.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=Zaslop Native Desktop Client Installer
VersionInfoTextVersion={#MyAppVersion}
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppNumericVersion}.0
VersionInfoCopyright=Copyright (C) 2026 Zaslop (MIT OR Apache-2.0)
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\WindowsAppRuntimeInstall-x64.exe"; Flags: dontcopy noencryption

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Parameters: "--gui"; WorkingDir: "{app}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Parameters: "--gui"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Parameters: "--gui"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[Code]
function HasWindowsAppRuntime: Boolean;
var
  ExitCode: Integer;
  Command: String;
begin
  Command := '-NoProfile -NonInteractive -Command "if (Get-AppxPackage -Name Microsoft.WindowsAppRuntime.2 -PackageTypeFilter Framework -ErrorAction Stop | Where-Object { $_.PackageFamilyName -eq ''Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe'' -and ($_.Architecture -eq ''X64'' -or $_.Architecture -eq ''Neutral'') -and $_.Version -ge [version]''2.6.4.0'' }) { exit 0 }; exit 1"';
  Result := False;
  if Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'), Command, '', SW_HIDE, ewWaitUntilTerminated, ExitCode) then
    Result := ExitCode = 0;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ExitCode: Integer;
begin
  Result := '';
  if HasWindowsAppRuntime then
    Exit;

  ExtractTemporaryFile('WindowsAppRuntimeInstall-x64.exe');
  if not Exec(ExpandConstant('{tmp}\WindowsAppRuntimeInstall-x64.exe'), '--quiet', '', SW_HIDE, ewWaitUntilTerminated, ExitCode) then
  begin
    Result := 'Could not start the Microsoft Windows App Runtime installer: ' + SysErrorMessage(ExitCode);
    Exit;
  end;
  Log(Format('Microsoft Windows App Runtime installer exited with %d.', [ExitCode]));
  if not HasWindowsAppRuntime then
    Result := 'Microsoft Windows App Runtime 2.6.4 or later (2.x, x64) is required. Install it from https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads and run setup again.';
end;
