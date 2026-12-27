#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod state;
#[cfg(windows)]
mod harbor_view;
#[cfg(windows)]
mod zenith_view;

#[cfg(windows)]
fn run_windows_app() -> Result<(), String> {
    use crate::harbor_view::{HARBOR_WIN_H, HARBOR_WIN_W, HarborAction, HarborPanel, HarborView};
    use crate::state::AppSnapshot;
    use crate::zenith_view::{ZENITH_WIN_H, ZENITH_WIN_W, ZenithAction, ZenithView};
    use chrono::Timelike;
    use horizon_core::accent::get_windows_accent;
    use horizon_core::audio::{
        get_audio_state, get_power_status, set_default_audio_device, set_master_volume,
        set_session_volume, toggle_master_mute, toggle_session_mute,
    };
    use horizon_core::hotkey::{HotkeyEvent, start_hotkey_listener};
    use horizon_core::launcher::{get_installed_apps, get_pinned_apps};
    use horizon_core::media::{get_media_state, media_control};
    use horizon_core::storage::{load_config, record_launch_frecency, save_config};
    use horizon_core::system_stats::{get_system_stats, get_weather};
    use horizon_core::taskbar;
    use horizon_core::watchdog;
    use horizon_core::windows_mgr::{
        focus_or_toggle_window, get_open_windows, is_foreground_fullscreen, launch_app,
        toggle_show_desktop,
    };
    use horizon_ui::d2d::GpuSurface;
    use horizon_ui::tray::{
        CMD_OPEN_LAUNCHER, CMD_QUIT, CMD_RESTORE_TASKBAR, CMD_TOGGLE_HARBOR, CMD_TOGGLE_TASKBAR,
        CMD_TOGGLE_ZENITH, TrayIcon,
    };
    use horizon_ui::window::{
        OverlayWindow, WindowEvent, drain_events, enable_per_monitor_dpi_v2, primary_monitor_rect,
        pump_messages, register_overlay_class,
    };
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::{Duration, Instant};

    if watchdog::run_if_watchdog_mode() {
        return Ok(());
    }
    if !watchdog::acquire_single_instance() {
        return Ok(());
    }

    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        taskbar::restore_native_taskbar();
        prev_hook(info);
    }));

    enable_per_monitor_dpi_v2();
    register_overlay_class("HorizonNativeOverlay")?;

    let config = load_config();
    if config.hide_native_taskbar {
        taskbar::set_hidden(true);
    }

    let (mx, my, mw, mh) = primary_monitor_rect();

    // Create top Zenith window
    let zw_px = (ZENITH_WIN_W * 1.0) as u32;
    let zh_px = (ZENITH_WIN_H * 1.0) as u32;
    let zx = mx + ((mw as i32 - zw_px as i32) / 2);
    let mut zenith_win =
        OverlayWindow::create("HorizonNativeOverlay", "Horizon Zenith", zx, my, zw_px, zh_px)?;
    let scale_z = zenith_win.dpi_scale;
    let zw_dpi = (ZENITH_WIN_W * scale_z) as u32;
    let zh_dpi = (ZENITH_WIN_H * scale_z) as u32;
    zenith_win.set_bounds(mx + ((mw as i32 - zw_dpi as i32) / 2), my, zw_dpi, zh_dpi);
    let mut zenith_gpu = GpuSurface::new(zenith_win.hwnd, zw_dpi, zh_dpi, scale_z)?;

    // Create bottom Harbor window
    let mut harbor_win = OverlayWindow::create(
        "HorizonNativeOverlay",
        "Horizon Harbor",
        mx,
        my,
        HARBOR_WIN_W as u32,
        HARBOR_WIN_H as u32,
    )?;
    let scale_h = harbor_win.dpi_scale;
    let hw_dpi = (HARBOR_WIN_W * scale_h) as u32;
    let hh_dpi = (HARBOR_WIN_H * scale_h) as u32;
    harbor_win.set_bounds(
        mx + ((mw as i32 - hw_dpi as i32) / 2),
        my + mh as i32 - hh_dpi as i32,
        hw_dpi,
        hh_dpi,
    );
    let mut harbor_gpu = GpuSurface::new(harbor_win.hwnd, hw_dpi, hh_dpi, scale_h)?;

    let tray = TrayIcon::add(harbor_win.hwnd, "Horizon Native (Zero WebView)")?;

    let initial_snap = AppSnapshot {
        config: config.clone(),
        accent: get_windows_accent(),
        pinned: get_pinned_apps(),
        ..Default::default()
    };
    let shared_snap = Arc::new(Mutex::new(initial_snap));

    // Spawn background Tokio runtime for OS polling + weather + app indexing
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;

    let snap_win = Arc::clone(&shared_snap);
    let z_hwnd_val = zenith_win.hwnd.0 as isize;
    let h_hwnd_val = harbor_win.hwnd.0 as isize;
    rt.spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_millis(600));
        loop {
            tick.tick().await;
            let (wins, z_fs, h_fs) = tokio::task::spawn_blocking(move || {
                (
                    get_open_windows(),
                    is_foreground_fullscreen(z_hwnd_val),
                    is_foreground_fullscreen(h_hwnd_val),
                )
            })
            .await
            .unwrap_or_default();
            if let Ok(mut guard) = snap_win.lock() {
                guard.windows = wins;
                guard.zenith_fullscreen_hidden = z_fs;
                guard.harbor_fullscreen_hidden = h_fs;
            }
        }
    });

    let snap_sys = Arc::clone(&shared_snap);
    rt.spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_millis(1200));
        loop {
            tick.tick().await;
            let (stats, media, audio, power) = tokio::task::spawn_blocking(|| {
                (
                    get_system_stats(),
                    get_media_state(),
                    get_audio_state(),
                    get_power_status(),
                )
            })
            .await
            .unwrap_or_default();
            if let Ok(mut guard) = snap_sys.lock() {
                guard.stats = stats;
                guard.media = media;
                guard.audio = audio;
                guard.power = power;
            }
        }
    });

    let snap_apps = Arc::clone(&shared_snap);
    rt.spawn(async move {
        let apps = tokio::task::spawn_blocking(|| get_installed_apps(true))
            .await
            .unwrap_or_default();
        if let Ok(mut guard) = snap_apps.lock() {
            guard.installed_apps = apps;
        }
    });

    let snap_wx = Arc::clone(&shared_snap);
    rt.spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(600));
        loop {
            tick.tick().await;
            let city = snap_wx
                .lock()
                .ok()
                .map(|g| g.config.weather_city.clone())
                .unwrap_or_default();
            let q = if city.trim().is_empty() {
                None
            } else {
                Some(city.as_str())
            };
            if let Ok(wx) = get_weather(q).await
                && let Ok(mut guard) = snap_wx.lock()
            {
                guard.weather = Some(wx);
            }
        }
    });

    // Global Win / Alt+Space hotkey listener
    let (hk_tx, hk_rx) = mpsc::channel::<HotkeyEvent>();
    start_hotkey_listener(hk_tx, &config.hotkey_preset);
    watchdog::spawn_self_watchdog();

    let mut zenith_view = ZenithView::new(&config.spring_preset);
    let mut harbor_view = HarborView::new(&config.spring_preset);

    let mut running = true;
    let mut last_frame = Instant::now();
    let mut last_slow_render = Instant::now();
    let mut last_second_shown = 99u32;

    while running {
        pump_messages();

        let snap = shared_snap
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();

        while let Ok(HotkeyEvent::ToggleLauncher) = hk_rx.try_recv() {
            let opened = harbor_view.toggle_launcher(&snap, true);
            harbor_win.set_activatable(opened);
            if opened {
                harbor_win.set_click_through(false);
            }
        }

        let events = drain_events();
        for (hwnd, ev) in events {
            match ev {
                WindowEvent::TrayCallback(mouse_msg) => {
                    const WM_RBUTTONUP_ID: u32 = 0x0205;
                    const WM_LBUTTONDBLCLK_ID: u32 = 0x0203;
                    if mouse_msg == WM_RBUTTONUP_ID {
                        tray.show_menu(taskbar::is_hidden());
                    } else if mouse_msg == WM_LBUTTONDBLCLK_ID {
                        let opened = harbor_view.toggle_launcher(&snap, false);
                        harbor_win.set_activatable(opened);
                    }
                }
                WindowEvent::TrayCommand(cmd) => match cmd {
                    CMD_OPEN_LAUNCHER => {
                        let opened = harbor_view.toggle_launcher(&snap, false);
                        harbor_win.set_activatable(opened);
                    }
                    CMD_TOGGLE_ZENITH => {
                        let next = !snap.config.show_zenith;
                        zenith_win.set_visible(next);
                        if let Ok(mut g) = shared_snap.lock() {
                            g.config.show_zenith = next;
                            let _ = save_config(&g.config);
                        }
                    }
                    CMD_TOGGLE_HARBOR => {
                        let next = !snap.config.show_harbor;
                        harbor_win.set_visible(next);
                        if let Ok(mut g) = shared_snap.lock() {
                            g.config.show_harbor = next;
                            let _ = save_config(&g.config);
                        }
                    }
                    CMD_TOGGLE_TASKBAR => {
                        let next = !taskbar::is_hidden();
                        taskbar::set_hidden(next);
                        if let Ok(mut g) = shared_snap.lock() {
                            g.config.hide_native_taskbar = next;
                            let _ = save_config(&g.config);
                        }
                    }
                    CMD_RESTORE_TASKBAR => {
                        taskbar::restore_native_taskbar();
                        if let Ok(mut g) = shared_snap.lock() {
                            g.config.hide_native_taskbar = false;
                            let _ = save_config(&g.config);
                        }
                    }
                    CMD_QUIT => {
                        watchdog::mark_clean_exit();
                        running = false;
                    }
                    _ => {}
                },
                WindowEvent::DisplayChanged | WindowEvent::DpiChanged(_) => {
                    let (nmx, nmy, nmw, nmh) = primary_monitor_rect();
                    let zs = zenith_win.dpi_scale;
                    let zw = (ZENITH_WIN_W * zs) as u32;
                    let zh = (ZENITH_WIN_H * zs) as u32;
                    zenith_win.set_bounds(nmx + ((nmw as i32 - zw as i32) / 2), nmy, zw, zh);
                    let _ = zenith_gpu.resize(zw, zh, zs);

                    let hs = harbor_win.dpi_scale;
                    let hw = (HARBOR_WIN_W * hs) as u32;
                    let hh = (HARBOR_WIN_H * hs) as u32;
                    harbor_win.set_bounds(
                        nmx + ((nmw as i32 - hw as i32) / 2),
                        nmy + nmh as i32 - hh as i32,
                        hw,
                        hh,
                    );
                    let _ = harbor_gpu.resize(hw, hh, hs);
                }
                ev if hwnd == z_hwnd_val => match ev {
                    WindowEvent::MouseMove(p) => zenith_view.handle_move(p),
                    WindowEvent::MouseLeave => zenith_view.handle_leave(),
                    WindowEvent::MouseUp(_) => zenith_view.handle_up(),
                    WindowEvent::MouseDown(p) => {
                        if let Some(act) = zenith_view.handle_click(p) {
                            match act {
                                ZenithAction::MediaPrev => {
                                    let _ = media_control("previous");
                                }
                                ZenithAction::MediaPlayPause => {
                                    let _ = media_control("play_pause");
                                }
                                ZenithAction::MediaNext => {
                                    let _ = media_control("next");
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                },
                ev if hwnd == h_hwnd_val => match ev {
                    WindowEvent::MouseMove(p) => {
                        if let Some((pid_opt, level)) = harbor_view.handle_move(p) {
                            match pid_opt {
                                None => {
                                    let _ = set_master_volume(level);
                                }
                                Some(pid) => {
                                    let _ = set_session_volume(pid, level);
                                }
                            }
                        }
                    }
                    WindowEvent::MouseUp(_) => harbor_view.handle_up(),
                    WindowEvent::MouseLeave => harbor_view.handle_leave(),
                    WindowEvent::MouseDown(p) => {
                        if let Some(act) = harbor_view.handle_down(p) {
                            match act {
                                HarborAction::ToggleLauncher => {
                                    let opened = harbor_view.toggle_launcher(&snap, false);
                                    harbor_win.set_activatable(opened);
                                }
                                HarborAction::ToggleAudio => {
                                    harbor_view.panel = if harbor_view.panel == HarborPanel::Audio {
                                        HarborPanel::None
                                    } else {
                                        HarborPanel::Audio
                                    };
                                    harbor_win.set_activatable(false);
                                }
                                HarborAction::ShowDesktop => toggle_show_desktop(),
                                HarborAction::DockWindow(wh) => {
                                    harbor_view.close_panel();
                                    focus_or_toggle_window(wh);
                                }
                                HarborAction::DockLaunch { path } => {
                                    harbor_view.close_panel();
                                    let _ = launch_app(&path, false);
                                    if let Ok(mut g) = shared_snap.lock() {
                                        record_launch_frecency(&mut g.config, &path);
                                    }
                                }
                                HarborAction::LauncherSelect(idx) => {
                                    execute_search_entry(
                                        harbor_view.search_results.get(idx).cloned(),
                                        false,
                                        &shared_snap,
                                    );
                                    harbor_view.close_panel();
                                    harbor_win.set_activatable(false);
                                }
                                HarborAction::MasterMute => {
                                    let _ = toggle_master_mute();
                                }
                                HarborAction::SessionMute(pid) => {
                                    let _ = toggle_session_mute(pid);
                                }
                                HarborAction::SetOutputDevice(id) => {
                                    let _ = set_default_audio_device(&id);
                                }
                                HarborAction::MasterVolume(rect) => {
                                    let frac = ((p.x - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
                                    let _ = set_master_volume((frac * 100.0).round() as u32);
                                }
                                HarborAction::SessionVolume { pid, rect } => {
                                    let frac = ((p.x - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
                                    let _ = set_session_volume(pid, (frac * 100.0).round() as u32);
                                }
                            }
                        } else if harbor_view.panel != HarborPanel::None {
                            harbor_view.close_panel();
                            harbor_win.set_activatable(false);
                        }
                    }
                    WindowEvent::Char(ch) => harbor_view.handle_char(ch, &snap),
                    WindowEvent::KeyDown(vk) => {
                        const VK_ESCAPE: u32 = 0x1B;
                        const VK_RETURN: u32 = 0x0D;
                        const VK_UP: u32 = 0x26;
                        const VK_DOWN: u32 = 0x28;
                        match vk {
                            VK_ESCAPE => {
                                harbor_view.close_panel();
                                harbor_win.set_activatable(false);
                            }
                            VK_UP => harbor_view.move_selection(-1),
                            VK_DOWN => harbor_view.move_selection(1),
                            VK_RETURN if harbor_view.panel == HarborPanel::Launcher => {
                                let admin = horizon_ui::window::is_ctrl_shift_down();
                                let entry = harbor_view
                                    .search_results
                                    .get(harbor_view.selected_idx)
                                    .cloned();
                                execute_search_entry(entry, admin, &shared_snap);
                                harbor_view.close_panel();
                                harbor_win.set_activatable(false);
                            }
                            _ => {}
                        }
                    }
                    WindowEvent::FocusLost if harbor_view.panel == HarborPanel::Launcher => {
                        harbor_view.close_panel();
                        harbor_win.set_activatable(false);
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        // Dynamic click-through toggling so transparent areas never block user clicks
        let z_cursor = zenith_win.cursor_pos_logical();
        let z_interactive = z_cursor.map(|p| zenith_view.has_hit(p)).unwrap_or(false)
            || (snap.zenith_fullscreen_hidden
                && z_cursor
                    .map(|p| p.y <= 14.0 && p.x >= ZENITH_WIN_W * 0.25 && p.x <= ZENITH_WIN_W * 0.75)
                    .unwrap_or(false));
        zenith_win.set_click_through(!z_interactive);

        let h_cursor = harbor_win.cursor_pos_logical();
        let h_interactive = harbor_view.panel != HarborPanel::None
            || h_cursor.map(|p| harbor_view.has_hit(p)).unwrap_or(false)
            || (snap.harbor_fullscreen_hidden
                && h_cursor.map(|p| p.y >= HARBOR_WIN_H - 12.0).unwrap_or(false));
        harbor_win.set_click_through(!h_interactive);

        let now_inst = Instant::now();
        let dt = now_inst.duration_since(last_frame).as_secs_f32();
        last_frame = now_inst;

        zenith_view.tick(dt, &snap, z_cursor);
        harbor_view.tick(dt, &snap, h_cursor);

        let cur_sec = chrono::Local::now().second();
        let animating = zenith_view.is_animating(&snap)
            || harbor_view.is_animating()
            || z_interactive
            || h_interactive;
        let need_render = animating
            || cur_sec != last_second_shown
            || now_inst.duration_since(last_slow_render) >= Duration::from_millis(120);

        if need_render {
            last_second_shown = cur_sec;
            last_slow_render = now_inst;

            if snap.config.show_zenith {
                zenith_gpu.begin_draw();
                zenith_view.render(&mut zenith_gpu, &snap);
                let _ = zenith_gpu.end_draw();
            }

            if snap.config.show_harbor {
                harbor_gpu.begin_draw();
                harbor_view.render(&mut harbor_gpu, &snap, h_cursor);
                let _ = harbor_gpu.end_draw();
            }
        }

        let sleep_ms = if animating { 8 } else { 32 };
        std::thread::sleep(Duration::from_millis(sleep_ms));
    }

    taskbar::restore_native_taskbar();
    Ok(())
}

#[cfg(windows)]
fn execute_search_entry(
    entry: Option<horizon_core::launcher::SearchEntry>,
    as_admin: bool,
    shared: &std::sync::Arc<std::sync::Mutex<state::AppSnapshot>>,
) {
    use horizon_core::launcher::{SearchEntryKind, run_system_action, write_clipboard_text};
    use horizon_core::storage::record_launch_frecency;
    use horizon_core::windows_mgr::{focus_window, launch_app};

    let Some(item) = entry else {
        return;
    };
    match item.kind {
        SearchEntryKind::Calc { result } => {
            let _ = write_clipboard_text(&result);
        }
        SearchEntryKind::OpenUrl { url } => {
            let _ = launch_app(&url, false);
        }
        SearchEntryKind::Window { hwnd, .. } => {
            focus_window(hwnd);
        }
        SearchEntryKind::App { path, .. } => {
            let _ = launch_app(&path, as_admin);
            if let Ok(mut g) = shared.lock() {
                record_launch_frecency(&mut g.config, &path);
            }
        }
        SearchEntryKind::System { action } => {
            let _ = run_system_action(&action);
        }
    }
}

fn main() {
    #[cfg(windows)]
    {
        if let Err(err) = run_windows_app() {
            horizon_core::taskbar::restore_native_taskbar();
            eprintln!("Horizon Native error: {}", err);
        }
    }
    #[cfg(not(windows))]
    {
        println!(
            "Horizon Native (beta) es una aplicación nativa de Windows 11 (DirectComposition + Direct2D + DirectWrite + Taffy, sin WebView)."
        );
    }
}
