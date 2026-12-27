use crate::state::AppSnapshot;
use horizon_core::icons;
use horizon_core::launcher::{SearchEntry, SearchEntryKind, build_search_results};
use horizon_ui::color::Color;
use horizon_ui::d2d::{FontKind, GpuSurface, TextAlign};
use horizon_ui::geom::{HitMap, Point, Rect};
use horizon_ui::layout::compute_row_rects;
use horizon_ui::spring::{Spring, SpringConfig};
use std::collections::HashSet;

pub const HARBOR_WIN_W: f32 = 1040.0;
pub const HARBOR_WIN_H: f32 = 520.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarborPanel {
    None,
    Launcher,
    Audio,
}

#[derive(Debug, Clone)]
pub enum HarborAction {
    ToggleLauncher,
    ToggleAudio,
    ShowDesktop,
    DockWindow(isize),
    DockLaunch { path: String },
    LauncherSelect(usize),
    MasterMute,
    MasterVolume(Rect),
    SessionMute(u32),
    SessionVolume { pid: u32, rect: Rect },
    SetOutputDevice(String),
}

struct DockSlot {
    label: String,
    icon_key: String,
    is_open: bool,
    is_focused: bool,
    action: HarborAction,
}

pub struct HarborView {
    pub panel: HarborPanel,
    pub query: String,
    pub selected_idx: usize,
    pub search_results: Vec<SearchEntry>,
    pub hover_dock_idx: Option<usize>,
    pub hover_action: Option<HarborAction>,
    pub panel_progress: Spring,
    pub dock_y_offset: Spring,
    pub hit_map: HitMap<HarborAction>,
    pub dragging_master: bool,
    pub dragging_pid: Option<u32>,
    last_master_slider: Option<Rect>,
    last_session_sliders: Vec<(u32, Rect)>,
    tooltip_label: Option<(String, f32, f32)>,
}

impl HarborView {
    pub fn new(preset: &str) -> Self {
        let cfg = SpringConfig::from_preset(preset);
        Self {
            panel: HarborPanel::None,
            query: String::new(),
            selected_idx: 0,
            search_results: Vec::new(),
            hover_dock_idx: None,
            hover_action: None,
            panel_progress: Spring::new(0.0, SpringConfig::snappy()),
            dock_y_offset: Spring::new(0.0, cfg),
            hit_map: HitMap::new(),
            dragging_master: false,
            dragging_pid: None,
            last_master_slider: None,
            last_session_sliders: Vec::new(),
            tooltip_label: None,
        }
    }

    pub fn is_animating(&self) -> bool {
        !self.panel_progress.is_settled() || !self.dock_y_offset.is_settled()
    }

    pub fn toggle_launcher(&mut self, snap: &AppSnapshot) -> bool {
        if self.panel == HarborPanel::Launcher {
            self.panel = HarborPanel::None;
            false
        } else {
            self.panel = HarborPanel::Launcher;
            self.query.clear();
            self.selected_idx = 0;
            self.refresh_search(snap);
            true
        }
    }

    pub fn close_panel(&mut self) {
        self.panel = HarborPanel::None;
        self.dragging_master = false;
        self.dragging_pid = None;
    }

    pub fn refresh_search(&mut self, snap: &AppSnapshot) {
        self.search_results = build_search_results(
            &self.query,
            &snap.windows,
            &snap.installed_apps,
            &snap.config.frecency,
            8,
        );
        if self.selected_idx >= self.search_results.len() {
            self.selected_idx = 0;
        }
    }

    pub fn handle_char(&mut self, ch: char, snap: &AppSnapshot) {
        if self.panel != HarborPanel::Launcher {
            return;
        }
        if ch == '\x08' {
            self.query.pop();
            self.selected_idx = 0;
            self.refresh_search(snap);
        } else if !ch.is_control() && self.query.len() < 120 {
            self.query.push(ch);
            self.selected_idx = 0;
            self.refresh_search(snap);
        }
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.search_results.len();
        if len == 0 {
            return;
        }
        let cur = self.selected_idx as isize;
        self.selected_idx = (cur + delta).rem_euclid(len as isize) as usize;
    }

