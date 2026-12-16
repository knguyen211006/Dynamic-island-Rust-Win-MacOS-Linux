use crate::models::{
    AiAgentInfo, AiAlertItem, AiFilterSettings, AiMonitorSnapshot, PendingWebReply,
    WebhookAiPayload,
};
use chrono::Utc;
use std::collections::{HashMap, VecDeque};
use std::time::Duration;
use sysinfo::System;

struct ProcessRule {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    match_fn: fn(&str, &str) -> bool,
}

const PROCESS_RULES: &[ProcessRule] = &[
    ProcessRule {
        id: "auto-antigravity",
        name: "Antigravity",
        category: "ide",
        match_fn: |img, cmd| img == "antigravity.exe" || img == "antigravity" || cmd.contains("antigravity"),
    },
    ProcessRule {
        id: "auto-codex",
        name: "Codex",
        category: "agent",
        match_fn: |img, cmd| img == "codex.exe" || img == "codex" || cmd.contains("@openai/codex"),
    },
    ProcessRule {
        id: "auto-claude-code",
        name: "Claude Code",
        category: "agent",
        match_fn: |img, cmd| img == "claude.exe" || img == "claude" || cmd.contains("claude-code"),
    },
    ProcessRule {
        id: "auto-chatgpt",
        name: "ChatGPT",
        category: "agent",
        match_fn: |img, _| img == "chatgpt.exe" || img == "chatgpt",
    },
    ProcessRule {
        id: "auto-copilot",
        name: "GitHub Copilot",
        category: "agent",
        match_fn: |img, cmd| img.contains("copilot") || cmd.contains("copilot-language-server"),
    },
    ProcessRule {
        id: "auto-cursor",
        name: "Cursor",
        category: "ide",
        match_fn: |img, _| img == "cursor.exe" || img == "cursor",
    },
    ProcessRule {
        id: "auto-windsurf",
        name: "Windsurf",
        category: "ide",
        match_fn: |img, _| img == "windsurf.exe" || img == "windsurf",
    },
    ProcessRule {
        id: "auto-gemini-cli",
        name: "Gemini CLI",
        category: "agent",
        match_fn: |img, cmd| img == "gemini.exe" || cmd.contains("gemini-cli"),
    },
    ProcessRule {
        id: "auto-ollama",
        name: "Ollama",
        category: "local-llm",
        match_fn: |img, _| img == "ollama.exe" || img == "ollama" || img == "ollama app.exe",
    },
    ProcessRule {
        id: "auto-lmstudio",
        name: "LM Studio",
        category: "local-llm",
        match_fn: |img, _| img == "lm studio.exe" || img.contains("lmstudio"),
    },
];

pub struct AiMonitorService {
    pub settings: AiFilterSettings,
    auto_agents: Vec<AiAgentInfo>,
    webhook_agents: HashMap<String, AiAgentInfo>,
    alerts: VecDeque<AiAlertItem>,
    alert_queue: VecDeque<AiAlertItem>,
    active_alert: Option<AiAlertItem>,
    reply_queue: VecDeque<PendingWebReply>,
    total_requests: u32,
    next_alert_seq: u64,
    last_scan_at: i64,
    http_client: reqwest::Client,
}

