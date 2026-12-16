use crate::{
    models::*,
    platform,
    services::{ai_session_watcher, lan_drop, voice_memo, weather_calendar},
};
use chrono::Utc;
use tauri::{AppHandle,Emitter};
use crate::services::ai_monitor::AiMonitorService;
use crate::services::clipboard::ClipboardService;
use crate::services::control_center::ControlCenterService;
use crate::services::life::LifeService;
use crate::services::lyrics::LyricsService;
use crate::services::notes::NotesService;
use crate::services::settings::SettingsService;
use crate::services::shelf::ShelfService;
use crate::services::telemetry::TelemetryService;
use crate::services::live_stack::{build_live_stack, LiveStackInput};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};
use tokio::sync::Mutex;

#[derive(Debug, Clone, Copy)]
pub struct IslandBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub expanded: bool,
}

impl Default for IslandBounds {
    fn default() -> Self {
        Self {
            x: 280.0,
            y: 8.0,
            width: 300.0,
            height: 44.0,
            expanded: false,
        }
    }
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub telemetry: Mutex<TelemetryService>,
    pub latest_telemetry: Mutex<TelemetrySnapshot>,
    pub latest_self_metrics: Mutex<SelfMetricsSnapshot>,
    pub latest_media: Mutex<MediaSnapshot>,
    pub browser_media_override: Mutex<Option<(MediaSnapshot, i64)>>,
    pub lyrics_service: Mutex<LyricsService>,
    pub latest_lyrics: Mutex<LyricsSnapshot>,
    pub ai_monitor: Mutex<AiMonitorService>,
    pub notes: Mutex<NotesService>,
    pub shelf: Mutex<ShelfService>,
    pub clipboard: Mutex<ClipboardService>,
    pub life: Mutex<LifeService>,
    pub settings: Mutex<SettingsService>,
    pub control_center: Mutex<ControlCenterService>,
    pub island_bounds: Mutex<IslandBounds>,
    pub webhook_port: Mutex<u16>,
    pub logs: Mutex<VecDeque<MonitorLogEntry>>,
    pub log_seq: Mutex<u64>,
    pub pinned_images: Mutex<HashMap<String, String>>,
    pub pin_seq: AtomicU64,
    pub manual_hidden: AtomicBool,
    pub fullscreen_hidden: AtomicBool,
    pub main_snapshot_requested: AtomicBool,
    pub weather_cal: Mutex<weather_calendar::WeatherCalendarService>,
    pub lan_drop: Mutex<lan_drop::LanDropService>,
    pub voice_memos: Mutex<voice_memo::VoiceMemoService>,
    pub session_watcher: Mutex<ai_session_watcher::AiSessionWatcherService>,
    pub context: Mutex<ContextSnapshot>,
    pub smart_clipboard: Mutex<Option<SmartClipboardCard>>,
    pub pomodoro: Mutex<PomodoroState>,
    pub macros: Mutex<Vec<WorkflowMacro>>,
    pub live_stack: Mutex<Vec<LiveActivityCard>>,
    pub dismissed_stack_ids: Mutex<HashSet<String>>,
    pub hit_test_interval_ms: AtomicU64,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Self {
        let mut tel = TelemetryService::new();
        let (t_snap, s_snap) = tel.sample(47821);
        let settings_svc = SettingsService::new(data_dir.clone());
        let saved_settings = settings_svc.get();
        let mut ai_svc = AiMonitorService::new();
        ai_svc.settings = saved_settings.ai_filters;

        Self {
            data_dir: data_dir.clone(),
            telemetry: Mutex::new(tel),
            latest_telemetry: Mutex::new(t_snap),
            latest_self_metrics: Mutex::new(s_snap),
            latest_media: Mutex::new(MediaSnapshot::default()),
            browser_media_override: Mutex::new(None),
            lyrics_service: Mutex::new(LyricsService::new()),
            latest_lyrics: Mutex::new(LyricsSnapshot::default()),
            ai_monitor: Mutex::new(ai_svc),
            notes: Mutex::new(NotesService::new(data_dir.clone())),
            shelf: Mutex::new(ShelfService::new(data_dir.clone())),
            clipboard: Mutex::new(ClipboardService::new(data_dir.clone())),
            life: Mutex::new(LifeService::new(data_dir.clone())),
            settings: Mutex::new(settings_svc),
            control_center: Mutex::new(ControlCenterService::new(data_dir.clone())),
            island_bounds: Mutex::new(IslandBounds::default()),
            webhook_port: Mutex::new(47821),
            logs: Mutex::new(VecDeque::new()),
            log_seq: Mutex::new(1),
            pinned_images: Mutex::new(HashMap::new()),
            pin_seq: AtomicU64::new(1),
            manual_hidden: AtomicBool::new(false),
            fullscreen_hidden: AtomicBool::new(false),
            main_snapshot_requested: AtomicBool::new(false),
            weather_cal: Mutex::new(weather_calendar::WeatherCalendarService::new(data_dir.clone())),
            lan_drop: Mutex::new(lan_drop::LanDropService::new()),
            voice_memos: Mutex::new(voice_memo::VoiceMemoService::new(data_dir.clone())),
            session_watcher: Mutex::new(ai_session_watcher::AiSessionWatcherService::new()),
            context: Mutex::new(
                crate::services::context_engine::build_context_snapshot(platform::get_active_app()),
            ),
            smart_clipboard: Mutex::new(None),
            pomodoro: Mutex::new(crate::services::timer::default_pomodoro(
                Utc::now().timestamp_millis(),
            )),
            macros: Mutex::new(crate::services::macros::load_macros(&data_dir)),
            live_stack: Mutex::new(Vec::new()),
            dismissed_stack_ids: Mutex::new(HashSet::new()),
            hit_test_interval_ms: AtomicU64::new(45),
        }
    }

