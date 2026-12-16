use crate::{
    models::*,
    platform,
    services::{
        ai_session_watcher, base64_util, dev_radar, ocr_and_capture, voice_memo,
        weather_calendar::{localized_reminder_error, parse_natural_reminder, WeatherCalendarService},
    },
    state::{build_companion_status, AppState},
};
use chrono::{Local, Utc};
use std::sync::{atomic::Ordering, Arc};
use tauri::{AppHandle, Emitter, Manager, State};

// ===== v3.1.0 WEATHER, CALENDAR, SCREEN STUDIO, OCR, LAN DROP, DEV RADAR, COMPANION, VOICE MEMO =====

#[tauri::command]
pub(crate) async fn weather_refresh(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    city: Option<String>,
) -> Result<WeatherInfo, String> {
    let target_city = match city {
        Some(c) if !c.trim().is_empty() => c,
        _ => state.settings.lock().await.get().weather_city,
    };
    let info = WeatherCalendarService::refresh_weather(&state.weather_cal, &target_city).await?;
    let _ = app.emit("weather-update", &info);
    state
        .push_log(
            &app,
            "system",
            format!("Thời tiết {}: {}°C ({})", info.city, info.temp_c, info.condition),
        )
        .await;
    Ok(info)
}

#[tauri::command]
pub(crate) async fn calendar_refresh(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    ics_url: Option<String>,
) -> Result<Vec<CalendarMeeting>, String> {
    let target_url = match ics_url {
        Some(u) => u,
        None => state.settings.lock().await.get().calendar_ics_url,
    };
    let list = WeatherCalendarService::refresh_ics(&state.weather_cal, &target_url).await;
    let _ = app.emit("meetings-update", &list);
    crate::state::rebuild_and_emit_live_stack(&app, &state).await;
    state
        .push_log(&app, "system", format!("Đồng bộ lịch họp: {} sự kiện", list.len()))
        .await;
    Ok(list)
}

async fn publish_calendar_change(
    app: &AppHandle,
    state: &AppState,
    result: Result<Vec<CalendarMeeting>, String>,
) -> Result<Vec<CalendarMeeting>, String> {
    match result {
        Ok(list) => {
            let _ = app.emit("meetings-update", &list);
            crate::state::rebuild_and_emit_live_stack(app, state).await;
            Ok(list)
        }
        Err(error) => {
            let language = state.settings.lock().await.get().language;
            Err(localized_reminder_error(error, &language))
        }
    }
}

#[tauri::command]
pub(crate) async fn calendar_add_meeting(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    title: String,
    start_at: i64,
    end_at: i64,
    join_url: Option<String>,
) -> Result<Vec<CalendarMeeting>, String> {
    let result = {
        let mut wc = state.weather_cal.lock().await;
        wc.add_local_meeting(title, start_at, end_at, join_url)
    };
    publish_calendar_change(&app, &state, result).await
}

#[tauri::command]
pub(crate) async fn calendar_add_natural_reminder(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    text: String,
) -> Result<Vec<CalendarMeeting>, String> {
    let result = match parse_natural_reminder(&text, Local::now()) {
        Ok((title, start, end)) => state.weather_cal.lock().await
            .add_local_meeting(title, start, end, None),
        Err(error) => Err(error),
    };
    publish_calendar_change(&app, &state, result).await
}

#[tauri::command]
pub(crate) async fn calendar_snooze_meeting(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
    minutes: i64,
) -> Result<Vec<CalendarMeeting>, String> {
    let result = state.weather_cal.lock().await.snooze_meeting(&id, minutes);
    publish_calendar_change(&app, &state, result).await
}

