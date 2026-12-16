use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const TAIL_READ_BYTES: u64 = 262_144;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionAlertEvent {
    pub agent: String,
    pub title: String,
    pub message: String,
    pub status: String,
    pub actionable: bool,
}

#[derive(Debug, Clone)]
struct FileStamp {
    mtime_ms: u128,
    len: u64,
    last_sig: Option<String>,
}

#[derive(Debug, Clone)]
struct ParsedTurn {
    sig: String,
    status: String,
    actionable: bool,
    snippet: String,
}

pub struct AiSessionWatcherService {
    seen: HashMap<PathBuf, FileStamp>,
    initialized: bool,
}

impl AiSessionWatcherService {
    pub fn new() -> Self {
        Self {
            seen: HashMap::new(),
            initialized: false,
        }
    }

    pub fn watched_sources() -> Vec<String> {
        vec![
            "Antigravity".into(),
            "Codex CLI".into(),
            "Claude Code".into(),
            "Gemini CLI".into(),
            "VS Code Copilot".into(),
            "Cline / Roo Code".into(),
        ]
    }

    pub fn poll_events(&mut self) -> Vec<SessionAlertEvent> {
        let home = user_home_dir();
        let extra_codex = std::env::var("CODEX_HOME")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(|s| PathBuf::from(s).join("sessions"));
        self.poll_events_in(&home, extra_codex.as_deref())
    }

    pub(crate) fn poll_events_in(
        &mut self,
        home: &Path,
        extra_codex_sessions: Option<&Path>,
    ) -> Vec<SessionAlertEvent> {
        let mut targets: Vec<(&str, PathBuf)> = Vec::new();

        // 1. Antigravity: ~/.gemini/antigravity/brain/<id>/.system_generated/logs/transcript.jsonl
        let ag_brain = home.join(".gemini").join("antigravity").join("brain");
        if let Some((p, _)) = find_newest_antigravity_transcript(&ag_brain) {
            targets.push(("Antigravity", p));
        }

        // 2. Codex CLI: ~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl (+ optional CODEX_HOME/sessions)
        let mut codex_best: Option<(PathBuf, u128)> = None;
        for root in [Some(home.join(".codex").join("sessions")), extra_codex_sessions.map(Path::to_path_buf)]
            .into_iter()
            .flatten()
        {
            if let Some(found) = find_newest_file(&root, 5, &["jsonl"]) {
                if is_newer_candidate(&found, &codex_best) {
                    codex_best = Some(found);
                }
            }
        }
        if let Some((p, _)) = codex_best {
            targets.push(("Codex", p));
        }

        // 3. Claude Code: ~/.claude/projects/<project>/*.jsonl
        let claude_root = home.join(".claude").join("projects");
        if let Some((p, _)) = find_newest_file(&claude_root, 3, &["jsonl"]) {
            targets.push(("Claude Code", p));
        }

        // 4. Gemini CLI: ~/.gemini/tmp/**/session-*.json
        let gemini_root = home.join(".gemini").join("tmp");
        if let Some((p, _)) = find_newest_file(&gemini_root, 5, &["json", "jsonl"]) {
            targets.push(("Gemini CLI", p));
        }

        let mut events = Vec::new();

        for (agent, path) in targets {
            let Some((mtime_ms, len)) = file_mtime_and_len(&path) else {
                continue;
            };

            if !self.initialized {
                let initial_sig = parse_latest_turn(agent, &path).map(|t| t.sig);
                self.seen.insert(
                    path,
                    FileStamp {
                        mtime_ms,
                        len,
                        last_sig: initial_sig,
                    },
                );
                continue;
            }

            let changed = match self.seen.get(&path) {
                Some(prev) => mtime_ms != prev.mtime_ms || len != prev.len,
                None => true,
            };

            if !changed {
                continue;
            }

            let prev_sig = self.seen.get(&path).and_then(|s| s.last_sig.clone());
            let parsed = parse_latest_turn(agent, &path);

            let next_sig = parsed.as_ref().map(|t| t.sig.clone()).or(prev_sig.clone());
            self.seen.insert(
                path,
                FileStamp {
                    mtime_ms,
                    len,
                    last_sig: next_sig,
                },
            );

            if let Some(turn) = parsed {
                if prev_sig.as_deref() != Some(turn.sig.as_str()) {
                    let (title, message) = format_event_title_and_message(agent, &turn);
                    events.push(SessionAlertEvent {
                        agent: agent.to_string(),
                        title,
                        message,
                        status: turn.status,
                        actionable: turn.actionable,
                    });
                }
            }
        }

        self.initialized = true;
        events
    }
}

