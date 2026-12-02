# Product Requirements Document (PRD) — Meja Digital v2.3
**Edisi Star Champs Permanent Interactive Desktop Wallpaper, Clean Polaroids, Adjustable Widget Layout (Live Drag-to-Move), Cartoon Liquid-Glass Dock, Media Player + Auto Synced Lyrics & Easy Windows Installer**

| Atribut Dokumen | Detail |
|---|---|
| **Nama Produk** | Meja Digital — Star Champs Indonesia |
| **Versi Dokumen & Skema** | `v2.3` (`SCHEMA_VERSION = "mejaDigital.v2"`, kompatibel penuh ke belakang dengan `v2.0` / `v2.1` / `v2.2`) |
| **Target Pengguna** | Terapis (Wicara, Okupasi, Sensori Integrasi, Perilaku), Guru Pendamping (*Shadow Teacher*), Staf Administrasi, dan Pendidik di **Special Needs Center Star Champs Indonesia** |
| **Platform Utama** | Windows 10 & Windows 11 (64-bit Native, dengan abstraksi lintas platform `macos.rs`) |
| **Stack Teknologi** | Pure Native Rust + Slint UI 1.12 (`renderer-software`) + Win32/WinRT API (`windows-sys`, `windows` GSMTC) + Inno Setup 6 |
| **Distribusi & Halaman Resmi** | GitHub Pages (`https://eugenewijaya.github.io/sci-dekstop/`) & Repositori (`https://github.com/Eugenewijaya/sci-dekstop`) |
| **Status** | Final Specification — Rilis v2.3 |

---

## 1. Ringkasan Eksekutif & Visi Produk

**Meja Digital v2.2** adalah papan kerja pegboard lokal milik **Special Needs Center Star Champs Indonesia** yang berjalan permanen sebagai layar latar desktop hidup (*permanent live interactive desktop wallpaper*) — hangat, personal, berprivasi lokal, ringan di bawah 50 MB RAM, dan kini dilengkapi **Media Player + Lirik Sinkron Otomatis** serta **distribusi pemasangan 1-klik** bagi pengguna non-teknis.

**Meja Digital v2.2** berdiri di atas delapan pilar utama:
1. **Filosofi Clean Empty-by-Default (100% Bersih dari Awal):** Seluruh widget papan dimulai kosong tanpa data sampel bawaan, digantikan tampilan *empty state* Bahasa Indonesia yang hangat dan siap pakai.
2. **Persistensi Zero-Reset Tahan Banting:** Penyimpanan utama di `%LOCALAPPDATA%\MejaDigital\data\state.json` (bebas konflik sinkronisasi OneDrive `Documents`) memakai operasi atomik Win32 `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` dengan mekanisme *retry*, pemulihan `state.json.last_good` & `.bak`, atribut `#[serde(default)]` pada setiap struct, penyimpanan instan (`save_now`) pada aksi diskrit, dan *debounce* 250 ms saat mengetik.
3. **Jendela Wallpaper Desktop Permanen (*True Permanent Desktop Wallpaper*):** Satu jendela utama (`MainWindow`) yang dijangkarkan di `HWND_BOTTOM` dalam `SPI_GETWORKAREA` (`WS_EX_TOOLWINDOW`), menolak penutupan tak sengaja `Alt+F4`/`WM_CLOSE` (`KeepWindowShown`), dan pulih otomatis dari *minimize* `Win+D` (`IsIconic` + `SW_SHOWNOACTIVATE`).
4. **Media Player & Lirik Sinkron Otomatis (Baru di v2.2):** Pembacaan status pemutaran Windows secara real-time melalui **Windows GSMTC** (*Global System Media Transport Controls*) untuk Spotify, YouTube, dan browser, lengkap dengan tombol kendali Play/Pause/Prev/Next, pencarian lirik sinkron `.lrc` otomatis via **LRCLIB** (tanpa API key) yang dicache secara lokal (`lyrics_cache/`), modal lirik penuh + editor lirik manual, serta sakelar mode *offline* ketat (0 byte jaringan).
5. **Star Champs Cartoon Liquid-Glass Dock & Identitas Resmi:** Peluncur pintasan kaca buram krim hangat (`#FFFDF7D8`) dengan kilau spekular cair, tepi kartun `3 px #4A2E1B`, bayangan solid, paku keling emas simetris, akses cepat **Musik/Lirik**, **Jurnal Observasi**, **Pengaturan Meja**, pintasan kustom pengguna, 3 pilihan ukuran, dan lencana logo resmi **Star Champs Indonesia** (`assets/brand/logo_star_champs.png`).
6. **Panel Kontrol Pengaturan & Susunan Jendela (`SettingsModal` — 4 Tab):** Kendali tema papan, gambar/animasi `.gif` kustom, nama sapaan, logo resmi, visibilitas 13 widget (termasuk `Media & Lirik`), skala layar (`80%–125%`), ukuran Dock, sakelar `Lirik Otomatis (LRCLIB)`, pembuka folder data, dan reset papan aman 2-klik.
7. **Kutipan Motivasi Kustom & Mesin Foto/GIF Terukur:** Tambah/edit/hapus kutipan langsung dari papan, serta unggah foto statis maupun animasi `.gif` pada Polaroid dan Wallpaper dengan batas resolusi & frame (maks 36 frame) dan timer aktif hanya saat GIF digunakan.
8. **Easy Windows Installer & GitHub Pages Landing Page (Baru di v2.2):** Pemasangan Windows tanpa hak Administrator (`PrivilegesRequired=lowest`) melalui Inno Setup 6 (`MejaDigital-StarChamps-Setup.exe`), perintah 1-baris PowerShell (`install.ps1`), wrapper klik ganda (`Install-MejaDigital.bat`), dan halaman pendaratan Star Champs di GitHub Pages dengan deployment otomatis GitHub Actions.

