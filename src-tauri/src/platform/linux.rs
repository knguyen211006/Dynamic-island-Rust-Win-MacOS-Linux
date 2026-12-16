use crate::models::{AudioOutputDevice, BluetoothDeviceInfo, MediaSnapshot};
use chrono::Utc;
use std::process::Command;

pub(super) fn copy_files_to_clipboard(paths: &[String]) -> bool {
    let Some(uris) = super::file_uri_list(paths) else { return false };
    super::run_clipboard_tool(
        Command::new("wl-copy").args(["--type", "text/uri-list"]), Some(&uris),
    ) || super::run_clipboard_tool(
        Command::new("xclip").args(["-selection", "clipboard", "-t", "text/uri-list", "-in"]), Some(&uris),
    )
}

fn query(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    let value = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && !value.is_empty()).then_some(value)
}

fn active_window() -> Option<String> {
    query("xdotool", &["getactivewindow"]).or_else(|| {
        let root = query("xprop", &["-root", "_NET_ACTIVE_WINDOW"])?;
        let id = root.split_whitespace().last()?;
        (u64::from_str_radix(id.strip_prefix("0x")?, 16).ok()? != 0).then(|| id.to_owned())
    })
}

pub fn get_active_app() -> crate::models::ActiveAppInfo {
    let mut app = super::unknown_active_app();
    let Some(id) = active_window() else { return app };
    if let Some(props) = query("xprop", &["-id", &id, "_NET_WM_PID", "WM_CLASS", "_NET_WM_NAME"]) {
        for line in props.lines() {
            let Some((key, value)) = line.split_once(" = ") else { continue };
            if key.starts_with("_NET_WM_PID") {
                app.pid = value.parse().ok();
            } else if key.starts_with("WM_CLASS") {
                app.process_name = value.rsplit(',').next().unwrap_or(value).trim().trim_matches('"').into();
            } else if key.starts_with("_NET_WM_NAME") {
                app.window_title = value.trim_matches('"').into();
            }
        }
    }
    if app.pid.is_none() {
        app.pid = query("xdotool", &["getwindowpid", &id]).and_then(|s| s.parse().ok());
    }
    if let Some(pid) = app.pid {
        if let Ok(name) = std::fs::read_to_string(format!("/proc/{pid}/comm")) {
            app.process_name = name.trim().to_owned();
        }
    }
    if app.window_title.is_empty() {
        app.window_title = query("xdotool", &["getwindowname", &id]).unwrap_or_default();
    }
    app
}

pub fn get_active_media() -> MediaSnapshot {
    let now = Utc::now().timestamp_millis();
    let Ok(out) = Command::new("playerctl")
        .args([
            "metadata",
            "--format",
            "{{playerName}}|||{{status}}|||{{title}}|||{{artist}}|||{{album}}|||{{position}}|||{{mpris:length}}",
        ])
        .output()
    else {
        return MediaSnapshot { updated_at: now, ..Default::default() };
    };
    if !out.status.success() {
        return MediaSnapshot { updated_at: now, ..Default::default() };
    }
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
        position_sec: parts[5].parse::<f64>().unwrap_or(0.0) / 1_000_000.0,
        duration_sec: parts[6].parse::<f64>().unwrap_or(0.0) / 1_000_000.0,
        updated_at: now,
    }
}

