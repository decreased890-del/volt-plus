//! Player texture layout normalization, shared by the engine and launcher previews.
/// Maximum number of vertical frames accepted from an animated cape sprite sheet.
pub const MAX_CAPE_FRAMES: usize = 128;

/// Whether `(width, height)` is a valid static or vertical-strip animated cape texture.
/// Supports vanilla `64x32`, legacy `22x17`, HD `2:1` static (`128x64`, `256x128`, `512x256`,
/// `1024x512`), and vertical animated sprite sheets whose frame height is `width / 2`
/// (`width >= 32`, `width % 2 == 0`, `height = (width / 2) * N`, `2 <= N <= MAX_CAPE_FRAMES`),
/// plus `22x(17*N)`.
pub fn is_valid_cape_dimensions(width: u32, height: u32) -> bool {
    if width == 0 || height == 0 || width > 1024 {
        return false;
    }
    if (width == 64 && height == 32) || (width == 22 && height == 17) {
        return true;
    }
    if width == 22 && height > 17 && height % 17 == 0 && (height / 17) as usize <= MAX_CAPE_FRAMES {
        return true;
    }
    if width >= 32 && width % 2 == 0 {
        let frame_h = width / 2;
        if height == frame_h
            || (height > frame_h
                && height % frame_h == 0
                && (height / frame_h) as usize <= MAX_CAPE_FRAMES)
        {
            return true;
        }
    }
    false
}

/// Number of frames and per-frame height `(frame_h, frame_count)` for a cape image.
pub fn cape_frame_layout(width: u32, height: u32) -> Option<(u32, usize)> {
    if width == 0 || height == 0 {
        return None;
    }
    if width == 22 && height % 17 == 0 {
        let count = (height / 17) as usize;
        if (1..=MAX_CAPE_FRAMES).contains(&count) {
            return Some((17, count));
        }
    }
    if width >= 32 && width % 2 == 0 {
        let frame_h = width / 2;
        if height >= frame_h && height % frame_h == 0 {
            let count = (height / frame_h) as usize;
            if (1..=MAX_CAPE_FRAMES).contains(&count) {
                return Some((frame_h, count));
            }
        }
    }
    Some((height, 1))
}

/// Normalizes a single cape frame `(width, height)` into the top half of a 64x64 skin slot.
fn normalize_cape_frame(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return None;
    }
    let mut img = vec![0u8; 64 * 64 * 4];
    let (fit_w, fit_h) = if w <= 64 && h <= 32 { (w, h) } else { (64, 32) };
    for y in 0..fit_h {
        for x in 0..fit_w {
            let (sx, sy) = (x * w / fit_w, y * h / fit_h);
            let (s, d) = ((sy * w + sx) * 4, (y * 64 + x) * 4);
            img[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
        }
    }
    Some(img)
}

/// Splits a static or vertical-strip animated cape texture into normalized 64x64-slot frames.
pub fn process_cape_frames(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<Vec<u8>>> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return None;
    }
    let (frame_h, count) = cape_frame_layout(width, height)?;
    let frame_bytes = w * frame_h as usize * 4;
    let mut frames = Vec::with_capacity(count);
    for idx in 0..count {
        let start = idx * frame_bytes;
        let end = start + frame_bytes;
        if end > rgba.len() {
            break;
        }
        if let Some(frame) = normalize_cape_frame(width, frame_h, &rgba[start..end]) {
            frames.push(frame);
        }
    }
    if frames.is_empty() {
        None
    } else {
        Some(frames)
    }
}

