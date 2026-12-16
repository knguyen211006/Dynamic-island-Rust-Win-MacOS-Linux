use crate::{models::*, platform, state::AppState};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use crate::{runtime::window_events::{apply_island_position,build_displays_list},state::{IslandBounds,build_companion_status}};
use std::sync::atomic::Ordering;
use tauri::Manager;
#[tauri::command]
pub(crate) async fn get_initial_snapshot(
    app: AppHandle,
    window: tauri::WebviewWindow,
    state: State<'_, Arc<AppState>>,
) -> Result<InitialSnapshot, String> {
    let settings = state.settings.lock().await.get();
    let displays = build_displays_list(&app, settings.active_monitor_index);
    let ai_monitor = state.ai_monitor.lock().await.snapshot();
    let companion = build_companion_status(
        ai_monitor.settings.monitoring_enabled,
        app.path().resource_dir().ok().as_deref(),
    );
    let (weather, meetings) = {
        let wc = state.weather_cal.lock().await;
        (wc.get_weather(), wc.list_meetings())
    };
    let lan_share = state.lan_drop.lock().await.status();
    let voice_memos = state.voice_memos.lock().await.list();
    let live_stack = crate::state::rebuild_and_emit_live_stack(&app, &state).await;
    if window.label() == "main" {
        state.main_snapshot_requested.store(true, Ordering::Release);
    }
    Ok(InitialSnapshot {
        live_stack,
        context: state.context.lock().await.clone(),
        smart_clipboard: state.smart_clipboard.lock().await.clone(),
        pomodoro: state.pomodoro.lock().await.clone(),
        macros: state.macros.lock().await.clone(),
        telemetry: state.latest_telemetry.lock().await.clone(),
        self_metrics: state.latest_self_metrics.lock().await.clone(),
        media: state.latest_media.lock().await.clone(),
        lyrics: state.latest_lyrics.lock().await.clone(),
        ai_monitor,
        notes: state.notes.lock().await.list(),
        shelf: state.shelf.lock().await.list(),
        clipboard: state.clipboard.lock().await.list(),
        life: state.life.lock().await.get(),
        settings,
        data_dir: state.data_dir.to_string_lossy().to_string(),
        logs: state.logs.lock().await.iter().cloned().collect(),
        control_center: state.control_center.lock().await.snapshot(),
        weather,
        meetings,
        displays,
        lan_share,
        voice_memos,
        companion,
    })
}

#[tauri::command]
pub(crate) async fn set_pointer_passthrough(app: AppHandle, ignore: bool) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_ignore_cursor_events(ignore);
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn report_island_bounds(
    state: State<'_, Arc<AppState>>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    expanded: bool,
) -> Result<(), String> {
    let mut b = state.island_bounds.lock().await;
    *b = IslandBounds {
        x,
        y,
        width,
        height,
        expanded,
    };
    Ok(())
}

#[tauri::command]
pub(crate) async fn settings_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    settings: AppSettings,
) -> Result<(), String> {
    let prev = state.settings.lock().await.get();
    let saved = state.settings.lock().await.update(settings.clone());
    let ai_snap = {
        let mut ai = state.ai_monitor.lock().await;
        ai.settings = saved.ai_filters.clone();
        ai.snapshot()
    };
    if prev.position != saved.position
        || prev.display_style != saved.display_style
        || prev.active_monitor_index != saved.active_monitor_index
    {
        apply_island_position(&app, &saved);
    }
    if prev.active_monitor_index != saved.active_monitor_index {
        let displays = build_displays_list(&app, saved.active_monitor_index);
        let _ = app.emit("displays-update", &displays);
    }
    let _ = app.emit("settings-update", &saved);
    crate::state::rebuild_and_emit_live_stack(&app, &state).await;
    let _ = app.emit("ai-monitor-update", &ai_snap);
    state
        .push_log(
            &app,
            "system",
            format!(
                "Đã lưu cài đặt (theme={}, mode={}, lang={}, pos={}, style={})",
                saved.theme, saved.appearance_mode, saved.language, saved.position, saved.display_style
            ),
        )
        .await;
    Ok(())
}

#[tauri::command]
pub(crate) async fn save_binary_export(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    filename: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    let exports_dir = state.data_dir.join("exports");
    let _ = std::fs::create_dir_all(&exports_dir);
    let safe_name: String = filename
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let out_path = exports_dir.join(if safe_name.is_empty() { "axiom_export.pdf".into() } else { safe_name });
    std::fs::write(&out_path, &bytes).map_err(|e| e.to_string())?;
    let path_str = out_path.to_string_lossy().to_string();
    platform::reveal_in_file_manager(&path_str);
    state.push_log(&app, "ipc", format!("Xuất PDF Offline -> {path_str} ({} KB)", bytes.len() / 1024)).await;
    Ok(path_str)
}

#[tauri::command]
pub(crate) async fn open_data_dir(state: State<'_, Arc<AppState>>) -> Result<bool, String> {
    let dir = state.data_dir.to_string_lossy().to_string();
    Ok(platform::open_path(&dir))
}

#[tauri::command]
pub(crate) async fn get_auto_launch() -> Result<bool, String> {
    Ok(platform::get_auto_launch())
}

#[tauri::command]
pub(crate) async fn set_auto_launch(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    enable: bool,
) -> Result<bool, String> {
    let ok = platform::set_auto_launch(enable);
    state
        .push_log(
            &app,
            "system",
            format!("Khởi động cùng hệ thống -> {}", if enable { "BẬT" } else { "TẮT" }),
        )
        .await;
    Ok(ok && platform::get_auto_launch())
}

#[tauri::command]
pub(crate) async fn trigger_island_mode(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mode: String,
) -> Result<(), String> {
    state.manual_hidden.store(false, Ordering::SeqCst);
    state.fullscreen_hidden.store(false, Ordering::SeqCst);
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
    }
    let _ = app.emit("island-set-mode", &mode);
    Ok(())
}

#[tauri::command]
pub(crate) async fn toggle_island_visibility(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<bool, String> {
    if let Some(win) = app.get_webview_window("main") {
        let visible = win.is_visible().unwrap_or(true);
        if visible {
            state.manual_hidden.store(true, Ordering::SeqCst);
            state.fullscreen_hidden.store(false, Ordering::SeqCst);
            let _ = win.hide();
            return Ok(false);
        } else {
            state.manual_hidden.store(false, Ordering::SeqCst);
            state.fullscreen_hidden.store(false, Ordering::SeqCst);
            let _ = win.show();
            return Ok(true);
        }
    }
    Ok(false)
}

#[tauri::command]
pub(crate) async fn quit_app(app: AppHandle) -> Result<(), String> {
    crate::platform::cleanup_caffeine();
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub(crate) async fn open_monitor_window(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("monitor") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
    Ok(())
}

