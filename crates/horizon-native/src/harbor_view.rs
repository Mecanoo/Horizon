use crate::state::AppSnapshot;
use horizon_core::icons;
use horizon_core::launcher::{SearchEntry, SearchEntryKind, build_search_results};
use horizon_core::windows_mgr::HideMode;
use horizon_ui::color::{Color, nested_radius};
use horizon_ui::d2d::{FontKind, GpuSurface, TextAlign};
use horizon_ui::geom::{HitMap, Point, Rect};
use horizon_ui::icons_vec::{VectorIcon, draw_vector_icon};
use horizon_ui::layout::compute_row_rects;
use horizon_ui::spring::{Spring, SpringConfig};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub const HARBOR_WIN_W: f32 = 1040.0;
pub const HARBOR_WIN_H: f32 = 520.0;

const LAUNCHER_ROW_H: f32 = 38.0;
const LAUNCHER_ROW_GAP: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarborPanel {
    None,
    Launcher,
    Audio,
}

#[derive(Debug, Clone)]
pub enum HarborAction {
    DockBg,
    PanelBg,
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
    key: String,
    label: String,
    icon_key: String,
    is_open: bool,
    is_focused: bool,
    action: HarborAction,
}

struct SlotAnim {
    scale: Spring,
    lift: Spring,
    press: Spring,
}

impl SlotAnim {
    fn new() -> Self {
        Self {
            scale: Spring::new(1.0, SpringConfig::dock_mag()),
            lift: Spring::new(0.0, SpringConfig::dock_mag()),
            press: Spring::new(1.0, SpringConfig::press()),
        }
    }

    fn is_animating(&self) -> bool {
        !self.scale.is_settled_eps(0.002)
            || !self.lift.is_settled_eps(0.05)
            || !self.press.is_settled_eps(0.002)
    }
}

pub struct HarborView {
    pub panel: HarborPanel,
    pub query: String,
    pub selected_idx: usize,
    pub search_results: Vec<SearchEntry>,
    pub hover_action: Option<HarborAction>,
    pub panel_progress: Spring,
    pub dock_y_offset: Spring,
    pub selection_y: Spring,
    pub hit_map: HitMap<HarborAction>,
    pub dragging_master: bool,
    pub dragging_pid: Option<u32>,
    last_master_slider: Option<Rect>,
    last_session_sliders: Vec<(u32, Rect)>,
    last_launcher_rows: Vec<Rect>,
    slot_anims: HashMap<String, SlotAnim>,
    pressed_key: Option<String>,
    audio_trigger_x: f32,
    // Chained tooltip state (180ms initial delay, 0ms instant slide between adjacent items)
    tooltip_target_text: Option<(String, f32, f32)>,
    tooltip_active_text: String,
    tooltip_hover_since: Option<Instant>,
    tooltip_shown: bool,
    tooltip_alpha: Spring,
    tooltip_x: Spring,
    tooltip_y: Spring,
    tooltip_w: Spring,
    pub last_dock_rect: Rect,
    pub last_panel_rect: Option<Rect>,
    pub last_dock_w: f32,
    pub last_dock_h: f32,
    last_hover_at: Option<Instant>,
    was_hidden: bool,
}

impl HarborView {
    pub fn new(preset: &str) -> Self {
        let cfg = SpringConfig::from_preset(preset);
        Self {
            panel: HarborPanel::None,
            query: String::new(),
            selected_idx: 0,
            search_results: Vec::new(),
            hover_action: None,
            panel_progress: Spring::new(0.0, SpringConfig::snappy()),
            dock_y_offset: Spring::new(0.0, cfg),
            selection_y: Spring::new(0.0, SpringConfig::snappy()),
            hit_map: HitMap::new(),
            dragging_master: false,
            dragging_pid: None,
            last_master_slider: None,
            last_session_sliders: Vec::new(),
            last_launcher_rows: Vec::new(),
            slot_anims: HashMap::new(),
            pressed_key: None,
            audio_trigger_x: HARBOR_WIN_W * 0.5,
            tooltip_target_text: None,
            tooltip_active_text: String::new(),
            tooltip_hover_since: None,
            tooltip_shown: false,
            tooltip_alpha: Spring::new(0.0, SpringConfig::snappy()),
            tooltip_x: Spring::new(HARBOR_WIN_W * 0.5, SpringConfig::snappy()),
            tooltip_y: Spring::new(HARBOR_WIN_H - 96.0, SpringConfig::snappy()),
            tooltip_w: Spring::new(72.0, SpringConfig::snappy()),
            last_dock_rect: Rect::new((HARBOR_WIN_W - 420.0) * 0.5, HARBOR_WIN_H - 70.0, 420.0, 56.0),
            last_panel_rect: None,
            last_dock_w: 420.0,
            last_dock_h: 56.0,
            last_hover_at: None,
            was_hidden: false,
        }
    }

