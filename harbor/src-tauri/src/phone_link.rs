use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Default)]
pub struct PhoneLinkState {
    pub available: bool,
    pub device_name: String,
    pub connected: bool,
    pub status_text: String,
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub wallpaper_image: Option<String>,
    pub frame_image: Option<String>,
    pub screen_url: Option<String>,
    pub messages_url: Option<String>,
    pub calls_url: Option<String>,
    pub photos_url: Option<String>,
    pub file_transfer_url: Option<String>,
    pub app_url: Option<String>,
}

fn companion_json_path() -> Option<PathBuf> {
    let local_app_data = std::env::var("LOCALAPPDATA").ok()?;
    let direct = PathBuf::from(&local_app_data)
        .join(r"Packages\Microsoft.YourPhone_8wekyb3d8bbwe\LocalState\StartMenu\StartMenuCompanion.json");
    if direct.exists() {
        return Some(direct);
    }

    // Fallback: locate any Microsoft.YourPhone_* package folder dynamically
    let pkgs = PathBuf::from(&local_app_data).join("Packages");
    if let Ok(entries) = std::fs::read_dir(pkgs) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name
                .to_string_lossy()
                .to_ascii_lowercase()
                .starts_with("microsoft.yourphone_")
            {
                let candidate = entry
                    .path()
                    .join(r"LocalState\StartMenu\StartMenuCompanion.json");
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn walk_json(val: &Value, state: &mut PhoneLinkState) {
    match val {
        Value::Object(map) => {
            // Check stacked phone preview ImageSet (wallpaper + phone frame)
            if map.get("type").and_then(|v| v.as_str()) == Some("ImageSet")
                && map.get("stacked").and_then(|v| v.as_bool()) == Some(true)
            {
                if let Some(images) = map.get("images").and_then(|v| v.as_array()) {
                    let urls: Vec<String> = images
                        .iter()
                        .filter_map(|img| img.get("url").and_then(|u| u.as_str()))
                        .filter(|u| u.starts_with("data:image/"))
                        .map(|u| u.to_string())
                        .collect();
                    if urls.len() >= 2 && state.wallpaper_image.is_none() {
                        state.wallpaper_image = Some(urls[0].clone());
                        state.frame_image = Some(urls[1].clone());
                    } else if urls.len() == 1 && state.frame_image.is_none() {
                        state.frame_image = Some(urls[0].clone());
                    }
                }
            }

            // Check tooltip for battery / connection info
            if let Some(tooltip) = map.get("tooltip").and_then(|v| v.as_str()) {
                let lower = tooltip.to_ascii_lowercase();
                if lower.contains("bater") || lower.contains("battery") {
                    if let Some(pct) = extract_first_percent(tooltip) {
                        state.battery_percent = Some(pct);
                    }
                    if lower.contains("cargando") || lower.contains("charging") {
                        state.charging = true;
                    }
                } else if lower.contains("conectado") || lower.contains("connected") {
                    if lower.contains("desconectado") || lower.contains("disconnected") {
                        state.connected = false;
                        state.status_text = tooltip.to_string();
                    } else {
                        state.connected = true;
                        if state.status_text.is_empty() {
                            state.status_text = tooltip.to_string();
                        }
                    }
                }
            }

            // Check TextBlock for device name (bold centered) or percentage fallback
            if map.get("type").and_then(|v| v.as_str()) == Some("TextBlock") {
                if let Some(text) = map.get("text").and_then(|v| v.as_str()) {
                    let trimmed = text.trim();
                    if state.device_name.is_empty()
                        && map.get("weight").and_then(|v| v.as_str()) == Some("Bolder")
                        && map.get("horizontalAlignment").and_then(|v| v.as_str()) == Some("Center")
                        && !trimmed.is_empty()
                    {
                        state.device_name = trimmed.to_string();
                    }
                    if state.battery_percent.is_none() && trimmed.ends_with('%') {
                        if let Some(pct) = extract_first_percent(trimmed) {
                            state.battery_percent = Some(pct);
                        }
                    }
                }
            }

            // Check Action.OpenUrl / url fields for ms-phone: deep-links
            if let Some(url) = map.get("url").and_then(|v| v.as_str()) {
                if url.starts_with("ms-phone:") {
                    let lower = url.to_ascii_lowercase();
                    if lower.contains("packagename=yourphone.phonescreen") {
                        if state.screen_url.is_none() {
                            state.screen_url = Some(url.to_string());
                        }
                    } else if lower.contains("scenarioid=feature_messages") {
                        state.messages_url = Some(url.to_string());
                    } else if lower.contains("scenarioid=feature_calling") {
                        state.calls_url = Some(url.to_string());
                    } else if lower.contains("scenarioid=feature_photos") {
                        state.photos_url = Some(url.to_string());
                    } else if lower.contains("filetransfer") {
                        state.file_transfer_url = Some(url.to_string());
                    } else if lower.contains("launch_phonelink") {
                        state.app_url = Some(url.to_string());
                    }
                }
            }

            for child in map.values() {
                walk_json(child, state);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                walk_json(item, state);
            }
        }
        _ => {}
    }
}

fn extract_first_percent(s: &str) -> Option<u8> {
    let mut digits = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if !digits.is_empty() {
            break;
        }
    }
    digits.parse::<u8>().ok().map(|v| v.min(100))
}

fn read_phone_link_state() -> PhoneLinkState {
    let Some(path) = companion_json_path() else {
        return PhoneLinkState::default();
    };
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return PhoneLinkState::default();
    };
    let Ok(json) = serde_json::from_str::<Value>(&raw) else {
        return PhoneLinkState::default();
    };

    let mut state = PhoneLinkState {
        available: true,
        ..Default::default()
    };

    // Parse top-level speak fallback ("Z Flip7 de Pedro - Conectado a tu equipo")
    if let Some(speak) = json.get("speak").and_then(|v| v.as_str()) {
        let lower = speak.to_ascii_lowercase();
        if lower.contains("conectado") || lower.contains("connected") {
            state.connected =
                !lower.contains("desconectado") && !lower.contains("disconnected");
        }
        if let Some((dev, rest)) = speak.split_once(" - ") {
            if !dev.trim().is_empty() {
                state.device_name = dev.trim().to_string();
            }
            if !rest.trim().is_empty() {
                state.status_text = rest.trim().to_string();
            }
        }
    }

    walk_json(&json, &mut state);

    if state.device_name.is_empty() {
        state.device_name = "Enlace Móvil".to_string();
    }
    if state.app_url.is_none() {
        state.app_url = Some("ms-phone:".to_string());
    }

    state
}

#[tauri::command]
pub async fn get_phone_link_state() -> PhoneLinkState {
    tokio::task::spawn_blocking(read_phone_link_state)
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn open_phone_link_uri(uri: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;
            use windows::core::PCWSTR;
            use windows::Win32::Foundation::HWND;
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

            let trimmed = uri.trim();
            if !trimmed.starts_with("ms-phone:") {
                return Err("URI de Enlace Móvil no válida".to_string());
            }

            let op: Vec<u16> = OsStr::new("open")
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let target: Vec<u16> = OsStr::new(trimmed)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();

            unsafe {
                let res = ShellExecuteW(
                    HWND::default(),
                    PCWSTR(op.as_ptr()),
                    PCWSTR(target.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                );
                if (res.0 as isize) <= 32 {
                    return Err(format!("No se pudo abrir {}", trimmed));
                }
            }
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = uri;
        Ok(())
    }
}
