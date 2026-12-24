//! The look of Horizon's graphics settings screens, in one place: sizes,
//! colours and the widgets they draw with. The screens (`graphics_ui`) only
//! lay out rows and handle input; a menu theme replaces this module.
use crate::{
    hud::{HudAtlas, HudBatch},
    lang,
    text::Text,
    ui,
};

/// What a setting costs in frame time, shown beside its description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    None,
    Low,
    Medium,
    High,
    /// Turning it on makes frames faster (culling).
    Saves,
}
impl Cost {
    pub fn label(self) -> &'static str {
        match self {
            Cost::None => "No cost",
            Cost::Low => "Low cost",
            Cost::Medium => "Medium cost",
            Cost::High => "High cost",
            Cost::Saves => "Saves time",
        }
    }
}

pub struct Style {
    /// Width of a setting's button or slider.
    pub control_width: f32,
    /// Space between the control and its description.
    pub gap: f32,
    /// Widest description column; narrower on small screens.
    pub max_text_width: f32,
    /// Vertical distance between setting rows.
    pub row_height: f32,
    pub header_height: f32,
    /// Top and bottom bands holding the title and the buttons.
    pub band: f32,
    /// The search field's height.
    pub search_height: f32,
    pub title_color: u32,
    pub header_color: u32,
    pub description_color: u32,
    /// Colour of each `Cost`, in its order.
    pub cost_colors: [u32; 5],
}

/// `hud::rgba` with full alpha, usable in constants.
const fn opaque(r: u8, g: u8, b: u8) -> u32 {
    0xFF00_0000 | (b as u32) << 16 | (g as u32) << 8 | r as u32
}

pub const STYLE: Style = Style {
    control_width: 150.0,
    gap: 8.0,
    max_text_width: 250.0,
    row_height: 25.0,
    header_height: 16.0,
    band: 33.0,
    search_height: 16.0,
    title_color: u32::MAX,
    // The End sky: lavender section headings, violet grey descriptions, and the costs in
    // Minecraft's own green, yellow and red.
    header_color: opaque(201, 167, 255),
    description_color: opaque(195, 180, 234),
    cost_colors: [
        opaque(195, 180, 234),
        opaque(85, 255, 85),
        opaque(255, 255, 85),
        opaque(255, 85, 85),
        opaque(85, 255, 85),
    ],
};

