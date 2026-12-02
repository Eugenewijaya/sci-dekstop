<#
.SYNOPSIS
    Installer 1-Baris untuk Meja Digital v2.2 — Star Champs Indonesia (Windows 10/11 64-bit)
.DESCRIPTION
    Jalankan langsung dari PowerShell tanpa hak Administrator:
        irm https://eugenewijaya.github.io/sci-dekstop/install.ps1 | iex

    Skrip ini akan:
    1. Mengunduh MejaDigital-StarChamps-Setup.exe terbaru dari GitHub Pages (dengan fallback GitHub Releases).
    2. Menjaga seluruh data papan lama (%LOCALAPPDATA%\MejaDigital\data\state.json, foto, cache lirik).
    3. Memasang Meja Digital ke %LOCALAPPDATA%\MejaDigital beserta pintasan Desktop, Start Menu & Windows Startup.
    4. Langsung menjalankan Meja Digital sebagai wallpaper desktop permanen.
#>

$ErrorActionPreference = "Stop"

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
} catch {
    # PowerShell 7+ already enforces modern TLS defaults
}

$AppTitle      = "Meja Digital v2.2 — Star Champs Indonesia"
$InstallDir    = Join-Path $env:LOCALAPPDATA "MejaDigital"
$DataDir       = Join-Path $InstallDir "data"
$ExePath       = Join-Path $InstallDir "MejaDigital.exe"
$TempInstaller = Join-Path $env:TEMP "MejaDigital-StarChamps-Setup.exe"

$DownloadUrls = @(
    "https://eugenewijaya.github.io/sci-dekstop/downloads/MejaDigital-StarChamps-Setup.exe",
    "https://github.com/Eugenewijaya/sci-dekstop/releases/latest/download/MejaDigital-StarChamps-Setup.exe"
)

Write-Host ""
Write-Host "============================================================" -ForegroundColor Yellow
Write-Host "  $AppTitle" -ForegroundColor Green
Write-Host "  Pemasangan Cepat Windows (Tanpa Admin / Tanpa UAC)" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Yellow
Write-Host ""

# 1. Preserve existing user data
$StateFile = Join-Path $DataDir "state.json"
if (Test-Path $StateFile) {
    Write-Host "[1/4] Data pengguna ditemukan di $StateFile (dipertahankan 100% aman)." -ForegroundColor Green
} else {
    Write-Host "[1/4] Menyiapkan direktori lokal $InstallDir ..." -ForegroundColor Cyan
}

# 2. Download official installer
Write-Host "[2/4] Mengunduh MejaDigital-StarChamps-Setup.exe ..." -ForegroundColor Cyan
if (Test-Path $TempInstaller) {
    Remove-Item -Force $TempInstaller -ErrorAction SilentlyContinue
}

$Downloaded = $false
foreach ($Url in $DownloadUrls) {
    try {
        Write-Host "      Sumber: $Url" -ForegroundColor DarkGray
        Invoke-WebRequest -Uri $Url -OutFile $TempInstaller -UseBasicParsing -TimeoutSec 60
        if ((Test-Path $TempInstaller) -and ((Get-Item $TempInstaller).Length -gt 200000)) {
            $SizeMB = [math]::Round((Get-Item $TempInstaller).Length / 1MB, 2)
            Write-Host "      Unduhan selesai (${SizeMB} MB)." -ForegroundColor Green
            $Downloaded = $true
            break
        }
    } catch {
        Write-Host "      Gagal dari sumber ini, mencoba cadangan..." -ForegroundColor DarkYellow
    }
}

if (-not $Downloaded) {
    throw "Gagal mengunduh MejaDigital-StarChamps-Setup.exe. Periksa koneksi internet Anda atau unduh manual di https://eugenewijaya.github.io/sci-dekstop/"
}

# 3. Stop any active Meja Digital process cleanly & run silent user-level installer
Write-Host "[3/4] Memasang ke $InstallDir (pintasan Desktop, Start Menu & Startup)..." -ForegroundColor Cyan
Get-Process -Name "MejaDigital", "meja-digital" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 450

$InstallArgs = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /TASKS="desktopicon,startup"'
$SetupProc = Start-Process -FilePath $TempInstaller -ArgumentList $InstallArgs -Wait -PassThru

if ($SetupProc.ExitCode -ne 0) {
    throw "Installer selesai dengan kode galat $($SetupProc.ExitCode)."
}

if (-not (Test-Path $ExePath)) {
    throw "Berkas terpasang tidak ditemukan di $ExePath."
}

# Ensure Windows Startup registry entry is properly quoted for paths with spaces
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "MejaDigitalStarChamps" -Value "`"$ExePath`""

# Ensure Desktop & Start Menu shortcuts exist
try {
    $WshShell = New-Object -ComObject WScript.Shell
    $StartMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
    $StartLnk = Join-Path $StartMenu "Meja Digital - Star Champs.lnk"
    if (-not (Test-Path $StartLnk)) {
        $Sc = $WshShell.CreateShortcut($StartLnk)
        $Sc.TargetPath = $ExePath
        $Sc.WorkingDirectory = $InstallDir
        $Sc.Description = $AppTitle
        $Sc.Save()
    }
    $DesktopDir = [Environment]::GetFolderPath("Desktop")
    if ($DesktopDir -and (Test-Path $DesktopDir)) {
        $DeskLnk = Join-Path $DesktopDir "Meja Digital - Star Champs.lnk"
        if (-not (Test-Path $DeskLnk)) {
            $Dc = $WshShell.CreateShortcut($DeskLnk)
            $Dc.TargetPath = $ExePath
            $Dc.WorkingDirectory = $InstallDir
            $Dc.Description = $AppTitle
            $Dc.Save()
        }
    }
} catch {
    # Shortcuts already created by Inno Setup
}

# Clean up temporary installer
Remove-Item -Force $TempInstaller -ErrorAction SilentlyContinue

# 4. Launch Meja Digital cleanly via explorer.exe (detached in user Session)
Write-Host "[4/4] Menjalankan Meja Digital sebagai wallpaper desktop permanen..." -ForegroundColor Cyan
Start-Process "explorer.exe" -ArgumentList "`"$ExePath`""
Start-Sleep -Seconds 3

$LiveProc = Get-Process -Name "MejaDigital" -ErrorAction SilentlyContinue | Select-Object -First 1
Write-Host ""
if ($LiveProc) {
    $RamMB = [math]::Round($LiveProc.WorkingSet64 / 1MB, 2)
    Write-Host "BERHASIL TERPASANG!" -ForegroundColor Green
    Write-Host "  Lokasi   : $ExePath" -ForegroundColor White
    Write-Host "  Data     : $DataDir" -ForegroundColor White
    Write-Host "  Status   : Aktif (PID $($LiveProc.Id) | RAM ${RamMB} MB)" -ForegroundColor Green
    Write-Host "  Startup  : Aktif otomatis tiap Windows menyala" -ForegroundColor White
    Write-Host "  Bantuan  : Klik ikon Meja Digital di System Tray (pojok kanan bawah)" -ForegroundColor Gray
} else {
    Write-Host "Pemasangan selesai di $ExePath." -ForegroundColor Green
    Write-Host "Klik pintasan 'Meja Digital - Star Champs' di Desktop untuk membuka." -ForegroundColor Yellow
}
Write-Host ""
