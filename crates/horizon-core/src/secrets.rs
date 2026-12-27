use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

#[cfg(windows)]
const DPAPI_ENTROPY: &[u8] = b"Horizon.Zenith.DiscordRPC.v1";

static SECRETS_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiscordSecrets {
    #[serde(default)]
    pub client_secret: String,
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
}

impl DiscordSecrets {
    fn is_empty(&self) -> bool {
        self.client_secret.trim().is_empty()
            && self.access_token.trim().is_empty()
            && self
                .refresh_token
                .as_deref()
                .map(|r| r.trim().is_empty())
                .unwrap_or(true)
    }

    pub fn has_client_secret(&self) -> bool {
        !self.client_secret.trim().is_empty()
    }

    pub fn has_tokens(&self) -> bool {
        !self.access_token.trim().is_empty()
            || self
                .refresh_token
                .as_deref()
                .map(|r| !r.trim().is_empty())
                .unwrap_or(false)
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct DiscordSecretStatus {
    pub has_client_secret: bool,
    pub has_tokens: bool,
}

fn secrets_file_path() -> Option<PathBuf> {
    Some(crate::storage::horizon_data_dir()?.join("zenith-discord.dpapi"))
}

#[cfg(windows)]
fn dpapi_encrypt(plaintext: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    };
    use windows::core::PCWSTR;

    let data_in = CRYPT_INTEGER_BLOB {
        cbData: plaintext.len() as u32,
        pbData: plaintext.as_ptr() as *mut u8,
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: DPAPI_ENTROPY.len() as u32,
        pbData: DPAPI_ENTROPY.as_ptr() as *mut u8,
    };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptProtectData(
            &data_in,
            PCWSTR::null(),
            Some(&entropy_blob),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
        .map_err(|e| format!("DPAPI encrypt error: {}", e))?;

        let out = if !data_out.pbData.is_null() && data_out.cbData > 0 {
            std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize).to_vec()
        } else {
            Vec::new()
        };

        if !data_out.pbData.is_null() {
            let _ = LocalFree(HLOCAL(data_out.pbData as *mut core::ffi::c_void));
        }

        Ok(out)
    }
}

#[cfg(windows)]
fn dpapi_decrypt(ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
    };

    let data_in = CRYPT_INTEGER_BLOB {
        cbData: ciphertext.len() as u32,
        pbData: ciphertext.as_ptr() as *mut u8,
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: DPAPI_ENTROPY.len() as u32,
        pbData: DPAPI_ENTROPY.as_ptr() as *mut u8,
    };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptUnprotectData(
            &data_in,
            None,
            Some(&entropy_blob),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
        .map_err(|e| format!("DPAPI decrypt error: {}", e))?;

        let out = if !data_out.pbData.is_null() && data_out.cbData > 0 {
            let slice = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize);
            let copied = slice.to_vec();
            std::ptr::write_bytes(data_out.pbData, 0, data_out.cbData as usize);
            copied
        } else {
            Vec::new()
        };

        if !data_out.pbData.is_null() {
            let _ = LocalFree(HLOCAL(data_out.pbData as *mut core::ffi::c_void));
        }

        Ok(out)
    }
}

#[cfg(not(windows))]
fn dpapi_encrypt(_plaintext: &[u8]) -> Result<Vec<u8>, String> {
    Err("DPAPI solo está disponible en Windows".to_string())
}

#[cfg(not(windows))]
fn dpapi_decrypt(_ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    Err("DPAPI solo está disponible en Windows".to_string())
}

fn load_unlocked() -> DiscordSecrets {
    let Some(path) = secrets_file_path() else {
        return DiscordSecrets::default();
    };
    let Ok(ciphertext) = fs::read(path) else {
        return DiscordSecrets::default();
    };
    if ciphertext.is_empty() {
        return DiscordSecrets::default();
    }
    let Ok(mut plaintext) = dpapi_decrypt(&ciphertext) else {
        return DiscordSecrets::default();
    };
    let parsed = serde_json::from_slice::<DiscordSecrets>(&plaintext).unwrap_or_default();
    plaintext.fill(0);
    parsed
}

fn save_unlocked(secrets: &DiscordSecrets) -> Result<(), String> {
    let path = secrets_file_path().ok_or_else(|| "No config directory found".to_string())?;
    if secrets.is_empty() {
        let _ = fs::remove_file(&path);
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut json = serde_json::to_vec(secrets).map_err(|e| e.to_string())?;
    let encrypted = dpapi_encrypt(&json);
    json.fill(0);
    let encrypted = encrypted?;

    let tmp = path.with_extension("dpapi.tmp");
    fs::write(&tmp, &encrypted).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, &path).is_err() {
        fs::write(&path, &encrypted).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

pub fn load_discord_secrets() -> DiscordSecrets {
    let _guard = SECRETS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    load_unlocked()
}

pub fn save_discord_secrets(secrets: &DiscordSecrets) -> Result<(), String> {
    let _guard = SECRETS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    save_unlocked(secrets)
}

pub fn clear_discord_tokens() -> Result<(), String> {
    let _guard = SECRETS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut current = load_unlocked();
    current.access_token.clear();
    current.refresh_token = None;
    save_unlocked(&current)
}

pub fn clear_all_discord_secrets() -> Result<(), String> {
    let _guard = SECRETS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(path) = secrets_file_path() {
        let _ = fs::remove_file(path);
    }
    Ok(())
}

pub fn status() -> DiscordSecretStatus {
    let _guard = SECRETS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let s = load_unlocked();
    DiscordSecretStatus {
        has_client_secret: s.has_client_secret(),
        has_tokens: s.has_tokens(),
    }
}