---

## 2. Arsitektur Sistem & Alur Data v2.2

```mermaid
flowchart TB
    subgraph WinOS["Lapisan OS Windows 10/11 (SPI_GETWORKAREA)"]
        MW["MainWindow Tunggal (Slint Software Renderer)\nHWND_BOTTOM + WS_EX_TOOLWINDOW\nAnti-Alt+F4 & Auto-Restore Win+D"]
        TRAY["System Tray Icon & Menu (6 Aksi Cepat)"]
        GSMTC["Windows GSMTC\n(Spotify, YouTube, Browser, Media Player)"]
    end

    subgraph CoreRust["Inti Aplikasi Pure Native Rust"]
        STATE["State Engine (src/state.rs)\nmejaDigital.v2 + #[serde(default)]"]
        SAVER["Zero-Reset Storage (src/storage.rs)\nsave_now() + 250ms Debounce + flush_blocking()"]
        MEDIA["Media & GIF Decoder (src/media.rs)\nJPEG Resizer + Bounded GIF (<=36 frames) + Chime"]
        NP["Now Playing Service (src/now_playing.rs)\nThread GSMTC + Interpolasi Posisi"]
        LYRICS["Lyrics Engine (src/lyrics.rs)\nParser LRC + LRCLIB WinHTTP (Opsional) + Cache"]
    end

    subgraph LocalDisk["Penyimpanan Lokal Bebas OneDrive (%LOCALAPPDATA%\\MejaDigital\\data)"]
        JSON[("state.json + state.json.last_good + .bak\n(MoveFileExW Write-Through)")]
        PHOTOS[("photos/polaroid_{1..3}.jpg|.gif\nwallpaper_custom.jpg|.gif")]
        LCACHE[("lyrics_cache/<track_key>.json\n(Lirik Sinkron & Manual Offline)")]
    end

    subgraph Dist["Distribusi Pengguna (Tanpa Admin/UAC)"]
        ISCC["Inno Setup 6 (scripts/installer.iss)\n-> docs/downloads/MejaDigital-StarChamps-Setup.exe"]
        GHP["GitHub Pages (docs/index.html + docs/install.ps1)\nAuto-Deploy via .github/workflows/pages.yml"]
    end

    MW <-->|Properti & Callback| STATE
    TRAY -->|Kontrol Jendela & Keluar| MW
    STATE -->|Mutasi Diskrit / Ketikan| SAVER
    SAVER -->|Atomic Replace + Retry| JSON
    MW -->|Pilih Berkas rfd| MEDIA
    MEDIA -->|Simpan & Decode Frame| PHOTOS
    GSMTC <-->|Snapshot 1s & MediaCommand| NP
    NP -->|Judul/Artis & Posisi| MW
    MW <-->|Fetch Async & Simpan Manual| LYRICS
    LYRICS <-->|Baca/Tulis Cache Offline| LCACHE
    ISCC --> GHP
```

