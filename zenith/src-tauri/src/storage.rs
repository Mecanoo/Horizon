use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static STORE_LOCK: Mutex<()> = Mutex::new(());

fn store_file_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData\\Roaming"))
        })?;
    Some(base.join("Horizon").join("zenith-store.json"))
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
