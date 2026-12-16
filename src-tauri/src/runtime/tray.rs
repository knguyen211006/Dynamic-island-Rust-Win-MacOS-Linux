use crate::state::AppState;
use std::sync::{Arc,atomic::Ordering};
use tauri::{AppHandle,Emitter,Manager};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
pub(crate) fn mark_manual_shown(app: &AppHandle) {
    if let Some(state) = app.try_state::<Arc<AppState>>() {
        state.manual_hidden.store(false, Ordering::SeqCst);
        state.fullscreen_hidden.store(false, Ordering::SeqCst);
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
    }
}

fn toggle_visibility_sync(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        if win.is_visible().unwrap_or(true) {
            if let Some(state) = app.try_state::<Arc<AppState>>() {
                state.manual_hidden.store(true, Ordering::SeqCst);
                state.fullscreen_hidden.store(false, Ordering::SeqCst);
            }
            let _ = win.hide();
        } else {
            if let Some(state) = app.try_state::<Arc<AppState>>() {
                state.manual_hidden.store(false, Ordering::SeqCst);
                state.fullscreen_hidden.store(false, Ordering::SeqCst);
            }
            let _ = win.show();
        }
    }
}

pub(crate) fn setup_tray_and_shortcuts(app: &AppHandle) {
    // 1. System Tray Icon with right-click menu
    if let (Ok(item_toggle), Ok(item_expand), Ok(item_monitor), Ok(item_quit)) = (
        MenuItem::with_id(app, "toggle_vis", "Hiện / Ẩn thanh Island (Ctrl+Shift+I / Ctrl+Alt+I)", true, None::<&str>),
        MenuItem::with_id(app, "toggle_exp", "Mở rộng / Thu gọn (Ctrl+Shift+Space)", true, None::<&str>),
        MenuItem::with_id(app, "open_mon", "Mở Màn hình theo dõi", true, None::<&str>),
        MenuItem::with_id(app, "quit_app", "Thoát Axiom Island Rust", true, None::<&str>),
    ) {
        if let Ok(menu) = Menu::with_items(app, &[&item_toggle, &item_expand, &item_monitor, &item_quit]) {
            let mut builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Axiom Island Rust (Tauri v2)")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle_vis" => toggle_visibility_sync(app),
                    "toggle_exp" => {
                        mark_manual_shown(app);
                        let _ = app.emit("island-toggle-expand", ());
                    }
                    "open_mon" => {
                        if let Some(win) = app.get_webview_window("monitor") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                    "quit_app" => {
                        crate::platform::cleanup_caffeine();
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        mark_manual_shown(app);
                        let _ = app.emit("island-toggle-expand", ());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
            let _ = builder.build(app);
        }
    }

    // 2. Global Shortcuts (matching Electron v1.3.0 + Alt fallbacks when both run side-by-side)
    let gs = app.global_shortcut();
    let _ = gs.on_shortcut("CommandOrControl+Shift+I", |app, _sc, ev| {
        if ev.state() == ShortcutState::Pressed {
            toggle_visibility_sync(app);
        }
    });
    let _ = gs.on_shortcut("CommandOrControl+Alt+I", |app, _sc, ev| {
        if ev.state() == ShortcutState::Pressed {
            toggle_visibility_sync(app);
        }
    });
    let _ = gs.on_shortcut("CommandOrControl+Shift+Space", |app, _sc, ev| {
        if ev.state() == ShortcutState::Pressed {
            mark_manual_shown(app);
            let _ = app.emit("island-toggle-expand", ());
        }
    });
    let _ = gs.on_shortcut("CommandOrControl+Alt+Space", |app, _sc, ev| {
        if ev.state() == ShortcutState::Pressed {
            mark_manual_shown(app);
            let _ = app.emit("island-toggle-expand", ());
        }
    });
    let _ = gs.on_shortcut("CommandOrControl+Shift+V", |app, _sc, ev| {
        if ev.state() == ShortcutState::Pressed {
            mark_manual_shown(app);
            let _ = app.emit("island-open-clipboard", ());
        }
    });
    let _ = gs.on_shortcut("CommandOrControl+Alt+K", |app, _sc, ev| {
        if ev.state() == ShortcutState::Pressed {
            mark_manual_shown(app);
            let _ = app.emit("island-open-command-palette", ());
        }
    });
}

