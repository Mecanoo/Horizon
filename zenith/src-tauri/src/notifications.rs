use base64::{engine::general_purpose::STANDARD, Engine as _};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

static NOTIFICATIONS_ENABLED: AtomicBool = AtomicBool::new(true);

#[derive(Debug, Clone, Serialize)]
pub struct WindowsNotification {
    pub id: i64,
    pub app: String,
    pub app_id: String,
    pub title: String,
    pub body: String,
    pub icon: Option<String>,
    pub timestamp_ms: i64,
}

const WINDOWS_TO_UNIX_EPOCH_100NS: i64 = 116_444_736_000_000_000;

fn filetime_to_unix_ms(filetime: i64) -> i64 {
    if filetime > WINDOWS_TO_UNIX_EPOCH_100NS {
        (filetime - WINDOWS_TO_UNIX_EPOCH_100NS) / 10_000
    } else {
        chrono_like_id()
    }
}

fn wpn_db_path() -> Option<PathBuf> {
    let local = std::env::var("LOCALAPPDATA").ok()?;
    let path = PathBuf::from(local)
        .join("Microsoft")
        .join("Windows")
        .join("Notifications")
        .join("wpndatabase.db");
    if path.exists() {
        Some(path)
    } else {
        None
    }
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .trim()
        .to_string()
}

/// Extracts all `<text ...>...</text>` nodes from a Windows Toast XML payload.
fn extract_toast_texts(xml: &str) -> Vec<String> {
    let mut results = Vec::new();
    let mut rest = xml;

    while let Some(start_tag) = rest.find("<text") {
        rest = &rest[start_tag + 5..];
        let Some(tag_end) = rest.find('>') else {
            break;
        };
        // Skip self-closing <text ... />
        if rest[..tag_end].trim_end().ends_with('/') {
            rest = &rest[tag_end + 1..];
            continue;
        }
        rest = &rest[tag_end + 1..];
        let Some(close_idx) = rest.find("</text>") else {
            break;
        };
        let raw_text = &rest[..close_idx];
        let clean = unescape_xml(raw_text);
        if !clean.is_empty() {
            results.push(clean);
        }
        rest = &rest[close_idx + 7..];
    }

    results
}

fn extract_xml_attr(tag: &str, attr: &str) -> Option<String> {
    let double_pat = format!("{}=\"", attr);
    if let Some(idx) = tag.find(&double_pat) {
        let rest = &tag[idx + double_pat.len()..];
        if let Some(end) = rest.find('"') {
            return Some(unescape_xml(&rest[..end]));
        }
    }
    let single_pat = format!("{}='", attr);
    if let Some(idx) = tag.find(&single_pat) {
        let rest = &tag[idx + single_pat.len()..];
        if let Some(end) = rest.find('\'') {
            return Some(unescape_xml(&rest[..end]));
        }
    }
    None
}

/// Extracts the best image `src` from a Windows Toast XML payload
/// (prefers `placement="appLogoOverride"`, which Discord/WhatsApp use for sender avatars).
fn extract_toast_image_src(xml: &str) -> Option<String> {
    let mut rest = xml;
    let mut fallback: Option<String> = None;

    while let Some(start) = rest.find("<image") {
        rest = &rest[start + 6..];
        let Some(end) = rest.find('>') else {
            break;
        };
        let tag = &rest[..end];
        if let Some(src) = extract_xml_attr(tag, "src") {
            if !src.is_empty() {
                if tag.contains("appLogoOverride") {
                    return Some(src);
                }
                if fallback.is_none() {
                    fallback = Some(src);
                }
            }
        }
        rest = &rest[end + 1..];
    }

    fallback
}

