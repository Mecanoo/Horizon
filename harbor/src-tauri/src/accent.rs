use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsAccent {
    pub accent: String,
    pub accent_light: String,
    pub accent_dark: String,
    pub accent_rgb: String,
    pub accent_light_rgb: String,
}

impl Default for WindowsAccent {
    fn default() -> Self {
        Self {
            accent: "#0078D4".to_string(),
            accent_light: "#4CC2FF".to_string(),
            accent_dark: "#0067C0".to_string(),
            accent_rgb: "0, 120, 212".to_string(),
            accent_light_rgb: "76, 194, 255".to_string(),
        }
    }
}

#[cfg(windows)]
fn read_accent_windows() -> WindowsAccent {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_BINARY,
        REG_DWORD, REG_VALUE_TYPE,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    let mut result = WindowsAccent::default();

    unsafe {
        // 1. Try AccentPalette (8 RGBA colors, 32 bytes) for authentic Windows 11 dark-mode shades
        let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent");
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut hkey).is_ok()
        {
            let val_name = to_wide("AccentPalette");
            let mut buf = [0u8; 32];
            let mut buf_len = buf.len() as u32;
            let mut val_type = REG_VALUE_TYPE(0);
            if RegQueryValueExW(
                hkey,
                PCWSTR(val_name.as_ptr()),
                None,
                Some(&mut val_type),
                Some(buf.as_mut_ptr()),
                Some(&mut buf_len),
            )
            .is_ok()
                && val_type == REG_BINARY
                && buf_len >= 20
            {
                let (lr, lg, lb) = (buf[4], buf[5], buf[6]);
                let (br, bg, bb) = (buf[12], buf[13], buf[14]);
                let (dr, dg, db) = (buf[16], buf[17], buf[18]);

                result.accent = format!("#{:02X}{:02X}{:02X}", br, bg, bb);
                result.accent_light = format!("#{:02X}{:02X}{:02X}", lr, lg, lb);
                result.accent_dark = format!("#{:02X}{:02X}{:02X}", dr, dg, db);
                result.accent_rgb = format!("{}, {}, {}", br, bg, bb);
                result.accent_light_rgb = format!("{}, {}, {}", lr, lg, lb);
                let _ = RegCloseKey(hkey);
                return result;
            }
            let _ = RegCloseKey(hkey);
        }

        // 2. Fallback: DWM AccentColor (ABGR DWORD)
        let dwm_key = to_wide(r"Software\Microsoft\Windows\DWM");
        let mut dwm_hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(dwm_key.as_ptr()),
            0,
            KEY_READ,
            &mut dwm_hkey,
        )
        .is_ok()
        {
            let val_name = to_wide("AccentColor");
            let mut dword: u32 = 0;
            let mut buf_len = std::mem::size_of::<u32>() as u32;
            let mut val_type = REG_VALUE_TYPE(0);
            if RegQueryValueExW(
                dwm_hkey,
                PCWSTR(val_name.as_ptr()),
                None,
                Some(&mut val_type),
                Some(&mut dword as *mut u32 as *mut u8),
                Some(&mut buf_len),
            )
            .is_ok()
                && val_type == REG_DWORD
            {
                let r = (dword & 0xFF) as u8;
                let g = ((dword >> 8) & 0xFF) as u8;
                let b = ((dword >> 16) & 0xFF) as u8;
                let lr = r.saturating_add(((255 - r) as f32 * 0.35) as u8);
                let lg = g.saturating_add(((255 - g) as f32 * 0.35) as u8);
                let lb = b.saturating_add(((255 - b) as f32 * 0.35) as u8);
                let dr = (r as f32 * 0.8) as u8;
                let dg = (g as f32 * 0.8) as u8;
                let db = (b as f32 * 0.8) as u8;
                result.accent = format!("#{:02X}{:02X}{:02X}", r, g, b);
                result.accent_light = format!("#{:02X}{:02X}{:02X}", lr, lg, lb);
                result.accent_dark = format!("#{:02X}{:02X}{:02X}", dr, dg, db);
                result.accent_rgb = format!("{}, {}, {}", r, g, b);
                result.accent_light_rgb = format!("{}, {}, {}", lr, lg, lb);
            }
            let _ = RegCloseKey(dwm_hkey);
        }
    }

    result
}

#[tauri::command]
pub fn get_windows_accent() -> WindowsAccent {
    #[cfg(windows)]
    {
        read_accent_windows()
    }
    #[cfg(not(windows))]
    {
        WindowsAccent::default()
    }
}