pub fn send_media_command(cmd: &str) -> bool {
    let sub = match cmd {
        "toggle" => "play-pause",
        "play" => "play",
        "pause" => "pause",
        "next" => "next",
        "previous" => "previous",
        _ => return false,
    };
    Command::new("playerctl")
        .arg(sub)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn focus_app_window(app_hint: &str, _pid_hint: Option<u32>) -> bool {
    if app_hint.trim().is_empty() {
        return false;
    }
    Command::new("wmctrl")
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
    let p = out_path.to_string_lossy().to_string();
    let tries: &[(&str, &[&str])] = &[
        ("grim", &[&p]),
        ("gnome-screenshot", &["-f", &p]),
        ("scrot", &[&p]),
    ];
    for (bin, args) in tries {
        if Command::new(bin).args(*args).status().map(|s| s.success()).unwrap_or(false) {
            return Ok((0, 0));
        }
    }
    Err("Cần cài grim (Wayland) hoặc gnome-screenshot/scrot (X11) trên Linux".into())
}

// ===== v2.1 CONTROL CENTER (Linux) =====

pub fn get_volume() -> Option<(u8, bool)> {
    if let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            let muted = txt.contains("[MUTED]");
            for tok in txt.split_whitespace() {
                if let Ok(v) = tok.parse::<f32>() {
                    return Some(((v.clamp(0.0, 1.0) * 100.0).round() as u8, muted));
                }
            }
        }
    }
    if let Ok(out) = Command::new("pactl")
        .args(["get-sink-volume", "@DEFAULT_SINK@"])
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            let vol = txt
                .split_whitespace()
                .find_map(|t| t.strip_suffix('%').and_then(|n| n.parse::<u8>().ok()))
                .map(|v| v.min(100))?;
            let muted = Command::new("pactl")
                .args(["get-sink-mute", "@DEFAULT_SINK@"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).contains("yes"))
                .unwrap_or(false);
            return Some((vol, muted));
        }
    }
    None
}

pub fn set_volume(percent: u8) -> bool {
    let p = percent.min(100);
    if Command::new("wpctl")
        .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{p}%")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        if p > 0 {
            let _ = Command::new("wpctl")
                .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "0"])
                .status();
        }
        return true;
    }
    Command::new("pactl")
        .args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{p}%")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn toggle_mute() -> Option<bool> {
    if Command::new("wpctl")
        .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return get_volume().map(|(_, m)| m);
    }
    if Command::new("pactl")
        .args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return get_volume().map(|(_, m)| m);
    }
    None
}

pub fn list_audio_outputs() -> Vec<AudioOutputDevice> {
    let default_sink = Command::new("pactl")
        .arg("get-default-sink")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let Ok(out) = Command::new("pactl").args(["list", "short", "sinks"]).output() else {
        return Vec::new();
    };
    let mut res = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() >= 2 {
            let id = cols[1].trim().to_string();
            res.push(AudioOutputDevice {
                is_default: id == default_sink,
                name: id.clone(),
                id,
            });
        }
    }
    res
}

pub fn set_audio_output(device_id: &str) -> bool {
    if device_id.trim().is_empty() {
        return false;
    }
    Command::new("pactl")
        .args(["set-default-sink", device_id])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn get_battery() -> (Option<u8>, bool) {
    let base = std::path::Path::new("/sys/class/power_supply");
    let Ok(entries) = std::fs::read_dir(base) else {
        return (None, false);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("BAT") {
            let dir = entry.path();
            let pct = std::fs::read_to_string(dir.join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok())
                .map(|v| v.min(100));
            let charging = std::fs::read_to_string(dir.join("status"))
                .ok()
                .map(|s| {
                    let t = s.trim();
                    t.eq_ignore_ascii_case("Charging") || t.eq_ignore_ascii_case("Full")
                })
                .unwrap_or(false);
            return (pct, charging);
        }
    }
    (None, false)
}

pub fn get_brightness() -> Option<u8> {
    let base = std::path::Path::new("/sys/class/backlight");
    let entry = std::fs::read_dir(base).ok()?.flatten().next()?;
    let dir = entry.path();
    let cur: f32 = std::fs::read_to_string(dir.join("brightness"))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let max: f32 = std::fs::read_to_string(dir.join("max_brightness"))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    if max > 0.0 {
        Some(((cur / max).clamp(0.0, 1.0) * 100.0).round() as u8)
    } else {
        None
    }
}

pub fn set_brightness(percent: u8) -> bool {
    let p = percent.min(100);
    Command::new("brightnessctl")
        .args(["set", &format!("{p}%")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn probe_wifi() -> (bool, String) {
    if let Ok(out) = Command::new("nmcli")
        .args(["-t", "-f", "ACTIVE,SSID", "dev", "wifi"])
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let Some(ssid) = line.strip_prefix("yes:") {
                let s = ssid.trim().to_string();
                if !s.is_empty() {
                    return (true, s);
                }
            }
        }
    }
    (false, String::new())
}

pub fn probe_bluetooth_and_brightness() -> (bool, Vec<BluetoothDeviceInfo>, Option<u8>) {
    let br = get_brightness();
    let powered = Command::new("bluetoothctl")
        .arg("show")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("Powered: yes"))
        .unwrap_or(false);
    let mut devices = Vec::new();
    if let Ok(out) = Command::new("bluetoothctl")
        .args(["devices", "Connected"])
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let mut parts = line.splitn(3, ' ');
            if parts.next() == Some("Device") {
                if let (Some(mac), Some(name)) = (parts.next(), parts.next()) {
                    let lname = name.to_lowercase();
                    let is_audio = ["headphone", "headset", "buds", "airpods", "speaker", "audio"]
                        .iter()
                        .any(|k| lname.contains(k));
                    devices.push(BluetoothDeviceInfo {
                        id: mac.to_string(),
                        name: name.trim().to_string(),
                        connected: true,
                        battery_percent: None,
                        is_audio,
                    });
                }
            }
        }
    }
    (powered, devices, br)
}

