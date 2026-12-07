use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
pub struct CallState {
    pub active: bool,
    pub app: String,
    pub started_at_ms: i64,
    pub camera_active: bool,
    pub mic_muted: bool,
    pub speaker_muted: bool,
}

#[cfg(windows)]
mod win_impl {
    use super::CallState;
    use std::sync::Mutex;
    use windows::core::{Interface, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eCapture, eCommunications, eConsole, eRender, AudioSessionStateActive, EDataFlow,
        IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator,
        DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_READ, REG_QWORD,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible, SetForegroundWindow,
        ShowWindow, SW_RESTORE,
    };

    const FILETIME_UNIX_EPOCH_DIFF: i64 = 116_444_736_000_000_000;
    static ACTIVE_SESSION: Mutex<Option<(String, i64)>> = Mutex::new(None);

    fn now_unix_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn query_qword(hkey: HKEY, name: &str) -> Option<i64> {
        let wname = to_wide(name);
        let mut val: u64 = 0;
        let mut size = std::mem::size_of::<u64>() as u32;
        let mut reg_type = windows::Win32::System::Registry::REG_VALUE_TYPE(0);
        unsafe {
            let status = RegQueryValueExW(
                hkey,
                PCWSTR(wname.as_ptr()),
                None,
                Some(&mut reg_type),
                Some(&mut val as *mut u64 as *mut u8),
                Some(&mut size),
            );
            if status.is_ok() && reg_type == REG_QWORD {
                Some(val as i64)
            } else {
                None
            }
        }
    }

    fn is_call_app(raw: &str) -> bool {
        let lower = raw.to_ascii_lowercase();
        const ALLOWED: &[&str] = &[
            "discord",
            "vesktop",
            "whatsapp",
            "telegram",
            "teams",
            "zoom",
            "slack",
            "skype",
            "webex",
            "signal",
            "viber",
            "teamspeak",
            "mumble",
            "chrome",
            "msedge",
            "edge",
            "firefox",
            "brave",
            "opera",
            "arc",
        ];
        ALLOWED.iter().any(|k| lower.contains(k))
    }

    fn format_app_name(raw_key: &str) -> String {
        let lower = raw_key.to_ascii_lowercase();
        if lower.contains("vesktop") {
            return "Vesktop".to_string();
        }
        if lower.contains("discord") {
            return "Discord".to_string();
        }
        if lower.contains("whatsapp") {
            return "WhatsApp".to_string();
        }
        if lower.contains("telegram") {
            return "Telegram".to_string();
        }
        if lower.contains("teams") {
            return "Teams".to_string();
        }
        if lower.contains("zoom") {
            return "Zoom".to_string();
        }
        if lower.contains("chrome") {
            return "Chrome".to_string();
        }
        if lower.contains("msedge") || lower.contains("edge") {
            return "Edge".to_string();
        }
        if lower.contains("firefox") {
            return "Firefox".to_string();
        }
        if lower.contains("brave") {
            return "Brave".to_string();
        }
        if lower.contains("slack") {
            return "Slack".to_string();
        }
        if lower.contains("obs") {
            return "OBS".to_string();
        }

        let cleaned = raw_key.replace('#', "\\");
        let last = cleaned
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(&cleaned)
            .split('_')
            .next()
            .unwrap_or(&cleaned);
        let no_ext = last.strip_suffix(".exe").unwrap_or(last);
        if no_ext.is_empty() {
            "Llamada".to_string()
        } else {
            no_ext.to_string()
        }
    }