impl Style {
    /// Width of the description column on a screen `screen_width` wide.
    pub fn text_width(&self, screen_width: f32) -> f32 {
        (screen_width - self.control_width - self.gap - 24.0).clamp(120.0, self.max_text_width)
    }
    /// Left edge of a row's control, centring control and description.
    pub fn row_x(&self, screen_width: f32) -> f32 {
        let total = self.control_width + self.gap + self.text_width(screen_width);
        ((screen_width - total) / 2.0).floor()
    }
    pub fn background(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        top: f32,
        bottom: f32,
        in_world: bool,
    ) {
        let _ = in_world;
        let w = batch.width;
        sky(batch, atlas, VOLT_SKY);
        let list = [0.0, top, w, (bottom - top).max(0.0)];
        fill(batch, atlas, list, crate::hud::rgba(28, 17, 64, 150));
    }
    pub fn frame(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        top: f32,
        bottom: f32,
        in_world: bool,
    ) {
        ui::separators(batch, atlas, top, bottom, in_world);
    }
    pub fn title(&self, batch: &mut HudBatch, atlas: &HudAtlas, text: &Text) {
        let w = batch.width;
        ui::centered_text(batch, atlas, text, 0.0, 12.0, w, self.title_color);
    }
    pub fn header(&self, batch: &mut HudBatch, atlas: &HudAtlas, text: &Text, x: f32, y: f32) {
        batch.text_styled(atlas, text, x, y + 4.0, self.header_color, true);
    }
    pub fn done_button(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        (x, y, w): (f32, f32, f32),
        label: &Text,
        hover: bool,
    ) {
        let fill = if hover {
            open_lit()
        } else {
            open()
        };
        batch.fill(atlas, x, y, w, 20.0, fill);
        ui::centered_text(
            batch,
            atlas,
            label,
            x + 2.0,
            y + 6.0,
            w - 4.0,
            WHITE,
        );
        crate::widgets::record(&label.plain(), [x, y, w, 20.0], true);
        crate::widgets::widget_cursor(hover, true);
    }
    pub fn button(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        (x, y, w): (f32, f32, f32),
        label: &Text,
        hover: bool,
        active: bool,
    ) {
        ui::button(batch, atlas, x, y, w, 20.0, label, active, hover);
        let fill = if !active {
            crate::hud::rgba(36, 23, 72, 255)
        } else if hover {
            crate::hud::rgba(79, 55, 149, 255)
        } else {
            crate::hud::rgba(58, 38, 112, 255)
        };
        let rim = if active && hover {
            accent()
        } else {
            edge()
        };
        batch.fill(atlas, x, y, w, 20.0, fill);
        batch.fill(atlas, x, y, w, 1.0, rim);
        batch.fill(atlas, x, y + 19.0, w, 1.0, rim);
        batch.fill(atlas, x, y, 1.0, 20.0, rim);
        batch.fill(atlas, x + w - 1.0, y, 1.0, 20.0, rim);
        let tc = if active {
            crate::hud::rgba(255, 255, 255, 255)
        } else {
            muted()
        };
        ui::centered_text(batch, atlas, label, x + 2.0, y + 6.0, w - 4.0, tc);
    }
    pub fn slider(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        (x, y, w): (f32, f32, f32),
        label: &Text,
        value: f32,
        hover: bool,
        active: bool,
        dragging: bool,
    ) {
        self.slider_ext(
            batch,
            atlas,
            (x, y, w),
            label,
            value,
            hover,
            false,
            false,
            active,
            dragging,
        );
    }
    pub fn slider_ext(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        (x, y, w): (f32, f32, f32),
        label: &Text,
        value: f32,
        hover: bool,
        focused: bool,
        can_change_value: bool,
        active: bool,
        dragging: bool,
    ) {
        ui::slider_ext(
            batch,
            atlas,
            x,
            y,
            w,
            label,
            value,
            hover && active,
            focused,
            can_change_value,
            active,
            dragging && active,
        );
        let fill = if !active {
            crate::hud::rgba(36, 23, 72, 255)
        } else if hover || dragging {
            crate::hud::rgba(79, 55, 149, 255)
        } else {
            crate::hud::rgba(58, 38, 112, 255)
        };
        let rim = if active && (hover || dragging || focused) {
            accent()
        } else {
            edge()
        };
        batch.fill(atlas, x, y, w, 20.0, fill);
        batch.fill(atlas, x, y, w, 1.0, rim);
        batch.fill(atlas, x, y + 19.0, w, 1.0, rim);
        batch.fill(atlas, x, y, 1.0, 20.0, rim);
        batch.fill(atlas, x + w - 1.0, y, 1.0, 20.0, rim);
        let track_w = (w - 8.0).max(4.0);
        let track_y = y + 14.0;
        let t = value.clamp(0.0, 1.0);
        batch.fill(atlas, x + 4.0, track_y, track_w, 2.0, crate::hud::rgba(90, 74, 134, 255));
        let filled = (t * track_w).floor();
        if filled >= 1.0 {
            batch.fill(atlas, x + 4.0, track_y, filled, 2.0, open());
        }
        let knob_x = x + 4.0 + (t * track_w).floor();
        batch.fill(atlas, knob_x - 1.0, track_y - 2.0, 4.0, 6.0, crate::hud::rgba(255, 255, 255, 255));
        let tc = if active {
            WHITE
        } else {
            muted()
        };
        ui::centered_text(batch, atlas, label, x + 2.0, y + 4.0, w - 4.0, tc);
    }
    /// The cost tag and the description beside a control, wrapped to two lines.
    pub fn description(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        x: f32,
        y: f32,
        cost: Cost,
        text: &str,
    ) {
        let tag = Text::literal(lang::get(cost.label()));
        batch.text_styled(atlas, &tag, x, y, self.cost_colors[cost as usize], true);
        let indent = atlas.font.width_text(&tag) + 4.0;
        let text = lang::get(text);
        let lines = wrap(atlas, &text, self.text_width(batch.width), indent);
        for (i, line) in lines.iter().take(2).enumerate() {
            let lx = if i == 0 { x + indent } else { x };
            batch.text_styled(
                atlas,
                &Text::literal(line.clone()),
                lx,
                y + i as f32 * 10.0,
                self.description_color,
                true,
            );
        }
    }
}