fn percent_decode_path(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn load_image_as_data_uri(src: &str) -> Option<String> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") || trimmed.starts_with("data:") {
        return Some(trimmed.to_string());
    }

    let raw_path = if let Some(rest) = trimmed.strip_prefix("file:///") {
        percent_decode_path(rest)
    } else if let Some(rest) = trimmed.strip_prefix("file://") {
        percent_decode_path(rest)
    } else {
        percent_decode_path(trimmed)
    };

    let path = PathBuf::from(&raw_path);
    let bytes = std::fs::read(&path).ok()?;
    if bytes.is_empty() || bytes.len() > 2_000_000 {
        return None;
    }

    let mime = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(&[0x47, 0x49, 0x46]) {
        "image/gif"
    } else {
        "image/png"
    };

    Some(format!("data:{};base64,{}", mime, STANDARD.encode(&bytes)))
}

fn lookup_handler_icon(conn: &Connection, handler_id: i64) -> Option<String> {
    let mut stmt = conn
        .prepare(
            "SELECT AssetValue FROM HandlerAssets \
             WHERE HandlerId = ?1 AND AssetKey IN ('IconUri', 'Square44x44Logo') \
             LIMIT 2",
        )
        .ok()?;
    let rows = stmt
        .query_map([handler_id], |row| row.get::<_, String>(0))
        .ok()?;
    for val in rows.flatten() {
        if let Some(uri) = load_image_as_data_uri(&val) {
            return Some(uri);
        }
    }
    None
}

