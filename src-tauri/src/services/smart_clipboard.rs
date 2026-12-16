use crate::models::SmartClipboardCard;
use chrono::{Local, TimeZone};
use serde_json::Value;
use std::path::Path;

fn card(
    kind: &str,
    title: &str,
    subtitle: String,
    raw_value: &str,
    formatted_value: Option<String>,
    primary_action_label: &str,
    now_ms: i64,
) -> SmartClipboardCard {
    SmartClipboardCard {
        id: format!("smart-{kind}-{now_ms}"),
        kind: kind.into(),
        title: title.into(),
        subtitle,
        raw_value: raw_value.into(),
        formatted_value,
        primary_action_label: primary_action_label.into(),
        created_at: now_ms,
        expires_at: now_ms + 10_000,
    }
}

fn is_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    (matches!(bytes.len(), 4 | 7 | 9)
        && bytes.first() == Some(&b'#')
        && bytes[1..].iter().all(u8::is_ascii_hexdigit))
        || is_rgb_function(value)
}

fn is_rgb_function(value: &str) -> bool {
    if value.len() < 8 || !value.as_bytes()[..4].eq_ignore_ascii_case(b"rgb(") || !value.ends_with(')') {
        return false;
    }
    let parts: Vec<&str> = value[4..value.len() - 1].split(',').map(str::trim).collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            part.parse::<u16>().map(|channel| channel <= 255).unwrap_or(false)
        })
}

fn is_url(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && value[lower.find("://").unwrap_or(0) + 3..].chars().any(|_| true)
        && !value.chars().any(char::is_whitespace)
}

fn timestamp_value(value: &str) -> Option<String> {
    if !matches!(value.len(), 10 | 13) || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let raw = value.parse::<i64>().ok()?;
    let millis = if value.len() == 10 { raw.checked_mul(1_000)? } else { raw };
    Some(Local.timestamp_millis_opt(millis).single()?.format("%Y-%m-%d %H:%M:%S %Z").to_string())
}

pub fn detect_smart_card(raw: &str, now_ms: i64) -> Option<SmartClipboardCard> {
    if crate::services::clipboard::looks_like_secret(raw) {
        return None;
    }
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }

    if is_hex_color(value) {
        return Some(card(
            "hex_color",
            "Color",
            "Color value detected".into(),
            value,
            Some(value.into()),
            "Copy color",
            now_ms,
        ));
    }
    if is_url(value) {
        return Some(card(
            "url",
            "Link",
            "Web URL detected".into(),
            value,
            None,
            "Open URL",
            now_ms,
        ));
    }
    if (value.starts_with('{') || value.starts_with('['))
        && serde_json::from_str::<Value>(value).is_ok()
    {
        let formatted = serde_json::from_str::<Value>(value)
            .ok()
            .and_then(|json| serde_json::to_string_pretty(&json).ok());
        return Some(card(
            "json",
            "JSON",
            "Structured data detected".into(),
            value,
            formatted,
            "Copy JSON",
            now_ms,
        ));
    }
    if value.len() < 260
        && !value.contains(['\r', '\n'])
        && Path::new(value).exists()
    {
        return Some(card(
            "file_path",
            "File path",
            "Existing path detected".into(),
            value,
            None,
            "Open file",
            now_ms,
        ));
    }
    let lower = value.to_ascii_lowercase();
    if ["error:", "exception", "panicked at", "traceback", "ts23", "err_"]
        .iter()
        .any(|marker| lower.contains(marker))
    {
        return Some(card(
            "error_trace",
            "Error trace",
            "Error output detected".into(),
            value,
            None,
            "Copy error",
            now_ms,
        ));
    }
    if let Some(formatted) = timestamp_value(value) {
        return Some(card(
            "timestamp",
            "Timestamp",
            "Local time detected".into(),
            value,
            Some(formatted),
            "Copy time",
            now_ms,
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_smart_clipboard_kinds() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let cases = [
            ("#1a2B3C", "hex_color"),
            ("https://example.com/path", "url"),
            (r#"{"ok":true}"#, "json"),
            (path.to_str().unwrap(), "file_path"),
            ("Error: connection failed", "error_trace"),
            ("1700000000", "timestamp"),
        ];
        for (raw, expected) in cases {
            assert_eq!(detect_smart_card(raw, 42).unwrap().kind, expected);
        }
    }

    #[test]
    fn rejects_secrets_before_classification() {
        for raw in [
            "sk-proj-abc",
            "ghp_xyz",
            "Bearer eyJ...",
            "-----BEGIN PRIVATE KEY-----",
        ] {
            assert!(detect_smart_card(raw, 42).is_none(), "secret accepted: {raw}");
        }
    }
}
