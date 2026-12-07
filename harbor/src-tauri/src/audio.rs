use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct AudioSessionInfo {
    pub pid: u32,
    pub name: String,
    pub volume: u32,
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct AudioState {
    pub volume: u32,
    pub muted: bool,
    pub sessions: Vec<AudioSessionInfo>,
    pub output_devices: Vec<AudioDeviceInfo>,
    pub input_devices: Vec<AudioDeviceInfo>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct PowerStatus {
    pub has_battery: bool,
    pub percent: u8,
    pub charging: bool,
}

#[cfg(windows)]
mod win_impl {
    use super::{AudioDeviceInfo, AudioSessionInfo, AudioState, PowerStatus};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR, PWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eCapture, eCommunications, eConsole, eMultimedia, eRender, AudioSessionStateActive,
        EDataFlow, ERole, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
        STGM_READ,
    };
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

    // PKEY_Device_FriendlyName = {A45C254E-DF1C-4EFD-8020-67D146A850E0}, 14
    const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 14,
    };

    // Undocumented but universal Windows Vista/7/10/11 IPolicyConfig COM interface
    const CLSID_POLICY_CONFIG_CLIENT: GUID =
        GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn list_endpoints(enumerator: &IMMDeviceEnumerator, flow: EDataFlow) -> Vec<AudioDeviceInfo> {
        let mut list = Vec::new();
        unsafe {
            let default_id = enumerator
                .GetDefaultAudioEndpoint(flow, eConsole)
                .ok()
                .and_then(|d| {
                    let pw = d.GetId().ok()?;
                    let s = pw.to_string().ok();
                    CoTaskMemFree(Some(pw.0 as *const _));
                    s
                })
                .unwrap_or_default();

            let Ok(collection) = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else {
                return list;
            };
            let Ok(count) = collection.GetCount() else {
                return list;
            };

            for idx in 0..count {
                let Ok(dev) = collection.Item(idx) else {
                    continue;
                };
                let Ok(id_pw) = dev.GetId() else {
                    continue;
                };
                let id = id_pw.to_string().unwrap_or_default();
                CoTaskMemFree(Some(id_pw.0 as *const _));
                if id.is_empty() {
                    continue;
                }

                let name = dev
                    .OpenPropertyStore(STGM_READ)
                    .ok()
                    .and_then(|store| {
                        let mut pv = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME).ok()?;
                        let text = pv.to_string();
                        let _ = PropVariantClear(&mut pv);
                        if text.trim().is_empty() {
                            None
                        } else {
                            Some(text)
                        }
                    })
                    .unwrap_or_else(|| "Dispositivo de audio".to_string());

                let is_default = id.eq_ignore_ascii_case(&default_id);
                list.push(AudioDeviceInfo {
                    id,
                    name,
                    is_default,
                });
            }
        }

        list.sort_by(|a, b| {
            b.is_default
                .cmp(&a.is_default)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        list
    }

    pub fn set_default_audio_endpoint(device_id: &str) -> Result<(), String> {
        let wide = to_wide(device_id);
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let unk: IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)
                .map_err(|e| e.to_string())?;

            let mut policy_ptr: *mut c_void = std::ptr::null_mut();
            let qi_hr = unk.query(&IID_IPOLICY_CONFIG, &mut policy_ptr);
            if qi_hr.is_err() || policy_ptr.is_null() {
                return Err(format!("IPolicyConfig no disponible ({:?})", qi_hr));
            }

            let vtable = *(policy_ptr as *const *const usize);
            type SetDefaultEndpointFn =
                unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT;
            type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;

            let set_default_fn: SetDefaultEndpointFn = std::mem::transmute(*vtable.add(13));
            let release_fn: ReleaseFn = std::mem::transmute(*vtable.add(2));

            let mut last_err = None;
            for role in [eConsole, eMultimedia, eCommunications] {
                let hr = set_default_fn(policy_ptr, PCWSTR(wide.as_ptr()), role);
                if hr.is_err() {
                    last_err = Some(format!("{:?}", hr));
                }
            }

            release_fn(policy_ptr);

            if let Some(err) = last_err {
                return Err(err);
            }
        }
        Ok(())
    }

    fn friendly_process_name(pid: u32) -> Option<String> {
        if pid == 0 {
            return Some("Sistema".to_string());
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
            if !ok || size == 0 {
                return None;
            }
            let path = String::from_utf16_lossy(&buf[..size as usize]);
            let file = path.rsplit(['\\', '/']).next().unwrap_or(&path);
            let stem = file
                .strip_suffix(".exe")
                .or_else(|| file.strip_suffix(".EXE"))
                .unwrap_or(file);
            let mut chars = stem.chars();
            let pretty = match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => stem.to_string(),
            };
            Some(pretty)
        }
    }

    pub fn read_audio_state() -> AudioState {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return AudioState::default();
            };

            let output_devices = list_endpoints(&enumerator, eRender);
            let input_devices = list_endpoints(&enumerator, eCapture);

            let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
                return AudioState {
                    output_devices,
                    input_devices,
                    ..Default::default()
                };
            };

            let (volume, muted) = device
                .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                .ok()
                .map(|ep| {
                    let v = ep.GetMasterVolumeLevelScalar().unwrap_or(0.5);
                    let m = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    ((v * 100.0).round().clamp(0.0, 100.0) as u32, m)
                })
                .unwrap_or((50, false));

            let mut sessions_map: HashMap<u32, AudioSessionInfo> = HashMap::new();
            if let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
                if let Ok(se) = mgr.GetSessionEnumerator() {
                    if let Ok(count) = se.GetCount() {
                        for idx in 0..count {
                            let Ok(ctrl) = se.GetSession(idx) else {
                                continue;
                            };
                            if ctrl.GetState().ok() != Some(AudioSessionStateActive) {
                                continue;
                            }
                            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                                continue;
                            };
                            let pid = ctrl2.GetProcessId().unwrap_or(0);
                            if pid == 0 || pid == std::process::id() {
                                continue;
                            }
                            let Ok(simple) = ctrl.cast::<ISimpleAudioVolume>() else {
                                continue;
                            };
                            let sv = simple.GetMasterVolume().unwrap_or(1.0);
                            let sm = simple.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                            let name = friendly_process_name(pid)
                                .unwrap_or_else(|| format!("App {}", pid));

                            sessions_map.entry(pid).or_insert(AudioSessionInfo {
                                pid,
                                name,
                                volume: (sv * 100.0).round().clamp(0.0, 100.0) as u32,
                                muted: sm,
                            });
                        }
                    }
                }
            }

            let mut sessions: Vec<AudioSessionInfo> = sessions_map.into_values().collect();
            sessions.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

            AudioState {
                volume,
                muted,
                sessions,
                output_devices,
                input_devices,
            }
        }
    }

    pub fn set_master_vol(level: u32) -> Result<u32, String> {
        let clamped = level.min(100);
        let scalar = clamped as f32 / 100.0;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| e.to_string())?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            let ep = device
                .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null())
                .map_err(|e| e.to_string())?;
            if clamped > 0 {
                let _ = ep.SetMute(false, std::ptr::null());
            }
        }
        Ok(clamped)
    }

    pub fn toggle_mute() -> Result<bool, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| e.to_string())?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            let ep = device
                .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            let curr = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let next = !curr;
            ep.SetMute(next, std::ptr::null())
                .map_err(|e| e.to_string())?;
            Ok(next)
        }
    }

    pub fn update_session(pid: u32, level: Option<u32>, toggle_mute: bool) -> Result<(), String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| e.to_string())?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            let mgr = device
                .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            let se = mgr.GetSessionEnumerator().map_err(|e| e.to_string())?;
            let count = se.GetCount().map_err(|e| e.to_string())?;
            for idx in 0..count {
                let Ok(ctrl) = se.GetSession(idx) else {
                    continue;
                };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                if ctrl2.GetProcessId().unwrap_or(0) != pid {
                    continue;
                }
                if let Ok(simple) = ctrl.cast::<ISimpleAudioVolume>() {
                    if let Some(v) = level {
                        let scalar = v.min(100) as f32 / 100.0;
                        let _ = simple.SetMasterVolume(scalar, std::ptr::null());
                        if v > 0 {
                            let _ = simple.SetMute(false, std::ptr::null());
                        }
                    }
                    if toggle_mute {
                        let cur = simple.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        let _ = simple.SetMute(!cur, std::ptr::null());
                    }
                }
            }
        }
        Ok(())
    }

    pub fn read_power_status() -> PowerStatus {
        let mut sps = SYSTEM_POWER_STATUS::default();
        unsafe {
            if GetSystemPowerStatus(&mut sps).is_ok() {
                let no_battery = (sps.BatteryFlag & 128) != 0 || sps.BatteryLifePercent == 255;
                if no_battery {
                    return PowerStatus::default();
                }
                return PowerStatus {
                    has_battery: true,
                    percent: sps.BatteryLifePercent.min(100),
                    charging: sps.ACLineStatus == 1,
                };
            }
        }
        PowerStatus::default()
    }
}

#[tauri::command]
pub async fn get_audio_state() -> AudioState {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(win_impl::read_audio_state)
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        AudioState::default()
    }
}

#[tauri::command]
pub async fn set_default_audio_device(device_id: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(move || win_impl::set_default_audio_endpoint(&device_id))
            .await
            .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = device_id;
        Ok(())
    }
}

#[tauri::command]
pub async fn set_master_volume(level: u32) -> Result<u32, String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(move || win_impl::set_master_vol(level))
            .await
            .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        Ok(level)
    }
}

#[tauri::command]
pub async fn toggle_master_mute() -> Result<bool, String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(win_impl::toggle_mute)
            .await
            .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

#[tauri::command]
pub async fn set_session_volume(pid: u32, level: u32) -> Result<(), String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(move || win_impl::update_session(pid, Some(level), false))
            .await
            .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

#[tauri::command]
pub async fn toggle_session_mute(pid: u32) -> Result<(), String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(move || win_impl::update_session(pid, None, true))
            .await
            .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

#[tauri::command]
pub async fn get_power_status() -> PowerStatus {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(win_impl::read_power_status)
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        PowerStatus::default()
    }
}
