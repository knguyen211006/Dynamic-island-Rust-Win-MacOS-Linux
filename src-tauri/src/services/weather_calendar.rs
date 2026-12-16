use crate::models::{CalendarMeeting, WeatherInfo};
use crate::services::store::{load_json, save_json, try_save_json};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Utc};
use regex::Regex;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

const MEETINGS_FILE: &str = "meetings.json";

const INVALID_TIME: &str = "Enter a valid time, e.g. 'in 20m' or '6:30pm'.";
const MISSING_TITLE: &str = "Add a reminder title after the time.";
const INVALID_DELAY: &str = "Enter a positive number of minutes within the calendar range.";
const NOT_LOCAL: &str = "Only existing local meetings can be snoozed.";
const SAVE_FAILED: &str = "Could not save the calendar.";

pub fn localized_reminder_error(error: String, language: &str) -> String {
    if language != "vi" {
        return error;
    }
    match error.as_str() {
        INVALID_TIME => "Nhập thời gian hợp lệ, ví dụ '15p nữa' hoặc '18h30'.",
        MISSING_TITLE => "Thêm nội dung cần nhắc sau thời gian.",
        INVALID_DELAY => "Nhập số phút dương trong phạm vi thời gian hợp lệ.",
        NOT_LOCAL => "Chỉ có thể hoãn cuộc hẹn có sẵn trong lịch cục bộ.",
        SAVE_FAILED => "Không lưu được lịch.",
        _ => return error,
    }.into()
}

// Match only the leading expression so the original title retains case and accents.
static RELATIVE_TIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?ix)^
        (?P<in>in\s+)?
        (?:(?P<hours>[0-9]+)\s*(?:giờ|(?P<english>hours?|hrs?)|h)
            (?:\s*(?P<extra>[0-9]+)\s*(?:phút|p|minutes?|mins?|m))?
          |(?P<minutes>[0-9]+)\s*(?:phút|p|minutes?|mins?|m))
        (?:\s+(?P<later>nữa|later))?(?:\s+|$)").unwrap()
});

static CLOCK_TIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?ix)^
        (?:(?P<day>ngày\s+mai|mai|tomorrow)\s+)?
        (?P<hour>[0-9]{1,2})
        (?:(?P<sep>h|\s+giờ|:)(?P<minute>[0-9]{2})?)?
        (?:\s*(?P<period>am|pm))?(?:\s+|$)").unwrap()
});

fn reminder_clock(caps: &regex::Captures<'_>, now: DateTime<Local>) -> Option<DateTime<Local>> {
    let mut hour = caps["hour"].parse::<u32>().ok()?;
    let sep = caps.name("sep").map(|m| m.as_str());
    let minute = match caps.name("minute") {
        Some(value) => value.as_str().parse::<u32>().ok()?,
        None if sep == Some(":") => return None,
        None => 0,
    };
    if let Some(period) = caps.name("period") {
        if !(1..=12).contains(&hour) || !matches!(sep, None | Some(":")) {
            return None;
        }
        hour %= 12;
        if period.as_str().eq_ignore_ascii_case("pm") {
            hour += 12;
        }
    } else if sep.is_none() {
        return None;
    }

    // Resolve the calendar date in local time, including days with DST changes.
    let today = now.date_naive();
    let at = |date: NaiveDate| {
        let local = date.and_hms_opt(hour, minute, 0)?;
        Some(Local.from_local_datetime(&local))
    };
    if caps.name("day").is_none() {
        let times = at(today)?;
        let cutoff = now.checked_sub_signed(TimeDelta::minutes(1))?;
        let first = times.earliest()?;
        if first >= cutoff {
            return Some(first);
        }
        let last = times.latest()?;
        if last >= cutoff {
            return Some(last);
        }
    }
    at(today.succ_opt()?)?.earliest()
}

