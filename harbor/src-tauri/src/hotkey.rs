use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;
use tauri::AppHandle;

const PRESET_NONE: u32 = 0;
const PRESET_ALT_SPACE: u32 = 1;
const PRESET_CTRL_SPACE: u32 = 2;
const PRESET_ALT_Q: u32 = 3;

static ACTIVE_PRESET: AtomicU32 = AtomicU32::new(PRESET_ALT_SPACE);
static HOTKEY_THREAD_ID: OnceLock<u32> = OnceLock::new();

fn parse_preset(preset: &str) -> u32 {
    match preset {
        "none" => PRESET_NONE,
        "ctrl_space" => PRESET_CTRL_SPACE,
        "alt_q" => PRESET_ALT_Q,
        _ => PRESET_ALT_SPACE,
    }
}

#[cfg(windows)]
mod win_impl {
    use super::{
        ACTIVE_PRESET, HOTKEY_THREAD_ID, PRESET_ALT_Q, PRESET_ALT_SPACE, PRESET_CTRL_SPACE,
        PRESET_NONE,
    };
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::mpsc::{self, Sender};
    use std::sync::OnceLock;
    use tauri::{AppHandle, Emitter};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::{
        GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, SendInput, UnregisterHotKey, HOT_KEY_MODIFIERS, INPUT, INPUT_0,
        INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
        MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VIRTUAL_KEY, VK_CONTROL, VK_F23, VK_LCONTROL, VK_LWIN,
        VK_RWIN, VK_SPACE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
        UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, MSG,
        PM_NOREMOVE, WH_KEYBOARD_LL, WM_APP, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
        WM_SYSKEYUP,
    };

    const HOTKEY_ID_PRESET: i32 = 1;
    const HOTKEY_ID_F23: i32 = 2;
    pub const WM_RELOAD_HOTKEY: u32 = WM_APP + 1;

    /// Magic tag placed in `dwExtraInfo` of our synthetic combo replay so the hook ignores it.
    const MAGIC_INJECTED: usize = 0x4841_5242; // "HARB"

    static WIN_HELD: AtomicBool = AtomicBool::new(false);
    static WIN_FORWARDED: AtomicBool = AtomicBool::new(false);
    static WIN_VK: AtomicU32 = AtomicU32::new(0);
    static WIN_SCAN: AtomicU32 = AtomicU32::new(0);
    static WIN_DOWN_TICK: AtomicU32 = AtomicU32::new(0);
    static WORKER_TX: OnceLock<Sender<()>> = OnceLock::new();

    // Fallback state when Harbor's own WebView2 `<input>` has focus and antivirus browser
    // keyboard protection suppresses user-mode `WH_KEYBOARD_LL` callbacks.
    static WV_WIN_HELD: AtomicBool = AtomicBool::new(false);
    static WV_WIN_COMBO: AtomicBool = AtomicBool::new(false);
    static WV_WIN_DOWN_MS: AtomicU32 = AtomicU32::new(0);
    static WV_MASK_UNTIL_MS: AtomicU32 = AtomicU32::new(0);

