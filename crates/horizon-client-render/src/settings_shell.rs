//! What Volt Settings and Video Settings share: where everything on the screen is, and how it is
//! drawn. The screens (`volt_video_ui`, `volt_pages_ui`) say which settings there are and what they do. Drawing
//! and pressing read the same [`Columns`] and the same placed rows, so a press lands on what is
//! under the finger. 1.2.4's screens have the same layout and look.
use crate::{
    graphics_style as style,
    hud::{HudAtlas, HudBatch},
    lang,
    text::Text,
    ui, widgets,
};
use std::sync::atomic::{AtomicU32, Ordering};

/// How a screen shows its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Two columns of cards on the sky, each with its description, under a row of tabs with icons:
    /// Volt Settings and the screens it opens.
    Cards,
    /// One wide panel of ruled rows under a segmented bar of tabs: Video Settings.
    Panel,
}

/// The screen's parts in GUI pixels: the screen's name, the search field and Done across the
/// top; the pages' tabs under them; the open page's settings under those; and at the foot the
/// strip that describes the setting pointed at. `list_x`, `list_w`, `top` and `bottom` are the
/// list's view.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Columns {
    look: Look,
    /// The panel under the list ([`Look::Panel`] draws it), its scroller inside its right edge.
    pub(crate) plate: [f32; 4],
    pub(crate) dock: [f32; 4],
    pub(crate) list_x: f32,
    pub(crate) list_w: f32,
    pub(crate) top: f32,
    pub(crate) bottom: f32,
    /// The top bar.
    pub(crate) head: [f32; 4],
    /// The page tabs' row.
    tabs: [f32; 4],
    /// Each place in it, `[x, w]`, and how many there are.
    places: [[f32; 2]; MOST_TABS],
    places_count: usize,
    /// The row of one-press choices over the panel, where the screen has one.
    chips: Option<[f32; 4]>,
}
/// The lines of description the strip has.
const NOTE_LINES: usize = 2;
/// The height of a line of description.
const NOTE_LINE_H: f32 = 10.0;
/// The strip's first line (the name) and its description, from its top.
const DOCK_NAME_Y: f32 = 2.0;
const DOCK_NOTE_Y: f32 = 13.0;
/// A cost's square before the name: its side, how far down it sits, and the name after it.
const COST_SQUARE: f32 = 4.0;
const COST_SQUARE_Y: f32 = 4.0;
const COST_NAME_X: f32 = 8.0;
/// Between the search field and Done, and Done's width.
const FOOT_GAP: f32 = 4.0;
const FOOT_W: f32 = 46.0;
/// The width of the button beside the search field, and of a card's own small button.
const BUTTON_W: f32 = 94.0;
const EXTRA_W: f32 = 54.0;
/// The most tabs in view at once.
const MOST_TABS: usize = 16;
/// Between two tabs, a tab's room round its icon and name, and its icon's with the gap after it.
const TAB_GAP: f32 = 2.0;
const TAB_PAD: f32 = 12.0;
const TAB_ICON: f32 = 11.0;
/// A list narrower than this keeps its cards in one column.
const TWO_COLUMNS: f32 = 330.0;
/// The box of a stepped value on the panel, an arrow at each end, and how much of it steps back.
const STEPPER_W: f32 = 112.0;
const STEPPER_BACK: f32 = 26.0;

/// How wide vanilla's font draws `text`, near enough to place a tab: the tabs are laid out where no
/// font is at hand, and drawn cut to fit.
fn text_width(text: &str) -> f32 {
    text.chars()
        .map(|c| match c {
            'i' | '!' | ',' | '.' | ':' | ';' | '|' | '\'' => 2.0,
            'l' | '`' => 3.0,
            ' ' | 'I' | 't' | '[' | ']' | '"' | '(' | ')' => 4.0,
            'f' | 'k' | '<' | '>' => 5.0,
            c if (c as u32) < 0x2e80 => 6.0,
            _ => 9.0,
        })
        .sum()
}

