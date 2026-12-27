use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static STORE_LOCK: Mutex<()> = Mutex::new(());
static DND_LOCK: Mutex<()> = Mutex::new(());

fn horizon_data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData\\Roaming"))
        })?;
    Some(base.join("Horizon"))
}

fn store_file_path() -> Option<PathBuf> {
    horizon_data_dir().map(|d| d.join("harbor-store.json"))
}

fn dnd_file_path() -> Option<PathBuf> {
    horizon_data_dir().map(|d| d.join("dnd-state.json"))
}

fn read_map_from_disk(path: &PathBuf) -> HashMap<String, Value> {
    let Ok(bytes) = fs::read(path) else {
        return HashMap::new();
    };
    serde_json::from_slice::<HashMap<String, Value>>(&bytes).unwrap_or_default()
}

#[tauri::command]
pub fn load_persisted_store() -> HashMap<String, Value> {
    let _guard = STORE_LOCK.lock();
    let Some(path) = store_file_path() else {
        return HashMap::new();
    };
    read_map_from_disk(&path)
}

#[tauri::command]
pub fn save_persisted_entries(entries: HashMap<String, Value>) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    let _guard = STORE_LOCK.lock();
    let path = store_file_path().ok_or_else(|| "No APPDATA directory found".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut current = read_map_from_disk(&path);
    for (k, v) in entries {
        current.insert(k, v);
    }

    let json = serde_json::to_vec_pretty(&current).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &json).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, &path).is_err() {
        fs::write(&path, &json).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DndStatus {
    pub enabled: bool,
    pub horizon: bool,
    pub windows: bool,
}

#[cfg(windows)]
fn read_windows_dnd_state() -> bool {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryWnfStateData(
            state_name: *const [u32; 2],
            type_id: *const core::ffi::c_void,
            explicit_scope: *const core::ffi::c_void,
            change_stamp: *mut u32,
            buffer: *mut u8,
            buffer_size: *mut u32,
        ) -> i32;
    }

    // WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED (0 = Off, 1 = Priority/DND, 2 = Alarms)
    const WNF_QUIET_HOURS: [u32; 2] = [0xA3BF_1C75, 0x0D83_063E];
    let mut change_stamp: u32 = 0;
    let mut buf = [0u8; 16];
    let mut buf_size: u32 = buf.len() as u32;
    let status = unsafe {
        NtQueryWnfStateData(
            &WNF_QUIET_HOURS,
            core::ptr::null(),
            core::ptr::null(),
            &mut change_stamp,
            buf.as_mut_ptr(),
            &mut buf_size,
        )
    };
    if status == 0 && buf_size >= 4 {
        u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) != 0
    } else {
        false
    }
}

#[cfg(not(windows))]
fn read_windows_dnd_state() -> bool {
    false
}

#[cfg(windows)]
#[allow(dead_code)]
fn set_windows_dnd_state(enabled: bool) -> bool {
    use core::ffi::c_void;
    use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    #[repr(C)]
    struct QuietHoursSettingsVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_user_selected_profile: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> HRESULT,
        put_user_selected_profile: unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT,
    }

    const CLSID_QUIET_HOURS_SETTINGS: GUID = GUID::from_values(
        0xF533_21FA,
        0x34F8,
        0x4B7F,
        [0xB9, 0xA3, 0x36, 0x18, 0x77, 0xCB, 0x94, 0xCF],
    );
    const IID_IQUIET_HOURS_SETTINGS: GUID = GUID::from_values(
        0x6BFF_4732,
        0x81EC,
        0x4FFB,
        [0xAE, 0x67, 0xB6, 0xC1, 0xBC, 0x29, 0x63, 0x1F],
    );

    let profile: Vec<u16> = if enabled {
        "Microsoft.QuietHoursProfile.PriorityOnly\0"
    } else {
        "Microsoft.QuietHoursProfile.Unrestricted\0"
    }
    .encode_utf16()
    .collect();

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(unknown): windows::core::Result<IUnknown> =
            CoCreateInstance(&CLSID_QUIET_HOURS_SETTINGS, None, CLSCTX_ALL)
        else {
            return false;
        };

        let mut obj: *mut c_void = core::ptr::null_mut();
        let qi_hr = unknown.query(&IID_IQUIET_HOURS_SETTINGS, &mut obj);
        if qi_hr.is_err() || obj.is_null() {
            return false;
        }

        let vtbl = *(obj as *const *const QuietHoursSettingsVtbl);
        let put_hr = ((*vtbl).put_user_selected_profile)(obj, PCWSTR(profile.as_ptr()));
        let _ = ((*vtbl).release)(obj);
        put_hr.is_ok()
    }
}

#[cfg(not(windows))]
fn set_windows_dnd_state(_enabled: bool) -> bool {
    false
}

fn read_horizon_dnd_file() -> bool {
    let _guard = DND_LOCK.lock();
    let Some(path) = dnd_file_path() else {
        return false;
    };
    let Ok(bytes) = fs::read(&path) else {
        return false;
    };
    serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|v| v.get("enabled").and_then(|b| b.as_bool()))
        .unwrap_or(false)
}

fn write_horizon_dnd_file(enabled: bool) -> Result<(), String> {
    let _guard = DND_LOCK.lock();
    let path = dnd_file_path().ok_or_else(|| "No APPDATA directory found".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let payload = serde_json::json!({ "enabled": enabled });
    let json = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &json).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, &path).is_err() {
        fs::write(&path, &json).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

#[tauri::command]
pub fn get_do_not_disturb() -> DndStatus {
    let horizon = read_horizon_dnd_file();
    let windows = read_windows_dnd_state();
    DndStatus {
        enabled: horizon,
        horizon,
        windows,
    }
}

#[tauri::command]
pub async fn set_do_not_disturb(enabled: bool) -> Result<DndStatus, String> {
    tokio::task::spawn_blocking(move || -> Result<DndStatus, String> {
        write_horizon_dnd_file(enabled)?;
        Ok(get_do_not_disturb())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn open_windows_dnd_settings() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

        let _ = std::process::Command::new("explorer.exe")
            .arg("ms-settings:notifications")
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
            .spawn();
    }
}
