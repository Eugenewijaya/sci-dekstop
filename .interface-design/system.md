# Star Champs Indonesia — Meja Digital v2.1 Design System

> Surface Mode: **Operate — Permanent Desktop Wallpaper** (calm, tactile, 100% offline daily interactive pegboard workbench paired with a warm Cartoon Liquid-Glass Dock for Special Needs Center therapists, shadow teachers, and admin staff).

## Intent
- **Who:** Terapis wicara/okupasi/perilaku, guru pendamping (*shadow teacher*), dan staf administrasi di **Special Needs Center Star Champs Indonesia**.
- **Task:** Mengelola jadwal sesi terapi harian, catatan cepat antar-sesi, daftar tugas persiapan ruang, kutipan motivasi tim, timer transisi sesi, pelacakan sanitasi alat terapi, jurnal observasi harian, serta peluncur aplikasi/dokumen kerja cepat di Cartoon Dock — semuanya 100% lokal tanpa distraksi.
- **Feel:** Hangat seperti papan pegboard fisik di ruang terapi yang rapi, bersih tanpa kekacauan data contoh (*100% Clean Empty-by-Default*), rendah silau (*low-glare*), taktil dengan garis kartun coklat tua yang ramah, dan tetap terasa ringan sepanjang hari tanpa mode gelap yang melelahkan.

## Brand Identity & Assets
- **Official Logo:** `assets/brand/logo_star_champs.png` (~420 px trimmed transparent PNG), displayed in a warm cream pill badge on `TopBar` (toggleable via `show-logo`) and inside `SettingsModal`.
- **Zero External Media / Zero Mascot Overlay:** All visual elements live inside the single permanent `MainWindow` pegboard canvas (`assets/fonts/`, `assets/svg/`, and `assets/brand/logo_star_champs.png`).

## Core Palette & Wallpaper Themes (No Dark Mode)
| Token | Primary Hex | Secondary / Shade | Role |
|---|---|---|---|
| `cream-ivory` | `#F8F3E6` | `#EFE7D3` / `#FFFDF7` | Default pegboard background (`preset 0`), paper cards, date pill, journal pages |
| `coklat` | `#5C3A21` | `#3A2414` / `#4A2E1B` | `3px` bold cartoon borders (`#4A2E1B`), solid print offset shadows (`0 4px 0 #4A2E1B`), high-contrast ink, clipboard wood, shelf, leather journal |
| `hijau` | `#3D8B40` | `#8BC34A` / `#DCEFD9` | Therapy schedule header, Fokus FM radio body, Educator quote soft-green card, task progress bar, safe hygiene status, 100% Offline badge |
| `biru-muda` | `#4FC3F7` | `#CFEBF9` | Therapy equipment & room care card, daytime sky & ocean in Sky Window, sticky note variant, calendar accents |
| `kuning` | `#FFD52D` | `#F4B81D` | Calendar header, active therapy session highlight, primary Play Timer CTA, report deadline badge, gold dock rivets |

### Wallpaper Theme Presets (`wallpaper-preset`)
- `0` — **Cream Ivory:** `#F8F3E6` (classic low-glare warm pegboard)
- `1` — **Warm Mustard Pegboard:** `#E8B84B` (inspired by warm physical wooden/mustard pegboard craft boards)
- `2` — **Sky Pastel:** `#DCEFFB` (calm sensory-friendly sky blue)
- `3` — **Mint Therapy:** `#DFF2E1` (fresh therapy-room botanical green)
- `4` — **Custom Image / Animated GIF:** User-selected local image (`<= 1920×1080` JPEG 88%) or animated `.gif` (`<= 640×360`, max 36 frames)
- **Pegboard Texture Overlay (`show-pegboard-dots`):** Optional `26 px` warm-brown dot grid (`pegboard_tile.svg`) layered cleanly above presets or custom backgrounds.

