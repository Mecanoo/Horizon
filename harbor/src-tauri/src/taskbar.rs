use std::sync::atomic::{AtomicBool, Ordering};

static HIDE_NATIVE_TASKBAR: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
mod win_impl {
    use std::sync::{Mutex, OnceLock};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    use windows::Win32::UI::Shell::{
        SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowW, GetClassNameW, GetWindowRect, IsWindowVisible, ShowWindow,
        SystemParametersInfoW, SPIF_SENDCHANGE, SPI_SETWORKAREA, SW_HIDE, SW_SHOW,
    };

    static ORIG_AUTOHIDE_SAVED: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    static ORIG_AUTOHIDE_VALUE: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);

    fn set_windows_taskbar_autohide(enable: bool) {
        unsafe {
            let class = to_wide("Shell_TrayWnd");
            let Ok(hwnd) = FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) else {
                return;
            };
            if hwnd.0.is_null() {
                return;
            }
            let mut abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: hwnd,
                ..Default::default()
            };

            if enable && !ORIG_AUTOHIDE_SAVED.swap(true, std::sync::atomic::Ordering::SeqCst) {
                let state = SHAppBarMessage(ABM_GETSTATE, &mut abd);
                let was_auto = (state & (ABS_AUTOHIDE as usize)) != 0;
                ORIG_AUTOHIDE_VALUE.store(was_auto, std::sync::atomic::Ordering::SeqCst);
            }

            let target_auto = if enable {
                true
            } else {
                ORIG_AUTOHIDE_SAVED.store(false, std::sync::atomic::Ordering::SeqCst);
                ORIG_AUTOHIDE_VALUE.load(std::sync::atomic::Ordering::SeqCst)
            };

            let current = SHAppBarMessage(ABM_GETSTATE, &mut abd);
            let is_auto = (current & (ABS_AUTOHIDE as usize)) != 0;
            if is_auto != target_auto {
                abd.lParam = LPARAM(if target_auto {
                    ABS_AUTOHIDE as isize
                } else {
                    0
                });
                let _ = SHAppBarMessage(ABM_SETSTATE, &mut abd);
            }
        }
    }

    #[derive(Clone, Copy)]
    struct SavedMonitorWork {
        full: RECT,
        orig_work: RECT,
    }

    static SAVED_WORKS: OnceLock<Mutex<Vec<SavedMonitorWork>>> = OnceLock::new();

    fn saved_works() -> &'static Mutex<Vec<SavedMonitorWork>> {
        SAVED_WORKS.get_or_init(|| Mutex::new(Vec::new()))
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe extern "system" fn enum_monitors_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        unsafe {
            let list = &mut *(lparam.0 as *mut Vec<SavedMonitorWork>);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut info).as_bool() {
                list.push(SavedMonitorWork {
                    full: info.rcMonitor,
                    orig_work: info.rcWork,
                });
            }
            BOOL(1)
        }
    }

    fn enumerate_monitors() -> Vec<SavedMonitorWork> {
        let mut list = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(
                HDC::default(),
                None,
                Some(enum_monitors_cb),
                LPARAM(&mut list as *mut Vec<SavedMonitorWork> as isize),
            );
        }
        list
    }

    fn set_work_area(mut rect: RECT) {
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_SETWORKAREA,
                0,
                Some(&mut rect as *mut RECT as *mut _),
                SPIF_SENDCHANGE,
            );
        }
    }

    fn rects_equal(a: RECT, b: RECT) -> bool {
        a.left == b.left && a.top == b.top && a.right == b.right && a.bottom == b.bottom
    }

    /// Expands every monitor's work area to the full screen so maximized apps fill the space
    /// left behind by the hidden Windows taskbar.
    pub fn expand_work_areas_to_full() {
        let current = enumerate_monitors();
        if current.is_empty() {
            return;
        }

        // Save original work areas once (only when at least one monitor has a taskbar inset)
        if let Ok(mut guard) = saved_works().lock() {
            if guard.is_empty() {
                *guard = current.clone();
            }
        }

        for mon in current {
            if !rects_equal(mon.orig_work, mon.full) {
                set_work_area(mon.full);
            }
        }
    }

    /// Restores each monitor's original work area when the Windows taskbar is shown again.
    pub fn restore_work_areas() {
        let saved = if let Ok(mut guard) = saved_works().lock() {
            let items = guard.clone();
            guard.clear();
            items
        } else {
            Vec::new()
        };

        let mut restored_any = false;
        for mon in saved {
            if !rects_equal(mon.orig_work, mon.full) {
                set_work_area(mon.orig_work);
                restored_any = true;
            }
        }

        // Fallback if freeDock launched while work area was already expanded (e.g. after a crash)
        if !restored_any {
            unsafe {
                let class = to_wide("Shell_TrayWnd");
                if let Ok(hwnd) = FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) {
                    if !hwnd.0.is_null() {
                        let mut tray_rect = RECT::default();
                        if GetWindowRect(hwnd, &mut tray_rect).is_ok() {
                            let tray_h = (tray_rect.bottom - tray_rect.top).max(0);
                            if tray_h > 0 && tray_h < 160 {
                                for mon in enumerate_monitors() {
                                    if tray_rect.left >= mon.full.left
                                        && tray_rect.right <= mon.full.right
                                        && tray_rect.bottom >= mon.full.bottom - 4
                                        && rects_equal(mon.orig_work, mon.full)
                                    {
                                        let mut r = mon.full;
                                        r.bottom -= tray_h;
                                        set_work_area(r);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    unsafe extern "system" fn enum_secondary_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let show = lparam.0 != 0;
            let mut buf = [0u16; 64];
            let len = GetClassNameW(hwnd, &mut buf);
            if len > 0 {
                let class = String::from_utf16_lossy(&buf[..len as usize]);
                if class == "Shell_SecondaryTrayWnd" {
                    let cmd = if show { SW_SHOW } else { SW_HIDE };
                    let _ = ShowWindow(hwnd, cmd);
                }
            }
            BOOL(1)
        }
    }

    pub fn set_taskbars_visible(visible: bool) {
        if !visible {
            // Enable Windows' native ABS_AUTOHIDE first so Explorer permanently releases the
            // bottom ~48px WorkArea for maximized windows (never shrinks WorkArea back!).
            set_windows_taskbar_autohide(true);
        } else {
            set_windows_taskbar_autohide(false);
        }

        unsafe {
            let class = to_wide("Shell_TrayWnd");
            if let Ok(hwnd) = FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) {
                if !hwnd.0.is_null() {
                    let currently_vis = IsWindowVisible(hwnd).as_bool();
                    if currently_vis != visible {
                        let _ = ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
                    }
                }
            }
            let _ = EnumWindows(Some(enum_secondary_cb), LPARAM(if visible { 1 } else { 0 }));
        }

        if visible {
            restore_work_areas();
        } else {
            expand_work_areas_to_full();
        }
    }
}

pub fn set_hidden(hidden: bool) {
    HIDE_NATIVE_TASKBAR.store(hidden, Ordering::Relaxed);
    #[cfg(windows)]
    win_impl::set_taskbars_visible(!hidden);
}

pub fn is_hidden() -> bool {
    HIDE_NATIVE_TASKBAR.load(Ordering::Relaxed)
}

pub fn restore_native_taskbar() {
    HIDE_NATIVE_TASKBAR.store(false, Ordering::Relaxed);
    #[cfg(windows)]
    win_impl::set_taskbars_visible(true);
}

pub fn enforce_hidden_if_enabled() {
    if HIDE_NATIVE_TASKBAR.load(Ordering::Relaxed) {
        #[cfg(windows)]
        win_impl::set_taskbars_visible(false);
    }
}

#[tauri::command]
pub fn set_hide_native_taskbar(hidden: bool) -> bool {
    set_hidden(hidden);
    hidden
}

#[tauri::command]
pub fn get_hide_native_taskbar() -> bool {
    is_hidden()
}

#[tauri::command]
pub fn restore_windows_taskbar() -> bool {
    restore_native_taskbar();
    true
}
