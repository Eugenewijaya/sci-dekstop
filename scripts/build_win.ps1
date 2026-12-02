# Build, Package, Install & Apply Script — Meja Digital v2.3 Star Champs Indonesia (Windows)
# Permanent Desktop Wallpaper Window + Clean Polaroids + Adjustable Widget Positions + Media & Synced Lyrics + Inno Setup Installer
# Preserves %LOCALAPPDATA%\MejaDigital\data\state.json, photos/ and lyrics_cache/ across upgrades!
$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
Set-Location $RootDir

# Use clean PATH free of WinLibs mingw64 gcc (which breaks on spaces in user profile path)
$DlltoolDir = "$env:USERPROFILE\.mingw-dlltool"
$CleanPath = ($env:PATH -split ';' | Where-Object { $_ -and ($_ -notmatch 'WinLibs|mingw64') }) -join ';'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$DlltoolDir;$CleanPath"
$TargetDir = "C:\Users\SM Specialist\.cargo-target-meja-digital"
$env:CARGO_TARGET_DIR = $TargetDir

Write-Host "[1/6] Menjalankan unit test (cargo test --offline)..." -ForegroundColor Cyan
cargo test --offline
if ($LASTEXITCODE -ne 0) { throw "cargo test gagal dengan exit code $LASTEXITCODE" }

Write-Host "[2/6] Kompilasi release native Rust + Slint Software Renderer (v2.3)..." -ForegroundColor Cyan
cargo build --release --offline
if ($LASTEXITCODE -ne 0) { throw "cargo build --release gagal dengan exit code $LASTEXITCODE" }

$ReleaseExe = Join-Path $TargetDir "release\meja-digital.exe"

# [3/6] Package Windows installer with Inno Setup 6 (if installed)
$IsccCandidates = @(
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
    (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"),
    (Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe")
)
$Iscc = $IsccCandidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
$IssPath = Join-Path $RootDir "scripts\installer.iss"
$SetupOut = Join-Path $RootDir "docs\downloads\MejaDigital-StarChamps-Setup.exe"
if ($Iscc -and (Test-Path $IssPath)) {
    Write-Host "[3/6] Membuat installer Windows (Inno Setup 6)..." -ForegroundColor Cyan
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $SetupOut) | Out-Null
    & $Iscc /Q $IssPath
    if ($LASTEXITCODE -ne 0) { throw "ISCC gagal dengan exit code $LASTEXITCODE" }
    if (Test-Path $SetupOut) {
        $setupMB = [math]::Round((Get-Item $SetupOut).Length / 1MB, 2)
        Write-Host "      Installer siap: $SetupOut (${setupMB} MB)" -ForegroundColor DarkGreen
    } else {
        throw "Installer tidak ditemukan di $SetupOut setelah ISCC selesai."
    }
} else {
    Write-Host "[3/6] Inno Setup 6 tidak ditemukan - lewati pembuatan installer." -ForegroundColor Yellow
}

$InstallDir = Join-Path $env:LOCALAPPDATA "MejaDigital"
$DataDir = Join-Path $InstallDir "data"
$ExeDest = Join-Path $InstallDir "MejaDigital.exe"
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null

# NEVER delete or overwrite %LOCALAPPDATA%\MejaDigital\data\state.json!
$StatePath = Join-Path $DataDir "state.json"
if (Test-Path $StatePath) {
    Write-Host "      Data pengguna terdeteksi di $StatePath (dipertahankan 100% aman)." -ForegroundColor DarkGreen
}

Write-Host "[4/6] Menghentikan instance lama (jika ada) & menyalin biner baru..." -ForegroundColor Cyan
Get-Process -Name "MejaDigital", "meja-digital" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 500

Copy-Item -Force $ReleaseExe $ExeDest

# Create / Update Start Menu & Desktop Shortcuts
Write-Host "[5/6] Membuat pintasan Start Menu, Desktop & Startup Windows..." -ForegroundColor Cyan
$WshShell = New-Object -ComObject WScript.Shell

$StartMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$StartShortcutPath = Join-Path $StartMenu "Meja Digital - Star Champs.lnk"
$StartShortcut = $WshShell.CreateShortcut($StartShortcutPath)
$StartShortcut.TargetPath = $ExeDest
$StartShortcut.WorkingDirectory = $InstallDir
$StartShortcut.Description = "Meja Digital v2.3 - Star Champs Indonesia (Permanent Desktop Wallpaper + Layout Position Editor)"
$StartShortcut.Save()

$DesktopDir = [Environment]::GetFolderPath("Desktop")
if ($DesktopDir -and (Test-Path $DesktopDir)) {
    $DesktopShortcutPath = Join-Path $DesktopDir "Meja Digital - Star Champs.lnk"
    $DesktopShortcut = $WshShell.CreateShortcut($DesktopShortcutPath)
    $DesktopShortcut.TargetPath = $ExeDest
    $DesktopShortcut.WorkingDirectory = $InstallDir
    $DesktopShortcut.Description = "Meja Digital v2.3 - Star Champs Indonesia"
    $DesktopShortcut.Save()
}

# Ensure Windows Startup registry entry is properly quoted for paths with spaces
Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "MejaDigitalStarChamps" -Value "`"$ExeDest`""

Write-Host "[6/6] Menjalankan Meja Digital v2.3 secara persisten & audit RAM..." -ForegroundColor Cyan
Start-Process "explorer.exe" -ArgumentList "`"$ExeDest`""
Start-Sleep -Seconds 3

$proc = Get-Process -Name "MejaDigital" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($proc) {
    $ramMB = [math]::Round($proc.WorkingSet64 / 1MB, 2)
    Write-Host "BERHASIL! PID=$($proc.Id) | Working Set RAM = ${ramMB} MB (Target < 100 MB)" -ForegroundColor Green
} else {
    Write-Error "Aplikasi MejaDigital gagal berjalan. Jalankan '$ExeDest' dari terminal untuk melihat galat."
}
