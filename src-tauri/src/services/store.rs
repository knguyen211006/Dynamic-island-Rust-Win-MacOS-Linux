use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub fn ensure_dir(dir: &Path) {
    let _ = fs::create_dir_all(dir);
}

pub fn load_json<T: DeserializeOwned + Default>(dir: &Path, filename: &str) -> T {
    let path = dir.join(filename);
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        Err(_) => T::default(),
    }
}

pub fn save_json<T: Serialize>(dir: &Path, filename: &str, value: &T) {
    let _ = try_save_json(dir, filename, value);
}

pub fn try_save_json<T: Serialize>(dir: &Path, filename: &str, value: &T) -> std::io::Result<()> {
    ensure_dir(dir);
    let target: PathBuf = dir.join(filename);
    let tmp: PathBuf = dir.join(format!("{filename}.tmp"));
    let json = serde_json::to_string_pretty(value)?;
    fs::write(&tmp, json)?;
    fs::rename(tmp, target)
}
