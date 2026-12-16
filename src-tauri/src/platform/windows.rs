mod file_transfer;
pub(crate) use file_transfer::{copy_files_to_clipboard, read_clipboard_files, try_drag};

use crate::models::MediaSnapshot;
use chrono::Utc;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::sync::{Mutex, OnceLock};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionMediaProperties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    GetMonitorInfoW, MonitorFromWindow, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, MONITORINFO, MONITOR_DEFAULTTONEAREST, SRCCOPY,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowLongW,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, ShowWindow, SwitchToThisWindow, GWL_STYLE, SM_CXSCREEN, SM_CYSCREEN,
    SW_RESTORE, SW_SHOW, WS_CAPTION,
};

static SMTC_THUMB_CACHE: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();
const MAX_SMTC_THUMB_BYTES: u64 = 512 * 1024;

fn process_basename(pid: u32) -> Option<String> {
    // Allow long Win32 paths. Close the process handle on both query outcomes.
    let mut path = vec![0u16; 32_768];
    let mut len = path.len() as u32;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
    }
    let path = OsString::from_wide(&path[..len as usize]);
    Some(std::path::Path::new(&path).file_name()?.to_string_lossy().into_owned())
}

pub fn get_active_app() -> crate::models::ActiveAppInfo {
    let mut app = super::unknown_active_app();
    let mut pid = 0;
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return app;
        }
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let len = GetWindowTextLengthW(hwnd).clamp(0, 32_767) as usize;
        if len > 0 {
            let mut title = vec![0u16; len + 1];
            let read = GetWindowTextW(hwnd, &mut title);
            if read > 0 {
                app.window_title = String::from_utf16_lossy(&title[..read as usize]);
            }
        }
    }
    if pid != 0 {
        app.pid = Some(pid);
        if let Some(name) = process_basename(pid) {
            app.process_name = name;
        }
    }
    app
}

pub fn get_active_media() -> MediaSnapshot {
    let now = Utc::now().timestamp_millis();
    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return MediaSnapshot { updated_at: now, ..Default::default() };
    };
    let Ok(manager) = op.get() else {
        return MediaSnapshot { updated_at: now, ..Default::default() };
    };
    let Ok(session) = manager.GetCurrentSession() else {
        return MediaSnapshot { updated_at: now, ..Default::default() };
    };

    let source_raw = session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default();
    let source_app = clean_source_name(&source_raw);

    let playback = session.GetPlaybackInfo().ok();
    let state = match playback.and_then(|p| p.PlaybackStatus().ok()) {
        Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing) => "playing",
        Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused) => "paused",
        Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped) => "stopped",
        _ => "paused",
    }
    .to_string();

    let (title, artist, album, props_opt) =
        match session.TryGetMediaPropertiesAsync().and_then(|o| o.get()) {
            Ok(props) => (
                props.Title().map(|s| s.to_string()).unwrap_or_default(),
                props.Artist().map(|s| s.to_string()).unwrap_or_default(),
                props.AlbumTitle().map(|s| s.to_string()).unwrap_or_default(),
                Some(props),
            ),
            Err(_) => (String::new(), String::new(), String::new(), None),
        };

    if title.trim().is_empty() {
        return MediaSnapshot { updated_at: now, ..Default::default() };
    }

    let thumb_key = format!("{source_app}|{title}|{artist}|{album}");
    let cached_art = SMTC_THUMB_CACHE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|(k, v)| if k == &thumb_key { Some(v.clone()) } else { None }));
    let artwork_url = cached_art.or_else(|| {
        let props = props_opt.as_ref()?;
        let data_url = read_smtc_thumbnail_data_url(props)?;
        if let Ok(mut g) = SMTC_THUMB_CACHE.get_or_init(|| Mutex::new(None)).lock() {
            *g = Some((thumb_key, data_url.clone()));
        }
        Some(data_url)
    });

    let (position_sec, duration_sec) = match session.GetTimelineProperties() {
        Ok(tl) => {
            let pos = tl.Position().map(|d| d.Duration as f64 / 10_000_000.0).unwrap_or(0.0);
            let dur = tl.EndTime().map(|d| d.Duration as f64 / 10_000_000.0).unwrap_or(0.0);
            (pos.max(0.0), dur.max(0.0))
        }
        Err(_) => (0.0, 0.0),
    };

    MediaSnapshot {
        title,
        artist,
        album,
        source_app,
        artwork_url,
        position_sec,
        duration_sec,
        state,
        updated_at: now,
    }
}

