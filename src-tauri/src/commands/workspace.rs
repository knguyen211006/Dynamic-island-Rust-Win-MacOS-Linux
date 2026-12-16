use crate::{models::*, platform, state::AppState};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use crate::services::{clipboard, shelf::converter};
use std::path::Path;
// ===== NOTES COMMANDS =====
#[tauri::command]
pub(crate) async fn notes_create(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    title: Option<String>,
    content: Option<String>,
) -> Result<String, String> {
    let (id, list) = {
        let mut svc = state.notes.lock().await;
        let created = svc.create(title, content);
        (created.id, svc.list())
    };
    let _ = app.emit("notes-update", &list);
    state.push_log(&app, "ipc", format!("Tạo ghi chú mới ({id})")).await;
    Ok(id)
}

#[tauri::command]
pub(crate) async fn notes_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
    title: String,
    content: String,
) -> Result<bool, String> {
    let (ok, list) = {
        let mut svc = state.notes.lock().await;
        let ok = svc.update(&id, title, content);
        (ok, svc.list())
    };
    let _ = app.emit("notes-update", &list);
    Ok(ok)
}

#[tauri::command]
pub(crate) async fn notes_toggle_pin(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<bool, String> {
    let (ok, list) = {
        let mut svc = state.notes.lock().await;
        let ok = svc.toggle_pin(&id);
        (ok, svc.list())
    };
    let _ = app.emit("notes-update", &list);
    Ok(ok)
}

#[tauri::command]
pub(crate) async fn notes_delete(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<bool, String> {
    let (ok, list) = {
        let mut svc = state.notes.lock().await;
        let ok = svc.delete(&id);
        (ok, svc.list())
    };
    let _ = app.emit("notes-update", &list);
    Ok(ok)
}

#[tauri::command]
pub(crate) async fn notes_export_md(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<String, String> {
    let path = {
        let svc = state.notes.lock().await;
        svc.export_markdown(&id)?
    };
    platform::reveal_in_file_manager(&path);
    state.push_log(&app, "ipc", format!("Xuất Markdown -> {path}")).await;
    Ok(path)
}

// ===== FILE SHELF COMMANDS =====
#[tauri::command]
pub(crate) async fn shelf_add_paths(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    paths: Vec<String>,
) -> Result<usize, String> {
    let (added, list) = {
        let mut svc = state.shelf.lock().await;
        let added = svc.add_paths(paths);
        (added, svc.list())
    };
    let _ = app.emit("shelf-update", &list);
    if added > 0 {
        state.push_log(&app, "ipc", format!("Thêm {added} tệp vào Kệ tệp")).await;
    }
    Ok(added)
}

#[tauri::command]
pub(crate) async fn shelf_open(path: String) -> Result<bool, String> {
    Ok(platform::open_path(&path))
}

#[tauri::command]
pub(crate) async fn shelf_reveal(path: String) -> Result<bool, String> {
    Ok(platform::reveal_in_file_manager(&path))
}

#[tauri::command]
pub(crate) async fn shelf_remove(app: AppHandle, state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    let list = {
        let mut svc = state.shelf.lock().await;
        svc.remove(&id);
        svc.list()
    };
    let _ = app.emit("shelf-update", &list);
    Ok(())
}

#[tauri::command]
pub(crate) async fn shelf_clear(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let list = {
        let mut svc = state.shelf.lock().await;
        svc.clear();
        svc.list()
    };
    let _ = app.emit("shelf-update", &list);
    Ok(())
}

#[tauri::command]
pub(crate) async fn shelf_copy_file(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<bool, String> {
    let copied = tokio::task::spawn_blocking(move || platform::copy_files_to_clipboard(&[path]))
        .await.map_err(|e| e.to_string())?;
    if copied {
        state.push_log(&app, "ipc", "shelf_copy_file".into()).await;
    }
    Ok(copied)
}

#[tauri::command]
pub(crate) async fn shelf_start_drag(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<String, String> {
    let outcome = tokio::task::spawn_blocking(move || platform::start_outbound_file_drag(&path))
        .await.map_err(|e| e.to_string())??;
    state.push_log(&app, "ipc", format!("shelf_start_drag {outcome}")).await;
    Ok(outcome)
}

#[tauri::command]
pub(crate) async fn shelf_read_file_data_url(path: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || converter::read_file_data_url(Path::new(&path)))
        .await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn shelf_save_converted_file(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    source_path: String,
    target_ext: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    let state = state.inner().clone();
    let (path, list) = tokio::task::spawn_blocking(move || {
        let path = converter::save_converted_file(
            &state.data_dir, Path::new(&source_path), &target_ext, &bytes,
        )?;
        let mut shelf = state.shelf.blocking_lock();
        shelf.add_paths(vec![path.clone()]);
        Ok::<_, String>((path, shelf.list()))
    }).await.map_err(|e| e.to_string())??;
    let _ = app.emit("shelf-update", &list);
    Ok(path)
}

// ===== CLIPBOARD COMMANDS =====
#[tauri::command]
pub(crate) async fn clip_copy_item(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<bool, String> {
    let item = state.clipboard.lock().await.get(&id);
    if let Some(item) = item {
        let ok = tokio::task::spawn_blocking(move || clipboard::restore(item))
            .await
            .unwrap_or(false);
        if ok {
            state.push_log(&app, "ipc", "Đã chép mục Clipboard vào bộ nhớ tạm OS".into()).await;
        }
        return Ok(ok);
    }
    Ok(false)
}

#[tauri::command]
pub(crate) async fn write_clipboard_text(text: String) -> Result<bool, String> {
    let ok = tokio::task::spawn_blocking(move || clipboard::write_os_clipboard_text(&text))
        .await
        .unwrap_or(false);
    Ok(ok)
}

#[tauri::command]
pub(crate) async fn clip_toggle_pin(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<(), String> {
    let list = {
        let mut svc = state.clipboard.lock().await;
        svc.toggle_pin(&id);
        svc.list()
    };
    let _ = app.emit("clipboard-update", &list);
    Ok(())
}

#[tauri::command]
pub(crate) async fn clip_remove(app: AppHandle, state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    let list = {
        let mut svc = state.clipboard.lock().await;
        svc.remove(&id);
        svc.list()
    };
    let _ = app.emit("clipboard-update", &list);
    Ok(())
}

#[tauri::command]
pub(crate) async fn clip_clear(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let list = {
        let mut svc = state.clipboard.lock().await;
        svc.clear_unpinned();
        svc.list()
    };
    let _ = app.emit("clipboard-update", &list);
    Ok(())
}

// ===== LIFE HUB & SETTINGS & EXPORTS =====
#[tauri::command]
pub(crate) async fn life_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    life: LifeDataState,
) -> Result<(), String> {
    let saved = state.life.lock().await.update(life);
    let _ = app.emit("life-update", &saved);
    Ok(())
}

