use crate::models::{BluetoothDeviceInfo, ControlCenterState};
use crate::platform;
use crate::services::store::{load_json, save_json};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;

const PREFS_FILE: &str = "control_center.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ControlCenterPrefs {
    zen_mode: bool,
}

pub struct ControlCenterService {
    data_dir: PathBuf,
    state: ControlCenterState,
    known_connected_bt_audio: HashSet<String>,
    seeded_bt: bool,
}

impl ControlCenterService {
    pub fn new(data_dir: PathBuf) -> Self {
        let prefs: ControlCenterPrefs = load_json(&data_dir, PREFS_FILE);
        let state = ControlCenterState {
            zen_mode: prefs.zen_mode,
            ..Default::default()
        };
        Self {
            data_dir,
            state,
            known_connected_bt_audio: HashSet::new(),
            seeded_bt: false,
        }
    }

    pub fn snapshot(&self) -> ControlCenterState {
        self.state.clone()
    }

    /// Applies fast (non-spawning on Windows) hardware readings. Returns `true` if state changed.
    pub fn apply_fast_sample(
        &mut self,
        vol: Option<(u8, bool)>,
        outputs: Vec<crate::models::AudioOutputDevice>,
        battery: (Option<u8>, bool),
        fast_brightness: Option<u8>,
    ) -> bool {
        let prev = self.state.clone();
        if let Some((v, m)) = vol {
            self.state.volume_percent = v;
            self.state.muted = m;
        }
        if !outputs.is_empty() {
            self.state.audio_outputs = outputs;
        }
        self.state.battery_percent = battery.0;
        self.state.battery_charging = battery.1;
        if let Some(br) = fast_brightness {
            self.state.brightness_percent = Some(br);
        }
        self.state != prev
    }

    /// Applies slow background probe readings (Wi-Fi, Bluetooth, WMI brightness).
    /// Returns `(changed, newly_connected_bt_audio_devices)`.
    pub fn apply_slow_probe(
        &mut self,
        wifi: (bool, String),
        bt_enabled: bool,
        bt_devices: Vec<BluetoothDeviceInfo>,
        wmi_brightness: Option<u8>,
    ) -> (bool, Vec<BluetoothDeviceInfo>) {
        let prev = self.state.clone();
        self.state.wifi_connected = wifi.0;
        self.state.wifi_ssid = wifi.1;
        self.state.bluetooth_enabled = bt_enabled;

        let mut newly_connected = Vec::new();
        let mut current_connected_audio = HashSet::new();
        for dev in &bt_devices {
            if dev.connected && dev.is_audio {
                current_connected_audio.insert(dev.id.clone());
                if self.seeded_bt && !self.known_connected_bt_audio.contains(&dev.id) {
                    newly_connected.push(dev.clone());
                }
            }
        }
        self.known_connected_bt_audio = current_connected_audio;
        self.seeded_bt = true;

        self.state.bluetooth_devices = bt_devices;
        if let Some(br) = wmi_brightness {
            self.state.brightness_percent = Some(br);
        }
        (self.state != prev, newly_connected)
    }

    pub fn update_volume(&mut self, percent: u8, unmuted: bool) -> ControlCenterState {
        self.state.volume_percent = percent.min(100);
        if unmuted {
            self.state.muted = false;
        }
        self.state.clone()
    }

    pub fn update_muted(&mut self, muted: bool) -> ControlCenterState {
        self.state.muted = muted;
        self.state.clone()
    }

    pub fn update_outputs(&mut self, outputs: Vec<crate::models::AudioOutputDevice>) -> ControlCenterState {
        if !outputs.is_empty() {
            self.state.audio_outputs = outputs;
        }
        self.state.clone()
    }

    pub fn update_brightness(&mut self, percent: u8) -> ControlCenterState {
        self.state.brightness_percent = Some(percent.min(100));
        self.state.clone()
    }

    pub fn set_caffeine(&mut self, enable: bool) -> ControlCenterState {
        let ok = platform::set_caffeine(enable);
        if ok {
            self.state.caffeine_active = enable;
        }
        self.state.clone()
    }

    pub fn set_hide_from_capture(&mut self, enable: bool) -> ControlCenterState {
        self.state.hide_from_capture = enable;
        self.state.clone()
    }

    /// Zen Mode is strictly a persisted/runtime flag ONLY (never mutes audio, never starts timer).
    pub fn set_zen_mode(&mut self, enable: bool) -> ControlCenterState {
        self.state.zen_mode = enable;
        save_json(&self.data_dir, PREFS_FILE, &ControlCenterPrefs { zen_mode: enable });
        self.state.clone()
    }
}

/// Runs the fast OS probes synchronously (call inside `spawn_blocking`).
pub fn sample_fast_os() -> (
    Option<(u8, bool)>,
    Vec<crate::models::AudioOutputDevice>,
    (Option<u8>, bool),
    Option<u8>,
) {
    let vol = platform::get_volume();
    let outputs = platform::list_audio_outputs();
    let battery = platform::get_battery();
    let br = platform::get_brightness_fast();
    (vol, outputs, battery, br)
}

/// Runs the slow OS probes synchronously (call inside `spawn_blocking` every 6-10s).
pub fn sample_slow_os() -> ((bool, String), bool, Vec<BluetoothDeviceInfo>, Option<u8>) {
    let wifi = platform::probe_wifi();
    let (bt_enabled, bt_devices, wmi_br) = platform::probe_bluetooth_and_brightness();
    (wifi, bt_enabled, bt_devices, wmi_br)
}