### Prinsip Teknis Non-Negosiabel
- **Privasi Lokal Utama & Mode Offline Ketat:** Seluruh data pribadi (catatan, jadwal, jurnal, foto, pintasan) tidak pernah keluar dari perangkat. Satu-satunya permintaan jaringan opsional adalah pengambilan lirik lagu publik (`title` + `artist`) melalui WinHTTP ke `lrclib.net` yang di-cache lokal dan dapat dimatikan total lewat sakelar `Lirik Otomatis (LRCLIB)` di Tab 4 Pengaturan.
- **Tanpa WebView / Tanpa Mesin Browser:** Antarmuka digambar murni oleh Slint `renderer-software` ke buffer piksel CPU tanpa Electron, Tauri WebView2, maupun Chromium.
- **Satu Jendela Native Permanen:** Seluruh 14 widget kanvas pegboard, Cartoon Liquid-Glass Dock, dan ke-7 modal hidup terpadu di dalam `MainWindow` tanpa overlay melayang yang mengganggu pekerjaan.

---

## 3. Spesifikasi Fungsional Mendalam (8 Pilar v2.2)

### 3.1 Pilar 1 — Filosofi *Clean Empty-by-Default* (100% Kosong Saat Awal)
Saat pengguna menjalankan Meja Digital v2.2 untuk pertama kalinya (atau setelah menekan **Kosongkan Semua Konten** di Pengaturan), tidak ada data contoh fiktif yang memenuhi layar:

| Komponen / Koleksi State | Nilai Awal (`AppState::default()`) | Tampilan *Empty State* pada UI |
|---|---|---|
| **To-Do Clipboard** (`todos`) | `vec![]` | *"Belum ada tugas hari ini — ketik di bawah untuk mulai"* |
| **Sticky Notes** (`sticky_notes`) | `vec![]` | Kanvas bebas catatan tempel bawaan; tambah kapan saja via `+ STICKY NOTE` |
| **Jadwal Sesi Harian** (`weekly_schedule`) | `Senin`..`Sabtu` masing-masing `vec![]` | *"Belum ada jadwal sesi pada hari ini — klik 'atur jadwal' untuk menyusun"* |
| **Daftar Tenggat** (`deadlines`) | `vec![]` | *"Belum ada tenggat laporan atau asesmen"* |
| **Agenda Kalender** (`calendar_agenda`) | `BTreeMap::new()` | *"Belum ada agenda pada tanggal ini — tambahkan di bawah"* |
| **Kutipan Motivasi** (`quotes`) | `vec![]` | *"Belum ada kutipan motivasi — klik Edit untuk menambahkan kutipan favorit Anda"* |
| **Alat & Ruang Terapi** (`care_items`) | `vec![]` | *"Belum ada daftar cek alat/ruang — klik 'atur & centang' untuk mulai"* |
| **Jurnal Observasi** (`journal_entries`) | `BTreeMap::new()` | Halaman jurnal bergaris bersih siap ditulis untuk hari aktif |
| **Foto Polaroid** (`polaroids`) | 3 slot kosong (`caption: ""`, `custom_photo: None`) | Placeholder hangat dengan ajakan klik untuk memasang foto atau GIF |
| **Media Player & Lirik** (`media`) | `NowPlayingSnapshot::default()` | *"Putar lagu di Spotify, YouTube, atau pemutar musik — lirik tampil otomatis."* |
| **Pintasan Dock** (`dock_shortcuts`) | `vec![]` | 3 pil bawaan (`Musik`, `Jurnal`, `Pengaturan`) + pemisah + tombol `+` |

---

### 3.2 Pilar 2 — Persistensi *Zero-Reset* Tahan Banting (`src/storage.rs`)
1. **Direktori Bebas Konflik OneDrive:** `%LOCALAPPDATA%\MejaDigital\data\` (mengeliminasi *sharing violation* sinkronisasi folder OneDrive `Documents`).
2. **Penulisan Atomik Win32 (`write_state_atomic`):** Tulis penuh ke `state.json.tmp` → `File::sync_all()` → `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` (5x *retry* `40 ms` + fallback `fs::copy`), serta salinan bayangan `state.json.last_good`.
3. **Kompatibilitas Maju/Mundur:** Setiap struct memakai `#[serde(default)]` sehingga `state.json` dari v2.0/v2.1 dimuat utuh (field baru seperti `widget_vis.media` dan `settings.auto_lyrics_online` otomatis bernilai `true` tanpa mereset data pengguna).
4. **Dual-Cadence Save:** Aksi diskrit menggunakan `saver.save_now(&state)` secara sinkron (0 ms); ketikan beruntun di-*debounce* 250 ms; keluar lewat System Tray memanggil `saver.flush_blocking(&state)`.

