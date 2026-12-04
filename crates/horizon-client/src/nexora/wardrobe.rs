//! The wardrobe the Customize panel changes: the launcher's own skin and cape
//! library (`launcher/src/skins/library.rs`, the `wardrobe/` folder of the
//! launcher's data directory), the same file on Android and the desktop, so
//! a skin chosen in the game is the one the launcher shows, and the other way
//! round. The portrait is the launcher's software renderer
//! (`launcher/src/skins/preview.rs`): the two are included here as they are,
//! with the few helpers of `launcher/src/skins.rs` they use.
//!
//! A change is written twice: to `wardrobe.json`, and to the game's
//! `horizon-appearance.json` ([`crate::skins::appearance`]), which is then
//! read again, so the local player wears the new skin without a restart.
#![allow(dead_code)]
#[path = "../../../../launcher/src/skins/library.rs"]
pub mod library;
#[path = "../../../../launcher/src/skins/preview.rs"]
pub mod preview;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MAX_IMPORT_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Model {
    /// Four-pixel arms ("Steve").
    #[default]
    Classic,
    /// Three-pixel arms ("Alex").
    Slim,
}

pub fn read_file(file: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|file| {
            file.take(MAX_IMPORT_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(|e| format!("{}: {e}", file.display()))?;
    check_size(&bytes)?;
    Ok(bytes)
}

fn check_size(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_IMPORT_BYTES {
        return Err("The PNG must be at most 1 MiB.".into());
    }
    Ok(())
}

fn dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    check_size(bytes)?;
    image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png)
        .into_dimensions()
        .map_err(|_| "That isn't a PNG picture.".to_string())
}

fn decode(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map(|i| i.to_rgba8())
        .map_err(|_| "That isn't a PNG picture.".to_string())
}

/// A skin's picture, if it is one: 64×64 or 64×32.
pub fn read_skin(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    match dimensions(bytes)? {
        (64, 64) | (64, 32) => decode(bytes),
        (w, h) => Err(format!(
            "A skin is 64×64 (or the older 64×32) pixels; this one is {w}×{h}."
        )),
    }
}

/// A cape's picture, if it is one: 64×32 or 22×17.
pub fn read_cape(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    match dimensions(bytes)? {
        (64, 32) | (22, 17) => decode(bytes),
        (w, h) => Err(format!(
            "A cape is 64×32 (or the older 22×17) pixels; this one is {w}×{h}."
        )),
    }
}

/// Validates and decodes a static (64×32, 22×17, HD 2:1) or vertical animated cape sheet.
/// Returns `(decoded_sheet, frame_count)`.
pub fn read_cape_sheet(bytes: &[u8]) -> Result<(image::RgbaImage, usize), String> {
    let (w, h) = dimensions(bytes)?;
    if (w, h) == (64, 32) || (w, h) == (22, 17) {
        return Ok((decode(bytes)?, 1));
    }
    if w >= 64 && w <= 2048 && w.is_multiple_of(64) {
        let frame_h = w / 2;
        if h == frame_h {
            return Ok((decode(bytes)?, 1));
        }
        if h.is_multiple_of(frame_h) && !(w == 64 && h == 64) {
            let frames = (h / frame_h) as usize;
            if (2..=64).contains(&frames) {
                return Ok((decode(bytes)?, frames));
            }
        }
    }
    Err(format!(
        "A cape must be 64×32, 22×17, HD 2:1, or a vertical animated cape sheet (this one is {w}×{h})."
    ))
}

/// Returns how many vertical frames a decoded cape sheet contains.
pub fn cape_frame_count(cape: &image::RgbaImage) -> usize {
    let (w, h) = cape.dimensions();
    if w >= 64 && w.is_multiple_of(64) {
        let frame_h = w / 2;
        if h > frame_h && h.is_multiple_of(frame_h) && !(w == 64 && h == 64) {
            let frames = (h / frame_h) as usize;
            if (2..=64).contains(&frames) {
                return frames;
            }
        }
    }
    1
}