impl Columns {
    /// The parts of a `w` by `h` screen. `chips`: with the row of one-press choices.
    pub(crate) fn laid_out((w, h): (f32, f32), look: Look, chips: bool) -> Self {
        let margin = if w >= 560.0 { 12.0 } else { 6.0 };
        let roomy = h >= 300.0;
        let gap = if roomy { 9.0 } else { 5.0 };
        let wide = w - 2.0 * margin;
        let head = [margin, if roomy { 9.0 } else { 6.0 }, wide, style::BUTTON_H];
        let dock = [margin, h - 4.0 - style::DOCK_H, wide, style::DOCK_H];
        // The settings keep the middle of a wide screen, so the sky shows on both sides.
        let across = if w >= 560.0 {
            (w * 0.76).clamp(wide.min(430.0), 620.0)
        } else {
            wide
        }
        .floor();
        let left = ((w - across) / 2.0).floor();
        let mut y = head[1] + head[3] + gap;
        let tabs = match look {
            Look::Cards => [margin, y, wide, style::TAB_H],
            Look::Panel => [left, y, across, style::TAB_H],
        };
        y += style::TAB_H + gap;
        let chips = chips.then(|| {
            let row = [left, y, across, style::CONTROL_H];
            y += style::CONTROL_H + gap;
            row
        });
        // What the panel keeps round its rows.
        let rim = match look {
            Look::Cards => 0.0,
            Look::Panel => 3.0,
        };
        let bar = style::SCROLLER_W + 3.0;
        let bottom = (dock[1] - 4.0).max(y + 48.0);
        Self {
            look,
            plate: [left, y, across, bottom - y],
            dock,
            list_x: left + rim,
            list_w: (across - 2.0 * rim - bar).max(40.0),
            top: y + rim,
            bottom: bottom - rim,
            head,
            tabs,
            places: [[tabs[0], tabs[2]]; MOST_TABS],
            places_count: 1,
            chips,
        }
    }
    /// The tabs in a row, each named with whether it has an icon: as wide as their names, in the
    /// middle, while they fit; otherwise in equal shares, as the panel's bar has them.
    pub(crate) fn with_tabs(mut self, names: &[(String, bool)]) -> Self {
        let [x, _, w, _] = self.tabs;
        let count = names.len();
        if count == 0 {
            return self;
        }
        let natural: Vec<f32> = names
            .iter()
            .map(|(name, icon)| {
                text_width(name) + TAB_PAD + if *icon { TAB_ICON } else { 0.0 }
            })
            .collect();
        let gaps = TAB_GAP * (count - 1) as f32;
        let needed = natural.iter().sum::<f32>() + gaps;
        if self.look == Look::Panel && count <= MOST_TABS && w / count as f32 >= 40.0 {
            let each = (w / count as f32).floor();
            for i in 0..count {
                let last = i + 1 == count;
                let from = x + i as f32 * each;
                self.places[i] = [from, if last { x + w - from } else { each }];
            }
            self.places_count = count;
        } else if count <= MOST_TABS && needed <= w {
            let spare = ((w - needed) / count as f32).min(8.0).floor();
            let total = needed + spare * count as f32;
            let mut at = (x + (w - total) / 2.0).floor();
            for (place, width) in self.places.iter_mut().zip(&natural) {
                *place = [at, width + spare];
                at += width + spare + TAB_GAP;
            }
            self.places_count = count;
        } else {
            let count = count.min(MOST_TABS);
            let each = (w / count as f32).floor();
            for (i, place) in self.places[..count].iter_mut().enumerate() {
                *place = [x + i as f32 * each, each - TAB_GAP];
            }
            self.places_count = count;
        }
        self
    }
    /// The search field, left of Done.
    pub(crate) fn search(&self) -> [f32; 4] {
        let w = (self.head[2] * 0.2).clamp(64.0, 128.0).floor();
        let [x, y, ..] = self.done();
        [x - FOOT_GAP - w, y, w, style::SEARCH_H]
    }
    /// The button left of the search field.
    pub(crate) fn button(&self) -> [f32; 4] {
        let [x, y, ..] = self.search();
        [x - FOOT_GAP - BUTTON_W, y, BUTTON_W, style::BUTTON_H]
    }
    /// The small button at the lower right of the card at `cell`.
    pub(crate) fn extra(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        [x + w - style::INSET - EXTRA_W, y + h - 15.0, EXTRA_W, 12.0]
    }
    /// The search field's clear button, at its right end.
    pub(crate) fn clear(&self) -> [f32; 4] {
        let [x, y, w, h] = self.search();
        [x + w - h, y, h, h]
    }
    pub(crate) fn bar_x(&self) -> f32 {
        self.list_x + self.list_w + 2.0
    }
    /// The `i`th place in the row of tabs; past the last, one with no width.
    pub(crate) fn page(&self, i: usize) -> [f32; 4] {
        let [_, y, _, h] = self.tabs;
        match self.places[..self.places_count].get(i) {
            Some([x, w]) => [*x, y, *w, h],
            None => {
                let [x, w] = self.places[self.places_count - 1];
                [x + w, y, 0.0, h]
            }
        }
    }
    /// How many places the row of tabs has.
    pub(crate) fn page_room(&self) -> usize {
        self.places_count
    }
    /// Done, at the top bar's right end.
    pub(crate) fn done(&self) -> [f32; 4] {
        let [x, y, w, h] = self.head;
        [x + w - FOOT_W, y, FOOT_W, h]
    }
    /// The `i`th of `count` one-press choices.
    pub(crate) fn chip(&self, i: usize, count: usize) -> Option<[f32; 4]> {
        let [x, y, w, h] = self.chips?;
        let gap = 7.0;
        let n = count.max(1) as f32;
        let each = ((w - gap * (n - 1.0)) / n).min(84.0).floor();
        let left = x + ((w - each * n - gap * (n - 1.0)) / 2.0).floor();
        Some([left + i as f32 * (each + gap), y, each, h])
    }
    /// The strip's width for text.
    fn note_width(&self) -> f32 {
        (self.dock[2] - 10.0).max(60.0)
    }
    /// A slider's track in the row at `cell`: `[x, width]`.
    pub(crate) fn track(&self, [x, _, w, _]: [f32; 4]) -> [f32; 2] {
        match self.look {
            Look::Cards => {
                let tw = (w * 0.4).clamp(50.0, style::CONTROL_W).floor();
                [x + w - style::INSET - tw, tw]
            }
            Look::Panel => [x + (w * 0.34).floor(), (w * 0.42).floor()],
        }
    }
    /// The slider under the pointer at `x` in the row at `cell`: on its track, or just past an end.
    pub(crate) fn on_track(&self, cell: [f32; 4], x: f32) -> bool {
        let [tx, tw] = self.track(cell);
        x >= tx - 6.0 && x <= tx + tw + 6.0
    }
    /// A slider's value for the pointer at `x`: the handle's middle follows it.
    pub(crate) fn slider_at(&self, cell: [f32; 4], x: f32) -> f32 {
        let [tx, tw] = self.track(cell);
        ((x - tx - style::HANDLE) / (tw - 2.0 * style::HANDLE)).clamp(0.0, 1.0)
    }
    /// The box of a stepped value in the panel's row at `cell`.
    fn stepper(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let bw = STEPPER_W.min(w * 0.5);
        [x + w - style::INSET - bw, y, bw, h]
    }
    /// Whether a press at `x` on a stepped value steps it back: the panel's left arrow.
    pub(crate) fn steps_back(&self, cell: [f32; 4], x: f32) -> bool {
        let [bx, ..] = self.stepper(cell);
        self.look == Look::Panel && x >= bx - 8.0 && x < bx + STEPPER_BACK
    }
}

/// One line of the list, where it is on screen: a group's name, or a setting.
#[derive(Clone, Debug)]
pub(crate) struct Placed<T> {
    pub(crate) rect: [f32; 4],
    pub(crate) line: Line<T>,
}
#[derive(Clone, Debug)]
pub(crate) enum Line<T> {
    Group(String),
    Setting(T),
}

