use crate::models::{
    AiAlertItem as AiAlert, CalendarMeeting as CalendarEvent, ContextSnapshot,
    LanShareSession as LanShareStatus, LiveActivityCard, MediaSnapshot, PomodoroState,
    SmartClipboardCard,
};
use std::collections::HashSet;

pub struct LiveStackInput<'a> {
    pub alerts: &'a [AiAlert],
    pub smart_clip: Option<&'a SmartClipboardCard>,
    pub pomodoro: &'a PomodoroState,
    pub upcoming_meeting: Option<&'a CalendarEvent>,
    pub lan_share: &'a LanShareStatus,
    pub media: &'a MediaSnapshot,
    pub context: &'a ContextSnapshot,
    pub zen_mode: bool,
    pub dismissed_ids: &'a HashSet<String>,
    pub now_ms: i64,
}

pub fn build_live_stack(input: LiveStackInput<'_>) -> Vec<LiveActivityCard> {
    let mut cards = Vec::new();
    let mut add = |id: String, kind: &str, priority, title: &str, subtitle: &str, badge, actionable| {
        if !input.dismissed_ids.contains(&id) {
            cards.push(LiveActivityCard {
                id,
                kind: kind.into(),
                priority,
                title: title.into(),
                subtitle: subtitle.into(),
                badge,
                actionable,
            });
        }
    };

    for alert in input.alerts {
        if !alert.read || matches!(alert.status.as_str(), "waiting" | "error") {
            add(format!("ai:{}", alert.id), "ai_alert", 0, &alert.title,
                &alert.message, Some(alert.status.clone()), alert.actionable);
        }
    }
    if let Some(card) = input.smart_clip.filter(|card| !input.zen_mode && card.expires_at > input.now_ms) {
        add(format!("clip:{}", card.id), "smart_clip", 1, &card.title, &card.subtitle, None, true);
    }
    if let Some(event) = input.upcoming_meeting {
        if (-300_000..=900_000).contains(&event.start_at.saturating_sub(input.now_ms)) {
            add(format!("meeting:{}", event.id), "meeting", 2, &event.title,
                &event.source, None, event.join_url.is_some());
        }
    }
    if input.pomodoro.running || (input.pomodoro.remaining_sec > 0
        && input.pomodoro.remaining_sec < input.pomodoro.total_sec) {
        let seconds = input.pomodoro.remaining_sec;
        let badge = format!("{:02}:{:02}", seconds / 60, seconds % 60);
        add("pomodoro:active".into(), "pomodoro", 2, &input.pomodoro.label, "", Some(badge), true);
    }
    let lan = input.lan_share;
    if lan.active {
        add("lan:active".into(), "lan_drop", 2, &lan.file_name, &lan.url, None, true);
    }
    let media = input.media;
    if media.state == "playing" && !media.title.trim().is_empty() {
        add("media:now".into(), "media", 3, &media.title, &media.artist, None, true);
    }
    let app = &input.context.active_app;
    if app.category != "other" && !input.context.suggestions.is_empty() {
        add(format!("ctx:{}", app.category), "context", 3, &app.process_name,
            &app.window_title, None, true);
    }
    cards.sort_by_key(|card| card.priority);
    cards
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::{smart_clipboard::detect_smart_card, timer::default_pomodoro};

    fn stack(zen_mode: bool, running: bool) -> Vec<LiveActivityCard> {
        let alert = AiAlert {
            id: "test".into(), agent_id: "test".into(), agent_name: String::new(),
            title: String::new(), message: String::new(), status: "waiting".into(),
            severity: String::new(), sound: false, flash: false, actionable: true,
            decision: None, reply_text: None, created_at: 0, read: true,
        };
        let clip = detect_smart_card("https://example.com", 0).unwrap();
        let timer = PomodoroState { running, remaining_sec: 65, ..default_pomodoro(0) };
        let media = MediaSnapshot {
            state: "playing".into(), title: "Track".into(), ..Default::default()
        };
        let context = ContextSnapshot {
            active_app: crate::models::ActiveAppInfo {
                process_name: String::new(), window_title: String::new(), pid: None,
                category: "other".into(), updated_at: 0,
            },
            suggestions: vec![],
        };
        build_live_stack(LiveStackInput {
            alerts: &[alert],
            smart_clip: Some(&clip),
            pomodoro: &timer,
            upcoming_meeting: None,
            lan_share: &LanShareStatus::default(),
            media: &media,
            context: &context,
            zen_mode,
            dismissed_ids: &HashSet::new(),
            now_ms: 1,
        })
    }

    #[test]
    fn orders_all_priority_tiers() {
        let cards = stack(false, true);
        let tiers: Vec<_> = cards.iter().map(|card| (card.priority, card.kind.as_str())).collect();
        assert_eq!(tiers, [(0, "ai_alert"), (1, "smart_clip"), (2, "pomodoro"), (3, "media")]);
    }

    #[test]
    fn zen_hides_clip_and_keeps_running_pomodoro() {
        let cards = stack(true, true);
        assert!(!cards.iter().any(|card| card.kind == "smart_clip"));
        let timer = cards.iter().find(|card| card.id == "pomodoro:active").unwrap();
        assert_eq!(timer.priority, 2);
        assert_eq!(timer.badge.as_deref(), Some("01:05"));
    }

    #[test]
    fn paused_pomodoro_keeps_remaining_time() {
        let cards = stack(false, false);
        let card = cards.iter().find(|c| c.id == "pomodoro:active").unwrap();
        assert_eq!(card.badge.as_deref(), Some("01:05"));
    }
}
