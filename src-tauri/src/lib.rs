mod models;
mod platform;
mod services;
mod state;
mod commands;
mod runtime;

use state::AppState;
use runtime::{tray::{mark_manual_shown, setup_tray_and_shortcuts},window_events::{apply_island_position, on_window_event}};
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            mark_manual_shown(app);
            if let Some(mon) = app.get_webview_window("monitor") {
                let _ = mon.show();
                let _ = mon.unminimize();
                let _ = mon.set_focus();
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .on_window_event(on_window_event)
        .setup(move |app| {
            let handle = app.handle().clone();
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("axiom-island-rust"));
            services::store::ensure_dir(&data_dir);

            let state = Arc::new(AppState::new(data_dir));
            let initial_settings = state.settings.blocking_lock().get();
            app.manage(state.clone());
            apply_island_position(&handle, &initial_settings);
            setup_tray_and_shortcuts(&handle);

            runtime::loops::start(handle, state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::v3::smart_clip_dismiss,
            commands::v3::smart_clip_execute,
            commands::v3::pomodoro_control,
            commands::v3::macro_list,
            commands::v3::macro_save,
            commands::v3::macro_delete,
            commands::v3::live_stack_dismiss,
            commands::v3::macro_run,
            commands::core::get_initial_snapshot,
            commands::media_ai::media_command,
            commands::media_ai::focus_app,
            commands::core::set_pointer_passthrough,
            commands::core::report_island_bounds,
            commands::media_ai::capture_screenshot,
            commands::media_ai::ai_update_filters,
            commands::media_ai::ai_toggle_mute_agent,
            commands::media_ai::ai_test_alert,
            commands::media_ai::ai_respond_alert,
            commands::media_ai::ai_dismiss_alert,
            commands::workspace::notes_create,
            commands::workspace::notes_update,
            commands::workspace::notes_toggle_pin,
            commands::workspace::notes_delete,
            commands::workspace::notes_export_md,
            commands::workspace::shelf_add_paths,
            commands::workspace::shelf_open,
            commands::workspace::shelf_reveal,
            commands::workspace::shelf_remove,
            commands::workspace::shelf_clear,
            commands::workspace::shelf_copy_file,
            commands::workspace::shelf_start_drag,
            commands::workspace::shelf_read_file_data_url,
            commands::workspace::shelf_save_converted_file,
            commands::workspace::clip_copy_item,
            commands::workspace::write_clipboard_text,
            commands::workspace::clip_toggle_pin,
            commands::workspace::clip_remove,
            commands::workspace::clip_clear,
            commands::workspace::life_update,
            commands::core::settings_update,
            commands::core::save_binary_export,
            commands::core::open_data_dir,
            commands::core::get_auto_launch,
            commands::core::set_auto_launch,
            commands::core::trigger_island_mode,
            commands::core::toggle_island_visibility,
            commands::core::quit_app,
            commands::core::open_monitor_window,
            commands::system::get_control_center_state,
            commands::system::set_volume,
            commands::system::toggle_mute,
            commands::system::set_audio_output,
            commands::system::set_brightness,
            commands::system::set_caffeine,
            commands::system::set_hide_from_capture,
            commands::system::set_zen_mode,
            commands::system::open_os_settings,
            commands::system::check_for_updates,
            commands::system::open_external_url,
            commands::system::list_displays,
            commands::system::select_display,
            commands::system::pin_image_window,
            commands::system::get_pinned_image,
            commands::utilities::weather_refresh,
            commands::utilities::calendar_refresh,
            commands::utilities::calendar_add_meeting,
            commands::utilities::calendar_add_natural_reminder,
            commands::utilities::calendar_snooze_meeting,
            commands::utilities::calendar_remove_meeting,
            commands::utilities::capture_screen_for_editor,
            commands::utilities::save_annotated_png,
            commands::utilities::run_ocr_data_url,
            commands::utilities::lan_share_start,
            commands::utilities::lan_share_stop,
            commands::utilities::dev_list_ports,
            commands::utilities::dev_kill_pid,
            commands::utilities::dev_list_docker,
            commands::utilities::dev_docker_action,
            commands::utilities::companion_get_status,
            commands::utilities::companion_open_extension_dir,
            commands::utilities::download_and_launch_update,
            commands::utilities::voice_memo_save,
            commands::utilities::voice_memo_delete,
            commands::utilities::voice_memo_reveal,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Axiom Island Rust")
        .run(|_, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                platform::cleanup_caffeine();
            }
        });
}
