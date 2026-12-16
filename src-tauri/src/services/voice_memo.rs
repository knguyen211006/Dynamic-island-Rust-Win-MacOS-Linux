use crate::models::VoiceMemoEntry;
use crate::services::store::{load_json, save_json};
use chrono::Utc;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MEMOS_FILE: &str = "voice_memos.json";

pub struct VoiceMemoService {
    data_dir: PathBuf,
    items: Vec<VoiceMemoEntry>,
}

impl VoiceMemoService {
    pub fn new(data_dir: PathBuf) -> Self {
        let items: Vec<VoiceMemoEntry> = load_json(&data_dir, MEMOS_FILE);
        Self { data_dir, items }
    }

    pub fn list(&self) -> Vec<VoiceMemoEntry> {
        self.items.clone()
    }

    pub fn save(
        &mut self,
        title: String,
        bytes: Vec<u8>,
        duration_sec: f64,
    ) -> Result<Vec<VoiceMemoEntry>, String> {
        if bytes.is_empty() {
            return Err("Dữ liệu ghi âm rỗng".into());
        }
        let now = Utc::now().timestamp_millis();
        let memos_dir = self.data_dir.join("voice_memos");
        let _ = std::fs::create_dir_all(&memos_dir);
        let file_path = memos_dir.join(format!("memo_{now}.webm"));
        std::fs::write(&file_path, &bytes).map_err(|e| e.to_string())?;
        let entry = VoiceMemoEntry {
            id: format!("vm-{now}"),
            title: if title.trim().is_empty() {
                format!("Ghi âm {}", Utc::now().format("%H:%M"))
            } else {
                title.trim().to_string()
            },
            file_path: file_path.to_string_lossy().to_string(),
            duration_sec: (duration_sec * 10.0).round() / 10.0,
            created_at: now,
        };
        self.items.insert(0, entry);
        save_json(&self.data_dir, MEMOS_FILE, &self.items);
        Ok(self.items.clone())
    }

    pub fn delete(&mut self, id: &str) -> Vec<VoiceMemoEntry> {
        if let Some(pos) = self.items.iter().position(|m| m.id == id) {
            let removed = self.items.remove(pos);
            let _ = std::fs::remove_file(&removed.file_path);
            save_json(&self.data_dir, MEMOS_FILE, &self.items);
        }
        self.items.clone()
    }

    pub fn file_path_of(&self, id: &str) -> Option<String> {
        self.items.iter().find(|m| m.id == id).map(|m| m.file_path.clone())
    }
}

/// Downloads the latest matching installer from GitHub Releases into exports/ (or falls back to opening URL).
pub async fn download_release_installer(
    data_dir: &Path,
    release_url: Option<String>,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("AxiomIslandRust/3.1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let api_url = "https://api.github.com/repos/knguyen211006/Dynamic-island-for-Win-MacOS-Linux/releases/latest";
    if let Ok(resp) = client.get(api_url).send().await {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                if let Some(assets) = json.get("assets").and_then(|a| a.as_array()) {
                    let wanted_ext = if cfg!(target_os = "windows") {
                        ".exe"
                    } else if cfg!(target_os = "macos") {
                        ".dmg"
                    } else {
                        ".AppImage"
                    };
                    if let Some(asset) = assets.iter().find(|a| {
                        a.get("name")
                            .and_then(|n| n.as_str())
                            .map(|s| s.ends_with(wanted_ext))
                            .unwrap_or(false)
                    }) {
                        if let (Some(name), Some(dl)) = (
                            asset.get("name").and_then(|v| v.as_str()),
                            asset.get("browser_download_url").and_then(|v| v.as_str()),
                        ) {
                            let bytes = client
                                .get(dl)
                                .send()
                                .await
                                .map_err(|e| e.to_string())?
                                .bytes()
                                .await
                                .map_err(|e| e.to_string())?;
                            let out_dir = data_dir.join("updates");
                            let _ = std::fs::create_dir_all(&out_dir);
                            let out_path = out_dir.join(name);
                            std::fs::write(&out_path, &bytes).map_err(|e| e.to_string())?;
                            return Ok(out_path.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }
    }

    Ok(release_url.unwrap_or_else(|| {
        "https://github.com/knguyen211006/Dynamic-island-for-Win-MacOS-Linux/releases/latest".into()
    }))
}
