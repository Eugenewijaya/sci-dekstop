#![allow(dead_code)]

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "macos")]
pub mod macos;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub top_inset: f32,
    pub bottom_inset: f32,
}

impl Default for WorkArea {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
            top_inset: 0.0,
            bottom_inset: 0.0,
        }
    }
}

pub fn get_primary_work_area() -> WorkArea {
    #[cfg(target_os = "windows")]
    {
        windows::get_primary_work_area()
    }
    #[cfg(target_os = "macos")]
    {
        macos::get_primary_work_area()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        WorkArea::default()
    }
}

pub fn apply_window_mode(window: &slint::Window, clickable: bool, bring_front: bool) -> WorkArea {
    #[cfg(target_os = "windows")]
    {
        windows::apply_window_mode(window, clickable, bring_front)
    }
    #[cfg(target_os = "macos")]
    {
        macos::apply_window_mode(window, clickable, bring_front)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (window, clickable, bring_front);
        WorkArea::default()
    }
}

pub fn ensure_wallpaper_not_minimized(window: &slint::Window) {
    #[cfg(target_os = "windows")]
    {
        windows::ensure_wallpaper_not_minimized(window);
    }
    #[cfg(target_os = "macos")]
    {
        macos::ensure_wallpaper_not_minimized(window);
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = window;
    }
}

/// Safely open only http(s) URLs in the default system browser.
pub fn open_external_url_safe(url: &str) {
    let trimmed = url.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let _ = open::that(trimmed);
    }
}

/// Safely launch a user-configured Dock shortcut target (local file/app/folder or http/https URL).
pub fn launch_shortcut_target(target: &str) -> Result<(), String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Target pintasan kosong.".into());
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("data:")
    {
        return Err("Skema URL tidak diizinkan demi keamanan.".into());
    }

    open::that(trimmed).map_err(|e| format!("Gagal membuka pintasan: {e}"))
}