/// Turns a Windows NotificationHandler PrimaryId into a clean display name.
fn format_app_name(primary_id: &str) -> String {
    let lower = primary_id.to_ascii_lowercase();
    if lower.contains("yourphone") {
        if lower.contains("whatsapp") {
            return "WhatsApp (Móvil)".to_string();
        }
        return "Enlace Móvil".to_string();
    }
    if lower.contains("vesktop") {
        return "Vesktop".to_string();
    }
    if lower.contains("screensketch") {
        return "Recortes".to_string();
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
    if lower.contains("spotify") {
        return "Spotify".to_string();
    }
    if lower.contains("brave") {
        return "Brave".to_string();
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
    if lower.contains("slack") {
        return "Slack".to_string();
    }
    if lower.contains("teams") {
        return "Teams".to_string();
    }
    if lower.contains("outlook") || lower.contains("windowscommunicationsapps") {
        return "Correo".to_string();
    }
    if lower.contains("steam") {
        return "Steam".to_string();
    }
    if lower.contains("code") && lower.contains("visual") {
        return "VS Code".to_string();
    }

    // Fallback: take the last readable segment before `!` or `_`
    let before_bang = primary_id.split('!').next().unwrap_or(primary_id);
    let before_underscore = before_bang.split('_').next().unwrap_or(before_bang);
    let last_seg = before_underscore
        .rsplit(['.', '\\', '/'])
        .next()
        .unwrap_or(before_underscore)
        .trim();

    if last_seg.is_empty() {
        "Windows".to_string()
    } else {
        last_seg.to_string()
    }
}

fn open_wpn_readonly(path: &PathBuf) -> Option<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    let _ = conn.busy_timeout(Duration::from_millis(200));
    Some(conn)
}

fn get_latest_notification_id(path: &PathBuf) -> i64 {
    let Some(conn) = open_wpn_readonly(path) else {
        return 0;
    };
    conn.query_row(
        "SELECT COALESCE(MAX(Id), 0) FROM Notification WHERE Type IN ('toast', 'toastCondensed')",
        [],
        |row| row.get::<_, i64>(0),
    )
    .unwrap_or(0)
}

fn parse_notification_row(
    conn: &Connection,
    id: i64,
    handler_id: i64,
    primary_id: String,
    payload_bytes: Vec<u8>,
    arrival_time: i64,
) -> Option<WindowsNotification> {
    let xml = String::from_utf8_lossy(&payload_bytes);
    let texts = extract_toast_texts(&xml);
    if texts.is_empty() {
        return None;
    }
    let app = format_app_name(&primary_id);
    let title = texts[0].clone();
    let body = if texts.len() > 1 {
        texts[1..].join(" · ")
    } else {
        String::new()
    };

    let icon = extract_toast_image_src(&xml)
        .and_then(|src| load_image_as_data_uri(&src))
        .or_else(|| lookup_handler_icon(conn, handler_id));

    Some(WindowsNotification {
        id,
        app,
        app_id: primary_id,
        title,
        body,
        icon,
        timestamp_ms: filetime_to_unix_ms(arrival_time),
    })
}

fn poll_new_notifications(path: &PathBuf, last_id: i64) -> Vec<WindowsNotification> {
    let Some(conn) = open_wpn_readonly(path) else {
        return Vec::new();
    };

    let Ok(mut stmt) = conn.prepare(
        "SELECT n.Id, n.HandlerId, COALESCE(h.PrimaryId, 'Windows'), n.Payload, COALESCE(n.ArrivalTime, 0) \
         FROM Notification n \
         LEFT JOIN NotificationHandler h ON n.HandlerId = h.RecordId \
         WHERE n.Type IN ('toast', 'toastCondensed') AND n.Id > ?1 \
         ORDER BY n.Id ASC \
         LIMIT 5",
    ) else {
        return Vec::new();
    };

    let Ok(rows) = stmt.query_map([last_id], |row| {
        let id: i64 = row.get(0)?;
        let handler_id: i64 = row.get(1).unwrap_or(0);
        let primary_id: String = row.get(2)?;
        let payload_bytes: Vec<u8> = row.get(3).unwrap_or_default();
        let arrival_time: i64 = row.get(4).unwrap_or(0);
        Ok((id, handler_id, primary_id, payload_bytes, arrival_time))
    }) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for (id, handler_id, primary_id, payload_bytes, arrival_time) in rows.flatten() {
        if let Some(notif) =
            parse_notification_row(&conn, id, handler_id, primary_id, payload_bytes, arrival_time)
        {
            out.push(notif);
        }
    }

    out
}

fn query_notification_history(path: &PathBuf, limit: usize) -> Vec<WindowsNotification> {
    let Some(conn) = open_wpn_readonly(path) else {
        return Vec::new();
    };

    let capped = limit.clamp(1, 80) as i64;
    let Ok(mut stmt) = conn.prepare(
        "SELECT n.Id, n.HandlerId, COALESCE(h.PrimaryId, 'Windows'), n.Payload, COALESCE(n.ArrivalTime, 0) \
         FROM Notification n \
         LEFT JOIN NotificationHandler h ON n.HandlerId = h.RecordId \
         WHERE n.Type IN ('toast', 'toastCondensed') \
         ORDER BY n.Id DESC \
         LIMIT ?1",
    ) else {
        return Vec::new();
    };

    let Ok(rows) = stmt.query_map([capped], |row| {
        let id: i64 = row.get(0)?;
        let handler_id: i64 = row.get(1).unwrap_or(0);
        let primary_id: String = row.get(2)?;
        let payload_bytes: Vec<u8> = row.get(3).unwrap_or_default();
        let arrival_time: i64 = row.get(4).unwrap_or(0);
        Ok((id, handler_id, primary_id, payload_bytes, arrival_time))
    }) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for (id, handler_id, primary_id, payload_bytes, arrival_time) in rows.flatten() {
        if let Some(notif) =
            parse_notification_row(&conn, id, handler_id, primary_id, payload_bytes, arrival_time)
        {
            out.push(notif);
        }
    }

    out
}

#[tauri::command]
pub async fn get_notification_history(limit: Option<usize>) -> Vec<WindowsNotification> {
    let Some(db_path) = wpn_db_path() else {
        return Vec::new();
    };
    let max_items = limit.unwrap_or(40);
    tokio::task::spawn_blocking(move || query_notification_history(&db_path, max_items))
        .await
        .unwrap_or_default()
}

pub fn start_notification_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let Some(db_path) = wpn_db_path() else {
            return;
        };

        let mut last_seen_id = tokio::task::spawn_blocking({
            let p = db_path.clone();
            move || get_latest_notification_id(&p)
        })
        .await
        .unwrap_or(0);

        loop {
            tokio::time::sleep(Duration::from_millis(2000)).await;
            if !NOTIFICATIONS_ENABLED.load(Ordering::Relaxed) {
                continue;
            }

            let p = db_path.clone();
            let current_last = last_seen_id;
            let new_items =
                tokio::task::spawn_blocking(move || poll_new_notifications(&p, current_last))
                    .await
                    .unwrap_or_default();

            for notif in new_items {
                if notif.id > last_seen_id {
                    last_seen_id = notif.id;
                }
                let _ = app.emit("windows-notification", notif);
            }
        }
    });
}

