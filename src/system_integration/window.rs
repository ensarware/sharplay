use eframe::CreationContext;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub fn handle(cc: &CreationContext<'_>) -> Option<isize> {
    match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
        _ => None,
    }
}

// Gizli pencere yeniden çizilmediği için egui komutu yerine doğrudan Win32 kullanılıyor.
#[cfg(windows)]
pub fn show(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let h = hwnd as *mut core::ffi::c_void;
        ShowWindow(h, SW_SHOW);
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
}

#[cfg(windows)]
pub fn hide(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    unsafe {
        ShowWindow(hwnd as *mut core::ffi::c_void, SW_HIDE);
    }
}

#[cfg(not(windows))]
pub fn show(_: isize) {}

#[cfg(not(windows))]
pub fn hide(_: isize) {}