/// The list's lines scrolled by `scroll`, and the content's height. An empty group name draws no
/// line and takes no room.
pub(crate) fn place<T>(
    cols: &Columns,
    groups: Vec<(String, Vec<T>)>,
    scroll: f32,
) -> (Vec<Placed<T>>, f32) {
    let (x, w) = (cols.list_x, cols.list_w);
    let mut out = Vec::new();
    let mut y = 0.0;
    let mut content: f32 = 0.0;
    let mut put = |rect: [f32; 4], line: Line<T>| {
        content = content.max(rect[1] + rect[3]);
        let rect = [rect[0], cols.top + rect[1] - scroll, rect[2], rect[3]];
        out.push(Placed { rect, line });
    };
    for (name, rows) in groups {
        if !name.is_empty() {
            put([x, y, w, style::GROUP_ROW], Line::Group(name));
            y += style::GROUP_ROW;
        }
        if cols.look == Look::Panel {
            for row in rows {
                put([x, y, w, style::ROW], Line::Setting(row));
                y += style::ROW;
            }
        } else {
            // A card waits at the left for the one beside it.
            let across = if w >= TWO_COLUMNS { 2 } else { 1 };
            let each = match across {
                2 => ((w - style::CARD_GAP) / 2.0).floor(),
                _ => w,
            };
            let lines = rows.len().div_ceil(across);
            for (i, row) in rows.into_iter().enumerate() {
                let left = if i % across == 0 { x } else { x + w - each };
                let down = (i / across) as f32 * (style::CARD_H + style::CARD_GAP);
                put([left, y + down, each, style::CARD_H], Line::Setting(row));
            }
            y += lines as f32 * (style::CARD_H + style::CARD_GAP);
        }
        y += style::GROUP_GAP;
    }
    (out, content)
}

/// The floating button's rectangle in GUI pixels as it was last drawn over a screen, as
/// `f32` bits. [`mark`] takes it, so it lasts only while the button keeps being drawn.
static BUTTON: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];

/// Says where a button floats over the screens, so that their name starts beside it.
pub fn keep_clear(rect: [f32; 4]) {
    for (kept, v) in BUTTON.iter().zip(rect) {
        kept.store(v.to_bits(), Ordering::Relaxed);
    }
}

/// How far right the name in the top bar `head` starts to clear `button`: nothing while the
/// button is off the bar's left end.
fn clear_of([x, y, w, h]: [f32; 4], [bx, by, bw, bh]: [f32; 4]) -> f32 {
    let beside = bx + bw + 6.0 - x;
    let on_bar = bw > 0.0 && by < y + h && by + bh > y;
    if on_bar && bx < x + w * 0.25 && beside > 0.0 { beside.ceil() } else { 0.0 }
}

/// The screen's name at the top left: large on Video Settings, where it has the room.
pub(crate) fn mark(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cols: &Columns,
    title: &str,
    room: f32,
) {
    let [x, y, _, h] = cols.head;
    let button = BUTTON.each_ref().map(|v| f32::from_bits(v.swap(0, Ordering::Relaxed)));
    let aside = clear_of(cols.head, button);
    let (x, room) = (x + aside, room - aside);
    let wide = atlas.font.width(title);
    if cols.look == Look::Panel && wide * 2.0 <= room {
        let title = Text::literal(title);
        let at = y + ((h - 16.0) / 2.0).floor();
        ui::text_scaled(batch, atlas, &title, x, at, 2.0, style::WHITE);
        return;
    }
    let title = Text::literal(style::fit(atlas, title, room));
    let at = y + ((h - 8.0) / 2.0).floor();
    batch.text_styled(atlas, &title, x, at, style::WHITE, true);
}

/// A page's tab: its icon and name, on a lavender pill while it is the open page.
pub(crate) fn page_tab(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: [f32; 4],
    name: &str,
    icon: Option<&'static [u8; 8]>,
    (open, focused): (bool, bool),
    cursor: (f32, f32),
) {
    let [px, py, pw, ph] = rect;
    let hover = ui::hovered(cursor, px, py, pw, ph);
    widgets::record_as(name, rect, true, widgets::Kind::Tab(open));
    widgets::target_as(rect, widgets::Kind::Tab(open));
    widgets::narratable(|| {
        widgets::Narratable::button(name.to_owned(), rect, true)
            .hovered(hover)
            .focused(focused)
    });
    widgets::widget_cursor(hover, true);
    if open {
        style::soft_rect(batch, atlas, rect, style::open());
    } else if hover {
        style::soft_rect(batch, atlas, rect, style::hover());
    }
    let color = if open || hover { style::WHITE } else { style::soft() };
    let icon_w = if icon.is_some() { TAB_ICON } else { 0.0 };
    let fitted = style::fit(atlas, name, (pw - icon_w - 4.0).max(8.0));
    let drawn_w = icon_w + atlas.font.width(&fitted);
    let left = px + ((pw - drawn_w) / 2.0).floor().max(2.0);
    let ty = py + ((ph - 8.0) / 2.0).floor();
    if let Some(icon) = icon {
        let color = if open { color } else { style::accent() };
        style::icon(batch, atlas, [left, ty], icon, color);
    }
    batch.text_styled(atlas, &Text::literal(fitted), left + icon_w, ty, color, true);
    if focused {
        style::soft_ring(batch, atlas, rect, style::WHITE);
    }
}

/// The row the tabs stand on: a glowing line under the cards' tabs, the panel's one bar.
pub(crate) fn tab_bar(batch: &mut HudBatch, atlas: &HudAtlas, cols: &Columns, open: Option<usize>) {
    let [x, y, w, h] = cols.tabs;
    match cols.look {
        Look::Panel => {
            style::panel(batch, atlas, cols.tabs);
            for i in 1..cols.page_room() {
                let [tx, ..] = cols.page(i);
                style::fill(batch, atlas, [tx, y + 1.0, 1.0, h - 2.0], style::edge());
            }
        }
        Look::Cards => {
            style::fill(batch, atlas, [x, y + h, w, 1.0], style::faded(style::open(), 0.45));
            if let Some(i) = open {
                let [tx, _, tw, _] = cols.page(i);
                let glow = style::open();
                style::fill(batch, atlas, [tx, y + h, tw, 1.0], glow);
                batch.fill_gradient(
                    atlas,
                    (tx, y + h + 1.0, tw, 4.0),
                    style::faded(glow, 0.45),
                    style::faded(glow, 0.0),
                );
            }
        }
    }
}

/// Puts the edit box where the search field draws it.
pub(crate) fn place_search(search: &mut ui::EditBox, cols: &Columns) {
    let [x, y, _, h] = cols.search();
    search.bordered = false;
    (search.x, search.y) = (x + 17.0, y + ((h - 8.0) / 2.0).floor());
    search.width = (cols.clear()[0] - search.x).max(8.0);
    search.height = 10.0;
}

