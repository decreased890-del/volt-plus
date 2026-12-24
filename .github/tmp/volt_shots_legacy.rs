//! Temporary: software-draws the 1.1.4 settings screens to PNG files.
use horizon_client_render::{hud::*, lang, options_ui::*, settings::Settings};
fn paint(batch: &HudBatch, atlas: &HudAtlas, w: usize, h: usize) -> Vec<u8> {
    let mut px = atlas.pixels.clone();
    let (aw, ah) = (atlas.width as usize, atlas.height as usize);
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
    for q in batch.vertices.chunks_exact(6) {
        let edge = |i: usize, f: fn(f32, f32) -> f32| q.iter().map(|v| v.pos[i]).reduce(f).unwrap() * s;
        let (l, t) = (edge(0, f32::min), edge(1, f32::min));
        let (r, m) = (edge(0, f32::max), edge(1, f32::max));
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
    let (root, dir) = (std::path::PathBuf::from(args.next().unwrap()), args.next().unwrap());
    lang::set(lang::Language::load(&[&root], "en_us"));
    let atlas = HudAtlas::build(&root).unwrap();
    let mut s = Settings::default();
    s.startup_api = s.horizon.api;
    for (id, title) in [("zoom", "Zoom"), ("map", "Minimap"), ("fps", "FPS Display")] {
        s.mods.installed.push(horizon_client_render::mod_list::Installed {
            id: id.into(), title: title.into(), description: "Shows a panel on the HUD.".into(),
            problem: None, dev: false, has_settings: id == "zoom", native: None,
        });
    }
    let shots = [
        ("old-volt", Page::Horizon, 2400, 1080, 0.0, false),
        ("old-volt-small", Page::Horizon, 1280, 720, 4.0, true),
        ("old-mods", Page::Mods, 2400, 1080, 0.0, true),
        ("old-video", Page::Video, 2400, 1080, 0.0, true),
        ("old-video-small", Page::Video, 1280, 720, 6.0, false),
        ("old-options", Page::Main, 2400, 1080, 0.0, false),
        ("old-packs", Page::Packs, 2400, 1080, 0.0, false),
        ("old-extras", Page::Extras, 2400, 1080, 0.0, false),
    ];
    for (name, page, w, h, scroll, world) in shots {
        let mut ui = OptionsUi::default();
        ui.open_at(world, page);
        for pass in 0..2 {
            let mut batch = HudBatch::new([w, h]);
            let size = (batch.width, batch.height);
            if pass == 1 && scroll > 0.0 { ui.scroll(&s, size, -scroll * 9.0); }
            ui.draw(&s, &mut batch, &atlas, (size.0 * 0.25, size.1 * 0.45));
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