fn format_event_title_and_message(agent: &str, turn: &ParsedTurn) -> (String, String) {
    let clean = clean_snippet(&turn.snippet);
    let title = match turn.status.as_str() {
        "error" => format!("{agent} gặp lỗi khi xử lý"),
        "waiting" => format!("{agent} đang chờ bạn phản hồi"),
        _ => format!("{agent} đã hoàn thành phản hồi"),
    };
    let msg: String = clean.chars().take(180).collect();
    let message = if msg.is_empty() { title.clone() } else { msg };
    (title, message)
}

fn clean_snippet(raw: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("axiom:") {
            continue;
        }
        if let Some(rest) = t.strip_prefix("Title:") {
            let r = rest.trim();
            if !r.is_empty() {
                lines.push(r);
            }
            continue;
        }
        lines.push(t);
        if lines.len() >= 3 {
            break;
        }
    }
    lines.join(" — ")
}

fn parse_latest_turn(agent: &str, path: &Path) -> Option<ParsedTurn> {
    let tail = read_tail_utf8(path, TAIL_READ_BYTES)?;
    match agent {
        "Antigravity" => parse_antigravity_tail(&tail),
        "Codex" => parse_codex_tail(&tail),
        "Claude Code" => parse_claude_tail(&tail),
        "Gemini CLI" => parse_gemini_tail(&tail),
        _ => None,
    }
}

fn parse_antigravity_tail(tail: &str) -> Option<ParsedTurn> {
    for line in tail.lines().rev() {
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.starts_with('{') {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        let step_type = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let source = v.get("source").and_then(|x| x.as_str()).unwrap_or("");
        if step_type != "PLANNER_RESPONSE" || source != "MODEL" {
            continue;
        }
        let status_raw = v.get("status").and_then(|x| x.as_str()).unwrap_or("");
        let sig = v
            .get("step_index")
            .and_then(|x| x.as_u64())
            .map(|n| format!("ag-step-{n}-{status_raw}"))
            .or_else(|| {
                v.get("created_at")
                    .and_then(|x| x.as_str())
                    .map(|ts| format!("ag-{ts}-{status_raw}"))
            })?;

        if status_raw == "ERROR" {
            let msg = v
                .get("content")
                .and_then(|x| x.as_str())
                .unwrap_or("Phiên xử lý gặp lỗi");
            return Some(ParsedTurn {
                sig,
                status: "error".into(),
                actionable: false,
                snippet: msg.to_string(),
            });
        }

        let has_ask_question = v
            .get("tool_calls")
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter().any(|tc| {
                    tc.get("name")
                        .and_then(|n| n.as_str())
                        .is_some_and(|n| n == "ask_question")
                })
            })
            .unwrap_or(false);

        let content = v
            .get("content")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim();

        if has_ask_question {
            let msg = if content.is_empty() {
                "Antigravity vừa gửi câu hỏi cần bạn chọn phương án".to_string()
            } else {
                content.to_string()
            };
            return Some(ParsedTurn {
                sig,
                status: "waiting".into(),
                actionable: true,
                snippet: msg,
            });
        }

        // Skip intermediate pure tool-call steps that have no visible text reply
        let has_tool_calls = v
            .get("tool_calls")
            .and_then(|x| x.as_array())
            .is_some_and(|a| !a.is_empty());
        if content.is_empty() || (has_tool_calls && status_raw != "DONE") {
            continue;
        }

        let needs_reply = detect_needs_user_reply(content);
        return Some(ParsedTurn {
            sig,
            status: if needs_reply { "waiting".into() } else { "done".into() },
            actionable: needs_reply,
            snippet: content.to_string(),
        });
    }
    None
}