#[tauri::command]
pub fn set_notifications_enabled(enabled: bool) {
    NOTIFICATIONS_ENABLED.store(enabled, Ordering::Relaxed);
}

#[tauri::command]
pub fn trigger_test_notification(app: AppHandle) {
    let now_ms = chrono_like_id();
    let _ = app.emit(
        "windows-notification",
        WindowsNotification {
            id: now_ms,
            app: "Discord".to_string(),
            app_id: "com.squirrel.Discord.Discord".to_string(),
            title: "Notificación de prueba".to_string(),
            body: "Así aparecerán las notificaciones de Windows en Zenith.".to_string(),
            icon: None,
            timestamp_ms: now_ms,
        },
    );
}

fn chrono_like_id() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(1)
}

#[cfg(windows)]
fn build_match_needles(app_name: &str, app_id: Option<&str>) -> Vec<String> {
    let mut needles = Vec::new();
    let mut push_unique = |s: &str| {
        let low = s.trim().to_ascii_lowercase();
        if low.len() >= 2 && !needles.contains(&low) {
            needles.push(low);
        }
    };

    let lower_id = app_id.unwrap_or("").to_ascii_lowercase();
    let lower_name = app_name.to_ascii_lowercase();

    if lower_id.contains("yourphone") {
        push_unique("phoneexperiencehost");
        push_unique("enlace móvil");
        push_unique("phone link");
        return needles;
    }

    if lower_id.contains("visualstudiocode") || lower_name == "vs code" {
        push_unique("visual studio code");
        push_unique("code.exe");
        push_unique("antigravity");
    } else if lower_id.contains("vesktop") || lower_name.contains("vesktop") {
        push_unique("vesktop");
        push_unique("discord");
    } else if lower_id.contains("screensketch") {
        push_unique("snippingtool");
        push_unique("recortes");
        push_unique("screensketch");
    } else {
        push_unique(app_name);
        if let Some(id) = app_id {
            let before_bang = id.split('!').next().unwrap_or(id);
            let before_under = before_bang.split('_').next().unwrap_or(before_bang);
            if let Some(seg) = before_under.rsplit(['.', '\\', '/']).next() {
                push_unique(seg);
            }
        }
    }

    needles
}

#[cfg(windows)]
fn get_process_exe_lower(pid: u32) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if ok && len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase())
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn force_focus_hwnd(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId,
        IsIconic, SetForegroundWindow, ShowWindow, ASFW_ANY, SW_RESTORE, SW_SHOW,
    };

    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let fg = GetForegroundWindow();
        let fg_thread = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let cur_thread = GetCurrentThreadId();
        let target_thread = GetWindowThreadProcessId(hwnd, None);

        if fg_thread != 0 && fg_thread != cur_thread {
            let _ = AttachThreadInput(cur_thread, fg_thread, true);
        }
        if target_thread != 0 && target_thread != cur_thread {
            let _ = AttachThreadInput(cur_thread, target_thread, true);
        }

        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);

        if target_thread != 0 && target_thread != cur_thread {
            let _ = AttachThreadInput(cur_thread, target_thread, false);
        }
        if fg_thread != 0 && fg_thread != cur_thread {
            let _ = AttachThreadInput(cur_thread, fg_thread, false);
        }
    }
}