pub fn parse_natural_reminder(
    input: &str,
    now_local: DateTime<Local>,
) -> Result<(String, i64, i64), String> {
    let input = input.trim();
    // Bare "18h" is a clock time. "in 18h", "18h nữa" and compound units are durations.
    let relative = RELATIVE_TIME.captures(input).filter(|c| {
        c.name("minutes").is_some() || c.name("extra").is_some()
            || c.name("in").is_some() || c.name("later").is_some()
            || c.name("english").is_some()
    });
    let (start, prefix_len) = if let Some(caps) = relative {
        let number = |name: &str| -> Result<i64, &str> {
            caps.name(name).map_or(Ok(0), |n| n.as_str().parse().map_err(|_| INVALID_TIME))
        };
        let mins = number("minutes")? + number("extra")?;
        let delay = number("hours")?.checked_mul(60)
            .and_then(|h| h.checked_add(mins))
            .filter(|&m| m > 0)
            .and_then(TimeDelta::try_minutes)
            .ok_or(INVALID_TIME)?;
        (now_local.checked_add_signed(delay).ok_or(INVALID_TIME)?, caps[0].len())
    } else {
        let caps = CLOCK_TIME.captures(input).ok_or(INVALID_TIME)?;
        (reminder_clock(&caps, now_local).ok_or(INVALID_TIME)?, caps[0].len())
    };
    let title = input[prefix_len..].trim();
    if title.is_empty() {
        return Err(MISSING_TITLE.into());
    }
    let end = start.checked_add_signed(TimeDelta::minutes(30)).ok_or(INVALID_TIME)?;
    Ok((title.into(), start.timestamp_millis(), end.timestamp_millis()))
}

#[derive(Debug, Deserialize)]
struct GeoResp {
    results: Option<Vec<GeoItem>>,
}

#[derive(Debug, Deserialize)]
struct GeoItem {
    name: String,
    latitude: f64,
    longitude: f64,
}

#[derive(Debug, Deserialize)]
struct MeteoResp {
    current: Option<MeteoCurrent>,
}

#[derive(Debug, Deserialize)]
struct MeteoCurrent {
    temperature_2m: f64,
    relative_humidity_2m: Option<f64>,
    weather_code: i32,
}

pub struct WeatherCalendarService {
    data_dir: PathBuf,
    client: reqwest::Client,
    weather: Option<WeatherInfo>,
    local_meetings: Vec<CalendarMeeting>,
    ics_meetings: Vec<CalendarMeeting>,
}