fn parse_codex_tail(tail: &str) -> Option<ParsedTurn> {
    for line in tail.lines().rev() {
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.starts_with('{') {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        let ts = v
            .get("timestamp")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let ordinal = v.get("ordinal").and_then(|x| x.as_u64()).unwrap_or(0);
        let payload = v.get("payload").unwrap_or(&v);
        let ptype = payload.get("type").and_then(|x| x.as_str()).unwrap_or("");

        if ptype == "task_complete" {
            let turn_id = payload
                .get("turn_id")
                .and_then(|x| x.as_str())
                .unwrap_or(ts);
            let err_text = payload
                .get("error")
                .and_then(|e| {
                    e.as_str()
                        .map(str::to_string)
                        .or_else(|| e.get("message").and_then(|m| m.as_str()).map(str::to_string))
                })
                .filter(|s| !s.trim().is_empty());
            if let Some(err) = err_text {
                return Some(ParsedTurn {
                    sig: format!("codex-err-{turn_id}-{ordinal}"),
                    status: "error".into(),
                    actionable: false,
                    snippet: err,
                });
            }
            if let Some(msg) = payload
                .get("last_agent_message")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let needs_reply = detect_needs_user_reply(msg);
                return Some(ParsedTurn {
                    sig: format!("codex-done-{turn_id}-{ordinal}"),
                    status: if needs_reply { "waiting".into() } else { "done".into() },
                    actionable: needs_reply,
                    snippet: msg.to_string(),
                });
            }
        }

        if ptype == "agent_message" {
            if let Some(msg) = payload
                .get("message")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let needs_reply = detect_needs_user_reply(msg);
                return Some(ParsedTurn {
                    sig: format!("codex-msg-{ts}-{ordinal}"),
                    status: if needs_reply { "waiting".into() } else { "done".into() },
                    actionable: needs_reply,
                    snippet: msg.to_string(),
                });
            }
        }

        if payload.get("role").and_then(|x| x.as_str()) == Some("assistant") {
            if let Some(text) = extract_content_blocks(payload.get("content")) {
                let needs_reply = detect_needs_user_reply(&text);
                return Some(ParsedTurn {
                    sig: format!("codex-asst-{ts}-{ordinal}"),
                    status: if needs_reply { "waiting".into() } else { "done".into() },
                    actionable: needs_reply,
                    snippet: text,
                });
            }
        }
    }
    None
}

