pub mod converter;

use crate::models::ShelfFileItem;
use crate::services::store::{load_json, save_json};
use chrono::Utc;
use std::fs;
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "shelf.json";

pub struct ShelfService {
    data_dir: PathBuf,
    items: Vec<ShelfFileItem>,
}

impl ShelfService {
    pub fn new(data_dir: PathBuf) -> Self {
        let items: Vec<ShelfFileItem> = load_json(&data_dir, FILE_NAME);
        Self { data_dir, items }
    }

    fn save(&self) {
        save_json(&self.data_dir, FILE_NAME, &self.items);
    }

    pub fn list(&self) -> Vec<ShelfFileItem> {
        self.items.clone()
    }

    pub fn add_paths(&mut self, paths: Vec<String>) -> usize {
        let now = Utc::now().timestamp_millis();
        let mut added = 0;
        for raw in paths {
            let trimmed = raw.trim().trim_matches('"').to_string();
            if trimmed.is_empty() {
                continue;
            }
            let p = Path::new(&trimmed);
            if !p.exists() {
                continue;
            }
            if self.items.iter().any(|i| i.path.eq_ignore_ascii_case(&trimmed)) {
                continue;
            }
            let meta = fs::metadata(p).ok();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let size_bytes = meta.as_ref().map(|m| if m.is_file() { m.len() } else { 0 }).unwrap_or(0);
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| trimmed.clone());
            let extension = if is_dir {
                "folder".into()
            } else {
                p.extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default()
            };

            self.items.insert(
                0,
                ShelfFileItem {
                    id: format!("shelf-{now}-{}", added + 1),
                    name,
                    path: trimmed,
                    size_bytes,
                    extension,
                    is_directory: is_dir,
                    added_at: now,
                },
            );
            added += 1;
        }
        while self.items.len() > 60 {
            self.items.pop();
        }
        if added > 0 {
            self.save();
        }
        added
    }

    pub fn remove(&mut self, id: &str) {
        self.items.retain(|i| i.id != id);
        self.save();
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::{converter::*, *};

    #[test]
    fn converted_names_are_unique_and_targets_are_allowlisted() {
        let dir = std::env::temp_dir().join(format!("axiom-convert-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let source = dir.join("ảnh gốc.v2.PNG");
        fs::write(&source, [1, 2, 3]).unwrap();
        let save = |ext, byte| save_converted_file(&dir, &source, ext, &[byte]).map(PathBuf::from);
        for ext in ["../png", "PNG", "jpeg", "exe", "", "pdf/../file"] {
            assert!(save(ext, 0).is_err());
        }
        for ext in ["png", "jpg", "webp", "pdf"] {
            let first = save(ext, 4).unwrap();
            let second = save(ext, 5).unwrap();
            assert_eq!(first, dir.join(format!("ảnh gốc.v2_axiom.{ext}")));
            assert_eq!(second, dir.join(format!("ảnh gốc.v2_axiom_1.{ext}")));
            assert_eq!(fs::read(first).unwrap(), [4]);
            assert_eq!(fs::read(second).unwrap(), [5]);
        }
        assert_eq!(fs::read(source).unwrap(), [1, 2, 3]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn data_url_checks_mime_size_and_file_type() {
        let dir = std::env::temp_dir().join(format!("axiom-read-{}.png", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(read_file_data_url(&dir).is_err());
        for (ext, mime) in [("PNG", "png"), ("jpg", "jpeg"), ("jpeg", "jpeg"), ("webp", "webp"), ("bmp", "bmp"), ("gif", "gif")] {
            let path = dir.join(format!("source.{ext}"));
            fs::write(&path, b"abc").unwrap();
            assert_eq!(read_file_data_url(&path).unwrap(), format!("data:image/{mime};base64,YWJj"));
        }
        let large = dir.join("large.jpg");
        fs::File::create(&large).unwrap().set_len(25 * 1024 * 1024 + 1).unwrap();
        assert_eq!(read_file_data_url(&large).unwrap_err(), "image_too_large");
        assert!(read_file_data_url(&dir.join("missing.png")).is_err());
        assert!(read_file_data_url(&dir.join("doc.svg")).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