impl WeatherCalendarService {
    pub fn new(data_dir: PathBuf) -> Self {
        let local_meetings: Vec<CalendarMeeting> = load_json(&data_dir, MEETINGS_FILE);
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(7))
            .user_agent("AxiomIslandRust/3.1.0")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            data_dir,
            client,
            weather: None,
            local_meetings,
            ics_meetings: Vec::new(),
        }
    }

    pub fn get_weather(&self) -> Option<WeatherInfo> {
        self.weather.clone()
    }

    pub async fn refresh_weather(service: &tokio::sync::Mutex<Self>, city: &str) -> Result<WeatherInfo, String> {
        let client = service.lock().await.client.clone();
        let q = if city.trim().is_empty() {
            "Ho Chi Minh City"
        } else {
            city.trim()
        };
        let geo: GeoResp = client
            .get("https://geocoding-api.open-meteo.com/v1/search")
            .query(&[("name", q), ("count", "1"), ("language", "en"), ("format", "json")])
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;

        let loc = geo
            .results
            .and_then(|mut v| if v.is_empty() { None } else { Some(v.remove(0)) })
            .ok_or_else(|| format!("Không tìm thấy thành phố '{q}'"))?;

        let lat_s = format!("{:.4}", loc.latitude);
        let lon_s = format!("{:.4}", loc.longitude);
        let meteo: MeteoResp = client
            .get("https://api.open-meteo.com/v1/forecast")
            .query(&[
                ("latitude", lat_s.as_str()),
                ("longitude", lon_s.as_str()),
                ("current", "temperature_2m,relative_humidity_2m,weather_code"),
            ])
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;

        let cur = meteo
            .current
            .ok_or_else(|| "Open-Meteo không trả về dữ liệu thời tiết".to_string())?;
        let (condition, rain_alert) = describe_wmo_code(cur.weather_code);
        let info = WeatherInfo {
            city: loc.name,
            temp_c: (cur.temperature_2m * 10.0).round() / 10.0,
            condition: condition.to_string(),
            code: cur.weather_code,
            humidity: cur.relative_humidity_2m.unwrap_or(60.0).clamp(0.0, 100.0) as u8,
            rain_alert,
            updated_at: Utc::now().timestamp_millis(),
        };
        service.lock().await.weather = Some(info.clone());
        Ok(info)
    }

    pub fn list_meetings(&self) -> Vec<CalendarMeeting> {
        let now = Utc::now().timestamp_millis();
        let cutoff = now - 30 * 60 * 1000;
        let mut all: Vec<CalendarMeeting> = self
            .local_meetings
            .iter()
            .chain(self.ics_meetings.iter())
            .filter(|m| m.end_at >= cutoff)
            .cloned()
            .collect();
        all.sort_by_key(|m| m.start_at);
        all
    }

    pub fn take_due_meetings(
        &self,
        now: i64,
        notified_meeting_ids: &mut HashSet<String>,
    ) -> Vec<CalendarMeeting> {
        // Keep only the current window. A snooze or a recurring ICS UID gets a new start.
        let mut current = HashSet::new();
        let mut due = Vec::new();
        for meeting in self.local_meetings.iter().chain(&self.ics_meetings) {
            if !(-60_000..=15_000).contains(&meeting.start_at.saturating_sub(now)) {
                continue;
            }
            let key = format!("{}:{}", meeting.id, meeting.start_at);
            let notified = notified_meeting_ids.contains(&key);
            if current.insert(key) && !notified {
                due.push(meeting.clone());
            }
        }
        *notified_meeting_ids = current;
        due
    }

    pub async fn refresh_ics(service: &tokio::sync::Mutex<Self>, ics_url: &str) -> Vec<CalendarMeeting> {
        let url = ics_url.trim();
        let updates = if url.starts_with("http://") || url.starts_with("https://") {
            let client = service.lock().await.client.clone();
            match client.get(url).send().await.and_then(reqwest::Response::error_for_status) {
                Ok(resp) => resp.text().await.ok().map(|body| parse_ics_meetings(&body)),
                Err(_) => None,
            }
        } else {
            Some(Vec::new())
        };
        let mut calendar = service.lock().await;
        if let Some(meetings) = updates {
            calendar.ics_meetings = meetings;
        }
        calendar.list_meetings()
    }

    pub fn add_local_meeting(
        &mut self,
        title: String,
        start_at: i64,
        end_at: i64,
        join_url: Option<String>,
    ) -> Result<Vec<CalendarMeeting>, String> {
        let now = Utc::now().timestamp_millis();
        let clean_url = join_url.filter(|u| !u.trim().is_empty());
        self.local_meetings.push(CalendarMeeting {
            id: format!("meet-{now}-{}", self.local_meetings.len() + 1),
            title: if title.trim().is_empty() {
                "Cuộc họp mới".into()
            } else {
                title.trim().to_string()
            },
            start_at,
            end_at: end_at.max(start_at.checked_add(15 * 60 * 1000).ok_or(INVALID_TIME)?),
            join_url: clean_url,
            source: "local".into(),
        });
        if try_save_json(&self.data_dir, MEETINGS_FILE, &self.local_meetings).is_err() {
            self.local_meetings.pop();
            return Err(SAVE_FAILED.into());
        }
        Ok(self.list_meetings())
    }

    pub fn snooze_meeting(&mut self, id: &str, minutes: i64) -> Result<Vec<CalendarMeeting>, String> {
        let offset = minutes.checked_mul(60_000).filter(|&ms| ms > 0).ok_or(INVALID_DELAY)?;
        let index = self.local_meetings.iter().position(|m| m.id == id).ok_or(NOT_LOCAL)?;
        let meeting = &mut self.local_meetings[index];
        let original = (meeting.start_at, meeting.end_at);
        let shift = |ms: i64| {
            ms.checked_add(offset)
                .filter(|&t| DateTime::from_timestamp_millis(t).is_some())
                .ok_or(INVALID_DELAY)
        };
        (meeting.start_at, meeting.end_at) = (shift(original.0)?, shift(original.1)?);
        if try_save_json(&self.data_dir, MEETINGS_FILE, &self.local_meetings).is_err() {
            let meeting = &mut self.local_meetings[index];
            (meeting.start_at, meeting.end_at) = original;
            return Err(SAVE_FAILED.into());
        }
        Ok(self.list_meetings())
    }

    pub fn remove_meeting(&mut self, id: &str) -> Vec<CalendarMeeting> {
        self.local_meetings.retain(|m| m.id != id);
        self.ics_meetings.retain(|m| m.id != id);
        save_json(&self.data_dir, MEETINGS_FILE, &self.local_meetings);
        self.list_meetings()
    }
}

