#![allow(dead_code)]

use crate::platform::WorkArea;

pub fn get_primary_work_area() -> WorkArea {
    WorkArea::default()
}

pub fn apply_window_mode(
    _window: &slint::Window,
    _clickable: bool,
    _bring_front: bool,
) -> WorkArea {
    WorkArea::default()
}

pub fn ensure_wallpaper_not_minimized(_window: &slint::Window) {}