impl AiMonitorService {
    pub fn new() -> Self {
        let http_client = reqwest::Client::builder()
            .timeout(Duration::from_millis(650))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            settings: AiFilterSettings::default(),
            auto_agents: Vec::new(),
            webhook_agents: HashMap::new(),
            alerts: VecDeque::new(),
            alert_queue: VecDeque::new(),
            active_alert: None,
            reply_queue: VecDeque::new(),
            total_requests: 0,
            next_alert_seq: 1,
            last_scan_at: 0,
            http_client,
        }
    }

    pub fn scan_processes(&mut self, sys: &System, ollama_model: Option<String>, lmstudio_model: Option<String>) {
        if !self.settings.monitoring_enabled {
            return;
        }
        let now = Utc::now().timestamp_millis();
        let mut grouped: HashMap<&'static str, AiAgentInfo> = HashMap::new();
        let mut best_pid_rank: HashMap<&'static str, u8> = HashMap::new();

        for (pid, proc) in sys.processes() {
            let img = proc.name().to_string_lossy().to_lowercase();
            let cmd = proc
                .cmd()
                .iter()
                .map(|s| s.to_string_lossy().to_lowercase())
                .collect::<Vec<_>>()
                .join(" ");

            for rule in PROCESS_RULES {
                if (rule.match_fn)(&img, &cmd) {
                    let mem_mb = proc.memory() as f64 / (1024.0 * 1024.0);
                    let parent_same_img = proc
                        .parent()
                        .and_then(|ppid| sys.process(ppid))
                        .map(|p| p.name().to_string_lossy().to_lowercase() == img)
                        .unwrap_or(false);
                    // Prefer GUI root executable (not a child renderer/helper or unrelated node/ls process)
                    let is_primary_gui_exe = matches!(
                        img.as_str(),
                        "antigravity.exe"
                            | "antigravity"
                            | "chatgpt.exe"
                            | "chatgpt"
                            | "ollama app.exe"
                            | "cursor.exe"
                            | "cursor"
                            | "windsurf.exe"
                            | "windsurf"
                            | "codex.exe"
                            | "codex"
                            | "lm studio.exe"
                    );
                    let pid_rank: u8 = if img == "ollama app.exe" {
                        4
                    } else if is_primary_gui_exe && !parent_same_img && !cmd.contains("--type=") {
                        3
                    } else if is_primary_gui_exe && !parent_same_img {
                        2
                    } else if !parent_same_img && !cmd.contains("--type=") {
                        1
                    } else {
                        0
                    };
                    let entry = grouped.entry(rule.id).or_insert_with(|| AiAgentInfo {
                        id: rule.id.to_string(),
                        name: rule.name.to_string(),
                        category: rule.category.to_string(),
                        status: "running".to_string(),
                        source: "auto".to_string(),
                        pid: Some(pid.as_u32()),
                        process_count: 0,
                        memory_mb: 0.0,
                        model: None,
                        message: None,
                        request_count: 0,
                        updated_at: now,
                    });
                    let prev_rank = *best_pid_rank.get(rule.id).unwrap_or(&0);
                    if pid_rank > prev_rank {
                        entry.pid = Some(pid.as_u32());
                        best_pid_rank.insert(rule.id, pid_rank);
                    }
                    entry.process_count += 1;
                    entry.memory_mb = ((entry.memory_mb + mem_mb) * 10.0).round() / 10.0;
                    break;
                }
            }
        }

        if let Some(m) = ollama_model {
            if let Some(a) = grouped.get_mut("auto-ollama") {
                a.model = Some(m);
            }
        }
        if let Some(m) = lmstudio_model {
            if let Some(a) = grouped.get_mut("auto-lmstudio") {
                a.model = Some(m);
            }
        }

        let mut list: Vec<AiAgentInfo> = grouped.into_values().collect();
        list.sort_by(|a, b| b.memory_mb.total_cmp(&a.memory_mb));
        self.auto_agents = list;
        self.last_scan_at = now;
    }

    pub async fn probe_local_llms(service: &tokio::sync::Mutex<Self>) -> (Option<String>, Option<String>) {
        let client = service.lock().await.http_client.clone();
        let ollama = match client.get("http://127.0.0.1:11434/api/ps").send().await {
            Ok(r) if r.status().is_success() => r
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| {
                    v.get("models")?
                        .as_array()?
                        .first()?
                        .get("name")?
                        .as_str()
                        .map(|s| s.to_string())
                }),
            _ => None,
        };

        let lmstudio = match client.get("http://127.0.0.1:1234/v1/models").send().await {
            Ok(r) if r.status().is_success() => r
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| {
                    v.get("data")?
                        .as_array()?
                        .first()?
                        .get("id")?
                        .as_str()
                        .map(|s| s.to_string())
                }),
            _ => None,
        };

        (ollama, lmstudio)
    }

    pub fn ingest_webhook(&mut self, payload: WebhookAiPayload) -> Option<AiAlertItem> {
        let now = Utc::now().timestamp_millis();
        let agent_name = payload
            .agent
            .or(payload.name)
            .unwrap_or_else(|| "AI Agent".into());
        let agent_id = format!("webhook-{}", slugify(&agent_name));
        let status = normalize_status(payload.status.as_deref());
        let actionable = payload.actionable.unwrap_or(status == "waiting");
        let title = payload.title.unwrap_or_else(|| match status.as_str() {
            "waiting" => format!("{agent_name} đang chờ bạn phản hồi"),
            "error" => format!("{agent_name} gặp lỗi"),
            "thinking" => format!("{agent_name} đang xử lý"),
            _ => format!("{agent_name} đã hoàn thành tác vụ"),
        });
        let message = payload
            .message
            .or(payload.subtitle)
            .unwrap_or_else(|| "Kiểm tra nhanh từ Axiom Island Rust".into());

        self.total_requests = self.total_requests.saturating_add(1);

        let entry = self
            .webhook_agents
            .entry(agent_id.clone())
            .or_insert_with(|| AiAgentInfo {
                id: agent_id.clone(),
                name: agent_name.clone(),
                category: payload.category.clone().unwrap_or_else(|| "webhook".into()),
                status: status.clone(),
                source: "webhook".into(),
                pid: None,
                process_count: 1,
                memory_mb: 0.0,
                model: payload.model.clone(),
                message: Some(message.clone()),
                request_count: 0,
                updated_at: now,
            });
        entry.status = status.clone();
        entry.message = Some(message.clone());
        if payload.model.is_some() {
            entry.model = payload.model;
        }
        entry.request_count = entry.request_count.saturating_add(1);
        entry.updated_at = now;

        // Granular per-event & per-agent notification filter
        let muted = self
            .settings
            .muted_agents
            .iter()
            .any(|m| m.eq_ignore_ascii_case(&agent_name) || m.eq_ignore_ascii_case(&agent_id));
        let event_allowed = match status.as_str() {
            "waiting" => self.settings.notify_waiting,
            "done" => self.settings.notify_done,
            "error" => self.settings.notify_error,
            _ => true,
        };

        let severity = match status.as_str() {
            "waiting" => "warning",
            "error" => "warning",
            "done" => "success",
            _ => "accent",
        }
        .to_string();

        let id = format!("alert-{}", self.next_alert_seq);
        self.next_alert_seq += 1;

        let should_notify = !muted && event_allowed;
        let alert = AiAlertItem {
            id,
            agent_id,
            agent_name,
            title,
            message,
            status,
            severity,
            sound: should_notify && self.settings.bell_enabled,
            flash: should_notify && self.settings.flash_enabled,
            actionable,
            decision: None,
            reply_text: None,
            created_at: now,
            read: !should_notify,
        };

        self.alerts.push_front(alert.clone());
        while self.alerts.len() > 30 {
            self.alerts.pop_back();
        }

        if should_notify {
            if self.active_alert.is_none() {
                self.active_alert = Some(alert.clone());
            } else if alert.actionable && !self.active_alert.as_ref().map(|a| a.actionable).unwrap_or(false) {
                if let Some(prev) = self.active_alert.take() {
                    self.alert_queue.push_front(prev);
                }
                self.active_alert = Some(alert.clone());
            } else {
                self.alert_queue.push_back(alert.clone());
            }
            return Some(alert);
        }

        None
    }

    pub fn respond_alert(&mut self, alert_id: &str, decision: &str, reply_text: Option<String>) -> bool {
        let mut agent_name = String::new();
        for a in &mut self.alerts {
            if a.id == alert_id {
                a.decision = Some(decision.to_string());
                a.reply_text = reply_text.clone();
                a.read = true;
                agent_name = a.agent_name.clone();
            }
        }
        if !agent_name.is_empty() {
            self.reply_queue.push_back(PendingWebReply {
                id: alert_id.to_string(),
                agent_name,
                decision: decision.to_string(),
                reply_text,
                created_at: Utc::now().timestamp_millis(),
            });
            while self.reply_queue.len() > 20 {
                self.reply_queue.pop_front();
            }
        }
        if self.active_alert.as_ref().map(|a| a.id.as_str()) == Some(alert_id) {
            self.active_alert = self.alert_queue.pop_front();
            return true;
        }
        false
    }

    pub fn dismiss_active_alert(&mut self) {
        if let Some(active) = self.active_alert.take() {
            for a in &mut self.alerts {
                if a.id == active.id {
                    a.read = true;
                }
            }
        }
        self.active_alert = self.alert_queue.pop_front();
    }

    pub fn drain_reply_queue(&mut self) -> Vec<PendingWebReply> {
        self.reply_queue.drain(..).collect()
    }

    pub fn toggle_mute_agent(&mut self, agent_name: &str) {
        if let Some(idx) = self
            .settings
            .muted_agents
            .iter()
            .position(|a| a.eq_ignore_ascii_case(agent_name))
        {
            self.settings.muted_agents.remove(idx);
        } else {
            self.settings.muted_agents.push(agent_name.to_string());
        }
    }

    pub fn snapshot(&self) -> AiMonitorSnapshot {
        let mut agents = self.auto_agents.clone();
        for wa in self.webhook_agents.values() {
            if !agents.iter().any(|a| a.name.eq_ignore_ascii_case(&wa.name)) {
                agents.push(wa.clone());
            }
        }
        AiMonitorSnapshot {
            settings: self.settings.clone(),
            agents,
            alerts: self.alerts.iter().cloned().collect(),
            active_alert: self.active_alert.clone(),
            queued_alert_count: self.alert_queue.len(),
            total_requests: self.total_requests,
            last_scan_at: self.last_scan_at,
        }
    }
}