---

### 3.3 Pilar 3 — Jendela Wallpaper Desktop Permanen (`src/platform/windows.rs`)
1. **Penjangkaran `HWND_BOTTOM` dalam `SPI_GETWORKAREA`:** Memenuhi seluruh area kerja di atas Taskbar Windows dan tersembunyi dari Taskbar/`Alt+Tab` (`WS_EX_TOOLWINDOW`).
2. **Anti-Close (`Alt+F4` / `WM_CLOSE`):** `on_close_requested` mengembalikan `CloseRequestResponse::KeepWindowShown`. Keluar secara sadar hanya melalui menu System Tray **Keluar**.
3. **Anti-`Win+D` (*Show Desktop*):** Timer 1 detik memeriksa `IsIconic(hwnd)` / `IsWindowVisible(hwnd)` melalui `ensure_wallpaper_not_minimized(window)` dan langsung memulihkan jendela dengan `SW_SHOWNOACTIVATE` ke `HWND_BOTTOM` tanpa mencuri fokus.

---

### 3.4 Pilar 4 — Media Player & Lirik Sinkron Otomatis (Baru di v2.2)

#### A. Layanan Windows GSMTC (`src/now_playing.rs`)
- Berjalan pada thread latar ringan yang menginisialisasi COM (`COINIT_MULTITHREADED`) dan terhubung ke `GlobalSystemMediaTransportControlsSessionManager::RequestAsync()`.
- Membaca sesi media aktif setiap 1 detik ke `NowPlayingSnapshot` (`active`, `is_playing`, `title`, `artist`, `album`, `source_app`, `position_ms`, `duration_ms`, `sampled_at_epoch_ms`) tanpa membocorkan handle dan tanpa panik bila belum ada media aktif.
- Menyediakan interpolasi posisi waktu real-time (`estimated_position_ms(now_epoch_ms)`) saat `is_playing == true` agar sorotan baris lirik tetap presisi setiap detik.
- Mendukung pengiriman perintah langsung (`MediaCommand::TogglePlayPause`, `Next`, `Previous`) ke pemutar media aktif melalui `TryTogglePlayPauseAsync`, `TrySkipNextAsync`, dan `TrySkipPreviousAsync`.

#### B. Mesin Lirik `.lrc`, LRCLIB & Cache Offline (`src/lyrics.rs`)
- **Parser LRC (`parse_lrc`):** Mendukung format `[mm:ss.xx]`, `[mm:ss.xxx]`, `[mm:ss]`, beberapa timestamp dalam satu baris (`[00:12.50][01:02.50]Chorus`), menyortir kronologis, mengabaikan tag metadata (`[ar:]`, `[ti:]`, `[offset:]`), dan jatuh mulus ke baris polos (`time_ms: None`) jika lirik tidak bertimestamp.
- **Urutan Pencarian Deterministik:**
  1. Cek cache lokal di `%LOCALAPPDATA%\MejaDigital\data\lyrics_cache\<sanitized_key>.json` (0 ms, 100% offline).
  2. Jika belum ada di cache dan `settings.auto_lyrics_online == true`, ambil secara asinkron di thread terpisah melalui Win32 WinHTTP HTTPS GET ke API publik LRCLIB (`https://lrclib.net/api/get` / `search`, tanpa API key), lalu simpan otomatis ke `lyrics_cache/` agar pemutaran berikutnya tidak perlu koneksi internet.
  3. Pengguna selalu dapat mencari ulang dengan judul/artis berbeda (`search-lyrics`) atau menempel/menyunting lirik `.lrc` maupun lirik polos sendiri (`save-custom-lyrics`), yang langsung disimpan ke cache lokal dengan label `Manual`.

