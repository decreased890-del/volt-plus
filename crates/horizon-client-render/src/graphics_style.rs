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
    // Liquid Glass on Black: aqua section headings, muted grey descriptions, and cost badges in
    // the accent's own family — amber for what costs frame time, aqua for what saves it.
    header_color: opaque(111, 243, 214),
    description_color: opaque(145, 152, 158),
    cost_colors: [
        opaque(150, 205, 190),
        opaque(150, 230, 205),
        opaque(255, 184, 107),
        opaque(255, 140, 122),
        opaque(102, 217, 255),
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
        let (w, h) = (batch.width, batch.height);
        // Liquid Glass on Black: the canvas is a flat void, and the bands above and below the list
        // are the glass's own rims — a lit aqua line on top, a dim one at the foot.
        let _ = in_world;
        batch.fill(atlas, 0.0, 0.0, w, h, crate::hud::rgba(0, 0, 0, 255));
        batch.fill(atlas, 0.0, top, w, 1.0, crate::hud::rgba(111, 243, 214, 190));
        batch.fill(
            atlas,
            0.0,
            top + 1.0,
            w,
            (bottom - top - 2.0).max(0.0),
            crate::hud::rgba(255, 255, 255, 12),
        );
        batch.fill(
            atlas,
            0.0,
            bottom - 1.0,
            w,
            1.0,
            crate::hud::rgba(255, 255, 255, 40),
        );
        batch.fill(
            atlas,
            0.0,
            top + 1.0,
            2.0,
            (bottom - top - 2.0).max(0.0),
            crate::hud::rgba(111, 243, 214, 150),
        );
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
            crate::hud::rgba(158, 255, 233, 255)
        } else {
            crate::hud::rgba(111, 243, 214, 255)
        };
        batch.fill(atlas, x, y, w, 20.0, fill);
        batch.fill(atlas, x, y, w, 1.0, crate::hud::rgba(232, 255, 250, 235));
        ui::centered_text(
            batch,
            atlas,
            label,
            x + 2.0,
            y + 6.0,
            w - 4.0,
            crate::hud::rgba(248, 247, 255, 255),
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
            crate::hud::rgba(255, 255, 255, 12)
        } else if hover {
            crate::hud::rgba(255, 255, 255, 30)
        } else {
            crate::hud::rgba(255, 255, 255, 20)
        };
        let edge = if active && hover {
            crate::hud::rgba(111, 243, 214, 255)
        } else {
            crate::hud::rgba(255, 255, 255, 56)
        };
        batch.fill(atlas, x, y, w, 20.0, fill);
        batch.fill(atlas, x, y, w, 1.0, edge);
        batch.fill(atlas, x, y + 19.0, w, 1.0, edge);
        batch.fill(atlas, x, y, 1.0, 20.0, edge);
        batch.fill(atlas, x + w - 1.0, y, 1.0, 20.0, edge);
        let tc = if active {
            crate::hud::rgba(255, 255, 255, 255)
        } else {
            crate::hud::rgba(145, 152, 158, 255)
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
            crate::hud::rgba(255, 255, 255, 12)
        } else if hover || dragging {
            crate::hud::rgba(255, 255, 255, 30)
        } else {
            crate::hud::rgba(255, 255, 255, 20)
        };
        let edge = if active && (hover || dragging || focused) {
            crate::hud::rgba(111, 243, 214, 255)
        } else {
            crate::hud::rgba(255, 255, 255, 56)
        };
        batch.fill(atlas, x, y, w, 20.0, fill);
        batch.fill(atlas, x, y, w, 1.0, edge);
        batch.fill(atlas, x, y + 19.0, w, 1.0, edge);
        batch.fill(atlas, x, y, 1.0, 20.0, edge);
        batch.fill(atlas, x + w - 1.0, y, 1.0, 20.0, edge);
        let track_w = (w - 8.0).max(4.0);
        let track_y = y + 14.0;
        let t = value.clamp(0.0, 1.0);
        batch.fill(atlas, x + 4.0, track_y, track_w, 2.0, crate::hud::rgba(255, 255, 255, 58));
        let filled = (t * track_w).floor();
        if filled >= 1.0 {
            batch.fill(atlas, x + 4.0, track_y, filled, 2.0, crate::hud::rgba(111, 243, 214, 255));
        }
        let knob_x = x + 4.0 + (t * track_w).floor();
        batch.fill(atlas, knob_x - 1.0, track_y - 2.0, 4.0, 6.0, crate::hud::rgba(255, 255, 255, 255));
        let tc = if active {
            crate::hud::rgba(248, 247, 255, 255)
        } else {
            crate::hud::rgba(176, 174, 196, 255)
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

/// The screen's title colour.
pub const WHITE: u32 = u32::MAX;
/// Body text: the same muted grey the descriptions use, a shade brighter.
pub fn soft() -> u32 {
    crate::hud::rgba(206, 212, 216, 255)
}
/// Text that is present but secondary: hints, unselected pages.
pub fn muted() -> u32 {
    crate::hud::rgba(138, 144, 149, 255)
}
/// The accent: aqua liquid, `111, 243, 214`.
pub const fn accent() -> u32 {
    opaque(111, 243, 214)
}
/// A `Cost`'s colour, for the cost squares of a plate's description strip.
pub fn cost_color(cost: Cost) -> u32 {
    STYLE.cost_colors[cost as usize]
}
/// A flat fill, `color` as the HUD packs them (`0xAABBGGRR`).
pub fn fill(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], color: u32) {
    let [x, y, w, h] = rect;
    batch.fill(atlas, x, y, w, h, color);
}
/// A one-pixel ring just inside `rect`, drawn as four fills.
pub fn ring(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], color: u32) {
    let [x, y, w, h] = rect;
    batch.fill(atlas, x, y, w, 1.0, color);
    batch.fill(atlas, x, y + h - 1.0, w, 1.0, color);
    batch.fill(atlas, x, y + 1.0, 1.0, h - 2.0, color);
    batch.fill(atlas, x + w - 1.0, y + 1.0, 1.0, h - 2.0, color);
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
