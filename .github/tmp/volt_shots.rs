//! Temporary: software-draws the settings screens to PNG files.
use sunrise_assets::resource_source::ResourceSource;
use sunrise_client_render::{gfx::EffectiveOutput, hud::*, lang, options_ui::*, settings::Settings};
fn paint(batch: &HudBatch, atlas: &HudAtlas, w: usize, h: usize) -> Vec<u8> {
    let px = atlas.pixels();
    let (aw, ah) = (atlas.width as usize, atlas.height as usize);
    let mut px = px.into_owned();
    for p in &batch.patches {
        for r in 0..p.height as usize {
            let at = ((p.y as usize + r) * aw + p.x as usize) * 4;
            let n = p.width as usize * 4;
            px[at..at + n].copy_from_slice(&p.rgba[r * n..(r + 1) * n]);
        }
    }
    // The world behind an in-game screen, roughly.
    let mut out: Vec<[f32; 3]> = vec![[0.35, 0.5, 0.35]; w * h];
    let s = batch.scale;
    for (q, (b, clip)) in batch.vertices.chunks_exact(6).zip(batch.quad_scissors()) {
        let c = clip.unwrap_or(b);
        let (l, t) = (b[0].max(c[0]) * s, b[1].max(c[1]) * s);
        let (r, m) = (b[2].min(c[2]) * s, b[3].min(c[3]) * s);
        let (l, t) = ((l - 0.5).ceil().max(0.0) as usize, (t - 0.5).ceil().max(0.0) as usize);
        let (r, m) = (((r - 0.5).ceil().max(0.0) as usize).min(w), ((m - 0.5).ceil().max(0.0) as usize).min(h));
        for tri in q.chunks_exact(3) {
            let [p0, p1, p2] = [tri[0].pos, tri[1].pos, tri[2].pos];
            let den = (p1[1] - p2[1]) * (p0[0] - p2[0]) + (p2[0] - p1[0]) * (p0[1] - p2[1]);
            if den.abs() < 1e-6 { continue; }
            for y in t..m {
                for x in l..r {
                    let (gx, gy) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
                    let a = ((p1[1] - p2[1]) * (gx - p2[0]) + (p2[0] - p1[0]) * (gy - p2[1])) / den;
                    let b = ((p2[1] - p0[1]) * (gx - p2[0]) + (p0[0] - p2[0]) * (gy - p2[1])) / den;
                    let k = [a, b, 1.0 - a - b];
                    // The shared diagonal goes to the first triangle.
                    let second = std::ptr::eq(tri.as_ptr(), q[3..].as_ptr());
                    if k.iter().any(|v| *v < 0.0) || (second && k.iter().any(|v| *v <= 0.0)) { continue; }
                    let mix = |f: &dyn Fn(&HudVertex) -> f32| (0..3).map(|i| k[i] * f(&tri[i])).sum::<f32>();
                    let (u, v) = (mix(&|v| v.uv[0]), mix(&|v| v.uv[1]));
                    if u >= 2.0 { continue; }
                    let (tx, ty) = (((u * aw as f32) as usize).min(aw - 1), ((v * ah as f32) as usize).min(ah - 1));
                    let tex = &px[(ty * aw + tx) * 4..][..4];
                    let col = |i: u32| mix(&|v: &HudVertex| ((v.color >> (8 * i)) & 255) as f32 / 255.0) * f32::from(tex[i as usize]) / 255.0;
                    let alpha = col(3);
                    let dst = &mut out[y * w + x];
                    for i in 0..3 { dst[i] = dst[i] * (1.0 - alpha) + col(i as u32) * alpha; }
                }
            }
        }
    }
    out.iter().flatten().map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8).collect()
}
fn main() {
    let mut args = std::env::args().skip(1);
    let (root, dir) = (args.next().unwrap(), args.next().unwrap());
    let source = ResourceSource::directory(root.into());
    lang::set(lang::Language::load_default(&source));
    let atlas = HudAtlas::build(&source).unwrap();
    let mut s = Settings::default();
    s.sunrise.api = s.startup_api;
    let shots = [
        ("volt-general", Page::Sunrise, 2400, 1080, 0.0, false),
        ("volt-game", Page::Extras, 2400, 1080, 0.0, true),
        ("volt-hdr", Page::GraphicsHdr, 2400, 1080, 0.0, false),
        ("volt-advanced", Page::GraphicsAdvanced, 1600, 720, 4.0, true),
        ("video", Page::Video, 2400, 1080, 0.0, true),
        ("video-small", Page::Video, 1280, 720, 0.0, false),
        ("options", Page::Main, 2400, 1080, 0.0, true),
        ("controls", Page::Controls, 2400, 1080, 0.0, false),
    ];
    for (name, page, w, h, scroll, world) in shots {
        let mut ui = OptionsUi::default();
        ui.open_at(world, page);
        for pass in 0..2 {
            let mut batch = HudBatch::scratch([w, h]);
            let size = (batch.width, batch.height);
            if pass == 1 && scroll > 0.0 {
                let at = (size.0 / 2.0, size.1 * 0.6);
                ui.wheel(&mut s, size, at, [w as i32, h as i32], -scroll);
            }
            let at = (size.0 * 0.25, size.1 * 0.45);
            ui.draw_background(&s, EffectiveOutput::NONE, &mut batch, &atlas);
            ui.draw_contents(&s, &mut batch, &atlas, at);
            sunrise_client_render::widgets::end_frame(1);
            if pass == 1 {
                println!("{name}: gui {size:?} scale {}", batch.scale);
                let rgb = paint(&batch, &atlas, w as usize, h as usize);
                let file = std::fs::File::create(format!("{dir}/{name}.png")).unwrap();
                let mut enc = png::Encoder::new(file, w, h);
                enc.set_color(png::ColorType::Rgb);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header().unwrap().write_image_data(&rgb).unwrap();
            }
        }
    }
}