fn describe_wmo_code(code: i32) -> (&'static str, bool) {
    match code {
        0 => ("Quang đãng", false),
        1..=3 => ("Ít mây", false),
        45 | 48 => ("Sương mù", false),
        51..=57 => ("Mưa phùn", true),
        61..=67 => ("Có mưa", true),
        71..=77 => ("Có tuyết", false),
        80..=82 => ("Mưa rào", true),
        95..=99 => ("Mưa dông", true),
        _ => ("Nhiều mây", false),
    }
}

pub fn parse_ics_meetings(raw: &str) -> Vec<CalendarMeeting> {
    let mut out = Vec::new();
    let unfolded = raw.replace("\r\n ", "").replace("\n ", "");
    let mut in_event = false;
    let mut summary = String::new();
    let mut dtstart: Option<i64> = None;
    let mut dtend: Option<i64> = None;
    let mut join_url: Option<String> = None;
    let mut uid = String::new();

    for line in unfolded.lines() {
        let l = line.trim();
        if l == "BEGIN:VEVENT" {
            in_event = true;
            summary.clear();
            dtstart = None;
            dtend = None;
            join_url = None;
            uid.clear();
            continue;
        }
        if l == "END:VEVENT" {
            if in_event {
                if let Some(st) = dtstart {
                    let en = dtend.unwrap_or(st + 30 * 60 * 1000);
                    out.push(CalendarMeeting {
                        id: if uid.is_empty() {
                            format!("ics-{st}-{}", out.len())
                        } else {
                            format!("ics-{uid}")
                        },
                        title: if summary.is_empty() {
                            "Sự kiện lịch".into()
                        } else {
                            summary.clone()
                        },
                        start_at: st,
                        end_at: en,
                        join_url: join_url.clone(),
                        source: "ics".into(),
                    });
                }
            }
            in_event = false;
            continue;
        }
        if !in_event {
            continue;
        }
        if let Some((key, val)) = l.split_once(':') {
            let k_upper = key.to_uppercase();
            if k_upper == "SUMMARY" {
                summary = val.replace("\\,", ",").replace("\\n", " ").trim().to_string();
            } else if k_upper == "UID" {
                uid = val.trim().to_string();
            } else if k_upper.starts_with("DTSTART") {
                dtstart = parse_ics_timestamp(val.trim());
            } else if k_upper.starts_with("DTEND") {
                dtend = parse_ics_timestamp(val.trim());
            } else if k_upper == "LOCATION" || k_upper == "DESCRIPTION" || k_upper == "URL" {
                if join_url.is_none() {
                    if let Some(u) = extract_meeting_url(val) {
                        join_url = Some(u);
                    }
                }
            }
        }
    }
    out
}

fn parse_ics_timestamp(s: &str) -> Option<i64> {
    let clean = s.trim_end_matches('Z');
    if let Ok(dt) = NaiveDateTime::parse_from_str(clean, "%Y%m%dT%H%M%S") {
        return Some(Utc.from_utc_datetime(&dt).timestamp_millis());
    }
    if let Ok(d) = NaiveDate::parse_from_str(clean, "%Y%m%d") {
        let dt = d.and_hms_opt(9, 0, 0)?;
        return Some(Utc.from_utc_datetime(&dt).timestamp_millis());
    }
    None
}

