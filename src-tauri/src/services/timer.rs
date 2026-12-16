use crate::models::PomodoroState;

pub fn default_pomodoro(now_ms: i64) -> PomodoroState {
    PomodoroState {
        running: false,
        total_sec: 1500,
        remaining_sec: 1500,
        label: "Focus".into(),
        updated_at: now_ms,
    }
}

pub fn control_pomodoro(state: &mut PomodoroState, action: &str, minutes: Option<u32>, now_ms: i64) {
    let running = match action {
        "start" => true,
        "pause" | "reset" => false,
        "toggle" => !state.running,
        _ => return,
    };
    if running || action == "reset" {
        if let Some(minutes) = minutes {
            state.total_sec = minutes.clamp(1, 180) * 60;
        }
        if minutes.is_some() || action == "reset" || state.remaining_sec == 0 {
            state.remaining_sec = state.total_sec;
        }
    }
    state.running = running;
    state.updated_at = now_ms;
}

pub fn tick_pomodoro(state: &mut PomodoroState, now_ms: i64) -> bool {
    if !state.running {
        return false;
    }
    state.remaining_sec = state.remaining_sec.saturating_sub(1);
    state.updated_at = now_ms;
    if state.remaining_sec == 0 {
        state.running = false;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_clamp_duration_and_resume_after_pause() {
        let mut state = default_pomodoro(0);
        assert_eq!(state.remaining_sec, 1500);
        control_pomodoro(&mut state, "start", Some(0), 1);
        assert_eq!(state.total_sec, 60);
        assert!(!tick_pomodoro(&mut state, 1001));
        control_pomodoro(&mut state, "pause", None, 1002);
        assert!(!tick_pomodoro(&mut state, 2002));
        assert_eq!(state.updated_at, 1002);
        control_pomodoro(&mut state, "toggle", None, 2003);
        assert!(state.running);
        assert_eq!(state.remaining_sec, 59);
        control_pomodoro(&mut state, "reset", Some(u32::MAX), 2004);
        assert!(!state.running);
        assert_eq!(state.remaining_sec, 180 * 60);
    }

    #[test]
    fn completion_fires_once_and_allows_restart() {
        let mut state = default_pomodoro(0);
        state.remaining_sec = 1;
        control_pomodoro(&mut state, "start", None, 1);
        assert!(tick_pomodoro(&mut state, 1001));
        assert!(!state.running);
        assert_eq!(state.remaining_sec, 0);
        assert!(!tick_pomodoro(&mut state, 2001));
        control_pomodoro(&mut state, "start", None, 2002);
        assert_eq!(state.remaining_sec, state.total_sec);
    }
}
