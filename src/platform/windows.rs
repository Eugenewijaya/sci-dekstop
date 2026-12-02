#![allow(dead_code)]

use crate::platform::WorkArea;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, GetWindowLongPtrW, IsIconic, IsWindowVisible, SetLayeredWindowAttributes,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW, GWL_EXSTYLE, HWND_BOTTOM,
    LWA_ALPHA, SM_CYSCREEN, SPI_GETWORKAREA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SW_SHOWNOACTIVATE,
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

pub fn get_primary_work_area() -> WorkArea {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 672,
    };

    unsafe {
        let ok = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut rect as *mut RECT as *mut c_void,
            0,
        );
        let _screen_h = GetSystemMetrics(SM_CYSCREEN);
        if ok != 0 {
            let width = (rect.right - rect.left).max(640);
            let height = (rect.bottom - rect.top).max(400);
            return WorkArea {
                x: rect.left,
                y: rect.top,
                width,
                height,
                top_inset: 0.0,
                bottom_inset: 0.0,
            };
        }
    }

    WorkArea::default()
}

fn extract_hwnd(window: &slint::Window) -> Option<HWND> {
    let handle = window.window_handle();
    let raw = handle.window_handle().ok()?.as_raw();
    match raw {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
        _ => None,
    }
}

/// Anchors the main Meja Digital wallpaper window strictly at `HWND_BOTTOM` inside `SPI_GETWORKAREA`
/// with `WS_EX_TOOLWINDOW` (no taskbar button or Alt+Tab clutter).
/// - When `clickable == true`: accepts mouse clicks, dragging, and keyboard input on the desktop.
/// - When `clickable == false`: pure click-through wallpaper (`WS_EX_TRANSPARENT | WS_EX_LAYERED`).
pub fn apply_window_mode(window: &slint::Window, clickable: bool, _bring_front: bool) -> WorkArea {
    let area = get_primary_work_area();

    window.set_position(slint::PhysicalPosition::new(area.x, area.y));
    window.set_size(slint::PhysicalSize::new(
        area.width.max(320) as u32,
        area.height.max(240) as u32,
    ));

    if let Some(hwnd) = extract_hwnd(window) {
        unsafe {
            let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;

            // Hide from Alt+Tab and Windows Taskbar
            ex_style |= WS_EX_TOOLWINDOW;
            ex_style &= !WS_EX_APPWINDOW;

            if clickable {
                ex_style &= !WS_EX_TRANSPARENT;
                ex_style &= !WS_EX_NOACTIVATE;
                ex_style &= !WS_EX_LAYERED;
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style as isize);

                SetWindowPos(
                    hwnd,
                    HWND_BOTTOM,
                    area.x,
                    area.y,
                    area.width,
                    area.height,
                    SWP_FRAMECHANGED | SWP_NOACTIVATE,
                );
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            } else {
                ex_style |= WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE;
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style as isize);
                SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);

                SetWindowPos(
                    hwnd,
                    HWND_BOTTOM,
                    area.x,
                    area.y,
                    area.width,
                    area.height,
                    SWP_FRAMECHANGED | SWP_NOACTIVATE,
                );
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }

    area
}

/// Ensures `Win+D` ("Show Desktop"), `Win+M`, or closing all normal app windows NEVER minimizes
/// or hides the Meja Digital wallpaper window, and keeps it pinned cleanly at `HWND_BOTTOM`.
pub fn ensure_wallpaper_not_minimized(window: &slint::Window) {
    if let Some(hwnd) = extract_hwnd(window) {
        let area = get_primary_work_area();
        unsafe {
            if IsIconic(hwnd) != 0 || IsWindowVisible(hwnd) == 0 {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                window.set_position(slint::PhysicalPosition::new(area.x, area.y));
                window.set_size(slint::PhysicalSize::new(
                    area.width.max(320) as u32,
                    area.height.max(240) as u32,
                ));
            }
            SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                area.x,
                area.y,
                area.width,
                area.height,
                SWP_NOACTIVATE,
            );
        }
    }
}