pub fn send_media_command(cmd: &str) -> bool {
    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return false;
    };
    let Ok(manager) = op.get() else { return false };
    let Ok(session) = manager.GetCurrentSession() else { return false };

    let res = match cmd {
        "toggle" => session.TryTogglePlayPauseAsync().and_then(|o| o.get()),
        "play" => session.TryPlayAsync().and_then(|o| o.get()),
        "pause" => session.TryPauseAsync().and_then(|o| o.get()),
        "next" => session.TrySkipNextAsync().and_then(|o| o.get()),
        "previous" => session.TrySkipPreviousAsync().and_then(|o| o.get()),
        _ => return false,
    };
    res.unwrap_or(false)
}

struct FocusTarget {
    self_pid: u32,
    pid_hint: Option<u32>,
    hint_lower: String,
    best_score: u8,
    found_hwnd: Option<HWND>,
}

fn normalize_app_token(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .trim_end_matches(".exe")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

pub(crate) fn matches_app_executable(app_hint_lower: &str, exe_basename: &str) -> bool {
    let hint_norm = normalize_app_token(app_hint_lower);
    let exe_norm = normalize_app_token(exe_basename);
    if hint_norm.is_empty() || exe_norm.is_empty() {
        return false;
    }
    if exe_norm == hint_norm || exe_norm.contains(&hint_norm) || hint_norm.contains(&exe_norm) {
        return true;
    }
    let aliases: &[(&str, &[&str])] = &[
        ("antigravity", &["antigravity"]),
        ("chatgpt", &["chatgpt"]),
        ("codex", &["codex", "openaicodex"]),
        ("claudecode", &["claude", "claudecode"]),
        ("claude", &["claude"]),
        ("ollama", &["ollamaapp", "ollama"]),
        ("githubcopilot", &["code", "codeinsiders"]),
        ("copilot", &["code", "codeinsiders"]),
        ("geminicli", &["gemini"]),
        ("cursor", &["cursor"]),
        ("windsurf", &["windsurf"]),
        ("lmstudio", &["lmstudio"]),
        ("chrome", &["chrome"]),
        ("edge", &["msedge"]),
        ("brave", &["brave"]),
        ("firefox", &["firefox"]),
        ("spotify", &["spotify"]),
    ];
    for (key, exes) in aliases {
        if hint_norm == *key || hint_norm.contains(key) {
            if exes.iter().any(|e| exe_norm == *e || exe_norm.contains(e)) {
                return true;
            }
        }
    }
    false
}

fn is_ignored_helper_title(title_lower: &str) -> bool {
    title_lower.contains("default ime")
        || title_lower.contains("msctfime")
        || title_lower == "gdi+ window"
        || title_lower == "program manager"
}

unsafe extern "system" fn enum_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let target = &mut *(lparam.0 as *mut FocusTarget);
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 || pid == target.self_pid {
        return BOOL(1);
    }

    let visible = IsWindowVisible(hwnd).as_bool();
    let iconic = IsIconic(hwnd).as_bool();

    let len = GetWindowTextLengthW(hwnd).clamp(0, 4096);
    let title = if len > 0 {
        let mut buf = vec![0u16; (len + 1) as usize];
        let read = GetWindowTextW(hwnd, &mut buf);
        if read > 0 {
            OsString::from_wide(&buf[..read as usize])
                .to_string_lossy()
                .to_lowercase()
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    if is_ignored_helper_title(&title) {
        return BOOL(1);
    }

    let mut rect = RECT::default();
    let has_size = GetWindowRect(hwnd, &mut rect).is_ok()
        && (rect.right - rect.left >= 120 && rect.bottom - rect.top >= 80);
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    let has_caption = (style & WS_CAPTION.0) != 0;
    let is_real_window = iconic || has_size || (!title.is_empty() && has_caption);

    let mut score: u8 = 0;

    if visible && is_real_window {
        if target.pid_hint == Some(pid) && (!title.is_empty() || has_size || iconic) {
            score = score.max(100);
        }
        if !target.hint_lower.is_empty() {
            if let Some(exe) = process_basename(pid) {
                if matches_app_executable(&target.hint_lower, &exe) {
                    // Prefer titled main window over untitled helper windows
                    let exe_score = if !title.is_empty() { 95 } else { 88 };
                    score = score.max(exe_score);
                }
            }
            if !title.is_empty() && title.contains(&target.hint_lower) {
                score = score.max(75);
            }
        }
    } else if !visible && is_real_window && !target.hint_lower.is_empty() {
        // Fallback for tray-minimized GUI apps (e.g. ChatGPT, Ollama app)
        if let Some(exe) = process_basename(pid) {
            if matches_app_executable(&target.hint_lower, &exe) && (has_caption || !title.is_empty()) {
                let tray_score = if !title.is_empty() { 55 } else { 45 };
                score = score.max(tray_score);
            }
        }
    }

    if score > target.best_score {
        target.best_score = score;
        target.found_hwnd = Some(hwnd);
        if score >= 100 {
            return BOOL(0);
        }
    }

    BOOL(1)
}

/// Strictly uses SwitchToThisWindow only (NEVER AttachThreadInput) per Axiom Island invariant.
pub fn focus_app_window(app_hint: &str, pid_hint: Option<u32>) -> bool {
    let mut target = FocusTarget {
        self_pid: std::process::id(),
        pid_hint,
        hint_lower: app_hint.trim().to_lowercase(),
        best_score: 0,
        found_hwnd: None,
    };

    unsafe {
        let _ = EnumWindows(
            Some(enum_window_cb),
            LPARAM(&mut target as *mut FocusTarget as isize),
        );
        if let Some(hwnd) = target.found_hwnd {
            if !IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            SwitchToThisWindow(hwnd, true);
            return true;
        }
    }
    false
}

pub fn get_cursor_screen_pos() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_ok() {
            return Some((pt.x, pt.y));
        }
    }
    None
}