#### C. Widget Pegboard (`ui/widgets/media_player.slint`) & Modal Lirik (`ui/modals/lyrics_modal.slint`)
- **Penempatan Presisi Tanpa Tumpang Tindih:** `MediaPlayerWidget` ditempatkan di slot kiri-bawah pegboard (`x: 40, y: 690, width: 380, height: 202` pada kanvas logis `1600×960`) tepat di bawah `To-Do Clipboard` (`y: 272..676`) dan tepat di atas tombol `+ STICKY NOTE` (`y: 908`).
- **Tampilan Ringkas & Terbaca:** Header `NOW PLAYING` dengan indikator hijau aktif, pil aplikasi sumber (`Spotify`, `Chrome`, dll.), tombol kuning **`Lirik ›`**, judul & artis, tombol kendali `‹‹` / `▶`/`||` / `››`, jendela 3 baris lirik sinkron (`lyric-prev`, **`lyric-current`** berlatar kuning `#FFD52D`, `lyric-next`), serta progress bar hijau + waktu `VT323`.
- **Modal Lirik Penuh (`780×620`):** Menampilkan daftar lirik sinkron lengkap yang dapat digulir, kontrol pemutar, lencana sumber (`LRCLIB Sinkron` / `Cache Lokal` / `Manual`), serta mode **Cari / Edit Lirik Manual** (ditutup via tombol `Tutup (Esc)` atau tombol keyboard `Esc`).

---

### 3.5 Pilar 5 — Star Champs Cartoon Liquid-Glass Dock & Identitas Resmi
- **Logo Resmi Star Champs Indonesia (`assets/brand/logo_star_champs.png`):** Tampil tajam di pil kiri `TopBar` dan pratinjau `SettingsModal`.
- **Cartoon Liquid-Glass Dock (`ui/widgets/cartoon_dock.slint`):** Kapsul kaca krim hangat (`#FFFDF7D8`), kilau spekular cair (`#FFFFFFB8`), tepi kartun `3 px #4A2E1B`, bayangan cetak solid, paku keling emas kiri-kanan simetris, animasi *hover magnification & bounce*, 3 pil inti (**`Musik / Lirik`** dengan `MusicNoteIcon`, **`Jurnal Observasi`**, **`Pengaturan Meja`**), pemisah kaca, pintasan kustom pengguna, serta tombol **`+`** pembuka `ShortcutModal`.

---

### 3.6 Pilar 6 — Panel Pengaturan, Susunan Jendela & Atur Posisi Widget (`ui/modals/settings_modal.slint`)
Terdiri dari **4 tab terstruktur**:
1. **Tab 1 — `Tampilan & Wallpaper`:** Nama sapaan header (`center_name`), sakelar Logo Resmi Star Champs (`show_logo`), 4 preset warna latar (`Cream Ivory`, `Warm Mustard`, `Sky Pastel`, `Mint Therapy`), unggah/hapus Custom Wallpaper (Gambar/GIF), dan sakelar pola titik pegboard `26 px`.
2. **Tab 2 — `Susunan Jendela` *(Diperbarui v2.3)*:** Toolbar cepat **`Geser di Papan (Atur Posisi)`** (mengaktifkan *Live Drag-to-Move Mode* dengan overlay kuning `GESER • <Nama>` pada setiap widget aktif + banner aksi `Reset Posisi` / `Selesai (Esc)`), **`Reset Posisi`**, **`Tampilkan Semua`**, serta **Daftar Widget & Posisi** lengkap berisi tombol `Aktif`/`Sembunyi`, koordinat `(x, y)` `VT323`, 4 tombol geser arah vektor (`±16 px`), dan tombol reset `R` per widget — tersimpan instan ke `settings.widget_positions` di `state.json`.
3. **Tab 3 — `Dock & Ukuran`:** Skala antarmuka global (`85%`, `100%`, `110%`, `120%` dalam rentang `0.80–1.25`), sakelar Cartoon Liquid-Glass Dock, ukuran Dock (`Kecil`, `Sedang`, `Besar`), dan pintasan ke pengelola pintasan (`ShortcutModal`).
4. **Tab 4 — `Data & Sistem`:** Sakelar **`Lirik Otomatis (LRCLIB)`** (`auto_lyrics_online` — disertai catatan jelas bahwa lirik dicache lokal dan dapat dimatikan untuk mode 0-byte offline ketat), path folder `%LOCALAPPDATA%\MejaDigital\data`, tombol **`Buka Folder Data`**, dan tombol aman 2-klik **`Kosongkan Semua Konten`**.

