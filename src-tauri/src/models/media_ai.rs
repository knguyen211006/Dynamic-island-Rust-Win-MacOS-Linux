use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaSnapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
    pub artwork_url: Option<String>,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub state: String, // "playing" | "paused" | "stopped" | "unavailable"
    pub updated_at: i64,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            source_app: String::new(),
            artwork_url: None,
            position_sec: 0.0,
            duration_sec: 0.0,
            state: "unavailable".into(),
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_sec: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsSnapshot {
    pub track_key: String,
    pub status: String, // "idle" | "loading" | "found" | "not_found"
    pub synced: bool,
    pub source: String,
    pub lines: Vec<LyricLine>,
}

impl Default for LyricsSnapshot {
    fn default() -> Self {
        Self {
            track_key: String::new(),
            status: "idle".into(),
            synced: false,
            source: "lrclib".into(),
            lines: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAgentInfo {
    pub id: String,
    pub name: String,
    pub category: String, // "agent" | "ide" | "local-llm" | "web-ai" | "webhook"
    pub status: String,   // "running" | "thinking" | "waiting" | "done" | "error" | "idle"
    pub source: String,   // "auto" | "webhook"
    pub pid: Option<u32>,
    pub process_count: usize,
    pub memory_mb: f64,
    pub model: Option<String>,
    pub message: Option<String>,
    pub request_count: u32,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAlertItem {
    pub id: String,
    pub agent_id: String,
    pub agent_name: String,
    pub title: String,
    pub message: String,
    pub status: String,   // "waiting" | "done" | "error" | "thinking"
    pub severity: String, // "accent" | "success" | "warning" | "info"
    pub sound: bool,
    pub flash: bool,
    pub actionable: bool,
    pub decision: Option<String>,
    pub reply_text: Option<String>,
    pub created_at: i64,
    pub read: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiFilterSettings {
    pub monitoring_enabled: bool,
    pub bell_enabled: bool,
    pub flash_enabled: bool,
    pub notify_waiting: bool,
    pub notify_done: bool,
    pub notify_error: bool,
    pub muted_agents: Vec<String>,
}

impl Default for AiFilterSettings {
    fn default() -> Self {
        Self {
            monitoring_enabled: true,
            bell_enabled: true,
            flash_enabled: true,
            notify_waiting: true,
            notify_done: true,
            notify_error: true,
            muted_agents: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiMonitorSnapshot {
    pub settings: AiFilterSettings,
    pub agents: Vec<AiAgentInfo>,
    pub alerts: Vec<AiAlertItem>,
    pub active_alert: Option<AiAlertItem>,
    pub queued_alert_count: usize,
    pub total_requests: u32,
    pub last_scan_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookAiPayload {
    pub agent: Option<String>,
    pub name: Option<String>,
    pub title: Option<String>,
    pub message: Option<String>,
    pub subtitle: Option<String>,
    pub status: Option<String>,
    pub model: Option<String>,
    pub actionable: Option<bool>,
    pub category: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserMediaSyncPayload {
    pub title: String,
    pub artist: Option<String>,
    pub source_app: Option<String>,
    pub artwork_url: Option<String>,
    pub state: Option<String>,
    pub position_sec: Option<f64>,
    pub duration_sec: Option<f64>,
    pub lines: Option<Vec<LyricLine>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingWebReply {
    pub id: String,
    pub agent_name: String,
    pub decision: String,
    pub reply_text: Option<String>,
    pub created_at: i64,
}