/// The search field, with its hint or clear button.
pub(crate) fn search_field(
    search: &mut ui::EditBox,
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cols: &Columns,
    cursor: (f32, f32),
    focused: bool,
) {
    let rect = cols.search();
    let [x, y, w, h] = rect;
    style::well(batch, atlas, rect, focused);
    widgets::target_as(rect, widgets::Kind::Field);
    widgets::widget_cursor(ui::hovered(cursor, x, y, w, h), true);
    let ty = y + ((h - 8.0) / 2.0).floor();
    style::magnifier(batch, atlas, [x + 5.0, ty], style::soft());
    place_search(search, cols);
    search.focused = focused;
    search.text_color = style::WHITE;
    search.draw(batch, atlas, None);
    if search.value.is_empty() && !focused {
        let hint = style::fit(atlas, &lang::get("Search options"), w - 22.0);
        batch.text_styled(atlas, &Text::literal(hint), search.x, ty, style::muted(), true);
    }
    if !search.value.is_empty() {
        let [cx, cy, cw, ch] = cols.clear();
        let hover = ui::hovered(cursor, cx, cy, cw, ch);
        let color = if hover { style::WHITE } else { style::muted() };
        ui::centered_text(batch, atlas, &Text::literal("×"), cx, ty, cw, color);
    }
}

/// What a row's setting is worked with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Control {
    /// Nothing but the press: it opens something.
    Press,
    Switch(bool),
    Slider(f32),
    /// A value a press steps on.
    Choice,
    /// A key, and whether it waits for one.
    Key(bool),
}

/// A setting's row as the screen reads it.
pub(crate) struct RowView<'a> {
    pub(crate) name: &'a str,
    pub(crate) value: &'a str,
    /// What it does, on its card.
    pub(crate) about: &'a str,
    pub(crate) control: Control,
    /// Can be used now.
    pub(crate) live: bool,
    pub(crate) hover: bool,
    pub(crate) focused: bool,
    /// Its slider is being dragged.
    pub(crate) held: bool,
    /// Has a small button of its own at the lower right.
    pub(crate) extra: bool,
}

/// A setting at `cell`: a card with its name and value over what it does, or a ruled row of the
/// panel, its name at the left and its control at the right.
pub(crate) fn row(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cols: &Columns,
    cell: [f32; 4],
    view: &RowView,
) {
    let &RowView { name, value, about, control, live, hover, focused, held, extra } = view;
    let [tx, tw] = cols.track(cell);
    let kind = match control {
        Control::Slider(value) => widgets::Kind::Slider {
            value,
            track: [tx + style::HANDLE, tw - 2.0 * style::HANDLE],
        },
        _ => widgets::Kind::Button,
    };
    let label = match value {
        "" => name.to_owned(),
        value => format!("{name}: {value}"),
    };
    widgets::record_as(name, cell, live, kind);
    if live {
        widgets::target_as(cell, kind);
    }
    widgets::narratable(|| {
        match control {
            Control::Slider(_) => widgets::Narratable::slider(label.clone(), cell, live),
            _ => widgets::Narratable::button(label.clone(), cell, live),
        }
        .hovered(hover)
        .focused(focused)
    });
    widgets::widget_cursor(hover && live, live);
    let [x, y, w, h] = cell;
    let (left, right) = (x + style::INSET, x + w - style::INSET);
    let lit = live && (hover || focused || held);
    let paint = (lit, live, 1.0);
    let ink = |color| if live { color } else { style::muted() };
    let write = |batch: &mut HudBatch, text: &str, x: f32, y: f32, color: u32| {
        batch.text_styled(atlas, &Text::literal(text), x, y, color, true);
    };
    // A value gives way to its name on a narrow card.
    let value = style::fit(atlas, value, (w * 0.55).floor());
    let vw = atlas.font.width(&value);
    let card = cols.look == Look::Cards;
    if card {
        let face = if lit { style::hover() } else { style::card() };
        style::soft_rect(batch, atlas, cell, face);
    } else {
        if lit {
            let inner = [x + 1.0, y + 1.0, w - 2.0, h - 3.0];
            style::soft_rect(batch, atlas, inner, style::hover());
        }
        let rule = [x + 4.0, y + h - 1.0, w - 8.0, 1.0];
        style::fill(batch, atlas, rule, style::row_rule());
    }
    // A card with nothing to say under its name has the name in its middle.
    let bare = about.is_empty() && !matches!(control, Control::Slider(_));
    let ty = match (card, bare) {
        (true, false) => y + 7.0,
        _ => y + ((h - 8.0) / 2.0).floor(),
    };
    // Where the control begins: the name ends before it.
    let end = match control {
        Control::Switch(on) => {
            let (top, wide) = if card { (ty - 1.0, 20.0) } else { (ty - 2.0, 24.0) };
            style::toggle(batch, atlas, [right, top], on, !card, paint);
            right - wide
        }
        Control::Slider(position) => {
            let at = if card { y + 22.0 } else { y + ((h - 4.0) / 2.0).floor() };
            let paint = (held, live, 1.0);
            style::track(batch, atlas, [tx, at, tw], position, !card, paint);
            write(batch, &value, right - vw, ty, ink(style::value()));
            if card { right - vw } else { tx }
        }
        Control::Choice if card => {
            let chip = [right - 12.0, ty - 2.0, 12.0, 12.0];
            style::arrow_chip(batch, atlas, chip, paint);
            write(batch, &value, right - 17.0 - vw, ty, ink(style::value()));
            right - 17.0 - vw
        }
        Control::Choice => {
            let [bx, _, bw, _] = cols.stepper(cell);
            let color = ink(style::accent());
            let ay = y + ((h - 8.0) / 2.0).floor();
            style::arrow(batch, atlas, [bx, ay], false, color);
            style::arrow(batch, atlas, [bx + bw - 4.0, ay], true, color);
            let value = style::fit(atlas, &value, bw - 16.0);
            let vw = atlas.font.width(&value);
            let at = bx + ((bw - vw) / 2.0).floor();
            write(batch, &value, at, ty, ink(style::value()));
            bx
        }
        Control::Key(waiting) => {
            let chip = [right - vw - 12.0, ty - 3.0, vw + 12.0, 14.0];
            let edge = if waiting { style::accent() } else { style::edge() };
            style::soft_rect(batch, atlas, chip, style::sheet());
            style::soft_ring(batch, atlas, chip, edge);
            write(batch, &value, chip[0] + 6.0, ty, ink(style::value()));
            chip[0]
        }
        Control::Press => {
            let chip = [right - 12.0, y + ((h - 12.0) / 2.0).floor(), 12.0, 12.0];
            style::arrow_chip(batch, atlas, chip, paint);
            chip[0]
        }
    };
    // The name, cut short before the control where a translation runs long.
    let shown = style::fit(atlas, name, (end - 6.0 - left).max(12.0));
    write(batch, &shown, left, ty, ink(style::WHITE));
    if card && !about.is_empty() {
        let until = match control {
            Control::Slider(_) => tx - 6.0,
            Control::Press => end - 6.0,
            _ if extra => cols.extra(cell)[0] - 6.0,
            _ => right,
        };
        let shown = style::fit(atlas, about, (until - left).max(12.0));
        let color = ink(style::soft());
        write(batch, &shown, left, y + 19.0, color);
    }
    if focused {
        style::soft_ring(batch, atlas, cell, style::WHITE);
    }
}

