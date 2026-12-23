//! Volt Settings (`Page::Horizon`) and the Mods list (`Page::Mods`) on the settings shell
//! (`settings_shell`): two columns of cards on the sky under a row of tabs with icons. 1.2.3's
//! Volt Settings has the same layout.
use crate::{
    extras::Item as ExtraItem,
    graphics_style::{self as style, Cost},
    hud::{HudAtlas, HudBatch},
    lang,
    options_ui::Page,
    settings::Settings,
    settings_shell::{Control, Entry, Focus, Frame, Key, List, Look, Part, Press},
    ui,
};

// ---------------------------------------------------------------------------
// Mods (Page::Mods)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModsTab {
    #[default]
    All,
    Enabled,
    Disabled,
    Configurable,
}

impl ModsTab {
    pub const ALL: [Self; 4] = [
        Self::All,
        Self::Enabled,
        Self::Disabled,
        Self::Configurable,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All Mods",
            Self::Enabled => "Enabled",
            Self::Disabled => "Disabled",
            Self::Configurable => "Configurable",
        }
    }
    fn icon(self) -> &'static [u8; 8] {
        match self {
            // Four tiles, a tick, a cross and sliders.
            Self::All => &[0xee, 0xee, 0xee, 0x00, 0xee, 0xee, 0xee, 0x00],
            Self::Enabled => &[0x01, 0x03, 0x06, 0x8c, 0xd8, 0x70, 0x20, 0x00],
            Self::Disabled => &[0xc3, 0x66, 0x3c, 0x18, 0x18, 0x3c, 0x66, 0xc3],
            Self::Configurable => &[0x40, 0xff, 0x40, 0x04, 0xff, 0x04, 0x20, 0xff],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoltModsAction {
    ButtonClick,
    Changed,
    Toggle(usize),
    Settings(usize),
    OpenFolder,
    Done,
}

pub type VoltModsUi = List<ModsTab, usize>;
pub type ModsFocus = Focus<ModsTab, usize>;

fn mod_has_settings(s: &Settings, i: usize) -> bool {
    let installed = &s.mods.installed[i];
    installed.has_settings
        || installed
            .native
            .as_ref()
            .is_some_and(|p| !p.keys.is_empty() || !p.buttons.is_empty())
}

/// A mod's card: its switch, or why it can't be switched, and the way to its own settings.
fn mod_entry(s: &Settings, i: usize) -> Entry<usize> {
    let installed = &s.mods.installed[i];
    let live = !installed.dev && !installed.id.is_empty();
    let state = match &installed.problem {
        Some(why) if why == crate::mod_list::NOT_BUILT => "Unbuilt",
        Some(_) => "Stopped",
        None if installed.dev => "Dev",
        None => "",
    };
    let problem = installed.problem.clone().filter(|p| !p.is_empty());
    let about = problem.unwrap_or_else(|| match installed.description.as_str() {
        "" => "Installed Volt+ client modification.".to_owned(),
        text => text.to_owned(),
    });
    let extra = mod_has_settings(s, i).then(|| lang::get("horizon.mods.settings"));
    let name = match state {
        "" => installed.title.clone(),
        state => format!("{} [{state}]", installed.title),
    };
    Entry {
        key: i,
        name,
        value: String::new(),
        about,
        control: Control::Switch(s.mods.is_on(i)),
        live,
        cost: None,
        extra,
    }
}

fn mods_frame(tab: ModsTab, s: &Settings, query: &str) -> Frame<ModsTab, usize> {
    let query = query.trim().to_lowercase();
    let shown = |i: &usize| {
        if !query.is_empty() {
            let m = &s.mods.installed[*i];
            let text = format!("{} {} {}", m.title, m.id, m.description);
            return text.to_lowercase().contains(&query);
        }
        match tab {
            ModsTab::All => true,
            ModsTab::Enabled => s.mods.is_on(*i),
            ModsTab::Disabled => !s.mods.is_on(*i),
            ModsTab::Configurable => mod_has_settings(s, *i),
        }
    };
    let rows = (0..s.mods.installed.len()).filter(shown);
    let empty = match s.mods.installed.is_empty() {
        true => lang::get("horizon.mods.empty"),
        false => lang::get("No mods match this filter."),
    };
    Frame {
        look: Look::Cards,
        sky: style::VOLT_SKY,
        title: lang::get("horizon.pages.mods"),
        tabs: ModsTab::ALL.map(|t| (t, lang::get(t.label()), Some(t.icon()))).into(),
        chips: Vec::new(),
        button: Some(lang::get("horizon.mods.open_folder")),
        groups: vec![(String::new(), rows.map(|i| mod_entry(s, i)).collect())],
        empty,
    }
}

fn mods_act(press: Press<ModsTab, usize>, s: &mut Settings) -> Vec<VoltModsAction> {
    use VoltModsAction::*;
    match press {
        Press::Nothing | Press::Search | Press::Chip(_) => Vec::new(),
        Press::Tab(_) => vec![ButtonClick],
        Press::Button => vec![ButtonClick, OpenFolder],
        Press::Done => vec![ButtonClick, Done],
        Press::Item(i, Part::Extra) => vec![ButtonClick, Settings(i)],
        Press::Item(i, _) => {
            s.mods.toggle(i);
            vec![ButtonClick, Toggle(i), Changed]
        }
    }
}

impl List<ModsTab, usize> {
    pub fn draw(
        &mut self,
        s: &Settings,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
        search: &mut ui::EditBox,
    ) {
        let frame = mods_frame(self.tab, s, &search.value);
        self.draw_frame(&frame, batch, atlas, cursor, search);
    }

    pub fn click(
        &mut self,
        s: &mut Settings,
        atlas: &HudAtlas,
        pos: (f32, f32),
        size: (f32, f32),
        drag: bool,
        search: &mut ui::EditBox,
    ) -> Vec<VoltModsAction> {
        let frame = mods_frame(self.tab, s, &search.value);
        if drag {
            self.drag(&frame, pos, size);
            return Vec::new();
        }
        mods_act(self.press(&frame, atlas, pos, size, false, search), s)
    }

    pub fn scroll(&mut self, s: &Settings, size: (f32, f32), query: &str, amount: f32) {
        self.wheel_list(&mods_frame(self.tab, s, query), size, amount);
    }

    pub fn key_modifiers(
        &mut self,
        s: &mut Settings,
        key: winit::keyboard::KeyCode,
        text: Option<&str>,
        shift: bool,
        size: (f32, f32),
        search: &mut ui::EditBox,
    ) -> (Vec<VoltModsAction>, bool) {
        let frame = mods_frame(self.tab, s, &search.value);
        match self.key_press(&frame, key, text, shift, size, search) {
            Key::Pass => (Vec::new(), false),
            Key::Taken => (Vec::new(), true),
            Key::Press(Press::Done) if key == winit::keyboard::KeyCode::Escape => {
                (vec![VoltModsAction::Done], true)
            }
            Key::Press(press) => (mods_act(press, s), true),
            // Left and right switch a mod, as a press does.
            Key::Step(i, _) => (mods_act(Press::Item(i, Part::Row), s), true),
        }
    }
}

// ---------------------------------------------------------------------------
// Volt Settings (Page::Horizon)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HorizonTab {
    #[default]
    General,
    Visuals,
    Gameplay,
    System,
}