static INHIBITOR: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);

pub fn set_caffeine(enable: bool) -> bool {
    use std::os::unix::process::CommandExt;
    let Ok(mut slot) = INHIBITOR.lock() else { return false };
    if let Some(mut child) = slot.take() {
        if matches!(child.try_wait(), Ok(None)) {
            if enable {
                *slot = Some(child);
                return true;
            }
            // Stop both systemd-inhibit and its sleep child in their own process group.
            let _ = Command::new("kill").args(["-TERM", "--", &format!("-{}", child.id())]).status();
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    if enable {
        let Ok(mut child) = Command::new("systemd-inhibit")
            .args(["--what=idle", "sleep", "infinity"]).process_group(0).spawn()
        else { return false };
        std::thread::sleep(std::time::Duration::from_millis(50));
        if !matches!(child.try_wait(), Ok(None)) { return false; }
        *slot = Some(child);
    }
    true
}

pub fn cleanup_caffeine() {
    set_caffeine(false);
}

pub fn open_os_settings(section: &str) -> bool {
    let gnome_panel = match section {
        "wifi" | "network" => "wifi",
        "bluetooth" => "bluetooth",
        "sound" | "audio" => "sound",
        "display" | "brightness" => "display",
        "battery" | "power" => "power",
        _ => "overview",
    };
    if Command::new("gnome-control-center")
        .arg(gnome_panel)
        .spawn()
        .is_ok()
    {
        return true;
    }
    Command::new("systemsettings").spawn().is_ok()
}

fn fullscreen_window() -> Option<String> {
    let id = active_window()?;
    let props = query("xprop", &["-id", &id, "_NET_WM_STATE"])?;
    props.split([',', ' ']).any(|p| p == "_NET_WM_STATE_FULLSCREEN").then_some(id)
}

pub fn is_fullscreen_app_active() -> bool {
    fullscreen_window().is_some()
}

pub fn is_fullscreen_on_monitor(
    island_monitor_rect: Option<super::MonitorRect>,
    per_monitor_only: bool,
) -> bool {
    let Some(island) = island_monitor_rect.filter(|_| per_monitor_only) else {
        return is_fullscreen_app_active();
    };
    let Some(id) = fullscreen_window() else {
        return false;
    };
    // Keep the xprop result if the window manager cannot expose geometry.
    query("wmctrl", &["-lG"])
        .and_then(|list| super::wmctrl_geometry(&list, &id))
        .is_none_or(|window| super::contains_island_center(window, island))
}
