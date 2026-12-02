# Meja Digital v2.1 — Star Champs Indonesia
**100% Offline Permanent Interactive Desktop Wallpaper & Cartoon Liquid-Glass Dock Edition**

## Product Summary
Ekosistem *permanent live interactive desktop wallpaper* pegboard dan peluncur **Star Champs Cartoon Liquid-Glass Dock** untuk tim terapis, guru pendamping (*shadow teacher*), dan staf administrasi di **Special Needs Center Star Champs Indonesia**.

Dirancang dengan filosofi **100% Clean Empty-by-Default** (dimulai bersih tanpa sampah data contoh, dilengkapi *empty state* Bahasa Indonesia yang hangat) dan **100% Offline Lokal** (0 byte trafik jaringan, 0 crate jaringan, 0 layanan cloud/AI, dan 1 jendela wallpaper desktop permanen tanpa overlay pengganggu).

## Platform & Stack
- **Target OS:** Windows 10/11 64-bit (`src/platform/windows.rs`, plus adapter `src/platform/macos.rs` siap kompilasi silang).
- **Stack Utama:** Pure Native Rust + Slint UI 1.12 (`renderer-software`, tanpa WebView/Chromium, tanpa garbage collector), arsitektur jendela tunggal permanen (`MainWindow`).
- **100% Offline:** Nol dependensi jaringan/HTTP/TLS dan nol `WinHttp` — seluruh font `.ttf`, ilustrasi `.svg`, dan logo resmi `assets/brand/logo_star_champs.png` ter-embed langsung di dalam binary.
- **Anggaran Performa:** RAM < 100 MB (ideal 30–60 MB), CPU idle < 1%, *cold start* < 500 ms, trafik jaringan 0 byte mutlak.

## Persistensi Zero-Reset & Mode Wallpaper Permanen
- **Penyimpanan Bebas Konflik OneDrive:** `%LOCALAPPDATA%\MejaDigital\data\state.json` (`SCHEMA_VERSION = "mejaDigital.v2"`, sepenuhnya imun terhadap penguncian berkas sinkronisasi OneDrive pada `Documents`).
- **Atomic Write Kelas Produksi:** Tulis ke `state.json.tmp` → `sync_all()` → Win32 `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` dengan 5x *retry* (`40 ms` *backoff*), pemulihan otomatis `state.json.last_good` & `.bak`, serta `#[serde(default)]` pada setiap struct (berkas lama yang memuat kunci historis tetap dimuat tanpa reset). Aksi diskrit disimpan sinkron seketika (`save_now`), ketikan di-*debounce* `250 ms` (`schedule_save`), dan aplikasi melakukan `flush_blocking` sebelum keluar.
- **Media Statis & Animasi GIF Terukur:** Foto Polaroid disimpan ke `photos\polaroid_{1..3}.{jpg|gif}` (`480×480` JPEG 82% atau GIF maks `320 px` / `36 frame`), dan Custom Wallpaper ke `wallpaper_custom.{jpg|gif}` (`1920×1080` JPEG 88% atau GIF maks `640×360` / `36 frame`). Timer frame GIF hanya aktif ketika berkas `.gif` sedang digunakan.
- **Permanent Desktop Wallpaper Persistence:** `MainWindow` dijangkarkan pada `HWND_BOTTOM` di dalam `SPI_GETWORKAREA` (`WS_EX_TOOLWINDOW`), menolak penutupan tak sengaja `Alt+F4`/`WM_CLOSE` (`KeepWindowShown`), dan otomatis pulih dari *minimize* `Win+D` (`IsIconic` + `SW_SHOWNOACTIVATE`) sehingga saat seluruh aplikasi lain ditutup, Meja Digital selalu tampil utuh sebagai latar desktop hidup.

## Fitur Inti v2.1 (13 Widget Papan + 6 Modal + System Tray 6 Aksi)
1. **Bilah Atas (`top_bar.slint`):** Logo resmi Star Champs Indonesia (`logo_star_champs.png`), tanggal Indonesia, jam LCD `VT323`, sapaan otomatis Pagi/Siang/Sore/Malam dengan nama yang dapat diedit, dan tombol cepat `Pengaturan`.
2. **Rak Pajangan (`shelf_widget.slint`):** Aset vektor `rak.svg` ter-cache (dapat disembunyikan via Pengaturan).
3. **To-Do Clipboard (`todo_clipboard.slint`):** Daftar tugas bersih dari awal, bar progres hijau, centang coret, tambah via `Enter`, hapus cepat.
4. **Sticky Notes (`sticky_notes.slint`):** 4 warna bergiliran, rotasi stabil ±3°, seret bebas lewat pegangan atas, ketik langsung `Permanent Marker`, hapus.
5. **Foto Polaroid (`polaroids.slint`):** 3 bingkai miring berpeniti yang mendukung foto statis (`.jpg/.png/.webp/.bmp`) maupun animasi `.gif` beserta caption tulisan tangan.
6. **Jadwal Sesi & Tenggat (`schedule_deadlines.slint` + `schedule_modal.slint`):** Jadwal harian Senin–Sabtu, sorotan kuning otomatis sesi aktif, modal pengatur jadwal, daftar tenggat laporan dengan sisa hari.
7. **Kalender & Agenda (`calendar_agenda.slint`):** Navigasi bulan `‹ ›`, grid Senin–Minggu, lingkaran hari ini, titik penanda agenda, tambah cepat & hapus.
8. **Kutipan Pendidik Kustom (`quote_card.slint` + `quotes_modal.slint`):** Klik kartu untuk berganti kutipan, ditambah tombol `Edit` untuk menambah, mengedit *inline*, atau menghapus kutipan motivasi sendiri.
9. **Alat & Ruang Terapi (`hygiene_tracker.slint` + `hygiene_modal.slint`):** Pelacak siklus sanitasi & keamanan ruang berbasis status hijau/kuning/merah dan tombol `Selesai`.
10. **Timer Sesi / Fokus FM (`focus_timer.slint`):** Radio taktil berlayar LCD `VT323`, preset `25/5/15` menit, Play/Pause/Reset/Skip berbasis jam sistem akurat, lonceng sinus lembut `rodio`.
11. **Jurnal Observasi (`journal_cover.slint` + `journal_modal.slint`):** Buku sampul kulit pembuka modal `1120×720` (5 suasana, kalender mini, 3 catatan kemajuan/syukur, refleksi bergaris `Permanent Marker`, blokir tanggal masa depan).
12. **Jendela Langit (`sky_window.slint`):** Gradasi Subuh/Siang/Senja/Malam + bintang, gerak matahari/bulan sesuai jam sistem, laut bergaris, caption suasana.
13. **Star Champs Cartoon Liquid-Glass Dock (`cartoon_dock.slint` + `shortcut_modal.slint`) & Panel Pengaturan (`settings_modal.slint`):** Kaca buram krim hangat (`#FFFDF7D8`) dengan kilau spekular cair, garis tepi kartun `3 px #4A2E1B`, paku keling emas simetris, efek *hover magnification & bounce*, ukuran Kecil/Sedang/Besar, pil cepat (`Jurnal`, `Pengaturan`), pintasan aplikasi/berkas/folder/URL milik pengguna, serta pengaturan 4 tab (`Tampilan & Wallpaper`, `Susunan Jendela`, `Dock & Ukuran`, `Data & Sistem`).