    fn monotonic_ms32() -> u32 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| (d.as_millis() & 0xFFFF_FFFF) as u32)
            .unwrap_or(0)
    }

    fn disarm_start_menu_with_lctrl() {
        const SCAN_LCONTROL: u16 = 0x1D;
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LCONTROL,
                        wScan: SCAN_LCONTROL,
                        dwFlags: KEYBD_EVENT_FLAGS(0),
                        time: 0,
                        dwExtraInfo: MAGIC_INJECTED,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LCONTROL,
                        wScan: SCAN_LCONTROL,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: MAGIC_INJECTED,
                    },
                },
            },
        ];
        unsafe {
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }

    /// Called synchronously from WebView2's `AcceleratorKeyPressed` when Harbor itself has focus.
    /// If Bitdefender suppressed `WH_KEYBOARD_LL` for the focused WebView2 input, `Win` arrives here!
    pub fn handle_webview_accelerator_key(vk: u32, is_down: bool, is_repeat: bool) -> bool {
        if ACTIVE_PRESET.load(Ordering::Relaxed) == PRESET_NONE {
            return false;
        }

        let is_win = vk == VK_LWIN.0 as u32 || vk == VK_RWIN.0 as u32;
        let is_ctrl = vk == VK_CONTROL.0 as u32 || vk == VK_LCONTROL.0 as u32;
        let now = monotonic_ms32();

        // Swallow our own synthetic LCtrl mask tap (arrives within ~1ms) so WebView2 never sees it
        if is_ctrl && now.wrapping_sub(WV_MASK_UNTIL_MS.load(Ordering::Relaxed)) < 35 {
            return true;
        }

        if is_down {
            if is_win {
                let was_held = WV_WIN_HELD.load(Ordering::Relaxed);
                let prev_ms = WV_WIN_DOWN_MS.load(Ordering::Relaxed);
                let stale = was_held && now.wrapping_sub(prev_ms) > 3500;
                if !was_held || stale || !is_repeat {
                    if !was_held || stale {
                        WV_WIN_HELD.store(true, Ordering::SeqCst);
                        WV_WIN_COMBO.store(false, Ordering::SeqCst);
                        WV_WIN_DOWN_MS.store(now, Ordering::Relaxed);
                        WV_MASK_UNTIL_MS.store(now, Ordering::Relaxed);
                        // Disarm Windows Start Menu immediately while Win is still held down
                        disarm_start_menu_with_lctrl();
                    }
                }
                return true;
            } else if WV_WIN_HELD.load(Ordering::Relaxed) {
                WV_WIN_COMBO.store(true, Ordering::SeqCst);
            }
        } else if is_win {
            let was_wv_held = WV_WIN_HELD.swap(false, Ordering::SeqCst);
            let used_combo = WV_WIN_COMBO.swap(false, Ordering::SeqCst);
            if was_wv_held && !used_combo {
                if let Some(tx) = WORKER_TX.get() {
                    let _ = tx.send(());
                }
                return true;
            }
        }

        false
    }

    /// Atomically replays `[Win DOWN, OtherKey DOWN]` when the user presses any second key
    /// while holding `Win` (e.g. `Win + Shift + S`, `Win + D`, `Win + E`, `Win + L`, `Win + Arrows`).
    fn send_deferred_win_combo(
        win_vk: u16,
        win_scan: u16,
        other_vk: u16,
        other_scan: u16,
        other_extended: bool,
    ) {
        let other_flags = if other_extended {
            KEYEVENTF_EXTENDEDKEY
        } else {
            KEYBD_EVENT_FLAGS(0)
        };
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(win_vk),
                        wScan: win_scan,
                        dwFlags: KEYEVENTF_EXTENDEDKEY,
                        time: 0,
                        dwExtraInfo: MAGIC_INJECTED,
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(other_vk),
                        wScan: other_scan,
                        dwFlags: other_flags,
                        time: 0,
                        dwExtraInfo: MAGIC_INJECTED,
                    },
                },
            },
        ];
        unsafe {
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }

    /// Deferred `Win DOWN` low-level keyboard hook (0% Windows Start Menu leaks):
    /// - Swallows `Win DOWN` initially so Windows never arms the Start Menu at all.
    /// - If the user releases `Win` without pressing another key: swallows `Win UP` too and
    ///   toggles Harbor Launcher. Windows never saw `Win` pressed or released, so Start Menu
    ///   cannot possibly open.
    /// - If the user presses ANY other key while holding `Win` (e.g. `Win+Shift+S`, `Win+D`,
    ///   `Win+E`, `Win+L`, `Win+V`, `Win+Tab`, `Win+Arrows`): atomically replays `[Win DOWN, Key DOWN]`
    ///   and lets all subsequent keys and `Win UP` flow natively to Windows.
    unsafe extern "system" fn ll_keyboard_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe {
            if code >= 0 && lparam.0 != 0 && ACTIVE_PRESET.load(Ordering::Relaxed) != PRESET_NONE {
                let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
                let is_injected =
                    (kb.flags.0 & LLKHF_INJECTED.0) != 0 || kb.dwExtraInfo == MAGIC_INJECTED;

                if !is_injected {
                    let msg = wparam.0 as u32;
                    let vk = kb.vkCode;
                    let is_win = vk == VK_LWIN.0 as u32 || vk == VK_RWIN.0 as u32;

                    if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                        if is_win {
                            let was_held = WIN_HELD.load(Ordering::Relaxed);
                            let was_forwarded = WIN_FORWARDED.load(Ordering::Relaxed);
                            let prev_tick = WIN_DOWN_TICK.load(Ordering::Relaxed);
                            // Self-heal if an earlier forwarded Win UP was lost to Lock Screen (Win+L) or UAC
                            let stale = was_held && kb.time.wrapping_sub(prev_tick) > 3500;

                            if !was_held || was_forwarded || stale {
                                WIN_HELD.store(true, Ordering::SeqCst);
                                WIN_FORWARDED.store(false, Ordering::SeqCst);
                                WIN_VK.store(vk, Ordering::Relaxed);
                                WIN_SCAN.store(kb.scanCode, Ordering::Relaxed);
                                WIN_DOWN_TICK.store(kb.time, Ordering::Relaxed);
                                return LRESULT(1);
                            }

                            // Auto-repeat while holding Win alone: keep swallowing
                            if !was_forwarded {
                                return LRESULT(1);
                            }
                        } else if WIN_HELD.load(Ordering::Relaxed) {
                            // First non-Win key pressed while Win is held -> replay [Win DOWN, Key DOWN]
                            if !WIN_FORWARDED.swap(true, Ordering::SeqCst) {
                                let win_vk = WIN_VK.load(Ordering::Relaxed) as u16;
                                let win_scan = WIN_SCAN.load(Ordering::Relaxed) as u16;
                                let other_ext = (kb.flags.0 & LLKHF_EXTENDED.0) != 0;
                                send_deferred_win_combo(
                                    win_vk,
                                    win_scan,
                                    vk as u16,
                                    kb.scanCode as u16,
                                    other_ext,
                                );
                                return LRESULT(1);
                            }
                        }
                    } else if (msg == WM_KEYUP || msg == WM_SYSKEYUP) && is_win {
                        let was_held = WIN_HELD.swap(false, Ordering::SeqCst);
                        let was_forwarded = WIN_FORWARDED.swap(false, Ordering::SeqCst);

                        if was_held && !was_forwarded {
                            if let Some(tx) = WORKER_TX.get() {
                                let _ = tx.send(());
                            }
                            return LRESULT(1);
                        }
                    }
                }
            }

            CallNextHookEx(HHOOK::default(), code, wparam, lparam)
        }
    }

    fn apply_preset(preset: u32) {
        unsafe {
            let _ = UnregisterHotKey(HWND::default(), HOTKEY_ID_PRESET);
            let (mods, vk): (HOT_KEY_MODIFIERS, u32) = match preset {
                PRESET_ALT_SPACE => (MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32),
                PRESET_CTRL_SPACE => (MOD_CONTROL | MOD_NOREPEAT, VK_SPACE.0 as u32),
                PRESET_ALT_Q => (MOD_ALT | MOD_NOREPEAT, 0x51), // 'Q'
                PRESET_NONE => return,
                _ => (MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32),
            };
            let _ = RegisterHotKey(HWND::default(), HOTKEY_ID_PRESET, mods, vk);
        }
    }

    pub fn notify_reload() {
        if let Some(&tid) = HOTKEY_THREAD_ID.get() {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_RELOAD_HOTKEY, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn trigger_toggle_launcher(app: &AppHandle) {
        let next_open = !crate::overlay::is_launcher_open();
        crate::overlay::set_launcher_open_flag(next_open);
        if next_open {
            crate::overlay::force_reveal_now(app);
            let _ = app.emit("set-launcher-open", true);
        } else {
            let _ = app.emit("set-launcher-open", false);
            std::thread::sleep(std::time::Duration::from_millis(30));
            crate::overlay::restore_previous_focus();
        }
    }

    /// Spawns two decoupled threads:
    /// 1. Worker thread: executes UI/focus transitions (`trigger_toggle_launcher`) off the hook thread.
    /// 2. High-priority hook pump thread (`THREAD_PRIORITY_HIGHEST`): runs strictly `GetMessageW`.
    pub fn spawn_hotkey_thread(app: AppHandle) {
        let (tx, rx) = mpsc::channel::<()>();
        let _ = WORKER_TX.set(tx.clone());

        let worker_app = app.clone();
        std::thread::spawn(move || {
            while rx.recv().is_ok() {
                trigger_toggle_launcher(&worker_app);
            }
        });

        std::thread::spawn(move || unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);

            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_NOREMOVE);

            let tid = GetCurrentThreadId();
            let _ = HOTKEY_THREAD_ID.set(tid);

            apply_preset(ACTIVE_PRESET.load(Ordering::Relaxed));
            let _ = RegisterHotKey(HWND::default(), HOTKEY_ID_F23, MOD_NOREPEAT, VK_F23.0 as u32);
            let hook = SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(ll_keyboard_proc),
                HINSTANCE::default(),
                0,
            )
            .ok();

            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                if msg.message == WM_RELOAD_HOTKEY {
                    WIN_HELD.store(false, Ordering::SeqCst);
                    WIN_FORWARDED.store(false, Ordering::SeqCst);
                    apply_preset(ACTIVE_PRESET.load(Ordering::Relaxed));
                } else if msg.message == WM_HOTKEY {
                    let id = msg.wParam.0 as i32;
                    if id == HOTKEY_ID_PRESET || id == HOTKEY_ID_F23 {
                        let _ = tx.send(());
                    }
                }
            }

            if let Some(h) = hook {
                let _ = UnhookWindowsHookEx(h);
            }
            let _ = UnregisterHotKey(HWND::default(), HOTKEY_ID_PRESET);
            let _ = UnregisterHotKey(HWND::default(), HOTKEY_ID_F23);
        });
    }
}

pub fn start_hotkey_listener(app: AppHandle) {
    #[cfg(windows)]
    win_impl::spawn_hotkey_thread(app);
    #[cfg(not(windows))]
    let _ = app;
}

#[cfg(windows)]
pub fn on_webview_accelerator_key(vk: u32, is_down: bool, is_repeat: bool) -> bool {
    win_impl::handle_webview_accelerator_key(vk, is_down, is_repeat)
}

#[tauri::command]
pub fn set_launcher_hotkey(preset: String) {
    ACTIVE_PRESET.store(parse_preset(&preset), Ordering::Relaxed);
    #[cfg(windows)]
    win_impl::notify_reload();
}
