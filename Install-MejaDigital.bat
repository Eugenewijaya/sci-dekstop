@echo off
setlocal EnableExtensions
chcp 65001 >nul
title Pemasangan Meja Digital — Star Champs Indonesia

echo ================================================================
echo   Meja Digital v2.2 — Star Champs Indonesia
echo   Pemasangan Otomatis Windows (Tanpa Admin / Tanpa UAC)
echo ================================================================
echo.

set "LOCAL_SETUP=%~dp0MejaDigital-StarChamps-Setup.exe"
set "DOCS_SETUP=%~dp0docs\downloads\MejaDigital-StarChamps-Setup.exe"

if exist "%LOCAL_SETUP%" (
    echo [OK] Menjalankan installer lokal: %LOCAL_SETUP%
    start "" /wait "%LOCAL_SETUP%"
    goto :done
)

if exist "%DOCS_SETUP%" (
    echo [OK] Menjalankan installer lokal: %DOCS_SETUP%
    start "" /wait "%DOCS_SETUP%"
    goto :done
)

echo [INFO] Mengunduh dan memasang Meja Digital versi terbaru dari GitHub Pages...
echo        Data papan lama di %%LOCALAPPDATA%%\MejaDigital\data tetap aman.
echo.
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://eugenewijaya.github.io/sci-dekstop/install.ps1 | iex"
if errorlevel 1 (
    echo.
    echo [GAGAL] Pemasangan tidak selesai. Pastikan koneksi internet aktif
    echo         atau unduh installer manual di:
    echo         https://eugenewijaya.github.io/sci-dekstop/
    echo.
    pause
    exit /b 1
)

:done
echo.
echo [SELESAI] Meja Digital — Star Champs Indonesia siap digunakan!
timeout /t 4 >nul
exit /b 0
