use crate::models::{ActiveAppInfo, AudioOutputDevice, BluetoothDeviceInfo, MediaSnapshot};
use std::process::Command;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub mod windows_cc;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "windows")]
pub(crate) use windows::read_clipboard_files;

pub fn copy_files_to_clipboard(paths: &[String]) -> bool {
    if paths.is_empty() || paths.iter().any(|p| p.is_empty() || !std::path::Path::new(p).exists()) {
        return false;
    }
    let Some(absolute) = paths.iter().map(|p| {
        std::path::absolute(p).ok()?.into_os_string().into_string().ok()
    }).collect::<Option<Vec<_>>>() else { return false };
    let paths = absolute.as_slice();
    #[cfg(target_os = "windows")]
    { windows::copy_files_to_clipboard(paths) }
    #[cfg(target_os = "macos")]
    { macos::copy_files_to_clipboard(paths) }
    #[cfg(target_os = "linux")]
    { linux::copy_files_to_clipboard(paths) }
}

pub fn start_outbound_file_drag(path: &str) -> Result<String, String> {
    if !std::path::Path::new(path).exists() {
        return Err("file_not_found".into());
    }
    #[cfg(target_os = "windows")]
    if std::path::absolute(path).is_ok_and(|p| p.to_str().is_some_and(windows::try_drag)) {
        return Ok("dragged".into());
    }
    if copy_files_to_clipboard(&[path.to_owned()]) {
        Ok("copied".into())
    } else {
        Err("clipboard_unavailable".into())
    }
}

#[cfg(any(target_os = "linux", test))]
fn file_uri_list(paths: &[String]) -> Option<String> {
    let mut result = String::new();
    for path in paths {
        let url = reqwest::Url::from_file_path(path).ok()?;
        result.push_str(url.as_str());
        result.push_str("\r\n");
    }
    Some(result)
}

#[cfg(any(target_os = "macos", target_os = "linux", test))]
fn run_clipboard_tool(command: &mut Command, input: Option<&str>) -> bool {
    use std::io::Write;
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let Ok(mut child) = command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let stdin = child.stdin.take();
    // A blocked pipe must not defeat the deadline if the desktop is unavailable.
    let writer = input.zip(stdin).map(|(data, mut pipe)| {
        let data = data.to_owned();
        std::thread::spawn(move || pipe.write_all(data.as_bytes()).is_ok())
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success() && writer.is_none_or(|w| w.join().unwrap_or(false)),
            Ok(None) if start.elapsed() < Duration::from_secs(3) => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
#[test]
fn clipboard_uri_list_escapes_paths_and_missing_tool_fails_cleanly() {
    let path = std::env::temp_dir().join("two words #1.png");
    let uri = file_uri_list(&[path.to_str().unwrap().to_owned()]).unwrap();
    assert!(uri.starts_with("file:///"));
    assert!(uri.ends_with("two%20words%20%231.png\r\n"));
    assert!(!run_clipboard_tool(&mut Command::new("axiom-nonexistent-clipboard-tool"), Some(&uri)));
}

fn unknown_active_app() -> ActiveAppInfo {
    ActiveAppInfo {
        process_name: "Unknown".into(),
        window_title: String::new(),
        pid: None,
        category: "other".into(),
        updated_at: chrono::Utc::now().timestamp_millis(),
    }
}

pub fn get_active_app() -> ActiveAppInfo {
    #[cfg(target_os = "windows")]
    {
        windows::get_active_app()
    }
    #[cfg(target_os = "macos")]
    {
        macos::get_active_app()
    }
    #[cfg(target_os = "linux")]
    {
        linux::get_active_app()
    }
}

pub fn get_active_media() -> MediaSnapshot {
    #[cfg(target_os = "windows")]
    {
        windows::get_active_media()
    }
    #[cfg(target_os = "macos")]
    {
        macos::get_active_media()
    }
    #[cfg(target_os = "linux")]
    {
        linux::get_active_media()
    }
}

pub fn send_media_command(cmd: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::send_media_command(cmd)
    }
    #[cfg(target_os = "macos")]
    {
        macos::send_media_command(cmd)
    }
    #[cfg(target_os = "linux")]
    {
        linux::send_media_command(cmd)
    }
}

pub fn focus_app_window(app_hint: &str, pid_hint: Option<u32>) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::focus_app_window(app_hint, pid_hint)
    }
    #[cfg(target_os = "macos")]
    {
        macos::focus_app_window(app_hint, pid_hint)
    }
    #[cfg(target_os = "linux")]
    {
        linux::focus_app_window(app_hint, pid_hint)
    }
}

