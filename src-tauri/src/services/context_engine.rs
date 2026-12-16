use crate::models::{ActiveAppInfo, ContextActionSuggestion, ContextSnapshot};

pub fn classify_app(process_name: &str, window_title: &str) -> String {
    let haystack = format!("{} {}", process_name, window_title).to_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|term| haystack.contains(term));

    if has(&["windows terminal", "wt.exe", "powershell", "cmd.exe", "alacritty", "kitty", "iterm", "terminal", "bash", "zsh", "fish", "konsole", "xterm", "tmux"]) {
        "terminal"
    } else if has(&["zoom", "microsoft teams", "teams.exe", "google meet", "webex", "skype", "facetime", "meeting", "conference", "huddle"]) {
        "meeting"
    } else if has(&["figma", "sketch", "photoshop", "illustrator", "indesign", "adobe xd", "canva", "blender", "affinity", "procreate", "coreldraw", "gimp", "inkscape"]) {
        "design"
    } else if has(&["visual studio", "vscode", "vs code", "cursor", "zed", "windsurf", "intellij", "pycharm", "webstorm", "goland", "rustrover", "neovim", "nvim", "emacs", "sublime", "devenv", "xcode", ".rs", ".ts", ".tsx", ".py", ".js", "pull request"]) {
        "coding"
    } else if has(&["spotify", "vlc", "youtube", "netflix", "plex", "foobar", "apple music", "music", "mpv", "iina", "twitch", "tidal"]) {
        "media"
    } else if has(&["chrome", "firefox", "msedge", "microsoft edge", "brave", "opera", "vivaldi", "safari", "chromium", "arc browser", "browser"]) {
        "browser"
    } else {
        "other"
    }
    .to_string()
}

fn suggestion(id: &str, label: &str, action_type: &str, payload: String) -> ContextActionSuggestion {
    ContextActionSuggestion {
        id: id.into(),
        label: label.into(),
        action_type: action_type.into(),
        payload,
    }
}

pub fn build_context_snapshot(mut app: ActiveAppInfo) -> ContextSnapshot {
    app.category = classify_app(&app.process_name, &app.window_title);
    let title = app.window_title.clone();
    let suggestions = match app.category.as_str() {
        "coding" => vec![
            suggestion("context-note", "Capture code note", "note", title),
            suggestion("context-terminal", "Open terminal", "terminal", String::new()),
        ],
        "meeting" => vec![
            suggestion("context-meeting-note", "Capture meeting note", "note", title),
            suggestion("context-timer", "Start focus timer", "pomodoro", "25".into()),
        ],
        "design" => vec![
            suggestion("context-note", "Capture design note", "note", title),
            suggestion("context-shelf", "Open shelf", "shelf", String::new()),
        ],
        "terminal" => vec![
            suggestion("context-command", "Capture command", "clipboard", title),
            suggestion("context-note", "Open notes", "notes", String::new()),
        ],
        "browser" => vec![
            suggestion("context-bookmark", "Save bookmark", "bookmark", title),
            suggestion("context-note", "Capture page note", "note", String::new()),
        ],
        "media" => vec![
            suggestion("context-media", "Open media controls", "media", String::new()),
            suggestion("context-timer", "Start focus timer", "pomodoro", "25".into()),
        ],
        _ => vec![
            suggestion("context-note", "Capture note", "note", title),
            suggestion("context-clipboard", "Open clipboard", "clipboard", String::new()),
        ],
    };
    ContextSnapshot { active_app: app, suggestions }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_apps() {
        assert_eq!(classify_app("Code", "main.rs"), "coding");
        assert_eq!(classify_app("Google Chrome", "Google Meet"), "meeting");
        assert_eq!(classify_app("Windows Terminal", "PowerShell"), "terminal");
    }

    #[test]
    fn snapshot_reclassifies_and_suggests() {
        let app = ActiveAppInfo {
            process_name: "figma".into(), window_title: "Board".into(), pid: None,
            category: "other".into(), updated_at: 1,
        };
        let snapshot = build_context_snapshot(app);
        assert_eq!(snapshot.active_app.category, "design");
        assert!((2..=3).contains(&snapshot.suggestions.len()));
    }
}
