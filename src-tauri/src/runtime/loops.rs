use crate::{models::WebhookAiPayload,platform,services::{self,control_center,clipboard},state::AppState};
use chrono::Utc;
use crate::state::rebuild_and_emit_live_stack;
use std::collections::HashSet;
use std::time::{Duration, Instant};
use std::sync::{Arc,atomic::Ordering};
use tauri::{AppHandle,Emitter,Manager};

pub fn adaptive_hit_test_interval_ms(is_visible: bool, expanded: bool, dist_px: Option<f64>) -> u64 {
    if expanded { return 45; }
    if !is_visible { return 350; }
    match dist_px {
        None => 500,
        Some(d) if d < 40.0 => 35,
        Some(d) if d <= 200.0 => 120,
        Some(_) => 350,
    }
}

#[cfg(test)]
mod tests {
    use super::adaptive_hit_test_interval_ms as interval;

    #[test]
    fn visibility_and_expansion_take_priority() {
        assert_eq!(interval(false, true, None), 45);
        assert_eq!(interval(true, true, Some(0.0)), 45);
        assert_eq!(interval(false, false, None), 350);
        assert_eq!(interval(true, false, None), 500);
    }

    #[test]
    fn distance_thresholds() {
        for (d, ms) in [(39.9, 35), (40.0, 120), (200.0, 120), (200.1, 350)] {
            assert_eq!(interval(true, false, Some(d)), ms);
        }
    }
}

fn island_monitor_rect(app: &AppHandle) -> Option<(i32, i32, u32, u32)> {
    let monitor = app.get_webview_window("main")?.current_monitor().ok()??;
    // macOS Accessibility reports global coordinates in points.
    #[cfg(target_os = "macos")]
    let (pos, size) = (
        monitor.position().to_logical::<i32>(monitor.scale_factor()),
        monitor.size().to_logical::<u32>(monitor.scale_factor()),
    );
    #[cfg(not(target_os = "macos"))]
    let (pos, size) = (monitor.position(), monitor.size());
    Some((pos.x, pos.y, size.width, size.height))
}

async fn emit_due_reminders(app: &AppHandle, state: &AppState, notified: &mut HashSet<String>) {
    // During cold start the telemetry loop runs before the WebView can receive events.
    if !state.main_snapshot_requested.load(Ordering::Acquire) {
        return;
    }
    let due = state.weather_cal.lock().await.take_due_meetings(
        Utc::now().timestamp_millis(),
        notified,
    );
    if due.is_empty() {
        return;
    }
    for meeting in due {
        let _ = app.emit("reminder-due", &meeting);
    }
    if !state.control_center.lock().await.snapshot().zen_mode {
        let _ = app.emit("island-set-mode", "compact");
    }
    rebuild_and_emit_live_stack(app, state).await;
}