/// Extracts one cape frame normalized to 64×32 RGBA for preview/thumbnail rendering.
pub fn cape_frame_64x32(cape: &image::RgbaImage, frame_index: usize) -> image::RgbaImage {
    let (w, h) = cape.dimensions();
    if (w, h) == (64, 32) {
        return cape.clone();
    }
    if (w, h) == (22, 17) {
        let mut out = image::RgbaImage::new(64, 32);
        for y in 0..17 {
            for x in 0..22 {
                out.put_pixel(x, y, *cape.get_pixel(x, y));
            }
        }
        return out;
    }
    let frames = cape_frame_count(cape);
    let idx = frame_index % frames.max(1);
    let frame_h = if frames > 1 { w / 2 } else { h };
    let y0 = (idx as u32) * frame_h;
    let mut out = image::RgbaImage::new(64, 32);
    for dy in 0..32u32 {
        let sy = (y0 + (dy * frame_h) / 32).min(h.saturating_sub(1));
        for dx in 0..64u32 {
            let sx = ((dx * w) / 64).min(w.saturating_sub(1));
            out.put_pixel(dx, dy, *cape.get_pixel(sx, sy));
        }
    }
    out
}

/// Extracts one cape frame at HD resolution (up to `256×128` for HD 2:1 sheets)
/// for crisp 3D preview rendering without downscaling HD details to `64×32`.
pub fn cape_frame_raw(cape: &image::RgbaImage, frame_index: usize) -> image::RgbaImage {
    let (w, h) = cape.dimensions();
    if (w, h) == (22, 17) || w <= 64 {
        return cape_frame_64x32(cape, frame_index);
    }
    let frames = cape_frame_count(cape);
    let idx = frame_index % frames.max(1);
    let frame_h = if frames > 1 { w / 2 } else { h };
    let y0 = (idx as u32) * frame_h;
    if w <= 256 && frame_h == w / 2 {
        let mut out = image::RgbaImage::new(w, frame_h);
        for dy in 0..frame_h {
            let sy = (y0 + dy).min(h.saturating_sub(1));
            for dx in 0..w {
                out.put_pixel(dx, dy, *cape.get_pixel(dx, sy));
            }
        }
        return out;
    }
    let out_w = 256u32;
    let out_h = 128u32;
    let mut out = image::RgbaImage::new(out_w, out_h);
    for dy in 0..out_h {
        let sy = (y0 + (dy * frame_h) / out_h).min(h.saturating_sub(1));
        for dx in 0..out_w {
            let sx = ((dx * w) / out_w).min(w.saturating_sub(1));
            out.put_pixel(dx, dy, *cape.get_pixel(sx, sy));
        }
    }
    out
}

/// The default skin (Steve) as the renderer draws it when a skin is missing.
pub fn default_skin() -> image::RgbaImage {
    preview::default_steve()
}

/// The launcher's data directory, as the launcher that started the game named it
/// ([`crate::nexora::platform::set_launcher_home`]; the Android launcher runs the
/// game in its own process and does), else `HORIZON_LAUNCHER_HOME` when a launcher
/// set it in the environment (the desktop one may), else the platform data folder's
/// `horizon-launcher` (the desktop launcher's `backend::data_dir()`).
pub fn launcher_home() -> PathBuf {
    if let Some(dir) = named_home() {
        return dir;
    }
    if let Some(dir) = std::env::var_os("HORIZON_LAUNCHER_HOME").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = dirs_home() {
        return dir;
    }
    PathBuf::from(".")
}

/// Named by the launcher (`None` clears).
pub fn set_launcher_home(dir: Option<PathBuf>) {
    if let Ok(mut guard) = named().lock() {
        *guard = dir;
    }
}

fn named() -> &'static std::sync::Mutex<Option<PathBuf>> {
    static NAMED: std::sync::OnceLock<std::sync::Mutex<Option<PathBuf>>> =
        std::sync::OnceLock::new();
    NAMED.get_or_init(|| std::sync::Mutex::new(None))
}

fn named_home() -> Option<PathBuf> {
    named().lock().ok().and_then(|guard| guard.clone())
}

fn dirs_home() -> Option<PathBuf> {
    let base = if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
    }?;
    Some(base.join("horizon-launcher"))
}