fn extract_meeting_url(text: &str) -> Option<String> {
    for token in text.split(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == '<' || c == '>') {
        if (token.starts_with("https://") || token.starts_with("http://"))
            && (token.contains("meet.google.com")
                || token.contains("zoom.us")
                || token.contains("teams.microsoft.com"))
        {
            return Some(token.trim_end_matches(&[')', '.', ','][..]).to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(day: u32, h: u32, m: u32, s: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, day, h, m, s).single().unwrap()
    }

    fn check(input: &str, now: DateTime<Local>, title: &str, expected: DateTime<Local>) {
        let (clean, start, end) = parse_natural_reminder(input, now).unwrap();
        assert_eq!(clean, title, "{input}");
        assert_eq!(start, expected.timestamp_millis(), "{input}");
        assert_eq!(end - start, 1_800_000, "{input}");
    }

    #[test]
    fn relative_vietnamese_units_and_compound_duration() {
        let now = local(15, 10, 25, 34);
        for (input, title, minutes) in [
            ("15p nữa họp", "họp", 15),
            ("30 phút uống thuốc", "uống thuốc", 30),
            ("1h nữa gọi mẹ", "gọi mẹ", 60),
            ("1 giờ 30 phút nộp bài", "nộp bài", 90),
            ("  1h30p nữa   Đọc PR #2  ", "Đọc PR #2", 90),
        ] {
            check(input, now, title, now + TimeDelta::minutes(minutes));
        }
    }

    #[test]
    fn relative_english_crosses_midnight() {
        let now = local(15, 23, 55, 18);
        check("in 20m check deploy", now, "check deploy", local(16, 0, 15, 18));
        check("in 2h call team", now, "call team", local(16, 1, 55, 18));
        check("45m stretch", now, "stretch", local(16, 0, 40, 18));
    }

    #[test]
    fn clock_vietnamese_and_24_hour_time() {
        let now = local(15, 8, 0, 0);
        check("18h gọi mẹ", now, "gọi mẹ", local(15, 18, 0, 0));
        check("18h30 ăn tối", now, "ăn tối", local(15, 18, 30, 0));
        check("18:30 review PR", now, "review PR", local(15, 18, 30, 0));
    }

    #[test]
    fn clock_english_am_pm_noon_and_midnight() {
        let now = local(15, 8, 0, 0);
        check("6pm Call mum", now, "Call mum", local(15, 18, 0, 0));
        check("6:30pm Gym", now, "Gym", local(15, 18, 30, 0));
        check("9am Standup", now, "Standup", local(15, 9, 0, 0));
        check("12 PM Lunch", now, "Lunch", local(15, 12, 0, 0));
        check("12am Midnight", now, "Midnight", local(16, 0, 0, 0));
    }

    #[test]
    fn explicit_tomorrow_advances_exactly_one_day() {
        let now = local(15, 10, 0, 0);
        check("mai 9h nộp báo cáo", now, "nộp báo cáo", local(16, 9, 0, 0));
        check("ngày mai 14:30 họp", now, "họp", local(16, 14, 30, 0));
        check("tomorrow 10:30am sync", now, "sync", local(16, 10, 30, 0));
    }

    #[test]
    fn roll_forward_only_after_one_full_minute() {
        let now = local(15, 10, 1, 0);
        check("10h grace", now, "grace", local(15, 10, 0, 0));
        check("10h late", now + TimeDelta::milliseconds(1), "late", local(16, 10, 0, 0));
        check("09:00 call", now, "call", local(16, 9, 0, 0));
    }

    #[test]
    fn rejects_empty_missing_time_or_title_and_unrelated_numbers() {
        let now = local(15, 10, 0, 0);
        for input in ["", "    ", "call team", "15 people", "2026 review", "2hoursLater test"] {
            assert_eq!(parse_natural_reminder(input, now).unwrap_err(), INVALID_TIME, "{input}");
        }
        for input in ["9am", "in 20m", "15p nữa", "ngày mai 14:30"] {
            assert_eq!(parse_natural_reminder(input, now).unwrap_err(), MISSING_TITLE, "{input}");
        }
    }

    #[test]
    fn rejects_invalid_clock_and_overflow_without_panicking() {
        for input in [
            "25h call", "18:60 call", "9: call", "13pm call", "0am call", "24:00 call",
            "in 0m call", "-1h nữa họp", "in 9223372036854775807h call", "999999999999999999999p họp",
        ] {
            assert!(parse_natural_reminder(input, local(15, 10, 0, 0)).is_err(), "{input}");
        }
    }

    fn meeting(id: &str, start_at: i64) -> CalendarMeeting {
        CalendarMeeting {
            id: id.into(), title: id.into(), start_at, end_at: start_at + 1_800_000,
            join_url: None, source: "ics".into(),
        }
    }

    #[test]
    fn due_window_is_inclusive_and_deduplicates_each_occurrence() {
        let mut calendar = WeatherCalendarService::new(std::env::temp_dir().join("axiom-3a-due-readonly"));
        let now = 1_000_000;
        calendar.ics_meetings = vec![
            meeting("late", now - 60_001), meeting("lower", now - 60_000),
            meeting("upper", now + 15_000), meeting("upper", now + 15_000),
            meeting("early", now + 15_001),
        ];
        let mut seen = HashSet::new();
        let due = calendar.take_due_meetings(now, &mut seen);
        assert_eq!(due.iter().map(|m| &*m.id).collect::<Vec<_>>(), ["lower", "upper"]);
        assert!(calendar.take_due_meetings(now, &mut seen).is_empty());
        assert_eq!(calendar.take_due_meetings(now + 1, &mut seen)[0].id, "early");
        assert!(calendar.take_due_meetings(now + 80_000, &mut seen).is_empty());
        assert!(seen.is_empty());
    }

    #[test]
    fn snooze_persists_preserves_duration_and_rearms_due_alert() {
        let dir = std::env::temp_dir().join(format!("axiom-snooze-{}-{}", std::process::id(), Utc::now().timestamp_micros()));
        let mut calendar = WeatherCalendarService::new(dir.clone());
        let now = Utc::now().timestamp_millis();
        let added = calendar.add_local_meeting("Review".into(), now, now + 1_800_000, None).unwrap();
        let id = &added[0].id;
        let mut seen = HashSet::new();
        assert_eq!(calendar.take_due_meetings(now, &mut seen).len(), 1);
        calendar.ics_meetings.push(meeting("remote", now + 600_000));
        assert!(calendar.snooze_meeting("remote", 1).is_err());
        for invalid in [0, -1, i64::MAX] {
            assert!(calendar.snooze_meeting(id, invalid).is_err());
        }
        calendar.snooze_meeting(id, 1).unwrap();
        let loaded = WeatherCalendarService::new(dir.clone());
        let due = loaded.take_due_meetings(now + 45_000, &mut seen);
        assert_eq!(due.len(), 1);
        assert_eq!(&due[0].id, id);
        assert_eq!(due[0].start_at, now + 60_000);
        assert_eq!(due[0].end_at, now + 1_860_000);
        assert!(loaded.take_due_meetings(now + 46_000, &mut seen).is_empty());
        std::fs::remove_file(dir.join(MEETINGS_FILE)).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn parses_ics_event_and_meet_link() {
        let sample = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:abc123\r\nSUMMARY:Daily Standup\r\nDTSTART:20270115T090000Z\r\nDTEND:20270115T093000Z\r\nDESCRIPTION:Join at https://meet.google.com/abc-defg-hij\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let list = parse_ics_meetings(sample);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "Daily Standup");
        assert_eq!(
            list[0].join_url.as_deref(),
            Some("https://meet.google.com/abc-defg-hij")
        );
    }
}
