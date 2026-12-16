use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteEntry {
    pub id: String,
    pub title: String,
    pub content: String,
    pub pinned: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfFileItem {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub extension: String,
    pub is_directory: bool,
    pub added_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardItem {
    pub id: String,
    #[serde(default = "default_clip_kind")]
    pub kind: String,
    #[serde(default)]
    pub image_data_url: Option<String>,
    #[serde(default)]
    pub image_path: Option<String>,
    #[serde(default)]
    pub file_paths: Vec<String>,
    pub text: String,
    pub preview: String,
    pub category: String, // "work" | "code" | "personal" | "other"
    pub pinned: bool,
    pub copied_at: i64,
}

fn default_clip_kind() -> String {
    "text".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseEntry {
    pub id: String,
    pub amount_vnd: i64,
    pub note: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitEntry {
    pub id: String,
    pub name: String,
    pub completed_dates: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountdownEvent {
    pub id: String,
    pub title: String,
    pub target_date_iso: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TallyCounter {
    pub id: String,
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaterGardenState {
    pub goal_ml: u32,
    pub cup_ml: u32,
    pub logs_by_date: std::collections::HashMap<String, u32>,
}

impl Default for WaterGardenState {
    fn default() -> Self {
        Self {
            goal_ml: 2000,
            cup_ml: 250,
            logs_by_date: std::collections::HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifeDataState {
    pub monthly_budget_vnd: i64,
    pub expenses: Vec<ExpenseEntry>,
    pub habits: Vec<HabitEntry>,
    pub countdowns: Vec<CountdownEvent>,
    pub spinner_options: Vec<String>,
    pub tallies: Vec<TallyCounter>,
    pub water_garden: WaterGardenState,
}

impl Default for LifeDataState {
    fn default() -> Self {
        Self {
            monthly_budget_vnd: 5_000_000,
            expenses: Vec::new(),
            habits: vec![
                HabitEntry {
                    id: "hab-gym".into(),
                    name: "Tập thể dục 20p".into(),
                    completed_dates: Vec::new(),
                },
                HabitEntry {
                    id: "hab-read".into(),
                    name: "Đọc 10 trang sách".into(),
                    completed_dates: Vec::new(),
                },
                HabitEntry {
                    id: "hab-sleep".into(),
                    name: "Ngủ trước 12h".into(),
                    completed_dates: Vec::new(),
                },
            ],
            countdowns: vec![CountdownEvent {
                id: "cd-tet".into(),
                title: "Tết Nguyên Đán 2027".into(),
                target_date_iso: "2027-02-06".into(),
            }],
            spinner_options: vec![
                "Cơm tấm".into(),
                "Bún bò Huế".into(),
                "Phở bò".into(),
                "Bún đậu mắm tôm".into(),
                "Mì cay".into(),
                "Gà rán".into(),
            ],
            tallies: vec![
                TallyCounter { id: "tal-coffee".into(), name: "Cà phê".into(), count: 0 },
                TallyCounter { id: "tal-sets".into(), name: "Hiệp tập".into(), count: 0 },
            ],
            water_garden: WaterGardenState::default(),
        }
    }
}

// ===== v2.2.0 NEW TYPES =====
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherInfo {
    pub city: String,
    pub temp_c: f64,
    pub condition: String,
    pub code: i32,
    pub humidity: u8,
    pub rain_alert: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarMeeting {
    pub id: String,
    pub title: String,
    pub start_at: i64,
    pub end_at: i64,
    pub join_url: Option<String>,
    pub source: String, // "ics" | "local"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LanShareSession {
    pub active: bool,
    pub url: String,
    pub file_name: String,
    pub file_path: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningPortInfo {
    pub port: u16,
    pub pid: u32,
    pub process_name: String,
    pub address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: String,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceMemoEntry {
    pub id: String,
    pub title: String,
    pub file_path: String,
    pub duration_sec: f64,
    pub created_at: i64,
}