/// The list's thin scroller, sized as `ui::Scroll` drags it.
pub(crate) fn scroller(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cols: &Columns,
    content: f32,
    scroll: f32,
) {
    let Some((y, bar)) = ui::scrollbar_thumb(cols.top, cols.bottom, content, scroll) else {
        return;
    };
    let (x, w) = (cols.bar_x(), style::SCROLLER_W);
    let track = [x, cols.top, w, cols.bottom - cols.top];
    style::scroller(batch, atlas, track, [x, y, w, bar]);
}

/// The strip: a setting's name, its cost's square before it, and what it does.
pub(crate) fn dock(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cols: &Columns,
    name: &str,
    about: &str,
    cost: Option<style::Cost>,
) {
    let [x, y, ..] = cols.dock;
    let mut said = name.to_owned();
    let (mut at, mut color) = (x, style::accent());
    if let Some(cost) = cost {
        color = style::cost_color(cost);
        let square = [x, y + DOCK_NAME_Y + COST_SQUARE_Y - 2.0, COST_SQUARE, COST_SQUARE];
        style::fill(batch, atlas, square, color);
        at += COST_NAME_X;
        said = format!("{name} · {}", lang::get(cost.label()));
    }
    let said = style::fit(atlas, &said, cols.note_width());
    batch.text_styled(atlas, &Text::literal(said), at, y + DOCK_NAME_Y, color, true);
    let lines = atlas.font.split(&Text::literal(about), cols.note_width());
    for (i, line) in lines.iter().take(NOTE_LINES).enumerate() {
        let ty = y + DOCK_NOTE_Y + i as f32 * NOTE_LINE_H;
        batch.text_styled(atlas, line, x, ty, style::soft(), true);
    }
}

/// Done, or a one-press choice under the tabs.
pub(crate) fn foot_button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: [f32; 4],
    label: &str,
    cursor: (f32, f32),
    focused: bool,
    tone: style::Tone,
) {
    let [x, y, w, h] = rect;
    let hover = ui::hovered(cursor, x, y, w, h);
    widgets::record(label, rect, true);
    widgets::target(rect);
    widgets::narratable(|| {
        widgets::Narratable::button(label.to_owned(), rect, true)
            .hovered(hover)
            .focused(focused)
    });
    widgets::widget_cursor(hover, true);
    style::sheet_button(batch, atlas, rect, label, hover || focused, tone);
    if focused {
        style::soft_ring(batch, atlas, rect, style::WHITE);
    }
}

/// What the keyboard is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus<T, K> {
    Search,
    Tab(T),
    /// A one-press choice under the tabs.
    Chip(usize),
    Item(K),
    /// The button beside the search field.
    Button,
    Done,
}

/// A setting as the list shows it.
#[derive(Clone, Debug)]
pub(crate) struct Entry<K> {
    pub(crate) key: K,
    pub(crate) name: String,
    pub(crate) value: String,
    /// What it does, or why it can't be used now.
    pub(crate) about: String,
    pub(crate) control: Control,
    pub(crate) live: bool,
    pub(crate) cost: Option<style::Cost>,
    /// The button at its card's lower right, by name: a mod's own settings.
    pub(crate) extra: Option<String>,
}

/// A tab: which it is, its name and its icon.
pub(crate) type Tab<T> = (T, String, Option<&'static [u8; 8]>);
/// A group's name and its settings; no name, no line for it.
pub(crate) type Group<K> = (String, Vec<Entry<K>>);

/// Everything a screen shows, read from the settings when it is drawn or pressed.
pub(crate) struct Frame<T, K> {
    pub(crate) look: Look,
    pub(crate) sky: &'static str,
    pub(crate) title: String,
    pub(crate) tabs: Vec<Tab<T>>,
    pub(crate) chips: Vec<(String, bool)>,
    pub(crate) button: Option<String>,
    pub(crate) groups: Vec<Group<K>>,
    /// Said in the list's place when nothing is in it.
    pub(crate) empty: String,
}
impl<T, K> Frame<T, K> {
    pub(crate) fn columns(&self, size: (f32, f32)) -> Columns {
        let names: Vec<_> = self.tabs.iter().map(|(_, name, icon)| (name.clone(), icon.is_some())).collect();
        Columns::laid_out(size, self.look, !self.chips.is_empty()).with_tabs(&names)
    }
    /// The list's lines scrolled by `scroll`, and the content's height.
    pub(crate) fn placed(&self, cols: &Columns, scroll: f32) -> (Vec<Placed<&Entry<K>>>, f32) {
        let groups = self.groups.iter();
        let groups = groups.map(|(name, rows)| (name.clone(), rows.iter().collect()));
        place(cols, groups.collect(), scroll)
    }
}

/// What a press lands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Press<T, K> {
    Nothing,
    Search,
    Tab(T),
    Chip(usize),
    Button,
    Done,
    Item(K, Part),
}
/// The part of a setting's row it lands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Part {
    Row,
    /// Steps the value back.
    Back,
    /// The slider, moved to here.
    Slide(f32),
    /// Its own small button.
    Extra,
}
/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Key<T, K> {
    /// Nothing here: the key is the screen's owner's.
    Pass,
    /// It typed or moved the focus.
    Taken,
    /// As a press.
    Press(Press<T, K>),
    /// Moves the setting's value on or back.
    Step(K, bool),
}