impl HorizonTab {
    pub const ALL: [Self; 4] = [Self::General, Self::Visuals, Self::Gameplay, Self::System];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Visuals => "Visuals",
            Self::Gameplay => "Gameplay",
            Self::System => "System",
        }
    }
    fn icon(self) -> &'static [u8; 8] {
        match self {
            // A gear, a star, a controller and a monitor.
            Self::General => &[0x18, 0x7e, 0x66, 0xc3, 0xc3, 0x66, 0x7e, 0x18],
            Self::Visuals => &[0x18, 0x18, 0x7e, 0xff, 0x7e, 0x3c, 0x66, 0x42],
            Self::Gameplay => &[0x00, 0x7e, 0xff, 0xbd, 0xff, 0xe7, 0xc3, 0x00],
            Self::System => &[0xff, 0x81, 0x81, 0x81, 0xff, 0x18, 0x18, 0x7e],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HorizonItem {
    OpenPage(Page),
    Extra(ExtraItem),
}

#[derive(Clone, Copy, Debug)]
struct HorizonEntry {
    item: HorizonItem,
    title_key: &'static str,
    desc: &'static str,
    cost: Option<Cost>,
}

enum HorizonRow {
    Header(&'static str),
    Entry(HorizonEntry),
}

fn page_entry(page: Page, title_key: &'static str, desc: &'static str) -> HorizonRow {
    HorizonRow::Entry(HorizonEntry {
        item: HorizonItem::OpenPage(page),
        title_key,
        desc,
        cost: None,
    })
}

fn extra_entry(item: ExtraItem) -> HorizonRow {
    HorizonRow::Entry(HorizonEntry {
        item: HorizonItem::Extra(item),
        title_key: "",
        desc: item.description(),
        cost: item.cost(),
    })
}

fn horizon_tab_rows(tab: HorizonTab, s: &Settings) -> Vec<HorizonRow> {
    let mut rows = match tab {
        HorizonTab::General => {
            let mut v = vec![
                HorizonRow::Header("Volt+ Screens"),
                page_entry(Page::Graphics, "horizon.pages.open.graphics", "Volt+ graphics quality presets, anti-aliasing and rendering."),
                page_entry(Page::GraphicsAdvanced, "horizon.pages.open.graphics_advanced", "Fine-grained rendering, culling, shadows and frame pacing."),
                page_entry(Page::ShaderPacks, "horizon.pages.open.shader_packs", "Choose and configure installed shader packs."),
                page_entry(Page::Controller, "horizon.pages.open.controller", "Gamepad sensitivity, deadzone, glyph style and button binds."),
                page_entry(Page::Extras, "horizon.pages.open.extras", "Lighting, inventory tweaks, sorting and multiplayer helpers."),
                page_entry(Page::Mods, "horizon.pages.open.mods", "Manage installed Volt+ client modifications and mod settings."),
                HorizonRow::Header("Quick Toggles"),
                extra_entry(ExtraItem::DiscordPresence),
                extra_entry(ExtraItem::DiscordOverlay),
            ];
            if !s.extras.no_ai {
                v.push(page_entry(Page::Agent, "horizon.pages.open.agent", "Configure local AI agent control and MCP bridges."));
            }
            v.push(extra_entry(ExtraItem::NoAi));
            v
        }
        HorizonTab::Visuals => vec![
            HorizonRow::Header("Graphics & Shaders"),
            page_entry(Page::Graphics, "horizon.pages.open.graphics", "Volt+ graphics quality presets, anti-aliasing and rendering."),
            page_entry(Page::GraphicsAdvanced, "horizon.pages.open.graphics_advanced", "Fine-grained rendering, culling, shadows and frame pacing."),
            page_entry(Page::GraphicsHdr, "horizon.pages.open.graphics_hdr", "HDR tone mapping, brightness and calibration."),
            page_entry(Page::ShaderPacks, "horizon.pages.open.shader_packs", "Choose and configure installed shader packs."),
            HorizonRow::Header("Lighting & View"),
            extra_entry(ExtraItem::Fullbright),
            extra_entry(ExtraItem::DynamicLights),
            extra_entry(ExtraItem::OwnNameTag),
        ],
        HorizonTab::Gameplay => vec![
            HorizonRow::Header("Input & Tweaks"),
            page_entry(Page::Controller, "horizon.pages.open.controller", "Gamepad sensitivity, deadzone, glyph style and button binds."),
            page_entry(Page::Extras, "horizon.pages.open.extras", "Full list of Volt+ gameplay and utility extras."),
            HorizonRow::Header("Inventory & Multiplayer"),
            extra_entry(ExtraItem::MouseTweaks),
            extra_entry(ExtraItem::MouseTweaksWheel),
            extra_entry(ExtraItem::Sort),
            extra_entry(ExtraItem::SortKey),
            extra_entry(ExtraItem::AutoReconnect),
        ],
        HorizonTab::System => {
            let mut v = vec![
                HorizonRow::Header("Mods & Integration"),
                page_entry(Page::Mods, "horizon.pages.open.mods", "Manage installed Volt+ client modifications and mod settings."),
                extra_entry(ExtraItem::DiscordPresence),
                extra_entry(ExtraItem::DiscordOverlay),
                HorizonRow::Header("AI & Automation"),
            ];
            if !s.extras.no_ai {
                v.push(page_entry(Page::Agent, "horizon.pages.open.agent", "Configure local AI agent control and MCP bridges."));
                v.push(extra_entry(ExtraItem::AgentControl));
            }
            v.push(extra_entry(ExtraItem::NoAi));
            v
        }
    };
    rows.retain(|r| match r {
        HorizonRow::Entry(e) => match e.item {
            HorizonItem::OpenPage(Page::Agent) | HorizonItem::Extra(ExtraItem::AgentControl) => !s.extras.no_ai,
            _ => true,
        },
        HorizonRow::Header(_) => true,
    });
    rows
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoltHorizonAction {
    ButtonClick,
    Changed,
    Extras,
    OpenPage(Page),
    BindKey(&'static str),
    Done,
}

pub type VoltHorizonUi = List<HorizonTab, HorizonItem>;
pub type HorizonFocus = Focus<HorizonTab, HorizonItem>;

fn horizon_entry(
    e: &HorizonEntry,
    s: &Settings,
    binding: Option<&'static str>,
) -> Entry<HorizonItem> {
    let (name, value, control, live) = match e.item {
        HorizonItem::OpenPage(_) => {
            // The card's arrow says it opens something.
            let name = lang::get(e.title_key);
            let name = name.trim_end_matches(['.', '\u{2026}']).to_owned();
            (name, String::new(), Control::Press, true)
        }
        HorizonItem::Extra(item) => {
            let waiting = item.key_name().is_some() && item.key_name() == binding;
            let control = match item.switch(&s.extras) {
                Some(on) => Control::Switch(on),
                None if item.key_name().is_some() => Control::Key(waiting),
                None => Control::Choice,
            };
            let value = match control {
                Control::Switch(_) => String::new(),
                _ if waiting => "> ... <".to_owned(),
                _ => item.value(&s.extras),
            };
            let live = item.parent().is_none_or(|p| p.switch(&s.extras) == Some(true));
            (lang::get(item.caption()), value, control, live)
        }
    };
    Entry {
        key: e.item,
        name,
        value,
        about: lang::get(e.desc),
        control,
        live,
        cost: e.cost,
        extra: None,
    }
}

fn horizon_frame(
    tab: HorizonTab,
    s: &Settings,
    query: &str,
    binding: Option<&'static str>,
) -> Frame<HorizonTab, HorizonItem> {
    let query = query.trim().to_lowercase();
    let mut groups: Vec<(String, Vec<Entry<HorizonItem>>)> = Vec::new();
    if query.is_empty() {
        for row in horizon_tab_rows(tab, s) {
            match row {
                HorizonRow::Header(name) => groups.push((lang::get(name), Vec::new())),
                HorizonRow::Entry(e) => {
                    if let Some((_, rows)) = groups.last_mut() {
                        rows.push(horizon_entry(&e, s, binding));
                    }
                }
            }
        }
    } else {
        // A setting on two tabs is found once.
        let mut found: Vec<Entry<HorizonItem>> = Vec::new();
        for row in HorizonTab::ALL.into_iter().flat_map(|tab| horizon_tab_rows(tab, s)) {
            let HorizonRow::Entry(e) = row else {
                continue;
            };
            let entry = horizon_entry(&e, s, binding);
            let has = |text: &str| text.to_lowercase().contains(&query);
            if found.iter().all(|f| f.key != e.item) && (has(&entry.name) || has(&entry.about)) {
                found.push(entry);
            }
        }
        groups.push((String::new(), found));
    }
    Frame {
        look: Look::Cards,
        sky: style::VOLT_SKY,
        title: lang::get("Volt Settings"),
        tabs: HorizonTab::ALL.map(|t| (t, lang::get(t.label()), Some(t.icon()))).into(),
        chips: Vec::new(),
        button: None,
        groups,
        empty: lang::get("No settings match."),
    }
}

fn horizon_act(
    press: Press<HorizonTab, HorizonItem>,
    s: &mut Settings,
) -> Vec<VoltHorizonAction> {
    use VoltHorizonAction::*;
    match press {
        Press::Nothing | Press::Search | Press::Chip(_) | Press::Button => Vec::new(),
        Press::Tab(_) => vec![ButtonClick],
        Press::Done => vec![ButtonClick, Done],
        Press::Item(HorizonItem::OpenPage(page), _) => vec![ButtonClick, OpenPage(page)],
        Press::Item(HorizonItem::Extra(item), part) => match item.key_name() {
            Some(name) => vec![ButtonClick, BindKey(name)],
            None => {
                item.cycle(&mut s.extras, part == Part::Back);
                vec![ButtonClick, Changed, Extras]
            }
        },
    }
}

impl List<HorizonTab, HorizonItem> {
    pub fn draw(
        &mut self,
        s: &Settings,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
        search: &mut ui::EditBox,
        binding_key: Option<&'static str>,
    ) {
        let frame = horizon_frame(self.tab, s, &search.value, binding_key);
        self.draw_frame(&frame, batch, atlas, cursor, search);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn click(
        &mut self,
        s: &mut Settings,
        atlas: &HudAtlas,
        pos: (f32, f32),
        size: (f32, f32),
        drag: bool,
        right: bool,
        search: &mut ui::EditBox,
    ) -> Vec<VoltHorizonAction> {
        let frame = horizon_frame(self.tab, s, &search.value, None);
        if drag {
            self.drag(&frame, pos, size);
            return Vec::new();
        }
        horizon_act(self.press(&frame, atlas, pos, size, right, search), s)
    }

    pub fn scroll(&mut self, s: &Settings, size: (f32, f32), query: &str, amount: f32) {
        self.wheel_list(&horizon_frame(self.tab, s, query, None), size, amount);
    }

    pub fn key_modifiers(
        &mut self,
        s: &mut Settings,
        key: winit::keyboard::KeyCode,
        text: Option<&str>,
        shift: bool,
        size: (f32, f32),
        search: &mut ui::EditBox,
    ) -> (Vec<VoltHorizonAction>, bool) {
        let frame = horizon_frame(self.tab, s, &search.value, None);
        match self.key_press(&frame, key, text, shift, size, search) {
            Key::Pass => (Vec::new(), false),
            Key::Taken => (Vec::new(), true),
            Key::Press(Press::Done) if key == winit::keyboard::KeyCode::Escape => {
                (vec![VoltHorizonAction::Done], true)
            }
            Key::Press(press) => (horizon_act(press, s), true),
            Key::Step(item, forward) => {
                let part = if forward { Part::Row } else { Part::Back };
                (horizon_act(Press::Item(item, part), s), true)
            }
        }
    }
}

#[cfg(test)]
impl List<ModsTab, usize> {
    pub(crate) fn test_open_folder_rect(w: f32, h: f32) -> [f32; 4] {
        let frame = mods_frame(ModsTab::All, &Settings::default(), "");
        frame.columns((w, h)).button()
    }
    /// Each mod's card and its Settings button.
    #[allow(clippy::type_complexity)]
    pub(crate) fn test_row_rects(
        &mut self,
        s: &Settings,
        size: (f32, f32),
        query: &str,
    ) -> Vec<(usize, [f32; 4], Option<[f32; 4]>)> {
        let frame = mods_frame(self.tab, s, query);
        let cols = frame.columns(size);
        let mut out = Vec::new();
        for entry in frame.groups.iter().flat_map(|(_, rows)| rows) {
            if let Some((rect, _)) = self.cell(&frame, size, entry.key) {
                out.push((entry.key, rect, entry.extra.as_ref().map(|_| cols.extra(rect))));
            }
        }
        out
    }
}

#[cfg(test)]
impl List<HorizonTab, HorizonItem> {
    pub(crate) fn test_row_rect(
        &mut self,
        s: &Settings,
        size: (f32, f32),
        query: &str,
        item: HorizonItem,
    ) -> Option<[f32; 4]> {
        let frame = horizon_frame(self.tab, s, query, None);
        self.cell(&frame, size, item).map(|(rect, _)| rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas() -> HudAtlas {
        HudAtlas::build(std::path::Path::new("/nonexistent/horizon-test-assets")).unwrap()
    }
    fn search() -> ui::EditBox {
        ui::EditBox::new(0.0, 0.0, 100.0, 16.0)
    }

    #[test]
    fn both_screens_draw_every_tab() {
        let atlas = atlas();
        let s = Settings::default();
        let mut search = search();
        for size in [(320.0, 180.0), (480.0, 270.0), (960.0, 540.0)] {
            let mut mods = VoltModsUi::default();
            for tab in ModsTab::ALL {
                mods.select_tab(tab);
                let mut batch = HudBatch::new([size.0 as u32, size.1 as u32]);
                mods.draw(&s, &mut batch, &atlas, (240.0, 135.0), &mut search);
                assert!(!batch.vertices.is_empty());
            }
            let mut horizon = VoltHorizonUi::default();
            for tab in HorizonTab::ALL {
                horizon.select_tab(tab);
                let mut batch = HudBatch::new([size.0 as u32, size.1 as u32]);
                horizon.draw(&s, &mut batch, &atlas, (240.0, 135.0), &mut search, None);
                assert!(!batch.vertices.is_empty());
            }
        }
    }

    #[test]
    fn a_card_presses_where_it_is_drawn_and_search_reads_every_tab() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = VoltHorizonUi::default();
        let size = (600.0, 270.0);
        let fullbright = HorizonItem::Extra(ExtraItem::Fullbright);
        assert!(ui.test_row_rect(&s, size, "", fullbright).is_none());
        let [x, y, ..] = ui.test_row_rect(&s, size, "fullbright", fullbright).unwrap();
        let mut search = search();
        search.set_value("fullbright");
        let at = (x + 4.0, y + 4.0);
        let acts = ui.click(&mut s, &atlas, at, size, false, false, &mut search);
        assert!(acts.contains(&VoltHorizonAction::Changed));
        assert!(s.extras.fullbright);
    }
}