/// `0xRRGGBB` with an alpha, as the HUD packs colours, usable in constants.
const fn hex(rgb: u32, alpha: u8) -> u32 {
    (alpha as u32) << 24 | (rgb & 0xff) << 16 | (rgb & 0xff00) | (rgb >> 16 & 0xff)
}
/// `color` with its alpha times `by`.
pub fn faded(color: u32, by: f32) -> u32 {
    let alpha = ((color >> 24) as f32 * by.clamp(0.0, 1.0)).round() as u32;
    (color & 0x00ff_ffff) | alpha << 24
}
/// The End sky, as 1.2.4's screens have it: flat, slightly see-through violet sheets over a starry indigo picture (never
/// black), lavender for whatever is open, on or pointed at, and end stone cream for values.
/// A setting's card.
pub fn card() -> u32 {
    hex(0x3a2670, 214)
}
/// A hovered or focused card or row.
pub fn hover() -> u32 {
    hex(0x4f3795, 226)
}
/// The one wide panel Video Settings lays its rows on.
pub fn sheet() -> u32 {
    hex(0x1c1140, 206)
}
/// A sheet's edge.
pub fn edge() -> u32 {
    hex(0x7a63b8, 130)
}
/// The colour under the sky's picture: deep indigo.
pub fn void() -> u32 {
    hex(0x1a1033, 255)
}
/// The open page's tab, a pressed switch and the primary button.
pub fn open() -> u32 {
    hex(0xa283ee, 255)
}
pub fn open_lit() -> u32 {
    hex(0xb79cf6, 255)
}
/// The rule between two rows of the panel.
pub fn row_rule() -> u32 {
    hex(0x8f7ac8, 70)
}
pub fn accent() -> u32 {
    hex(0xc9a7ff, 255)
}
/// A value: end stone cream.
pub fn value() -> u32 {
    hex(0xf1ebb4, 255)
}
/// White text, and the violet grey for what can't be used now.
pub const WHITE: u32 = u32::MAX;
pub fn muted() -> u32 {
    hex(0x8676b4, 255)
}
/// A description, and a tab that isn't open.
pub fn soft() -> u32 {
    hex(0xc3b4ea, 255)
}
/// The names of the two skies in the HUD atlas, and their size.
pub const VOLT_SKY: &str = "volt:gui/volt_sky";
pub const VIDEO_SKY: &str = "volt:gui/video_sky";
const SKY: (f32, f32) = (640.0, 288.0);
const SKIES: [(&str, &[u8]); 2] = [
    (
        VOLT_SKY,
        include_bytes!("../../../packaging/android/engine-ui/assets/volt-sky.png"),
    ),
    (
        VIDEO_SKY,
        include_bytes!("../../../packaging/android/engine-ui/assets/video-sky.png"),
    ),
];
/// The skies as the HUD atlas takes an image.
pub fn sky_images() -> impl Iterator<Item = (String, u32, u32, Vec<u8>)> {
    SKIES.into_iter().filter_map(|(name, png)| {
        let (width, height, rgba) = crate::hud::decode_bytes(png).ok()?;
        Some((name.to_owned(), width, height, rgba))
    })
}
/// The sky `name` over the whole screen, cropped rather than stretched where the screen's shape
/// isn't the picture's.
pub fn sky(batch: &mut HudBatch, atlas: &HudAtlas, name: &str) {
    let (w, h) = (batch.width, batch.height);
    batch.fill_gradient(
        atlas,
        (0.0, 0.0, w, h),
        hex(0x1a1033, 255),
        hex(0x2c1a57, 255),
    );
    let Some(mut r) = atlas.sprites.get(name).copied() else {
        return;
    };
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let scale = (w / SKY.0).max(h / SKY.1);
    // Half of what doesn't fit goes at each side.
    let cut = |shown: f32, whole: f32| ((1.0 - shown / (whole * scale)) / 2.0).clamp(0.0, 0.45);
    let (cx, cy) = (cut(w, SKY.0), cut(h, SKY.1));
    let (du, dv) = ((r.u1 - r.u0) * cx, (r.v1 - r.v0) * cy);
    (r.u0, r.u1, r.v0, r.v1) = (r.u0 + du, r.u1 - du, r.v0 + dv, r.v1 - dv);
    batch.rect_uv(0.0, 0.0, w, h, r, WHITE);
}