    pub async fn push_log(&self, app: &AppHandle, category: &str, message: String) {
        let entry = {
            let mut seq = self.log_seq.lock().await;
            let id = *seq;
            *seq += 1;
            let e = MonitorLogEntry {
                id,
                timestamp: Utc::now().timestamp_millis(),
                category: category.to_string(),
                message,
            };
            let mut logs = self.logs.lock().await;
            logs.push_front(e.clone());
            while logs.len() > 80 {
                logs.pop_back();
            }
            e
        };
        let _ = app.emit("monitor-log", &entry);
    }
}

pub async fn rebuild_and_emit_live_stack(
    app: &AppHandle,
    state: &AppState,
) -> Vec<LiveActivityCard> {
    let alerts = state.ai_monitor.lock().await.snapshot().alerts;
    let smart_clipboard = state.smart_clipboard.lock().await.clone();
    let pomodoro = state.pomodoro.lock().await.clone();
    let now = Utc::now().timestamp_millis();
    let upcoming_meeting = state.weather_cal.lock().await.list_meetings().into_iter()
        .find(|m| m.start_at >= now - 300_000 && m.end_at >= now);
    let lan_share = state.lan_drop.lock().await.status();
    let media = state.latest_media.lock().await.clone();
    let context = state.context.lock().await.clone();
    let zen_mode = state.control_center.lock().await.snapshot().zen_mode;
    let dismissed_ids = state.dismissed_stack_ids.lock().await.clone();
    let cards = build_live_stack(LiveStackInput {
        alerts: &alerts,
        smart_clip: smart_clipboard.as_ref(),
        pomodoro: &pomodoro,
        upcoming_meeting: upcoming_meeting.as_ref(),
        lan_share: &lan_share,
        media: &media,
        context: &context,
        zen_mode,
        dismissed_ids: &dismissed_ids,
        now_ms: Utc::now().timestamp_millis(),
    });
    let mut live_stack = state.live_stack.lock().await;
    if *live_stack != cards {
        *live_stack = cards.clone();
        drop(live_stack);
        let _ = app.emit("live-stack-update", &cards);
    }
    cards
}

pub(crate) fn build_companion_status(
    watchers_active: bool,
    resource_dir: Option<&Path>,
) -> CompanionExtStatus {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let ext_dir = ai_session_watcher::find_bundled_extension_dir(exe_dir.as_deref(), resource_dir);
    CompanionExtStatus {
        has_bundled_extension: ext_dir.is_some(),
        extension_dir: ext_dir
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        watchers_active,
        watched_sources: ai_session_watcher::AiSessionWatcherService::watched_sources(),
    }
}

