use crate::models::NoteEntry;
use crate::services::store::{load_json, save_json};
use chrono::Utc;
use std::path::PathBuf;

const FILE_NAME: &str = "notes.json";

pub struct NotesService {
    data_dir: PathBuf,
    items: Vec<NoteEntry>,
}

impl NotesService {
    pub fn new(data_dir: PathBuf) -> Self {
        let mut items: Vec<NoteEntry> = load_json(&data_dir, FILE_NAME);
        if items.is_empty() {
            let now = Utc::now().timestamp_millis();
            items.push(NoteEntry {
                id: format!("note-{now}"),
                title: "Ghi chú nhanh — Axiom Rust".into(),
                content: "Mọi ghi chú được lưu tự động xuống ổ đĩa bằng Rust Core.\nBạn có thể ghim, sửa hoặc xuất ra file .md bất cứ lúc nào.".into(),
                pinned: true,
                created_at: now,
                updated_at: now,
            });
            save_json(&data_dir, FILE_NAME, &items);
        }
        Self { data_dir, items }
    }

    fn sort_and_save(&mut self) {
        self.items.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });
        save_json(&self.data_dir, FILE_NAME, &self.items);
    }

    pub fn list(&self) -> Vec<NoteEntry> {
        self.items.clone()
    }

    pub fn create(&mut self, title: Option<String>, content: Option<String>) -> NoteEntry {
        let now = Utc::now().timestamp_millis();
        let entry = NoteEntry {
            id: format!("note-{now}-{}", self.items.len() + 1),
            title: title
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Ghi chú mới".into()),
            content: content.unwrap_or_default(),
            pinned: false,
            created_at: now,
            updated_at: now,
        };
        self.items.insert(0, entry.clone());
        self.sort_and_save();
        entry
    }

    pub fn update(&mut self, id: &str, title: String, content: String) -> bool {
        if let Some(n) = self.items.iter_mut().find(|n| n.id == id) {
            n.title = title;
            n.content = content;
            n.updated_at = Utc::now().timestamp_millis();
            self.sort_and_save();
            return true;
        }
        false
    }

    pub fn toggle_pin(&mut self, id: &str) -> bool {
        if let Some(n) = self.items.iter_mut().find(|n| n.id == id) {
            n.pinned = !n.pinned;
            n.updated_at = Utc::now().timestamp_millis();
            self.sort_and_save();
            return true;
        }
        false
    }

    pub fn delete(&mut self, id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|n| n.id != id);
        if self.items.len() != before {
            self.sort_and_save();
            return true;
        }
        false
    }

    pub fn export_markdown(&self, id: &str) -> Result<String, String> {
        let note = self
            .items
            .iter()
            .find(|n| n.id == id)
            .ok_or_else(|| "Không tìm thấy ghi chú".to_string())?;
        let slug: String = note
            .title
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .take(40)
            .collect();
        let exports_dir = self.data_dir.join("exports");
        let _ = std::fs::create_dir_all(&exports_dir);
        let clean_slug = slug.trim_matches('_');
        let base_name = if clean_slug.is_empty() { "note" } else { clean_slug };
        let out_path = exports_dir.join(format!("{base_name}_{}.md", Utc::now().timestamp()));
        let md = format!("# {}\n\n{}\n", note.title, note.content);
        std::fs::write(&out_path, md).map_err(|e| e.to_string())?;
        Ok(out_path.to_string_lossy().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_crud_and_empty_slug_export() {
        let dir = std::env::temp_dir().join(format!("axiom_qa_notes_{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)));
        let mut svc = NotesService::new(dir.clone());
        let created = svc.create(Some("!!!".into()), Some("Nội dung tiếng Việt".into()));
        assert!(svc.toggle_pin(&created.id));
        let exported = svc.export_markdown(&created.id).expect("export md");
        assert!(exported.contains("note_"));
        assert!(std::path::Path::new(&exported).exists());
        assert!(svc.delete(&created.id));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
