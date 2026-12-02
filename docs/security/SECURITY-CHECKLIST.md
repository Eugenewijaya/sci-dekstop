# Pre-Launch Security & Privacy Checklist — Meja Digital v2.1

Daftar periksa gerbang pra-rilis (*22-Point Pre-Launch Security & Privacy Gate*) untuk **Meja Digital v2.1 — Star Champs Indonesia (100% Offline Permanent Desktop Wallpaper)**. Tidak boleh ada risiko **Critical** atau **High** yang terbuka sebelum rilis.

## A. Privasi Data & Jaminan 100% Offline
- [x] **01.** Nol dependensi jaringan di `Cargo.toml` (tanpa `ureq`, tanpa `Win32_Networking_WinHttp`, 0 crate HTTP/TLS).
- [x] **02.** Nol trafik jaringan saat aplikasi dinyalakan, saat digunakan, maupun saat *idle* (0 byte mutlak).
- [x] **03.** Seluruh data papan kerja (`todos`, `sticky_notes`, `weekly_schedule`, `deadlines`, `calendar_agenda`, `care_items`, `journal_entries`, `polaroids`, `quotes`, `dock_shortcuts`) 100% tersimpan lokal di perangkat pengguna.
- [x] **04.** Seluruh font `.ttf`, aset vektor `.svg`, dan logo resmi `assets/brand/logo_star_champs.png` di-embed lokal ke dalam binary tanpa pemuatan CDN eksternal.
- [x] **05.** Tidak ada kunci API, token, atau kredensial apa pun di kode sumber, UI, skrip build, maupun penyimpanan state.

## B. Persistensi Zero-Reset & Integritas Berkas
- [x] **06.** Direktori data utama berada di `%LOCALAPPDATA%\MejaDigital\data\` (100% bebas dari konflik *file lock* OneDrive `Documents`).
- [x] **07.** Penulisan `state.json` menggunakan `.tmp` + `sync_all()` + Win32 `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` dengan mekanisme *retry* hingga 5x + *fallback* salin.
- [x] **08.** Salinan bayangan `state.json.last_good` & pencadangan `.bak` tersedia untuk pemulihan otomatis apabila `state.json` rusak mendadak.
- [x] **09.** Seluruh struct pada skema `mejaDigital.v2` memakai `#[serde(default)]` + `Default` sehingga berkas `state.json` lama (termasuk yang masih memuat kunci historis) selalu dimuat bersih tanpa error atau reset data.
- [x] **10.** Mutasi aksi diskrit memanggil `save_now()` seketika, ketikan memanggil `schedule_save()` (`250 ms` *debounce*), dan aksi `Keluar` memanggil `flush_blocking()`.
- [x] **11.** Aplikasi dimulai dalam kondisi **100% Clean Empty-by-Default** pada instalasi baru, namun **tidak pernah** mereset data `mejaDigital.v2` yang sudah disimpan pengguna saat *restart*.
- [x] **12.** Tombol `Kosongkan Semua Konten` di `SettingsModal` (`Data & Sistem`) dilindungi pengaman konfirmasi 2-klik.

## C. Keamanan Media, Animasi GIF & Aset
- [x] **13.** Tidak ada data gambar/GIF Base64 yang disisipkan ke dalam `state.json`.
- [x] **14.** Foto Polaroid statis dibatasi maksimal `480×480 px` JPEG `82%` dan Custom Wallpaper statis dibatasi maksimal `1920×1080 px` JPEG `88%`.
- [x] **15.** Decoder animasi `.gif` membatasi maksimal **36 frame** serta mereduksi dimensi ke `<= 320 px` (Polaroid) dan `<= 640×360 px` (Wallpaper) untuk mencegah *GIF decompression bomb*.
- [x] **16.** Nama berkas keluaran dikunci ke nama tetap (`polaroid_{1..3}.{jpg|gif}`, `wallpaper_custom.{jpg|gif}`) guna menutup celah *path traversal*.

## D. Integrasi OS, Keamanan Memori & Performa
- [x] **17.** Aplikasi berjalan penuh dengan hak pengguna standar Windows tanpa meminta elevasi UAC/Administrator.
- [x] **18.** Registrasi *auto-launch* hanya menyentuh registri level pengguna (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\MejaDigitalStarChamps`) dengan path ber-tanda kutip penuh.
- [x] **19.** Blok `unsafe` terisolasi ketat hanya pada adapter Win32 FFI (`src/platform/windows.rs` dan `MoveFileExW` di `src/storage.rs`).
- [x] **20.** Pintasan Cartoon Dock hanya bersumber dari pilihan sadar pengguna lokal dan memblokir skema berbahaya (`javascript:`, `vbscript:`, `data:`).
- [x] **21.** Meskipun `MainWindow` menolak `Alt+F4`/`WM_CLOSE` (`KeepWindowShown`) dan pulih otomatis dari `Win+D`/`SW_MINIMIZE` (`IsIconic`), System Tray selalu aktif menyediakan 6 aksi kendali (`Pengaturan Meja`, `Bisa diklik`, `Muat ulang tampilan`, `Buka folder data`, `Jalankan saat Windows menyala`, `Keluar`).
- [x] **22.** Unit test Rust (`state`, `storage` zero-reset, `media` resize/GIF) lulus 100% dengan 0 warning serta target anggaran RAM `< 100 MB` / CPU `< 1%` terverifikasi pada build rilis Windows.

---

## Ringkasan Evaluasi Pra-Rilis
- **Critical / High Open Risks:** `0`
- **Status Persetujuan Arsitektur Keamanan v2.1:** **APPROVED FOR RELEASE**