#[cfg(windows)]
fn focus_window_by_needles(needles: &[String]) -> bool {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible,
    };

    struct Search<'a> {
        needles: &'a [String],
        found: Option<HWND>,
    }

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let s = &mut *(lparam.0 as *mut Search);
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = GetWindowTextW(hwnd, &mut buf);
            let title = if copied > 0 {
                String::from_utf16_lossy(&buf[..copied as usize]).to_ascii_lowercase()
            } else {
                String::new()
            };
            if title.contains("zenith")
                || title.contains("harbor")
                || title.contains("freenusa")
                || title.contains("freedock")
            {
                return BOOL(1);
            }

            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let exe = if pid != 0 {
                get_process_exe_lower(pid).unwrap_or_default()
            } else {
                String::new()
            };

            for needle in s.needles {
                if title.contains(needle.as_str()) || exe.contains(needle.as_str()) {
                    s.found = Some(hwnd);
                    return BOOL(0);
                }
            }
            BOOL(1)
        }
    }

    if needles.is_empty() {
        return false;
    }

    let mut search = Search {
        needles,
        found: None,
    };

    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut search as *mut Search as isize));
        if let Some(hwnd) = search.found {
            force_focus_hwnd(hwnd);
            return true;
        }
    }
    false
}

#[cfg(windows)]
fn find_start_menu_shortcut(needles: &[String]) -> Option<PathBuf> {
    fn walk(dir: &std::path::Path, needles: &[String], depth: usize) -> Option<PathBuf> {
        if depth > 4 {
            return None;
        }
        let entries = std::fs::read_dir(dir).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = walk(&path, needles, depth + 1) {
                    return Some(found);
                }
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false)
            {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if needles.iter().any(|n| stem.contains(n.as_str())) {
                    return Some(path);
                }
            }
        }
        None
    }

    let mut roots = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        roots.push(PathBuf::from(progdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }

    for root in roots {
        if let Some(found) = walk(&root, needles, 0) {
            return Some(found);
        }
    }
    None
}

#[cfg(windows)]
fn shell_open_uri(uri: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = uri.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[tauri::command]
pub async fn open_notification_app(app_name: String, app_id: Option<String>) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

        let id_clone = app_id.clone();
        let name_clone = app_name.clone();
        let focused = tokio::task::spawn_blocking(move || {
            let needles = build_match_needles(&name_clone, id_clone.as_deref());
            focus_window_by_needles(&needles)
        })
        .await
        .unwrap_or(false);

        if focused {
            return Ok(());
        }

        // Special case: Phone Link notification sub-handlers (e.g. Microsoft.YourPhone_...!YourPhoneNotifications_...)
        if let Some(ref aumid) = app_id {
            let trimmed = aumid.trim();
            if trimmed.to_ascii_lowercase().contains("yourphone") {
                shell_open_uri("ms-phone:");
                return Ok(());
            }
            if trimmed.contains('!') {
                let _ = std::process::Command::new("explorer.exe")
                    .arg(format!("shell:AppsFolder\\{}", trimmed))
                    .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
                    .spawn();
                return Ok(());
            }
            if std::path::Path::new(trimmed).exists() {
                let _ = std::process::Command::new("explorer.exe")
                    .arg(trimmed)
                    .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
                    .spawn();
                return Ok(());
            }
        }

        // Fallback: find matching Start Menu shortcut (handles Squirrel/Electron apps like Vesktop, Discord, VS Code, etc.)
        let name_for_lnk = app_name.clone();
        let id_for_lnk = app_id.clone();
        let shortcut = tokio::task::spawn_blocking(move || {
            let needles = build_match_needles(&name_for_lnk, id_for_lnk.as_deref());
            find_start_menu_shortcut(&needles)
        })
        .await
        .ok()
        .flatten();

        if let Some(lnk) = shortcut {
            let _ = std::process::Command::new("explorer.exe")
                .arg(lnk)
                .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
                .spawn();
        }
    }
    Ok(())
}