fn slugify(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn normalize_status(raw: Option<&str>) -> String {
    match raw.unwrap_or("done").to_lowercase().as_str() {
        "waiting" | "approval" | "question" | "input" => "waiting".into(),
        "error" | "failed" | "fail" => "error".into(),
        "thinking" | "running" | "working" => "thinking".into(),
        _ => "done".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_by_event_and_agent_and_preempts_actionable() {
        let mut svc = AiMonitorService::new();

        // 1. Done alert arrives first
        let a1 = svc.ingest_webhook(WebhookAiPayload {
            agent: Some("Codex".into()),
            name: None,
            title: Some("Build done".into()),
            message: None,
            subtitle: None,
            status: Some("done".into()),
            model: None,
            actionable: Some(false),
            category: None,
        });
        assert!(a1.is_some());

        // 2. Waiting actionable alert arrives -> preempts active done alert!
        let a2 = svc.ingest_webhook(WebhookAiPayload {
            agent: Some("Claude".into()),
            name: None,
            title: Some("Approve patch?".into()),
            message: None,
            subtitle: None,
            status: Some("waiting".into()),
            model: None,
            actionable: Some(true),
            category: None,
        });
        assert!(a2.is_some());
        let snap = svc.snapshot();
        assert_eq!(snap.active_alert.as_ref().unwrap().agent_name, "Claude");
        assert_eq!(snap.queued_alert_count, 1);

        // 3. Disabling notify_done blocks future done notifications
        svc.settings.notify_done = false;
        let blocked = svc.ingest_webhook(WebhookAiPayload {
            agent: Some("Gemini".into()),
            name: None,
            title: Some("Silent done".into()),
            message: None,
            subtitle: None,
            status: Some("done".into()),
            model: None,
            actionable: Some(false),
            category: None,
        });
        assert!(blocked.is_none());

        // 4. Per-agent mute silences specific agent even for waiting
        svc.toggle_mute_agent("ChatGPT");
        let muted = svc.ingest_webhook(WebhookAiPayload {
            agent: Some("ChatGPT".into()),
            name: None,
            title: Some("Muted question".into()),
            message: None,
            subtitle: None,
            status: Some("waiting".into()),
            model: None,
            actionable: Some(true),
            category: None,
        });
        assert!(muted.is_none());
    }
}
