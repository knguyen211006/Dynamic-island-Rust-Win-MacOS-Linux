mod images;

use crate::models::ClipboardItem;
use crate::services::store::{load_json, save_json};
use chrono::Utc;
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "clipboard.json";
const IMAGE_DIR: &str = "clip_images";
const HISTORY_LIMIT: usize = 50;

pub struct ClipboardService {
    data_dir: PathBuf,
    items: Vec<ClipboardItem>,
    last_seen: String,
    last_image_hash: Option<u64>,
    next_seq: u64,
}

impl ClipboardService {
    pub fn new(data_dir: PathBuf) -> Self {
        let mut items: Vec<ClipboardItem> = load_json(&data_dir, FILE_NAME);
        let count = items.len();
        items.retain(|i| !looks_like_secret(&i.text) && !i.file_paths.iter().any(|p| looks_like_secret(p)));
        let last = items.iter().max_by_key(|i| i.copied_at);
        let last_seen = last.map(|i| i.text.clone()).unwrap_or_default();
        let last_image_hash = last.filter(|i| i.kind == "image").and_then(|i| {
            u64::from_str_radix(i.id.strip_prefix("clip-image-")?, 16).ok()
        });
        let mut service = Self { data_dir, items, last_seen, last_image_hash, next_seq: 1 };
        if count != service.items.len() || count > HISTORY_LIMIT {
            service.sort_and_save();
        }
        service
    }

    pub fn list(&self) -> Vec<ClipboardItem> {
        self.items.clone()
    }

    pub fn get(&self, id: &str) -> Option<ClipboardItem> {
        let item = self.items.iter().find(|i| i.id == id)?;
        if item.kind == "image" && self.owned_image(item).is_none() {
            return None;
        }
        Some(item.clone())
    }

    // A persisted path must never authorize reading or deleting an unrelated file.
    fn owned_image(&self, item: &ClipboardItem) -> Option<PathBuf> {
        let hash = item.id.strip_prefix("clip-image-")?;
        if item.kind != "image" || hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let expected = self.data_dir.join(IMAGE_DIR).join(format!("{}.png", item.id));
        (Path::new(item.image_path.as_ref()?) == expected).then_some(expected)
    }