pub fn is_left_mouse_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
}

pub fn capture_screen_png(out_path: &std::path::Path) -> Result<(u32, u32), String> {
    unsafe {
        let width = GetSystemMetrics(SM_CXSCREEN);
        let height = GetSystemMetrics(SM_CYSCREEN);
        if width <= 0 || height <= 0 {
            return Err("Không lấy được kích thước màn hình".into());
        }
        let hdc_screen = GetDC(HWND::default());
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        let hbm = CreateCompatibleBitmap(hdc_screen, width, height);
        let old = SelectObject(hdc_mem, hbm);
        let _ = BitBlt(hdc_mem, 0, 0, width, height, hdc_screen, 0, 0, SRCCOPY);

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bgra = vec![0u8; (width * height * 4) as usize];
        GetDIBits(
            hdc_mem,
            hbm,
            0,
            height as u32,
            Some(bgra.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        SelectObject(hdc_mem, old);
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(HWND::default(), hdc_screen);

        // Convert BGRA -> RGBA
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }

        let file = std::fs::File::create(out_path).map_err(|e| e.to_string())?;
        let w = std::io::BufWriter::new(file);
        let mut encoder = png::Encoder::new(w, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&bgra).map_err(|e| e.to_string())?;
        Ok((width as u32, height as u32))
    }
}

fn clean_source_name(raw: &str) -> String {
    let low = raw.to_lowercase();
    if low.contains("chrome") {
        "Chrome".into()
    } else if low.contains("msedge") || low.contains("edge") {
        "Edge".into()
    } else if low.contains("brave") {
        "Brave".into()
    } else if low.contains("firefox") {
        "Firefox".into()
    } else if low.contains("spotify") {
        "Spotify".into()
    } else if low.contains("vlc") {
        "VLC".into()
    } else {
        raw.split('!')
            .next()
            .unwrap_or(raw)
            .split('.')
            .next_back()
            .unwrap_or("Media")
            .to_string()
    }
}

pub fn is_fullscreen_app_active() -> bool {
    unsafe {
        if let Ok(state) = SHQueryUserNotificationState() {
            return state == QUNS_BUSY
                || state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_PRESENTATION_MODE;
        }
    }
    false
}

pub(crate) fn rect_covers_monitor_and_matches_island(
    window: RECT,
    monitor: RECT,
    island: super::MonitorRect,
) -> bool {
    let bounds = (
        monitor.left,
        monitor.top,
        monitor.right.abs_diff(monitor.left),
        monitor.bottom.abs_diff(monitor.top),
    );
    window.left <= monitor.left.saturating_add(2)
        && window.top <= monitor.top.saturating_add(2)
        && window.right >= monitor.right.saturating_sub(2)
        && window.bottom >= monitor.bottom.saturating_sub(2)
        && super::contains_island_center(bounds, island)
}

pub fn is_fullscreen_on_monitor(
    island_monitor_rect: Option<super::MonitorRect>,
    per_monitor_only: bool,
) -> bool {
    let Some(island) = island_monitor_rect.filter(|_| per_monitor_only) else {
        return is_fullscreen_app_active();
    };
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() || !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }
        let mut pid = 0;
        if GetWindowThreadProcessId(fg, Some(&mut pid)) == 0 || pid == std::process::id() {
            return false;
        }
        let mut class = [0u16; 256];
        let len = GetClassNameW(fg, &mut class) as usize;
        if len == 0 || matches!(
            String::from_utf16_lossy(&class[..len]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        let mut rect = RECT::default();
        let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetWindowRect(fg, &mut rect).is_err()
            || !GetMonitorInfoW(monitor, &mut info).as_bool()
            || !rect_covers_monitor_and_matches_island(rect, info.rcMonitor, island)
        {
            return false;
        }
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        style & WS_CAPTION.0 == 0 || is_fullscreen_app_active()
    }
}

#[cfg(test)]
mod fullscreen_tests {
    use super::{rect_covers_monitor_and_matches_island as matches, RECT};

    const PRIMARY: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn fullscreen_on_island_monitor_allows_two_pixel_inset() {
        let island = (0, 0, 1920, 1080);
        let inset = RECT { left: 2, top: 2, right: 1918, bottom: 1078 };
        assert!(matches(inset, PRIMARY, island));
        assert!(!matches(RECT { bottom: 1077, ..inset }, PRIMARY, island));
    }

    #[test]
    fn gaming_elsewhere_keeps_island_visible() {
        let left = RECT { left: -2560, top: -360, right: 0, bottom: 1080 };
        let island = (-2560, -360, 2560, 1440);
        assert!(!matches(PRIMARY, PRIMARY, island));
        assert!(matches(left, left, island));
        assert!(!matches(left, left, (0, 0, 1920, 1080)));
        assert!(!matches(PRIMARY, PRIMARY, (0, 1080, 1920, 1080)));
    }

    #[test]
    fn matches_ai_app_executables_by_hint() {
        use super::matches_app_executable;
        assert!(matches_app_executable("antigravity", "Antigravity.exe"));
        assert!(matches_app_executable("chatgpt", "ChatGPT.exe"));
        assert!(matches_app_executable("ollama", "ollama app.exe"));
        assert!(matches_app_executable("codex", "codex.exe"));
        assert!(matches_app_executable("github copilot", "Code.exe"));
        assert!(!matches_app_executable("chatgpt", "Antigravity.exe"));
    }
}

fn read_smtc_thumbnail_data_url(
    props: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<String> {
    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let size_u64 = stream.Size().ok()?;
    if size_u64 == 0 || size_u64 > MAX_SMTC_THUMB_BYTES {
        return None;
    }
    let size = size_u64 as u32;
    let content_type = stream
        .ContentType()
        .map(|s| s.to_string())
        .unwrap_or_default();
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let loaded = reader.LoadAsync(size).ok()?.get().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let _ = reader.Close();

    let mime = if content_type.starts_with("image/") {
        content_type
    } else if buf.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg".to_string()
    } else {
        "image/png".to_string()
    };
    Some(format!("data:{mime};base64,{}", crate::services::base64_util::base64_encode(&buf)))
}
