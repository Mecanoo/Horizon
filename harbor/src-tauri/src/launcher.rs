use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const APPS_CACHE_TTL: Duration = Duration::from_secs(300);
static APPS_CACHE: OnceLock<Mutex<Option<(Instant, Vec<LauncherApp>)>>> = OnceLock::new();

fn apps_cache() -> &'static Mutex<Option<(Instant, Vec<LauncherApp>)>> {
    APPS_CACHE.get_or_init(|| Mutex::new(None))
}

#[derive(Debug, Clone, Serialize)]
pub struct LauncherApp {
    pub name: String,
    pub path: String,
    pub target_exe: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PinnedDefault {
    pub id: String,
    pub name: String,
    pub launch_path: String,
    pub exe_path: String,
    pub icon: Option<String>,
}

#[cfg(windows)]
fn resolve_lnk_info(lnk_path: &Path) -> (Option<String>, String) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED, STGM,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let wide: Vec<u16> = OsStr::new(lnk_path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(link): Result<IShellLinkW, _> =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
        else {
            return (None, String::new());
        };
        let Ok(persist): Result<IPersistFile, _> = link.cast() else {
            return (None, String::new());
        };
        if persist.Load(PCWSTR(wide.as_ptr()), STGM(0)).is_err() {
            return (None, String::new());
        }

        let mut target_buf = [0u16; 1024];
        let target = if link
            .GetPath(&mut target_buf, std::ptr::null_mut(), 0)
            .is_ok()
        {
            let len = target_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(target_buf.len());
            if len > 0 {
                let s = String::from_utf16_lossy(&target_buf[..len]);
                if !s.is_empty() {
                    Some(s)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        let mut args_buf = [0u16; 512];
        let args = if link.GetArguments(&mut args_buf).is_ok() {
            let len = args_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(args_buf.len());
            String::from_utf16_lossy(&args_buf[..len])
                .trim()
                .to_string()
        } else {
            String::new()
        };

        (target, args)
    }
}

#[cfg(not(windows))]
fn resolve_lnk_info(_lnk_path: &Path) -> (Option<String>, String) {
    (None, String::new())
}

fn resolve_lnk_target(lnk_path: &Path) -> Option<String> {
    resolve_lnk_info(lnk_path).0
}

#[cfg(windows)]
fn localized_shell_display_name(path: &Path) -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};

    let wide: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
        let pw = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let s = pw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(pw.0 as *const _));
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }
}

#[cfg(not(windows))]
fn localized_shell_display_name(_path: &Path) -> Option<String> {
    None
}

/// Expands KnownFolder GUID prefixes used in `shell:AppsFolder` Win32 parsing names
/// (e.g. `{F38BF404-1D43-42F2-9305-67DE0B28FC23}\regedit.exe` -> `C:\Windows\regedit.exe`).
fn expand_known_folder_parsing(parsing: &str) -> Option<String> {
    if !parsing.starts_with('{') {
        return None;
    }
    let (guid, rest) = parsing.split_once('\\')?;
    let guid_upper = guid.to_ascii_uppercase();
    let base = match guid_upper.as_str() {
        "{F38BF404-1D43-42F2-9305-67DE0B28FC23}" => {
            std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string())
        }
        "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}" => format!(
            "{}\\System32",
            std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string())
        ),
        "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}" => format!(
            "{}\\SysWOW64",
            std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string())
        ),
        "{6D809377-6AF0-444B-8957-A3773F02200E}" => {
            std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".to_string())
        }
        "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}" => std::env::var("ProgramFiles(x86)")
            .unwrap_or_else(|_| "C:\\Program Files (x86)".to_string()),
        "{5E6C858F-0E22-4760-9AFE-EA3317B67173}" => std::env::var("USERPROFILE").ok()?,
        "{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}" => std::env::var("LOCALAPPDATA").ok()?,
        "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}" => std::env::var("APPDATA").ok()?,
        "{62AB5D82-FDC1-4DC3-A9DD-070D1D495D97}" => std::env::var("ProgramData").ok()?,
        _ => return None,
    };

    let full = format!("{}\\{}", base.trim_end_matches('\\'), rest);
    if Path::new(&full).exists() {
        Some(full)
    } else {
        None
    }
}

pub fn expand_known_folder_parsing_public(parsing: &str) -> Option<String> {
    expand_known_folder_parsing(parsing)
}

