use super::media_ai::{AiFilterSettings, AiMonitorSnapshot, LyricsSnapshot, MediaSnapshot};
use super::system::{ControlCenterState, DisplayInfo};
use super::v3::{ContextSnapshot, LiveActivityCard, PomodoroState, SmartClipboardCard, WorkflowMacro};
use super::workspace::{
    CalendarMeeting, ClipboardItem, LanShareSession, LifeDataState, NoteEntry, ShelfFileItem,
    VoiceMemoEntry, WeatherInfo,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetrySnapshot {
    pub platform: String,
    pub arch: String,
    pub hostname: String,
    pub cpu_percent: f32,
    pub core_loads: Vec<f32>,
    pub memory_used_gb: f64,
    pub memory_total_gb: f64,
    pub memory_percent: f32,
    pub uptime_seconds: u64,
    pub net_rx_bytes_per_sec: u64,
    pub net_tx_bytes_per_sec: u64,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfMetricsSnapshot {
    pub rust_pid: u32,
    pub rust_core_ram_mb: f64,
    pub webview_ram_mb: f64,
    pub total_ram_mb: f64,
    pub rust_cpu_percent: f32,
    pub electron_detected: bool,
    pub electron_ram_mb: f64,
    pub electron_process_count: usize,
    pub webhook_port: u16,
    pub backend_tick_ms: f64,
    #[serde(default)]
    pub hit_test_interval_ms: u64,
    pub uptime_sec: u64,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorLogEntry {
    pub id: u64,
    pub timestamp: i64,
    pub category: String, // "system" | "media" | "ai" | "webhook" | "ipc"
    pub message: String,
}

fn default_language() -> String {
    "vi".into()
}
fn default_theme() -> String {
    "cyan".into()
}
fn default_appearance_mode() -> String {
    "dark".into()
}
fn default_true() -> bool {
    true
}
fn default_display_style() -> String {
    "pill".into()
}
fn default_position() -> String {
    "center".into()
}
fn default_pet_type() -> String {
    "puff".into()
}
fn default_weather_city() -> String {
    "Ho Chi Minh City".into()
}
fn default_enabled_tabs() -> Vec<String> {
    ["media", "ai", "notes", "life", "shelf", "tools", "system"]
        .into_iter()
        .map(String::from)
        .collect()
}
fn default_ui_preset() -> String {
    "pro".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_language")]
    pub language: String,        // "vi" | "en"
    #[serde(default = "default_theme")]
    pub theme: String,           // "cyan" | "emerald" | "amber" | "rose"
    #[serde(default = "default_appearance_mode")]
    pub appearance_mode: String, // "dark" | "light"
    #[serde(default = "default_true")]
    pub sound_effects: bool,
    #[serde(default = "default_true")]
    pub clipboard_skip_secrets: bool,
    #[serde(default)]
    pub ai_filters: AiFilterSettings,
    #[serde(default = "default_display_style")]
    pub display_style: String,        // "pill" | "notch"
    #[serde(default = "default_position")]
    pub position: String,             // "left" | "center" | "right"
    #[serde(default = "default_pet_type")]
    pub pet_type: String,             // "none" | "puff" | "fox" | "bear" | "mochi" | "axolotl"
    #[serde(default = "default_true")]
    pub auto_hide_fullscreen: bool,
    #[serde(default = "default_true")]
    pub smart_fullscreen_per_monitor: bool,
    #[serde(default = "default_enabled_tabs")]
    pub enabled_tabs: Vec<String>,
    #[serde(default = "default_ui_preset")]
    pub ui_preset: String, // "minimal" | "standard" | "pro" | "custom"
    #[serde(default = "default_true")]
    pub show_weather_in_idle: bool,
    #[serde(default = "default_weather_city")]
    pub weather_city: String,
    #[serde(default)]
    pub calendar_ics_url: String,
    #[serde(default)]
    pub active_monitor_index: usize,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: default_language(),
            theme: default_theme(),
            appearance_mode: default_appearance_mode(),
            sound_effects: true,
            clipboard_skip_secrets: true,
            ai_filters: AiFilterSettings::default(),
            display_style: default_display_style(),
            position: default_position(),
            pet_type: default_pet_type(),
            auto_hide_fullscreen: true,
            smart_fullscreen_per_monitor: true,
            enabled_tabs: default_enabled_tabs(),
            ui_preset: default_ui_preset(),
            show_weather_in_idle: true,
            weather_city: default_weather_city(),
            calendar_ics_url: String::new(),
            active_monitor_index: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialSnapshot {
    pub telemetry: TelemetrySnapshot,
    pub self_metrics: SelfMetricsSnapshot,
    pub media: MediaSnapshot,
    pub lyrics: LyricsSnapshot,
    pub ai_monitor: AiMonitorSnapshot,
    pub notes: Vec<NoteEntry>,
    pub shelf: Vec<ShelfFileItem>,
    pub clipboard: Vec<ClipboardItem>,
    pub life: LifeDataState,
    pub settings: AppSettings,
    pub data_dir: String,
    pub logs: Vec<MonitorLogEntry>,
    pub control_center: ControlCenterState,
    pub weather: Option<WeatherInfo>,
    pub meetings: Vec<CalendarMeeting>,
    pub displays: Vec<DisplayInfo>,
    pub lan_share: LanShareSession,
    pub voice_memos: Vec<VoiceMemoEntry>,
    pub companion: CompanionExtStatus,
    pub context: ContextSnapshot,
    pub smart_clipboard: Option<SmartClipboardCard>,
    pub pomodoro: PomodoroState,
    pub macros: Vec<WorkflowMacro>,
    pub live_stack: Vec<LiveActivityCard>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CompanionExtStatus {
    pub has_bundled_extension: bool,
    pub extension_dir: String,
    pub watchers_active: bool,
    pub watched_sources: Vec<String>,
}
