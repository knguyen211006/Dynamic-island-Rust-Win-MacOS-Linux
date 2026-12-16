use crate::{state::AppState, models::{DisplayInfo,AppSettings}};
use tauri::{AppHandle,Emitter,Manager,WindowEvent,PhysicalPosition};
use std::sync::Arc;
pub(crate) fn build_displays_list(app: &AppHandle, active_index: usize) -> Vec<DisplayInfo> {
    let Some(win) = app.get_webview_window("main") else {
        return Vec::new();
    };
    let primary = win.primary_monitor().ok().flatten();
    let monitors = win.available_monitors().unwrap_or_default();
    let clamped_active = if monitors.is_empty() {
        0
    } else {
        active_index.min(monitors.len() - 1)
    };
    monitors
        .into_iter()
        .enumerate()
        .map(|(index, m)| {
            let pos = m.position();
            let size = m.size();
            let is_primary = primary
                .as_ref()
                .map(|p| {
                    p.position().x == pos.x
                        && p.position().y == pos.y
                        && p.size().width == size.width
                        && p.size().height == size.height
                })
                .unwrap_or(index == 0);
            let raw_name = m
                .name()
                .map(|s| s.trim_start_matches(r"\\.\").to_string())
                .unwrap_or_else(|| format!("Display {}", index + 1));
            DisplayInfo {
                index,
                name: if raw_name.is_empty() {
                    format!("Display {}", index + 1)
                } else {
                    raw_name
                },
                width: size.width,
                height: size.height,
                x: pos.x,
                y: pos.y,
                is_primary,
                is_active: index == clamped_active,
            }
        })
        .collect()
}

pub(crate) fn apply_island_position(app: &AppHandle, settings: &AppSettings) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let monitors = win.available_monitors().unwrap_or_default();
    let target = monitors
        .get(settings.active_monitor_index)
        .cloned()
        .or_else(|| win.primary_monitor().ok().flatten())
        .or_else(|| monitors.into_iter().next());

    if let Some(monitor) = target {
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
        let win_size = win.outer_size().unwrap_or(tauri::PhysicalSize::new(860, 500));
        let x = match settings.position.as_str() {
            "left" => mon_pos.x,
            "right" => mon_pos.x + (mon_size.width as i32 - win_size.width as i32),
            _ => mon_pos.x + ((mon_size.width as i32 - win_size.width as i32) / 2),
        };
        let y = mon_pos.y;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
}

pub(crate) fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    // Closing Monitor window hides it to tray instead of killing the floating Island
    if window.label() == "monitor" {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = window.hide();
        }
    } else if window.label().starts_with("pin-") {
        if let WindowEvent::Destroyed = event {
            let pin_id = window.label().to_string();
            let app_handle = window.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Some(state) = app_handle.try_state::<Arc<AppState>>() {
                    state.pinned_images.lock().await.remove(&pin_id);
                }
            });
        }
    } else if window.label() == "main" {
        if let WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
            let path_strings: Vec<String> = paths
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect();
            if !path_strings.is_empty() {
                let app_handle = window.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let state = app_handle.state::<Arc<AppState>>();
                    let (added, list) = {
                        let mut svc = state.shelf.lock().await;
                        let added = svc.add_paths(path_strings.clone());
                        (added, svc.list())
                    };
                    let _ = app_handle.emit("shelf-update", &list);
                    let _ = app_handle.emit(
                        "shelf-dropped",
                        serde_json::json!({
                            "count": added,
                            "paths": path_strings,
                        }),
                    );
                    state
                        .push_log(
                            &app_handle,
                            "ipc",
                            format!("Kéo thả OS vào Kệ tệp: thêm {added} mục (tổng {} đường dẫn)", path_strings.len()),
                        )
                        .await;
                });
            }
        }
    }
}