#[tauri::command]
pub(crate) async fn calendar_remove_meeting(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<Vec<CalendarMeeting>, String> {
    let list = {
        let mut wc = state.weather_cal.lock().await;
        wc.remove_meeting(&id)
    };
    let _ = app.emit("meetings-update", &list);
    crate::state::rebuild_and_emit_live_stack(&app, &state).await;
    Ok(list)
}

#[tauri::command]
pub(crate) async fn capture_screen_for_editor(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<ScreenshotCaptureResult, String> {
    let was_visible = app
        .get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(true);
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    tokio::time::sleep(std::time::Duration::from_millis(140)).await;

    let exports_dir = state.data_dir.join("exports");
    let _ = std::fs::create_dir_all(&exports_dir);
    let out_path = exports_dir.join(format!("editor_{}.png", Utc::now().timestamp_millis()));
    let out_clone = out_path.clone();
    let cap_res = tokio::task::spawn_blocking(move || platform::capture_screen_png(&out_clone))
        .await
        .map_err(|e| e.to_string())?;

    if was_visible && !state.manual_hidden.load(Ordering::SeqCst) {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.show();
        }
    }

    let (width, height) = cap_res?;
    let path_for_b64 = out_path.clone();
    let data_url = tokio::task::spawn_blocking(move || {
        ocr_and_capture::encode_file_as_data_url(&path_for_b64)
    })
    .await
    .map_err(|e| e.to_string())??;
    let file_path = out_path.to_string_lossy().to_string();
    state
        .push_log(&app, "ipc", format!("Chụp màn hình vào Studio ({width}x{height})"))
        .await;
    Ok(ScreenshotCaptureResult {
        file_path,
        data_url,
        width,
        height,
    })
}

#[tauri::command]
pub(crate) async fn save_annotated_png(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    data_url: String,
) -> Result<String, String> {
    let dir = state.data_dir.clone();
    let path_str = tokio::task::spawn_blocking(move || {
        ocr_and_capture::save_data_url_png(&dir, &data_url)
    })
    .await
    .map_err(|e| e.to_string())??;
    platform::reveal_in_file_manager(&path_str);
    state
        .push_log(&app, "ipc", format!("Lưu ảnh chỉnh sửa -> {path_str}"))
        .await;
    Ok(path_str)
}

#[tauri::command]
pub(crate) async fn run_ocr_data_url(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    data_url: String,
) -> Result<String, String> {
    let tmp_path = std::env::temp_dir().join(format!(
        "axiom_ocr_{}.png",
        Utc::now().timestamp_millis()
    ));
    let tmp_clone = tmp_path.clone();
    let text = tokio::task::spawn_blocking(move || {
        let b64 = data_url
            .split_once(',')
            .map(|(_, r)| r)
            .unwrap_or(&data_url);
        let bytes = base64_util::base64_decode(b64)?;
        std::fs::write(&tmp_clone, bytes).map_err(|e| e.to_string())?;
        let res = ocr_and_capture::run_offline_ocr_png(&tmp_clone);
        let _ = std::fs::remove_file(&tmp_clone);
        res
    })
    .await
    .map_err(|e| e.to_string())??;

    state
        .push_log(&app, "ipc", format!("OCR Offline trích xuất {} ký tự", text.chars().count()))
        .await;
    Ok(text)
}

#[tauri::command]
pub(crate) async fn lan_share_start(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    file_path: String,
) -> Result<LanShareSession, String> {
    let session = {
        let mut lan = state.lan_drop.lock().await;
        lan.start(file_path).await?
    };
    let _ = app.emit("lan-share-update", &session);
    crate::state::rebuild_and_emit_live_stack(&app, &state).await;
    state
        .push_log(&app, "ipc", format!("LAN Drop đang chia sẻ: {}", session.url))
        .await;
    Ok(session)
}

#[tauri::command]
pub(crate) async fn lan_share_stop(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<LanShareSession, String> {
    let session = {
        let mut lan = state.lan_drop.lock().await;
        lan.stop()
    };
    let _ = app.emit("lan-share-update", &session);
    crate::state::rebuild_and_emit_live_stack(&app, &state).await;
    state.push_log(&app, "ipc", "Đã dừng LAN Drop".into()).await;
    Ok(session)
}

#[tauri::command]
pub(crate) async fn dev_list_ports() -> Result<Vec<ListeningPortInfo>, String> {
    tokio::task::spawn_blocking(dev_radar::list_listening_ports)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn dev_kill_pid(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    pid: u32,
) -> Result<bool, String> {
    let ok = tokio::task::spawn_blocking(move || dev_radar::kill_pid(pid))
        .await
        .map_err(|e| e.to_string())?;
    state
        .push_log(
            &app,
            "system",
            format!("Dev Radar kill PID {pid} -> {}", if ok { "OK" } else { "thất bại" }),
        )
        .await;
    Ok(ok)
}

#[tauri::command]
pub(crate) async fn dev_list_docker() -> Result<Vec<DockerContainerInfo>, String> {
    tokio::task::spawn_blocking(dev_radar::list_docker_containers)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn dev_docker_action(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
    action: String,
) -> Result<bool, String> {
    let id_c = id.clone();
    let act_c = action.clone();
    let ok = tokio::task::spawn_blocking(move || dev_radar::docker_action(&id_c, &act_c))
        .await
        .map_err(|e| e.to_string())?;
    state
        .push_log(
            &app,
            "system",
            format!("Docker '{action}' {id} -> {}", if ok { "OK" } else { "thất bại" }),
        )
        .await;
    Ok(ok)
}

#[tauri::command]
pub(crate) async fn companion_get_status(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<CompanionExtStatus, String> {
    let watchers_active = state.ai_monitor.lock().await.settings.monitoring_enabled;
    Ok(build_companion_status(
        watchers_active,
        app.path().resource_dir().ok().as_deref(),
    ))
}

#[tauri::command]
pub(crate) async fn companion_open_extension_dir(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<bool, String> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let Some(ext_dir) = ai_session_watcher::find_bundled_extension_dir(
        exe_dir.as_deref(),
        app.path().resource_dir().ok().as_deref(),
    )
    else {
        return Err("Không tìm thấy thư mục extensions/axiom-youtube-sync đi kèm".into());
    };
    let dir_str = ext_dir.to_string_lossy().to_string();
    let ok = tokio::task::spawn_blocking(move || platform::open_path(&dir_str))
        .await
        .unwrap_or(false);
    state
        .push_log(&app, "ipc", format!("Mở thư mục Extension đi kèm -> {}", if ok { "OK" } else { "thất bại" }))
        .await;
    Ok(ok)
}

#[tauri::command]
pub(crate) async fn download_and_launch_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    url: Option<String>,
) -> Result<String, String> {
    let out = voice_memo::download_release_installer(&state.data_dir, url).await?;
    let out_c = out.clone();
    let _ = tokio::task::spawn_blocking(move || platform::open_path(&out_c)).await;
    state
        .push_log(&app, "system", format!("Cập nhật v3.1.0: mở {out}"))
        .await;
    Ok(out)
}

#[tauri::command]
pub(crate) async fn voice_memo_save(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    title: String,
    bytes: Vec<u8>,
    duration_sec: f64,
) -> Result<Vec<VoiceMemoEntry>, String> {
    let list = {
        let mut vm = state.voice_memos.lock().await;
        vm.save(title, bytes, duration_sec)?
    };
    let _ = app.emit("voice-memos-update", &list);
    state
        .push_log(&app, "ipc", format!("Lưu ghi âm mới (tổng {} bản)", list.len()))
        .await;
    Ok(list)
}

#[tauri::command]
pub(crate) async fn voice_memo_delete(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<Vec<VoiceMemoEntry>, String> {
    let list = {
        let mut vm = state.voice_memos.lock().await;
        vm.delete(&id)
    };
    let _ = app.emit("voice-memos-update", &list);
    Ok(list)
}

#[tauri::command]
pub(crate) async fn voice_memo_reveal(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<bool, String> {
    let path_opt = state.voice_memos.lock().await.file_path_of(&id);
    Ok(path_opt
        .map(|p| platform::reveal_in_file_manager(&p))
        .unwrap_or(false))
}
