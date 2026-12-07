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
}

#[cfg(windows)]
fn capture_primary_monitor_png() -> Result<(PathBuf, Vec<u8>), String> {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

    unsafe {
        let width = GetSystemMetrics(SM_CXSCREEN);
        let height = GetSystemMetrics(SM_CYSCREEN);
        if width <= 0 || height <= 0 {
            return Err("No se pudo obtener la resolución de la pantalla".to_string());
        }

        let hdc_screen = GetDC(None);
        if hdc_screen.0.is_null() {
            return Err("No se pudo abrir el contexto gráfico de la pantalla".to_string());
        }

        let hdc_mem = CreateCompatibleDC(hdc_screen);
        let hbm = CreateCompatibleBitmap(hdc_screen, width, height);
        let old_obj = SelectObject(hdc_mem, hbm);

        let blt_ok = BitBlt(hdc_mem, 0, 0, width, height, hdc_screen, 0, 0, SRCCOPY).is_ok();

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

        let mut bgra = vec![0u8; (width * height * 4) as usize];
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

        // Convert BGRA -> RGB for smaller, crisp PNG
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for px in bgra.chunks_exact(4) {
            rgb.push(px[2]); // R
            rgb.push(px[1]); // G
            rgb.push(px[0]); // B
        }

        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let out_path = std::env::temp_dir().join(format!("freenusa_screen_{}.png", ts));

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

        // Build a lightweight downscaled PNG preview (max 240px wide) for the chat pill
        let preview_w = 240u32.min(width as u32);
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

#[tauri::command]
pub async fn capture_screen_for_agy(window: WebviewWindow) -> Result<ScreenCaptureResult, String> {
    // Hide the overlay briefly so it does not appear in the screenshot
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
    })
}