    pub fn is_fully_hidden(&self) -> bool {
        self.dock_y_offset.target >= 88.0
            && self.dock_y_offset.value >= 86.0
            && self.panel == HarborPanel::None
            && self.panel_progress.value <= 0.01
    }

    pub fn wants_peek(&self, snap: &AppSnapshot, cursor: Option<Point>) -> bool {
        if snap.config.auto_hide_fullscreen && snap.harbor_hide_mode == HideMode::Fullscreen {
            return false;
        }
        cursor
            .map(|p| {
                p.y >= HARBOR_WIN_H - 8.0
                    && p.y <= HARBOR_WIN_H + 4.0
                    && p.x >= 0.0
                    && p.x <= HARBOR_WIN_W
            })
            .unwrap_or(false)
    }

    pub fn tooltip_pending_ready(&self) -> bool {
        self.panel == HarborPanel::None
            && !self.tooltip_shown
            && self
                .tooltip_hover_since
                .map(|t| t.elapsed() >= Duration::from_millis(180))
                .unwrap_or(false)
    }

    pub fn is_animating(&self) -> bool {
        !self.panel_progress.is_settled_eps(0.004)
            || !self.dock_y_offset.is_settled_eps(0.1)
            || !self.selection_y.is_settled_eps(0.1)
            || !self.tooltip_alpha.is_settled_eps(0.005)
            || !self.tooltip_x.is_settled_eps(0.1)
            || !self.tooltip_y.is_settled_eps(0.1)
            || !self.tooltip_w.is_settled_eps(0.1)
            || self.slot_anims.values().any(|s| s.is_animating())
    }

    /// Toggles the native Power Launcher.
    /// `instant = true` (keyboard `Win`/`Alt+Space`) snaps open at **0 ms** (Raycast principle).
    pub fn toggle_launcher(&mut self, snap: &AppSnapshot, instant: bool) -> bool {
        if self.panel == HarborPanel::Launcher {
            if instant {
                self.panel = HarborPanel::None;
                self.panel_progress.snap(0.0);
            } else {
                self.panel_progress.set_config(SpringConfig::apple_exit());
                self.panel = HarborPanel::None;
            }
            false
        } else {
            self.panel = HarborPanel::Launcher;
            self.query.clear();
            self.selected_idx = 0;
            self.selection_y.snap(0.0);
            self.refresh_search(snap);
            if instant {
                self.panel_progress.snap(1.0);
            } else {
                self.panel_progress.set_config(SpringConfig::apple_quiet());
                self.panel_progress.set_target(1.0);
            }
            true
        }
    }

    pub fn close_panel(&mut self) {
        self.panel_progress.set_config(SpringConfig::apple_exit());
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
        let dt = dt.clamp(0.001, 0.05);
        let at_bottom_edge = self.wants_peek(snap, cursor);
        let over_ui = !self.is_fully_hidden()
            && cursor
                .map(|p| {
                    self.last_dock_rect.expand(12.0).contains(p)
                        || self
                            .last_panel_rect
                            .map(|r| r.expand(6.0).contains(p))
                            .unwrap_or(false)
                })
                .unwrap_or(false);
        if at_bottom_edge
            || over_ui
            || self.panel != HarborPanel::None
            || self.dragging_master
            || self.dragging_pid.is_some()
        {
            self.last_hover_at = Some(Instant::now());
        }
        let within_grace = self
            .last_hover_at
            .map(|t| t.elapsed() < Duration::from_millis(540))
            .unwrap_or(false);

        let hide_dock = if snap.config.auto_hide_fullscreen
            && snap.harbor_hide_mode == HideMode::Fullscreen
        {
            if self.panel != HarborPanel::None {
                self.close_panel();
            }
            true
        } else if snap.config.smart_auto_hide
            && (snap.harbor_hide_mode == HideMode::Maximized || snap.harbor_overlapped)
        {
            self.panel == HarborPanel::None && !at_bottom_edge && !within_grace
        } else {
            false
        };

        if hide_dock != self.was_hidden {
            self.dock_y_offset.set_config(if hide_dock {
                SpringConfig::apple_exit()
            } else {
                SpringConfig::from_preset(&snap.config.spring_preset)
            });
            self.was_hidden = hide_dock;
        }

        if self.panel == HarborPanel::None {
            self.panel_progress.set_config(SpringConfig::apple_exit());
            self.panel_progress.set_target(0.0);
        } else if self.panel_progress.target < 0.99 {
            self.panel_progress.set_config(SpringConfig::apple_quiet());
            self.panel_progress.set_target(1.0);
        }
        self.dock_y_offset.set_target(if hide_dock { 96.0 } else { 0.0 });
        self.panel_progress.step(dt);
        self.dock_y_offset.step(dt);

        // Gliding Launcher selection highlight
        self.selection_y
            .set_target(self.selected_idx as f32 * (LAUNCHER_ROW_H + LAUNCHER_ROW_GAP));
        self.selection_y.step(dt);

        // Step per-icon magnetic springs
        for anim in self.slot_anims.values_mut() {
            anim.scale.step(dt);
            anim.lift.step(dt);
            anim.press.step(dt);
        }

        // Chained tooltip state machine (180 ms first open, 0 ms instant switch between items)
        let now = Instant::now();
        if self.panel != HarborPanel::None {
            self.tooltip_target_text = None;
            self.tooltip_hover_since = None;
            self.tooltip_shown = false;
        }
        match &self.tooltip_target_text {
            Some((text, cx, by)) => {
                let desired_w = (text.chars().count() as f32 * 6.6 + 20.0).clamp(52.0, 220.0);
                if self.tooltip_shown {
                    // Already open -> instant text switch, smooth horizontal slide
                    self.tooltip_active_text = text.clone();
                    self.tooltip_x.set_target(*cx);
                    self.tooltip_y.set_target(*by);
                    self.tooltip_w.set_target(desired_w);
                    self.tooltip_alpha.set_target(1.0);
                } else {
                    let started = *self.tooltip_hover_since.get_or_insert(now);
                    if now.duration_since(started) >= Duration::from_millis(180) {
                        self.tooltip_shown = true;
                        self.tooltip_active_text = text.clone();
                        self.tooltip_x.snap(*cx);
                        self.tooltip_y.snap(*by);
                        self.tooltip_w.snap(desired_w);
                        self.tooltip_alpha.set_target(1.0);
                    }
                }
            }
            None => {
                self.tooltip_hover_since = None;
                self.tooltip_shown = false;
                self.tooltip_alpha.set_target(0.0);
            }
        }
        self.tooltip_alpha.step(dt);
        self.tooltip_x.step(dt);
        self.tooltip_y.step(dt);
        self.tooltip_w.step(dt);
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
        if self.panel == HarborPanel::Launcher {
            for (idx, r) in self.last_launcher_rows.iter().enumerate() {
                if r.contains(p) {
                    self.selected_idx = idx;
                    break;
                }
            }
        }
        self.hover_action = self.hit_map.hit_test(p).cloned();
        None
    }

