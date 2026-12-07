mod antigravity;
mod bluetooth;
mod calendar;
mod call;
mod discord_rpc;
mod media;
mod notifications;
mod overlay;
mod screen;
mod system_stats;

use tauri::{Emitter, Manager, WindowEvent};

/// Ensures only one freeNusa instance can run at a time (prevents duplicate overlapping pills
/// if Windows Autostart, Startup folder, and/or manual launch fire together).
#[cfg(windows)]
fn acquire_single_instance() -> bool {
    use std::sync::OnceLock;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;

    static MUTEX_HOLD: OnceLock<isize> = OnceLock::new();

    let name: Vec<u16> = "Local\\Zenith_MainInstance_v1\0"
        .encode_utf16()
        .collect();
    unsafe {
        let Ok(handle) = CreateMutexW(None, false, PCWSTR(name.as_ptr())) else {
            return true;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return false;
        }
        let _ = MUTEX_HOLD.set(handle.0 as isize);
        true
    }
}

#[cfg(not(windows))]
fn acquire_single_instance() -> bool {
    true
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if !acquire_single_instance() {
        return;
    }

    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            if let Some(window) = app.get_webview_window("main") {
                overlay::position_top_center(&window, overlay::WINDOW_WIDTH, overlay::WINDOW_HEIGHT);
                overlay::apply_tool_window_style(&window);
                overlay::apply_low_memory_mode(&window);
            }

            overlay::setup_tray(app.handle())?;
            overlay::start_fullscreen_watcher(app.handle().clone());
            overlay::start_hit_test_watcher(app.handle().clone());
            notifications::start_notification_watcher(app.handle().clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(false) = event {
                let _ = window.emit("overlay-blur", ());
            }
        })
        .invoke_handler(tauri::generate_handler![
            overlay::set_overlay_expanded,
            overlay::set_auto_hide_fullscreen,
            overlay::set_notification_banner_visible,
            overlay::set_call_panel_visible,
            overlay::get_autostart_enabled,
            overlay::set_autostart_enabled,
            bluetooth::get_bluetooth_devices,
            calendar::fetch_calendar_events,
            call::get_call_state,
            call::toggle_mic_mute,
            call::toggle_deafen,
            call::focus_call_window,
            discord_rpc::connect_discord_rpc,
            discord_rpc::reconnect_discord_rpc,
            discord_rpc::disconnect_discord_rpc,
            discord_rpc::get_discord_voice_state,
            discord_rpc::discord_toggle_mute,
            discord_rpc::discord_toggle_deafen,
            media::get_media_state,
            media::media_control,
            media::fetch_lyrics,
            notifications::set_notifications_enabled,
            notifications::get_notification_history,
            notifications::trigger_test_notification,
            notifications::open_notification_app,
            antigravity::list_agy_models,
            antigravity::send_agy_message,
            screen::capture_screen_for_agy,
            system_stats::get_system_stats,
            system_stats::get_weather,
        ])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}