    pub fn ingest_text(&mut self, raw: String, _skip_secrets: bool) -> bool {
        // Older callers pass a preference. It must never disable filtering.
        let trimmed = raw.trim();
        if trimmed.is_empty() || looks_like_secret(trimmed) || raw == self.last_seen {
            return false;
        }
        let is_link = trimmed.split_once("://").is_some_and(|(scheme, rest)| {
            (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
                && !rest.starts_with('/') && !trimmed.chars().any(char::is_whitespace)
                && reqwest::Url::parse(trimmed).is_ok_and(|url| url.has_host())
        });
        if !is_link && !trimmed.contains(['\r', '\n', '\0']) {
            let path = Path::new(trimmed);
            if path.metadata().is_ok_and(|m| m.is_dir() || m.is_file()) {
                return self.ingest_files(vec![trimmed.to_owned()]);
            }
        }
        let preview = trimmed.replace('\r', "").replace('\n', " ").chars().take(120).collect();
        self.record_text(if is_link { "link" } else { "text" }, raw, preview, Vec::new())
    }

    pub fn ingest_files(&mut self, paths: Vec<String>) -> bool {
        if paths.is_empty() || paths.iter().any(|p| p.trim().is_empty() || p.contains('\0') || looks_like_secret(p)) {
            return false;
        }
        let text = paths.join("\n");
        if text == self.last_seen {
            return false;
        }
        let name = Path::new(&paths[0]).file_name().and_then(|s| s.to_str()).unwrap_or(&paths[0]);
        let preview = if paths.len() == 1 { name.to_owned() } else { format!("{name} (+{})", paths.len() - 1) };
        self.record_text("file", text, preview, paths)
    }

    fn record_text(&mut self, kind: &str, text: String, preview: String, file_paths: Vec<String>) -> bool {
        self.last_seen = text.clone();
        self.last_image_hash = None;
        let now = Utc::now().timestamp_millis();
        let (id, pinned) = if let Some(pos) = self.items.iter().position(|i| i.text == text && i.kind != "image") {
            let old = self.items.remove(pos);
            (old.id, old.pinned)
        } else {
            let id = format!("clip-{now}-{}", self.next_seq);
            self.next_seq += 1;
            (id, false)
        };
        self.items.insert(0, ClipboardItem {
            id, kind: kind.into(), category: detect_category(&text), text, preview, pinned,
            copied_at: now, file_paths, image_path: None, image_data_url: None,
        });
        self.sort_and_save();
        true
    }

    pub fn ingest_image_rgba(&mut self, width: usize, height: usize, rgba: &[u8]) -> bool {
        let Some(hash) = images::fingerprint(width, height, rgba) else { return false };
        if self.last_image_hash == Some(hash) {
            return false;
        }
        let id = format!("clip-image-{hash:016x}");
        let path = self.data_dir.join(IMAGE_DIR).join(format!("{id}.png"));
        let existing = self.items.iter().position(|i| i.id == id);
        let now = Utc::now().timestamp_millis();
        let item = if let Some(pos) = existing.filter(|_| path.is_file()) {
            let mut old = self.items.remove(pos);
            old.copied_at = now;
            old
        } else {
            let Some(url) = images::save(&path, width, height, rgba) else { return false };
            let pinned = existing.is_some_and(|pos| self.items.remove(pos).pinned);
            ClipboardItem {
                id, kind: "image".into(), text: String::new(), preview: format!("Ảnh {width}×{height}"),
                category: "other".into(), pinned, copied_at: now, file_paths: Vec::new(),
                image_path: Some(path.to_string_lossy().into_owned()), image_data_url: Some(url),
            }
        };
        self.last_seen.clear();
        self.last_image_hash = Some(hash);
        self.items.insert(0, item);
        self.sort_and_save();
        true
    }

    fn discard(&mut self, pos: usize) {
        let item = self.items.remove(pos);
        if let Some(path) = self.owned_image(&item) {
            let _ = std::fs::remove_file(path);
        }
    }

    fn sort_and_save(&mut self) {
        self.items.sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.copied_at.cmp(&a.copied_at)));
        while self.items.len() > HISTORY_LIMIT {
            let Some(pos) = self.items.iter().rposition(|i| !i.pinned) else { break };
            self.discard(pos);
        }
        save_json(&self.data_dir, FILE_NAME, &self.items);
    }

    pub fn toggle_pin(&mut self, id: &str) {
        if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
            i.pinned = !i.pinned;
            self.sort_and_save();
        }
    }

    pub fn remove(&mut self, id: &str) {
        if let Some(pos) = self.items.iter().position(|i| i.id == id) {
            self.discard(pos);
            self.sort_and_save();
        }
    }

    pub fn clear_unpinned(&mut self) {
        for pos in (0..self.items.len()).rev() {
            if !self.items[pos].pinned { self.discard(pos); }
        }
        self.sort_and_save();
    }
}

// Avoid re-decoding a large unchanged bitmap every 850 ms on Windows.
pub fn sequence() -> Option<u32> {
    #[cfg(target_os = "windows")]
    {
        let n = unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
        (n != 0).then_some(n)
    }
    #[cfg(not(target_os = "windows"))]
    { None }
}

pub fn read_os_clipboard_files() -> Option<Vec<String>> {
    #[cfg(target_os = "windows")]
    { crate::platform::read_clipboard_files() }
    #[cfg(not(target_os = "windows"))]
    { None }
}

pub fn read_os_clipboard_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

pub fn read_os_clipboard_image() -> Option<(usize, usize, Vec<u8>)> {
    let image = arboard::Clipboard::new().ok()?.get_image().ok()?;
    Some((image.width, image.height, image.bytes.into_owned()))
}

fn write_clipboard(write: impl FnOnce(&mut arboard::Clipboard) -> Result<(), arboard::Error>) -> bool {
    // On X11 the last clipboard instance owns the selection until another app takes it.
    #[cfg(target_os = "linux")]
    {
        static OWNER: std::sync::Mutex<Option<arboard::Clipboard>> = std::sync::Mutex::new(None);
        let Ok(mut owner) = OWNER.lock() else { return false };
        if owner.is_none() { *owner = arboard::Clipboard::new().ok(); }
        owner.as_mut().is_some_and(|cb| write(cb).is_ok())
    }
    #[cfg(not(target_os = "linux"))]
    { arboard::Clipboard::new().is_ok_and(|mut cb| write(&mut cb).is_ok()) }
}

