# Meja Digital v2.3 — Star Champs Indonesia

**Papan kerja pegboard desktop permanen & Cartoon Liquid-Glass Dock untuk Windows 10/11** — dibuat dengan **Native Rust + Slint UI** untuk tim terapis, guru pendamping (*shadow teacher*), dan staf **Special Needs Center Star Champs Indonesia**.

> **Landing Page & Installer Resmi:** [https://eugenewijaya.github.io/sci-dekstop/](https://eugenewijaya.github.io/sci-dekstop/)
> **Repositori:** [https://github.com/Eugenewijaya/sci-dekstop](https://github.com/Eugenewijaya/sci-dekstop)

![Tampilan Meja Digital v2.3 & Star Champs Cartoon Dock](docs/assets/preview.png)

---

## Cara Pasang Tercepat (Windows 10/11 64-bit)

Tidak butuh hak Administrator (tanpa pop-up UAC), tidak perlu memasang Rust/Node.js, dan data papan lama di `%LOCALAPPDATA%\MejaDigital\data` tetap aman.

### Opsi 1 — Installer 1-Klik `.exe` (Paling Mudah)
1. Unduh [**MejaDigital-StarChamps-Setup.exe**](https://eugenewijaya.github.io/sci-dekstop/downloads/MejaDigital-StarChamps-Setup.exe) (atau klik tombol unduh di [halaman resmi](https://eugenewijaya.github.io/sci-dekstop/)).
2. Jalankan berkas tersebut → klik **Next** & **Finish** (pintasan Desktop, Start Menu, dan Windows Startup langsung disiapkan).
3. Meja Digital langsung aktif permanen di desktop dan menyala otomatis setiap Windows dinyalakan.

### Opsi 2 — Perintah 1-Baris PowerShell
Buka **Windows Terminal / PowerShell** (`Win + X` → Terminal), tempel perintah berikut lalu tekan **Enter**:

```powershell
irm https://eugenewijaya.github.io/sci-dekstop/install.ps1 | iex
```

### Opsi 3 — Klik Ganda `Install-MejaDigital.bat`
Jika Anda sudah mengunduh repositori ini, klik ganda [`Install-MejaDigital.bat`](Install-MejaDigital.bat). Skrip akan otomatis memakai installer lokal bila tersedia atau mengunduh versi terbaru lewat PowerShell.

---

## Ringkasan Fitur Utama (v2.3)

- **Atur Posisi Widget Bebas (*Live Drag-to-Move* & Nudge Presisi) *(Baru di v2.3)*:** Buka **Pengaturan → Susunan Jendela** untuk mengaktifkan **`Geser di Papan (Atur Posisi)`** (seret langsung setiap widget & Dock di papan lalu tekan `Selesai` / `Esc`), atau geser koordinat tiap widget ±16 px dengan tombol arah + **`Reset Posisi`**. Seluruh koordinat kustom tersimpan otomatis di `state.json`.
- **Foto Polaroid Estetik Bersih *(Diperbarui di v2.3)*:** Bingkai foto/GIF tampil bersih tanpa lencana `"GIF"`, tanpa pil teks bawah, dan tanpa lapisan gelap saat *hover* — klik langsung bingkai untuk memilih foto/GIF dan tulis caption secara alami.
- **Jendela Wallpaper Desktop Permanen (`HWND_BOTTOM`):** Mengisi seluruh area kerja di atas Taskbar (`SPI_GETWORKAREA`), tersembunyi dari `Alt+Tab` (`WS_EX_TOOLWINDOW`), menolak tutup tak sengaja (`Alt+F4` / `WM_CLOSE`), dan otomatis pulih dari `Win+D` (*Show Desktop*).
- **Star Champs Cartoon Liquid-Glass Dock:** Peluncur pintasan kaca buram krim hangat dengan garis tepi kartun `3px #4A2E1B`, paku keling emas, akses cepat **Musik/Lirik**, **Jurnal**, **Pengaturan**, dan pintasan kustom (`.exe`, berkas, folder, URL) dengan 3 pilihan ukuran (`Kecil`, `Sedang`, `Besar`).
- **Media Player & Lirik Sinkron Otomatis:** Terhubung langsung ke **Windows GSMTC** (*Global System Media Transport Controls*) untuk membaca judul, artis, durasi, dan kontrol Play/Pause/Prev/Next dari Spotify, YouTube, maupun browser. Lirik sinkron `.lrc` diambil otomatis dari LRCLIB (tanpa API key), disimpan ke **Cache Lokal Offline** (`%LOCALAPPDATA%\MejaDigital\data\lyrics_cache`), serta bisa dicari/diedit manual atau dimatikan total untuk mode 0-byte offline.
- **Papan Kosongan & Persistensi Anti-Reset:** Instalasi baru mulai 100% bersih tanpa data contoh. Seluruh data papan (`To-Do`, `Sticky Notes`, `Jadwal Sesi`, `Tenggat`, `Kalender & Agenda`, `Kutipan`, `Alat & Ruang`, `Jurnal Observasi`, `Polaroid`, `Dock`, `Posisi Widget`) disimpan secara atomik ke `%LOCALAPPDATA%\MejaDigital\data\state.json` (bebas konflik sinkronisasi OneDrive `Documents`) dengan `MoveFileExW` + pemulihan `.last_good`/`.bak`.
- **Panel Pengaturan 4 Tab & Privasi Lokal:** Kendali tema warna papan, visibilitas & posisi 14 komponen, skala layar (`80%–125%`), ukuran Dock, sakelar Lirik Online, akses folder data, dan pengosongan papan aman 2-klik.

---

## Ringkasan Teknis & Performa

| Parameter | Nilai Terukur |
|---|---|
| **Stack** | Native Rust + Slint UI 1.12 (`renderer-software`, tanpa WebView/Electron) |
| **Konsumsi RAM** | ~15–45 MB Working Set (batas anggaran < 100 MB) |
| **CPU Idle** | < 0.2% saat papan statis |
| **Ukuran Installer** | ~6 MB (`lzma2/ultra64`, Inno Setup 6) |
| **Lokasi Aplikasi** | `%LOCALAPPDATA%\MejaDigital\MejaDigital.exe` |
| **Lokasi Data Lokal** | `%LOCALAPPDATA%\MejaDigital\data\` (`state.json`, `photos/`, `lyrics_cache/`) |
| **Cara Keluar / Pengaturan** | Klik kanan ikon Meja Digital di **System Tray** (pojok kanan bawah) |

---

## Struktur Proyek

```text
.
├── src/
│   ├── main.rs               # Event loop Slint, timer 1 detik, koneksi UI <-> state & media
│   ├── state.rs              # Skema state mejaDigital.v2 (#[serde(default)])
│   ├── storage.rs            # Penyimpanan atomik Win32 MoveFileExW + backup .last_good/.bak
│   ├── media.rs              # Resizer foto Polaroid/Wallpaper, decoder GIF terbatas, lonceng timer
│   ├── now_playing.rs        # Layanan Windows GSMTC (Now Playing + Play/Pause/Next/Prev)
│   ├── lyrics.rs             # Parser .lrc, pencari LRCLIB WinHTTP, dan cache lirik offline lokal
│   ├── tray.rs               # Ikon & menu System Tray Windows (6 aksi cepat)
│   └── platform/             # Penjangkaran HWND_BOTTOM, WorkArea & anti-Win+D (windows.rs / macos.rs)
├── ui/                       # Antarmuka Slint (14 widget papan + 7 modal interaktif)
├── assets/                   # Logo resmi Star Champs, font lokal (.ttf), dan vektor (.svg)
├── scripts/
│   ├── build_win.ps1         # Uji unit, build release, paket Inno Setup, dan pasang lokal
│   └── installer.iss         # Skrip Inno Setup 6 (user-level, tanpa UAC)
├── docs/                     # Landing page GitHub Pages, install.ps1, dan unduhan installer
├── .github/workflows/        # GitHub Actions otomatis ke GitHub Pages
├── Install-MejaDigital.bat   # Wrapper klik ganda untuk pengguna Windows
└── PRD.md                    # Spesifikasi lengkap produk v2.2
```

---

## Membangun dari Kode Sumber (Developer)

Prasyarat: **Rust (toolchain `x86_64-pc-windows-gnu` atau `msvc`)** dan opsional **Inno Setup 6** (`ISCC.exe`) untuk membangun installer `.exe`.

```powershell
# Jalankan seluruh unit test
cargo test

# Kompilasi release, bangun installer docs\downloads\MejaDigital-StarChamps-Setup.exe,
# lalu pasang & jalankan lokal di %LOCALAPPDATA%\MejaDigital
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build_win.ps1
```

---

## English Overview

**Meja Digital v2.3** is a lightweight, native Rust + Slint permanent interactive desktop wallpaper pegboard and Cartoon Liquid-Glass Dock built for **Special Needs Center Star Champs Indonesia** on Windows 10/11 (64-bit).

- **Footprint:** ~15–45 MB RAM, < 0.2% idle CPU, zero WebView/Electron runtime.
- **Clean Polaroids & Adjustable Layout (v2.3):** Aesthetic clutter-free Polaroid frames (silent animated GIF support, no badges or hover overlays) plus full live drag-to-move positioning and ±16px precision controls in Settings.
- **Desktop Persistence:** Anchored at `HWND_BOTTOM` inside `SPI_GETWORKAREA` (`WS_EX_TOOLWINDOW`), immune to accidental `Alt+F4` and auto-restoring from `Win+D`.
- **Zero-Reset Local Storage:** Atomic Win32 `MoveFileExW` saves to `%LOCALAPPDATA%\MejaDigital\data\state.json` (outside OneDrive sync locks).
- **Live Media & Synced Lyrics:** Reads Windows GSMTC media sessions (Spotify, YouTube, browsers), fetches synced `.lrc` lyrics via LRCLIB with local offline caching (and a toggle for strict 0-byte offline mode).
- **1-Click Install (No Admin/UAC):** Download [MejaDigital-StarChamps-Setup.exe](https://eugenewijaya.github.io/sci-dekstop/downloads/MejaDigital-StarChamps-Setup.exe) or run `irm https://eugenewijaya.github.io/sci-dekstop/install.ps1 | iex`.

Lihat dokumentasi spesifikasi lengkap di [PRD.md](PRD.md) dan arsitektur desain di [DESIGN.md](DESIGN.md).
