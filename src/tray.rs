#![allow(dead_code)]

use auto_launch::{AutoLaunch, AutoLaunchBuilder};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    OpenSettings,
    ToggleClickable,
    ReloadView,
    OpenDataFolder,
    ToggleAutoLaunch,
    Quit,
}

pub struct TrayController {
    _tray: TrayIcon,
    pub clickable_item: CheckMenuItem,
    pub autolaunch_item: CheckMenuItem,
    auto_launch: Option<AutoLaunch>,
}

impl TrayController {
    pub fn new(
        initial_clickable: bool,
        on_action: impl Fn(TrayAction) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let auto_launch = build_auto_launch();

        let mut autolaunch_enabled = false;
        if let Some(ref al) = auto_launch {
            if al.is_enabled().unwrap_or(false) {
                autolaunch_enabled = true;
            } else if al.enable().is_ok() {
                autolaunch_enabled = true;
            }
        }

        let settings_item = MenuItem::new("Pengaturan Meja", true, None);
        let clickable_item = CheckMenuItem::new("Bisa diklik", true, initial_clickable, None);
        let reload_item = MenuItem::new("Muat ulang tampilan", true, None);
        let open_data_item = MenuItem::new("Buka folder data", true, None);
        let autolaunch_item = CheckMenuItem::new(
            "Jalankan saat Windows menyala",
            auto_launch.is_some(),
            autolaunch_enabled,
            None,
        );
        let quit_item = MenuItem::new("Keluar", true, None);

        let id_settings = settings_item.id().clone();
        let id_clickable = clickable_item.id().clone();
        let id_reload = reload_item.id().clone();
        let id_open_data = open_data_item.id().clone();
        let id_autolaunch = autolaunch_item.id().clone();
        let id_quit = quit_item.id().clone();

        let menu = Menu::new();
        let _ = menu.append(&settings_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&clickable_item);
        let _ = menu.append(&reload_item);
        let _ = menu.append(&open_data_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&autolaunch_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let icon = build_star_champs_tray_icon()?;

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Meja Digital — Star Champs Indonesia (v2.1)")
            .with_icon(icon)
            .build()
            .map_err(|e| format!("Gagal membuat ikon system tray: {e}"))?;

        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let action = if event.id == id_settings {
                Some(TrayAction::OpenSettings)
            } else if event.id == id_clickable {
                Some(TrayAction::ToggleClickable)
            } else if event.id == id_reload {
                Some(TrayAction::ReloadView)
            } else if event.id == id_open_data {
                Some(TrayAction::OpenDataFolder)
            } else if event.id == id_autolaunch {
                Some(TrayAction::ToggleAutoLaunch)
            } else if event.id == id_quit {
                Some(TrayAction::Quit)
            } else {
                None
            };

            if let Some(act) = action {
                on_action(act);
            }
        }));

        Ok(Self {
            _tray: tray,
            clickable_item,
            autolaunch_item,
            auto_launch,
        })
    }

    pub fn toggle_autolaunch(&self) -> bool {
        if let Some(ref al) = self.auto_launch {
            let currently = al.is_enabled().unwrap_or(false);
            let target = !currently;
            let res = if target { al.enable() } else { al.disable() };
            if res.is_ok() {
                self.autolaunch_item.set_checked(target);
                return target;
            }
            self.autolaunch_item.set_checked(currently);
            return currently;
        }
        false
    }
}

fn build_auto_launch() -> Option<AutoLaunch> {
    let exe = std::env::current_exe().ok()?;
    let exe_str = exe.to_str()?;
    AutoLaunchBuilder::new()
        .set_app_name("MejaDigitalStarChamps")
        .set_app_path(exe_str)
        .build()
        .ok()
}

/// Generates a crisp 32x32 RGBA Star Champs pegboard icon in memory (zero external icon files).
fn build_star_champs_tray_icon() -> Result<Icon, String> {
    const W: usize = 32;
    const H: usize = 32;
    let mut rgba = vec![0u8; W * H * 4];

    let set_px = |buf: &mut [u8], x: usize, y: usize, r: u8, g: u8, b: u8, a: u8| {
        if x < W && y < H {
            let idx = (y * W + x) * 4;
            buf[idx] = r;
            buf[idx + 1] = g;
            buf[idx + 2] = b;
            buf[idx + 3] = a;
        }
    };

    // Draw rounded Cream Ivory board (#F8F3E6) with dark brown 3px border (#4A2E1B)
    for y in 2..30 {
        for x in 2..30 {
            let corner = (x <= 3 || x >= 28) && (y <= 3 || y >= 28);
            if corner {
                continue;
            }
            let is_border = x < 5 || x >= 27 || y < 5 || y >= 27;
            if is_border {
                set_px(&mut rgba, x, y, 0x4A, 0x2E, 0x1B, 0xFF);
            } else {
                set_px(&mut rgba, x, y, 0xF8, 0xF3, 0xE6, 0xFF);
            }
        }
    }

    // Top-left Yellow tile (#FFD52D)
    for y in 7..15 {
        for x in 7..15 {
            set_px(&mut rgba, x, y, 0xFF, 0xD5, 0x2D, 0xFF);
        }
    }
    // Top-right Green tile (#3D8B40)
    for y in 7..15 {
        for x in 17..25 {
            set_px(&mut rgba, x, y, 0x3D, 0x8B, 0x40, 0xFF);
        }
    }
    // Bottom-left Light Blue tile (#4FC3F7)
    for y in 17..25 {
        for x in 7..15 {
            set_px(&mut rgba, x, y, 0x4F, 0xC3, 0xF7, 0xFF);
        }
    }
    // Bottom-right Warm Brown tile (#5C3A21)
    for y in 17..25 {
        for x in 17..25 {
            set_px(&mut rgba, x, y, 0x5C, 0x3A, 0x21, 0xFF);
        }
    }

    Icon::from_rgba(rgba, W as u32, H as u32).map_err(|e| format!("Icon error: {e}"))
}
