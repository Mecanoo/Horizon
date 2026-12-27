use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static CONFIG_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HorizonConfig {
    pub hide_native_taskbar: bool,
    pub smart_auto_hide: bool,
    pub auto_hide_fullscreen: bool,
    pub show_zenith: bool,
    pub show_harbor: bool,
    pub glass_opacity: f32,
    pub spring_preset: String,
    pub use_24h: bool,
    pub show_seconds: bool,
    pub weather_city: String,
    pub hotkey_preset: String,
    pub frecency: HashMap<String, u32>,
    pub pinned_apps: Vec<String>,
}

impl Default for HorizonConfig {
    fn default() -> Self {
        Self {
            hide_native_taskbar: true,
            smart_auto_hide: true,
            auto_hide_fullscreen: true,
            show_zenith: true,
            show_harbor: true,
            glass_opacity: 0.80,
            spring_preset: "gelatina".to_string(),
            use_24h: true,
            show_seconds: true,
            weather_city: String::new(),
            hotkey_preset: "alt_space".to_string(),
            frecency: HashMap::new(),
            pinned_apps: Vec::new(),
        }
    }
}

pub fn horizon_data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData\\Roaming"))
        })?;
    Some(base.join("Horizon"))
}

fn config_file_path() -> Option<PathBuf> {
    Some(horizon_data_dir()?.join("horizon-native.json"))
}

pub fn load_config() -> HorizonConfig {
    let _guard = CONFIG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(path) = config_file_path() else {
        return HorizonConfig::default();
    };
    let Ok(bytes) = fs::read(path) else {
        return HorizonConfig::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

pub fn save_config(cfg: &HorizonConfig) -> Result<(), String> {
    let _guard = CONFIG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = config_file_path().ok_or_else(|| "No config directory found".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_vec_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &json).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, &path).is_err() {
        fs::write(&path, &json).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

pub fn record_launch_frecency(cfg: &mut HorizonConfig, key: &str) {
    let norm = key.trim().to_ascii_lowercase();
    if norm.is_empty() {
        return;
    }
    let entry = cfg.frecency.entry(norm).or_insert(0);
    *entry = entry.saturating_add(1);
    let _ = save_config(cfg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_roundtrips_json() {
        let cfg = HorizonConfig::default();
        let json = serde_json::to_string(&cfg).expect("serialize");
        let back: HorizonConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.spring_preset, "gelatina");
        assert!(back.hide_native_taskbar);
        assert!(back.smart_auto_hide);
        assert!((back.glass_opacity - 0.80).abs() < f32::EPSILON);
    }
}
