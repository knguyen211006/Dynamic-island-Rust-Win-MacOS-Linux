use crate::services::base64_util::base64_encode;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

const THUMB_EDGE: usize = 240;
const MAX_RGBA: usize = 512 * 1024 * 1024;

fn rgba_size(w: usize, h: usize) -> Option<usize> {
    let bytes = w.checked_mul(h)?.checked_mul(4)?;
    (1..=MAX_RGBA).contains(&bytes).then_some(bytes)
}

pub(super) fn fingerprint(w: usize, h: usize, rgba: &[u8]) -> Option<u64> {
    if rgba_size(w, h)? != rgba.len() {
        return None;
    }
    // FNV-1a with fixed-width dimensions so the key survives architecture changes.
    let mut hash = 0xcbf29ce484222325u64;
    for byte in (w as u64).to_le_bytes().into_iter()
        .chain((h as u64).to_le_bytes()).chain(rgba.iter().copied()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    Some(hash)
}

fn encode(out: impl Write, w: usize, h: usize, rgba: &[u8]) -> Result<(), png::EncodingError> {
    let mut encoder = png::Encoder::new(out, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()
}

pub(super) fn save(path: &Path, w: usize, h: usize, rgba: &[u8]) -> Option<String> {
    let edge = w.max(h).max(THUMB_EDGE);
    let scaled = |n: usize| ((n * THUMB_EDGE + edge / 2) / edge).max(1);
    let (tw, th) = (scaled(w), scaled(h));
    let mut thumb = Vec::with_capacity(tw * th * 4);
    for y in 0..th {
        for x in 0..tw {
            let offset = ((y * h / th) * w + x * w / tw) * 4;
            thumb.extend_from_slice(&rgba[offset..offset + 4]);
        }
    }
    let mut png = Vec::new();
    encode(&mut png, tw, th, &thumb).ok()?;
    fs::create_dir_all(path.parent()?).ok()?;
    // Never follow an existing file/symlink or leave a partial PNG on failure.
    let mut out = BufWriter::new(File::create_new(path).ok()?);
    if encode(&mut out, w, h, rgba).is_err() || out.flush().is_err() {
        drop(out);
        let _ = fs::remove_file(path);
        return None;
    }
    Some(format!("data:image/png;base64,{}", base64_encode(&png)))
}

pub(super) fn read(path: &Path) -> Option<arboard::ImageData<'static>> {
    let mut reader = png::Decoder::new(BufReader::new(File::open(path).ok()?)).read_info().ok()?;
    let info = reader.info();
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let (width, height) = (info.width as usize, info.height as usize);
    let mut pixels = vec![0; rgba_size(width, height)?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    if frame.buffer_size() != pixels.len() {
        return None;
    }
    Some(arboard::ImageData { width, height, bytes: pixels.into() })
}