fn parse_claude_tail(tail: &str) -> Option<ParsedTurn> {
    for line in tail.lines().rev() {
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.starts_with('{') {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        if v.get("type").and_then(|x| x.as_str()) != Some("assistant") {
            continue;
        }
        let msg_obj = v.get("message").unwrap_or(&v);
        let Some(text) = extract_content_blocks(msg_obj.get("content")) else {
            continue;
        };
        let sig = v
            .get("uuid")
            .and_then(|x| x.as_str())
            .or_else(|| v.get("timestamp").and_then(|x| x.as_str()))
            .unwrap_or(&text[..text.len().min(32)]);
        let needs_reply = detect_needs_user_reply(&text);
        return Some(ParsedTurn {
            sig: format!("claude-{sig}"),
            status: if needs_reply { "waiting".into() } else { "done".into() },
            actionable: needs_reply,
            snippet: text,
        });
    }
    None
}

fn parse_gemini_tail(tail: &str) -> Option<ParsedTurn> {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(tail.trim()) {
        if let Some(arr) = v.get("messages").and_then(|x| x.as_array()) {
            for (idx, item) in arr.iter().enumerate().rev() {
                let role = item.get("type").or_else(|| item.get("role")).and_then(|x| x.as_str()).unwrap_or("");
                if matches!(role, "gemini" | "model" | "assistant") {
                    if let Some(text) = extract_content_blocks(item.get("content")) {
                        let needs_reply = detect_needs_user_reply(&text);
                        return Some(ParsedTurn {
                            sig: format!("gemini-msg-{idx}-{}", text.len()),
                            status: if needs_reply { "waiting".into() } else { "done".into() },
                            actionable: needs_reply,
                            snippet: text,
                        });
                    }
                }
            }
        }
    }
    for line in tail.lines().rev() {
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.starts_with('{') {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        for key in ["content", "message", "text", "summary"] {
            if let Some(s) = v.get(key).and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                let needs_reply = detect_needs_user_reply(s);
                return Some(ParsedTurn {
                    sig: format!("gemini-line-{}", s.len()),
                    status: if needs_reply { "waiting".into() } else { "done".into() },
                    actionable: needs_reply,
                    snippet: s.to_string(),
                });
            }
        }
    }
    None
}

fn extract_content_blocks(val: Option<&serde_json::Value>) -> Option<String> {
    let val = val?;
    if let Some(s) = val.as_str() {
        let clean = s.trim();
        return (!clean.is_empty()).then(|| clean.to_string());
    }
    if let Some(arr) = val.as_array() {
        let mut parts = Vec::new();
        for item in arr {
            if let Some(s) = item.get("text").and_then(|x| x.as_str()) {
                let clean = s.trim();
                if !clean.is_empty() {
                    parts.push(clean);
                }
            }
        }
        if !parts.is_empty() {
            return Some(parts.join(" "));
        }
    }
    None
}

fn read_tail_utf8(path: &Path, max_bytes: u64) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(max_bytes);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::with_capacity((len - start) as usize);
    file.read_to_end(&mut buf).ok()?;
    let mut text = String::from_utf8_lossy(&buf).into_owned();
    // If we sought into the middle of a JSONL file, drop the partial first line.
    if start > 0 {
        if let Some(idx) = text.find('\n') {
            text = text[idx + 1..].to_string();
        }
    }
    Some(text)
}

fn file_mtime_and_len(path: &Path) -> Option<(u128, u64)> {
    let meta = fs::metadata(path).ok()?;
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    Some((mtime_ms, meta.len()))
}

fn is_newer_candidate(cand: &(PathBuf, u128), best: &Option<(PathBuf, u128)>) -> bool {
    match best {
        None => true,
        Some((bp, bm)) => cand.1 > *bm || (cand.1 == *bm && cand.0 > *bp),
    }
}

fn find_newest_antigravity_transcript(brain_dir: &Path) -> Option<(PathBuf, u128)> {
    let rd = fs::read_dir(brain_dir).ok()?;
    let mut best: Option<(PathBuf, u128)> = None;
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let candidate = p.join(".system_generated").join("logs").join("transcript.jsonl");
        if candidate.is_file() {
            if let Some((mt, _)) = file_mtime_and_len(&candidate) {
                let item = (candidate, mt);
                if is_newer_candidate(&item, &best) {
                    best = Some(item);
                }
            }
        }
    }
    best
}