fn normalize_target_key(exe: &str, args: &str) -> String {
    let clean_exe = exe.trim().replace('/', "\\").to_ascii_lowercase();
    let clean_args = args.trim().to_ascii_lowercase();

    // Unify Windows built-in tools that exist in both C:\Windows and C:\Windows\System32 / SysWOW64
    let sys_root = std::env::var("SystemRoot")
        .unwrap_or_else(|_| "C:\\Windows".to_string())
        .to_ascii_lowercase();
    let canonical_exe = if clean_args.is_empty()
        && (clean_exe.starts_with(&format!("{}\\", sys_root)))
    {
        if let Some(fname) = Path::new(&clean_exe).file_name().and_then(|s| s.to_str()) {
            format!("winbuiltin:{}", fname)
        } else {
            clean_exe
        }
    } else {
        clean_exe
    };

    if clean_args.is_empty() {
        canonical_exe
    } else {
        format!("{}|{}", canonical_exe, clean_args)
    }
}

pub fn resolve_lnk_target_public(lnk_path: &Path) -> Option<String> {
    resolve_lnk_target(lnk_path)
}

fn is_game_url_file(path: &Path) -> bool {
    let Ok(content) = std::fs::read_to_string(path) else {
        return false;
    };
    let lower = content.to_ascii_lowercase();
    lower.contains("url=steam://")
        || lower.contains("url=com.epicgames.launcher://")
        || lower.contains("url=uplay://")
        || lower.contains("url=battlenet://")
        || lower.contains("url=origin://")
        || lower.contains("url=ea://")
        || lower.contains("url=goggalaxy://")
        || lower.contains("url=riotclient://")
}

fn collect_shortcut_files(dir: &Path, depth: usize, include_all_urls: bool, out: &mut Vec<PathBuf>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_shortcut_files(&path, depth + 1, include_all_urls, out);
        } else if let Some(ext) = path.extension() {
            if ext.eq_ignore_ascii_case("lnk") {
                out.push(path);
            } else if ext.eq_ignore_ascii_case("url")
                && (include_all_urls || is_game_url_file(&path))
            {
                out.push(path);
            }
        }
    }
}

fn should_skip_shortcut(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("uninstall")
        || lower.contains("desinstalar")
        || lower.contains("readme")
        || lower.contains("license")
        || lower.contains("manual")
        || lower.contains("documentation")
        || lower.contains("release notes")
        || lower.contains("website")
        || lower.contains("help")
}

#[cfg(windows)]
fn scan_apps_folder() -> Vec<LauncherApp> {
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
        SHGetKnownFolderItem, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    };

    let mut out = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(folder): Result<IShellItem, _> =
            SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)
        else {
            return out;
        };
        let Ok(enumerator): Result<IEnumShellItems, _> = folder.BindToHandler(None, &BHID_EnumItems)
        else {
            return out;
        };

        let mut items: [Option<IShellItem>; 1] = [None];
        let mut fetched = 0u32;
        while enumerator.Next(&mut items, Some(&mut fetched)).is_ok() && fetched > 0 {
            if let Some(item) = items[0].take() {
                let name = item
                    .GetDisplayName(SIGDN_NORMALDISPLAY)
                    .ok()
                    .map(|pw| {
                        let s = pw.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(pw.0 as *const _));
                        s
                    })
                    .unwrap_or_default();

                let parsing = item
                    .GetDisplayName(SIGDN_PARENTRELATIVEPARSING)
                    .ok()
                    .map(|pw| {
                        let s = pw.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(pw.0 as *const _));
                        s
                    })
                    .unwrap_or_default();

                let trimmed_name = name.trim();
                let trimmed_parsing = parsing.trim();
                if !trimmed_name.is_empty()
                    && !trimmed_parsing.is_empty()
                    && !should_skip_shortcut(trimmed_name)
                {
                    let lower_name = trimmed_name.to_ascii_lowercase();
                    if !matches!(lower_name.as_str(), "zenith" | "harbor" | "freenusa" | "freedock") {
                        let launch_path = format!("shell:AppsFolder\\{}", trimmed_parsing);
                        let target_exe = expand_known_folder_parsing(trimmed_parsing);
                        out.push(LauncherApp {
                            name: trimmed_name.to_string(),
                            path: launch_path,
                            target_exe,
                            icon: None,
                        });
                    }
                }
            }
            fetched = 0;
        }
    }
    out
}

#[cfg(not(windows))]
fn scan_apps_folder() -> Vec<LauncherApp> {
    Vec::new()
}

pub fn scan_apps_folder_public() -> Vec<LauncherApp> {
    scan_apps_folder()
}