pub fn write_os_clipboard_text(text: &str) -> bool {
    write_clipboard(|cb| cb.set_text(text.to_owned()))
}

pub fn restore(item: ClipboardItem) -> bool {
    match item.kind.as_str() {
        "image" => item.image_path.as_deref().and_then(|p| images::read(Path::new(p)))
            .is_some_and(|image| write_clipboard(|cb| cb.set_image(image))),
        "file" if !item.file_paths.is_empty() => crate::platform::copy_files_to_clipboard(&item.file_paths)
            || write_os_clipboard_text(&item.file_paths.join("\n")),
        _ => write_os_clipboard_text(&item.text),
    }
}

pub(crate) fn looks_like_secret(s: &str) -> bool {
    let low = s.trim().to_ascii_lowercase();
    low.contains("begin private key") || low.contains("begin rsa private key")
        || low.contains("begin openssh private key") || low.contains("begin ec private key")
        || low.contains("begin encrypted private key") || low.contains("bearer ")
        || low.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_').any(|word| {
            word.starts_with("sk-") || word.starts_with("ghp_")
                || word.starts_with("github_pat_") || word.starts_with("akia")
        })
}

fn detect_category(s: &str) -> String {
    if s.contains("fn ") || s.contains("const ") || s.contains("import ") || s.contains("http://") || s.contains("https://") {
        "code".into()
    } else if s.contains('@') {
        "work".into()
    } else {
        "other".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::{base64_util::base64_decode, smart_clipboard::detect_smart_card};
    use std::fs;

    fn fixture() -> ClipboardService {
        let dir = std::env::temp_dir().join(format!("axiom-clip-{}-{:?}", std::process::id(), std::thread::current().id()));
        fs::create_dir_all(&dir).unwrap();
        ClipboardService::new(dir)
    }

    #[test]
    fn filters_secrets_before_history_and_smart_cards() {
        let mut svc = fixture();
        for raw in [" sk-abc", "ghp_example", "Bearer token", "-----BEGIN PRIVATE KEY-----",
            "Authorization: Bearer token", "https://example.com/?token=ghp_example", r#"{"key":"sk-example"}"#] {
            assert!(looks_like_secret(raw));
            assert!(!svc.ingest_text(raw.into(), false));
            assert!(!svc.ingest_files(vec![raw.into()]));
            assert!(detect_smart_card(raw, 0).is_none());
        }
        assert!(svc.list().is_empty() && svc.last_seen.is_empty());
        assert!(!svc.data_dir.join(FILE_NAME).exists());
        fs::remove_dir_all(svc.data_dir).unwrap();
    }

    #[test]
    fn classifies_text_and_links_and_preserves_pins() {
        let mut svc = fixture();
        let url = "  https://example.com/path?q=1  ";
        assert!(svc.ingest_text(url.into(), true));
        let item = &svc.list()[0];
        assert_eq!(item.kind, "link");
        assert_eq!(item.text, url);
        assert_eq!(item.category, "code");
        for text in ["hello world", "https://a.test https://b.test", "http://", "abcđ hello"] {
            assert!(svc.ingest_text(text.into(), true));
            assert_eq!(svc.items[0].kind, "text");
            assert!(detect_smart_card(text, 0).is_none());
        }
        svc.toggle_pin(&item.id);
        svc.clear_unpinned();
        assert_eq!(svc.items.len(), 1);
        assert!(svc.items[0].pinned);
        fs::remove_dir_all(svc.data_dir).unwrap();
    }

    #[test]
    fn classifies_local_paths_and_deduplicates_ordered_file_lists() {
        let mut svc = fixture();
        let file = svc.data_dir.join("report.pdf");
        fs::write(&file, b"fixture").unwrap();
        let file = file.to_str().unwrap().to_owned();
        let folder = svc.data_dir.to_str().unwrap().to_owned();
        assert!(svc.ingest_text(format!(" {file} "), true));
        assert_eq!(svc.items[0].kind, "file");
        assert_eq!(svc.items[0].file_paths, [file.clone()]);
        assert!(!svc.ingest_files(vec![file.clone()]));
        assert!(svc.ingest_text(folder.clone(), true));
        assert_eq!(svc.items[0].kind, "file");
        let paths = vec![file, folder];
        assert!(svc.ingest_files(paths.clone()));
        assert!(!svc.ingest_files(paths.clone()));
        assert_eq!(svc.items[0].preview, "report.pdf (+1)");
        assert_eq!(svc.items[0].file_paths, paths);
        assert_eq!(svc.items.len(), 3);
        fs::remove_dir_all(svc.data_dir).unwrap();
    }

    #[test]
    fn full_png_and_thumbnail_roundtrip_deduplicate_and_remove() {
        let mut svc = fixture();
        let rgba: Vec<u8> = (0..480 * 120 * 4).map(|i| (i % 251) as u8).collect();
        assert!(!svc.ingest_image_rgba(0, 120, &[]));
        assert!(!svc.ingest_image_rgba(usize::MAX, 2, &rgba));
        assert!(!svc.ingest_image_rgba(480, 121, &rgba));
        assert!(svc.ingest_image_rgba(480, 120, &rgba));
        assert!(!svc.ingest_image_rgba(480, 120, &rgba));
        let item = svc.list().pop().unwrap();
        assert_eq!(item.kind, "image");
        assert_eq!(item.preview, "Ảnh 480×120");
        let path = svc.data_dir.join(IMAGE_DIR).join(format!("{}.png", item.id));
        assert_eq!(Path::new(item.image_path.as_ref().unwrap()), path);
        let full = images::read(&path).unwrap();
        assert_eq!((full.width, full.height), (480, 120));
        assert_eq!(full.bytes.as_ref(), rgba);
        let bytes = base64_decode(item.image_data_url.unwrap().strip_prefix("data:image/png;base64,").unwrap()).unwrap();
        let thumb = png::Decoder::new(&bytes[..]).read_info().unwrap();
        assert_eq!(thumb.info().size(), (240, 60));
        let mut svc = ClipboardService::new(svc.data_dir);
        assert!(!svc.ingest_image_rgba(480, 120, &rgba));
        assert!(svc.ingest_text("hello".into(), true));
        assert!(svc.ingest_image_rgba(480, 120, &rgba));
        assert_eq!(svc.items.len(), 2);
        svc.remove(&item.id);
        assert!(!path.exists());
        fs::remove_dir_all(svc.data_dir).unwrap();
    }

    #[test]
    fn trims_image_files_and_keeps_only_pinned_png_on_clear() {
        let mut svc = fixture();
        assert!(svc.ingest_image_rgba(2, 1, &[1; 8]));
        let first = svc.owned_image(&svc.items[0]).unwrap();
        assert!(svc.ingest_image_rgba(1, 2, &[1; 8]));
        let second = svc.items[0].clone();
        let second_path = svc.owned_image(&second).unwrap();
        svc.toggle_pin(&second.id);
        for i in 0..49 { assert!(svc.ingest_text(format!("item {i}"), true)); }
        assert_eq!(svc.items.len(), HISTORY_LIMIT);
        assert!(!first.exists());
        assert!(svc.ingest_image_rgba(1, 1, &[3; 4]));
        svc.clear_unpinned();
        assert_eq!(fs::read_dir(svc.data_dir.join(IMAGE_DIR)).unwrap().count(), 1);
        assert!(second_path.exists());
        svc.toggle_pin(&second.id);
        svc.clear_unpinned();
        assert!(!second_path.exists());
        fs::remove_dir_all(svc.data_dir).unwrap();
    }

    #[test]
    fn legacy_json_defaults_to_plain_text() {
        let dir = fixture().data_dir;
        fs::write(dir.join(FILE_NAME), r#"[{"id":"old","text":"old text","preview":"old text","category":"other","pinned":true,"copiedAt":42}]"#).unwrap();
        let old = ClipboardService::new(dir.clone()).get("old").unwrap();
        assert_eq!(old.kind, "text");
        assert!(old.image_data_url.is_none() && old.image_path.is_none() && old.file_paths.is_empty());
        assert!(old.pinned);
        fs::remove_dir_all(dir).unwrap();
    }
}