fn find_newest_file(dir: &Path, depth: u8, exts: &[&str]) -> Option<(PathBuf, u128)> {
    if depth == 0 || !dir.is_dir() {
        return None;
    }
    let rd = fs::read_dir(dir).ok()?;
    let mut best: Option<(PathBuf, u128)> = None;
    let mut subdirs: Vec<(PathBuf, u128)> = Vec::new();

    for entry in rd.flatten() {
        let p = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let mt = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_millis())
            .unwrap_or(0);
        if meta.is_file() {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            if exts.iter().any(|want| ext.eq_ignore_ascii_case(want)) {
                let item = (p, mt);
                if is_newer_candidate(&item, &best) {
                    best = Some(item);
                }
            }
        } else if meta.is_dir() {
            subdirs.push((p, mt));
        }
    }

    // Visit most recently modified subdirectories first (lexicographic tie-break)
    subdirs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    for (sub, _) in subdirs.into_iter().take(24) {
        if let Some(found) = find_newest_file(&sub, depth - 1, exts) {
            if is_newer_candidate(&found, &best) {
                best = Some(found);
            }
        }
    }
    best
}

pub fn detect_needs_user_reply(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let low = trimmed.to_lowercase();
    trimmed.ends_with('?')
        || low.contains("would you like")
        || low.contains("do you want")
        || low.contains("please confirm")
        || low.contains("proceed?")
        || low.contains("approve")
        || low.contains("bạn muốn")
        || low.contains("bạn có muốn")
        || low.contains("xác nhận")
        || low.contains("chọn mục")
        || low.contains("chọn 1 trong")
}