    pub fn handle_up(&mut self) {
        self.dragging_master = false;
        self.dragging_pid = None;
        self.pressed_key = None;
    }

    pub fn handle_leave(&mut self) {
        self.hover_action = None;
        self.pressed_key = None;
        self.tooltip_target_text = None;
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
            Some(HarborAction::DockWindow(hwnd)) => {
                self.pressed_key = Some(format!("win:{}", hwnd));
            }
            Some(HarborAction::DockLaunch { path }) => {
                self.pressed_key = Some(format!("pin:{}", path));
            }
            Some(HarborAction::ToggleLauncher) => {
                self.pressed_key = Some("util:launcher".to_string());
            }
            Some(HarborAction::ToggleAudio) => {
                self.pressed_key = Some("util:audio".to_string());
            }
            Some(HarborAction::ShowDesktop) => {
                self.pressed_key = Some("util:desktop".to_string());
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

        for p in snap.pinned.iter() {
            if let Some(w) = snap.windows.iter().find(|w| w.app_id == p.id) {
                open_by_id.insert(w.app_id.clone());
                slots.push(DockSlot {
                    key: format!("win:{}", w.hwnd),
                    label: w.app_name.clone(),
                    icon_key: w.icon_key.clone(),
                    is_open: true,
                    is_focused: w.is_focused,
                    action: HarborAction::DockWindow(w.hwnd),
                });
            } else {
                slots.push(DockSlot {
                    key: format!("pin:{}", p.launch_path),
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
        for w in snap.windows.iter() {
            if !open_by_id.contains(&w.app_id) && seen_extra.insert(w.app_id.clone()) {
                slots.push(DockSlot {
                    key: format!("win:{}", w.hwnd),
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

    fn volume_icon(muted: bool, vol: u32) -> VectorIcon {
        if muted || vol == 0 {
            VectorIcon::VolumeMute
        } else if vol < 45 {
            VectorIcon::VolumeLow
        } else {
            VectorIcon::VolumeHigh
        }
    }

    pub fn render(&mut self, gpu: &mut GpuSurface, snap: &AppSnapshot, cursor: Option<Point>) {
        self.hit_map.clear();
        self.last_master_slider = None;
        self.last_session_sliders.clear();
        self.last_launcher_rows.clear();
        self.last_panel_rect = None;
        self.tooltip_target_text = None;

        let (win_w, win_h) = gpu.logical_size();
        let accent = snap.accent.rgb;
        let slots = self.build_dock_slots(snap);
        let slot_count = slots.len();

        let base_item = 42.0;
        let util_count = 3;
        let gap = 6.0;
        let pad_x = 8.0;
        let dock_h = 56.0;
        let dock_r = 19.0;
        let item_r = nested_radius(dock_r, (dock_h - base_item) * 0.5);
        let sep_w = if slot_count > 0 { 16.0 } else { 0.0 };
        let status_w = 72.0;

        let left_area_w = util_count as f32 * base_item + (util_count - 1) as f32 * gap;
        let max_dock_w = win_w - 24.0;
        let fixed_w = pad_x * 2.0 + left_area_w + sep_w + status_w;
        let avail_slots_w = (max_dock_w - fixed_w).max(40.0);
        let slot_item = if slot_count > 0 {
            ((avail_slots_w - (slot_count.saturating_sub(1) as f32 * gap)) / slot_count as f32)
                .clamp(28.0, base_item)
        } else {
            base_item
        };
        let slots_total_w = if slot_count > 0 {
            slot_count as f32 * slot_item + slot_count.saturating_sub(1) as f32 * gap
        } else {
            0.0
        };

        let dock_w = (fixed_w + slots_total_w).min(max_dock_w);
        let dock_x = (win_w - dock_w) * 0.5;
        let dock_y = win_h - dock_h - 14.0 + self.dock_y_offset.value;
        let dock_rect = Rect::new(dock_x, dock_y, dock_w, dock_h);
        self.last_dock_rect = dock_rect;
        self.last_dock_w = dock_w;
        self.last_dock_h = dock_h;

        // Compute Audio trigger X beforehand so Audio popover stays origin-aware
        let left_rects = compute_row_rects(
            Rect::new(dock_rect.x + pad_x, dock_rect.y, left_area_w, dock_rect.h),
            &[base_item, base_item, base_item],
            base_item,
            gap,
        );
        if left_rects.len() >= 2 {
            self.audio_trigger_x = left_rects[1].center_x();
        }

        // Render morphed panel (Launcher centered / Audio origin-aware) above dock
        let prog = self.panel_progress.value.clamp(0.0, 1.0);
        if prog > 0.02 && self.panel != HarborPanel::None {
            match self.panel {
                HarborPanel::Launcher => self.render_launcher(gpu, snap, dock_rect, prog),
                HarborPanel::Audio => self.render_audio(gpu, snap, dock_rect, prog, cursor),
                HarborPanel::None => {}
            }
        }

        if dock_y >= win_h {
            return;
        }

        // Quiet Apple HIG + MUJI frosted glass dock bar
        gpu.draw_glass_panel(dock_rect, dock_r, snap.config.glass_opacity, accent, 0.0);
        // Solid dock background hitbox so gaps between icons never fall through to WS_EX_TRANSPARENT
        self.hit_map.push(dock_rect, HarborAction::DockBg);

        let utils = [
            (
                "util:launcher",
                VectorIcon::LauncherGrid,
                "Launcher",
                HarborAction::ToggleLauncher,
                self.panel == HarborPanel::Launcher,
            ),
            (
                "util:audio",
                Self::volume_icon(snap.audio.muted, snap.audio.volume),
                "Audio",
                HarborAction::ToggleAudio,
                self.panel == HarborPanel::Audio,
            ),
            (
                "util:desktop",
                VectorIcon::Desktop,
                "Escritorio",
                HarborAction::ShowDesktop,
                false,
            ),
        ];

        for (i, rect) in left_rects.iter().enumerate() {
            let (key, icon, label, action, active) = &utils[i];
            let anim = self
                .slot_anims
                .entry((*key).to_string())
                .or_insert_with(SlotAnim::new);
            let is_pressed = self.pressed_key.as_deref() == Some(*key);
            anim.press.set_target(if is_pressed { 0.965 } else { 1.0 });

            let hovered = cursor.map(|c| rect.contains(c)).unwrap_or(false);
            let sc = anim.press.value;
            let draw_r = Rect::new(
                rect.center_x() - rect.w * 0.5 * sc,
                rect.center_y() - rect.h * 0.5 * sc,
                rect.w * sc,
                rect.h * sc,
            );
            let bg = if *active {
                Color::rgba(1.0, 1.0, 1.0, 0.14)
            } else if hovered {
                Color::rgba(1.0, 1.0, 1.0, 0.08)
            } else {
                Color::TRANSPARENT
            };
            if bg.a > 0.0 {
                gpu.fill_rounded_rect(draw_r, item_r, bg);
            }
            draw_vector_icon(
                gpu,
                *icon,
                draw_r.inset(11.0),
                if *active || hovered {
                    Color::TEXT_PRIMARY
                } else {
                    Color::TEXT_SECONDARY
                },
            );
            if hovered {
                self.tooltip_target_text =
                    Some(((*label).to_string(), rect.center_x(), dock_rect.y - 10.0));
            }
            self.hit_map.push(*rect, action.clone());
        }

        // Single hairline divider
        let mut cursor_x = dock_rect.x + pad_x + left_area_w + 8.0;
        if slot_count > 0 {
            gpu.draw_hairline_v(cursor_x, dock_rect.y + 14.0, dock_rect.bottom() - 14.0);
            cursor_x += 8.0;
        }

        // App icon slots with spring-interpolated magnetic magnification
        let slot_widths: Vec<f32> = vec![slot_item; slot_count];
        let slot_rects = compute_row_rects(
            Rect::new(cursor_x, dock_rect.y, slots_total_w, dock_rect.h),
            &slot_widths,
            slot_item,
            gap,
        );

        let mag_zone = Rect::new(
            dock_rect.x - 10.0,
            dock_rect.y - 16.0,
            dock_rect.w + 20.0,
            dock_rect.h + 22.0,
        );
        let mag_active = !self.is_fully_hidden()
            && cursor.map(|c| mag_zone.contains(c)).unwrap_or(false);

        for (i, slot) in slots.iter().enumerate() {
            let base = slot_rects[i];
            let mag = if mag_active && let Some(c) = cursor {
                let dist = (c.x - base.center_x()).abs();
                (1.0 - dist / 104.0).max(0.0)
            } else {
                0.0
            };
            let is_pressed = self.pressed_key.as_deref() == Some(slot.key.as_str());
            let anim = self
                .slot_anims
                .entry(slot.key.clone())
                .or_insert_with(SlotAnim::new);
            anim.scale.set_target(1.0 + mag * 0.22);
            anim.lift.set_target(mag * 7.0);
            anim.press.set_target(if is_pressed { 0.94 } else { 1.0 });

            let sc = anim.scale.value * anim.press.value;
            let lift = anim.lift.value;
            let sz = slot_item * sc;
            let draw_r = Rect::new(
                base.center_x() - sz * 0.5,
                base.center_y() - sz * 0.5 - lift,
                sz,
                sz,
            );
            // Hit rect covers both base slot and lifted magnified envelope
            let hit_top = draw_r.y.min(base.y);
            let hit_r = Rect::new(base.x - 2.0, hit_top, base.w + 4.0, base.bottom() - hit_top);

            let hovered = cursor.map(|c| hit_r.contains(c)).unwrap_or(false);
            if hovered {
                self.tooltip_target_text =
                    Some((slot.label.clone(), base.center_x(), dock_rect.y - 10.0 - lift));
            }

            if slot.is_focused {
                gpu.fill_rounded_rect(draw_r, item_r, Color::rgba(1.0, 1.0, 1.0, 0.09));
            } else if hovered {
                gpu.fill_rounded_rect(draw_r, item_r, Color::rgba(1.0, 1.0, 1.0, 0.055));
            }

            if let Some(bmp) = icons::get_cached_icon(&slot.icon_key) {
                gpu.draw_bgra_bitmap(&slot.icon_key, &bmp, draw_r.inset(5.0), 1.0);
            } else {
                let initial = slot
                    .label
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "A".to_string());
                gpu.fill_rounded_rect(draw_r.inset(5.0), 10.0, Color::rgba(1.0, 1.0, 1.0, 0.11));
                gpu.draw_text(
                    &initial,
                    draw_r,
                    14.5 * sc * (slot_item / base_item),
                    Color::TEXT_PRIMARY,
                    FontKind::DisplaySemiBold,
                    TextAlign::Center,
                );
            }

            if slot.is_open {
                let dot_w = if slot.is_focused { 12.0 } else { 4.0 };
                gpu.fill_rounded_rect(
                    Rect::new(base.center_x() - dot_w * 0.5, dock_rect.bottom() - 6.0, dot_w, 2.5),
                    1.25,
                    if slot.is_focused {
                        Color::TEXT_PRIMARY
                    } else {
                        Color::TEXT_MUTED
                    },
                );
            }

            self.hit_map.push(hit_r, slot.action.clone());
        }

        // Prune stale slot animation entries to keep memory bounded
        if self.slot_anims.len() > 48 {
            let active_keys: HashSet<&str> = slots.iter().map(|s| s.key.as_str()).collect();
            self.slot_anims
                .retain(|k, _| k.starts_with("util:") || active_keys.contains(k.as_str()));
        }

        // Minimalist right-side status readout (volume + optical battery)
        let status_x = dock_rect.right() - status_w;
        gpu.draw_hairline_v(status_x, dock_rect.y + 14.0, dock_rect.bottom() - 14.0);
        let chip_r = Rect::new(status_x + 4.0, dock_rect.y + 8.0, status_w - 10.0, dock_h - 16.0);
        if cursor.map(|c| chip_r.contains(c)).unwrap_or(false) {
            gpu.fill_rounded_rect(chip_r, 10.0, Color::rgba(1.0, 1.0, 1.0, 0.08));
        }
        gpu.draw_text(
            &format!("{}%", snap.audio.volume),
            Rect::new(chip_r.x, chip_r.y + 3.0, chip_r.w, 16.0),
            10.5,
            if snap.audio.muted {
                Color::DANGER
            } else {
                Color::TEXT_PRIMARY
            },
            FontKind::Mono,
            TextAlign::Center,
        );
        if snap.power.has_battery {
            draw_vector_icon(
                gpu,
                VectorIcon::Battery {
                    percent: snap.power.percent,
                    charging: snap.power.charging,
                },
                Rect::new(chip_r.center_x() - 18.0, chip_r.y + 20.0, 14.0, 14.0),
                Color::TEXT_MUTED,
            );
            gpu.draw_text(
                &format!("{}%", snap.power.percent),
                Rect::new(chip_r.center_x() - 2.0, chip_r.y + 19.0, 28.0, 15.0),
                9.5,
                Color::TEXT_MUTED,
                FontKind::Mono,
                TextAlign::Left,
            );
        } else {
            gpu.draw_text(
                "AC",
                Rect::new(chip_r.x, chip_r.y + 19.0, chip_r.w, 15.0),
                9.5,
                Color::TEXT_MUTED,
                FontKind::Mono,
                TextAlign::Center,
            );
        }
        self.hit_map.push(chip_r, HarborAction::ToggleAudio);

        // Chained sliding tooltip pill
        let ta = self.tooltip_alpha.value.clamp(0.0, 1.0);
        if ta > 0.02 && !self.tooltip_active_text.is_empty() && self.panel == HarborPanel::None {
            let tw = self.tooltip_w.value;
            let cx = self.tooltip_x.value;
            let by = self.tooltip_y.value + (1.0 - ta) * 4.0;
            let tr = Rect::new(cx - tw * 0.5, by - 24.0, tw, 24.0);
            gpu.fill_rounded_rect(tr, 8.0, Color::GLASS_ELEVATED.with_alpha(0.95 * ta));
            gpu.stroke_rounded_rect(tr, 8.0, Color::GLASS_RIM.with_alpha(ta), 1.0);
            gpu.draw_text(
                &self.tooltip_active_text,
                tr,
                11.0,
                Color::TEXT_PRIMARY.with_alpha(ta),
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
        let sc = 0.96 + 0.04 * prog;
        let w = 540.0 * sc;
        let h = 408.0 * sc;
        let x = dock_rect.center_x() - w * 0.5;
        let y = dock_rect.y - 12.0 - h + (1.0 - prog) * 10.0;
        let panel = Rect::new(x, y, w, h);
        self.last_panel_rect = Some(panel);
        let pad = 12.0;
        let radius = 20.0;
        let row_r = nested_radius(radius, pad);

        gpu.draw_glass_panel(
            panel,
            radius,
            (snap.config.glass_opacity + 0.06).min(0.94),
            snap.accent.rgb,
            0.0,
        );
        self.hit_map.push(panel, HarborAction::PanelBg);
        gpu.push_clip(panel.inset(1.0));

        // Clean borderless search row with vector magnifier + hairline divider
        let search_r = Rect::new(panel.x + pad + 4.0, panel.y + 8.0, panel.w - (pad + 4.0) * 2.0, 42.0);
        draw_vector_icon(
            gpu,
            VectorIcon::Search,
            Rect::new(search_r.x + 2.0, search_r.center_y() - 9.0, 18.0, 18.0),
            Color::TEXT_MUTED.with_alpha(prog),
        );

        let display_q = if self.query.is_empty() {
            "Buscar aplicaciones, cálculos o URLs…".to_string()
        } else {
            format!("{}│", self.query)
        };
        gpu.draw_text(
            &display_q,
            Rect::new(search_r.x + 30.0, search_r.y, search_r.w - 34.0, search_r.h),
            14.5,
            if self.query.is_empty() {
                Color::TEXT_MUTED.with_alpha(prog)
            } else {
                Color::TEXT_PRIMARY.with_alpha(prog)
            },
            FontKind::Body,
            TextAlign::Left,
        );

        let div_y = search_r.bottom() + 4.0;
        gpu.draw_hairline_h(panel.x + pad, panel.right() - pad, div_y);

        // Gliding selection row highlight behind active result
        let list_top = div_y + 8.0;
        if !self.search_results.is_empty() {
            let sel_rect = Rect::new(
                panel.x + pad,
                list_top + self.selection_y.value,
                panel.w - pad * 2.0,
                LAUNCHER_ROW_H,
            );
            if sel_rect.bottom() <= panel.bottom() - 26.0 {
                gpu.fill_rounded_rect(sel_rect, row_r, Color::rgba(1.0, 1.0, 1.0, 0.10 * prog));
            }
        }

        let mut ry = list_top;
        for (i, entry) in self.search_results.iter().enumerate() {
            if ry + LAUNCHER_ROW_H > panel.bottom() - 26.0 {
                break;
            }
            let row = Rect::new(panel.x + pad, ry, panel.w - pad * 2.0, LAUNCHER_ROW_H);
            self.last_launcher_rows.push(row);

            let icon_r = Rect::new(row.x + 10.0, row.center_y() - 11.0, 22.0, 22.0);
            match &entry.kind {
                SearchEntryKind::App { icon_key, .. } => {
                    if let Some(bmp) = icons::get_cached_icon(icon_key) {
                        gpu.draw_bgra_bitmap(icon_key, &bmp, icon_r, prog);
                    } else {
                        gpu.fill_rounded_rect(icon_r, 6.0, Color::rgba(1.0, 1.0, 1.0, 0.10 * prog));
                    }
                }
                SearchEntryKind::Calc { .. } => {
                    gpu.fill_rounded_rect(
                        icon_r,
                        6.0,
                        Color::from_rgb_f32(snap.accent.rgb, 0.25 * prog),
                    );
                    gpu.draw_text(
                        "=",
                        icon_r,
                        13.0,
                        Color::TEXT_PRIMARY.with_alpha(prog),
                        FontKind::Mono,
                        TextAlign::Center,
                    );
                }
                _ => {
                    gpu.fill_rounded_rect(icon_r, 6.0, Color::rgba(1.0, 1.0, 1.0, 0.08 * prog));
                    gpu.draw_text(
                        &entry.badge[..1],
                        icon_r,
                        10.5,
                        Color::TEXT_SECONDARY.with_alpha(prog),
                        FontKind::Mono,
                        TextAlign::Center,
                    );
                }
            }

            gpu.draw_text(
                &entry.title,
                Rect::new(row.x + 42.0, row.y + 2.0, row.w - 130.0, 19.0),
                12.5,
                Color::TEXT_PRIMARY.with_alpha(prog),
                FontKind::BodyMedium,
                TextAlign::Left,
            );
            gpu.draw_text(
                &entry.subtitle,
                Rect::new(row.x + 42.0, row.y + 20.0, row.w - 130.0, 15.0),
                10.5,
                Color::TEXT_MUTED.with_alpha(prog),
                FontKind::Body,
                TextAlign::Left,
            );

            // Quiet right-aligned metadata text (no noisy boxed badge)
            let kind_label = match entry.badge {
                "ABIERTA" => "Abierta",
                "CALC" => "Cálculo",
                "WEB" => "Web",
                "SYS" => "Sistema",
                _ => "App",
            };
            gpu.draw_text(
                kind_label,
                Rect::new(row.right() - 80.0, row.y, 68.0, row.h),
                10.5,
                if i == self.selected_idx {
                    Color::TEXT_SECONDARY.with_alpha(prog)
                } else {
                    Color::TEXT_MUTED.with_alpha(prog)
                },
                FontKind::Body,
                TextAlign::Right,
            );

            self.hit_map.push(row, HarborAction::LauncherSelect(i));
            ry += LAUNCHER_ROW_H + LAUNCHER_ROW_GAP;
        }

        // Subtle footer rule + shortcuts hint
        gpu.draw_hairline_h(panel.x + pad, panel.right() - pad, panel.bottom() - 26.0);
        gpu.draw_text(
            "Enter abrir · Ctrl+Shift+Enter admin · Esc cerrar",
            Rect::new(panel.x + pad, panel.bottom() - 23.0, panel.w - pad * 2.0, 18.0),
            9.5,
            Color::TEXT_MUTED.with_alpha(prog),
            FontKind::Mono,
            TextAlign::Center,
        );
        gpu.pop_clip();
    }

    fn render_audio(
        &mut self,
        gpu: &mut GpuSurface,
        snap: &AppSnapshot,
        dock_rect: Rect,
        prog: f32,
        cursor: Option<Point>,
    ) {
        let (win_w, _) = gpu.logical_size();
        let sc = 0.96 + 0.04 * prog;
        let w = 340.0 * sc;
        let h = 324.0 * sc;
        // Origin-aware: anchored above the Dock Audio button, clamped within window margins
        let desired_x = self.audio_trigger_x - w * 0.5;
        let x = desired_x.clamp(12.0, win_w - w - 12.0);
        let y = dock_rect.y - 12.0 - h + (1.0 - prog) * 10.0;
        let panel = Rect::new(x, y, w, h);
        self.last_panel_rect = Some(panel);
        let pad = 16.0;
        let radius = 18.0;

        gpu.draw_glass_panel(
            panel,
            radius,
            (snap.config.glass_opacity + 0.06).min(0.94),
            snap.accent.rgb,
            0.0,
        );
        self.hit_map.push(panel, HarborAction::PanelBg);
        gpu.push_clip(panel.inset(1.0));

        // Master volume row (clean editorial, zero card wrapper)
        gpu.draw_text(
            "Sonido",
            Rect::new(panel.x + pad, panel.y + 12.0, 160.0, 20.0),
            13.0,
            Color::TEXT_PRIMARY.with_alpha(prog),
            FontKind::DisplaySemiBold,
            TextAlign::Left,
        );
        gpu.draw_text(
            &format!("{}%", snap.audio.volume),
            Rect::new(panel.right() - pad - 48.0, panel.y + 12.0, 48.0, 20.0),
            11.5,
            Color::TEXT_SECONDARY.with_alpha(prog),
            FontKind::Mono,
            TextAlign::Right,
        );

        let mute_r = Rect::new(panel.x + pad, panel.y + 42.0, 28.0, 24.0);
        draw_vector_icon(
            gpu,
            Self::volume_icon(snap.audio.muted, snap.audio.volume),
            mute_r.inset(3.0),
            if snap.audio.muted {
                Color::DANGER.with_alpha(prog)
            } else {
                Color::TEXT_PRIMARY.with_alpha(prog)
            },
        );
        self.hit_map.push(mute_r, HarborAction::MasterMute);

        let master_slider = Rect::new(mute_r.right() + 10.0, panel.y + 43.0, panel.w - pad * 2.0 - 40.0, 22.0);
        let master_active =
            self.dragging_master || cursor.map(|c| master_slider.contains(c)).unwrap_or(false);
        gpu.draw_slider(
            master_slider,
            snap.audio.volume as f32 / 100.0,
            snap.accent.rgb,
            snap.audio.muted,
            master_active,
        );
        self.last_master_slider = Some(master_slider);
        self.hit_map
            .push(master_slider, HarborAction::MasterVolume(master_slider));

        let mut sy = panel.y + 78.0;
        gpu.draw_hairline_h(panel.x + pad, panel.right() - pad, sy);
        sy += 12.0;

        // Per-app WASAPI sessions
        gpu.draw_text(
            "Aplicaciones",
            Rect::new(panel.x + pad, sy, 160.0, 16.0),
            10.5,
            Color::TEXT_MUTED.with_alpha(prog),
            FontKind::BodyMedium,
            TextAlign::Left,
        );
        sy += 20.0;

        if snap.audio.sessions.is_empty() {
            gpu.draw_text(
                "Sin audio activo",
                Rect::new(panel.x + pad, sy, panel.w - pad * 2.0, 22.0),
                11.0,
                Color::TEXT_MUTED.with_alpha(prog),
                FontKind::Body,
                TextAlign::Left,
            );
            sy += 28.0;
        } else {
            for sess in snap.audio.sessions.iter().take(4) {
                let smute_r = Rect::new(panel.x + pad, sy, 22.0, 22.0);
                draw_vector_icon(
                    gpu,
                    Self::volume_icon(sess.muted, sess.volume),
                    smute_r.inset(3.0),
                    if sess.muted {
                        Color::DANGER.with_alpha(prog)
                    } else {
                        Color::TEXT_SECONDARY.with_alpha(prog)
                    },
                );
                self.hit_map.push(smute_r, HarborAction::SessionMute(sess.pid));

                gpu.draw_text(
                    &sess.name,
                    Rect::new(smute_r.right() + 6.0, sy, 86.0, 22.0),
                    11.0,
                    Color::TEXT_PRIMARY.with_alpha(0.88 * prog),
                    FontKind::Body,
                    TextAlign::Left,
                );

                let slider = Rect::new(smute_r.right() + 98.0, sy, panel.w - pad * 2.0 - 156.0, 22.0);
                let s_active = self.dragging_pid == Some(sess.pid)
                    || cursor.map(|c| slider.contains(c)).unwrap_or(false);
                gpu.draw_slider(slider, sess.volume as f32 / 100.0, snap.accent.rgb, sess.muted, s_active);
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
                    Rect::new(panel.right() - pad - 34.0, sy, 34.0, 22.0),
                    10.0,
                    Color::TEXT_MUTED.with_alpha(prog),
                    FontKind::Mono,
                    TextAlign::Right,
                );
                sy += 27.0;
            }
        }

        // Output device list separated by hairline (check mark on active device)
        let dev_div = (sy + 6.0).max(panel.y + 196.0);
        gpu.draw_hairline_h(panel.x + pad, panel.right() - pad, dev_div);
        let mut dy = dev_div + 10.0;
        gpu.draw_text(
            "Salida",
            Rect::new(panel.x + pad, dy, 120.0, 16.0),
            10.5,
            Color::TEXT_MUTED.with_alpha(prog),
            FontKind::BodyMedium,
            TextAlign::Left,
        );
        dy += 18.0;

        for dev in snap.audio.output_devices.iter().take(3) {
            if dy + 24.0 > panel.bottom() - 8.0 {
                break;
            }
            let dr = Rect::new(panel.x + 8.0, dy, panel.w - 16.0, 26.0);
            let hovered = cursor.map(|c| dr.contains(c)).unwrap_or(false);
            if hovered {
                gpu.fill_rounded_rect(dr, 8.0, Color::rgba(1.0, 1.0, 1.0, 0.07 * prog));
            }
            if dev.is_default {
                draw_vector_icon(
                    gpu,
                    VectorIcon::Check,
                    Rect::new(dr.x + 8.0, dr.center_y() - 7.0, 14.0, 14.0),
                    Color::from_rgb_f32(snap.accent.rgb, prog),
                );
            }
            gpu.draw_text(
                &dev.name,
                Rect::new(dr.x + 28.0, dr.y, dr.w - 36.0, dr.h),
                11.0,
                if dev.is_default {
                    Color::TEXT_PRIMARY.with_alpha(prog)
                } else {
                    Color::TEXT_SECONDARY.with_alpha(prog)
                },
                FontKind::Body,
                TextAlign::Left,
            );
            self.hit_map
                .push(dr, HarborAction::SetOutputDevice(dev.id.clone()));
            dy += 28.0;
        }
        gpu.pop_clip();
    }
}
