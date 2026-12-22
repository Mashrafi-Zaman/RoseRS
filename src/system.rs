//! Small Windows helpers: theme, title bar, single instance, taskbar flash.

pub const TITLE: &str = "RoseRS";

#[cfg(windows)]
mod imp {
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND};
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, FlashWindow, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    use super::TITLE;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attr: *const std::ffi::c_void, own: i32, name: *const u16) -> HANDLE;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: HWND, attr: u32, value: *const i32, size: u32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// Our window: winit's class name keeps a folder called RoseRS from matching.
    fn window() -> Option<HWND> {
        let h = unsafe { FindWindowW(wide("Window Class").as_ptr(), wide(TITLE).as_ptr()) };
        (!h.is_null()).then_some(h)
    }

    pub fn system_prefers_dark_mode() -> bool {
        let (mut value, mut size) = (1u32, 4u32);
        let r = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
                wide("AppsUseLightTheme").as_ptr(),
                RRF_RT_REG_DWORD,
                ptr::null_mut(),
                &mut value as *mut u32 as *mut _,
                &mut size,
            )
        };
        r == 0 && value == 0
    }

    pub fn apply_dwm_titlebar_theme(dark: bool) {
        if let Some(h) = window() {
            let v = dark as i32;
            unsafe {
                // 20 on current Windows, 19 before Windows 10 20H1.
                if DwmSetWindowAttribute(h, 20, &v, 4) != 0 {
                    DwmSetWindowAttribute(h, 19, &v, 4);
                }
            }
        }
    }

    pub fn flash_window() {
        if let Some(h) = window() {
            unsafe { FlashWindow(h, 1) };
        }
    }

    pub struct Instance(HANDLE);

    impl Drop for Instance {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    /// None when another window is already open (it is brought to the front).
    pub fn single_instance() -> Option<Instance> {
        unsafe {
            let h = CreateMutexW(ptr::null(), 0, wide("Local\\RoseRS_SingleInstance").as_ptr());
            if !h.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                if let Some(w) = window() {
                    ShowWindow(w, SW_RESTORE);
                    SetForegroundWindow(w);
                }
                return None;
            }
            Some(Instance(h))
        }
    }

    pub fn open_bluetooth_settings() {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("explorer.exe")
            .arg("ms-settings:bluetooth")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn system_prefers_dark_mode() -> bool {
        true
    }
    pub fn apply_dwm_titlebar_theme(_: bool) {}
    pub fn flash_window() {}
    pub struct Instance;
    pub fn single_instance() -> Option<Instance> {
        Some(Instance)
    }
    pub fn open_bluetooth_settings() {}
}

pub use imp::*;