pub(crate) fn start(handle: AppHandle, state: Arc<AppState>) {
    // Start native Rust HTTP webhook server
    let h_web = handle.clone();
    let s_web = state.clone();
    tauri::async_runtime::spawn(async move {
        services::webhook::start_webhook_server(h_web, s_web).await;
    });

    let app = handle.clone();
    let timer_state = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut ticks = tokio::time::interval(Duration::from_secs(1));
        ticks.tick().await;
        loop {
            ticks.tick().await;
            let mut timer = timer_state.pomodoro.lock().await;
            if !timer.running { continue; }
            services::timer::tick_pomodoro(&mut timer, Utc::now().timestamp_millis());
            let _ = app.emit("pomodoro-update", &*timer);
            drop(timer);
            rebuild_and_emit_live_stack(&app, &timer_state).await;
        }
    });

    let app = handle.clone();
    let context_state = state.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            if let Ok(active) = tokio::task::spawn_blocking(platform::get_active_app).await {
                let next = services::context_engine::build_context_snapshot(active);
                let mut current = context_state.context.lock().await;
                let changed = current.active_app.process_name != next.active_app.process_name
                    || current.active_app.category != next.active_app.category;
                *current = next.clone();
                drop(current);
                if changed {
                    let _ = app.emit("context-update", &next);
                    rebuild_and_emit_live_stack(&app, &context_state).await;
                }
            }
            tokio::time::sleep(Duration::from_millis(1200)).await;
        }
    });

    // Background Loop 1: Telemetry + Self RAM/CPU + AI Process Scan (1000ms)
    let h_tel = handle.clone();
    let s_tel = state.clone();
    tauri::async_runtime::spawn(async move {
        s_tel
            .push_log(
                &h_tel,
                "system",
                format!(
                    "Khởi động Axiom Island Rust v3.1.0 (Dữ liệu lưu tại {})",
                    s_tel.data_dir.display()
                ),
            )
            .await;
        let mut tick_count: u64 = 0;
        let mut last_sent: Option<(Instant, f32, f32)> = None;
        let mut notified_meeting_ids: HashSet<String> = HashSet::new();
        loop {
            emit_due_reminders(&h_tel, &s_tel, &mut notified_meeting_ids).await;
            let port = *s_tel.webhook_port.lock().await;
            let (ol, lm) = if tick_count % 9 == 0 {
                services::ai_monitor::AiMonitorService::probe_local_llms(&s_tel.ai_monitor).await
            } else {
                (None, None)
            };
            let (t_snap, mut m_snap, ai_snap_opt) = {
                let mut tel = s_tel.telemetry.lock().await;
                let (t, m) = tel.sample(port);
                let ai_opt = if tick_count % 3 == 0 {
                    let mut ai = s_tel.ai_monitor.lock().await;
                    ai.scan_processes(tel.system(), ol, lm);
                    Some(ai.snapshot())
                } else {
                    None
                };
                (t, m, ai_opt)
            };

            m_snap.hit_test_interval_ms = s_tel.hit_test_interval_ms.load(Ordering::Relaxed);
            {
                *s_tel.latest_telemetry.lock().await = t_snap.clone();
                *s_tel.latest_self_metrics.lock().await = m_snap.clone();
            }

            let active = h_tel.get_webview_window("monitor").is_some_and(|w| w.is_visible().unwrap_or(false))
                || s_tel.island_bounds.lock().await.expanded;
            if active || last_sent.is_none_or(|(time, cpu, ram)| {
                time.elapsed() >= Duration::from_millis(2500)
                    || (cpu - t_snap.cpu_percent).abs() >= 2.0
                    || (ram - t_snap.memory_percent).abs() >= 1.0
            }) {
                let _ = h_tel.emit("telemetry-update", &t_snap);
                last_sent = Some((Instant::now(), t_snap.cpu_percent, t_snap.memory_percent));
            }
            if active { let _ = h_tel.emit("self-metrics-update", &m_snap); }
            if let Some(ai_snap) = ai_snap_opt {
                let _ = h_tel.emit("ai-monitor-update", &ai_snap);
            }

            tick_count = tick_count.wrapping_add(1);
            tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
        }
    });

    // Background Loop 2: Native Media SMTC + Async LRCLIB Lyrics (1200ms)
    let h_med = handle.clone();
    let s_med = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut last_track_key = String::new();
        loop {
            let now = Utc::now().timestamp_millis();
            let browser_override = {
                let bm = s_med.browser_media_override.lock().await;
                bm.as_ref().and_then(|(m, ts)| {
                    if now - *ts < 12_000 {
                        Some(m.clone())
                    } else {
                        None
                    }
                })
            };

            let media = match browser_override {
                Some(m) => m,
                None => tokio::task::spawn_blocking(platform::get_active_media)
                    .await
                    .unwrap_or_default(),
            };

            let changed = {
                let mut prev = s_med.latest_media.lock().await;
                let diff = prev.title != media.title
                    || prev.artist != media.artist
                    || prev.state != media.state
                    || prev.artwork_url != media.artwork_url
                    || (prev.position_sec - media.position_sec).abs() > 0.8;
                *prev = media.clone();
                diff
            };

            if changed {
                let _ = h_med.emit("media-update", &media);
                rebuild_and_emit_live_stack(&h_med, &s_med).await;
            }

            if !media.title.trim().is_empty() {
                let key = format!("{}::{}", media.title.to_lowercase(), media.artist.to_lowercase());
                if key != last_track_key {
                    last_track_key = key;
                    let title_c = media.title.clone();
                    let artist_c = media.artist.clone();
                    let h_lyr = h_med.clone();
                    let s_lyr = s_med.clone();
                    tokio::spawn(async move {
                        let lyr = {
                            let mut svc = s_lyr.lyrics_service.lock().await;
                            svc.fetch(&title_c, &artist_c).await
                        };
                        *s_lyr.latest_lyrics.lock().await = lyr.clone();
                        let _ = h_lyr.emit("lyrics-update", &lyr);
                    });
                }
            }

            tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
        }
    });

    // Background Loop 3: file lists take priority over text, then raw images.
    let h_clip = handle.clone();
    let s_clip = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut last_sequence = None;
        loop {
            let state = s_clip.clone();
            let change = tokio::task::spawn_blocking(move || {
                let seq = clipboard::sequence();
                if seq.is_some() && seq == last_sequence {
                    return None;
                }
                // Read OS data before taking the service lock. All PNG work stays off Tokio.
                let (updated, card) = if let Some(files) = clipboard::read_os_clipboard_files().filter(|f| !f.is_empty()) {
                    let mut svc = state.clipboard.blocking_lock();
                    (svc.ingest_files(files).then(|| svc.list()), Some(None))
                } else if let Some(text) = clipboard::read_os_clipboard_text().filter(|t| !t.is_empty()) {
                    if clipboard::looks_like_secret(&text) {
                        (None, Some(None))
                    } else {
                        let mut svc = state.clipboard.blocking_lock();
                        if svc.ingest_text(text.clone(), true) {
                            let list = svc.list();
                            drop(svc);
                            let card = services::smart_clipboard::detect_smart_card(&text, Utc::now().timestamp_millis());
                            (Some(list), Some(card))
                        } else {
                            (None, None)
                        }
                    }
                } else {
                    let (w, h, rgba) = clipboard::read_os_clipboard_image()?;
                    let mut svc = state.clipboard.blocking_lock();
                    (svc.ingest_image_rgba(w, h, &rgba).then(|| svc.list()), Some(None))
                };
                Some((seq, updated, card))
            }).await;
            let mut replacement = None;
            if let Ok(Some((seq, updated, card))) = change {
                last_sequence = seq;
                if let Some(list) = updated {
                    let _ = h_clip.emit("clipboard-update", &list);
                }
                replacement = card;
            }
            let mut slot = s_clip.smart_clipboard.lock().await;
            if slot.as_ref().is_some_and(|c| c.expires_at <= Utc::now().timestamp_millis()) {
                replacement.get_or_insert(None);
            }
            if let Some(next) = replacement.filter(|next| next != &*slot) {
                *slot = next;
                let _ = h_clip.emit("smart-clipboard-update", &*slot);
                drop(slot);
                rebuild_and_emit_live_stack(&h_clip, &s_clip).await;
            } else {
                drop(slot);
            }
            tokio::time::sleep(std::time::Duration::from_millis(850)).await;
        }
    });

    // Background Loop 4: Adaptive hit testing and click-outside collapse
    let h_hit = handle.clone();
    let s_hit = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut last_ignore: Option<bool> = None;
        let mut prev_lbtn = false;
        loop {
            let bounds = *s_hit.island_bounds.lock().await;
            let mut visible = false;
            let mut distance = None;
            if let Some(win) = h_hit.get_webview_window("main") {
                visible = win.is_visible().unwrap_or(false);
                if visible {
                    if let (Some((cx, cy)), Ok(pos), Ok(scale)) = (
                        platform::get_cursor_screen_pos(),
                        win.outer_position(),
                        win.scale_factor(),
                    ) {
                        let local_x = (cx - pos.x) as f64 / scale.max(0.5);
                        let local_y = (cy - pos.y) as f64 / scale.max(0.5);
                        let dx = (bounds.x - local_x).max(local_x - bounds.x - bounds.width).max(0.0);
                        let dy = (bounds.y - local_y).max(local_y - bounds.y - bounds.height).max(0.0);
                        distance = Some(dx.hypot(dy) * scale);
                        let pad = 10.0;
                        let inside = local_x >= bounds.x - pad
                            && local_x <= bounds.x + bounds.width + pad
                            && local_y >= bounds.y - pad
                            && local_y <= bounds.y + bounds.height + pad;

                        let should_ignore = !inside;
                        if last_ignore != Some(should_ignore) {
                            let _ = win.set_ignore_cursor_events(should_ignore);
                            last_ignore = Some(should_ignore);
                        }

                        let lbtn = platform::is_left_mouse_down();
                        if bounds.expanded && !inside && lbtn && !prev_lbtn {
                            let _ = h_hit.emit("island-collapse", ());
                        }
                        prev_lbtn = lbtn;
                    }
                }
            }
            let ms = adaptive_hit_test_interval_ms(visible, bounds.expanded, distance);
            s_hit.hit_test_interval_ms.store(ms, Ordering::Relaxed);
            tokio::time::sleep(Duration::from_millis(ms)).await;
        }
    });

    // Background Loop 5: Native 3-OS Control Center (fast 2s COM/power poll + slow 8s Wi-Fi/BT/WMI probe)
    let h_cc = handle.clone();
    let s_cc = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut tick: u64 = 0;
        let slow_running = Arc::new(std::sync::atomic::AtomicBool::new(false));
        loop {
            if let Ok((vol, outputs, battery, fast_br)) =
                tokio::task::spawn_blocking(control_center::sample_fast_os).await
            {
                let changed_snap = {
                    let mut cc = s_cc.control_center.lock().await;
                    if cc.apply_fast_sample(vol, outputs, battery, fast_br) || tick == 0 {
                        Some(cc.snapshot())
                    } else {
                        None
                    }
                };
                if let Some(snap) = changed_snap {
                    let _ = h_cc.emit("control-center-update", &snap);
                }
            }

            // Non-blocking slow probe every ~8s (tick 0, 4, 8, ...), never overlaps.
            if tick % 4 == 0
                && !slow_running.swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                let h_slow = h_cc.clone();
                let s_slow = s_cc.clone();
                let flag = slow_running.clone();
                tokio::spawn(async move {
                    if let Ok((wifi, bt_enabled, bt_devices, wmi_br)) =
                        tokio::task::spawn_blocking(control_center::sample_slow_os).await
                    {
                        let (changed_snap, new_audio_devs) = {
                            let mut cc = s_slow.control_center.lock().await;
                            let (changed, newly) =
                                cc.apply_slow_probe(wifi, bt_enabled, bt_devices, wmi_br);
                            (if changed { Some(cc.snapshot()) } else { None }, newly)
                        };
                        if let Some(snap) = changed_snap {
                            let _ = h_slow.emit("control-center-update", &snap);
                        }
                        for dev in new_audio_devs {
                            let _ = h_slow.emit("bluetooth-popup", &dev);
                            s_slow
                                .push_log(
                                    &h_slow,
                                    "system",
                                    format!(
                                        "Bluetooth âm thanh kết nối: {}{}",
                                        dev.name,
                                        dev.battery_percent
                                            .map(|b| format!(" ({b}%)"))
                                            .unwrap_or_default()
                                    ),
                                )
                                .await;
                        }
                    }
                    flag.store(false, std::sync::atomic::Ordering::SeqCst);
                });
            }

            tick = tick.wrapping_add(1);
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });

    // Background Thread 6: Live 16-Band WASAPI Loopback Audio FFT (~22fps while playing, 0% when silent)
    services::audio_fft::start_audio_fft_loop(handle.clone());

    // Background Loop 7: Native Fullscreen Auto-Hide Watcher (900ms)
    let h_fs = handle.clone();
    let s_fs = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut prev_fs = false;
        loop {
            let (auto_hide, per_monitor) = s_fs.settings.lock().await.fullscreen_preferences();
            if !auto_hide {
                if s_fs.fullscreen_hidden.swap(false, Ordering::SeqCst)
                    && !s_fs.manual_hidden.load(Ordering::SeqCst)
                {
                    if let Some(win) = h_fs.get_webview_window("main") {
                        let _ = win.show();
                    }
                }
                prev_fs = false;
            } else {
                let app = h_fs.clone();
                let is_fs = tokio::task::spawn_blocking(move || {
                    let rect = if per_monitor { island_monitor_rect(&app) } else { None };
                    platform::is_fullscreen_on_monitor(rect, per_monitor)
                })
                .await
                .unwrap_or(false);
                if is_fs != prev_fs {
                    prev_fs = is_fs;
                    if let Some(win) = h_fs.get_webview_window("main") {
                        if is_fs {
                            if !s_fs.manual_hidden.load(Ordering::SeqCst)
                                && win.is_visible().unwrap_or(true)
                            {
                                let _ = win.hide();
                                s_fs.fullscreen_hidden.store(true, Ordering::SeqCst);
                            }
                        } else if s_fs.fullscreen_hidden.swap(false, Ordering::SeqCst)
                            && !s_fs.manual_hidden.load(Ordering::SeqCst)
                        {
                            let _ = win.show();
                        }
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(900)).await;
        }
    });

    // Background Loop 8: Weather + ICS Calendar Refresh (2s startup delay, then every 15 min)
    let h_wc = handle.clone();
    let s_wc = state.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        loop {
            let (city, ics_url) = {
                let st = s_wc.settings.lock().await.get();
                (st.weather_city, st.calendar_ics_url)
            };
            use crate::services::weather_calendar::WeatherCalendarService;
            let weather_res = WeatherCalendarService::refresh_weather(&s_wc.weather_cal, &city).await;
            let meetings_list = WeatherCalendarService::refresh_ics(&s_wc.weather_cal, &ics_url).await;
            if let Ok(info) = weather_res {
                let _ = h_wc.emit("weather-update", &info);
            }
            let _ = h_wc.emit("meetings-update", &meetings_list);
            rebuild_and_emit_live_stack(&h_wc, &s_wc).await;
            tokio::time::sleep(std::time::Duration::from_secs(15 * 60)).await;
        }
    });

    // Background Loop 9: Native AI Session Watcher Poll (every 2s, off-thread file tail scan)
    let h_sw = handle.clone();
    let s_sw = state.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let monitoring_enabled = s_sw.ai_monitor.lock().await.settings.monitoring_enabled;
            if monitoring_enabled {
                let s_poll = s_sw.clone();
                let events = tokio::task::spawn_blocking(move || {
                    s_poll.session_watcher.blocking_lock().poll_events()
                })
                .await
                .unwrap_or_default();
                for ev in events {
                    let log_line = format!("[{}] {} — {}", ev.agent, ev.status.to_uppercase(), ev.title);
                    let (alert_opt, snap) = {
                        let mut ai = s_sw.ai_monitor.lock().await;
                        let alert = ai.ingest_webhook(WebhookAiPayload {
                            agent: Some(ev.agent),
                            name: None,
                            title: Some(ev.title),
                            message: Some(ev.message),
                            subtitle: None,
                            status: Some(ev.status),
                            model: None,
                            actionable: Some(ev.actionable),
                            category: Some("agent".into()),
                        });
                        (alert, ai.snapshot())
                    };
                    s_sw.push_log(&h_sw, "ai", log_line).await;
                    let _ = h_sw.emit("ai-monitor-update", &snap);
                    if let Some(alert) = alert_opt {
                        let _ = h_sw.emit("ai-alert-triggered", &alert);
                        rebuild_and_emit_live_stack(&h_sw, &s_sw).await;
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });
}
