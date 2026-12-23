//! Small Windows helpers: theme, title bar, single instance, taskbar flash.

pub const TITLE: &str = "RoseRS";

#[cfg(windows)]
mod imp {
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND};
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD,
    };
    use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    use windows_sys::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, FlashWindow, GetCursorPos, IsIconic, SetForegroundWindow, ShowWindow, SystemParametersInfoW,
        SPI_GETWORKAREA, SW_RESTORE,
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
                    // A maximised window keeps its size.
                    if IsIconic(w) != 0 {
                        ShowWindow(w, SW_RESTORE);
                    }
                    SetForegroundWindow(w);
                }
                return None;
            }
            Some(Instance(h))
        }
    }

    fn mutex_name(what: &str) -> Vec<u16> {
        wide(&format!("Local\\RoseRS_{what}"))
    }

    /// Held while the process lives. None when another process holds it.
    pub fn lock(what: &str) -> Option<Instance> {
        unsafe {
            let h = CreateMutexW(ptr::null(), 0, mutex_name(what).as_ptr());
            if !h.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                return None;
            }
            Some(Instance(h))
        }
    }

    /// The app's window is open, in this process or another one.
    pub fn app_is_open() -> bool {
        unsafe {
            let h = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, mutex_name("SingleInstance").as_ptr());
            !h.is_null() && CloseHandle(h) != 0
        }
    }

    /// A game or a presentation fills the screen.
    pub fn fullscreen() -> bool {
        let mut s = 0;
        let ok = unsafe { SHQueryUserNotificationState(&mut s) } == 0;
        ok && matches!(s, QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
    }

    /// Middle of the lower edge of the main screen above the taskbar, in pixels.
    pub fn work_area_bottom() -> Option<[f32; 2]> {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) };
        (ok != 0).then_some([(r.left + r.right) as f32 / 2.0, r.bottom as f32])
    }

    /// Where the pointer is on the screen, in pixels.
    pub fn pointer() -> Option<[f32; 2]> {
        let mut p = POINT { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut p) } != 0).then_some([p.x as f32, p.y as f32])
    }

    /// Starts another process of this program.
    pub fn start_self(args: &[&str]) {
        let Ok(exe) = std::env::current_exe() else { return };
        let mut c = std::process::Command::new(exe);
        // The folder this was started from must not stay in use.
        if let Some(d) = std::env::var_os("SystemRoot") {
            c.current_dir(d);
        }
        let _ = c.args(args).spawn();
    }

    /// Starts the helper with Windows, or no longer.
    pub fn autostart(on: bool) {
        let (key, name) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Run"), wide(TITLE));
        unsafe {
            match std::env::current_exe() {
                Ok(exe) if on => {
                    let v = wide(&format!("\"{}\" --watch", exe.display()));
                    let size = v.len() as u32 * 2;
                    RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, v.as_ptr().cast(), size);
                }
                _ => {
                    RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
                }
            }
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
    pub fn lock(_: &str) -> Option<Instance> {
        Some(Instance)
    }
    pub fn app_is_open() -> bool {
        false
    }
    pub fn fullscreen() -> bool {
        false
    }
    pub fn work_area_bottom() -> Option<[f32; 2]> {
        None
    }
    pub fn pointer() -> Option<[f32; 2]> {
        None
    }
    pub fn start_self(_: &[&str]) {}
    pub fn autostart(_: bool) {}
}

pub use imp::*;

/// Turns waiting for connections while the app is closed on or off.
pub fn watch_connections(on: bool) {
    autostart(on);
    if on {
        // Does nothing when it is running already; it ends by itself when turned off.
        start_self(&["--watch"]);
    }
}
