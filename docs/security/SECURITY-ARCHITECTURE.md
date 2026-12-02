# Security Architecture — Meja Digital v2.1 (Star Champs Indonesia)

Arsitektur pertahanan berlapis (*defense-in-depth*) pada **Meja Digital v2.1** dirancang agar papan kerja interaktif, animasi GIF lokal, dan peluncur Cartoon Dock beroperasi **100% offline** demi menjamin standar keamanan serta privasi tertinggi bagi pusat terapi anak berkebutuhan khusus.

## 1. UI & Rendering Layer (Slint 1.12 Software Renderer — Single Window)
- **Zero Browser Engine Surface:** `MainWindow` digambar menggunakan Slint `renderer-software` murni di CPU tanpa WebView2, Chromium, HTML, CSS, atau mesin JavaScript, sehingga mengeliminasi seluruh kelas kerentanan XSS, CSRF, injeksi DOM, dan eksploitasi peramban.
- **Permanent Wallpaper Window Isolation:** Jendela tunggal `MainWindow` dijangkarkan pada `HWND_BOTTOM` seluas `SPI_GETWORKAREA` dengan `WS_EX_TOOLWINDOW` tanpa *global mouse/keyboard hooks* dan tanpa jendela overlay tambahan.

## 2. 100% Offline Guarantee (Zero Network Crates & Zero Network APIs)
- **Architectural Air-Gap:** Tidak ada crate HTTP/TLS (`ureq`, `reqwest`, `hyper`, dsb.) dan tidak ada fitur `Win32_Networking_WinHttp` pada `Cargo.toml`. Seluruh font (`.ttf`), ilustrasi vektor (`.svg`), dan logo resmi (`assets/brand/logo_star_champs.png`) di-embed langsung ke dalam binary. Trafik jaringan latar dan aktif bernilai **0 byte mutlak**.

## 3. Application Core & Memory Safety (Pure Rust)
- **Memory-Safe Core:** Seluruh logika bisnis (`src/state.rs`, `src/media.rs`, `src/tray.rs`, `src/main.rs`) ditulis dalam Safe Rust tanpa blok `unsafe`.
- **Strict Win32 FFI Isolation:** Blok `unsafe` dibatasi ketat dan hanya diizinkan pada dua titik yang diaudit penuh:
  1. `src/platform/windows.rs` — Pemanggilan API manajemen jendela Win32 (`SetWindowPos`, `GetWindowLongPtrW`, `SetWindowLongPtrW`, `SetLayeredWindowAttributes`, `SystemParametersInfoW`, `IsIconic`, `IsWindowVisible`, `ShowWindow`).
  2. `src/storage.rs` — Pemanggilan `MoveFileExW` untuk pertukaran berkas atomik *write-through* di Windows.

## 4. Zero-Reset Storage Layer (`src/storage.rs`)
- **OneDrive-Isolated AppData:** Beroperasi eksklusif di `%LOCALAPPDATA%\MejaDigital\data\` agar bebas dari sinkronisasi awan eksternal dan penguncian berkas OneDrive.
- **Crash-Safe Atomic Write & Schema Evolution:** Menggunakan alur `state.json.tmp` → `sync_all()` → `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` (5x *retry* + *fallback* salin), salinan bayangan `state.json.last_good` & pencadangan `.bak`, validasi versi `mejaDigital.v2` dengan `#[serde(default)]` pada seluruh struct, penyimpanan sinkron `save_now()` pada aksi diskrit, *debounce* `250 ms` pada ketikan cepat, dan `flush_blocking()` sebelum keluar.

## 5. Media & Bounded GIF Layer (`src/media.rs`)
- **Memory-Bounded Decoding:** Menggunakan decoder Rust murni (`image` crate + `GifDecoder`) dengan pembatasan keras resolusi dan jumlah frame (`<= 36 frame`, `<= 320 px` untuk GIF Polaroid; `<= 36 frame`, `<= 640×360 px` untuk GIF Wallpaper; `480×480` / `1920×1080` JPEG untuk foto statis).
- **In-Memory Audio Synthesis:** Bunyi lonceng Timer Fokus FM disintesis secara matematis di memori melalui gelombang sinus `rodio` tanpa mem-parsing berkas audio eksternal.

## 6. Build & Release Hardening (`scripts/build_win.ps1`)
- Dikompilasi secara lokal (`cargo build --release --offline`) dengan `lto = true`, `codegen-units = 1`, `strip = true`, dan `panic = "abort"`, menghasilkan executable tunggal yang ringkas, cepat, dan berjalan di bawah hak pengguna standar Windows tanpa elevasi UAC.
