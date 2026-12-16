use crate::models::{BrowserMediaSyncPayload, LyricsSnapshot, MediaSnapshot, WebhookAiPayload};
use crate::AppState;
use chrono::Utc;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const MAX_HTTP_BYTES: usize = 2 * 1024 * 1024; // 2 MB cap

/// Reads a full HTTP/1.1 request across multiple TCP packets until Content-Length is satisfied.
async fn read_full_http_request(stream: &mut TcpStream) -> Option<(String, String, String)> {
    let mut raw: Vec<u8> = Vec::with_capacity(4096);
    let mut tmp = [0u8; 8192];
    let mut header_end: Option<usize> = None;
    let mut content_length: usize = 0;

    loop {
        let read_res = tokio::time::timeout(Duration::from_secs(3), stream.read(&mut tmp)).await;
        let n = match read_res {
            Ok(Ok(n)) => n,
            _ => break,
        };
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&tmp[..n]);
        if raw.len() > MAX_HTTP_BYTES {
            return None;
        }

        if header_end.is_none() {
            if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                let header_str = String::from_utf8_lossy(&raw[..pos]);
                for line in header_str.lines().skip(1) {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            content_length = v.trim().parse::<usize>().unwrap_or(0);
                        }
                    }
                }
            }
        }

        if let Some(h_end) = header_end {
            if raw.len() >= h_end.saturating_add(content_length) {
                break;
            }
        }
    }

    let h_end = header_end?;
    let header_str = String::from_utf8_lossy(&raw[..h_end.saturating_sub(4)]);
    let first_line = header_str.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let body_end = (h_end + content_length).min(raw.len());
    let body = if content_length > 0 {
        String::from_utf8_lossy(&raw[h_end..body_end]).to_string()
    } else {
        String::from_utf8_lossy(&raw[h_end..]).trim().to_string()
    };

    Some((method, path, body))
}


#[derive(serde::Deserialize)]
struct MacroRequest {
    id: Option<String>,
    name: Option<String>,
}

async fn macro_response(body: &str, app: &AppHandle, state: &AppState) -> (&'static str, String) {
    let key = serde_json::from_str::<MacroRequest>(body)
        .ok()
        .and_then(|request| request.id.or(request.name));
    let Some(key) = key.as_deref().map(str::trim).filter(|key| !key.is_empty()) else {
        return (
            "400 Bad Request",
            serde_json::json!({"ok": false, "error": "invalid_macro_request"}).to_string(),
        );
    };
    match crate::commands::v3::execute_macro_by_id_or_name(app, state, key).await {
        Ok((id, count)) => (
            "200 OK",
            serde_json::json!({"ok": true, "macroId": id, "stepsExecuted": count}).to_string(),
        ),
        Err(error) => (
            if error == "macro_not_found" { "404 Not Found" } else { "500 Internal Server Error" },
            serde_json::json!({"ok": false, "error": error}).to_string(),
        ),
    }
}