/// A screen's own state: the open tab, how far its list is scrolled, and what is held.
#[derive(Clone, Debug)]
pub struct List<T, K> {
    pub tab: T,
    pub scroll: ui::Scroll,
    pub focus: Option<Focus<T, K>>,
    /// The setting the strip describes while none is pointed at.
    pub inspected: Option<K>,
    dragging: Option<K>,
}
impl<T: Default, K> Default for List<T, K> {
    fn default() -> Self {
        Self {
            tab: T::default(),
            scroll: ui::Scroll::default(),
            focus: None,
            inspected: None,
            dragging: None,
        }
    }
}
impl<T: Copy + PartialEq + Default, K: Copy + PartialEq> List<T, K> {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn reset_scroll(&mut self) {
        self.scroll.amount = 0.0;
    }
    /// Lets go of the scroller or the slider; whether a slider was held.
    pub fn release(&mut self) -> bool {
        self.scroll.release();
        self.dragging.take().is_some()
    }
    pub fn select_tab(&mut self, tab: T) {
        if self.tab != tab {
            *self = Self { tab, focus: self.focus, ..Self::default() };
        }
    }
    /// The lines where they are on screen, the scroll kept within them, and their height.
    fn lines<'a>(
        &mut self,
        frame: &'a Frame<T, K>,
        cols: &Columns,
    ) -> (Vec<Placed<&'a Entry<K>>>, f32) {
        let (_, content) = frame.placed(cols, 0.0);
        self.scroll.clamp(cols.top, cols.bottom, content);
        frame.placed(cols, self.scroll.amount)
    }

    pub(crate) fn draw_frame(
        &mut self,
        frame: &Frame<T, K>,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
        search: &mut ui::EditBox,
    ) {
        let cols = frame.columns((batch.width, batch.height));
        style::sky(batch, atlas, frame.sky);
        let beside = match frame.button {
            Some(_) => cols.button()[0],
            None => cols.search()[0],
        };
        mark(batch, atlas, &cols, &frame.title, beside - cols.head[0] - 8.0);
        if let Some(name) = &frame.button {
            let focused = self.focus == Some(Focus::Button);
            let tone = style::Tone::Plain;
            foot_button(batch, atlas, cols.button(), name, cursor, focused, tone);
        }
        let typing = self.focus == Some(Focus::Search) || search.focused;
        search_field(search, batch, atlas, &cols, cursor, typing);
        let done = Text::tr("gui.done", &[]).plain();
        let (focused, tone) = (self.focus == Some(Focus::Done), style::Tone::Primary);
        foot_button(batch, atlas, cols.done(), &done, cursor, focused, tone);

        // Searching looks through every tab, so none is the open one.
        let searching = !search.value.trim().is_empty();
        let open = frame.tabs.iter().position(|(tab, ..)| !searching && *tab == self.tab);
        tab_bar(batch, atlas, &cols, open);
        for (i, (tab, name, icon)) in frame.tabs.iter().enumerate() {
            let state = (open == Some(i), self.focus == Some(Focus::Tab(*tab)));
            page_tab(batch, atlas, cols.page(i), name, *icon, state, cursor);
        }
        for (i, (name, chosen)) in frame.chips.iter().enumerate() {
            let Some(rect) = cols.chip(i, frame.chips.len()) else {
                continue;
            };
            let tone = if *chosen { style::Tone::Chosen } else { style::Tone::Plain };
            let focused = self.focus == Some(Focus::Chip(i));
            foot_button(batch, atlas, rect, name, cursor, focused, tone);
        }

        let (lines, content) = self.lines(frame, &cols);
        if cols.look == Look::Panel {
            style::panel(batch, atlas, cols.plate);
        }
        let (from, targets) = (batch.vertices.len(), widgets::targets_mark());
        let in_list = cursor.1 >= cols.top && cursor.1 < cols.bottom;
        let mut pointed = None;
        for Placed { rect, line } in &lines {
            let [x, y, w, h] = *rect;
            if y + h <= cols.top || y >= cols.bottom {
                continue;
            }
            let entry = match line {
                Line::Group(name) => {
                    let name = style::fit(atlas, name, w - 4.0);
                    let color = style::accent();
                    batch.text_styled(atlas, &Text::literal(name), x + 2.0, y + 2.0, color, true);
                    continue;
                }
                Line::Setting(entry) => entry,
            };
            let hover = in_list && ui::hovered(cursor, x, y, w, h);
            if hover {
                pointed = Some(entry.key);
            }
            let view = RowView {
                name: &entry.name,
                value: &entry.value,
                about: &entry.about,
                control: entry.control,
                live: entry.live,
                hover,
                focused: self.focus == Some(Focus::Item(entry.key)),
                held: self.dragging == Some(entry.key),
                extra: entry.extra.is_some(),
            };
            row(batch, atlas, &cols, *rect, &view);
            if let Some(name) = &entry.extra {
                let rect = cols.extra(*rect);
                let near = if in_list { cursor } else { (-1.0, -1.0) };
                foot_button(batch, atlas, rect, name, near, false, style::Tone::Plain);
            }
        }
        batch.clip_since(from, cols.list_x, cols.top, cols.list_x + cols.list_w, cols.bottom);
        widgets::clip_targets(targets, cols.top, cols.bottom);
        if lines.is_empty() {
            let (x, w) = (cols.list_x + 8.0, cols.list_w - 16.0);
            let middle = ((cols.top + cols.bottom) / 2.0).floor();
            for (i, line) in atlas.font.split(&Text::literal(&frame.empty), w).iter().enumerate() {
                let y = middle - 10.0 + i as f32 * 10.0;
                ui::centered_text(batch, atlas, line, x, y, w, style::soft());
            }
        }
        scroller(batch, atlas, &cols, content, self.scroll.amount);

        if pointed.is_some() {
            self.inspected = pointed;
        }
        let focused = match self.focus {
            Some(Focus::Item(key)) => Some(key),
            _ => None,
        };
        let entries = || frame.groups.iter().flat_map(|(_, rows)| rows);
        let find = |key: Option<K>| entries().find(|e| Some(e.key) == key);
        let said = find(pointed.or(focused)).or_else(|| find(self.inspected));
        if let Some(entry) = said.or_else(|| entries().next()) {
            dock(batch, atlas, &cols, &entry.name, &entry.about, entry.cost);
        }
    }

    pub(crate) fn press(
        &mut self,
        frame: &Frame<T, K>,
        atlas: &HudAtlas,
        pos: (f32, f32),
        size: (f32, f32),
        right: bool,
        search: &mut ui::EditBox,
    ) -> Press<T, K> {
        let cols = frame.columns(size);
        let on = |[x, y, w, h]: [f32; 4]| ui::hovered(pos, x, y, w, h);
        self.dragging = None;
        if !right {
            search.focused = on(cols.search());
            if search.focused {
                if !search.value.is_empty() && on(cols.clear()) {
                    search.set_value("");
                    self.reset_scroll();
                }
                place_search(search, &cols);
                search.click(atlas, pos.0, false, false);
                self.focus = Some(Focus::Search);
                return Press::Search;
            }
            self.focus = None;
            for (i, (tab, ..)) in frame.tabs.iter().enumerate() {
                if on(cols.page(i)) {
                    return self.open(*tab, search);
                }
            }
            let chips = frame.chips.len();
            if let Some(i) = (0..chips).find(|i| cols.chip(*i, chips).is_some_and(on)) {
                return Press::Chip(i);
            }
            if frame.button.is_some() && on(cols.button()) {
                return Press::Button;
            }
            if on(cols.done()) {
                return Press::Done;
            }
        }
        let (lines, content) = self.lines(frame, &cols);
        let (top, bottom) = (cols.top, cols.bottom);
        if !right && self.scroll.press(pos, cols.bar_x(), top, bottom, content) {
            return Press::Nothing;
        }
        if pos.1 < top || pos.1 >= bottom {
            return Press::Nothing;
        }
        for Placed { rect, line } in &lines {
            let Line::Setting(entry) = line else {
                continue;
            };
            if !on(*rect) {
                continue;
            }
            let key = entry.key;
            self.inspected = Some(key);
            if entry.extra.is_some() && on(cols.extra(*rect)) {
                return Press::Item(key, Part::Extra);
            }
            if !entry.live {
                return Press::Nothing;
            }
            let part = match entry.control {
                Control::Slider(_) if !right && cols.on_track(*rect, pos.0) => {
                    self.dragging = Some(key);
                    Part::Slide(cols.slider_at(*rect, pos.0))
                }
                // Beside its track a slider is only looked at.
                Control::Slider(_) => return Press::Nothing,
                Control::Choice if right || cols.steps_back(*rect, pos.0) => Part::Back,
                Control::Press | Control::Key(_) if right => return Press::Nothing,
                _ => Part::Row,
            };
            return Press::Item(key, part);
        }
        Press::Nothing
    }

    /// Opens `tab`, ending a search.
    fn open(&mut self, tab: T, search: &mut ui::EditBox) -> Press<T, K> {
        if !search.value.is_empty() {
            search.set_value("");
            self.reset_scroll();
        }
        self.select_tab(tab);
        Press::Tab(tab)
    }

    /// The pointer moved while down: the scroller follows it, or the held slider, whose new
    /// position this gives.
    pub(crate) fn drag(
        &mut self,
        frame: &Frame<T, K>,
        pos: (f32, f32),
        size: (f32, f32),
    ) -> Option<(K, f32)> {
        let cols = frame.columns(size);
        let (lines, content) = self.lines(frame, &cols);
        if self.scroll.held() {
            self.scroll.drag(pos.1, cols.top, cols.bottom, content);
            return None;
        }
        let key = self.dragging?;
        lines.iter().find_map(|placed| match &placed.line {
            Line::Setting(entry) if entry.key == key => {
                Some((key, cols.slider_at(placed.rect, pos.0)))
            }
            _ => None,
        })
    }

    pub(crate) fn wheel_list(&mut self, frame: &Frame<T, K>, size: (f32, f32), amount: f32) {
        let cols = frame.columns(size);
        let (_, content) = self.lines(frame, &cols);
        self.scroll.wheel(amount, 20.0, cols.top, cols.bottom, content);
    }
    /// The setting whose stepped value the wheel at `cursor` turns: the one under the keyboard,
    /// or the one whose value is pointed at. Elsewhere on a row the wheel scrolls the list.
    pub(crate) fn wheel_target(
        &mut self,
        frame: &Frame<T, K>,
        cursor: (f32, f32),
        size: (f32, f32),
    ) -> Option<K> {
        let cols = frame.columns(size);
        let (lines, _) = self.lines(frame, &cols);
        let in_list = cursor.1 >= cols.top && cursor.1 < cols.bottom;
        lines.iter().find_map(|placed| {
            let Line::Setting(entry) = &placed.line else {
                return None;
            };
            let focused = self.focus == Some(Focus::Item(entry.key));
            let [x, y, w, h] = cols.stepper(placed.rect);
            let pointed = in_list
                && entry.control == Control::Choice
                && ui::hovered(cursor, x, y, w, h);
            (entry.live && (focused || pointed)).then_some(entry.key)
        })
    }

    pub(crate) fn key_press(
        &mut self,
        frame: &Frame<T, K>,
        key: winit::keyboard::KeyCode,
        text: Option<&str>,
        shift: bool,
        size: (f32, f32),
        search: &mut ui::EditBox,
    ) -> Key<T, K> {
        use winit::keyboard::KeyCode as Code;
        let enter = matches!(key, Code::Enter | Code::NumpadEnter);
        let moves = matches!(key, Code::Tab | Code::ArrowDown | Code::ArrowUp);
        if key == Code::Escape {
            return Key::Press(Press::Done);
        }
        if (self.focus == Some(Focus::Search) || search.focused) && !moves && !enter {
            let before = search.value.clone();
            if !search.key(key, false, shift)
                && let Some(text) = text
            {
                let typed: String = text.chars().filter(|c| !c.is_control()).collect();
                if !typed.is_empty() {
                    search.insert_text(&typed);
                }
            }
            if search.value != before {
                self.reset_scroll();
            }
            return Key::Taken;
        }
        let cols = frame.columns(size);
        let (lines, content) = self.lines(frame, &cols);
        let rows: Vec<([f32; 4], &Entry<_>)> = lines
            .iter()
            .filter_map(|placed| match &placed.line {
                Line::Setting(entry) if entry.live => Some((placed.rect, *entry)),
                _ => None,
            })
            .collect();
        let current = match self.focus {
            Some(Focus::Item(item)) => rows.iter().position(|(_, e)| e.key == item),
            _ => None,
        };
        if moves {
            let next = if key == Code::Tab {
                // Everything in reading order, the settings last.
                let mut stops = vec![Focus::Search];
                stops.extend(frame.button.is_some().then_some(Focus::Button));
                stops.push(Focus::Done);
                stops.extend(frame.tabs.iter().map(|(tab, ..)| Focus::Tab(*tab)));
                stops.extend((0..frame.chips.len()).map(Focus::Chip));
                stops.extend(rows.iter().map(|(_, e)| Focus::Item(e.key)));
                let at = stops.iter().position(|stop| Some(*stop) == self.focus);
                let count = stops.len();
                stops[match (at, shift) {
                    (Some(at), false) => (at + 1) % count,
                    (Some(at), true) => (at + count - 1) % count,
                    (None, false) => 0,
                    (None, true) => count - 1,
                }]
            } else {
                // A line at a time, keeping to the card's column.
                let down = key == Code::ArrowDown;
                let to = match current.map(|i| rows[i].0) {
                    Some([x, y, ..]) if down => rows
                        .iter()
                        .position(|(r, _)| r[1] > y && r[0] == x)
                        .or_else(|| rows.iter().position(|(r, _)| r[1] > y)),
                    Some([x, y, ..]) => rows
                        .iter()
                        .rposition(|(r, _)| r[1] < y && r[0] == x)
                        .or_else(|| rows.iter().rposition(|(r, _)| r[1] < y)),
                    None if down => (!rows.is_empty()).then_some(0),
                    None => rows.len().checked_sub(1),
                };
                match to {
                    Some(i) => Focus::Item(rows[i].1.key),
                    None if down => return Key::Taken,
                    None => Focus::Tab(self.tab),
                }
            };
            self.focus = Some(next);
            search.focused = next == Focus::Search;
            if let Focus::Item(item) = next {
                self.inspected = Some(item);
                let rect = rows.iter().find(|(_, e)| e.key == item).map(|(r, _)| *r);
                if let Some([_, y, _, h]) = rect {
                    let over = (cols.top + 4.0 - y).max(0.0);
                    let under = (y + h + 4.0 - cols.bottom).max(0.0);
                    self.scroll.amount += under - over;
                    self.scroll.clamp(cols.top, cols.bottom, content);
                }
            }
            return Key::Taken;
        }
        let entry = current.map(|i| rows[i].1);
        if matches!(key, Code::ArrowLeft | Code::ArrowRight) {
            let steps = |e: &&Entry<_>| !matches!(e.control, Control::Press | Control::Key(_));
            return match entry.filter(steps) {
                Some(entry) => Key::Step(entry.key, key == Code::ArrowRight),
                None => Key::Pass,
            };
        }
        if enter || key == Code::Space {
            return match self.focus {
                Some(Focus::Done) => Key::Press(Press::Done),
                Some(Focus::Button) => Key::Press(Press::Button),
                Some(Focus::Chip(i)) => Key::Press(Press::Chip(i)),
                Some(Focus::Tab(tab)) => Key::Press(self.open(tab, search)),
                Some(Focus::Item(_)) => match entry {
                    Some(e) if !matches!(e.control, Control::Slider(_)) => {
                        let back = shift && e.control == Control::Choice;
                        let part = if back { Part::Back } else { Part::Row };
                        Key::Press(Press::Item(e.key, part))
                    }
                    _ => Key::Taken,
                },
                _ => Key::Pass,
            };
        }
        Key::Pass
    }

    /// Where the setting's row is, and the part of it a press works: a slider's track, or a
    /// stepped value's box.
    #[cfg(test)]
    pub(crate) fn cell(
        &mut self,
        frame: &Frame<T, K>,
        size: (f32, f32),
        key: K,
    ) -> Option<([f32; 4], [f32; 4])> {
        let cols = frame.columns(size);
        let (lines, _) = self.lines(frame, &cols);
        lines.iter().find_map(|placed| match &placed.line {
            Line::Setting(entry) if entry.key == key => {
                let [_, y, _, h] = placed.rect;
                let [x, w] = cols.track(placed.rect);
                let part = match entry.control {
                    Control::Slider(_) => {
                        [x + style::HANDLE, y, w - 2.0 * style::HANDLE, h]
                    }
                    _ => cols.stepper(placed.rect),
                };
                Some((placed.rect, part))
            }
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_keep_clear_of_each_other() {
        for size in [(320.0, 240.0), (427.0, 240.0), (600.0, 270.0), (960.0, 540.0)] {
            for look in [Look::Cards, Look::Panel] {
                let names: Vec<_> = (0..8).map(|i| (format!("Settings {i}"), true)).collect();
                let cols = Columns::laid_out(size, look, look == Look::Panel).with_tabs(&names);
                let below = |a: [f32; 4], b: f32| assert!(a[1] + a[3] <= b, "{look:?} {size:?}");
                below(cols.head, cols.page(0)[1]);
                below(cols.page(0), cols.top);
                assert!(cols.bottom <= cols.dock[1] && cols.bottom - cols.top >= 40.0);
                assert!(cols.dock[1] + cols.dock[3] <= size.1);
                let last = cols.page(cols.page_room() - 1);
                assert!(last[0] + last[2] <= size.0);
                assert!(cols.bar_x() + style::SCROLLER_W <= size.0);
            }
        }
    }

    #[test]
    fn the_name_starts_beside_a_button_floating_over_it() {
        let head = [6.0, 6.0, 522.0, 18.0];
        assert_eq!(clear_of(head, [0.0; 4]), 0.0, "none is drawn");
        assert_eq!(clear_of(head, [10.0, 7.0, 30.0, 24.0]), 40.0);
        assert_eq!(clear_of(head, [10.0, 120.0, 30.0, 24.0]), 0.0, "below the bar");
        assert_eq!(clear_of(head, [230.0, 7.0, 30.0, 24.0]), 0.0, "past the name");
    }

    #[test]
    fn cards_stand_two_to_a_line_and_rows_one() {
        let rows = || vec![("Group".to_owned(), vec![0, 1, 2])];
        let cols = Columns::laid_out((600.0, 270.0), Look::Cards, false);
        let (placed, _) = place(&cols, rows(), 0.0);
        assert_eq!(placed[1].rect[1], placed[2].rect[1]);
        assert!(placed[1].rect[0] + placed[1].rect[2] <= placed[2].rect[0]);
        assert!(placed[3].rect[1] >= placed[1].rect[1] + style::CARD_H);
        let cols = Columns::laid_out((600.0, 270.0), Look::Panel, true);
        let (placed, _) = place(&cols, rows(), 10.0);
        assert_eq!(placed[0].rect[1], cols.top - 10.0);
        assert_eq!(placed[2].rect[1] - placed[1].rect[1], style::ROW);
    }
}
