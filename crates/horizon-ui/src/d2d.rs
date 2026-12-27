use crate::color::Color;
use crate::geom::Rect;
use horizon_core::icons::BgraBitmap;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F,
    D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_ROUNDED_RECT, D2D1_UNIT_MODE_DIPS, D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device,
    ID2D1DeviceContext, ID2D1Factory1, ID2D1RenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory,
    IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactory2,
    IDXGISurface, IDXGISwapChain1,
};
use windows::core::{Interface, PCWSTR};

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn to_d2d_color(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

fn to_d2d_rect(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.x + r.w,
        bottom: r.y + r.h,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontKind {
    DisplayBold,
    DisplaySemiBold,
    Body,
    BodyMedium,
    BodySemiBold,
    Mono,
}

pub struct GpuSurface {
    _d3d_device: ID3D11Device,
    swap_chain: IDXGISwapChain1,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    _d2d_factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    dc: ID2D1DeviceContext,
    dwrite: IDWriteFactory,
    brush: ID2D1SolidColorBrush,
    bitmap_cache: HashMap<String, ID2D1Bitmap1>,
    format_cache: HashMap<(u8, u32, u8), IDWriteTextFormat>,
    width_px: u32,
    height_px: u32,
    dpi_scale: f32,
}

impl GpuSurface {
    pub fn new(hwnd: HWND, width_px: u32, height_px: u32, dpi_scale: f32) -> Result<Self, String> {
        let w = width_px.max(1);
        let h = height_px.max(1);
        let scale = dpi_scale.clamp(0.5, 4.0);

        unsafe {
            let feature_levels = [
                D3D_FEATURE_LEVEL_11_1,
                D3D_FEATURE_LEVEL_11_0,
                D3D_FEATURE_LEVEL_10_1,
                D3D_FEATURE_LEVEL_10_0,
            ];
            let mut d3d_device: Option<ID3D11Device> = None;
            let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;

            let hr = D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                flags,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                None,
            );
            if hr.is_err() || d3d_device.is_none() {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_WARP,
                    None,
                    flags,
                    Some(&feature_levels),
                    D3D11_SDK_VERSION,
                    Some(&mut d3d_device),
                    None,
                    None,
                )
                .map_err(|e| format!("D3D11CreateDevice failed: {}", e))?;
            }
            let d3d_device = d3d_device.ok_or("No D3D11 device created")?;
            let dxgi_device: IDXGIDevice = d3d_device.cast().map_err(|e| e.to_string())?;
            let adapter = dxgi_device.GetAdapter().map_err(|e| e.to_string())?;
            let dxgi_factory: IDXGIFactory2 =
                adapter.GetParent().map_err(|e| e.to_string())?;

            let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };

            let swap_chain = dxgi_factory
                .CreateSwapChainForComposition(&dxgi_device, &sc_desc, None)
                .map_err(|e| format!("CreateSwapChainForComposition failed: {}", e))?;

            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .map_err(|e| format!("D2D1CreateFactory failed: {}", e))?;
            let d2d_device = d2d_factory
                .CreateDevice(&dxgi_device)
                .map_err(|e| format!("D2D CreateDevice failed: {}", e))?;
            let dc = d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .map_err(|e| format!("D2D CreateDeviceContext failed: {}", e))?;

            dc.SetDpi(96.0 * scale, 96.0 * scale);
            dc.SetUnitMode(D2D1_UNIT_MODE_DIPS);

            let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)
                .map_err(|e| format!("DCompositionCreateDevice failed: {}", e))?;
            let dcomp_target = dcomp_device
                .CreateTargetForHwnd(hwnd, true)
                .map_err(|e| format!("CreateTargetForHwnd failed: {}", e))?;
            let dcomp_visual = dcomp_device
                .CreateVisual()
                .map_err(|e| format!("CreateVisual failed: {}", e))?;
            dcomp_visual
                .SetContent(&swap_chain)
                .map_err(|e| e.to_string())?;
            dcomp_target
                .SetRoot(&dcomp_visual)
                .map_err(|e| e.to_string())?;
            dcomp_device.Commit().map_err(|e| e.to_string())?;

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory failed: {}", e))?;
            let rt: ID2D1RenderTarget = dc.cast().map_err(|e| e.to_string())?;
            let brush = rt
                .CreateSolidColorBrush(&to_d2d_color(Color::WHITE), None)
                .map_err(|e| e.to_string())?;

            let mut surface = Self {
                _d3d_device: d3d_device,
                swap_chain,
                dcomp_device,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                _d2d_factory: d2d_factory,
                _d2d_device: d2d_device,
                dc,
                dwrite,
                brush,
                bitmap_cache: HashMap::new(),
                format_cache: HashMap::new(),
                width_px: w,
                height_px: h,
                dpi_scale: scale,
            };
            surface.bind_backbuffer()?;
            Ok(surface)
        }
    }

    fn bind_backbuffer(&mut self) -> Result<(), String> {
        unsafe {
            self.dc.SetTarget(None);
            let surface: IDXGISurface = self
                .swap_chain
                .GetBuffer(0)
                .map_err(|e| format!("SwapChain GetBuffer failed: {}", e))?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0 * self.dpi_scale,
                dpiY: 96.0 * self.dpi_scale,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let target: ID2D1Bitmap1 = self
                .dc
                .CreateBitmapFromDxgiSurface(&surface, Some(&props))
                .map_err(|e| format!("CreateBitmapFromDxgiSurface failed: {}", e))?;
            self.dc.SetTarget(&target);
            Ok(())
        }
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32, dpi_scale: f32) -> Result<(), String> {
        let w = width_px.max(1);
        let h = height_px.max(1);
        let scale = dpi_scale.clamp(0.5, 4.0);
        if w == self.width_px && h == self.height_px && (scale - self.dpi_scale).abs() < 0.01 {
            return Ok(());
        }
        unsafe {
            self.dc.SetTarget(None);
            if w != self.width_px || h != self.height_px {
                self.swap_chain
                    .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))
                    .map_err(|e| format!("ResizeBuffers failed: {}", e))?;
                self.width_px = w;
                self.height_px = h;
            }
            self.dpi_scale = scale;
            self.dc.SetDpi(96.0 * scale, 96.0 * scale);
        }
        self.bind_backbuffer()
    }

    pub fn logical_size(&self) -> (f32, f32) {
        (
            self.width_px as f32 / self.dpi_scale,
            self.height_px as f32 / self.dpi_scale,
        )
    }

    pub fn begin_draw(&self) {
        unsafe {
            self.dc.BeginDraw();
            self.dc.Clear(Some(&to_d2d_color(Color::TRANSPARENT)));
        }
    }

    pub fn end_draw(&self) -> Result<(), String> {
        unsafe {
            self.dc
                .EndDraw(None, None)
                .map_err(|e| format!("EndDraw failed: {}", e))?;
            let _ = self.swap_chain.Present(1, DXGI_PRESENT(0));
            let _ = self.dcomp_device.Commit();
        }
        Ok(())
    }

    pub fn fill_rounded_rect(&self, rect: Rect, radius: f32, color: Color) {
        unsafe {
            self.brush.SetColor(&to_d2d_color(color));
            let rr = D2D1_ROUNDED_RECT {
                rect: to_d2d_rect(rect),
                radiusX: radius,
                radiusY: radius,
            };
            self.dc.FillRoundedRectangle(&rr, &self.brush);
        }
    }

    pub fn stroke_rounded_rect(&self, rect: Rect, radius: f32, color: Color, stroke_width: f32) {
        unsafe {
            self.brush.SetColor(&to_d2d_color(color));
            let rr = D2D1_ROUNDED_RECT {
                rect: to_d2d_rect(rect),
                radiusX: radius,
                radiusY: radius,
            };
            self.dc
                .DrawRoundedRectangle(&rr, &self.brush, stroke_width, None);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: Color) {
        unsafe {
            self.brush.SetColor(&to_d2d_color(color));
            self.dc.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: r,
                    radiusY: r,
                },
                &self.brush,
            );
        }
    }

    pub fn fill_linear_gradient_v(
        &self,
        rect: Rect,
        radius: f32,
        top_color: Color,
        bottom_color: Color,
    ) {
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: to_d2d_color(top_color),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: to_d2d_color(bottom_color),
            },
        ];
        unsafe {
            let Ok(rt) = self.dc.cast::<ID2D1RenderTarget>() else {
                return;
            };
            let Ok(coll) =
                rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            else {
                return;
            };
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F {
                    x: rect.x,
                    y: rect.y,
                },
                endPoint: D2D_POINT_2F {
                    x: rect.x,
                    y: rect.bottom(),
                },
            };
            let Ok(grad) = rt.CreateLinearGradientBrush(&props, None, &coll) else {
                return;
            };
            let rr = D2D1_ROUNDED_RECT {
                rect: to_d2d_rect(rect),
                radiusX: radius,
                radiusY: radius,
            };
            self.dc.FillRoundedRectangle(&rr, &grad);
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: Color, width: f32) {
        unsafe {
            self.brush.SetColor(&to_d2d_color(color));
            self.dc.DrawLine(
                D2D_POINT_2F { x: x1, y: y1 },
                D2D_POINT_2F { x: x2, y: y2 },
                &self.brush,
                width,
                None,
            );
        }
    }

    /// Draws an Achromatic Optical Liquid Glass vessel with layered shadow, dark obsidian
    /// body, vertical specular sheen, optional accent tint, crisp glass rim, and top highlight.
    pub fn draw_glass_panel(
        &self,
        rect: Rect,
        radius: f32,
        opacity: f32,
        accent_rgb: [f32; 3],
        accent_strength: f32,
    ) {
        let op = opacity.clamp(0.45, 0.96);

        // Soft multi-layer ambient shadow
        self.fill_rounded_rect(
            Rect::new(rect.x - 1.0, rect.y + 4.0, rect.w + 2.0, rect.h + 2.0),
            radius + 2.0,
            Color::rgba(0.0, 0.0, 0.0, 0.24),
        );
        self.fill_rounded_rect(
            Rect::new(rect.x - 3.0, rect.y + 8.0, rect.w + 6.0, rect.h + 5.0),
            radius + 5.0,
            Color::rgba(0.0, 0.0, 0.0, 0.14),
        );

        // Dark obsidian translucent base
        self.fill_rounded_rect(rect, radius, Color::OBSIDIAN.with_alpha(op));

        // Optical specular top sheen
        self.fill_linear_gradient_v(
            rect,
            radius,
            Color::rgba(1.0, 1.0, 1.0, 0.095),
            Color::rgba(1.0, 1.0, 1.0, 0.01),
        );

        // Optional subtle Windows accent tint along top edge
        if accent_strength > 0.005 {
            self.fill_linear_gradient_v(
                rect,
                radius,
                Color::from_rgb_f32(accent_rgb, accent_strength * 0.18),
                Color::TRANSPARENT,
            );
        }

        // Crisp 1px glass rim
        self.stroke_rounded_rect(rect.inset(0.5), (radius - 0.5).max(0.0), Color::GLASS_RIM, 1.0);

        // Top specular reflection hairline
        let pad = radius.min(rect.w * 0.35);
        if rect.w > pad * 2.0 + 4.0 {
            self.draw_line(
                rect.x + pad,
                rect.y + 0.75,
                rect.right() - pad,
                rect.y + 0.75,
                Color::GLASS_SPECULAR,
                1.0,
            );
        }
    }

    pub fn draw_slider(&self, rect: Rect, fraction: f32, accent_rgb: [f32; 3], muted: bool) {
        let frac = fraction.clamp(0.0, 1.0);
        let track_h = 5.0;
        let track_y = rect.center_y() - track_h * 0.5;
        let track = Rect::new(rect.x, track_y, rect.w, track_h);
        self.fill_rounded_rect(track, track_h * 0.5, Color::rgba(1.0, 1.0, 1.0, 0.14));

        let fill_w = (rect.w * frac).max(0.0);
        if fill_w > 1.0 {
            let fill_color = if muted {
                Color::rgba(1.0, 1.0, 1.0, 0.30)
            } else {
                Color::from_rgb_f32(accent_rgb, 0.95)
            };
            self.fill_rounded_rect(
                Rect::new(rect.x, track_y, fill_w, track_h),
                track_h * 0.5,
                fill_color,
            );
        }

        let thumb_x = rect.x + fill_w;
        self.fill_circle(
            thumb_x,
            rect.center_y(),
            6.5,
            Color::rgba(0.0, 0.0, 0.0, 0.35),
        );
        self.fill_circle(
            thumb_x,
            rect.center_y(),
            5.5,
            if muted {
                Color::rgba(0.75, 0.78, 0.84, 0.95)
            } else {
                Color::WHITE
            },
        );
    }

    fn get_text_format(&mut self, kind: FontKind, size: f32, align: TextAlign) -> Option<IDWriteTextFormat> {
        let kind_key = match kind {
            FontKind::DisplayBold => 0,
            FontKind::DisplaySemiBold => 1,
            FontKind::Body => 2,
            FontKind::BodyMedium => 3,
            FontKind::BodySemiBold => 4,
            FontKind::Mono => 5,
        };
        let size_key = (size * 10.0).round() as u32;
        let align_key = match align {
            TextAlign::Left => 0,
            TextAlign::Center => 1,
            TextAlign::Right => 2,
        };
        let key = (kind_key, size_key, align_key);
        if let Some(fmt) = self.format_cache.get(&key) {
            return Some(fmt.clone());
        }

        let (family, weight) = match kind {
            FontKind::DisplayBold => ("Segoe UI Variable Display", DWRITE_FONT_WEIGHT_BOLD),
            FontKind::DisplaySemiBold => ("Segoe UI Variable Display", DWRITE_FONT_WEIGHT_SEMI_BOLD),
            FontKind::Body => ("Segoe UI Variable Text", DWRITE_FONT_WEIGHT_NORMAL),
            FontKind::BodyMedium => ("Segoe UI Variable Text", DWRITE_FONT_WEIGHT_MEDIUM),
            FontKind::BodySemiBold => ("Segoe UI Variable Text", DWRITE_FONT_WEIGHT_SEMI_BOLD),
            FontKind::Mono => ("Cascadia Mono", DWRITE_FONT_WEIGHT_NORMAL),
        };

        let family_w = to_wide(family);
        let locale_w = to_wide("es-ES");
        unsafe {
            let fmt = self
                .dwrite
                .CreateTextFormat(
                    PCWSTR(family_w.as_ptr()),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    PCWSTR(locale_w.as_ptr()),
                )
                .ok()?;

            let _ = fmt.SetTextAlignment(match align {
                TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            if let Ok(ellipsis) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                let _ = fmt.SetTrimming(&trimming, &ellipsis);
            }
            self.format_cache.insert(key, fmt.clone());
            Some(fmt)
        }
    }

    pub fn draw_text(
        &mut self,
        text: &str,
        rect: Rect,
        size: f32,
        color: Color,
        kind: FontKind,
        align: TextAlign,
    ) {
        if text.is_empty() || rect.w <= 1.0 || rect.h <= 1.0 {
            return;
        }
        let Some(fmt) = self.get_text_format(kind, size, align) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            self.brush.SetColor(&to_d2d_color(color));
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            self.dc.DrawText(
                &wide,
                &fmt,
                &to_d2d_rect(rect),
                &self.brush,
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub fn draw_text_top(
        &mut self,
        text: &str,
        rect: Rect,
        size: f32,
        color: Color,
        kind: FontKind,
        align: TextAlign,
    ) {
        if text.is_empty() || rect.w <= 1.0 || rect.h <= 1.0 {
            return;
        }
        let Some(fmt) = self.get_text_format(kind, size, align) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            self.brush.SetColor(&to_d2d_color(color));
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            self.dc.DrawText(
                &wide,
                &fmt,
                &to_d2d_rect(rect),
                &self.brush,
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        }
    }

    /// Uploads a premultiplied BGRA bitmap directly into VRAM (cached by `key`) and draws it.
    pub fn draw_bgra_bitmap(&mut self, key: &str, bmp: &BgraBitmap, dest: Rect, opacity: f32) {
        if bmp.width == 0 || bmp.height == 0 || bmp.pixels.len() < (bmp.width * bmp.height * 4) as usize {
            return;
        }
        if !self.bitmap_cache.contains_key(key) {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let size = D2D_SIZE_U {
                width: bmp.width,
                height: bmp.height,
            };
            let pitch = bmp.width * 4;
            let created = unsafe {
                self.dc
                    .CreateBitmap(size, Some(bmp.pixels.as_ptr() as *const _), pitch, &props)
            };
            if let Ok(d2d_bmp) = created {
                self.bitmap_cache.insert(key.to_string(), d2d_bmp);
            }
        }
        if let Some(d2d_bmp) = self.bitmap_cache.get(key) {
            unsafe {
                self.dc.DrawBitmap(
                    d2d_bmp,
                    Some(&to_d2d_rect(dest)),
                    opacity.clamp(0.0, 1.0),
                    windows::Win32::Graphics::Direct2D::D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                    None,
                    None,
                );
            }
        }
    }
}

pub fn hwnd_client_size(hwnd: HWND) -> (u32, u32) {
    let mut rc = RECT::default();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
    }
    (
        (rc.right - rc.left).max(1) as u32,
        (rc.bottom - rc.top).max(1) as u32,
    )
}