### 3.7 Pilar 7 — Foto Polaroid Estetik Bersih, Kutipan Motivasi & Mesin GIF (`src/media.rs`)
- **Foto Polaroid Estetik Bersih *(Diperbarui v2.3)*:** Tiga bingkai foto/GIF menggantung bersih tanpa lencana `"GIF"`, tanpa pil keterangan bawah, dan tanpa lapisan gelap saat *hover* — klik langsung bingkai untuk memilih foto/GIF dan tulis caption tulisan tangan secara alami.
- **Kutipan Motivasi Kustom (`QuoteCardWidget` + `QuotesModal`):** Klik kartu untuk berganti kutipan; klik **`Edit`** untuk menambah, menyunting *inline*, atau menghapus kutipan.
- **Gambar Statis & Animasi `.gif` Terukur:** Polaroid maks `480×480` JPEG 82% atau GIF maks `320 px` / `36 frame`; Custom Wallpaper maks `1920×1080` JPEG 88% atau GIF maks `640×360` / `36 frame`. Timer frame GIF (`100 ms`) hanya aktif saat ada `.gif` terpasang.

---

### 3.8 Pilar 8 — Easy Windows Installer & GitHub Pages Landing Page (Baru di v2.2)
1. **Inno Setup 6 User-Level Installer (`scripts/installer.iss` → `docs/downloads/MejaDigital-StarChamps-Setup.exe`):**
   - `PrivilegesRequired=lowest` (tanpa pop-up Admin/UAC), `ArchitecturesAllowed=x64compatible`, `SolidCompression=yes`, `Compression=lzma2/ultra64`.
   - Memasang ke `{localappdata}\MejaDigital\MejaDigital.exe` tanpa menyentuh `{app}\data` (`uninsneveruninstall`).
   - Menghentikan instance aktif `MejaDigital.exe` secara bersih sebelum mengganti biner atau menghapus pasang (`PrepareToInstall` & `InitializeUninstall`), karena Meja Digital sengaja menolak `WM_CLOSE`.
   - Membuat pintasan Desktop, Start Menu, entri Windows Startup terkuotasi (`HKCU\...\Run\MejaDigitalStarChamps`), uninstaller standar Windows, dan auto-launch saat klik Finish.
2. **One-Line PowerShell Installer (`docs/install.ps1`):**
   - `irm https://eugenewijaya.github.io/sci-dekstop/install.ps1 | iex`
   - Mengunduh `MejaDigital-StarChamps-Setup.exe` dari GitHub Pages (dengan fallback GitHub Releases), mempertahankan `state.json`, memasang secara senyap (`/VERYSILENT`), memverifikasi Startup & pintasan, dan meluncurkan `MejaDigital.exe` lewat `explorer.exe`.
3. **Wrapper Klik Ganda (`Install-MejaDigital.bat`):**
   - Memudahkan pengguna non-teknis cukup klik ganda berkas `.bat` untuk menjalankan installer lokal atau mengunduh versi terbaru lewat `install.ps1`.
4. **GitHub Pages Landing Page (`docs/index.html`, `docs/styles.css`) & CI/CD (`.github/workflows/pages.yml`):**
   - Halaman pendaratan bergaya Star Champs Pegboard & Cartoon Liquid-Glass (Cream Ivory `#F8F3E6`, tepi kartun `3px #4A2E1B`, bayangan `0 4px 0 #4A2E1B`, font `Oswald`/`Barlow`/`VT323`/`Permanent Marker`), tombol unduh `.exe` 1-klik, salin perintah PowerShell dengan notifikasi toast, pratinjau layar langsung (`docs/assets/preview.png`), 6 kartu fitur, dan panduan 3 langkah pasang.
   - Terbit otomatis ke `https://eugenewijaya.github.io/sci-dekstop/` setiap push ke branch `main` melalui workflow resmi `actions/deploy-pages@v4`.

---

## 4. Inventaris Komponen Antarmuka v2.2

