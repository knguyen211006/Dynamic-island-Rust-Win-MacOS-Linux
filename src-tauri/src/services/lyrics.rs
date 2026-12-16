use crate::models::{LyricLine, LyricsSnapshot};
use serde::Deserialize;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Deserialize)]
struct LrclibItem {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

pub struct LyricsService {
    client: reqwest::Client,
    cache: HashMap<String, LyricsSnapshot>,
}

impl LyricsService {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .user_agent("AxiomIslandRust/2.0.0")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            cache: HashMap::new(),
        }
    }

    pub fn cached(&self, key: &str) -> Option<LyricsSnapshot> {
        self.cache.get(key).cloned()
    }

    pub fn store_custom(&mut self, key: String, snap: LyricsSnapshot) {
        self.cache.insert(key, snap);
    }

    pub async fn fetch(&mut self, title: &str, artist: &str) -> LyricsSnapshot {
        let clean_title = clean_track_title(title);
        let key = format!("{}::{}", clean_title.to_lowercase(), artist.trim().to_lowercase());
        if let Some(hit) = self.cached(&key) {
            return hit;
        }

        let query = if artist.trim().is_empty() {
            clean_title.clone()
        } else {
            format!("{} {}", artist.trim(), clean_title)
        };

        let resp = self
            .client
            .get("https://lrclib.net/api/search")
            .query(&[("q", query.as_str())])
            .send()
            .await;

        let snap = match resp {
            Ok(r) if r.status().is_success() => {
                let items: Vec<LrclibItem> = r.json().await.unwrap_or_default();
                if let Some(best) = items
                    .iter()
                    .find(|i| i.synced_lyrics.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false))
                    .or_else(|| items.first())
                {
                    if let Some(synced) = &best.synced_lyrics {
                        let lines = parse_lrc(synced);
                        if !lines.is_empty() {
                            LyricsSnapshot {
                                track_key: key.clone(),
                                status: "found".into(),
                                synced: true,
                                source: "lrclib".into(),
                                lines,
                            }
                        } else {
                            not_found_snap(&key)
                        }
                    } else if let Some(plain) = &best.plain_lyrics {
                        let lines: Vec<LyricLine> = plain
                            .lines()
                            .map(str::trim)
                            .filter(|l| !l.is_empty())
                            .enumerate()
                            .map(|(idx, text)| LyricLine {
                                time_sec: (idx as f64) * 3.0,
                                text: text.to_string(),
                            })
                            .collect();
                        if !lines.is_empty() {
                            LyricsSnapshot {
                                track_key: key.clone(),
                                status: "found".into(),
                                synced: false,
                                source: "lrclib".into(),
                                lines,
                            }
                        } else {
                            not_found_snap(&key)
                        }
                    } else {
                        not_found_snap(&key)
                    }
                } else {
                    not_found_snap(&key)
                }
            }
            _ => not_found_snap(&key),
        };

        self.store_custom(key, snap.clone());
        snap
    }
}

fn not_found_snap(key: &str) -> LyricsSnapshot {
    LyricsSnapshot {
        track_key: key.to_string(),
        status: "not_found".into(),
        synced: false,
        source: "lrclib".into(),
        lines: Vec::new(),
    }
}

fn clean_track_title(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for tag in ["(Official Video)", "(Official M/V)", "(M/V)", "[Official Video]", " - YouTube"] {
        s = s.replace(tag, "");
    }
    s.trim().to_string()
}

fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if !line.starts_with('[') {
            continue;
        }
        let Some(end_bracket) = line.find(']') else { continue };
        let ts = &line[1..end_bracket];
        let lyric = line[end_bracket + 1..].trim();
        if lyric.is_empty() {
            continue;
        }
        let parts: Vec<&str> = ts.split(':').collect();
        if parts.len() != 2 {
            continue;
        }
        let Ok(mins) = parts[0].parse::<f64>() else { continue };
        let Ok(secs) = parts[1].parse::<f64>() else { continue };
        out.push(LyricLine {
            time_sec: mins * 60.0 + secs,
            text: lyric.to_string(),
        });
    }
    out.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synced_lrc_and_cleans_youtube_suffix() {
        assert_eq!(clean_track_title("Đen - Vị nhà (Official M/V) - YouTube"), "Đen - Vị nhà");
        let lines = parse_lrc("[00:12.50] Rời nhà đi khắp nơi\n[00:05.00] Nhạc dạo đầu\n[bad] ignore");
        assert_eq!(lines.len(), 2);
        assert!((lines[0].time_sec - 5.0).abs() < 0.01);
        assert_eq!(lines[1].text, "Rời nhà đi khắp nơi");
    }
}
