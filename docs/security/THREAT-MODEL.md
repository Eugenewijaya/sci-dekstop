# Threat Model — Meja Digital v2.1 (Star Champs Indonesia)

## 1. Protected Assets
1. **`%LOCALAPPDATA%\MejaDigital\data\state.json` (`mejaDigital.v2`)** — Jadwal sesi terapi, tenggat asesmen, catatan observasi harian, kutipan tim, agenda konsultasi, pintasan Dock, serta preferensi tata letak pengguna.
2. **`%LOCALAPPDATA%\MejaDigital\data\photos\*` & `wallpaper_custom.*`** — Foto/GIF kegiatan pada Polaroid (`polaroid_{1..3}.{jpg|gif}`) serta gambar/GIF latar kustom (`wallpaper_custom.{jpg|gif}`).
3. **Integritas & Ketersediaan Sesi Desktop Windows** — Stabilitas area kerja `SPI_GETWORKAREA`, ketahanan jendela wallpaper permanen `HWND_BOTTOM`, dan efisiensi RAM/CPU sistem.

## 2. Architecture & Trust Boundaries (100% Offline)

```mermaid
flowchart LR
    U["Staf / Terapis Star Champs"] -->|"Keyboard, Mouse & Drag"| UI["Slint Native UI (MainWindow Tunggal)"]
    UI -->|"Mutasi State"| ENG["Rust State Engine (mejaDigital.v2)"]
    ENG -->|"save_now / 250ms Debounce\nMoveFileExW Write-Through"| FS[("%LOCALAPPDATA%/MejaDigital/data/state.json")]
    U -->|"Native File Picker (rfd)"| IMG["Media & Bounded GIF Decoder"]
    IMG -->|"Fixed Names + Max 36 Frames"| PH[("%LOCALAPPDATA%/MejaDigital/data/photos/")]
    U -->|"Klik Pintasan Dock"| SH["OS Shell Opener (User Privilege)"]
    OS["Windows Desktop & System Tray"] -->|"HWND_BOTTOM & 6-Action Escape Menu"| PLAT["platform/windows.rs"]
```

## 3. STRIDE Risk Matrix & Mitigations

| Threat Category | Specific Scenario | Severity | Mitigation in Meja Digital v2.1 |
|---|---|---|---|
| **Information Disclosure (Network Exfiltration)** | Catatan terapi/jurnal anak atau data papan terkirim keluar perangkat | **Critical** | **Dieliminasi secara arsitektural:** 100% *offline* dengan 0 crate jaringan dan 0 WinHTTP pada `Cargo.toml`. Tidak ada fitur cloud/AI maupun telemetri latar. |
| **Data Loss / Tampering (OneDrive Lock & Power Cut)** | Sinkronisasi OneDrive mengunci/menimpa `state.json` di `Documents`, atau listrik padam saat menulis | **High** | Penyimpanan di `%LOCALAPPDATA%\MejaDigital\data\` (bebas OneDrive), ditulis ke `.tmp` + `sync_all()` + Win32 `MoveFileExW(MOVEFILE_REPLACE_EXISTING \| MOVEFILE_WRITE_THROUGH)` dengan 5x *retry*, salinan bayangan `state.json.last_good`, cadangan `.bak`, `#[serde(default)]`, dan `flush_blocking()` saat keluar. |
| **Denial of Service (GIF Bomb / Large Image OOM)** | Pengguna memilih berkas `.gif` ratusan MB atau ribuan frame untuk Wallpaper/Polaroid | **High** | `src/media.rs` membatasi decode GIF maksimal **36 frame** dan mereduksi resolusi ke **`320 px`** (Polaroid) atau **`640×360 px`** (Wallpaper); foto statis di-resize ke `480×480` / `1920×1080` JPEG. Timer GIF mati otomatis saat tidak ada `.gif` aktif. |
| **Path Traversal via Media Upload** | Nama berkas gambar sumber mengandung `..\` atau karakter ilegal | **Low** | Nama sumber diabaikan; berkas hasil decode selalu disimpan ke nama konstan `polaroid_{1..3}.{jpg\|gif}` atau `wallpaper_custom.{jpg\|gif}`. |
| **Elevation of Privilege / Unsafe Shortcut** | Pintasan Dock mengeksekusi skema berbahaya atau berjalan dengan hak tinggi | **Low** | Aplikasi berjalan tanpa UAC (standard user). `launch_shortcut_target` memblokir skema `javascript:`, `vbscript:`, `data:`. Pintasan Dock hanya dapat dibuat manual oleh pengguna lokal via `ShortcutModal`. |
| **Desktop Lockout (`Alt+F4` Guard)** | Pengguna bingung menutup aplikasi karena `Alt+F4`/`WM_CLOSE` diblokir pada wallpaper permanen | **Medium** | Menu System Tray selalu tersedia dengan 6 aksi kendali (`Pengaturan Meja`, `Bisa diklik`, `Muat ulang tampilan`, `Buka folder data`, `Jalankan saat Windows menyala`, dan `Keluar`). Mode `Bisa diklik` dapat dimatikan kapan saja untuk tembus-klik penuh. |