    pub fn tick(&mut self, dt: f32, snap: &AppSnapshot, cursor: Option<Point>) {
        let peek = snap.harbor_fullscreen_hidden
            && cursor
                .map(|p| p.y >= HARBOR_WIN_H - 12.0)
                .unwrap_or(false);
        let hide_dock =
            snap.config.auto_hide_fullscreen && snap.harbor_fullscreen_hidden && !peek && self.panel == HarborPanel::None;

        self.panel_progress
            .set_target(if self.panel == HarborPanel::None {
                0.0
            } else {
                100.0
            });
        self.dock_y_offset.set_target(if hide_dock { 90.0 } else { 0.0 });
        self.panel_progress.step(dt);
        self.dock_y_offset.step(dt);
    }

    pub fn handle_move(&mut self, p: Point) -> Option<(Option<u32>, u32)> {
        if self.dragging_master
            && let Some(rect) = self.last_master_slider
        {
            let frac = ((p.x - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
            return Some((None, (frac * 100.0).round() as u32));
        }
        if let Some(pid) = self.dragging_pid
            && let Some((_, rect)) = self.last_session_sliders.iter().find(|(id, _)| *id == pid)
        {
            let frac = ((p.x - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
            return Some((Some(pid), (frac * 100.0).round() as u32));
        }
        self.hover_action = self.hit_map.hit_test(p).cloned();
        None
    }

    pub fn handle_up(&mut self) {
        self.dragging_master = false;
        self.dragging_pid = None;
    }

    pub fn handle_leave(&mut self) {
        self.hover_dock_idx = None;
        self.hover_action = None;
        self.tooltip_label = None;
    }

    pub fn handle_down(&mut self, p: Point) -> Option<HarborAction> {
        let act = self.hit_map.hit_test(p).cloned();
        match &act {
            Some(HarborAction::MasterVolume(_)) => {
                self.dragging_master = true;
            }
            Some(HarborAction::SessionVolume { pid, .. }) => {
                self.dragging_pid = Some(*pid);
            }
            _ => {}
        }
        act
    }

    pub fn has_hit(&self, p: Point) -> bool {
        self.hit_map.contains_any(p)
    }

    fn build_dock_slots(&self, snap: &AppSnapshot) -> Vec<DockSlot> {
        let mut slots = Vec::new();
        let mut open_by_id: HashSet<String> = HashSet::new();

        for p in &snap.pinned {
            let matching = snap.windows.iter().find(|w| w.app_id == p.id);
            if let Some(w) = matching {
                open_by_id.insert(w.app_id.clone());
                slots.push(DockSlot {
                    label: w.app_name.clone(),
                    icon_key: w.icon_key.clone(),
                    is_open: true,
                    is_focused: w.is_focused,
                    action: HarborAction::DockWindow(w.hwnd),
                });
            } else {
                slots.push(DockSlot {
                    label: p.name.clone(),
                    icon_key: p.icon_key.clone(),
                    is_open: false,
                    is_focused: false,
                    action: HarborAction::DockLaunch {
                        path: p.launch_path.clone(),
                    },
                });
            }
        }

        let mut seen_extra: HashSet<String> = HashSet::new();
        for w in &snap.windows {
            if !open_by_id.contains(&w.app_id) && seen_extra.insert(w.app_id.clone()) {
                slots.push(DockSlot {
                    label: w.app_name.clone(),
                    icon_key: w.icon_key.clone(),
                    is_open: true,
                    is_focused: w.is_focused,
                    action: HarborAction::DockWindow(w.hwnd),
                });
            }
        }

        slots
    }

    pub fn render(&mut self, gpu: &mut GpuSurface, snap: &AppSnapshot, cursor: Option<Point>) {
        self.hit_map.clear();
        self.last_master_slider = None;
        self.last_session_sliders.clear();
        self.tooltip_label = None;

        let (win_w, win_h) = gpu.logical_size();
        let accent = snap.accent.rgb;
        let slots = self.build_dock_slots(snap);
        let slot_count = slots.len();

        let base_item = 44.0;
        let util_count = 3; // Launcher, Audio, Show Desktop
        let gap = 8.0;
        let pad_x = 14.0;
        let sep_w = if slot_count > 0 { 16.0 } else { 0.0 };
        let dock_h = 62.0;
        let dock_w = (pad_x * 2.0
            + (util_count + slot_count) as f32 * base_item
            + ((util_count + slot_count).saturating_sub(1)) as f32 * gap
            + sep_w
            + 78.0)
            .min(win_w - 24.0);
        let dock_x = (win_w - dock_w) * 0.5;
        let dock_y = win_h - dock_h - 14.0 + self.dock_y_offset.value;

        let dock_rect = Rect::new(dock_x, dock_y, dock_w, dock_h);

        // Render morphed overlay panel (Launcher or Audio) above the dock
        let prog = (self.panel_progress.value / 100.0).clamp(0.0, 1.0);
        if prog > 0.02 && self.panel != HarborPanel::None {
            match self.panel {
                HarborPanel::Launcher => self.render_launcher(gpu, snap, dock_rect, prog),
                HarborPanel::Audio => self.render_audio(gpu, snap, dock_rect, prog),
                HarborPanel::None => {}
            }
        }

        if dock_y > win_h {
            return;
        }

        // Main Liquid Glass Dock bar
        gpu.draw_glass_panel(dock_rect, 22.0, snap.config.glass_opacity, accent, 0.16);

        let left_area_w = util_count as f32 * base_item + (util_count - 1) as f32 * gap;
        let left_rects = compute_row_rects(
            Rect::new(dock_rect.x + pad_x, dock_rect.y, left_area_w, dock_rect.h),
            &[base_item, base_item, base_item],
            base_item,
            gap,
        );

        let utils = [
            (
                "⊞",
                "Launcher",
                HarborAction::ToggleLauncher,
                self.panel == HarborPanel::Launcher,
            ),
            (
                if snap.audio.muted { "🔇" } else { "🔊" },
                "Mezclador",
                HarborAction::ToggleAudio,
                self.panel == HarborPanel::Audio,
            ),
            ("▭", "Escritorio", HarborAction::ShowDesktop, false),
        ];

        for (i, rect) in left_rects.iter().enumerate() {
            let (glyph, label, action, active) = &utils[i];
            let hovered = cursor.map(|c| rect.contains(c)).unwrap_or(false);
            let bg = if *active {
                Color::from_rgb_f32(accent, 0.34)
            } else if hovered {
                Color::rgba(1.0, 1.0, 1.0, 0.14)
            } else {
                Color::rgba(1.0, 1.0, 1.0, 0.06)
            };
            gpu.fill_rounded_rect(*rect, 13.0, bg);
            gpu.stroke_rounded_rect(
                *rect,
                13.0,
                if *active {
                    Color::from_rgb_f32(accent, 0.72)
                } else {
                    Color::rgba(1.0, 1.0, 1.0, 0.09)
                },
                1.0,
            );
            gpu.draw_text(
                glyph,
                *rect,
                17.0,
                Color::TEXT_PRIMARY,
                FontKind::DisplayBold,
                TextAlign::Center,
            );
            if hovered {
                self.tooltip_label = Some(((*label).to_string(), rect.center_x(), dock_rect.y - 10.0));
            }
            self.hit_map.push(*rect, action.clone());
        }

        // Vertical glass divider
        let mut cursor_x = dock_rect.x + pad_x + left_area_w + 8.0;
        if slot_count > 0 {
            gpu.draw_line(
                cursor_x,
                dock_rect.y + 14.0,
                cursor_x,
                dock_rect.bottom() - 14.0,
                Color::rgba(1.0, 1.0, 1.0, 0.14),
                1.0,
            );
            cursor_x += 8.0;
        }

        // App icon slots with magnetic magnification toward cursor
        let slot_widths: Vec<f32> = vec![base_item; slot_count];
        let slot_rects = compute_row_rects(
            Rect::new(
                cursor_x,
                dock_rect.y,
                (slot_count as f32 * base_item + slot_count.saturating_sub(1) as f32 * gap).max(0.0),
                dock_rect.h,
            ),
            &slot_widths,
            base_item,
            gap,
        );

        self.hover_dock_idx = None;
        for (i, slot) in slots.iter().enumerate() {
            let base = slot_rects[i];
            let mag = if let Some(c) = cursor {
                if dock_rect.expand(20.0).contains(c) {
                    let dist = (c.x - base.center_x()).abs();
                    (1.0 - dist / 110.0).max(0.0)
                } else {
                    0.0
                }
            } else {
                0.0
            };
            let scale = 1.0 + mag * 0.24;
            let sz = base_item * scale;
            let lift = mag * 8.0;
            let draw_r = Rect::new(
                base.center_x() - sz * 0.5,
                base.center_y() - sz * 0.5 - lift,
                sz,
                sz,
            );

            let hovered = cursor.map(|c| base.contains(c)).unwrap_or(false);
            if hovered {
                self.hover_dock_idx = Some(i);
                self.tooltip_label = Some((slot.label.clone(), base.center_x(), dock_rect.y - 12.0 - lift));
            }

            // Subtle halo under focused / hovered icon
            if slot.is_focused || hovered {
                gpu.fill_rounded_rect(
                    draw_r,
                    12.0,
                    Color::rgba(1.0, 1.0, 1.0, if slot.is_focused { 0.14 } else { 0.08 }),
                );
            }

            if let Some(bmp) = icons::get_cached_icon(&slot.icon_key) {
                let icon_r = draw_r.inset(5.0);
                gpu.draw_bgra_bitmap(&slot.icon_key, &bmp, icon_r, 1.0);
            } else {
                let initial = slot
                    .label
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "A".to_string());
                gpu.fill_rounded_rect(draw_r.inset(5.0), 10.0, Color::rgba(1.0, 1.0, 1.0, 0.14));
                gpu.draw_text(
                    &initial,
                    draw_r,
                    15.0 * scale,
                    Color::TEXT_PRIMARY,
                    FontKind::DisplayBold,
                    TextAlign::Center,
                );
            }

            // Open / Focused indicator dot
            if slot.is_open {
                let dot_w = if slot.is_focused { 14.0 } else { 5.0 };
                gpu.fill_rounded_rect(
                    Rect::new(base.center_x() - dot_w * 0.5, dock_rect.bottom() - 7.0, dot_w, 3.0),
                    1.5,
                    if slot.is_focused {
                        Color::from_rgb_f32(accent, 1.0)
                    } else {
                        Color::rgba(1.0, 1.0, 1.0, 0.55)
                    },
                );
            }

            self.hit_map.push(base, slot.action.clone());
        }

        // Right micro status chip (volume + battery)
        let chip_r = Rect::new(dock_rect.right() - 76.0, dock_rect.y + 14.0, 62.0, 34.0);
        gpu.fill_rounded_rect(chip_r, 11.0, Color::rgba(1.0, 1.0, 1.0, 0.05));
        let top_txt = format!("{}%", snap.audio.volume);
        let bot_txt = if snap.power.has_battery {
            format!("{}%", snap.power.percent)
        } else {
            "AC".to_string()
        };
        gpu.draw_text(
            &top_txt,
            Rect::new(chip_r.x, chip_r.y + 2.0, chip_r.w, 16.0),
            10.0,
            if snap.audio.muted {
                Color::ROSE
            } else {
                Color::TEXT_PRIMARY
            },
            FontKind::Mono,
            TextAlign::Center,
        );
        gpu.draw_text(
            &bot_txt,
            Rect::new(chip_r.x, chip_r.y + 16.0, chip_r.w, 15.0),
            9.5,
            if snap.power.charging {
                Color::EMERALD
            } else {
                Color::TEXT_MUTED
            },
            FontKind::Mono,
            TextAlign::Center,
        );
        self.hit_map.push(chip_r, HarborAction::ToggleAudio);

        // Hover tooltip pill
        if let Some((ref text, cx, bottom_y)) = self.tooltip_label
            && self.panel == HarborPanel::None
        {
            let tw = (text.chars().count() as f32 * 6.8 + 20.0).clamp(54.0, 220.0);
            let tr = Rect::new(cx - tw * 0.5, bottom_y - 24.0, tw, 24.0);
            gpu.fill_rounded_rect(tr, 8.0, Color::rgba_u8(11, 12, 16, 235));
            gpu.stroke_rounded_rect(tr, 8.0, Color::GLASS_RIM, 1.0);
            gpu.draw_text(
                text,
                tr,
                11.0,
                Color::TEXT_PRIMARY,
                FontKind::BodyMedium,
                TextAlign::Center,
            );
        }
    }

    fn render_launcher(
        &mut self,
        gpu: &mut GpuSurface,
        snap: &AppSnapshot,
        dock_rect: Rect,
        prog: f32,
    ) {
        let w = 560.0;
        let max_h = 412.0;
        let h = max_h * (0.86 + 0.14 * prog);
        let x = dock_rect.center_x() - w * 0.5;
        let y = dock_rect.y - 14.0 - h + (1.0 - prog) * 16.0;
        let panel = Rect::new(x, y, w, h);

        gpu.draw_glass_panel(panel, 22.0, (snap.config.glass_opacity + 0.08).min(0.95), snap.accent.rgb, 0.18);

        // Search input box
        let search_r = Rect::new(panel.x + 16.0, panel.y + 16.0, panel.w - 32.0, 44.0);
        gpu.fill_rounded_rect(search_r, 13.0, Color::rgba(0.0, 0.0, 0.0, 0.34));
        gpu.stroke_rounded_rect(
            search_r,
            13.0,
            Color::from_rgb_f32(snap.accent.rgb, 0.55),
            1.0,
        );

        let display_q = if self.query.is_empty() {
            "Buscar apps, ventanas, 145*1.21 o URL…".to_string()
        } else {
            format!("{}│", self.query)
        };
        gpu.draw_text(
            &display_q,
            Rect::new(search_r.x + 14.0, search_r.y, search_r.w - 28.0, search_r.h),
            14.0,
            if self.query.is_empty() {
                Color::TEXT_MUTED
            } else {
                Color::TEXT_PRIMARY
            },
            FontKind::BodyMedium,
            TextAlign::Left,
        );

        // Results list
        let mut ry = search_r.bottom() + 10.0;
        let row_h = 40.0;
        for (i, entry) in self.search_results.iter().enumerate() {
            if ry + row_h > panel.bottom() - 28.0 {
                break;
            }
            let row = Rect::new(panel.x + 12.0, ry, panel.w - 24.0, row_h);
            let selected = i == self.selected_idx;
            if selected {
                gpu.fill_rounded_rect(row, 11.0, Color::rgba(1.0, 1.0, 1.0, 0.12));
                gpu.stroke_rounded_rect(row, 11.0, Color::rgba(1.0, 1.0, 1.0, 0.14), 1.0);
            }

            // Icon if available
            let icon_r = Rect::new(row.x + 10.0, row.center_y() - 12.0, 24.0, 24.0);
            match &entry.kind {
                SearchEntryKind::App { icon_key, .. } => {
                    if let Some(bmp) = icons::get_cached_icon(icon_key) {
                        gpu.draw_bgra_bitmap(icon_key, &bmp, icon_r, 1.0);
                    } else {
                        gpu.fill_rounded_rect(icon_r, 6.0, Color::rgba(1.0, 1.0, 1.0, 0.12));
                    }
                }
                SearchEntryKind::Calc { .. } => {
                    gpu.fill_rounded_rect(icon_r, 6.0, Color::from_rgb_f32(snap.accent.rgb, 0.30));
                    gpu.draw_text("=", icon_r, 13.0, Color::WHITE, FontKind::Mono, TextAlign::Center);
                }
                _ => {
                    gpu.fill_rounded_rect(icon_r, 6.0, Color::rgba(1.0, 1.0, 1.0, 0.10));
                    gpu.draw_text(
                        &entry.badge[..1],
                        icon_r,
                        11.0,
                        Color::TEXT_SECONDARY,
                        FontKind::Mono,
                        TextAlign::Center,
                    );
                }
            }

            gpu.draw_text(
                &entry.title,
                Rect::new(row.x + 44.0, row.y + 3.0, row.w - 120.0, 20.0),
                12.5,
                Color::TEXT_PRIMARY,
                FontKind::BodySemiBold,
                TextAlign::Left,
            );
            gpu.draw_text(
                &entry.subtitle,
                Rect::new(row.x + 44.0, row.y + 21.0, row.w - 120.0, 16.0),
                10.5,
                Color::TEXT_MUTED,
                FontKind::Body,
                TextAlign::Left,
            );

            // Badge chip
            let badge_r = Rect::new(row.right() - 68.0, row.center_y() - 9.0, 58.0, 18.0);
            gpu.fill_rounded_rect(badge_r, 6.0, Color::rgba(1.0, 1.0, 1.0, 0.08));
            gpu.draw_text(
                entry.badge,
                badge_r,
                9.0,
                Color::TEXT_SECONDARY,
                FontKind::Mono,
                TextAlign::Center,
            );

            self.hit_map.push(row, HarborAction::LauncherSelect(i));
            ry += row_h + 2.0;
        }

        // Footer hint bar
        gpu.draw_text(
            "Enter abrir · Ctrl+Shift+Enter admin · ↑↓ navegar · Esc cerrar",
            Rect::new(panel.x + 16.0, panel.bottom() - 24.0, panel.w - 32.0, 18.0),
            9.5,
            Color::TEXT_MUTED,
            FontKind::Mono,
            TextAlign::Center,
        );
    }

    fn render_audio(
        &mut self,
        gpu: &mut GpuSurface,
        snap: &AppSnapshot,
        dock_rect: Rect,
        prog: f32,
    ) {
        let w = 390.0;
        let max_h = 340.0;
        let h = max_h * (0.86 + 0.14 * prog);
        let x = dock_rect.center_x() - w * 0.5;
        let y = dock_rect.y - 14.0 - h + (1.0 - prog) * 16.0;
        let panel = Rect::new(x, y, w, h);

        gpu.draw_glass_panel(panel, 22.0, (snap.config.glass_opacity + 0.08).min(0.95), snap.accent.rgb, 0.14);

        gpu.draw_text(
            "Mezclador WASAPI",
            Rect::new(panel.x + 18.0, panel.y + 14.0, 220.0, 22.0),
            13.5,
            Color::TEXT_PRIMARY,
            FontKind::DisplaySemiBold,
            TextAlign::Left,
        );

        // Master volume row
        let mute_r = Rect::new(panel.x + 18.0, panel.y + 46.0, 30.0, 26.0);
        gpu.fill_rounded_rect(mute_r, 8.0, Color::rgba(1.0, 1.0, 1.0, 0.08));
        gpu.draw_text(
            if snap.audio.muted { "🔇" } else { "🔊" },
            mute_r,
            13.0,
            Color::TEXT_PRIMARY,
            FontKind::Body,
            TextAlign::Center,
        );
        self.hit_map.push(mute_r, HarborAction::MasterMute);

        let master_slider = Rect::new(mute_r.right() + 12.0, panel.y + 48.0, panel.w - 118.0, 22.0);
        gpu.draw_slider(
            master_slider,
            snap.audio.volume as f32 / 100.0,
            snap.accent.rgb,
            snap.audio.muted,
        );
        self.last_master_slider = Some(master_slider);
        self.hit_map
            .push(master_slider, HarborAction::MasterVolume(master_slider));

        gpu.draw_text(
            &format!("{}%", snap.audio.volume),
            Rect::new(panel.right() - 56.0, panel.y + 46.0, 40.0, 26.0),
            11.0,
            Color::TEXT_PRIMARY,
            FontKind::Mono,
            TextAlign::Right,
        );

        // Per-app sessions
        let mut sy = panel.y + 84.0;
        gpu.draw_text(
            "APLICACIONES",
            Rect::new(panel.x + 18.0, sy, 160.0, 16.0),
            9.5,
            Color::TEXT_MUTED,
            FontKind::Mono,
            TextAlign::Left,
        );
        sy += 20.0;

        for sess in snap.audio.sessions.iter().take(4) {
            let smute_r = Rect::new(panel.x + 18.0, sy, 24.0, 22.0);
            gpu.fill_rounded_rect(smute_r, 6.0, Color::rgba(1.0, 1.0, 1.0, 0.06));
            gpu.draw_text(
                if sess.muted { "×" } else { "•" },
                smute_r,
                12.0,
                if sess.muted { Color::ROSE } else { Color::EMERALD },
                FontKind::Mono,
                TextAlign::Center,
            );
            self.hit_map.push(smute_r, HarborAction::SessionMute(sess.pid));

            gpu.draw_text(
                &sess.name,
                Rect::new(smute_r.right() + 8.0, sy, 96.0, 22.0),
                11.0,
                Color::TEXT_SECONDARY,
                FontKind::BodyMedium,
                TextAlign::Left,
            );

            let slider = Rect::new(smute_r.right() + 110.0, sy, panel.w - 196.0, 22.0);
            gpu.draw_slider(slider, sess.volume as f32 / 100.0, snap.accent.rgb, sess.muted);
            self.last_session_sliders.push((sess.pid, slider));
            self.hit_map.push(
                slider,
                HarborAction::SessionVolume {
                    pid: sess.pid,
                    rect: slider,
                },
            );

            gpu.draw_text(
                &format!("{}%", sess.volume),
                Rect::new(panel.right() - 52.0, sy, 36.0, 22.0),
                10.0,
                Color::TEXT_MUTED,
                FontKind::Mono,
                TextAlign::Right,
            );
            sy += 28.0;
        }

        // Output devices selector
        sy = (sy + 6.0).max(panel.y + 206.0);
        gpu.draw_text(
            "SALIDA DE AUDIO",
            Rect::new(panel.x + 18.0, sy, 180.0, 16.0),
            9.5,
            Color::TEXT_MUTED,
            FontKind::Mono,
            TextAlign::Left,
        );
        sy += 20.0;

        for dev in snap.audio.output_devices.iter().take(3) {
            if sy + 26.0 > panel.bottom() - 12.0 {
                break;
            }
            let dr = Rect::new(panel.x + 16.0, sy, panel.w - 32.0, 26.0);
            gpu.fill_rounded_rect(
                dr,
                8.0,
                if dev.is_default {
                    Color::from_rgb_f32(snap.accent.rgb, 0.24)
                } else {
                    Color::rgba(1.0, 1.0, 1.0, 0.05)
                },
            );
            gpu.draw_text(
                &dev.name,
                Rect::new(dr.x + 10.0, dr.y, dr.w - 20.0, dr.h),
                10.5,
                if dev.is_default {
                    Color::TEXT_PRIMARY
                } else {
                    Color::TEXT_SECONDARY
                },
                FontKind::BodyMedium,
                TextAlign::Left,
            );
            self.hit_map
                .push(dr, HarborAction::SetOutputDevice(dev.id.clone()));
            sy += 30.0;
        }
    }
}