pub fn find_bundled_extension_dir(
    exe_dir: Option<&Path>,
    resource_dir: Option<&Path>,
) -> Option<PathBuf> {
    let mut tries: Vec<PathBuf> = Vec::new();
    if let Some(resources) = resource_dir {
        tries.push(resources.join("extensions").join("axiom-youtube-sync"));
    }
    if let Some(ed) = exe_dir {
        tries.push(ed.join("extensions").join("axiom-youtube-sync"));
        if let Some(p1) = ed.parent() {
            tries.push(p1.join("extensions").join("axiom-youtube-sync"));
            if let Some(p2) = p1.parent() {
                tries.push(p2.join("extensions").join("axiom-youtube-sync"));
                if let Some(p3) = p2.parent() {
                    tries.push(p3.join("extensions").join("axiom-youtube-sync"));
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        tries.push(cwd.join("extensions").join("axiom-youtube-sync"));
    }
    tries
        .into_iter()
        .find(|p| p.join("manifest.json").is_file())
}

fn user_home_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default())
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from(std::env::var("HOME").unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_home(tag: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("axiom-sw-{tag}-{}-{unique}", std::process::id()));
        fs::create_dir_all(&root).expect("create temp home");
        root
    }

    #[test]
    fn detects_vietnamese_and_english_followups() {
        assert!(detect_needs_user_reply("Bạn có muốn mình đẩy lên GitHub luôn không?"));
        assert!(detect_needs_user_reply("Please confirm before applying migration"));
        assert!(!detect_needs_user_reply("Build completed successfully in 2.4s."));
    }

    #[test]
    fn watches_antigravity_depth4_transcript_and_ignores_tool_only_steps() {
        let home = temp_home("ag");
        let log_dir = home
            .join(".gemini")
            .join("antigravity")
            .join("brain")
            .join("conv-1234")
            .join(".system_generated")
            .join("logs");
        fs::create_dir_all(&log_dir).unwrap();
        let tr = log_dir.join("transcript.jsonl");
        fs::write(
            &tr,
            "{\"step_index\":1,\"source\":\"MODEL\",\"type\":\"PLANNER_RESPONSE\",\"status\":\"DONE\",\"content\":\"Initial reply.\"}\n",
        )
        .unwrap();

        let mut watcher = AiSessionWatcherService::new();
        // First poll seeds state without spamming history
        assert!(watcher.poll_events_in(&home, None).is_empty());

        // Append intermediate tool-only step (empty content) -> must NOT emit
        fs::write(
            &tr,
            "{\"step_index\":1,\"source\":\"MODEL\",\"type\":\"PLANNER_RESPONSE\",\"status\":\"DONE\",\"content\":\"Initial reply.\"}\n\
             {\"step_index\":2,\"source\":\"MODEL\",\"type\":\"PLANNER_RESPONSE\",\"status\":\"DONE\",\"content\":\"\",\"tool_calls\":[{\"name\":\"read_file\"}]}\n",
        )
        .unwrap();
        assert!(watcher.poll_events_in(&home, None).is_empty());

        // Append real model answer asking user to confirm -> MUST emit waiting/actionable
        fs::write(
            &tr,
            "{\"step_index\":1,\"source\":\"MODEL\",\"type\":\"PLANNER_RESPONSE\",\"status\":\"DONE\",\"content\":\"Initial reply.\"}\n\
             {\"step_index\":2,\"source\":\"MODEL\",\"type\":\"PLANNER_RESPONSE\",\"status\":\"DONE\",\"content\":\"\",\"tool_calls\":[{\"name\":\"read_file\"}]}\n\
             {\"step_index\":3,\"source\":\"MODEL\",\"type\":\"PLANNER_RESPONSE\",\"status\":\"DONE\",\"content\":\"Axiom:\\nTitle: Sẵn sàng đẩy Git\\nBạn có muốn mình đẩy lên GitHub không?\"}\n",
        )
        .unwrap();
        let events = watcher.poll_events_in(&home, None);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].agent, "Antigravity");
        assert_eq!(events[0].status, "waiting");
        assert!(events[0].actionable);
        assert!(events[0].message.contains("Sẵn sàng đẩy Git"));

        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn watches_codex_depth4_rollout_task_complete_and_error() {
        let home = temp_home("codex");
        let day_dir = home.join(".codex").join("sessions").join("2026").join("12").join("16");
        fs::create_dir_all(&day_dir).unwrap();
        let rollout = day_dir.join("rollout-2026-12-16T20-00-00.jsonl");
        fs::write(
            &rollout,
            "{\"timestamp\":\"2026-12-16T13:00:00Z\",\"ordinal\":1,\"type\":\"event_msg\",\"payload\":{\"type\":\"task_complete\",\"turn_id\":\"t1\",\"last_agent_message\":\"Init done\"}}\n",
        )
        .unwrap();

        let mut watcher = AiSessionWatcherService::new();
        assert!(watcher.poll_events_in(&home, None).is_empty());

        // New rollout file appears with upstream error
        let rollout2 = day_dir.join("rollout-2026-12-16T20-05-00.jsonl");
        fs::write(
            &rollout2,
            "{\"timestamp\":\"2026-12-16T13:05:00Z\",\"ordinal\":9,\"type\":\"event_msg\",\"payload\":{\"type\":\"task_complete\",\"turn_id\":\"t2\",\"last_agent_message\":null,\"error\":\"503 Service Unavailable\"}}\n",
        )
        .unwrap();
        let events = watcher.poll_events_in(&home, None);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].agent, "Codex");
        assert_eq!(events[0].status, "error");
        assert!(events[0].message.contains("503"));

        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn finds_extension_in_resource_directory() {
        let unique = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "axiom-resource-test-{}-{unique}",
            std::process::id()
        ));
        let resource_dir = root.join("resources");
        let exe_dir = root.join("bin");
        let extension = Path::new("extensions").join("axiom-youtube-sync");
        for dir in [&resource_dir, &exe_dir] {
            let path = dir.join(&extension);
            fs::create_dir_all(&path).expect("create extension directory");
            fs::write(path.join("manifest.json"), "{}").expect("create manifest");
        }

        let preferred = find_bundled_extension_dir(Some(&exe_dir), Some(&resource_dir));
        fs::remove_file(resource_dir.join(&extension).join("manifest.json"))
            .expect("remove manifest");
        let fallback = find_bundled_extension_dir(Some(&exe_dir), Some(&resource_dir));
        fs::remove_dir_all(root).expect("remove simulated resources");

        assert_eq!(preferred, Some(resource_dir.join(&extension)));
        assert_eq!(fallback, Some(exe_dir.join(&extension)));
    }
}
