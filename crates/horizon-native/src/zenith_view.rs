use crate::state::AppSnapshot;
use chrono::{Datelike, Local, Timelike};
use horizon_core::system_stats::weather_description_es;
use horizon_ui::color::Color;
use horizon_ui::d2d::{FontKind, GpuSurface, TextAlign};
use horizon_ui::geom::{HitMap, Point, Rect};
use horizon_ui::spring::{Spring, SpringConfig};

pub const ZENITH_WIN_W: f32 = 520.0;
pub const ZENITH_WIN_H: f32 = 290.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenithTab {
    ClockSystem,
    Music,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZenithAction {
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
    pub width: Spring,
    pub height: Spring,
    pub y_offset: Spring,
    pub hit_map: HitMap<ZenithAction>,
    pub eq_phase: f32,
}

impl ZenithView {
    pub fn new(preset: &str) -> Self {
        let cfg = SpringConfig::from_preset(preset);
        Self {
            expanded: false,
            tab: ZenithTab::ClockSystem,
            hover: None,
            width: Spring::new(260.0, cfg),
            height: Spring::new(38.0, cfg),
            y_offset: Spring::new(8.0, cfg),
            hit_map: HitMap::new(),
            eq_phase: 0.0,
        }
    }

    pub fn is_animating(&self, snap: &AppSnapshot) -> bool {
        !self.width.is_settled()
            || !self.height.is_settled()
            || !self.y_offset.is_settled()
            || (snap.media.is_playing && !snap.zenith_fullscreen_hidden)
    }

    pub fn tick(&mut self, dt: f32, snap: &AppSnapshot, cursor: Option<Point>) {
        let peek = snap.zenith_fullscreen_hidden
            && cursor
                .map(|p| p.y <= 14.0 && p.x >= ZENITH_WIN_W * 0.25 && p.x <= ZENITH_WIN_W * 0.75)
                .unwrap_or(false);
        let hidden = snap.config.auto_hide_fullscreen && snap.zenith_fullscreen_hidden && !peek && !self.expanded;

        let target_w = if self.expanded {
            440.0
        } else if snap.media.has_session {
            340.0
        } else {
            248.0
        };
        let target_h = if self.expanded { 218.0 } else { 38.0 };
        let target_y = if hidden { -52.0 } else { 8.0 };

        self.width.set_target(target_w);
        self.height.set_target(target_h);
        self.y_offset.set_target(target_y);

        self.width.step(dt);
        self.height.step(dt);
        self.y_offset.step(dt);
        if snap.media.is_playing {
            self.eq_phase += dt * 7.0;
        }
    }

    pub fn handle_move(&mut self, p: Point) {
        self.hover = self.hit_map.hit_test(p).copied();
    }

    pub fn handle_leave(&mut self) {
        self.hover = None;
    }

    pub fn handle_click(&mut self, p: Point) -> Option<ZenithAction> {
        let action = self.hit_map.hit_test(p).copied();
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

    pub fn render(&mut self, gpu: &mut GpuSurface, snap: &AppSnapshot) {
        self.hit_map.clear();
        let (win_w, _) = gpu.logical_size();
        let w = self.width.value.clamp(120.0, win_w - 16.0);
        let h = self.height.value.clamp(28.0, ZENITH_WIN_H - 12.0);
        let x = (win_w - w) * 0.5;
        let y = self.y_offset.value;

        if y + h < 0.0 {
            return;
        }

        let pill = Rect::new(x, y, w, h);
        let radius = if self.expanded { 24.0 } else { h * 0.5 };
        let accent = snap.accent.rgb;
        let accent_tint = if snap.media.is_playing { 0.45 } else { 0.14 };

        gpu.draw_glass_panel(pill, radius, snap.config.glass_opacity, accent, accent_tint);

        let now = Local::now();
        let time_str = if snap.config.use_24h {
            if snap.config.show_seconds {
                format!("{:02}:{:02}:{:02}", now.hour(), now.minute(), now.second())
            } else {
                format!("{:02}:{:02}", now.hour(), now.minute())
            }
        } else {
            let h12 = match now.hour() % 12 {
                0 => 12,
                v => v,
            };
            format!("{}:{:02}", h12, now.minute())
        };

        if !self.expanded {
            self.hit_map.push(pill, ZenithAction::ToggleExpand);

            // Live equalizer bars when music is playing
            if snap.media.has_session {
                let eq_x = pill.x + 16.0;
                for i in 0..3 {
                    let amp = if snap.media.is_playing {
                        let s = (self.eq_phase + i as f32 * 1.4).sin().abs();
                        4.0 + s * 10.0
                    } else {
                        5.0
                    };
                    gpu.fill_rounded_rect(
                        Rect::new(eq_x + i as f32 * 5.0, pill.center_y() - amp * 0.5, 3.0, amp),
                        1.5,
                        if snap.media.is_playing {
                            Color::EMERALD
                        } else {
                            Color::TEXT_MUTED
                        },
                    );
                }

                let track_rect = Rect::new(pill.x + 38.0, pill.y, 130.0, pill.h);
                gpu.draw_text(
                    &snap.media.title,
                    track_rect,
                    12.0,
                    Color::TEXT_PRIMARY,
                    FontKind::BodyMedium,
                    TextAlign::Left,
                );
                gpu.draw_text(
                    &time_str,
                    Rect::new(pill.right() - 102.0, pill.y, 88.0, pill.h),
                    12.5,
                    Color::TEXT_PRIMARY,
                    FontKind::Mono,
                    TextAlign::Right,
                );
            } else {
                gpu.draw_text(
                    &time_str,
                    Rect::new(pill.x + 16.0, pill.y, 100.0, pill.h),
                    12.5,
                    Color::TEXT_PRIMARY,
                    FontKind::Mono,
                    TextAlign::Left,
                );
                let chip = format!("CPU {}% · RAM {}%", snap.stats.cpu_percent, snap.stats.ram_percent);
                gpu.draw_text(
                    &chip,
                    Rect::new(pill.right() - 134.0, pill.y, 118.0, pill.h),
                    10.5,
                    Color::TEXT_SECONDARY,
                    FontKind::Mono,
                    TextAlign::Right,
                );
            }
            return;
        }

        // Expanded Dynamic Island card
        // Top header bar: tabs + close pill
        let tab1_rect = Rect::new(pill.x + 16.0, pill.y + 14.0, 122.0, 26.0);
        let tab2_rect = Rect::new(tab1_rect.right() + 6.0, pill.y + 14.0, 92.0, 26.0);
        let close_rect = Rect::new(pill.right() - 42.0, pill.y + 14.0, 26.0, 26.0);

        for (rect, tab, label) in [
            (tab1_rect, ZenithTab::ClockSystem, "Reloj y Sistema"),
            (tab2_rect, ZenithTab::Music, "Música"),
        ] {
            let active = self.tab == tab;
            let hovered = self.hover == Some(ZenithAction::SelectTab(tab));
            if active {
                gpu.fill_rounded_rect(rect, 13.0, Color::rgba(1.0, 1.0, 1.0, 0.16));
                gpu.stroke_rounded_rect(rect, 13.0, Color::GLASS_RIM, 1.0);
            } else if hovered {
                gpu.fill_rounded_rect(rect, 13.0, Color::rgba(1.0, 1.0, 1.0, 0.08));
            }
            gpu.draw_text(
                label,
                rect,
                11.5,
                if active {
                    Color::TEXT_PRIMARY
                } else {
                    Color::TEXT_SECONDARY
                },
                FontKind::BodySemiBold,
                TextAlign::Center,
            );
            self.hit_map.push(rect, ZenithAction::SelectTab(tab));
        }

        let close_bg = if self.hover == Some(ZenithAction::ToggleExpand) {
            Color::rgba(1.0, 1.0, 1.0, 0.16)
        } else {
            Color::rgba(1.0, 1.0, 1.0, 0.07)
        };
        gpu.fill_circle(close_rect.center_x(), close_rect.center_y(), 13.0, close_bg);
        gpu.draw_text(
            "×",
            close_rect,
            14.0,
            Color::TEXT_SECONDARY,
            FontKind::DisplayBold,
            TextAlign::Center,
        );
        self.hit_map.push(close_rect, ZenithAction::ToggleExpand);

        let body = Rect::new(pill.x + 18.0, pill.y + 52.0, pill.w - 36.0, pill.h - 68.0);
        match self.tab {
            ZenithTab::ClockSystem => {
                // Big clock + Spanish date
                gpu.draw_text(
                    &time_str,
                    Rect::new(body.x, body.y, 210.0, 46.0),
                    34.0,
                    Color::TEXT_PRIMARY,
                    FontKind::DisplayBold,
                    TextAlign::Left,
                );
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
                    1 => "ene",
                    2 => "feb",
                    3 => "mar",
                    4 => "abr",
                    5 => "may",
                    6 => "jun",
                    7 => "jul",
                    8 => "ago",
                    9 => "sep",
                    10 => "oct",
                    11 => "nov",
                    _ => "dic",
                };
                let date_str = format!("{} {} {}", day_name, now.day(), month_name);
                gpu.draw_text(
                    &date_str,
                    Rect::new(body.x, body.y + 42.0, 200.0, 22.0),
                    12.5,
                    Color::TEXT_SECONDARY,
                    FontKind::BodyMedium,
                    TextAlign::Left,
                );

                // Weather badge on right
                let wx = Rect::new(body.right() - 172.0, body.y + 2.0, 172.0, 62.0);
                gpu.fill_rounded_rect(wx, 14.0, Color::rgba(1.0, 1.0, 1.0, 0.05));
                gpu.stroke_rounded_rect(wx, 14.0, Color::rgba(1.0, 1.0, 1.0, 0.08), 1.0);
                if let Some(ref wdata) = snap.weather {
                    gpu.draw_text(
                        &format!("{:.0}°", wdata.temp_c),
                        Rect::new(wx.x + 12.0, wx.y + 6.0, 74.0, 32.0),
                        24.0,
                        Color::TEXT_PRIMARY,
                        FontKind::DisplayBold,
                        TextAlign::Left,
                    );
                    gpu.draw_text(
                        weather_description_es(wdata.weather_code),
                        Rect::new(wx.x + 12.0, wx.y + 38.0, 148.0, 18.0),
                        10.5,
                        Color::TEXT_SECONDARY,
                        FontKind::BodyMedium,
                        TextAlign::Left,
                    );
                    gpu.draw_text(
                        &wdata.city,
                        Rect::new(wx.x + 76.0, wx.y + 12.0, 84.0, 20.0),
                        10.5,
                        Color::TEXT_MUTED,
                        FontKind::BodyMedium,
                        TextAlign::Right,
                    );
                } else {
                    gpu.draw_text(
                        "Clima no disponible",
                        wx,
                        11.0,
                        Color::TEXT_MUTED,
                        FontKind::Body,
                        TextAlign::Center,
                    );
                }

                // CPU & RAM bars
                let bar_y = body.y + 82.0;
                for (i, (label, pct, detail)) in [
                    (
                        "CPU",
                        snap.stats.cpu_percent,
                        format!("{}%", snap.stats.cpu_percent),
                    ),
                    (
                        "RAM",
                        snap.stats.ram_percent,
                        format!(
                            "{:.1}/{:.1} GB",
                            snap.stats.ram_used_gb, snap.stats.ram_total_gb
                        ),
                    ),
                ]
                .iter()
                .enumerate()
                {
                    let row_y = bar_y + i as f32 * 30.0;
                    gpu.draw_text(
                        label,
                        Rect::new(body.x, row_y, 44.0, 18.0),
                        11.0,
                        Color::TEXT_SECONDARY,
                        FontKind::Mono,
                        TextAlign::Left,
                    );
                    let track = Rect::new(body.x + 48.0, row_y + 6.0, body.w - 144.0, 6.0);
                    gpu.fill_rounded_rect(track, 3.0, Color::rgba(1.0, 1.0, 1.0, 0.12));
                    let fill_w = track.w * (*pct as f32 / 100.0).clamp(0.0, 1.0);
                    if fill_w > 1.0 {
                        gpu.fill_rounded_rect(
                            Rect::new(track.x, track.y, fill_w, track.h),
                            3.0,
                            Color::from_rgb_f32(accent, 0.92),
                        );
                    }
                    gpu.draw_text(
                        detail,
                        Rect::new(body.right() - 88.0, row_y, 88.0, 18.0),
                        11.0,
                        Color::TEXT_PRIMARY,
                        FontKind::Mono,
                        TextAlign::Right,
                    );
                }

                if snap.power.has_battery {
                    let bat = if snap.power.charging {
                        format!("Batería {}% · Cargando", snap.power.percent)
                    } else {
                        format!("Batería {}%", snap.power.percent)
                    };
                    gpu.draw_text(
                        &bat,
                        Rect::new(body.x, body.bottom() - 18.0, body.w, 18.0),
                        10.5,
                        if snap.power.charging {
                            Color::EMERALD
                        } else {
                            Color::TEXT_MUTED
                        },
                        FontKind::Mono,
                        TextAlign::Left,
                    );
                }
            }
            ZenithTab::Music => {
                if snap.media.has_session {
                    gpu.draw_text_top(
                        &snap.media.title,
                        Rect::new(body.x, body.y + 8.0, body.w, 28.0),
                        18.0,
                        Color::TEXT_PRIMARY,
                        FontKind::DisplaySemiBold,
                        TextAlign::Left,
                    );
                    let sub = if snap.media.album.is_empty() {
                        snap.media.artist.clone()
                    } else {
                        format!("{} — {}", snap.media.artist, snap.media.album)
                    };
                    gpu.draw_text_top(
                        &sub,
                        Rect::new(body.x, body.y + 38.0, body.w, 20.0),
                        12.0,
                        Color::TEXT_SECONDARY,
                        FontKind::Body,
                        TextAlign::Left,
                    );

                    // Progress bar
                    let frac = if snap.media.duration_secs > 0.1 {
                        (snap.media.position_secs / snap.media.duration_secs) as f32
                    } else {
                        0.0
                    };
                    let track = Rect::new(body.x, body.y + 74.0, body.w, 5.0);
                    gpu.fill_rounded_rect(track, 2.5, Color::rgba(1.0, 1.0, 1.0, 0.14));
                    if frac > 0.005 {
                        gpu.fill_rounded_rect(
                            Rect::new(track.x, track.y, track.w * frac.clamp(0.0, 1.0), track.h),
                            2.5,
                            Color::WHITE,
                        );
                    }

                    // Playback controls
                    let cy = body.y + 114.0;
                    let cx = body.center_x();
                    let prev_r = Rect::new(cx - 88.0, cy - 18.0, 36.0, 36.0);
                    let play_r = Rect::new(cx - 22.0, cy - 22.0, 44.0, 44.0);
                    let next_r = Rect::new(cx + 52.0, cy - 18.0, 36.0, 36.0);

                    for (r, act, glyph, is_main) in [
                        (prev_r, ZenithAction::MediaPrev, "⏮", false),
                        (
                            play_r,
                            ZenithAction::MediaPlayPause,
                            if snap.media.is_playing { "⏸" } else { "▶" },
                            true,
                        ),
                        (next_r, ZenithAction::MediaNext, "⏭", false),
                    ] {
                        let hovered = self.hover == Some(act);
                        let bg = if is_main {
                            if hovered {
                                Color::rgba(1.0, 1.0, 1.0, 0.95)
                            } else {
                                Color::WHITE
                            }
                        } else if hovered {
                            Color::rgba(1.0, 1.0, 1.0, 0.16)
                        } else {
                            Color::rgba(1.0, 1.0, 1.0, 0.08)
                        };
                        gpu.fill_circle(r.center_x(), r.center_y(), r.w * 0.5, bg);
                        gpu.draw_text(
                            glyph,
                            r,
                            if is_main { 16.0 } else { 14.0 },
                            if is_main {
                                Color::OBSIDIAN
                            } else {
                                Color::TEXT_PRIMARY
                            },
                            FontKind::DisplayBold,
                            TextAlign::Center,
                        );
                        self.hit_map.push(r, act);
                    }
                } else {
                    gpu.draw_text(
                        "No hay reproducción activa",
                        body,
                        13.0,
                        Color::TEXT_MUTED,
                        FontKind::BodyMedium,
                        TextAlign::Center,
                    );
                }
            }
        }
    }
}