fn scan_start_menu_apps() -> Vec<LauncherApp> {
    let mut name_to_idx: HashMap<String, usize> = HashMap::new();
    let mut seen_targets = HashSet::new();
    let mut apps: Vec<LauncherApp> = Vec::new();

    // 1. Scan shell:AppsFolder FIRST — includes ALL Store/MSIX/UWP apps AND localized Win32 apps
    for app in scan_apps_folder() {
        let name_key = app.name.to_lowercase();
        let target_key = app
            .target_exe
            .as_deref()
            .map(|t| normalize_target_key(t, ""));

        if name_to_idx.contains_key(&name_key) {
            continue;
        }
        if let Some(tk) = target_key {
            if !seen_targets.insert(tk) {
                continue;
            }
        }
        let idx = apps.len();
        name_to_idx.insert(name_key, idx);
        apps.push(app);
    }

    // 2. Also scan Start Menu .lnk and .url (Steam/Epic games) shortcuts for apps not in AppsFolder,
    //    AND backfill real `target_exe` onto existing AppsFolder entries so Run as Admin & Open Location work!
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        dirs.push(PathBuf::from(pd).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        dirs.push(PathBuf::from(ad).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }

    let mut lnks = Vec::new();
    for d in dirs {
        collect_shortcut_files(&d, 0, true, &mut lnks);
    }

    // Also pick up Steam/Epic/GOG game .url shortcuts from Desktop (filtering out regular web links)
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let desktop = PathBuf::from(profile).join("Desktop");
        if let Ok(entries) = std::fs::read_dir(&desktop) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension()
                    .map(|e| e.eq_ignore_ascii_case("url"))
                    .unwrap_or(false)
                    && is_game_url_file(&p)
                {
                    lnks.push(p);
                }
            }
        }
    }

    for lnk in lnks {
        let is_lnk = lnk
            .extension()
            .map(|e| e.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false);

        // Prefer Windows Shell localized display name (e.g. "Registry Editor.lnk" -> "Editor del Registro")
        // so bilingual duplicates collapse cleanly against AppsFolder entries.
        let fallback_stem = lnk
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let name = if is_lnk {
            localized_shell_display_name(&lnk).unwrap_or(fallback_stem)
        } else {
            fallback_stem
        };

        if name.is_empty() || should_skip_shortcut(&name) {
            continue;
        }
        let lower_name = name.to_lowercase();
        if matches!(lower_name.as_str(), "zenith" | "harbor" | "freenusa" | "freedock") {
            continue;
        }

        let (target_exe, args) = if is_lnk {
            resolve_lnk_info(&lnk)
        } else {
            (None, String::new())
        };

        // If already indexed from AppsFolder, backfill its real target_exe so Run as Admin works!
        if let Some(&existing_idx) = name_to_idx.get(&lower_name) {
            if apps[existing_idx].target_exe.is_none() {
                if let Some(ref exe) = target_exe {
                    if Path::new(exe).exists() {
                        apps[existing_idx].target_exe = Some(exe.clone());
                        seen_targets.insert(normalize_target_key(exe, &args));
                    }
                }
            }
            continue;
        }

        if let Some(ref exe) = target_exe {
            let tk = normalize_target_key(exe, &args);
            if seen_targets.contains(&tk) {
                continue;
            }
            seen_targets.insert(tk);
        }

        let idx = apps.len();
        name_to_idx.insert(lower_name, idx);

        let path_str = lnk.to_string_lossy().to_string();
        apps.push(LauncherApp {
            name,
            path: path_str,
            target_exe,
            icon: None,
        });
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

fn scan_windows_pinned_taskbar() -> Vec<PinnedDefault> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();

    if let Ok(appdata) = std::env::var("APPDATA") {
        let pinned_dir = PathBuf::from(appdata)
            .join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
        if let Ok(entries) = std::fs::read_dir(&pinned_dir) {
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension()
                        .map(|e| e.eq_ignore_ascii_case("lnk"))
                        .unwrap_or(false)
                })
                .collect();
            paths.sort();

            for lnk in paths {
                let Some(stem) = lnk.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let name = stem.trim().to_string();
                let lower = name.to_ascii_lowercase();
                if lower.contains("zenith")
                    || lower.contains("harbor")
                    || lower.contains("freenusa")
                    || lower.contains("freedock")
                {
                    continue;
                }
                let launch_path = lnk.to_string_lossy().to_string();
                let resolved = resolve_lnk_target(&lnk).unwrap_or_default();
                let id = if !resolved.is_empty() {
                    resolved.to_ascii_lowercase()
                } else {
                    launch_path.to_ascii_lowercase()
                };
                if !seen.insert(id.clone()) {
                    continue;
                }

                let icon = crate::icons::get_icon_for_path(&launch_path)
                    .or_else(|| crate::icons::get_icon_for_path(&resolved));

                result.push(PinnedDefault {
                    id,
                    name,
                    launch_path,
                    exe_path: resolved,
                    icon,
                });
            }
        }
    }

    // Ensure at least File Explorer is present if the pinned folder was empty
    if result.is_empty() {
        let explorer = "C:\\Windows\\explorer.exe".to_string();
        let icon = crate::icons::get_icon_for_path(&explorer);
        result.push(PinnedDefault {
            id: explorer.to_ascii_lowercase(),
            name: "Explorador".to_string(),
            launch_path: explorer.clone(),
            exe_path: explorer,
            icon,
        });
    }

    result
}