pub async fn start_webhook_server(
    app: AppHandle,
    state: Arc<AppState>,
) -> u16 {
    let listener = match TcpListener::bind("127.0.0.1:47821").await {
        Ok(l) => l,
        Err(_) => match TcpListener::bind("127.0.0.1:47822").await {
            Ok(l) => l,
            Err(_) => match TcpListener::bind("127.0.0.1:0").await {
                Ok(l) => l,
                Err(_) => return 0,
            },
        },
    };

    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    {
        let mut p = state.webhook_port.lock().await;
        *p = port;
    }
    state
        .push_log(
            &app,
            "webhook",
            format!("Native Rust HTTP Webhook lắng nghe tại http://127.0.0.1:{port}"),
        )
        .await;

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _addr)) = listener.accept().await else {
                continue;
            };
            let app_c = app.clone();
            let state_c = state.clone();
            tokio::spawn(async move {
                let Some((method, path, body)) = read_full_http_request(&mut stream).await else {
                    return;
                };

                if method == "OPTIONS" {
                    let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n";
                    let _ = stream.write_all(resp.as_bytes()).await;
                    return;
                }

                let (status_line, json_body) = match (method.as_str(), path.as_str()) {
                    ("GET", "/macros") => {
                        let list = state_c.macros.lock().await.clone();
                        ("200 OK", serde_json::json!(list).to_string())
                    }
                    ("POST", "/macro/run") => macro_response(&body, &app_c, &state_c).await,
                    ("GET", "/health") => (
                        "200 OK",
                        serde_json::json!({ "ok": true, "engine": "axiom-island-rust", "port": port }).to_string(),
                    ),
                    ("GET", "/ai/reply-queue") => {
                        let replies = {
                            let mut ai = state_c.ai_monitor.lock().await;
                            ai.drain_reply_queue()
                        };
                        ("200 OK", serde_json::json!({ "replies": replies }).to_string())
                    }
                    ("POST", "/ai") => match serde_json::from_str::<WebhookAiPayload>(&body) {
                        Ok(payload) => {
                            let (alert_opt, snap) = {
                                let mut ai = state_c.ai_monitor.lock().await;
                                let alert = ai.ingest_webhook(payload);
                                (alert, ai.snapshot())
                            };
                            let _ = app_c.emit("ai-monitor-update", &snap);
                            crate::state::rebuild_and_emit_live_stack(&app_c, &state_c).await;
                            if let Some(alert) = &alert_opt {
                                let _ = app_c.emit("ai-alert-triggered", alert);
                                state_c
                                    .push_log(
                                        &app_c,
                                        "ai",
                                        format!(
                                            "[{}] {} — {}",
                                            alert.status.to_uppercase(),
                                            alert.agent_name,
                                            alert.title
                                        ),
                                    )
                                    .await;
                            }
                            (
                                "200 OK",
                                serde_json::json!({ "ok": true, "notified": alert_opt.is_some() }).to_string(),
                            )
                        }
                        Err(err) => (
                            "400 Bad Request",
                            serde_json::json!({ "ok": false, "error": err.to_string() }).to_string(),
                        ),
                    },
                    ("POST", "/media/sync") => match serde_json::from_str::<BrowserMediaSyncPayload>(&body) {
                        Ok(sync) => {
                            let now = Utc::now().timestamp_millis();
                            let media = MediaSnapshot {
                                title: sync.title.clone(),
                                artist: sync.artist.unwrap_or_default(),
                                album: String::new(),
                                source_app: sync.source_app.unwrap_or_else(|| "YouTube".into()),
                                artwork_url: sync.artwork_url,
                                position_sec: sync.position_sec.unwrap_or(0.0),
                                duration_sec: sync.duration_sec.unwrap_or(0.0),
                                state: sync.state.unwrap_or_else(|| "playing".into()),
                                updated_at: now,
                            };
                            {
                                let mut bm = state_c.browser_media_override.lock().await;
                                *bm = Some((media.clone(), now));
                            }
                            {
                                let mut m = state_c.latest_media.lock().await;
                                *m = media.clone();
                            }
                            let _ = app_c.emit("media-update", &media);
                            crate::state::rebuild_and_emit_live_stack(&app_c, &state_c).await;
                            if let Some(lines) = sync.lines {
                                if !lines.is_empty() {
                                    let lyr = LyricsSnapshot {
                                        track_key: format!("yt::{}", sync.title.to_lowercase()),
                                        status: "found".into(),
                                        synced: true,
                                        source: "youtube".into(),
                                        lines,
                                    };
                                    {
                                        let mut l = state_c.latest_lyrics.lock().await;
                                        *l = lyr.clone();
                                    }
                                    let _ = app_c.emit("lyrics-update", &lyr);
                                }
                            }
                            ("200 OK", serde_json::json!({ "ok": true }).to_string())
                        }
                        Err(err) => (
                            "400 Bad Request",
                            serde_json::json!({ "ok": false, "error": err.to_string() }).to_string(),
                        ),
                    },
                    _ => ("404 Not Found", serde_json::json!({ "error": "Not found" }).to_string()),
                };

                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json_body}",
                    json_body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            });
        }
    });

    port
}
