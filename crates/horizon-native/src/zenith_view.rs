use crate::state::AppSnapshot;
use chrono::{Datelike, Local, Timelike};
use horizon_core::system_stats::weather_description_es;
use horizon_core::windows_mgr::HideMode;
use horizon_ui::color::{Color, nested_radius};
use horizon_ui::d2d::{FontKind, GpuSurface, TextAlign};
use horizon_ui::geom::{HitMap, Point, Rect};
use horizon_ui::icons_vec::{VectorIcon, draw_vector_icon};
use horizon_ui::spring::{Spring, SpringConfig};
use std::time::{Duration, Instant};

pub const ZENITH_WIN_W: f32 = 520.0;
pub const ZENITH_WIN_H: f32 = 280.0;

const TAB_CLOCK_W: f32 = 66.0;
const TAB_MUSIC_W: f32 = 70.0;
const TAB_GAP: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenithTab {
    ClockSystem,
    Music,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenithAction {
    PanelBg,
    ToggleExpand,
    SelectTab(ZenithTab),
    MediaPrev,
    MediaPlayPause,
    MediaNext,
}

pub struct ZenithView {
    pub expanded: bool,
    pub tab: ZenithTab,
    pub hover: Option<ZenithAction>,
    pub pressed: Option<ZenithAction>,
    pub width: Spring,
    pub height: Spring,
    pub y_offset: Spring,
    pub content_alpha: Spring,
    pub tab_offset_x: Spring,
    pub tab_pill_w: Spring,
    pub cpu_anim: Spring,
    pub ram_anim: Spring,
    pub hover_breath: Spring,
    pub press_scale: Spring,
    pub hit_map: HitMap<ZenithAction>,
    pub eq_phase: f32,
    pub last_pill_rect: Rect,
    last_hover_at: Option<Instant>,
    was_hidden: bool,
}

impl ZenithView {
    pub fn new(preset: &str) -> Self {
        let cfg = SpringConfig::from_preset(preset);
        Self {
            expanded: false,
            tab: ZenithTab::ClockSystem,
            hover: None,
            pressed: None,
            width: Spring::new(240.0, cfg),
            height: Spring::new(36.0, cfg),
            y_offset: Spring::new(8.0, cfg),
            content_alpha: Spring::new(0.0, SpringConfig::snappy()),
            tab_offset_x: Spring::new(0.0, SpringConfig::snappy()),
            tab_pill_w: Spring::new(TAB_CLOCK_W, SpringConfig::snappy()),
            cpu_anim: Spring::new(0.0, SpringConfig::apple_quiet()),
            ram_anim: Spring::new(0.0, SpringConfig::apple_quiet()),
            hover_breath: Spring::new(0.0, SpringConfig::snappy()),
            press_scale: Spring::new(1.0, SpringConfig::press()),
            hit_map: HitMap::new(),
            eq_phase: 0.0,
            last_pill_rect: Rect::new((ZENITH_WIN_W - 240.0) * 0.5, 8.0, 240.0, 36.0),
            last_hover_at: None,
            was_hidden: false,
        }
    }

    pub fn is_fully_hidden(&self) -> bool {
        self.y_offset.target < 0.0 && (self.y_offset.value + self.height.value) <= 0.5
    }

    pub fn wants_peek(&self, snap: &AppSnapshot, cursor: Option<Point>) -> bool {
        if snap.config.auto_hide_fullscreen && snap.zenith_hide_mode == HideMode::Fullscreen {
            return false;
        }
        cursor
            .map(|p| {
                p.y >= -2.0
                    && p.y <= 10.0
                    && p.x >= ZENITH_WIN_W * 0.20
                    && p.x <= ZENITH_WIN_W * 0.80
            })
            .unwrap_or(false)
    }

    pub fn is_animating(&self, snap: &AppSnapshot) -> bool {
        !self.width.is_settled_eps(0.1)
            || !self.height.is_settled_eps(0.1)
            || !self.y_offset.is_settled_eps(0.1)
            || !self.content_alpha.is_settled_eps(0.005)
            || !self.tab_offset_x.is_settled_eps(0.1)
            || !self.tab_pill_w.is_settled_eps(0.1)
            || !self.cpu_anim.is_settled_eps(0.05)
            || !self.ram_anim.is_settled_eps(0.05)
            || !self.hover_breath.is_settled_eps(0.05)
            || !self.press_scale.is_settled_eps(0.002)
            || (snap.media.is_playing && !self.is_fully_hidden())
    }

    pub fn tick(&mut self, dt: f32, snap: &AppSnapshot, cursor: Option<Point>) {
        let dt = dt.clamp(0.001, 0.05);
        let at_top_edge = self.wants_peek(snap, cursor);
        let over_pill = !self.is_fully_hidden()
            && cursor
                .map(|p| self.last_pill_rect.expand(6.0).contains(p))
                .unwrap_or(false);
        if at_top_edge || over_pill || self.expanded {
            self.last_hover_at = Some(Instant::now());
        }
        let within_grace = self
            .last_hover_at
            .map(|t| t.elapsed() < Duration::from_millis(480))
            .unwrap_or(false);

        let hidden = if snap.config.auto_hide_fullscreen
            && snap.zenith_hide_mode == HideMode::Fullscreen
        {
            self.expanded = false;
            true
        } else if snap.config.smart_auto_hide && snap.zenith_hide_mode == HideMode::Maximized {
            !self.expanded && !at_top_edge && !within_grace
        } else {
            false
        };

        if hidden != self.was_hidden {
            self.y_offset.set_config(if hidden {
                SpringConfig::apple_exit()
            } else {
                SpringConfig::from_preset(&snap.config.spring_preset)
            });
            self.was_hidden = hidden;
        }

        // Asymmetric enter/exit spring tuning: deliberate expand, snappier collapse
        let morph_cfg = if self.expanded {
            SpringConfig::from_preset(&snap.config.spring_preset)
        } else {
            SpringConfig::apple_exit()
        };
        self.width.set_config(morph_cfg);
        self.height.set_config(morph_cfg);

        let pill_hovered = !self.expanded && self.hover == Some(ZenithAction::ToggleExpand);
        self.hover_breath.set_target(if pill_hovered { 8.0 } else { 0.0 });
        self.hover_breath.step(dt);

        let target_w = if self.expanded {
            436.0
        } else if snap.media.has_session {
            326.0 + self.hover_breath.value
        } else {
            232.0 + self.hover_breath.value
        };
        let target_h = if self.expanded { 214.0 } else { 36.0 };
        let target_y = if hidden { -58.0 } else { 8.0 };

        self.width.set_target(target_w);
        self.height.set_target(target_h);
        self.y_offset.set_target(target_y);

        self.width.step(dt);
        self.height.step(dt);
        self.y_offset.step(dt);

        // Fade expanded content cleanly once vessel is tall enough (no squished text)
        let alpha_target = if self.expanded && self.height.value > 110.0 {
            1.0
        } else {
            0.0
        };
        self.content_alpha.set_target(alpha_target);
        self.content_alpha.step(dt);

        // Gliding tab indicator spring
        let (tx, tw) = match self.tab {
            ZenithTab::ClockSystem => (0.0, TAB_CLOCK_W),
            ZenithTab::Music => (TAB_CLOCK_W + TAB_GAP, TAB_MUSIC_W),
        };
        self.tab_offset_x.set_target(tx);
        self.tab_pill_w.set_target(tw);
        self.tab_offset_x.step(dt);
        self.tab_pill_w.step(dt);

        // Smooth CPU / RAM bars
        self.cpu_anim.set_target(snap.stats.cpu_percent as f32);
        self.ram_anim.set_target(snap.stats.ram_percent as f32);
        self.cpu_anim.step(dt);
        self.ram_anim.step(dt);

        // Tactile press dip
        self.press_scale
            .set_target(if self.pressed.is_some() { 0.965 } else { 1.0 });
        self.press_scale.step(dt);

        if snap.media.is_playing {
            self.eq_phase += dt * 6.2;
        }
    }

    pub fn handle_move(&mut self, p: Point) {
        self.hover = self.hit_map.hit_test(p).copied();
    }

    pub fn handle_leave(&mut self) {
        self.hover = None;
        self.pressed = None;
    }

    pub fn handle_up(&mut self) {
        self.pressed = None;
    }

    pub fn handle_click(&mut self, p: Point) -> Option<ZenithAction> {
        let action = self.hit_map.hit_test(p).copied();
        if action != Some(ZenithAction::PanelBg) {
            self.pressed = action;
        }
        match action {
            Some(ZenithAction::ToggleExpand) => {
                self.expanded = !self.expanded;
            }
            Some(ZenithAction::SelectTab(t)) => {
                self.tab = t;
            }
            _ => {}
        }
        action
    }

    pub fn has_hit(&self, p: Point) -> bool {
        self.hit_map.contains_any(p)
    }

    fn weather_icon(code: u32) -> VectorIcon {
        match code {
            0..=1 => VectorIcon::WeatherSun,
            51..=67 | 80..=99 => VectorIcon::WeatherRain,
            _ => VectorIcon::WeatherCloud,
        }
    }

    pub fn render(&mut self, gpu: &mut GpuSurface, snap: &AppSnapshot) {
        self.hit_map.clear();
        let (win_w, _) = gpu.logical_size();
        let base_w = self.width.value.clamp(120.0, win_w - 16.0);
        let base_h = self.height.value.clamp(28.0, ZENITH_WIN_H - 12.0);
        let pill_press = if !self.expanded && self.pressed == Some(ZenithAction::ToggleExpand) {
            self.press_scale.value
        } else {
            1.0
        };
        let w = base_w * pill_press;
        let h = base_h * pill_press;
        let x = (win_w - w) * 0.5;
        let y = self.y_offset.value;

        if y + h < 0.0 {
            return;
        }

        let pill = Rect::new(x, y, w, h);
        self.last_pill_rect = pill;
        let radius = if self.height.value > 54.0 {
            22.0
        } else {
            h * 0.5
        };
        let accent = snap.accent.rgb;
        let accent_tint = if snap.media.is_playing { 0.35 } else { 0.0 };

        gpu.draw_glass_panel(pill, radius, snap.config.glass_opacity, accent, accent_tint);

        // Register solid background hit region immediately so gaps never click through
        if self.expanded {
            self.hit_map.push(pill, ZenithAction::PanelBg);
        } else if self.height.value < 90.0 {
            self.hit_map.push(pill, ZenithAction::ToggleExpand);
            if self.hover == Some(ZenithAction::ToggleExpand) {
                gpu.fill_rounded_rect(pill.inset(1.0), (radius - 1.0).max(0.0), Color::rgba(1.0, 1.0, 1.0, 0.045));
            }
        }

        let now = Local::now();
        let hhmm = if snap.config.use_24h {
            format!("{:02}:{:02}", now.hour(), now.minute())
        } else {
            let h12 = match now.hour() % 12 {
                0 => 12,
                v => v,
            };
            format!("{}:{:02}", h12, now.minute())
        };
        let sec_str = format!(":{:02}", now.second());
        let compact_time = if snap.config.show_seconds {
            format!("{}{}", hhmm, sec_str)
        } else {
            hhmm.clone()
        };

        // Compact pill view (clean crossfade out when expanding)
        if self.height.value < 90.0 {
            let compact_a = (1.0 - (self.height.value - 36.0) / 48.0).clamp(0.0, 1.0);
            gpu.push_clip(pill.inset(2.0));
            if snap.media.has_session {
                let eq_x = pill.x + 16.0;
                for i in 0..3 {
                    let amp = if snap.media.is_playing {
                        let s = (self.eq_phase + i as f32 * 1.35).sin().abs();
                        4.0 + s * 9.0
                    } else {
                        4.5
                    };
                    gpu.fill_rounded_rect(
                        Rect::new(eq_x + i as f32 * 5.0, pill.center_y() - amp * 0.5, 2.5, amp),
                        1.25,
                        if snap.media.is_playing {
                            Color::TEXT_PRIMARY.with_alpha(0.9 * compact_a)
                        } else {
                            Color::TEXT_MUTED.with_alpha(compact_a)
                        },
                    );
                }

                gpu.draw_text(
                    &snap.media.title,
                    Rect::new(pill.x + 36.0, pill.y, pill.w - 134.0, pill.h),
                    12.0,
                    Color::TEXT_PRIMARY.with_alpha(compact_a),
                    FontKind::BodyMedium,
                    TextAlign::Left,
                );
                gpu.draw_hairline_v(pill.right() - 88.0, pill.y + 10.0, pill.bottom() - 10.0);
                gpu.draw_text(
                    &compact_time,
                    Rect::new(pill.right() - 80.0, pill.y, 64.0, pill.h),
                    12.0,
                    Color::TEXT_PRIMARY.with_alpha(compact_a),
                    FontKind::Mono,
                    TextAlign::Right,
                );
            } else {
                gpu.draw_text(
                    &compact_time,
                    Rect::new(pill.x + 16.0, pill.y, 76.0, pill.h),
                    12.5,
                    Color::TEXT_PRIMARY.with_alpha(compact_a),
                    FontKind::Mono,
                    TextAlign::Left,
                );
                gpu.draw_hairline_v(pill.x + 98.0, pill.y + 10.0, pill.bottom() - 10.0);
                let chip = format!(
                    "CPU {}% · RAM {}%",
                    snap.stats.cpu_percent, snap.stats.ram_percent
                );
                gpu.draw_text(
                    &chip,
                    Rect::new(pill.x + 108.0, pill.y, pill.w - 124.0, pill.h),
                    10.5,
                    Color::TEXT_SECONDARY.with_alpha(compact_a),
                    FontKind::Mono,
                    TextAlign::Right,
                );
            }
            gpu.pop_clip();
            return;
        }

        // Expanded Dynamic Island card — Apple HIG + MUJI editorial simplicity (zero nested boxes)
        let a = self.content_alpha.value.clamp(0.0, 1.0);
        if a <= 0.02 {
            return;
        }

        let pad = 16.0;
        let inner_r = nested_radius(radius, pad);
        gpu.push_clip(pill.inset(1.0));

        // Header: gliding tab selector + vector Close button
        let tab_origin_x = pill.x + pad;
        let tab_y = pill.y + 13.0;
        let tab_h = 26.0;

        let active_pill = Rect::new(
            tab_origin_x + self.tab_offset_x.value,
            tab_y,
            self.tab_pill_w.value,
            tab_h,
        );
        gpu.fill_rounded_rect(active_pill, 13.0, Color::rgba(1.0, 1.0, 1.0, 0.13 * a));

        let tab1_r = Rect::new(tab_origin_x, tab_y, TAB_CLOCK_W, tab_h);
        let tab2_r = Rect::new(tab1_r.right() + TAB_GAP, tab_y, TAB_MUSIC_W, tab_h);

        for (rect, tab, label) in [
            (tab1_r, ZenithTab::ClockSystem, "Reloj"),
            (tab2_r, ZenithTab::Music, "Música"),
        ] {
            let active = self.tab == tab;
            let hovered = self.hover == Some(ZenithAction::SelectTab(tab));
            let col = if active {
                Color::TEXT_PRIMARY.with_alpha(a)
            } else if hovered {
                Color::TEXT_SECONDARY.with_alpha((0.92 * a).min(1.0))
            } else {
                Color::TEXT_MUTED.with_alpha(a)
            };
            gpu.draw_text(label, rect, 12.0, col, FontKind::BodyMedium, TextAlign::Center);
            self.hit_map.push(rect, ZenithAction::SelectTab(tab));
        }

        let close_r = Rect::new(pill.right() - pad - 26.0, tab_y, 26.0, 26.0);
        let close_hovered = self.hover == Some(ZenithAction::ToggleExpand);
        let close_scale = if self.pressed == Some(ZenithAction::ToggleExpand) {
            self.press_scale.value
        } else {
            1.0
        };
        if close_hovered {
            gpu.fill_circle(
                close_r.center_x(),
                close_r.center_y(),
                13.0 * close_scale,
                Color::rgba(1.0, 1.0, 1.0, 0.11 * a),
            );
        }
        draw_vector_icon(
            gpu,
            VectorIcon::Close,
            close_r.inset(5.0),
            if close_hovered {
                Color::TEXT_PRIMARY.with_alpha(a)
            } else {
                Color::TEXT_MUTED.with_alpha(a)
            },
        );
        self.hit_map.push(close_r, ZenithAction::ToggleExpand);

        // Clean single hairline separating header from content
        let header_line_y = pill.y + 49.0;
        gpu.draw_hairline_h(pill.x + pad, pill.right() - pad, header_line_y);

        let body = Rect::new(
            pill.x + pad,
            header_line_y + 12.0,
            pill.w - pad * 2.0,
            pill.bottom() - header_line_y - pad - 12.0,
        );

        match self.tab {
            ZenithTab::ClockSystem => {
                // Strong Apple HIG typographic display clock
                gpu.draw_text(
                    &hhmm,
                    Rect::new(body.x, body.y - 2.0, 134.0, 48.0),
                    38.0,
                    Color::TEXT_PRIMARY.with_alpha(a),
                    FontKind::DisplaySemiBold,
                    TextAlign::Left,
                );
                if snap.config.show_seconds {
                    gpu.draw_text(
                        &sec_str,
                        Rect::new(body.x + 118.0, body.y + 12.0, 52.0, 28.0),
                        16.0,
                        Color::TEXT_MUTED.with_alpha(a),
                        FontKind::Mono,
                        TextAlign::Left,
                    );
                }

                let day_name = match now.weekday() {
                    chrono::Weekday::Mon => "Lunes",
                    chrono::Weekday::Tue => "Martes",
                    chrono::Weekday::Wed => "Miércoles",
                    chrono::Weekday::Thu => "Jueves",
                    chrono::Weekday::Fri => "Viernes",
                    chrono::Weekday::Sat => "Sábado",
                    chrono::Weekday::Sun => "Domingo",
                };
                let month_name = match now.month() {
                    1 => "enero",
                    2 => "febrero",
                    3 => "marzo",
                    4 => "abril",
                    5 => "mayo",
                    6 => "junio",
                    7 => "julio",
                    8 => "agosto",
                    9 => "septiembre",
                    10 => "octubre",
                    11 => "noviembre",
                    _ => "diciembre",
                };
                gpu.draw_text(
                    &format!("{} {} de {}", day_name, now.day(), month_name),
                    Rect::new(body.x, body.y + 44.0, 210.0, 20.0),
                    12.0,
                    Color::TEXT_SECONDARY.with_alpha(a),
                    FontKind::Body,
                    TextAlign::Left,
                );

                // Quiet vertical hairline instead of a nested card box
                let div_x = body.x + 224.0;
                gpu.draw_hairline_v(div_x, body.y + 4.0, body.y + 62.0);

                // Open editorial weather section
                let wx_x = div_x + 16.0;
                let wx_w = body.right() - wx_x;
                if let Some(ref wdata) = snap.weather {
                    draw_vector_icon(
                        gpu,
                        Self::weather_icon(wdata.weather_code),
                        Rect::new(wx_x, body.y + 8.0, 22.0, 22.0),
                        Color::TEXT_SECONDARY.with_alpha(a),
                    );
                    gpu.draw_text(
                        &format!("{:.0}°", wdata.temp_c),
                        Rect::new(wx_x + 28.0, body.y, 70.0, 38.0),
                        28.0,
                        Color::TEXT_PRIMARY.with_alpha(a),
                        FontKind::DisplaySemiBold,
                        TextAlign::Left,
                    );
                    gpu.draw_text(
                        &wdata.city,
                        Rect::new(wx_x, body.y + 36.0, wx_w, 16.0),
                        11.5,
                        Color::TEXT_PRIMARY.with_alpha(0.86 * a),
                        FontKind::BodyMedium,
                        TextAlign::Left,
                    );
                    gpu.draw_text(
                        weather_description_es(wdata.weather_code),
                        Rect::new(wx_x, body.y + 51.0, wx_w, 15.0),
                        10.5,
                        Color::TEXT_MUTED.with_alpha(a),
                        FontKind::Body,
                        TextAlign::Left,
                    );
                } else {
                    gpu.draw_text(
                        "Sin clima",
                        Rect::new(wx_x, body.y + 20.0, wx_w, 22.0),
                        11.5,
                        Color::TEXT_MUTED.with_alpha(a),
                        FontKind::Body,
                        TextAlign::Left,
                    );
                }

                // Horizontal hairline before system metrics
                let metrics_top = body.y + 78.0;
                gpu.draw_hairline_h(body.x, body.right(), metrics_top);

                let rows = [
                    (
                        "CPU",
                        self.cpu_anim.value,
                        format!("{}%", snap.stats.cpu_percent),
                    ),
                    (
                        "RAM",
                        self.ram_anim.value,
                        format!(
                            "{:.1} / {:.1} GB",
                            snap.stats.ram_used_gb, snap.stats.ram_total_gb
                        ),
                    ),
                ];
                for (i, (label, pct_f, detail)) in rows.iter().enumerate() {
                    let row_y = metrics_top + 10.0 + i as f32 * 24.0;
                    gpu.draw_text(
                        label,
                        Rect::new(body.x, row_y, 38.0, 18.0),
                        10.5,
                        Color::TEXT_MUTED.with_alpha(a),
                        FontKind::Mono,
                        TextAlign::Left,
                    );
                    let track = Rect::new(body.x + 44.0, row_y + 7.5, body.w - 150.0, 3.0);
                    gpu.fill_rounded_rect(track, 1.5, Color::rgba(1.0, 1.0, 1.0, 0.11 * a));
                    let fill_w = track.w * (*pct_f / 100.0).clamp(0.0, 1.0);
                    if fill_w > 1.0 {
                        gpu.fill_rounded_rect(
                            Rect::new(track.x, track.y, fill_w, track.h),
                            1.5,
                            Color::TEXT_PRIMARY.with_alpha(0.84 * a),
                        );
                    }
                    gpu.draw_text(
                        detail,
                        Rect::new(body.right() - 96.0, row_y, 96.0, 18.0),
                        10.5,
                        Color::TEXT_SECONDARY.with_alpha(a),
                        FontKind::Mono,
                        TextAlign::Right,
                    );
                }

                // Optical vector battery indicator at bottom if present
                if snap.power.has_battery {
                    let by = body.bottom() - 12.0;
                    draw_vector_icon(
                        gpu,
                        VectorIcon::Battery {
                            percent: snap.power.percent,
                            charging: snap.power.charging,
                        },
                        Rect::new(body.x, by - 4.0, 18.0, 18.0),
                        Color::TEXT_SECONDARY.with_alpha(a),
                    );
                    let bat_txt = if snap.power.charging {
                        format!("{}% · Cargando", snap.power.percent)
                    } else {
                        format!("{}%", snap.power.percent)
                    };
                    gpu.draw_text(
                        &bat_txt,
                        Rect::new(body.x + 24.0, by - 4.0, 160.0, 18.0),
                        10.5,
                        Color::TEXT_MUTED.with_alpha(a),
                        FontKind::Mono,
                        TextAlign::Left,
                    );
                }
            }
            ZenithTab::Music => {
                if snap.media.has_session {
                    gpu.draw_text_top(
                        &snap.media.title,
                        Rect::new(body.x, body.y + 4.0, body.w, 28.0),
                        19.0,
                        Color::TEXT_PRIMARY.with_alpha(a),
                        FontKind::DisplaySemiBold,
                        TextAlign::Left,
                    );
                    let sub = if snap.media.album.is_empty() {
                        snap.media.artist.clone()
                    } else {
                        format!("{} · {}", snap.media.artist, snap.media.album)
                    };
                    gpu.draw_text_top(
                        &sub,
                        Rect::new(body.x, body.y + 34.0, body.w, 20.0),
                        12.0,
                        Color::TEXT_SECONDARY.with_alpha(a),
                        FontKind::Body,
                        TextAlign::Left,
                    );

                    // Clean 3px progress track + timestamps
                    let frac = if snap.media.duration_secs > 0.1 {
                        (snap.media.position_secs / snap.media.duration_secs) as f32
                    } else {
                        0.0
                    };
                    let track = Rect::new(body.x, body.y + 68.0, body.w, 3.0);
                    gpu.fill_rounded_rect(track, 1.5, Color::rgba(1.0, 1.0, 1.0, 0.12 * a));
                    if frac > 0.005 {
                        gpu.fill_rounded_rect(
                            Rect::new(track.x, track.y, track.w * frac.clamp(0.0, 1.0), track.h),
                            1.5,
                            Color::TEXT_PRIMARY.with_alpha(0.9 * a),
                        );
                    }
                    let fmt_time = |s: f64| {
                        let total = s.max(0.0) as u32;
                        format!("{}:{:02}", total / 60, total % 60)
                    };
                    gpu.draw_text(
                        &fmt_time(snap.media.position_secs),
                        Rect::new(body.x, body.y + 76.0, 60.0, 14.0),
                        10.0,
                        Color::TEXT_MUTED.with_alpha(a),
                        FontKind::Mono,
                        TextAlign::Left,
                    );
                    gpu.draw_text(
                        &fmt_time(snap.media.duration_secs),
                        Rect::new(body.right() - 60.0, body.y + 76.0, 60.0, 14.0),
                        10.0,
                        Color::TEXT_MUTED.with_alpha(a),
                        FontKind::Mono,
                        TextAlign::Right,
                    );

                    // Geometric vector transport controls with tactile 0.965 press spring
                    let cy = body.y + 114.0;
                    let cx = body.center_x();
                    let btns = [
                        (
                            Rect::new(cx - 82.0, cy - 18.0, 36.0, 36.0),
                            ZenithAction::MediaPrev,
                            VectorIcon::Prev,
                            false,
                        ),
                        (
                            Rect::new(cx - 22.0, cy - 22.0, 44.0, 44.0),
                            ZenithAction::MediaPlayPause,
                            if snap.media.is_playing {
                                VectorIcon::Pause
                            } else {
                                VectorIcon::Play
                            },
                            true,
                        ),
                        (
                            Rect::new(cx + 46.0, cy - 18.0, 36.0, 36.0),
                            ZenithAction::MediaNext,
                            VectorIcon::Next,
                            false,
                        ),
                    ];
                    for (r, act, icon, is_main) in btns {
                        let hovered = self.hover == Some(act);
                        let sc = if self.pressed == Some(act) {
                            self.press_scale.value
                        } else {
                            1.0
                        };
                        let bg = if is_main {
                            Color::TEXT_PRIMARY.with_alpha(if hovered { 1.0 * a } else { 0.94 * a })
                        } else if hovered {
                            Color::rgba(1.0, 1.0, 1.0, 0.14 * a)
                        } else {
                            Color::rgba(1.0, 1.0, 1.0, 0.0)
                        };
                        gpu.fill_circle(r.center_x(), r.center_y(), r.w * 0.5 * sc, bg);
                        let fg = if is_main {
                            Color::GLASS_BASE.with_alpha(a)
                        } else {
                            Color::TEXT_PRIMARY.with_alpha(if hovered { a } else { 0.78 * a })
                        };
                        draw_vector_icon(gpu, icon, r.inset(if is_main { 12.0 } else { 9.0 }), fg);
                        self.hit_map.push(r, act);
                    }
                } else {
                    gpu.draw_text(
                        "Nada en reproducción",
                        Rect::new(body.x, body.y, body.w, body.h),
                        12.5,
                        Color::TEXT_MUTED.with_alpha(a),
                        FontKind::Body,
                        TextAlign::Center,
                    );
                }
            }
        }

        let _ = inner_r;
        gpu.pop_clip();
    }
}
