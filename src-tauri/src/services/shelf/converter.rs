use crate::services::base64_util::base64_encode;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const MAX_INPUT: u64 = 25 * 1024 * 1024;

pub fn read_file_data_url(path: &Path) -> Result<String, String> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "gif" => "image/gif",
        _ => return Err("unsupported_image_type".into()),
    };
    if !path.is_file() { return Err("file_not_found".into()); }
    let input = File::open(path).map_err(|e| e.to_string())?;
    let len = input.metadata().map_err(|e| e.to_string())?.len();
    if len > MAX_INPUT { return Err("image_too_large".into()); }
    let mut bytes = Vec::with_capacity(len as usize);
    // Enforce the cap even if the input grows after the metadata check.
    input.take(MAX_INPUT + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_INPUT { return Err("image_too_large".into()); }
    Ok(format!("data:{mime};base64,{}", base64_encode(&bytes)))
}

fn write_unique(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    for index in 0u32.. {
        let suffix = if index == 0 { String::new() } else { format!("_{index}") };
        let path = dir.join(format!("{stem}_axiom{suffix}.{ext}"));
        let mut file = match File::create_new(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        if let Err(e) = file.write_all(bytes).and_then(|_| file.flush()) {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(e);
        }
        return Ok(path);
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

pub fn save_converted_file(data_dir: &Path, source: &Path, ext: &str, bytes: &[u8]) -> Result<String, String> {
    if !matches!(ext, "png" | "jpg" | "webp" | "pdf") {
        return Err("unsupported_target_extension".into());
    }
    if bytes.is_empty() { return Err("empty_export".into()); }
    if !source.is_file() { return Err("file_not_found".into()); }
    let stem = source.file_stem().and_then(|s| s.to_str()).ok_or("invalid_filename")?;
    let parent = source.parent().ok_or("invalid_filename")?;
    let path = write_unique(parent, stem, ext, bytes).or_else(|_| {
        let exports = data_dir.join("exports");
        fs::create_dir_all(&exports)?;
        write_unique(&exports, stem, ext, bytes)
    }).map_err(|e| e.to_string())?;
    path.into_os_string().into_string().map_err(|_| "invalid_filename".into())
}
