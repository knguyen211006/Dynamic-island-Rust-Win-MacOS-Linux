use crate::models::AppSettings;
use crate::services::store::{load_json, save_json};
use std::path::PathBuf;

const FILE_NAME: &str = "settings.json";

pub struct SettingsService {
    data_dir: PathBuf,
    settings: AppSettings,
}

impl SettingsService {
    pub fn new(data_dir: PathBuf) -> Self {
        let settings: AppSettings = load_json(&data_dir, FILE_NAME);
        Self { data_dir, settings }
    }

    pub fn get(&self) -> AppSettings {
        self.settings.clone()
    }

    pub fn fullscreen_preferences(&self) -> (bool, bool) {
        (self.settings.auto_hide_fullscreen, self.settings.smart_fullscreen_per_monitor)
    }

    pub fn update(&mut self, next: AppSettings) -> AppSettings {
        self.settings = next;
        save_json(&self.data_dir, FILE_NAME, &self.settings);
        self.settings.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v30_settings_keep_preferences_and_receive_v31_defaults() {
        let legacy = r#"{
            "language":"en", "theme":"rose", "appearanceMode":"light",
            "soundEffects":false, "clipboardSkipSecrets":true, "displayStyle":"notch",
            "position":"right", "petType":"fox", "autoHideFullscreen":false,
            "showWeatherInIdle":true, "weatherCity":"Hanoi", "calendarIcsUrl":"",
            "activeMonitorIndex":1
        }"#;
        let parsed: AppSettings = serde_json::from_str(legacy).unwrap();
        assert!(!parsed.auto_hide_fullscreen);
        assert_eq!(parsed.active_monitor_index, 1);
        for settings in [parsed, AppSettings::default()] {
            assert_eq!(
                settings.enabled_tabs,
                ["media", "ai", "notes", "life", "shelf", "tools", "system"]
            );
            assert_eq!(settings.ui_preset, "pro");
            assert!(settings.smart_fullscreen_per_monitor);
        }
    }

    #[test]
    fn custom_tabs_and_global_fullscreen_round_trip() {
        let settings: AppSettings = serde_json::from_str(
            r#"{"enabledTabs":["notes","media"],"uiPreset":"custom","smartFullscreenPerMonitor":false}"#,
        )
        .unwrap();
        let saved = serde_json::to_value(settings).unwrap();
        assert_eq!(saved["enabledTabs"], serde_json::json!(["notes", "media"]));
        assert_eq!(saved["uiPreset"], "custom");
        assert_eq!(saved["smartFullscreenPerMonitor"], false);
    }

    #[test]
    fn deserializes_v21_settings_with_v22_defaults() {
        let legacy_json = r#"{
            "language": "en",
            "theme": "emerald",
            "appearanceMode": "light",
            "soundEffects": false,
            "clipboardSkipSecrets": true,
            "aiFilters": {
                "monitoringEnabled": true,
                "bellEnabled": false,
                "flashEnabled": true,
                "notifyWaiting": true,
                "notifyDone": false,
                "notifyError": true,
                "mutedAgents": ["Demo"]
            }
        }"#;
        let parsed: AppSettings = serde_json::from_str(legacy_json).expect("v2.1 settings should parse");
        assert_eq!(parsed.language, "en");
        assert_eq!(parsed.theme, "emerald");
        assert_eq!(parsed.appearance_mode, "light");
        assert!(!parsed.sound_effects);
        assert_eq!(parsed.ai_filters.muted_agents, vec!["Demo"]);
        assert_eq!(parsed.display_style, "pill");
        assert_eq!(parsed.position, "center");
        assert_eq!(parsed.pet_type, "puff");
        assert!(parsed.auto_hide_fullscreen);
        assert!(parsed.show_weather_in_idle);
        assert_eq!(parsed.weather_city, "Ho Chi Minh City");
        assert_eq!(parsed.calendar_ics_url, "");
        assert_eq!(parsed.active_monitor_index, 0);
    }
}