fn get_or_refresh_apps(force_refresh: bool) -> Vec<LauncherApp> {
    if !force_refresh {
        if let Ok(guard) = apps_cache().lock() {
            if let Some((at, ref list)) = *guard {
                if at.elapsed() < APPS_CACHE_TTL {
                    return list.clone();
                }
            }
        }
    }

    let fresh = scan_start_menu_apps();
    if let Ok(mut guard) = apps_cache().lock() {
        *guard = Some((Instant::now(), fresh.clone()));
    }
    fresh
}

/// Pre-indexes installed apps in a background thread shortly after startup so WebView2 renders
/// immediately without competing for CPU/disk I/O, while keeping Launcher opening instant (0 ms).
pub fn prewarm_apps_cache() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(2500));
        let _ = get_or_refresh_apps(true);
    });
}

#[tauri::command]
pub async fn get_installed_apps(force_refresh: Option<bool>) -> Vec<LauncherApp> {
    let force = force_refresh.unwrap_or(false);
    tokio::task::spawn_blocking(move || get_or_refresh_apps(force))
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn get_windows_pinned_apps() -> Vec<PinnedDefault> {
    tokio::task::spawn_blocking(scan_windows_pinned_taskbar)
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn get_app_icon(path: String) -> Option<String> {
    tokio::task::spawn_blocking(move || crate::icons::get_icon_for_path(&path))
        .await
        .ok()
        .flatten()
}

#[tauri::command]
pub async fn run_system_action(action: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            use std::os::windows::process::CommandExt;
            use std::process::Command;
            use windows::Win32::System::Shutdown::LockWorkStation;

            const DETACHED: u32 = 0x0000_0008 | 0x0000_0200 | 0x0800_0000;

            match action.as_str() {
                "lock" => unsafe {
                    LockWorkStation().map_err(|e| e.to_string())?;
                },
                "sleep" => {
                    let _ = Command::new("rundll32.exe")
                        .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                        .creation_flags(DETACHED)
                        .spawn();
                }
                "restart" => {
                    let _ = Command::new("shutdown")
                        .args(["/r", "/t", "0"])
                        .creation_flags(DETACHED)
                        .spawn();
                }
                "shutdown" => {
                    let _ = Command::new("shutdown")
                        .args(["/s", "/t", "0"])
                        .creation_flags(DETACHED)
                        .spawn();
                }
                "explorer" => {
                    let _ = Command::new("explorer.exe")
                        .creation_flags(DETACHED)
                        .spawn();
                }
                "settings" => {
                    use std::ffi::OsStr;
                    use std::os::windows::ffi::OsStrExt;
                    use windows::core::PCWSTR;
                    use windows::Win32::Foundation::HWND;
                    use windows::Win32::UI::Shell::ShellExecuteW;
                    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

                    let op: Vec<u16> = OsStr::new("open")
                        .encode_wide()
                        .chain(std::iter::once(0))
                        .collect();
                    let target: Vec<u16> = OsStr::new("ms-settings:")
                        .encode_wide()
                        .chain(std::iter::once(0))
                        .collect();
                    unsafe {
                        let _ = ShellExecuteW(
                            HWND::default(),
                            PCWSTR(op.as_ptr()),
                            PCWSTR(target.as_ptr()),
                            PCWSTR::null(),
                            PCWSTR::null(),
                            SW_SHOWNORMAL,
                        );
                    }
                }
                "taskmgr" => {
                    let _ = Command::new("explorer.exe")
                        .arg(r"C:\Windows\System32\Taskmgr.exe")
                        .creation_flags(DETACHED)
                        .spawn();
                }
                "recycle_bin" => {
                    let _ = Command::new("explorer.exe")
                        .arg("shell:RecycleBinFolder")
                        .creation_flags(DETACHED)
                        .spawn();
                }
                _ => return Err("Acción desconocida".to_string()),
            }
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = action;
        Ok(())
    }
}