pub fn get_cursor_screen_pos() -> Option<(i32, i32)> {
    #[cfg(target_os = "windows")]
    {
        windows::get_cursor_screen_pos()
    }
    #[cfg(target_os = "macos")]
    {
        macos::get_cursor_screen_pos()
    }
    #[cfg(target_os = "linux")]
    {
        linux::get_cursor_screen_pos()
    }
}

pub fn is_left_mouse_down() -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::is_left_mouse_down()
    }
    #[cfg(target_os = "macos")]
    {
        macos::is_left_mouse_down()
    }
    #[cfg(target_os = "linux")]
    {
        linux::is_left_mouse_down()
    }
}

pub fn capture_screen_png(out_path: &std::path::Path) -> Result<(u32, u32), String> {
    #[cfg(target_os = "windows")]
    {
        windows::capture_screen_png(out_path)
    }
    #[cfg(target_os = "macos")]
    {
        macos::capture_screen_png(out_path)
    }
    #[cfg(target_os = "linux")]
    {
        linux::capture_screen_png(out_path)
    }
}

pub fn open_path(target: &str) -> bool {
    if target.trim().is_empty() {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        // ShellExecuteW: no cmd.exe, zero console flash, URLs with '&' stay intact.
        windows_cc::shell_open(target)
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(target).spawn().is_ok()
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open").arg(target).spawn().is_ok()
    }
}

pub fn reveal_in_file_manager(target: &str) -> bool {
    if target.trim().is_empty() {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("explorer")
            .creation_flags(0x0800_0000)
            .arg(format!("/select,{target}"))
            .spawn()
            .is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").args(["-R", target]).spawn().is_ok()
    }
    #[cfg(target_os = "linux")]
    {
        let parent = std::path::Path::new(target)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| target.to_string());
        Command::new("xdg-open").arg(parent).spawn().is_ok()
    }
}

pub fn get_auto_launch() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "AxiomIslandRust",
            ])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").unwrap_or_default();
        std::path::Path::new(&home)
            .join("Library/LaunchAgents/com.knguyen.axiom-island-rust.plist")
            .exists()
    }
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var("HOME").unwrap_or_default();
        std::path::Path::new(&home)
            .join(".config/autostart/axiom-island-rust.desktop")
            .exists()
    }
}

pub fn set_auto_launch(enable: bool) -> bool {
    let exe = match std::env::current_exe() {
        Ok(p) => p.to_string_lossy().to_string(),
        Err(_) => return false,
    };

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        if enable {
            Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "AxiomIslandRust",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &format!("\"{exe}\""),
                    "/f",
                ])
                .creation_flags(0x0800_0000)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else {
            Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "AxiomIslandRust",
                    "/f",
                ])
                .creation_flags(0x0800_0000)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").unwrap_or_default();
        let dir = std::path::Path::new(&home).join("Library/LaunchAgents");
        let plist = dir.join("com.knguyen.axiom-island-rust.plist");
        if enable {
            let _ = std::fs::create_dir_all(&dir);
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>com.knguyen.axiom-island-rust</string>
<key>ProgramArguments</key><array><string>{exe}</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>"#
            );
            std::fs::write(plist, xml).is_ok()
        } else {
            let _ = std::fs::remove_file(plist);
            true
        }
    }
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var("HOME").unwrap_or_default();
        let dir = std::path::Path::new(&home).join(".config/autostart");
        let desktop = dir.join("axiom-island-rust.desktop");
        if enable {
            let _ = std::fs::create_dir_all(&dir);
            let content = format!(
                "[Desktop Entry]\nType=Application\nName=Axiom Island Rust\nExec=\"{exe}\"\nX-GNOME-Autostart-enabled=true\n"
            );
            std::fs::write(desktop, content).is_ok()
        } else {
            let _ = std::fs::remove_file(desktop);
            true
        }
    }
}

