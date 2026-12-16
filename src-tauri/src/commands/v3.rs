use crate::{models::*, platform, services::{macros, timer}, state::{AppState, rebuild_and_emit_live_stack}};
use super::{system, utilities, workspace};
use chrono::Utc;
use std::sync::Arc;
use tauri::{AppHandle, State, Manager, Emitter};

fn open_url(raw: &str) -> Result<(), String> {
    let url = reqwest::Url::parse(raw.trim()).map_err(|e| e.to_string())?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err("invalid_url".into());
    }
    platform::open_path(url.as_str()).then_some(()).ok_or_else(|| "open_failed".into())
}

#[tauri::command]
pub async fn smart_clip_dismiss(app: AppHandle, state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    let mut slot = state.smart_clipboard.lock().await;
    if slot.as_ref().is_some_and(|c| c.id == id) {
        *slot = None;
        let _ = app.emit("smart-clipboard-update", &*slot);
        drop(slot);
        rebuild_and_emit_live_stack(&app, &state).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn smart_clip_execute(app: AppHandle, state: State<'_, Arc<AppState>>, id: String, action: String) -> Result<String, String> {
    let card = state.smart_clipboard.lock().await.as_ref()
        .filter(|c| c.id == id && c.expires_at > Utc::now().timestamp_millis())
        .cloned().ok_or("card_unavailable")?;
    let raw = card.raw_value;
    match action.as_str() {
        "copy_formatted" | "copy_raw" => {
            let value = if action == "copy_formatted" { card.formatted_value.unwrap_or(raw) } else { raw };
            if !workspace::write_clipboard_text(value).await? { return Err("copy_failed".into()); }
        }
        "open_url" => open_url(&raw)?,
        "add_shelf" if card.kind == "file_path" => {
            if workspace::shelf_add_paths(app.clone(), state.clone(), vec![raw]).await? == 0 { return Err("file_not_added".into()); }
        }
        "reveal_file" if card.kind == "file_path" => {
            if !platform::reveal_in_file_manager(&raw) { return Err("reveal_failed".into()); }
        }
        "save_note" => { workspace::notes_create(app.clone(), state.clone(), None, Some(raw)).await?; }
        _ => return Err("invalid_action".into()),
    }
    smart_clip_dismiss(app, state, id).await?;
    Ok(action)
}

#[tauri::command]
pub async fn pomodoro_control(app: AppHandle, state: State<'_, Arc<AppState>>, action: String, minutes: Option<u32>) -> Result<PomodoroState, String> {
    if !matches!(action.as_str(), "start" | "pause" | "reset" | "toggle") { return Err("invalid_action".into()); }
    let snapshot = {
        let mut timer = state.pomodoro.lock().await;
        timer::control_pomodoro(&mut timer, &action, minutes, Utc::now().timestamp_millis());
        let _ = app.emit("pomodoro-update", &*timer);
        timer.clone()
    };
    rebuild_and_emit_live_stack(&app, &state).await;
    Ok(snapshot)
}

#[tauri::command]
pub async fn macro_list(state: State<'_, Arc<AppState>>) -> Result<Vec<WorkflowMacro>, String> {
    Ok(state.macros.lock().await.clone())
}

#[tauri::command]
pub async fn macro_save(app: AppHandle, state: State<'_, Arc<AppState>>, macro_item: WorkflowMacro) -> Result<Vec<WorkflowMacro>, String> {
    let list = macros::save_macro(&state.data_dir, &mut *state.macros.lock().await, macro_item)?;
    let _ = app.emit("macros-update", &list);
    Ok(list)
}

#[tauri::command]
pub async fn macro_delete(app: AppHandle, state: State<'_, Arc<AppState>>, id: String) -> Result<Vec<WorkflowMacro>, String> {
    let list = macros::delete_macro(&state.data_dir, &mut *state.macros.lock().await, &id)?;
    let _ = app.emit("macros-update", &list);
    Ok(list)
}

#[tauri::command]
pub async fn live_stack_dismiss(app: AppHandle, state: State<'_, Arc<AppState>>, id: String) -> Result<Vec<LiveActivityCard>, String> {
    state.dismissed_stack_ids.lock().await.insert(id);
    Ok(rebuild_and_emit_live_stack(&app, &state).await)
}

#[tauri::command]
pub async fn macro_run(app: AppHandle, state: State<'_, Arc<AppState>>, id: String) -> Result<String, String> {
    execute_macro_by_id_or_name(&app, &state, &id).await.map(|(id, _)| id)
}

async fn media_step(send: impl FnOnce() -> bool + Send + 'static) -> Result<(), String> {
    if !tokio::task::spawn_blocking(send).await.map_err(|e| e.to_string())? {
        eprintln!("Macro continuing without an available media player");
    }
    Ok(())
}

#[tokio::test]
async fn missing_player_does_not_abort_macro() {
    assert!(media_step(|| false).await.is_ok());
}

pub async fn execute_macro_by_id_or_name(app: &AppHandle, state: &AppState, query: &str) -> Result<(String, usize), String> {
    use MacroStep::*;
    let query = query.trim();
    let item = {
        let list = state.macros.lock().await;
        list.iter().find(|m| m.id == query)
            .or_else(|| list.iter().find(|m| m.name.to_lowercase() == query.to_lowercase()))
            .cloned().ok_or("macro_not_found")?
    };
    let count = item.steps.len();
    let managed = app.state::<Arc<AppState>>();
    for step in item.steps {
        match step {
            SetCaffeine(on) => { system::set_caffeine(app.clone(), managed.clone(), on).await?; }
            SetHideFromCapture(on) => { system::set_hide_from_capture(app.clone(), managed.clone(), on).await?; }
            SetZenMode(on) => { system::set_zen_mode(app.clone(), managed.clone(), on).await?; }
            MediaCommand(cmd) => {
                media_step(move || platform::send_media_command(&cmd)).await?;
            }
            StartPomodoro(min) => { pomodoro_control(app.clone(), managed.clone(), "start".into(), Some(min)).await?; }
            StopPomodoro => { pomodoro_control(app.clone(), managed.clone(), "reset".into(), None).await?; }
            OpenUrl(url) => open_url(&url)?,
            SwitchTab(tab) => app.emit("switch-tab", tab).map_err(|e| e.to_string())?,
            CaptureOcrToNote => {
                let shot = utilities::capture_screen_for_editor(app.clone(), managed.clone()).await?;
                let text = utilities::run_ocr_data_url(app.clone(), managed.clone(), shot.data_url).await?;
                workspace::notes_create(app.clone(), managed.clone(), None, Some(text)).await?;
            }
            DelayMs(ms) => tokio::time::sleep(std::time::Duration::from_millis(ms.min(5000))).await,
        }
    }
    rebuild_and_emit_live_stack(app, state).await;
    Ok((item.id, count))
}
