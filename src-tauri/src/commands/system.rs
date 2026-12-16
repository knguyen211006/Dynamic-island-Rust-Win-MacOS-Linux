use crate::{models::*, platform, state::AppState};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use crate::{services::{self,control_center},runtime::window_events::{apply_island_position,build_displays_list}};
use std::sync::atomic::Ordering;
use tauri::{Manager,WebviewUrl,WebviewWindowBuilder};
// ===== v2.1 CONTROL CENTER & UPDATER COMMANDS =====

#[tauri::command]
pub(crate) async fn get_control_center_state(
    state: State<'_, Arc<AppState>>,
) -> Result<ControlCenterState, String> {
    if let Ok((vol, outputs, battery, br)) =
        tokio::task::spawn_blocking(control_center::sample_fast_os).await
    {
        let mut cc = state.control_center.lock().await;
        cc.apply_fast_sample(vol, outputs, battery, br);
        return Ok(cc.snapshot());
    }
    Ok(state.control_center.lock().await.snapshot())
}

#[tauri::command]
pub(crate) async fn set_volume(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    percent: u8,
) -> Result<ControlCenterState, String> {
    let clamped = percent.min(100);
    let ok = tokio::task::spawn_blocking(move || platform::set_volume(clamped))
        .await
        .unwrap_or(false);
    let snap = {
        let mut cc = state.control_center.lock().await;
        if ok {
            cc.update_volume(clamped, clamped > 0)
        } else {
            cc.snapshot()
        }
    };
    let _ = app.emit("control-center-update", &snap);
    Ok(snap)
}

#[tauri::command]
pub(crate) async fn toggle_mute(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<ControlCenterState, String> {
    let next_muted = tokio::task::spawn_blocking(platform::toggle_mute)
        .await
        .unwrap_or(None);
    let snap = {
        let mut cc = state.control_center.lock().await;
        if let Some(m) = next_muted {
            cc.update_muted(m)
        } else {
            cc.snapshot()
        }
    };
    let _ = app.emit("control-center-update", &snap);
    Ok(snap)
}

#[tauri::command]
pub(crate) async fn set_audio_output(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    device_id: String,
) -> Result<ControlCenterState, String> {
    let id_clone = device_id.clone();
    let (ok, outputs, vol) = tokio::task::spawn_blocking(move || {
        let ok = platform::set_audio_output(&id_clone);
        let outputs = platform::list_audio_outputs();
        let vol = platform::get_volume();
        (ok, outputs, vol)
    })
    .await
    .unwrap_or((false, Vec::new(), None));
    let snap = {
        let mut cc = state.control_center.lock().await;
        cc.update_outputs(outputs);
        if let Some((v, m)) = vol {
            cc.update_volume(v, !m);
            cc.update_muted(m);
        }
        cc.snapshot()
    };
    let _ = app.emit("control-center-update", &snap);
    state
        .push_log(
            &app,
            "system",
            format!(
                "Chuyển đầu ra âm thanh -> {}",
                if ok { "OK" } else { "không hỗ trợ chuyển trực tiếp" }
            ),
        )
        .await;
    Ok(snap)
}

#[tauri::command]
pub(crate) async fn set_brightness(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    percent: u8,
) -> Result<ControlCenterState, String> {
    let clamped = percent.min(100);
    let ok = tokio::task::spawn_blocking(move || platform::set_brightness(clamped))
        .await
        .unwrap_or(false);
    let snap = {
        let mut cc = state.control_center.lock().await;
        if ok {
            cc.update_brightness(clamped)
        } else {
            cc.snapshot()
        }
    };
    let _ = app.emit("control-center-update", &snap);
    Ok(snap)
}

#[tauri::command]
pub(crate) async fn set_caffeine(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    enable: bool,
) -> Result<ControlCenterState, String> {
    let snap = state.control_center.lock().await.set_caffeine(enable);
    let _ = app.emit("control-center-update", &snap);
    state
        .push_log(
            &app,
            "system",
            format!("Caffeine (Giữ màn hình sáng) -> {}", if snap.caffeine_active { "BẬT" } else { "TẮT" }),
        )
        .await;
    Ok(snap)
}

#[tauri::command]
pub(crate) async fn set_hide_from_capture(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    enable: bool,
) -> Result<ControlCenterState, String> {
    let applied = if let Some(win) = app.get_webview_window("main") {
        win.set_content_protected(enable).is_ok()
    } else {
        false
    };
    let snap = {
        let mut cc = state.control_center.lock().await;
        if applied {
            cc.set_hide_from_capture(enable)
        } else {
            cc.snapshot()
        }
    };
    let _ = app.emit("control-center-update", &snap);
    state
        .push_log(
            &app,
            "system",
            format!("Ẩn khi quay/chia sẻ màn hình -> {}", if snap.hide_from_capture { "BẬT" } else { "TẮT" }),
        )
        .await;
    Ok(snap)
}

#[tauri::command]
pub(crate) async fn set_zen_mode(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    enable: bool,
) -> Result<ControlCenterState, String> {
    let snap = state.control_center.lock().await.set_zen_mode(enable);
    crate::state::rebuild_and_emit_live_stack(&app, &state).await;
    let _ = app.emit("control-center-update", &snap);
    state
        .push_log(
            &app,
            "system",
            format!("Chế độ Zen (ẩn thông báo nổi) -> {}", if snap.zen_mode { "BẬT" } else { "TẮT" }),
        )
        .await;
    Ok(snap)
}

#[tauri::command]
pub(crate) async fn open_os_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    section: String,
) -> Result<bool, String> {
    let sec = section.clone();
    let ok = tokio::task::spawn_blocking(move || platform::open_os_settings(&sec))
        .await
        .unwrap_or(false);
    state
        .push_log(&app, "ipc", format!("Mở cài đặt hệ thống '{section}' -> {}", if ok { "OK" } else { "thất bại" }))
        .await;
    Ok(ok)
}

