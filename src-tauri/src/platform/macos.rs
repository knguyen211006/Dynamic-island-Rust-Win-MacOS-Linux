use crate::models::{AudioOutputDevice, BluetoothDeviceInfo, MediaSnapshot};
use chrono::Utc;
use std::process::{Child, Command};
use std::sync::{Mutex, OnceLock};

pub fn get_active_app() -> crate::models::ActiveAppInfo {
    let mut app = super::unknown_active_app();
    let script = r#"tell application "System Events"
        set proc to first application process whose frontmost is true
        set windowTitle to ""
        try
            set windowTitle to name of front window of proc
        end try
        return (unix id of proc as text) & tab & (name of proc) & tab & windowTitle
    end tell"#;
    if let Some(result) = run_script(script) {
        let mut fields = result.splitn(3, '\t');
        app.pid = fields.next().and_then(|pid| pid.parse().ok());
        if let Some(name) = fields.next().filter(|s| !s.is_empty()) {
            app.process_name = name.into();
            app.window_title = fields.next().unwrap_or_default().into();
        }
    }
    app
}

pub(super) fn copy_files_to_clipboard(paths: &[String]) -> bool {
    // Pass paths as argv so quotes and other AppleScript syntax stay literal.
    let script = r#"on run argv
        if (count of argv) is 1 then
            set the clipboard to (POSIX file (item 1 of argv))
        else
            set copiedFiles to {}
            repeat with filePath in argv
                set end of copiedFiles to (POSIX file (contents of filePath) as alias)
            end repeat
            set the clipboard to copiedFiles
        end if
    end run"#;
    super::run_clipboard_tool(Command::new("osascript").args(["-e", script]).args(paths), None)
}

