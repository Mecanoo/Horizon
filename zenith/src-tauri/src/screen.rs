use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use tauri::WebviewWindow;

#[derive(Debug, Clone, Serialize)]
pub struct ScreenCaptureResult {
    pub path: String,
    pub preview: String,
    pub window_title: Option<String>,
}

#[cfg(windows)]
fn capture_rect_png(
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    prefix: &str,
) -> Result<(PathBuf, Vec<u8>), String> {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        SRCCOPY,
    };

    if width <= 0 || height <= 0 {
        return Err("Región de captura inválida".to_string());
    }

    unsafe {
        let hdc_screen = GetDC(None);
        if hdc_screen.0.is_null() {
            return Err("No se pudo abrir el contexto gráfico de la pantalla".to_string());
        }

        let hdc_mem = CreateCompatibleDC(hdc_screen);
        let hbm = CreateCompatibleBitmap(hdc_screen, width, height);
        let old_obj = SelectObject(hdc_mem, hbm);

        let blt_ok = BitBlt(
            hdc_mem,
            0,
            0,
            width,
            height,
            hdc_screen,
            left,
            top,
            SRCCOPY,
        )
        .is_ok();

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bgra = vec![0u8; (width as usize) * (height as usize) * 4];
        let lines = if blt_ok {
            GetDIBits(
                hdc_mem,
                hbm,
                0,
                height as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(hdc_mem, old_obj);
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(None, hdc_screen);

        if lines == 0 {
            return Err("Error al capturar los píxeles de la pantalla".to_string());
        }

        let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
        for px in bgra.chunks_exact(4) {
            rgb.push(px[2]);
            rgb.push(px[1]);
            rgb.push(px[0]);
        }

        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let out_path = std::env::temp_dir().join(format!("{}_{}.png", prefix, ts));

        {
            let file = File::create(&out_path).map_err(|e| e.to_string())?;
            let w = BufWriter::new(file);
            let mut encoder = png::Encoder::new(w, width as u32, height as u32);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
            writer.write_image_data(&rgb).map_err(|e| e.to_string())?;
        }

        let preview_w = 240u32.min(width as u32).max(1);
        let preview_h = ((height as u32) * preview_w / (width as u32)).max(1);
        let mut preview_rgb = Vec::with_capacity((preview_w * preview_h * 3) as usize);
        for py in 0..preview_h {
            let sy = (py as usize * height as usize) / preview_h as usize;
            for px in 0..preview_w {
                let sx = (px as usize * width as usize) / preview_w as usize;
                let idx = (sy * width as usize + sx) * 3;
                preview_rgb.push(rgb[idx]);
                preview_rgb.push(rgb[idx + 1]);
                preview_rgb.push(rgb[idx + 2]);
            }
        }

        let mut preview_png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut preview_png, preview_w, preview_h);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
            writer
                .write_image_data(&preview_rgb)
                .map_err(|e| e.to_string())?;
        }

        Ok((out_path, preview_png))
    }
}

#[cfg(windows)]
fn capture_primary_monitor_png() -> Result<(PathBuf, Vec<u8>), String> {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    if width <= 0 || height <= 0 {
        return Err("No se pudo obtener la resolución de la pantalla".to_string());
    }
    capture_rect_png(0, 0, width, height, "zenith_screen")
}

#[cfg(windows)]
fn is_horizon_process(pid: u32) -> bool {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    if pid == std::process::id() {
        return true;
    }
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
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
        if ok && size > 0 {
            let path = String::from_utf16_lossy(&buf[..size as usize]).to_ascii_lowercase();
            return path.ends_with("\\zenith.exe") || path.ends_with("\\harbor.exe");
        }
        false
    }
}