## Star Champs Cartoon Liquid-Glass Dock Tokens (`cartoon_dock.slint`)
Unlike cold gray OS clones, the dock fuses frosted warm-cream translucency with Star Champs bold print craft:
- **Glass Capsule Fill:** `#FFFDF7D8` (translucent warm cream glass)
- **Liquid Specular Top Highlight:** `#FFFFFFB8` inner top glossy highlight bar
- **Cartoon Frame & Shadow:** `3px` `#4A2E1B` border + `0 4px 0 #4A2E1B` solid offset print shadow, `24px` capsule corner radius, centered gold rivets on left & right ends
- **Interactive Hover Physics:** Hovered shortcut tile scales up smoothly (`44px -> 52px`) with an upward `y` lift/bounce (`-10px`) and reveals a floating `#3A2414` label pill (`2px #FFD52D` border) above the icon
- **Built-in Slots:** `Jurnal Observasi`, `Pengaturan Meja`, glass divider, custom user shortcuts, and `+` shortcut creator
- **Size Tiers (`dock-size`):** `0 = Kecil`, `1 = Sedang` (default), `2 = Besar`

## Clean Empty-State Design Rules
- Zero pre-populated sample tasks, notes, schedules, agendas, quotes, care items, or custom shortcuts on fresh launch.
- Empty containers display a centered/inset soft dashed or subtle tinted card (`#F8F3E6` / `#EFE7D380`) with warm, actionable Indonesian microcopy in `Barlow`.

## Typography (100% Bundled Local `.ttf`)
- **Display & Caps Headers:** `Oswald` (Regular, SemiBold, Bold) — top bar greeting (`SELAMAT PAGI, STAR CHAMPS`), uppercase section headers, educator motivation quotes, modal headers.
- **Structured Lists & Settings:** `Barlow` (Regular, SemiBold, Bold) — therapy schedule rows, to-do items, calendar grid, 4-tab settings panel, shortcut manager, empty-state prompts.
- **Handwritten Personal Notes:** `Permanent Marker` — sticky note body, Polaroid captions, observation journal lined paper.
- **LCD / Numeric Data:** `VT323` — digital LCD clock pill, Fokus FM countdown display, sanitation cycle countdown badges.

## Depth, Geometry, Stage & Window Contract
- **MainWindow Stage Logical Size:** `1600×960 px` proportional canvas centered inside the Windows work area (`SPI_GETWORKAREA` excluding taskbar), anchored strictly at `HWND_BOTTOM`, hidden from Taskbar/Alt+Tab (`WS_EX_TOOLWINDOW`), immune to `Alt+F4` (`KeepWindowShown`) and `Win+D` minimize (`IsIconic` auto-restore).
- **Composable Scale Factor:** `effective_scale = base_stage_scale * clamp(user_ui_scale, 0.80, 1.25)`.
- **Modular Widget Visibility:** 12 independent board switches in `SettingsModal` (`todo`, `shelf`, `polaroid`, `schedule`, `calendar`, `quote`, `care`, `timer`, `journal`, `sky`, `sticky`, `show_dock`).
- **Bounded Motion Rule:** Event-driven repaint on static boards (0 continuous 60 FPS loops). GIF frame timer runs **only** when a `.gif` Polaroid or `.gif` Custom Wallpaper is active.

## Performance & Privacy Budget
- **RAM (RSS):** < 100 MB normal operation (target 30–60 MB) via Slint `renderer-software` + native Rust release LTO.
- **Idle CPU:** < 1% on static wallpaper.
- **Network Traffic:** **0 bytes absolute** (zero network crates, zero WinHTTP, 100% offline).
- **Zero-Reset Storage:** `%LOCALAPPDATA%\MejaDigital\data\state.json` (`mejaDigital.v2`) using `state.json.tmp` → `sync_all()` → Win32 `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` with 5 retries + `state.json.last_good`/`.bak` recovery, synchronous `save_now()` on discrete actions, `250 ms` debounce on typing, and `flush_blocking()` on exit.