/// Splits an HD (`width > 64`, 2:1 aspect per frame) static or vertical-strip
/// animated cape texture into `256x128` RGBA frames for crisp in-game rendering.
/// Returns `None` for standard `64x32` / `22x17` capes.
pub fn process_cape_frames_hd(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Option<(u32, u32, Vec<Vec<u8>>)> {
    let (w, h) = (width as usize, height as usize);
    if w <= 64 || h == 0 || rgba.len() < w * h * 4 {
        return None;
    }
    let (frame_h, count) = cape_frame_layout(width, height)?;
    if width % 2 != 0 || frame_h != width / 2 {
        return None;
    }
    let fh = frame_h as usize;
    let frame_bytes = w * fh * 4;
    const OUT_W: usize = 256;
    const OUT_H: usize = 128;
    let mut frames = Vec::with_capacity(count);
    for idx in 0..count {
        let start = idx * frame_bytes;
        let end = start + frame_bytes;
        if end > rgba.len() {
            break;
        }
        let src = &rgba[start..end];
        let mut out = vec![0u8; OUT_W * OUT_H * 4];
        for y in 0..OUT_H {
            let sy = (y * fh) / OUT_H;
            for x in 0..OUT_W {
                let sx = (x * w) / OUT_W;
                let s = (sy * w + sx) * 4;
                let d = (y * OUT_W + x) * 4;
                out[d..d + 4].copy_from_slice(&src[s..s + 4]);
            }
        }
        frames.push(out);
    }
    if frames.is_empty() {
        None
    } else {
        Some((OUT_W as u32, OUT_H as u32, frames))
    }
}

/// A cape in a 64x64 skin slot: the 64x32 picture (or the older 22x17,
/// which has the same layout) in its top half. Vanilla draws a cape of any
/// size; a larger one is scaled down to 64x32 here. For vertical animated
/// cape strips, returns frame 0.
pub fn process_cape(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let (frame_h, _) = cape_frame_layout(width, height)?;
    normalize_cape_frame(width, frame_h, rgba)
}

/// `SkinTextureDownloader.processLegacySkin` on RGBA pixels: 64x32 skins
/// get the 64x64 layout, and the opaque parts lose their alpha. `None` for
/// any other size (the download fails).
pub fn process_legacy_skin(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    if width != 64 || height != 32 && height != 64 {
        return None;
    }
    let legacy = height == 32;
    let mut img = vec![0u8; 64 * 64 * 4];
    let n = rgba.len().min(img.len());
    img[..n].copy_from_slice(&rgba[..n]);
    let at = |x: i32, y: i32| ((y * 64 + x) * 4) as usize;
    if legacy {
        let rects = [
            (4, 16, 16, 32, 4, 4),
            (8, 16, 16, 32, 4, 4),
            (0, 20, 24, 32, 4, 12),
            (4, 20, 16, 32, 4, 12),
            (8, 20, 8, 32, 4, 12),
            (12, 20, 16, 32, 4, 12),
            (44, 16, -8, 32, 4, 4),
            (48, 16, -8, 32, 4, 4),
            (40, 20, 0, 32, 4, 12),
            (44, 20, -8, 32, 4, 12),
            (48, 20, -16, 32, 4, 12),
            (52, 20, -8, 32, 4, 12),
        ];
        for (sx, sy, ox, oy, w, h) in rects {
            for y in 0..h {
                for x in 0..w {
                    let (s, d) = (at(sx + x, sy + y), at(sx + ox + w - 1 - x, sy + oy + y));
                    let p: [u8; 4] = img[s..s + 4].try_into().unwrap();
                    img[d..d + 4].copy_from_slice(&p);
                }
            }
        }
    }
    let no_alpha = |img: &mut Vec<u8>, x0: i32, y0: i32, x1: i32, y1: i32| {
        for x in x0..x1 {
            for y in y0..y1 {
                img[at(x, y) + 3] = 255;
            }
        }
    };
    no_alpha(&mut img, 0, 0, 32, 16);
    if legacy {
        // doNotchTransparencyHack: a fully opaque hat layer is cleared.
        let opaque = (32..64).all(|x| (0..32).all(|y| img[at(x, y) + 3] >= 128));
        if opaque {
            for x in 32..64 {
                for y in 0..32 {
                    img[at(x, y) + 3] = 0;
                }
            }
        }
    }
    no_alpha(&mut img, 0, 16, 64, 32);
    no_alpha(&mut img, 16, 48, 48, 64);
    Some(img)
}