### 4.1 Daftar 14 Widget pada `MainWindow`
1. **Bilah Atas (`top_bar.slint`)** — Logo resmi Star Champs, tanggal Indonesia, jam LCD `VT323`, sapaan dinamis, tombol `Pengaturan`.
2. **Rak Pajangan (`shelf_widget.slint`)** — Rak kayu vektor (`rak.svg`).
3. **To-Do Clipboard (`todo_clipboard.slint`)** — Daftar tugas harian & bar progres hijau.
4. **Media Player & Lirik (`media_player.slint`)** — *(Baru v2.2)* Status Now Playing GSMTC, kontrol Play/Pause/Prev/Next, 3 baris lirik sinkron, progress bar & waktu `VT323`, tombol `Lirik ›`.
5. **Sticky Notes (`sticky_notes.slint`)** — Catatan tempel 4 warna `Permanent Marker`, seret bebas.
6. **Foto Polaroid (`polaroids.slint`)** — 3 bingkai foto/GIF dengan caption tulisan tangan.
7. **Jadwal Sesi & Tenggat (`schedule_deadlines.slint`)** — Jadwal Senin–Sabtu dengan sorotan sesi aktif + daftar tenggat.
8. **Kalender & Agenda (`calendar_agenda.slint`)** — Kalender bulanan Senin–Minggu + agenda harian.
9. **Kutipan Pendidik (`quote_card.slint`)** — Kartu motivasi klik-lanjut + tombol `Edit`.
10. **Alat & Ruang Terapi (`hygiene_tracker.slint`)** — Pelacak siklus sanitasi/keamanan ruang.
11. **Timer Sesi / Fokus FM (`focus_timer.slint`)** — Radio LCD `VT323` preset `25/5/15` menit + lonceng sinus `rodio`.
12. **Jurnal Observasi (`journal_cover.slint`)** — Buku sampul kulit pembuka modal jurnal harian.
13. **Jendela Langit (`sky_window.slint`)** — Ilustrasi langit dinamis Subuh/Siang/Senja/Malam.
14. **Cartoon Liquid-Glass Dock (`cartoon_dock.slint`) & Toast (`toast.slint`)** — Peluncur cepat bawah-tengah (termasuk tombol `Musik / Lirik`) + notifikasi singkat.

### 4.2 Daftar 7 Modal Interaktif
1. `schedule_modal.slint` — Pengaturan jadwal sesi Senin–Sabtu.
2. `hygiene_modal.slint` — Pengelolaan item sanitasi/keamanan ruang terapi.
3. `journal_modal.slint` — Penulisan Jurnal Observasi (`1120×720`).
4. `quotes_modal.slint` — Pengelolaan daftar kutipan motivasi kustom.
5. `shortcut_modal.slint` — Penambahan & pengelolaan pintasan Cartoon Dock.
6. `lyrics_modal.slint` — *(Baru v2.2)* Tampilan lirik sinkron penuh, pencarian LRCLIB, dan editor lirik manual (`780×620`).
7. `settings_modal.slint` — Pusat pengaturan 4 tab (`Tampilan & Wallpaper`, `Susunan Jendela`, `Dock & Ukuran`, `Data & Sistem`).

### 4.3 Menu Ikon System Tray (`src/tray.rs` — 6 Item)
1. **`Pengaturan Meja`** — Membuka `SettingsModal`.
2. **`Bisa diklik`** *(Checkmark)* — Mengaktifkan/menonaktifkan mode klik vs. tembus-klik (`WS_EX_TRANSPARENT`).
3. **`Muat ulang tampilan`** — Memuat ulang `state.json` dan menyegarkan penjangkaran `WorkArea`.
4. **`Buka folder data`** — Membuka `%LOCALAPPDATA%\MejaDigital\data` di File Explorer.
5. **`Jalankan saat Windows menyala`** *(Checkmark)* — Mengatur registrasi *auto-launch* (`HKCU\...\Run\MejaDigitalStarChamps`).
6. **`Keluar`** — Melakukan `flush_blocking` state ke disk lalu menghentikan proses secara bersih.

---

## 5. Kontrak Skema Data (`mejaDigital.v2`)