/// Sizes in GUI pixels.
/// A row on Video Settings' panel.
pub const ROW: f32 = 23.0;
/// A setting's card: its name and value over its description, and the gap between two cards.
pub const CARD_H: f32 = 33.0;
pub const CARD_GAP: f32 = 5.0;
/// A line to read across the cards.
pub const NOTE_ROW: f32 = 16.0;
/// A page tab's height.
pub const TAB_H: f32 = 18.0;
/// A group's name over its cards, and a page's over its groups while searching.
pub const GROUP_ROW: f32 = 13.0;
pub const PAGE_ROW: f32 = 16.0;
/// Space under a group, and more before the next page's name.
pub const GROUP_GAP: f32 = 5.0;
pub const PAGE_GAP: f32 = 6.0;
/// A slider's widest track on a card.
pub const CONTROL_W: f32 = 104.0;
pub const CONTROL_H: f32 = 16.0;
pub const SEARCH_H: f32 = 18.0;
/// Vanilla's scroller: the column `ui::Scroll::press` takes. It is drawn thinner.
pub const SCROLLER_W: f32 = 6.0;
/// The strip at the screen's foot that describes a setting.
pub const DOCK_H: f32 = 34.0;
pub const BUTTON_H: f32 = 18.0;
/// A row's name and value, from its card's or the panel's edges.
pub const INSET: f32 = 8.0;

