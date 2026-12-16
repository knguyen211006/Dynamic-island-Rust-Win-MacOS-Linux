use crate::models::LanShareSession;
use chrono::Utc;
use std::net::UdpSocket;
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

pub struct LanDropService {
    session: LanShareSession,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

impl LanDropService {
    pub fn new() -> Self {
        Self {
            session: LanShareSession::default(),
            shutdown_tx: None,
        }
    }

    pub fn status(&self) -> LanShareSession {
        if self.session.active && Utc::now().timestamp_millis() > self.session.expires_at {
            return LanShareSession::default();
        }
        self.session.clone()
    }

    pub fn stop(&mut self) -> LanShareSession {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        self.session = LanShareSession::default();
        self.session.clone()
    }

    pub async fn start(&mut self, file_path: String) -> Result<LanShareSession, String> {
        let path = PathBuf::from(&file_path);
        if !path.is_file() {
            return Err("Chỉ hỗ trợ chia sẻ LAN cho tệp tin tồn tại".into());
        }
        self.stop();

        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file.bin".into());
        let listener = TcpListener::bind("0.0.0.0:0")
            .await
            .map_err(|e| format!("Không mở được cổng LAN: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| e.to_string())?
            .port();
        let ip = detect_local_ipv4().unwrap_or_else(|| "127.0.0.1".into());
        let url = format!("http://{ip}:{port}/download");
        let expires_at = Utc::now().timestamp_millis() + 15 * 60 * 1000;

        let (tx, mut rx) = oneshot::channel::<()>();
        self.shutdown_tx = Some(tx);
        self.session = LanShareSession {
            active: true,
            url,
            file_name: file_name.clone(),
            file_path: file_path.clone(),
            expires_at,
        };

        let serve_path = path.clone();
        let serve_name = file_name.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accept_res = listener.accept() => {
                        let Ok((mut stream, _)) = accept_res else { continue };
                        let p = serve_path.clone();
                        let fname = serve_name.clone();
                        tokio::spawn(async move {
                            let mut buf = [0u8; 2048];
                            let _ = stream.read(&mut buf).await;
                            match tokio::fs::read(&p).await {
                                Ok(bytes) => {
                                    let safe_name = fname.replace('"', "_");
                                    let hdr = format!(
                                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"{safe_name}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                        bytes.len()
                                    );
                                    let _ = stream.write_all(hdr.as_bytes()).await;
                                    let _ = stream.write_all(&bytes).await;
                                }
                                Err(_) => {
                                    let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\nFile not found").await;
                                }
                            }
                        });
                    }
                }
            }
        });

        Ok(self.session.clone())
    }
}

pub fn detect_local_ipv4() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    let addr = sock.local_addr().ok()?;
    Some(addr.ip().to_string())
}
