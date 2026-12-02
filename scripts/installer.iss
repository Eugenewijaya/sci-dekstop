; ============================================================================
; Meja Digital v2.3 — Star Champs Indonesia
; Inno Setup 6 User-Level Installer (NO Admin / NO UAC Required)
; Output: ..\docs\downloads\MejaDigital-StarChamps-Setup.exe
; ============================================================================

#define MyAppName "Meja Digital - Star Champs Indonesia"
#define MyAppShortName "Meja Digital - Star Champs"
#define MyAppVersion "2.3.0"
#define MyAppPublisher "Special Needs Center Star Champs Indonesia"
#define MyAppURL "https://eugenewijaya.github.io/sci-dekstop/"
#define MyAppExeName "MejaDigital.exe"

[Setup]
AppId={{8E9D5C4F-2A7B-4C81-9E3A-6F2C8B1D4A55}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName=Meja Digital v2.3 — Star Champs Indonesia
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL=https://github.com/Eugenewijaya/sci-dekstop
AppUpdatesURL={#MyAppURL}
DefaultDirName={localappdata}\MejaDigital
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SolidCompression=yes
Compression=lzma2/ultra64
LZMAUseSeparateProcess=yes
OutputDir=..\docs\downloads
OutputBaseFilename=MejaDigital-StarChamps-Setup
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
VersionInfoVersion=2.3.0.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=Installer Meja Digital & Star Champs Cartoon Dock

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
WelcomeLabel1=Selamat Datang di Pemasangan Meja Digital
WelcomeLabel2=Installer ini akan memasang Meja Digital v2.3 — Star Champs Indonesia langsung ke akun Windows Anda tanpa perlu hak Administrator (tanpa UAC).%n%nSeluruh data papan, catatan, dan pengaturan lama di folder data Anda akan tetap aman.%n%nKlik Next untuk melanjutkan.
FinishedHeadingLabel=Meja Digital Siap Digunakan!
FinishedLabelNoIcons=Meja Digital — Star Champs Indonesia telah terpasang di komputer Anda.
FinishedLabel=Meja Digital — Star Champs Indonesia telah terpasang. Klik Finish untuk langsung menjalankan Meja Digital sebagai wallpaper desktop permanen.

[Tasks]
Name: "desktopicon"; Description: "Buat pintasan di Desktop (Desktop Shortcut)"; GroupDescription: "Opsi Pemasangan:"
Name: "startup"; Description: "Jalankan otomatis setiap Windows menyala (Rekomendasi)"; GroupDescription: "Opsi Pemasangan:"

[Dirs]
; Keep user board state, polaroids, and offline lyrics cache safe across upgrades & uninstalls
Name: "{app}\data"; Flags: uninsneveruninstall

[Files]
Source: "C:\Users\SM Specialist\.cargo-target-meja-digital\release\meja-digital.exe"; DestDir: "{app}"; DestName: "MejaDigital.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppShortName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Comment: "Meja Digital v2.3 — Star Champs Indonesia"
Name: "{autodesktop}\{#MyAppShortName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Comment: "Meja Digital v2.3 — Star Champs Indonesia"; Tasks: desktopicon

[Registry]
; Properly quoted path for Windows Startup (handles spaces in user profile folder names)
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "MejaDigitalStarChamps"; ValueData: """{app}\{#MyAppExeName}"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Jalankan Meja Digital — Star Champs Indonesia sekarang"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent

[Code]
procedure StopRunningMejaDigital();
var
  ResultCode: Integer;
begin
  { Meja Digital intentionally blocks WM_CLOSE as a permanent wallpaper window,
    so stop any running process cleanly before replacing or removing the binary. }
  Exec('taskkill.exe', '/F /IM MejaDigital.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec('taskkill.exe', '/F /IM meja-digital.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(450);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopRunningMejaDigital();
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  StopRunningMejaDigital();
  Result := True;
end;