#[tauri::command]
pub(crate) async fn check_for_updates(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<UpdateCheckResult, String> {
    let res = services::updater::check_for_updates().await?;
    state
        .push_log(
            &app,
            "system",
            format!(
                "Kiểm tra cập nhật: hiện tại v{} | mới nhất v{} ({})",
                res.current_version,
                res.latest_version,
                if res.has_update { "có bản mới" } else { "mới nhất" }
            ),
        )
        .await;
    Ok(res)
}

#[tauri::command]
pub(crate) async fn open_external_url(url: String) -> Result<bool, String> {
    if !services::updater::is_safe_external_url(&url) {
        return Err("Chỉ hỗ trợ mở liên kết http:// hoặc https://".into());
    }
    let u = url.trim().to_string();
    let ok = tokio::task::spawn_blocking(move || platform::open_path(&u))
        .await
        .unwrap_or(false);
    Ok(ok)
}

// ===== v2.2.0 MULTI-MONITOR & FLOATING PIN COMMANDS =====

#[tauri::command]
pub(crate) async fn list_displays(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<DisplayInfo>, String> {
    let active_idx = state.settings.lock().await.get().active_monitor_index;
    Ok(build_displays_list(&app, active_idx))
}

#[tauri::command]
pub(crate) async fn select_display(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    index: usize,
) -> Result<Vec<DisplayInfo>, String> {
    let displays = build_displays_list(&app, index);
    let clamped = if displays.is_empty() {
        0
    } else {
        index.min(displays.len() - 1)
    };
    let saved = {
        let mut st = state.settings.lock().await;
        let mut cur = st.get();
        cur.active_monitor_index = clamped;
        st.update(cur)
    };
    apply_island_position(&app, &saved);
    let final_displays = build_displays_list(&app, saved.active_monitor_index);
    let _ = app.emit("settings-update", &saved);
    let _ = app.emit("displays-update", &final_displays);
    state
        .push_log(&app, "system", format!("Chuyển Island sang màn hình #{clamped}"))
        .await;
    Ok(final_displays)
}

#[tauri::command]
pub(crate) async fn pin_image_window(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    data_url: String,
    width: Option<u32>,
    height: Option<u32>,
) -> Result<String, String> {
    if !data_url.starts_with("data:image/") {
        return Err("Dữ liệu ảnh ghim không hợp lệ".into());
    }
    let seq = state.pin_seq.fetch_add(1, Ordering::SeqCst);
    let pin_id = format!("pin-{seq}");
    {
        let mut map = state.pinned_images.lock().await;
        map.insert(pin_id.clone(), data_url);
    }

    let w = width.unwrap_or(420).clamp(220, 960) as f64;
    let h = height.unwrap_or(300).clamp(160, 720) as f64;
    WebviewWindowBuilder::new(&app, &pin_id, WebviewUrl::App("index.html".into()))
        .title(format!("Axiom Pin #{seq}"))
        .inner_size(w, h)
        .min_inner_size(200.0, 140.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .resizable(true)
        .skip_taskbar(true)
        .shadow(true)
        .build()
        .map_err(|e| format!("Không thể tạo cửa sổ ghim: {e}"))?;

    state
        .push_log(&app, "ipc", format!("Mở cửa sổ ghim ảnh nổi ({pin_id})"))
        .await;
    Ok(pin_id)
}

#[tauri::command]
pub(crate) async fn get_pinned_image(
    state: State<'_, Arc<AppState>>,
    pin_id: String,
) -> Result<Option<String>, String> {
    Ok(state.pinned_images.lock().await.get(&pin_id).cloned())
}