    fn process_name_from_pid(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 512];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut size,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            if ok && size > 0 {
                let path = String::from_utf16_lossy(&buf[..size as usize]);
                Some(format_app_name(&path))
            } else {
                None
            }
        }
    }

    /// Scans all active Windows WASAPI capture devices for an active audio capture session
    /// (works reliably for Electron/Chromium apps like Vesktop, Discord, Chrome, Teams, etc.).
    fn find_active_wasapi_capture_app() -> Option<String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let collection = enumerator
                .EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)
                .ok()?;
            let count = collection.GetCount().ok()?;

            for dev_idx in 0..count {
                let Ok(device) = collection.Item(dev_idx) else {
                    continue;
                };
                let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                    continue;
                };
                let Ok(session_enum) = mgr.GetSessionEnumerator() else {
                    continue;
                };
                let Ok(sess_count) = session_enum.GetCount() else {
                    continue;
                };

                for s_idx in 0..sess_count {
                    let Ok(ctrl) = session_enum.GetSession(s_idx) else {
                        continue;
                    };
                    if ctrl.GetState().ok() != Some(AudioSessionStateActive) {
                        continue;
                    }
                    let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                        continue;
                    };
                    let pid = ctrl2.GetProcessId().unwrap_or(0);
                    if let Some(app_name) = process_name_from_pid(pid) {
                        if !is_call_app(&app_name) {
                            continue;
                        }
                        return Some(app_name);
                    }
                }
            }
        }
        None
    }

    fn scan_consent_subkeys(base_path: &str) -> Option<(String, i64)> {
        let wbase = to_wide(base_path);
        let mut hkey = HKEY::default();
        unsafe {
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wbase.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
            .is_err()
            {
                return None;
            }
        }

        let mut best: Option<(String, i64)> = None;
        let mut idx = 0u32;
        loop {
            let mut name_buf = [0u16; 512];
            let mut name_len = name_buf.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    hkey,
                    idx,
                    PWSTR(name_buf.as_mut_ptr()),
                    &mut name_len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
            };
            if status.is_err() {
                break;
            }
            idx += 1;

            let sub_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            if sub_name.eq_ignore_ascii_case("NonPackaged") {
                continue;
            }

            let full_sub = format!("{}\\{}", base_path, sub_name);
            let wsub = to_wide(&full_sub);
            let mut sub_hkey = HKEY::default();
            unsafe {
                if RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(wsub.as_ptr()),
                    0,
                    KEY_READ,
                    &mut sub_hkey,
                )
                .is_ok()
                {
                    let start = query_qword(sub_hkey, "LastUsedTimeStart").unwrap_or(0);
                    let stop = query_qword(sub_hkey, "LastUsedTimeStop").unwrap_or(-1);
                    let _ = RegCloseKey(sub_hkey);

                    if stop == 0 && start > FILETIME_UNIX_EPOCH_DIFF {
                        let app_name = format_app_name(&sub_name);
                        if !is_call_app(&app_name) {
                            continue;
                        }
                        let started_ms = (start - FILETIME_UNIX_EPOCH_DIFF) / 10_000;
                        if best.as_ref().map(|(_, t)| started_ms > *t).unwrap_or(true) {
                            best = Some((app_name, started_ms));
                        }
                    }
                }
            }
        }

        unsafe {
            let _ = RegCloseKey(hkey);
        }
        best
    }

    fn find_active_device_user(capability: &str) -> Option<(String, i64)> {
        let base = format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{}",
            capability
        );
        let non_packaged = format!("{}\\NonPackaged", base);

        let a = scan_consent_subkeys(&base);
        let b = scan_consent_subkeys(&non_packaged);

        match (a, b) {
            (Some(x), Some(y)) => {
                if y.1 > x.1 {
                    Some(y)
                } else {
                    Some(x)
                }
            }
            (Some(x), None) => Some(x),
            (None, Some(y)) => Some(y),
            (None, None) => None,
        }
    }

    fn get_mute_role(flow: EDataFlow, role: windows::Win32::Media::Audio::ERole) -> Option<bool> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator.GetDefaultAudioEndpoint(flow, role).ok()?;
            let vol = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?;
            vol.GetMute().ok().map(|b| b.as_bool())
        }
    }

    fn get_mute(flow: EDataFlow) -> bool {
        let console = get_mute_role(flow, eConsole).unwrap_or(false);
        let comms = get_mute_role(flow, eCommunications).unwrap_or(false);
        console || comms
    }

    fn set_mute(flow: EDataFlow, muted: bool) -> Result<(), String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| e.to_string())?;
            let mut applied = false;
            for role in [eConsole, eCommunications] {
                if let Ok(device) = enumerator.GetDefaultAudioEndpoint(flow, role) {
                    if let Ok(vol) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        if vol.SetMute(muted, std::ptr::null()).is_ok() {
                            applied = true;
                        }
                    }
                }
            }
            if applied {
                Ok(())
            } else {
                Err("No se encontró el dispositivo de audio predeterminado".to_string())
            }
        }
    }

    pub fn read_call_state() -> CallState {
        let consent_mic = find_active_device_user("microphone");
        let wasapi_mic = find_active_wasapi_capture_app();
        let cam_active = find_active_device_user("webcam");

        let detected = match (consent_mic, wasapi_mic) {
            (Some((app, started_ms)), _) => Some((app, Some(started_ms))),
            (None, Some(app)) => Some((app, None)),
            (None, None) => None,
        };

        let Some((app, consent_started)) = detected else {
            if let Ok(mut guard) = ACTIVE_SESSION.lock() {
                *guard = None;
            }
            return CallState::default();
        };

        let started_at_ms = if let Some(ts) = consent_started {
            if let Ok(mut guard) = ACTIVE_SESSION.lock() {
                *guard = Some((app.clone(), ts));
            }
            ts
        } else if let Ok(mut guard) = ACTIVE_SESSION.lock() {
            match &*guard {
                Some((prev_app, prev_ts)) if prev_app == &app => *prev_ts,
                _ => {
                    let now = now_unix_ms();
                    *guard = Some((app.clone(), now));
                    now
                }
            }
        } else {
            now_unix_ms()
        };

        CallState {
            active: true,
            app,
            started_at_ms,
            camera_active: cam_active.is_some(),
            mic_muted: get_mute(eCapture),
            speaker_muted: get_mute(eRender),
        }
    }

    pub fn toggle_mic() -> Result<bool, String> {
        let next = !get_mute(eCapture);
        set_mute(eCapture, next)?;
        Ok(next)
    }

    pub fn toggle_deafen() -> Result<(bool, bool), String> {
        let currently_deaf = get_mute(eRender);
        let next = !currently_deaf;
        set_mute(eRender, next)?;
        let _ = set_mute(eCapture, next);
        Ok((next, next))
    }

    struct FocusSearch {
        needle: String,
        found: Option<HWND>,
    }

    unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let search = &mut *(lparam.0 as *mut FocusSearch);
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = GetWindowTextW(hwnd, &mut buf);
            if copied > 0 {
                let title = String::from_utf16_lossy(&buf[..copied as usize]).to_ascii_lowercase();
                if title.contains(&search.needle) && !title.contains("freenusa") {
                    search.found = Some(hwnd);
                    return BOOL(0);
                }
            }
            BOOL(1)
        }
    }

    pub fn focus_app_window(app_name: &str) -> Result<(), String> {
        let needle = app_name.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return Ok(());
        }
        let mut search = FocusSearch {
            needle,
            found: None,
        };
        unsafe {
            let _ = EnumWindows(
                Some(enum_windows_cb),
                LPARAM(&mut search as *mut FocusSearch as isize),
            );
            if let Some(hwnd) = search.found {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
        Ok(())
    }
}

#[tauri::command]
pub async fn get_call_state() -> CallState {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(win_impl::read_call_state)
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        CallState::default()
    }
}

#[tauri::command]
pub async fn toggle_mic_mute() -> Result<bool, String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(win_impl::toggle_mic)
            .await
            .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

#[tauri::command]
pub async fn toggle_deafen() -> Result<(bool, bool), String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(win_impl::toggle_deafen)
            .await
            .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        Ok((false, false))
    }
}

#[tauri::command]
pub async fn focus_call_window(app_name: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(move || win_impl::focus_app_window(&app_name))
            .await
            .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}
