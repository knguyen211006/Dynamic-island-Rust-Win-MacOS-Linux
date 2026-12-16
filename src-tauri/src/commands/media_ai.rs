use crate::{models::*, platform, state::AppState};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use chrono::Utc;
use tauri::Manager;
#[tauri::command]
pub(crate) async fn media_command(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    command: String,
) -> Result<bool, String> {
    let cmd_clone = command.clone();
    let ok = tokio::task::spawn_blocking(move || platform::send_media_command(&cmd_clone))
        .await
        .unwrap_or(false);
    state
        .push_log(
            &app,
            "media",
            format!("SMTC '{command}' -> {}", if ok { "OK" } else { "no session" }),
        )
        .await;
    Ok(ok)
}

#[tauri::command]
pub(crate) async fn focus_app(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    app_hint: String,
    pid_hint: Option<u32>,
) -> Result<bool, String> {
    let hint_c = app_hint.clone();
    let ok = tokio::task::spawn_blocking(move || platform::focus_app_window(&hint_c, pid_hint))
        .await
        .unwrap_or(false);
    state
        .push_log(
            &app,
            "ipc",
            format!("Focus '{app_hint}' -> {}", if ok { "OK" } else { "not found" }),
        )
        .await;
    Ok(ok)
}

#[tauri::command]
pub(crate) async fn capture_screenshot(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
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
    let out_path = exports_dir.join(format!("screenshot_{}.png", Utc::now().timestamp()));
    let out_clone = out_path.clone();
    let res = tokio::task::spawn_blocking(move || platform::capture_screen_png(&out_clone))
        .await
        .map_err(|e| e.to_string())?;

    if was_visible {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.show();
        }
    }

    let (w, h) = res?;
    let path_str = out_path.to_string_lossy().to_string();
    platform::reveal_in_file_manager(&path_str);
    state
        .push_log(
            &app,
            "ipc",
            format!("Chụp màn hình gốc ({w}x{h}) -> {path_str}"),
        )
        .await;
    Ok(path_str)
}

// ===== AI MONITOR COMMANDS =====
#[tauri::command]
pub(crate) async fn ai_update_filters(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    settings: AiFilterSettings,
) -> Result<(), String> {
    let snap = {
        let mut ai = state.ai_monitor.lock().await;
        ai.settings = settings.clone();
        ai.snapshot()
    };
    let saved_app = {
        let mut st = state.settings.lock().await;
        let mut cur = st.get();
        cur.ai_filters = settings;
        st.update(cur)
    };
    let _ = app.emit("ai-monitor-update", &snap);
    let _ = app.emit("settings-update", &saved_app);
    state
        .push_log(
            &app,
            "ai",
            format!(
                "Bộ lọc AI (đã lưu đĩa): Chờ={} | Xong={} | Lỗi={} | Chuông={}",
                snap.settings.notify_waiting,
                snap.settings.notify_done,
                snap.settings.notify_error,
                snap.settings.bell_enabled
            ),
        )
        .await;
    Ok(())
}

#[tauri::command]
pub(crate) async fn ai_toggle_mute_agent(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    agent_name: String,
) -> Result<(), String> {
    let snap = {
        let mut ai = state.ai_monitor.lock().await;
        ai.toggle_mute_agent(&agent_name);
        ai.snapshot()
    };
    let saved_app = {
        let mut st = state.settings.lock().await;
        let mut cur = st.get();
        cur.ai_filters = snap.settings.clone();
        st.update(cur)
    };
    let _ = app.emit("ai-monitor-update", &snap);
    let _ = app.emit("settings-update", &saved_app);
    state
        .push_log(&app, "ai", format!("Đổi trạng thái tắt chuông cho AI '{agent_name}'"))
        .await;
    Ok(())
}

#[tauri::command]
pub(crate) async fn ai_test_alert(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    status: Option<String>,
    agent: Option<String>,
) -> Result<(), String> {
    let st = status.unwrap_or_else(|| "waiting".into());
    let ag = agent.unwrap_or_else(|| "Codex GPT-6.3 Astra".into());
    let (title, msg, actionable) = match st.as_str() {
        "done" => (
            "Hoàn tất đồng bộ Chặng 2".into(),
            "Notes, Shelf, Clipboard, Life Hub & PDF Offline đã lưu đĩa an toàn".into(),
            false,
        ),
        "error" => (
            "Cảnh báo cổng Webhook bận".into(),
            "Đã tự chuyển dự phòng để chạy song song không xung đột".into(),
            false,
        ),
        _ => (
            "Cần xác nhận từ bạn".into(),
            "Cho phép áp dụng bản vá lọc thông báo AI trên 3 hệ điều hành?".into(),
            true,
        ),
    };
    let (alert_opt, snap) = {
        let mut ai = state.ai_monitor.lock().await;
        let a = ai.ingest_webhook(WebhookAiPayload {
            agent: Some(ag),
            name: None,
            title: Some(title),
            message: Some(msg),
            subtitle: None,
            status: Some(st),
            model: Some("gpt-6.3-astra".into()),
            actionable: Some(actionable),
            category: Some("agent".into()),
        });
        (a, ai.snapshot())
    };
    let _ = app.emit("ai-monitor-update", &snap);
    crate::state::rebuild_and_emit_live_stack(&app, &state).await;
    if let Some(alert) = alert_opt {
        let _ = app.emit("ai-alert-triggered", &alert);
        state
            .push_log(&app, "ai", format!("Bắn thử Ting-Ting [{}]: {}", alert.status, alert.title))
            .await;
    } else {
        state
            .push_log(&app, "ai", "Thông báo thử bị bộ lọc chặn (đúng quy tắc filter hiện tại)".into())
            .await;
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn ai_respond_alert(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    alert_id: String,
    decision: String,
    reply_text: Option<String>,
) -> Result<(), String> {
    let snap = {
        let mut ai = state.ai_monitor.lock().await;
        ai.respond_alert(&alert_id, &decision, reply_text.clone());
        ai.snapshot()
    };
    let _ = app.emit("ai-monitor-update", &snap);
    crate::state::rebuild_and_emit_live_stack(&app, &state).await;
    state
        .push_log(
            &app,
            "ai",
            format!("Phản hồi alert {alert_id}: {decision} {}", reply_text.unwrap_or_default()),
        )
        .await;
    Ok(())
}

#[tauri::command]
pub(crate) async fn ai_dismiss_alert(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let snap = {
        let mut ai = state.ai_monitor.lock().await;
        ai.dismiss_active_alert();
        ai.snapshot()
    };
    let _ = app.emit("ai-monitor-update", &snap);
    crate::state::rebuild_and_emit_live_stack(&app, &state).await;
    Ok(())
}