// ===== v2.1 CONTROL CENTER PLATFORM DISPATCH =====

pub fn get_volume() -> Option<(u8, bool)> {
    #[cfg(target_os = "windows")]
    {
        windows_cc::get_volume()
    }
    #[cfg(target_os = "macos")]
    {
        macos::get_volume()
    }
    #[cfg(target_os = "linux")]
    {
        linux::get_volume()
    }
}

pub fn set_volume(percent: u8) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows_cc::set_volume(percent)
    }
    #[cfg(target_os = "macos")]
    {
        macos::set_volume(percent)
    }
    #[cfg(target_os = "linux")]
    {
        linux::set_volume(percent)
    }
}

pub fn toggle_mute() -> Option<bool> {
    #[cfg(target_os = "windows")]
    {
        windows_cc::toggle_mute()
    }
    #[cfg(target_os = "macos")]
    {
        macos::toggle_mute()
    }
    #[cfg(target_os = "linux")]
    {
        linux::toggle_mute()
    }
}

pub fn list_audio_outputs() -> Vec<AudioOutputDevice> {
    #[cfg(target_os = "windows")]
    {
        windows_cc::list_audio_outputs()
    }
    #[cfg(target_os = "macos")]
    {
        macos::list_audio_outputs()
    }
    #[cfg(target_os = "linux")]
    {
        linux::list_audio_outputs()
    }
}

pub fn set_audio_output(device_id: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows_cc::set_audio_output(device_id)
    }
    #[cfg(target_os = "macos")]
    {
        macos::set_audio_output(device_id)
    }
    #[cfg(target_os = "linux")]
    {
        linux::set_audio_output(device_id)
    }
}

pub fn get_battery() -> (Option<u8>, bool) {
    #[cfg(target_os = "windows")]
    {
        windows_cc::get_battery()
    }
    #[cfg(target_os = "macos")]
    {
        macos::get_battery()
    }
    #[cfg(target_os = "linux")]
    {
        linux::get_battery()
    }
}

pub fn get_brightness_fast() -> Option<u8> {
    #[cfg(target_os = "windows")]
    {
        windows_cc::get_brightness_ddc()
    }
    #[cfg(target_os = "macos")]
    {
        macos::get_brightness()
    }
    #[cfg(target_os = "linux")]
    {
        linux::get_brightness()
    }
}

pub fn set_brightness(percent: u8) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows_cc::set_brightness(percent)
    }
    #[cfg(target_os = "macos")]
    {
        macos::set_brightness(percent)
    }
    #[cfg(target_os = "linux")]
    {
        linux::set_brightness(percent)
    }
}

pub fn probe_wifi() -> (bool, String) {
    #[cfg(target_os = "windows")]
    {
        windows_cc::probe_wifi()
    }
    #[cfg(target_os = "macos")]
    {
        macos::probe_wifi()
    }
    #[cfg(target_os = "linux")]
    {
        linux::probe_wifi()
    }
}

pub fn probe_bluetooth_and_brightness() -> (bool, Vec<BluetoothDeviceInfo>, Option<u8>) {
    #[cfg(target_os = "windows")]
    {
        windows_cc::probe_bluetooth_and_brightness()
    }
    #[cfg(target_os = "macos")]
    {
        macos::probe_bluetooth_and_brightness()
    }
    #[cfg(target_os = "linux")]
    {
        linux::probe_bluetooth_and_brightness()
    }
}

