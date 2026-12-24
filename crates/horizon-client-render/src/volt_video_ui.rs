//! Video Settings (`Page::Video`) on the settings shell (`settings_shell`): one wide panel of
//! ruled rows under a segmented bar of tabs, with vanilla's graphics presets a press away. 1.2.4's
//! screen has the same layout.
use crate::{
    graphics_style::{self as style, Cost},
    graphics_ui::{self, H, Item},
    hud::{HudAtlas, HudBatch},
    lang,
    options_ui::{Opt, apply_preset},
    settings::Settings,
    settings_shell::{Control, Entry, Focus, Frame, Key, List, Look, Part, Press},
    ui,
};

/// The presets, in order, as `options.txt` names them; the last applies nothing.
const PRESETS: [&str; 4] = ["fast", "fancy", "fabulous", "custom"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoltTab {
    #[default]
    Display,
    Graphics,
    World,
    Effects,
    Performance,
}

impl VoltTab {
    pub const ALL: [Self; 5] = [
        Self::Display,
        Self::Graphics,
        Self::World,
        Self::Effects,
        Self::Performance,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Display => "Display",
            Self::Graphics => "Graphics",
            Self::World => "World",
            Self::Effects => "Effects",
            Self::Performance => "Performance",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct VideoEntry {
    pub item: Item,
    pub cost: Cost,
    pub text: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum VideoRow {
    Header(&'static str),
    Entry(VideoEntry),
}

fn opt(o: Opt, cost: Cost, text: &'static str) -> VideoRow {
    VideoRow::Entry(VideoEntry {
        item: Item::Vanilla(o),
        cost,
        text,
    })
}

fn hopt(h: H, cost: Cost, text: &'static str) -> VideoRow {
    VideoRow::Entry(VideoEntry {
        item: Item::Horizon(h),
        cost,
        text,
    })
}

/// The settings on a tab, group by group: together the tabs hold each once.
pub(crate) fn tab_rows(tab: VoltTab) -> Vec<VideoRow> {
    use Cost::*;
    let far_desc = if crate::graphics::reduced_far_detail_suggested() {
        "Reduced draws far terrain coarser: faster on this integrated GPU."
    } else {
        "Reduced draws far terrain coarser, for GPUs it slows down."
    };
    let mut rows = match tab {
        VoltTab::Display => vec![
            VideoRow::Header("Screen"),
            opt(Opt::GuiScale, None, "Size of menus, inventory and the hotbar."),
            opt(Opt::Fov, Low, "Field of view. Wider shows more terrain at once."),
            opt(Opt::Gamma, None, "Adjusts overall display brightness and gamma curve."),
            opt(Opt::Fullscreen, None, "Switches between windowed and fullscreen display."),
            opt(
                Opt::ExclusiveFullscreen,
                None,
                "Uses exclusive display mode when entering fullscreen.",
            ),
            opt(Opt::ExclusiveMode, None, "Resolution and refresh rate for exclusive fullscreen."),
            hopt(
                H::GraphicsApi,
                None,
                "Vulkan, then DirectX 12 (Windows) or OpenGL (Linux) where it fails. Next start.",
            ),
            VideoRow::Header("Frame Rate"),
            opt(Opt::MaxFps, None, "Upper limit on frames per second. Lower saves power."),
            opt(Opt::Vsync, None, "Matches frames to your monitor refresh to stop tearing."),
            opt(
                Opt::InactivityFps,
                Saves,
                "Lowers frame rate while AFK or minimized to save power.",
            ),
            hopt(H::PresentMode, None, "How frames queue to the display. Auto follows VSync."),
            hopt(
                H::Pacing,
                None,
                "Efficient saves power between frames; Precise lowers input lag.",
            ),
            VideoRow::Header("High Dynamic Range"),
            hopt(H::Hdr, None, "10-bit wide colour and bright highlights on HDR displays."),
            hopt(H::HdrCalibrate, None, "Guided brightness setup for your display."),
            hopt(H::HdrBlackLevel, None, "Raises near-black tones so dark caves stay visible."),
            hopt(H::HdrPeak, None, "Brightest peak highlights in nits. Auto follows your display."),
            hopt(H::HdrPaperWhite, None, "Standard white world brightness in nits."),
            hopt(
                H::HdrUiBrightness,
                None,
                "Scales menus and HUD brightness relative to the world.",
            ),
            hopt(H::HdrKey, None, "Key shortcut to toggle HDR on or off in-game."),
        ],
        VoltTab::Graphics => vec![
            VideoRow::Header("Quality"),
            hopt(
                H::Preset,
                None,
                "Performance, Balanced, Quality or Ultra: tunes distances, clouds and effects together.",
            ),
            hopt(
                H::ResolutionScale,
                High,
                "Internal render resolution scale. Lower gives more FPS; higher sharpens edges.",
            ),
            hopt(
                H::Upscaling,
                Saves,
                "Renders lower than screen resolution and reconstructs sharp detail via TAA.",
            ),
            hopt(H::Antialiasing, Medium, "Smooths jagged edges with FXAA or temporal TAA."),
            opt(Opt::SmoothLighting, Low, "Softens light across block faces."),
            opt(Opt::EntityShadows, Low, "Draws soft circular shadows under mobs and players."),
            opt(
                Opt::ImprovedTransparency,
                Medium,
                "Blends translucent water, ice and stained glass accurately.",
            ),
            opt(
                Opt::CutoutLeaves,
                Medium,
                "Renders tree leaves with alpha cutouts instead of opaque blocks.",
            ),
            VideoRow::Header("Textures"),
            opt(
                Opt::TextureFiltering,
                Low,
                "Selects nearest, bilinear, or anisotropic texture sampling.",
            ),
            opt(
                Opt::MaxAnisotropy,
                Low,
                "Sharpens textures viewed at shallow angles when anisotropic filtering is on.",
            ),
            opt(Opt::Mipmaps, Low, "Reduces texture shimmer on distant blocks."),
            hopt(
                H::DitherCutoutMips,
                None,
                "Fills mipmap holes in distant leaves and grass so they stay full.",
            ),
            hopt(
                H::AnimatedTextures,
                Low,
                "Updates animated water, lava, fire and portal textures.",
            ),
        ],
        VoltTab::World => vec![
            VideoRow::Header("Distance"),
            opt(
                Opt::RenderDistance,
                High,
                "Full-detail terrain range. LOD Distance can extend local worlds farther.",
            ),
            opt(Opt::SimulationDistance, Medium, "How far mobs, crops and redstone tick."),
            hopt(
                H::LodDistance,
                Medium,
                "Coarse distant terrain in local worlds. Integrated GPUs stop at 128 chunks.",
            ),
            hopt(H::FarDetail, Medium, far_desc),
            opt(Opt::EntityDistance, Medium, "How far away mobs and entities remain visible."),
            VideoRow::Header("Sky & Weather"),
            opt(Opt::Clouds, Low, "Renders sky clouds in Fancy 3D, Fast 2D, or Off."),
            opt(Opt::CloudRange, Low, "How far clouds extend across the sky."),
            hopt(H::Sky, Low, "Sun, moon, stars and the sky gradient."),
            hopt(H::Fog, None, "Distance and underwater fog."),
            hopt(H::Weather, Low, "Rain, snow and lightning."),
            opt(
                Opt::WeatherRadius,
                Low,
                "Distance around the camera where rain and snow are drawn.",
            ),
            VideoRow::Header("Terrain"),
            opt(Opt::BiomeBlend, Low, "Smooths grass and water colour across biome edges."),
            opt(Opt::ChunkFade, None, "Smoothly fades newly loaded terrain chunks into view."),
        ],
        VoltTab::Effects => vec![
            VideoRow::Header("Effects"),
            opt(Opt::Particles, Low, "Controls how many particle effects are drawn."),
            opt(Opt::MenuBlur, Low, "Blurs the world behind open menus and overlays."),
            opt(Opt::Vignette, None, "Subtly darkens screen corners in dim areas."),
            VideoRow::Header("Camera & HUD"),
            opt(Opt::ViewBobbing, None, "Subtle camera sway while walking."),
            opt(
                Opt::AttackIndicator,
                None,
                "Shows attack cooldown charge on the crosshair or hotbar.",
            ),
            opt(Opt::Autosave, None, "Shows the autosave indicator when the world saves."),
        ],
        VoltTab::Performance => vec![
            VideoRow::Header("Culling & Power"),
            hopt(H::CaveCulling, Saves, "Skips underground chunks hidden behind solid terrain."),
            hopt(H::EntityCulling, Saves, "Skips mobs hidden behind solid terrain."),
            hopt(
                H::ShadowCache,
                Saves,
                "Reuses the pack shadow map when sun, view and world match. Off by default.",
            ),
            hopt(
                H::BatteryMode,
                Saves,
                "Caps frame rate and halves background work to save battery.",
            ),
            VideoRow::Header("Chunks"),
            opt(
                Opt::ChunkBuilder,
                Low,
                "Controls how aggressively nearby chunk updates block frame rendering.",
            ),
            hopt(
                H::ChunkUpdates,
                Medium,
                "Limits chunk meshes rebuilt per frame. Lower reduces hitches while moving.",
            ),
            hopt(
                H::UploadBudget,
                Low,
                "Mesh data sent to the GPU per frame. Lower is smoother while loading.",
            ),
            hopt(H::Workers, None, "Threads that generate, light and mesh chunks. Next start."),
            VideoRow::Header("Tools"),
            hopt(H::Overlay, None, "Frame rate and frame times over the game, with a graph."),
            hopt(
                H::ScreenshotQuality,
                Medium,
                "Multiplier for F2 screenshots (2x, 4x, or 8x resolution).",
            ),
        ],
    };
    if cfg!(any(target_os = "macos", target_os = "android")) {
        rows.retain(
            |r| !matches!(r, VideoRow::Entry(e) if e.item == Item::Horizon(H::GraphicsApi)),
        );
    }
    rows.retain(|r| match r {
        VideoRow::Header(_) => true,
        VideoRow::Entry(e) => e.item.available(),
    });
    // Drop empty headers if every setting underneath was filtered out.
    let mut has_entry = false;
    rows.reverse();
    rows.retain(|r| match r {
        VideoRow::Entry(_) => {
            has_entry = true;
            true
        }
        VideoRow::Header(_) => std::mem::take(&mut has_entry),
    });
    rows.reverse();
    rows
}

fn item_blocked(item: Item, s: &Settings) -> Option<&'static str> {
    if let Some(why) = item.blocked(s) {
        return Some(why);
    }
    match item {
        Item::Vanilla(Opt::MaxAnisotropy) if s.file.int("textureFiltering") != 2 => {
            Some("Requires Texture Filtering set to Anisotropic.")
        }
        Item::Vanilla(Opt::ExclusiveMode) if s.video_modes.is_empty() => {
            Some("No exclusive monitor modes reported.")
        }
        _ => None,
    }
}

fn split_caption_and_value(item: Item, s: &Settings, binding_hdr: bool) -> (String, String) {
    if item == Item::Horizon(H::HdrKey) && binding_hdr {
        let key_name = crate::keybinds::display_name(&s.horizon.hdr_key).plain();
        return (lang::get("Shortcut"), format!("> {key_name} <"));
    }
    let full = item.label(s).plain();
    if let Some((cap, val)) = full.split_once(": ") {
        let mut val = val.to_owned();
        if let Some(prefix) = val.strip_suffix(" chunks") {
            val = format!("{prefix} Chunks");
        }
        return (cap.to_owned(), val);
    }
    if item == Item::Horizon(H::HdrCalibrate) {
        return (lang::get("Calibration"), full);
    }
    if let Item::Vanilla(opt) = item {
        return (lang::get(opt.caption()), full);
    }
    (full, String::new())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoltAction {
    ButtonClick,
    Changed,
    SliderDrag,
    BindKey(&'static str),
    Calibrate,
    Done,
}

pub type VoltVideoUi = List<VoltTab, Item>;
pub type VoltFocus = Focus<VoltTab, Item>;

/// The setting as the list shows it.
fn entry(e: VideoEntry, s: &Settings, binding_hdr: bool) -> Entry<Item> {
    let (name, value) = split_caption_and_value(e.item, s, binding_hdr);
    let blocked = item_blocked(e.item, s);
    let control = match e.item {
        Item::Horizon(H::HdrCalibrate) => Control::Press,
        Item::Horizon(H::HdrKey) => Control::Key(binding_hdr),
        item => match (item.switch(s), item.slider(s)) {
            (Some(on), _) => Control::Switch(on),
            (_, Some(position)) => Control::Slider(position),
            _ => Control::Choice,
        },
    };
    let about = blocked.unwrap_or_else(|| graphics_ui::description(e.item, s, e.text));
    Entry {
        key: e.item,
        name,
        value: if control == Control::Press { String::new() } else { value },
        about: lang::get(about),
        control,
        live: blocked.is_none(),
        cost: Some(e.cost),
        extra: None,
    }
}

/// The screen on `tab`, or what every tab has for a search.
fn frame(tab: VoltTab, s: &Settings, query: &str, binding_hdr: bool) -> Frame<VoltTab, Item> {
    let query = query.trim().to_lowercase();
    let mut groups: Vec<(String, Vec<Entry<Item>>)> = Vec::new();
    for tab in VoltTab::ALL.into_iter().filter(|t| *t == tab || !query.is_empty()) {
        for row in tab_rows(tab) {
            match row {
                VideoRow::Header(name) => groups.push((lang::get(name), Vec::new())),
                VideoRow::Entry(e) => {
                    let entry = entry(e, s, binding_hdr);
                    let Some((group, rows)) = groups.last_mut() else {
                        continue;
                    };
                    let has = |text: &str| text.to_lowercase().contains(&query);
                    if has(&entry.name) || has(&entry.value) || has(group) || has(&entry.about) {
                        rows.push(entry);
                    }
                }
            }
        }
    }
    groups.retain(|(_, rows)| !rows.is_empty());
    let preset = PRESETS.iter().position(|p| *p == s.graphics_preset);
    let chips = PRESETS.iter().enumerate();
    let chips = chips.map(|(i, preset_name)| {
        let name = lang::get(&format!("options.graphics.{preset_name}"));
        (name, Some(i) == preset)
    });
    Frame {
        look: Look::Panel,
        sky: style::VIDEO_SKY,
        title: lang::get("options.videoTitle"),
        tabs: VoltTab::ALL.map(|t| (t, lang::get(t.label()), None)).into(),
        chips: chips.collect(),
        button: None,
        groups,
        empty: lang::get("No settings match."),
    }
}

impl List<VoltTab, Item> {
    pub fn draw(
        &mut self,
        s: &Settings,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
        search: &mut ui::EditBox,
        binding_key: Option<&'static str>,
    ) {
        let frame = frame(self.tab, s, &search.value, binding_key == Some("hdr_toggle"));
        self.draw_frame(&frame, batch, atlas, cursor, search);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn click(
        &mut self,
        s: &mut Settings,
        atlas: &HudAtlas,
        pos: (f32, f32),
        size: (f32, f32),
        framebuffer: [i32; 2],
        drag: bool,
        right: bool,
        search: &mut ui::EditBox,
    ) -> Vec<VoltAction> {
        let frame = frame(self.tab, s, &search.value, false);
        if drag {
            let Some((item, position)) = List::drag(self, &frame, pos, size) else {
                return Vec::new();
            };
            item.set_slider(s, position);
            return vec![VoltAction::SliderDrag];
        }
        let press = self.press(&frame, atlas, pos, size, right, search);
        act(press, s, framebuffer)
    }

    pub fn wheel(
        &mut self,
        s: &mut Settings,
        cursor: (f32, f32),
        size: (f32, f32),
        framebuffer: [i32; 2],
        amount: f32,
        query: &str,
    ) -> Vec<VoltAction> {
        let frame = frame(self.tab, s, query, false);
        match self.wheel_target(&frame, cursor, size) {
            Some(item) if amount != 0.0 => {
                let slides = item.slider(s).is_some();
                // Up is forward on a slider and back through a cycle button's values.
                step(item, s, (amount > 0.0) == slides, framebuffer)
            }
            _ => {
                self.wheel_list(&frame, size, amount);
                Vec::new()
            }
        }
    }

    pub fn scroll(&mut self, s: &Settings, size: (f32, f32), query: &str, amount: f32) {
        self.wheel_list(&frame(self.tab, s, query, false), size, amount);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn key_modifiers(
        &mut self,
        s: &mut Settings,
        key: winit::keyboard::KeyCode,
        text: Option<&str>,
        shift: bool,
        size: (f32, f32),
        framebuffer: [i32; 2],
        search: &mut ui::EditBox,
    ) -> (Vec<VoltAction>, bool) {
        let frame = frame(self.tab, s, &search.value, false);
        match self.key_press(&frame, key, text, shift, size, search) {
            Key::Pass => (Vec::new(), false),
            Key::Taken => (Vec::new(), true),
            Key::Press(Press::Done) if key == winit::keyboard::KeyCode::Escape => {
                (vec![VoltAction::Done], true)
            }
            Key::Press(press) => (act(press, s, framebuffer), true),
            Key::Step(item, forward) => (step(item, s, forward, framebuffer), true),
        }
    }
}

/// Moves `item` one step on or back.
fn step(item: Item, s: &mut Settings, forward: bool, framebuffer: [i32; 2]) -> Vec<VoltAction> {
    match item {
        Item::Horizon(H::HdrCalibrate | H::HdrKey) => Vec::new(),
        item if item.slider(s).is_some() => {
            item.step_slider(s, forward, style::CONTROL_W - 2.0 * style::HANDLE);
            vec![VoltAction::SliderDrag, VoltAction::Changed]
        }
        item => {
            item.cycle(s, !forward, framebuffer);
            vec![VoltAction::ButtonClick, VoltAction::Changed]
        }
    }
}

/// What a press does to the settings.
fn act(press: Press<VoltTab, Item>, s: &mut Settings, framebuffer: [i32; 2]) -> Vec<VoltAction> {
    let (item, part) = match press {
        Press::Nothing => return Vec::new(),
        Press::Search | Press::Tab(_) | Press::Button => return vec![VoltAction::ButtonClick],
        Press::Done => return vec![VoltAction::ButtonClick, VoltAction::Done],
        Press::Chip(i) => {
            s.graphics_preset = PRESETS[i].to_owned();
            apply_preset(s);
            if i + 1 < PRESETS.len() {
                // Volt's own preset no longer describes the settings either.
                s.horizon.preset = crate::graphics::Preset::Custom;
            }
            return vec![VoltAction::ButtonClick, VoltAction::Changed];
        }
        Press::Item(item, part) => (item, part),
    };
    match (item, part) {
        (item, Part::Slide(position)) => {
            item.set_slider(s, position);
            vec![VoltAction::SliderDrag]
        }
        (Item::Horizon(H::HdrCalibrate), _) => {
            if matches!(graphics_ui::setup(s), graphics_ui::Setup::Changed) {
                s.horizon.hdr_peak = 0;
                s.horizon.hdr_paper_white = 0;
                vec![VoltAction::ButtonClick, VoltAction::Changed]
            } else {
                vec![VoltAction::ButtonClick, VoltAction::Calibrate]
            }
        }
        (Item::Horizon(H::HdrKey), _) => {
            vec![VoltAction::ButtonClick, VoltAction::BindKey("hdr_toggle")]
        }
        (item, part) => step(item, s, part != Part::Back, framebuffer),
    }
}

#[cfg(test)]
impl List<VoltTab, Item> {
    /// Where the setting's row is, and the part of it that sets its value.
    pub(crate) fn test_row_rect(
        &mut self,
        s: &Settings,
        size: (f32, f32),
        query: &str,
        item: Item,
    ) -> Option<([f32; 4], [f32; 4])> {
        self.cell(&frame(self.tab, s, query, false), size, item)
    }
    /// Where the `i`th preset is.
    pub(crate) fn test_chip(&self, s: &Settings, size: (f32, f32), i: usize) -> [f32; 4] {
        let cols = frame(self.tab, s, "", false).columns(size);
        cols.chip(i, PRESETS.len()).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::Preset;

    fn atlas() -> HudAtlas {
        HudAtlas::build(std::path::Path::new("/nonexistent/horizon-test-assets")).unwrap()
    }
    fn search() -> ui::EditBox {
        ui::EditBox::new(0.0, 0.0, 100.0, 16.0)
    }

    #[test]
    fn each_setting_is_on_one_tab() {
        let mut seen = Vec::new();
        for row in VoltTab::ALL.into_iter().flat_map(tab_rows) {
            if let VideoRow::Entry(e) = row {
                assert!(!seen.contains(&e.item), "{:?} is listed twice", e.item);
                seen.push(e.item);
            }
        }
    }

    #[test]
    fn draws_every_tab_at_every_size_with_its_targets() {
        let atlas = atlas();
        let s = Settings::default();
        let mut ui = VoltVideoUi::default();
        for size in [(320.0, 180.0), (320.0, 240.0), (427.0, 240.0), (640.0, 360.0)] {
            for tab in VoltTab::ALL {
                ui.select_tab(tab);
                let mut batch = HudBatch::new([size.0 as u32, size.1 as u32]);
                let cursor = (size.0 * 0.6, size.1 * 0.6);
                ui.draw(&s, &mut batch, &atlas, cursor, &mut search(), None);
                assert!(!batch.vertices.is_empty(), "{tab:?} at {size:?}");
            }
        }
        crate::widgets::publish_frame();
        let targets = crate::widgets::last_targets();
        assert!(targets.iter().any(|t| t.kind == crate::widgets::Kind::Field));
        assert!(targets.iter().any(|t| matches!(t.kind, crate::widgets::Kind::Tab(true))));
    }

    #[test]
    fn a_tab_ends_the_search_and_done_closes() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = VoltVideoUi::default();
        let mut search = search();
        let size = (480.0, 270.0);
        let cols = frame(ui.tab, &s, "", false).columns(size);
        let mut press = |ui: &mut VoltVideoUi, search: &mut ui::EditBox, at: [f32; 4]| {
            let at = (at[0] + 4.0, at[1] + 4.0);
            ui.click(&mut s, &atlas, at, size, [960, 540], false, false, search)
        };
        let click = vec![VoltAction::ButtonClick];
        assert_eq!(press(&mut ui, &mut search, cols.search()), click);
        assert!(search.focused);
        search.insert_text("render");
        assert_eq!(press(&mut ui, &mut search, cols.page(1)), click);
        assert_eq!(ui.tab, VoltTab::Graphics);
        assert!(search.value.is_empty());
        let done = vec![VoltAction::ButtonClick, VoltAction::Done];
        assert_eq!(press(&mut ui, &mut search, cols.done()), done);
    }

    #[test]
    fn a_value_steps_both_ways_and_a_slider_follows_the_finger() {
        use winit::keyboard::KeyCode as K;
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = VoltVideoUi::default();
        let mut search = search();
        let size = (480.0, 480.0);
        let fb = [960, 960];
        ui.select_tab(VoltTab::Graphics);
        let preset = Item::Horizon(H::Preset);
        let (_, [x, y, w, _]) = ui.test_row_rect(&s, size, "", preset).unwrap();
        ui.click(&mut s, &atlas, (x + w - 4.0, y + 8.0), size, fb, false, false, &mut search);
        let on = s.horizon.preset;
        assert_ne!(on, Preset::Custom);
        ui.click(&mut s, &atlas, (x + w - 4.0, y + 8.0), size, fb, false, false, &mut search);
        assert_ne!(s.horizon.preset, on);
        ui.click(&mut s, &atlas, (x + 4.0, y + 8.0), size, fb, false, false, &mut search);
        assert_eq!(s.horizon.preset, on);

        ui.select_tab(VoltTab::World);
        let distance = Item::Vanilla(Opt::RenderDistance);
        let (_, [x, y, w, _]) = ui.test_row_rect(&s, size, "", distance).unwrap();
        let a = ui.click(&mut s, &atlas, (x + w, y + 8.0), size, fb, false, false, &mut search);
        assert_eq!(a, vec![VoltAction::SliderDrag]);
        assert_eq!(distance.slider(&s), Some(1.0));
        assert_eq!(s.horizon.preset, Preset::Custom);
        ui.click(&mut s, &atlas, (x, y + 90.0), size, fb, true, false, &mut search);
        assert_eq!(distance.slider(&s), Some(0.0));
        assert!(ui.release());

        ui.select_tab(VoltTab::Display);
        ui.focus = Some(VoltFocus::Item(Item::Vanilla(Opt::Fov)));
        let fov = s.fov;
        let (acts, _) = ui.key_modifiers(&mut s, K::ArrowRight, None, false, size, fb, &mut search);
        assert_eq!(acts, vec![VoltAction::SliderDrag, VoltAction::Changed]);
        assert!(s.fov > fov);
        let (acts, _) = ui.key_modifiers(&mut s, K::Escape, None, false, size, fb, &mut search);
        assert_eq!(acts, vec![VoltAction::Done]);
    }

    #[test]
    fn the_wheel_scrolls_to_the_lists_ends() {
        let s = Settings::default();
        let mut ui = VoltVideoUi::default();
        ui.select_tab(VoltTab::Graphics);
        let size = (480.0, 240.0);
        let frame = frame(ui.tab, &s, "", false);
        let cols = frame.columns(size);
        let (_, content) = frame.placed(&cols, 0.0);
        ui.scroll(&s, size, "", -1000.0);
        assert_eq!(ui.scroll.amount, content - (cols.bottom - cols.top));
        ui.scroll(&s, size, "", 1000.0);
        assert_eq!(ui.scroll.amount, 0.0);
    }
}