```json
{
  "version": "mejaDigital.v2",
  "next_id": 1,
  "todos": [],
  "sticky_notes": [],
  "polaroids": [
    { "slot": 1, "caption": "", "custom_photo": null, "is_gif": false },
    { "slot": 2, "caption": "", "custom_photo": null, "is_gif": false },
    { "slot": 3, "caption": "", "custom_photo": null, "is_gif": false }
  ],
  "weekly_schedule": {
    "Senin": [], "Selasa": [], "Rabu": [],
    "Kamis": [], "Jumat": [], "Sabtu": []
  },
  "deadlines": [],
  "calendar_agenda": {},
  "quotes": [],
  "quote_index": 0,
  "care_items": [],
  "timer_stats": {
    "date": "2026-12-02",
    "completed_sessions": 0,
    "work_minutes": 25,
    "short_break_minutes": 5,
    "long_break_minutes": 15
  },
  "journal_entries": {},
  "dock_shortcuts": [],
  "settings": {
    "center_name": "STAR CHAMPS",
    "ui_scale": 1.0,
    "dock_size": 1,
    "wallpaper_preset": 0,
    "custom_wallpaper": null,
    "wallpaper_is_gif": false,
    "show_pegboard_dots": true,
    "show_logo": true,
    "show_dock": true,
    "auto_lyrics_online": true,
    "widget_vis": {
      "top_bar": true, "shelf": true, "todo": true, "sticky": true,
      "polaroid": true, "schedule": true, "calendar": true, "quote": true,
      "care": true, "timer": true, "journal": true, "sky": true,
      "media": true
    },
    "widget_positions": {}
  },
  "clickable_mode": true,
  "last_active_date": "2026-12-02"
}
```

---

## 6. Anggaran Performa, Keamanan & Privasi v2.2

| Parameter Kualitas | Target & Batas Ketat v2.2 | Strategi Pencapaian |
|---|---|---|
| **Konsumsi RAM (RSS)** | **< 100 MB** (ideal **15–45 MB**) | Satu jendela Slint `renderer-software`, tanpa WebView/Chromium, decode GIF terbatas |
| **Penggunaan CPU Idle** | **< 1%** (ideal **< 0.2%**) | Repaint berbasis event, polling GSMTC ringan 1 detik, timer GIF nonaktif saat statis |
| **Ukuran Installer** | **< 25 MB** (ideal **~5–7 MB**) | Rust release `opt-level="z"` + LTO + strip + Inno Setup `lzma2/ultra64` |
| **Privasi & Jaringan** | **Lokal Utama + Opsi 0-Byte Offline** | Data papan 100% lokal; pengambilan lirik LRCLIB hanya mengirim judul/artis publik saat `auto_lyrics_online=true` dan dicache permanen di `lyrics_cache/` |
| **Keamanan Pemasangan** | **User-Level Tanpa UAC (`PrivilegesRequired=lowest`)** | Tidak butuh hak Administrator; jalur Startup terkuotasi; uninstaller menjaga `{app}\data` utuh |

---

## 7. Kriteria Penerimaan (*Acceptance Criteria*) Rilis v2.2

1. **AC-01 (Media Player & Synced Lyrics):** `MediaPlayerWidget` tampil rapi pada `(40, 690, 380×202)` tanpa tumpang tindih dengan `To-Do Clipboard`, `+ STICKY NOTE`, `Jadwal`, atau `CartoonDock`; membaca sesi GSMTC, mengontrol pemutaran, menyinkronkan lirik `.lrc` secara real-time, menyimpan cache offline, dan mendukung pencarian/penyuntingan manual lewat `LyricsModal`.
2. **AC-02 (Zero-Reset & Backward Compatibility):** Berkas `state.json` v2.0/v2.1 dimuat tanpa kehilangan data apa pun; tombol `Media & Lirik` dan `Lirik Otomatis (LRCLIB)` di `SettingsModal` tersimpan seketika via `save_now()`.
3. **AC-03 (Permanent Single Wallpaper Window):** `MainWindow` aktif di `(0, 0)` seluas `SPI_GETWORKAREA` (`HWND_BOTTOM`, `WS_EX_TOOLWINDOW`), menolak `WM_CLOSE`/`Alt+F4`, pulih otomatis dari `SW_MINIMIZE`/`Win+D`, dengan RAM < 100 MB dan CPU idle < 1%.
4. **AC-04 (Easy Installer & Auto-Build):** `scripts/installer.iss` terkompilasi bersih oleh Inno Setup 6 menjadi `docs/downloads/MejaDigital-StarChamps-Setup.exe` (< 25 MB), bebas UAC, menjaga folder `data/`, dan `docs/install.ps1` + `Install-MejaDigital.bat` bebas galat sintaks.
5. **AC-05 (GitHub Pages & Repository Hygiene):** `docs/index.html`, `docs/styles.css`, `docs/assets/logo_star_champs.png`, `docs/assets/preview.png`, `.github/workflows/pages.yml`, `.gitignore`, dan `README.md` terverifikasi lengkap, responsif pada desktop & mobile, tanpa asset rusak, dan siap tayang di `https://eugenewijaya.github.io/sci-dekstop/`.
