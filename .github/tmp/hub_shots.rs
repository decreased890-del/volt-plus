//! Temporary: software-draws the 1.1.4 Volt overlay over its screens to PNG files.
use horizon_client::{hud::*, lang, options_ui::*, settings::Settings, touch_ui::TouchUi};
fn upload(px: &mut [u8], batch: &HudBatch, atlas: &HudAtlas) {
    let aw = atlas.width as usize;
    for p in &batch.patches {
        if p.x == u32::MAX { continue; }
        for r in 0..p.height as usize {
            let at = ((p.y as usize + r) * aw + p.x as usize) * 4;
            let n = p.width as usize * 4;
            px[at..at + n].copy_from_slice(&p.rgba[r * n..(r + 1) * n]);
        }
    }
}
fn paint(px: &[u8], batch: &HudBatch, atlas: &HudAtlas, w: usize, h: usize) -> Vec<u8> {
    let (aw, ah) = (atlas.width as usize, atlas.height as usize);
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
        s.mods.installed.push(horizon_client::mod_list::Installed {
            id: id.into(), title: title.into(), description: "Shows a panel on the HUD.".into(),
            problem: None, dev: false, has_settings: id == "zoom", native: None,
        });
    }
    horizon_client::ui_theme::set_android_dpi(2.75);
    let touch = horizon_client::touch::Settings::default();
    let mut shots: Vec<(String, Page, Option<u8>)> = vec![
        ("hub-on-volt".into(), Page::Horizon, None),
        ("hub-on-video".into(), Page::Video, None),
        ("hub-on-options".into(), Page::Main, None),
    ];
    for tab in 0..10 {
        shots.push((format!("hub-tab{tab}"), Page::Main, Some(tab)));
    }
    let (w, h) = (1600, 720);
    // Glyphs are uploaded once, in the frame that first needs them.
    let mut px = atlas.pixels.clone();
    for (name, page, tab) in shots {
        let mut ui = OptionsUi::default();
        ui.open_at(true, page);
        let mut hub = TouchUi::default();
        if let Some(tab) = tab {
            hub.floating_menu = true;
            hub.hub_tab = tab;
        }
        for pass in 0..30 {
            let mut batch = HudBatch::new([w, h]);
            ui.draw(&s, &mut batch, &atlas, (-1.0, -1.0));
            assert!(hub.overlay_button_visible(&touch, true, false));
            hub.sync_volt_extras(&s.extras.volt);
            hub.draw_floating_menu(&mut batch, &atlas, &touch);
            upload(&mut px, &batch, &atlas);
            if pass == 29 {
                println!("{name}: gui {:?} scale {}", (batch.width, batch.height), batch.scale);
                let rgb = paint(&px, &batch, &atlas, w as usize, h as usize);
                let file = std::fs::File::create(format!("{dir}/{name}.png")).unwrap();
                let mut enc = png::Encoder::new(file, w, h);
                enc.set_color(png::ColorType::Rgb);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header().unwrap().write_image_data(&rgb).unwrap();
            }
        }
    }
}