/// A `Cost`'s colour, for the square beside a setting's name.
pub fn cost_color(cost: Cost) -> u32 {
    STYLE.cost_colors[cost as usize]
}
pub fn fill(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], color: u32) {
    batch.fill(atlas, x, y, w, h, color);
}
/// A 1 px ring inside `rect`: the keyboard or controller focus, in white as vanilla draws it.
pub fn ring(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], color: u32) {
    batch.fill(atlas, x, y, w, 1.0, color);
    batch.fill(atlas, x, y + h - 1.0, w, 1.0, color);
    batch.fill(atlas, x, y + 1.0, 1.0, h - 2.0, color);
    batch.fill(atlas, x + w - 1.0, y + 1.0, 1.0, h - 2.0, color);
}
/// `rect` with its corner pixels cut, as every sheet here has them.
pub fn soft_rect(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], color: u32) {
    if w < 3.0 || h < 3.0 {
        fill(batch, atlas, [x, y, w, h], color);
        return;
    }
    fill(batch, atlas, [x + 1.0, y, w - 2.0, 1.0], color);
    fill(batch, atlas, [x, y + 1.0, w, h - 2.0], color);
    fill(batch, atlas, [x + 1.0, y + h - 1.0, w - 2.0, 1.0], color);
}
/// The edge of a [`soft_rect`].
pub fn soft_ring(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], color: u32) {
    fill(batch, atlas, [x + 1.0, y, w - 2.0, 1.0], color);
    fill(batch, atlas, [x + 1.0, y + h - 1.0, w - 2.0, 1.0], color);
    fill(batch, atlas, [x, y + 1.0, 1.0, h - 2.0], color);
    fill(batch, atlas, [x + w - 1.0, y + 1.0, 1.0, h - 2.0], color);
}
/// A disc in `[x, y, d, d]`: how far each line of it is in, by its size.
fn disc(batch: &mut HudBatch, atlas: &HudAtlas, [x, y]: [f32; 2], insets: &[f32], color: u32) {
    let d = insets.len() as f32;
    for (i, inset) in insets.iter().enumerate() {
        let line = [x + inset, y + i as f32, d - 2.0 * inset, 1.0];
        fill(batch, atlas, line, color);
    }
}
const KNOB: [f32; 9] = [3.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 3.0];
const DOT: [f32; 8] = [2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0];
/// The wide panel under Video Settings' rows.
pub fn panel(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4]) {
    soft_rect(batch, atlas, rect, sheet());
    soft_ring(batch, atlas, rect, edge());
}
/// The search field: a darker hollow, its edge lavender while focused.
pub fn well(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], focused: bool) {
    soft_rect(batch, atlas, rect, hex(0x241748, 225));
    soft_ring(batch, atlas, rect, if focused { accent() } else { edge() });
}
/// The search field's magnifying glass, 8 px square.
pub fn magnifier(batch: &mut HudBatch, atlas: &HudAtlas, [x, y]: [f32; 2], color: u32) {
    for line in [
        [x + 1.0, y, 3.0, 1.0],
        [x + 1.0, y + 4.0, 3.0, 1.0],
        [x, y + 1.0, 1.0, 3.0],
        [x + 4.0, y + 1.0, 1.0, 3.0],
        [x + 5.0, y + 5.0, 1.0, 1.0],
        [x + 6.0, y + 6.0, 1.0, 1.0],
        [x + 7.0, y + 7.0, 1.0, 1.0],
    ] {
        fill(batch, atlas, line, color);
    }
}
/// An 8 px icon, a byte a line, its leftmost pixel the highest bit.
pub fn icon(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y]: [f32; 2],
    lines: &[u8; 8],
    color: u32,
) {
    for (i, line) in lines.iter().enumerate() {
        let mut from = 0;
        while from < 8 {
            if line & (0x80 >> from) == 0 {
                from += 1;
                continue;
            }
            let mut to = from;
            while to < 8 && line & (0x80 >> to) != 0 {
                to += 1;
            }
            let run = [x + from as f32, y + i as f32, (to - from) as f32, 1.0];
            fill(batch, atlas, run, color);
            from = to;
        }
    }
}
/// The scroller: a thin lavender thumb on a faint groove.
pub fn scroller(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    [_, ty, _, th]: [f32; 4],
) {
    let x = x + ((w - 3.0) / 2.0).floor();
    fill(batch, atlas, [x, y, 3.0, h], hex(0xc9a7ff, 34));
    fill(batch, atlas, [x, ty, 3.0, th], hex(0xc9a7ff, 220));
}
/// `text` cut to `width` with an ellipsis, as a long name gives way to its control.
pub fn fit(atlas: &HudAtlas, text: &str, width: f32) -> String {
    if atlas.font.width(text) <= width {
        return text.to_owned();
    }
    let room = (width - atlas.font.width("…")).max(0.0);
    let kept: String = text.chars().take(atlas.font.fit(text, room)).collect();
    format!("{}…", kept.trim_end())
}
/// A switch ending at `right`, its top at `y`: a pill with its knob at the right, lavender, while
/// it is on. `big`: the panel's, with a round knob. `lit`: pointed at or focused.
pub fn toggle(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [right, y]: [f32; 2],
    on: bool,
    big: bool,
    (lit, live, alpha): (bool, bool, f32),
) {
    let alpha = if live { alpha } else { alpha * 0.45 };
    let tint = |color| faded(color, alpha);
    let (w, h) = if big { (24.0, 12.0) } else { (20.0, 10.0) };
    let x = right - w;
    let track = match (on, lit) {
        (true, true) => open_lit(),
        (true, false) => open(),
        (false, true) => hex(0x6b559f, 255),
        (false, false) => hex(0x4d3d7a, 255),
    };
    soft_rect(batch, atlas, [x, y, w, h], tint(track));
    let knob = tint(if on { hex(0xefe6ff, 255) } else { hex(0xa796d2, 255) });
    let kx = if on { x + w - h + 2.0 } else { x + 2.0 };
    if big {
        disc(batch, atlas, [kx, y + 2.0], &DOT, knob);
    } else {
        soft_rect(batch, atlas, [kx, y + 2.0, 6.0, 6.0], knob);
    }
}
/// How far left of its value a slider's track is drawn, and the handle's half width.
pub const HANDLE: f32 = 5.0;
/// A slider's thin track in `[x, y, w]`, lavender up to its handle at `position` (0..1). `round`:
/// the panel's, with a round handle.
pub fn track(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w]: [f32; 3],
    position: f32,
    round: bool,
    (lit, live, alpha): (bool, bool, f32),
) {
    let alpha = if live { alpha } else { alpha * 0.45 };
    let tint = |color| faded(color, alpha);
    let at = x + HANDLE + position.clamp(0.0, 1.0) * (w - 2.0 * HANDLE);
    fill(batch, atlas, [x, y, w, 3.0], tint(hex(0x5a4a86, 255)));
    fill(batch, atlas, [x, y, at - x, 3.0], tint(open()));
    let knob = tint(if lit { WHITE } else { hex(0xd9c6ff, 255) });
    if round {
        disc(batch, atlas, [(at - 4.5).round(), y - 3.0], &KNOB, knob);
    } else {
        soft_rect(batch, atlas, [(at - 2.5).round(), y - 3.0, 5.0, 9.0], knob);
    }
}
/// The small square button at the end of a card, with its arrow.
pub fn arrow_chip(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    (lit, live, alpha): (bool, bool, f32),
) {
    let alpha = if live { alpha } else { alpha * 0.45 };
    let tint = |color| faded(color, alpha);
    let face = tint(if lit { open_lit() } else { open() });
    soft_rect(batch, atlas, [x, y, w, h], face);
    let (ax, ay) = (x + (w / 2.0).floor() - 2.0, y + (h / 2.0).floor() - 3.0);
    arrow(batch, atlas, [ax, ay], true, tint(WHITE));
}
/// An arrow 4 wide and 7 high, pointing right (`next`) or left.
pub fn arrow(batch: &mut HudBatch, atlas: &HudAtlas, [x, y]: [f32; 2], next: bool, color: u32) {
    for i in 0..7 {
        let out = 3 - (i as i32 - 3).abs();
        let dx = if next { out } else { 3 - out };
        fill(batch, atlas, [x + dx as f32, y + i as f32, 1.0, 1.0], color);
    }
}
/// What a button is for, which says how it is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Done and Apply: lavender.
    Primary,
    /// Undo, Reset: a violet sheet.
    Plain,
    /// The one picked of a row of buttons.
    Chosen,
}
/// A button with its label centred; pointed at or focused, lighter.
pub fn sheet_button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: [f32; 4],
    label: &str,
    lit: bool,
    tone: Tone,
) {
    let [x, y, w, h] = rect;
    let face = match (tone, lit) {
        (Tone::Primary, true) => open_lit(),
        (Tone::Primary, false) => open(),
        (Tone::Chosen, _) => hex(0x553c9c, 240),
        (Tone::Plain, true) => hover(),
        (Tone::Plain, false) => hex(0x33225f, 226),
    };
    soft_rect(batch, atlas, rect, face);
    match tone {
        Tone::Primary => {}
        Tone::Chosen => soft_ring(batch, atlas, rect, accent()),
        Tone::Plain => soft_ring(batch, atlas, rect, edge()),
    }
    let label = Text::literal(fit(atlas, label, w - 4.0));
    let ty = y + ((h - 8.0) / 2.0).floor();
    ui::centered_text(batch, atlas, &label, x + 2.0, ty, w - 4.0, WHITE);
}

/// Greedy word wrap; the first line is `indent` narrower.
fn wrap(atlas: &HudAtlas, text: &str, width: f32, indent: f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let room = if lines.len() == 1 {
            width - indent
        } else {
            width
        };
        let line = lines.last().expect("one line");
        let candidate = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if atlas.font.width(&candidate) <= room || line.is_empty() {
            *lines.last_mut().expect("one line") = candidate;
        } else {
            lines.push(word.to_owned());
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cost_has_a_label_and_a_colour() {
        let all = [Cost::None, Cost::Low, Cost::Medium, Cost::High, Cost::Saves];
        assert_eq!(all.len(), STYLE.cost_colors.len());
        for (i, cost) in all.into_iter().enumerate() {
            assert_eq!(cost as usize, i);
            assert!(!cost.label().is_empty());
        }
    }
}