#[cfg(windows)]
fn inspect_candidate_window(
    hwnd: windows::Win32::Foundation::HWND,
) -> Option<(String, windows::Win32::Foundation::RECT)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_EXSTYLE, WS_EX_TOOLWINDOW,
    };

    unsafe {
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }

        let mut pid: u32 = 0;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || is_horizon_process(pid) {
            return None;
        }

        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return None;
        }

        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
            return None;
        }

        let mut class_buf = [0u16; 128];
        let class_len = GetClassNameW(hwnd, &mut class_buf);
        if class_len > 0 {
            let cls = String::from_utf16_lossy(&class_buf[..class_len as usize]);
            if matches!(
                cls.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow"
            ) {
                return None;
            }
        }

        let title_len = GetWindowTextLengthW(hwnd);
        if title_len <= 0 {
            return None;
        }
        let mut title_buf = vec![0u16; (title_len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut title_buf);
        if copied <= 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&title_buf[..copied as usize])
            .trim()
            .to_string();
        if title.is_empty() {
            return None;
        }

        let mut rect = RECT::default();
        let dwm_ok = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rect as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok();
        if !dwm_ok && GetWindowRect(hwnd, &mut rect).is_err() {
            return None;
        }

        if (rect.right - rect.left) < 60 || (rect.bottom - rect.top) < 60 {
            return None;
        }

        Some((title, rect))
    }
}

#[cfg(windows)]
fn capture_active_window_png() -> Result<(PathBuf, Vec<u8>, Option<String>), String> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
    };

    struct SearchState {
        found: Option<(String, RECT)>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let state = &mut *(lparam.0 as *mut SearchState);
            if let Some(hit) = inspect_candidate_window(hwnd) {
                state.found = Some(hit);
                return BOOL(0);
            }
            BOOL(1)
        }
    }

    let candidate = unsafe {
        let fg = GetForegroundWindow();
        if let Some(hit) = inspect_candidate_window(fg) {
            Some(hit)
        } else {
            let mut state = SearchState { found: None };
            let _ = EnumWindows(
                Some(enum_cb),
                LPARAM(&mut state as *mut SearchState as isize),
            );
            state.found
        }
    };

    if let Some((title, rect)) = candidate {
        let scr_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let scr_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        let left = rect.left.max(0);
        let top = rect.top.max(0);
        let right = rect.right.min(scr_w);
        let bottom = rect.bottom.min(scr_h);
        let w = right - left;
        let h = bottom - top;
        if w >= 60 && h >= 60 {
            let (path, preview) = capture_rect_png(left, top, w, h, "zenith_win")?;
            return Ok((path, preview, Some(title)));
        }
    }

    let (path, preview) = capture_primary_monitor_png()?;
    Ok((path, preview, None))
}

#[tauri::command]
pub async fn capture_screen_for_agy(window: WebviewWindow) -> Result<ScreenCaptureResult, String> {
    let _ = window.hide();
    tokio::time::sleep(std::time::Duration::from_millis(90)).await;

    #[cfg(windows)]
    let res = tokio::task::spawn_blocking(capture_primary_monitor_png)
        .await
        .map_err(|e| e.to_string())?;

    #[cfg(not(windows))]
    let res: Result<(PathBuf, Vec<u8>), String> =
        Err("Captura de pantalla solo soportada en Windows".to_string());

    let _ = window.show();
    let _ = window.set_focus();

    let (path, preview_bytes) = res?;
    Ok(ScreenCaptureResult {
        path: path.to_string_lossy().to_string(),
        preview: format!("data:image/png;base64,{}", STANDARD.encode(&preview_bytes)),
        window_title: None,
    })
}

#[tauri::command]
pub async fn capture_window_for_agy(window: WebviewWindow) -> Result<ScreenCaptureResult, String> {
    let _ = window.hide();
    tokio::time::sleep(std::time::Duration::from_millis(90)).await;

    #[cfg(windows)]
    let res = tokio::task::spawn_blocking(capture_active_window_png)
        .await
        .map_err(|e| e.to_string())?;

    #[cfg(not(windows))]
    let res: Result<(PathBuf, Vec<u8>, Option<String>), String> =
        Err("Captura de ventana solo soportada en Windows".to_string());

    let _ = window.show();
    let _ = window.set_focus();

    let (path, preview_bytes, window_title) = res?;
    Ok(ScreenCaptureResult {
        path: path.to_string_lossy().to_string(),
        preview: format!("data:image/png;base64,{}", STANDARD.encode(&preview_bytes)),
        window_title,
    })
}