pub fn cleanup_caffeine() {
    #[cfg(target_os = "macos")]
    macos::cleanup_caffeine();
    #[cfg(target_os = "linux")]
    linux::cleanup_caffeine();
}

pub fn set_caffeine(enable: bool) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows_cc::set_caffeine(enable)
    }
    #[cfg(target_os = "macos")]
    {
        macos::set_caffeine(enable)
    }
    #[cfg(target_os = "linux")]
    {
        linux::set_caffeine(enable)
    }
}

pub fn open_os_settings(section: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows_cc::shell_open(windows_cc::open_settings_uri(section))
    }
    #[cfg(target_os = "macos")]
    {
        macos::open_os_settings(section)
    }
    #[cfg(target_os = "linux")]
    {
        linux::open_os_settings(section)
    }
}

type MonitorRect = (i32, i32, u32, u32);

#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn parse_geometry(mut fields: std::str::SplitWhitespace<'_>) -> Option<MonitorRect> {
    let x = fields.next()?.parse().ok()?;
    let y = fields.next()?.parse().ok()?;
    let w = fields.next()?.parse().ok()?;
    let h = fields.next()?.parse().ok()?;
    (w > 0 && h > 0).then_some((x, y, w, h))
}

#[cfg(any(target_os = "linux", test))]
fn wmctrl_geometry(list: &str, active: &str) -> Option<MonitorRect> {
    // xdotool returns a decimal XID, while xprop and wmctrl use hexadecimal.
    fn xid(value: &str) -> Option<u64> {
        match value.strip_prefix("0x") {
            Some(hex) => u64::from_str_radix(hex, 16).ok(),
            None => value.parse().ok(),
        }
    }
    let wanted = xid(active)?;
    list.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        if xid(fields.next()?)? != wanted {
            return None;
        }
        fields.next()?; // Desktop index
        parse_geometry(fields)
    })
}

fn contains_island_center(bounds: MonitorRect, island: MonitorRect) -> bool {
    let (x, y, w, h) = bounds;
    let (ix, iy, iw, ih) = island;
    let dx = i64::from(ix) + i64::from(iw / 2) - i64::from(x);
    let dy = i64::from(iy) + i64::from(ih / 2) - i64::from(y);
    (0..i64::from(w)).contains(&dx) && (0..i64::from(h)).contains(&dy)
}

#[cfg(test)]
mod monitor_tests {
    use super::*;

    #[test]
    fn matches_wmctrl_geometry_with_decimal_or_hex_id() {
        let list = "0x12 0 0 0 1920 1080 host Other\n0x0000002a 1 -1920 0 1920 1080 host Game";
        let left = (-1920, 0, 1920, 1080);
        assert_eq!(wmctrl_geometry(list, "42"), Some(left));
        assert_eq!(wmctrl_geometry(list, "0x2a"), Some(left));
        assert_eq!(wmctrl_geometry(list, "43"), None);
        assert!(!contains_island_center(left, (0, 0, 1920, 1080)));
    }

    #[test]
    fn parses_accessibility_points_and_rejects_missing_geometry() {
        let top = parse_geometry("0\t-900\t1440\t900".split_whitespace()).unwrap();
        assert!(contains_island_center(top, (0, -900, 1440, 900)));
        assert!(!contains_island_center(top, (0, 0, 1440, 900)));
        assert!(parse_geometry("true".split_whitespace()).is_none());
        assert!(parse_geometry("0 0 0 1080".split_whitespace()).is_none());
    }
}

pub fn is_fullscreen_on_monitor(
    island_monitor_rect: Option<MonitorRect>,
    per_monitor_only: bool,
) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::is_fullscreen_on_monitor(island_monitor_rect, per_monitor_only)
    }
    #[cfg(target_os = "macos")]
    {
        macos::is_fullscreen_on_monitor(island_monitor_rect, per_monitor_only)
    }
    #[cfg(target_os = "linux")]
    {
        linux::is_fullscreen_on_monitor(island_monitor_rect, per_monitor_only)
    }
}
