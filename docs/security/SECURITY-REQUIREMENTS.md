# Security Requirements — Meja Digital v2.1 (Star Champs Indonesia)

Dokumen ini menetapkan standar keamanan, privasi data terapis/anak, dan ketahanan integritas berkas yang wajib dipenuhi pada rilis **Meja Digital v2.1**.

## 1. 100% Offline-Only Privacy Architecture (`P0 — Mandatory`)
- **Zero Network Crates & Zero Telemetry:** Aplikasi dilarang keras mengikutsertakan crate HTTP/TLS (`ureq`, `reqwest`, dsb.), mengaktifkan fitur `Win32_Networking_WinHttp`, melakukan *ping* telemetri, memeriksa pembaruan otomatis jarak jauh, atau mengirim data apa pun ke internet.
- **100% Local Bundled Assets:** Seluruh font (`.ttf`), ikon/pola vektor (`.svg`), dan logo resmi `assets/brand/logo_star_champs.png` wajib di-embed ke dalam binary saat kompilasi.
- **Strict Therapy Board PII Containment:** Seluruh data sensitif papan kerja terapis (`todos`, `sticky_notes`, `weekly_schedule`, `deadlines`, `calendar_agenda`, `care_items`, `journal_entries`, `polaroids`, `quotes`, `dock_shortcuts`) tersimpan murni lokal di perangkat pengguna dan tidak pernah meninggalkan mesin.

## 2. Zero-Reset Data Integrity & OneDrive Isolation (`P0 — Mandatory`)
- **OneDrive-Immune Storage Root:** Seluruh data pengguna wajib disimpan di `%LOCALAPPDATA%\MejaDigital\data\`, bukan di `Documents`, guna mencegah konflik kunci berkas (*file lock*) atau penimpaan sinkronisasi awan OneDrive.
- **Win32 Write-Through Atomic Persistence:** Setiap penyimpanan `state.json` wajib menulis ke `state.json.tmp` → memanggil `sync_all()` → mengganti `state.json` secara atomik melalui Win32 `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` dengan hingga 5x percobaan ulang (*backoff* `40 ms`) serta cadangan `state.json.last_good` dan `.bak`.
- **Schema Resilience & Dual-Cadence Flush:** Seluruh struct (`mejaDigital.v2`) wajib memiliki `#[serde(default)]` + `Default` agar kompatibel dengan berkas `state.json` dari versi sebelumnya tanpa pernah gagal baca atau mereset data. Mutasi diskrit wajib menggunakan `save_now()` sinkron, ketikan teks menggunakan *debounce* `250 ms`, dan penutupan aplikasi wajib mengeksekusi `flush_blocking()`.
- **Two-Step Destructive Action Guard:** Fitur `Kosongkan Semua Konten` pada tab `Data & Sistem` di `SettingsModal` wajib dilindungi konfirmasi 2-klik eksplisit.

## 3. Safe Media & Bounded Animated GIF Ingestion (`P0 — Mandatory`)
- **Bounded Image & GIF Decoding (`src/media.rs`):** Seluruh berkas gambar/animasi yang dipilih melalui dialog native (`rfd`) wajib didekode secara aman menggunakan crate `image` dalam batas memori ketat untuk mencegah serangan *GIF decompression bomb* / *Out-of-Memory*:
  - **Polaroid Statis:** Maksimal `480×480 px`, JPEG `82%`.
  - **Polaroid Animasi `.gif`:** Dimensi sisi terpanjang maksimal `320 px`, maksimal `36 frame`.
  - **Custom Wallpaper Statis:** Maksimal `1920×1080 px`, JPEG `88%`.
  - **Custom Wallpaper Animasi `.gif`:** Dimensi maksimal `640×360 px`, maksimal `36 frame`.
- **Fixed Filename Output (Anti-Path Traversal):** Berkas hasil pemrosesan wajib ditulis hanya ke nama tetap (`photos/polaroid_{1..3}.{jpg|gif}` dan `wallpaper_custom.{jpg|gif}`), tidak pernah menggunakan nama berkas mentah dari sumber eksternal. Tidak ada blob Base64 yang disimpan di dalam `state.json`.

## 4. OS Integration, Shortcuts & Least Privilege (`P1`)
- **Standard User Privileges:** Aplikasi berjalan murni di bawah hak pengguna standar Windows (tanpa elevasi UAC/Administrator). Entri *auto-launch* hanya memakai registri level pengguna (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\MejaDigitalStarChamps`) dengan path ber-tanda kutip penuh.
- **User-Defined Dock Shortcuts Only:** Pintasan pada Cartoon Dock hanya berasal dari input eksplisit pengguna di `ShortcutModal`, menolak skema `javascript:`, `vbscript:`, dan `data:`, serta diluncurkan lewat shell standar pengguna.
- **Guaranteed Desktop Escape Hatch:** Karena `MainWindow` memblokir `Alt+F4`/`WM_CLOSE` (`KeepWindowShown`) dan memulihkan diri dari `Win+D` demi menjaga mode wallpaper permanen, ikon **System Tray** wajib selalu aktif menyediakan menu `Pengaturan Meja`, `Bisa diklik`, `Muat ulang tampilan`, `Buka folder data`, `Jalankan saat Windows menyala`, dan `Keluar`.

## Verification Matrix
| ID | Requirement | Verification Method |
|---|---|---|
| `SR-01` | 100% offline — 0 network crates & 0 WinHTTP | Audit `Cargo.toml` & build `--offline` tanpa crate jaringan |
| `SR-02` | Zero-reset persistence & legacy JSON compatibility | Unit test `state::tests` + `storage::tests` (`cargo test --offline`) |
| `SR-03` | Bounded GIF frame & resolution limits | Unit test `media::tests` (`<= 36 frames`, `<= 320px` / `<= 640x360`) |
| `SR-04` | Strict isolation of `unsafe` FFI blocks | Grep `unsafe` hanya di `src/platform/windows.rs` dan `MoveFileExW` di `src/storage.rs` |
| `SR-05` | Permanent single desktop wallpaper resilience | Uji live `WM_CLOSE` + `SW_MINIMIZE` pada `MainWindow` (tetap `Visible=True, Iconic=False`) |