fn run_script(script: &str) -> Option<String> {
    let output = Command::new("osascript").args(["-e", script]).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub fn get_active_media() -> MediaSnapshot {
    let now = Utc::now().timestamp_millis();
    let script = r#"
        if application "Spotify" is running then
            tell application "Spotify"
                if player state is playing or player state is paused then
                    return "Spotify|||" & (player state as string) & "|||" & name of current track & "|||" & artist of current track & "|||" & album of current track & "|||" & (player position as string) & "|||" & ((duration of current track) / 1000 as string)
                end if
            end tell
        end if
        if application "Music" is running then
            tell application "Music"
                if player state is playing or player state is paused then
                    return "Music|||" & (player state as string) & "|||" & name of current track & "|||" & artist of current track & "|||" & album of current track & "|||" & (player position as string) & "|||" & (duration of current track as string)
                end if
            end tell
        end if
        return ""
    "#;
    let Ok(out) = Command::new("osascript").args(["-e", script]).output() else {
        return MediaSnapshot { updated_at: now, ..Default::default() };
    };
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let parts: Vec<&str> = text.split("|||").collect();
    if parts.len() < 7 || parts[2].trim().is_empty() {
        return MediaSnapshot { updated_at: now, ..Default::default() };
    }
    MediaSnapshot {
        source_app: parts[0].to_string(),
        state: parts[1].to_lowercase(),
        title: parts[2].to_string(),
        artist: parts[3].to_string(),
        album: parts[4].to_string(),
        artwork_url: None,
        position_sec: parts[5].trim().replace(',', ".").parse::<f64>().unwrap_or(0.0),
        duration_sec: parts[6].trim().replace(',', ".").parse::<f64>().unwrap_or(0.0),
        updated_at: now,
    }
}

pub fn send_media_command(cmd: &str) -> bool {
    let action = match cmd {
        "toggle" => "playpause",
        "next" => "next track",
        "previous" => "previous track",
        _ => return false,
    };
    let script = format!(
        r#"if application "Spotify" is running then
            tell application "Spotify" to {action}
        else if application "Music" is running then
            tell application "Music" to {action}
        end if"#
    );
    Command::new("osascript")
        .args(["-e", &script])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn focus_app_window(app_hint: &str, _pid_hint: Option<u32>) -> bool {
    if app_hint.trim().is_empty() {
        return false;
    }
    Command::new("open")
        .args(["-a", app_hint])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn get_cursor_screen_pos() -> Option<(i32, i32)> {
    None
}

pub fn is_left_mouse_down() -> bool {
    false
}

pub fn capture_screen_png(out_path: &std::path::Path) -> Result<(u32, u32), String> {
    let ok = Command::new("screencapture")
        .args(["-x", &out_path.to_string_lossy()])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        Ok((0, 0))
    } else {
        Err("screencapture thất bại (cấp quyền Screen Recording trong System Settings)".into())
    }
}

// ===== v2.1 CONTROL CENTER (macOS) =====

static CAFFEINE_CHILD: OnceLock<Mutex<Option<Child>>> = OnceLock::new();

pub fn get_volume() -> Option<(u8, bool)> {
    let out = Command::new("osascript")
        .args(["-e", "output volume of (get volume settings) & \",\" & output muted of (get volume settings)"])
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    let mut parts = txt.trim().split(',');
    let vol = parts.next()?.trim().parse::<u8>().ok()?.min(100);
    let muted = parts
        .next()
        .map(|s| s.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    Some((vol, muted))
}

pub fn set_volume(percent: u8) -> bool {
    let p = percent.min(100);
    let script = if p > 0 {
        format!("set volume output volume {p} output muted false")
    } else {
        "set volume output volume 0".into()
    };
    Command::new("osascript")
        .args(["-e", &script])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn toggle_mute() -> Option<bool> {
    let (_, muted) = get_volume()?;
    let next = !muted;
    let ok = Command::new("osascript")
        .args(["-e", &format!("set volume output muted {next}")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        Some(next)
    } else {
        None
    }
}

pub fn list_audio_outputs() -> Vec<AudioOutputDevice> {
    let Ok(out) = Command::new("system_profiler")
        .args(["SPAudioDataType", "-json"])
        .output()
    else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return Vec::new();
    };
    let mut res = Vec::new();
    if let Some(arr) = val.get("SPAudioDataType").and_then(|v| v.as_array()) {
        for group in arr {
            if let Some(items) = group.get("_items").and_then(|v| v.as_array()) {
                for item in items {
                    let has_out = item
                        .get("coreaudio_device_output")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0)
                        > 0;
                    if !has_out {
                        continue;
                    }
                    let name = item
                        .get("_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Output")
                        .to_string();
                    let is_default = item
                        .get("coreaudio_default_audio_output_device")
                        .and_then(|v| v.as_str())
                        .map(|s| s == "spaudio_yes")
                        .unwrap_or(false);
                    res.push(AudioOutputDevice {
                        id: name.clone(),
                        name,
                        is_default,
                    });
                }
            }
        }
    }
    res
}

pub fn set_audio_output(device_id: &str) -> bool {
    if device_id.trim().is_empty() {
        return false;
    }
    Command::new("SwitchAudioSource")
        .args(["-s", device_id])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn get_battery() -> (Option<u8>, bool) {
    let Ok(out) = Command::new("pmset").args(["-g", "batt"]).output() else {
        return (None, false);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let charging = text.contains("AC Power") || text.contains("charging;");
    for token in text.split_whitespace() {
        if let Some(num) = token.trim_end_matches(';').strip_suffix('%') {
            if let Ok(pct) = num.parse::<u8>() {
                return (Some(pct.min(100)), charging);
            }
        }
    }
    (None, false)
}

pub fn get_brightness() -> Option<u8> {
    let out = Command::new("brightness").arg("-l").output().ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    for line in txt.lines() {
        if let Some((_, rhs)) = line.split_once("brightness ") {
            if let Ok(val) = rhs.trim().parse::<f32>() {
                return Some((val.clamp(0.0, 1.0) * 100.0).round() as u8);
            }
        }
    }
    None
}

pub fn set_brightness(percent: u8) -> bool {
    let val = format!("{:.2}", (percent.min(100) as f32) / 100.0);
    Command::new("brightness")
        .arg(&val)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn probe_wifi() -> (bool, String) {
    if let Ok(out) = Command::new("networksetup")
        .args(["-getairportnetwork", "en0"])
        .output()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        if let Some((_, ssid)) = txt.split_once("Current Wi-Fi Network:") {
            let s = ssid.trim().to_string();
            if !s.is_empty() {
                return (true, s);
            }
        }
    }
    (false, String::new())
}

pub fn probe_bluetooth_and_brightness() -> (bool, Vec<BluetoothDeviceInfo>, Option<u8>) {
    let br = get_brightness();
    let Ok(out) = Command::new("system_profiler")
        .args(["SPBluetoothDataType", "-json"])
        .output()
    else {
        return (false, Vec::new(), br);
    };
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return (false, Vec::new(), br);
    };
    let mut enabled = false;
    let mut devices = Vec::new();
    if let Some(root) = val
        .get("SPBluetoothDataType")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
    {
        if let Some(ctrl) = root.get("controller_properties") {
            enabled = ctrl
                .get("controller_state")
                .and_then(|v| v.as_str())
                .map(|s| s.contains("on") || s.contains("ON"))
                .unwrap_or(false);
        }
        if let Some(list) = root.get("device_connected").and_then(|v| v.as_array()) {
            for entry in list {
                if let Some(obj) = entry.as_object() {
                    for (name, info) in obj {
                        let id = info
                            .get("device_address")
                            .and_then(|v| v.as_str())
                            .unwrap_or(name)
                            .to_string();
                        let battery = info
                            .get("device_batteryLevelMain")
                            .and_then(|v| v.as_str())
                            .and_then(|s| s.trim_end_matches('%').parse::<u8>().ok())
                            .map(|b| b.min(100));
                        let minor = info
                            .get("device_minorType")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_lowercase();
                        let is_audio = minor.contains("head")
                            || minor.contains("audio")
                            || minor.contains("speaker")
                            || name.to_lowercase().contains("airpods");
                        devices.push(BluetoothDeviceInfo {
                            id,
                            name: name.clone(),
                            connected: true,
                            battery_percent: battery,
                            is_audio,
                        });
                    }
                }
            }
        }
    }
    (enabled, devices, br)
}

pub fn set_caffeine(enable: bool) -> bool {
    let lock = CAFFEINE_CHILD.get_or_init(|| Mutex::new(None));
    let Ok(mut guard) = lock.lock() else {
        return false;
    };
    if let Some(mut child) = guard.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    if enable {
        if let Ok(child) = Command::new("caffeinate").args(["-di"]).spawn() {
            *guard = Some(child);
            return true;
        }
        return false;
    }
    true
}

pub fn open_os_settings(section: &str) -> bool {
    let uri = match section {
        "wifi" | "network" => "x-apple.systempreferences:com.apple.wifi-settings-extension",
        "bluetooth" => "x-apple.systempreferences:com.apple.BluetoothSettings",
        "sound" | "audio" => "x-apple.systempreferences:com.apple.Sound-Settings.extension",
        "display" | "brightness" => "x-apple.systempreferences:com.apple.Displays-Settings.extension",
        "battery" | "power" => "x-apple.systempreferences:com.apple.Battery-Settings.extension",
        _ => "x-apple.systempreferences:",
    };
    Command::new("open").arg(uri).spawn().is_ok()
}

pub fn is_fullscreen_app_active() -> bool {
    run_script(r#"with timeout of 2 seconds
        tell application "System Events"
            set proc to first application process whose frontmost is true
            return value of attribute "AXFullScreen" of front window of proc
        end tell
    end timeout"#).as_deref() == Some("true")
}

pub fn is_fullscreen_on_monitor(
    island_monitor_rect: Option<super::MonitorRect>,
    per_monitor_only: bool,
) -> bool {
    let Some(island) = island_monitor_rect.filter(|_| per_monitor_only) else {
        return is_fullscreen_app_active();
    };
    // Query AXFullScreen and the same window's bounds in one System Events call.
    let result = run_script(r#"with timeout of 2 seconds
        tell application "System Events"
            set proc to first application process whose frontmost is true
            set frontWindow to front window of proc
            if (value of attribute "AXFullScreen" of frontWindow) is not true then return false
            try
                set {winX, winY} to position of frontWindow
                set {winW, winH} to size of frontWindow
                return (winX as text) & tab & winY & tab & winW & tab & winH
            on error
                return true
            end try
        end tell
    end timeout"#);
    match result.as_deref() {
        Some("true") => true, // AXFullScreen succeeded, but geometry is unavailable.
        Some(bounds) => super::parse_geometry(bounds.split_whitespace())
            .is_some_and(|window| super::contains_island_center(window, island)),
        None => false,
    }
}

pub fn cleanup_caffeine() {
    set_caffeine(false);
}
