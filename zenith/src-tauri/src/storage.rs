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

const SETTINGS_KEY: &str = "freenusa_settings_v1";
const LEGACY_DISCORD_SECRET_KEYS: [&str; 3] = [
    "discordClientSecret",
    "discordAccessToken",
    "discordRefreshToken",
];

fn write_map_to_disk(path: &PathBuf, map: &HashMap<String, Value>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_vec_pretty(map).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &json).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, path).is_err() {
        fs::write(path, &json).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

/// Removes legacy plaintext Discord RPC secrets from settings JSON and migrates
/// any non-empty values into the Windows DPAPI vault.
fn scrub_discord_secrets_from_map(map: &mut HashMap<String, Value>) -> bool {
    let Some(Value::Object(settings)) = map.get_mut(SETTINGS_KEY) else {
        return false;
    };

    let mut extracted = [None, None, None];
    let mut removed_any = false;
    for (idx, key) in LEGACY_DISCORD_SECRET_KEYS.iter().enumerate() {
        if let Some(val) = settings.remove(*key) {
            removed_any = true;
            if let Some(s) = val.as_str() {
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    extracted[idx] = Some(trimmed.to_string());
                }
            }
        }
    }

    if extracted.iter().any(|item| item.is_some()) {
        let _ = crate::secrets::merge_legacy_plaintext_secrets(
            extracted[0].as_deref(),
            extracted[1].as_deref(),
            extracted[2].as_deref(),
        );
    }

    removed_any
}

#[tauri::command]
pub fn load_persisted_store() -> HashMap<String, Value> {
    let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(path) = store_file_path() else {
        return HashMap::new();
    };
    let mut map = read_map_from_disk(&path);
    if scrub_discord_secrets_from_map(&mut map) {
        let _ = write_map_to_disk(&path, &map);
    }
    map
}

#[tauri::command]
pub fn save_persisted_entries(entries: HashMap<String, Value>) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = store_file_path().ok_or_else(|| "No APPDATA directory found".to_string())?;

    let mut current = read_map_from_disk(&path);
    for (k, v) in entries {
        current.insert(k, v);
    }
    let _ = scrub_discord_secrets_from_map(&mut current);

    write_map_to_disk(&path, &current)
}
