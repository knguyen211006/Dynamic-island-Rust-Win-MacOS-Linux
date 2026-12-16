use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ActiveAppInfo {
    pub process_name: String,
    pub window_title: String,
    pub pid: Option<u32>,
    pub category: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContextActionSuggestion {
    pub id: String,
    pub label: String,
    pub action_type: String,
    pub payload: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContextSnapshot {
    pub active_app: ActiveAppInfo,
    pub suggestions: Vec<ContextActionSuggestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SmartClipboardCard {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub raw_value: String,
    pub formatted_value: Option<String>,
    pub primary_action_label: String,
    pub created_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PomodoroState {
    pub running: bool,
    pub total_sec: u32,
    pub remaining_sec: u32,
    pub label: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum MacroStep {
    SetCaffeine(bool),
    SetHideFromCapture(bool),
    SetZenMode(bool),
    MediaCommand(String),
    StartPomodoro(u32),
    StopPomodoro,
    OpenUrl(String),
    SwitchTab(String),
    CaptureOcrToNote,
    DelayMs(u64),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowMacro {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub description: String,
    pub steps: Vec<MacroStep>,
    pub builtin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LiveActivityCard {
    pub id: String,
    pub kind: String,
    pub priority: u8,
    pub title: String,
    pub subtitle: String,
    pub badge: Option<String>,
    pub actionable: bool,
}
