//! The frame that Horizon's settings screens share: the mark and the screen's name, the search
//! field, the page list down the left with Undo and Done at its foot, the plate on the right with
//! the open page's name and its list, and the strip under it that describes the hovered setting.
//!
//! It is drawn as Starling draws it (its own `settings_shell`, ported here): a plate rather than a
//! bare list, groups that sit on their own panel, a ruled row between two settings, and a page
//! list whose open page is lit on a plate with the accent's bar beside it. Which settings a screen
//! has, and what they do, stay in that screen; this module only knows where things are and how
//! they move.
//!
//! Motion is frame-independent: everything that slides or fades is a first-order follow of a
//! target, `1 - e^(-k·dt)`, so the same motion plays at 30, 60 or 120 frames a second, and a
//! screen opening eases in from the left. The state lives in [`Motion`].
use crate::{
    graphics_style as style,
    hud::{HudAtlas, HudBatch},
    text::Text,
    ui,
};

/// Sizes in GUI pixels, as Starling's `graphics_style` names them.
pub const ROW: f32 = 20.0;
/// A group's name over its panel, and a page's over its groups while searching.
pub const GROUP_ROW: f32 = 14.0;
/// Space under a group's panel, before the next group's name.
pub const GROUP_GAP: f32 = 10.0;
pub const PAGE_ROW: f32 = 16.0;
/// The strip under the plate that describes a setting.
pub const DOCK_H: f32 = 50.0;
/// The left column: the page list, the search field and the foot's buttons.
pub const CONTROL_W: f32 = 112.0;
pub const CONTROL_H: f32 = 16.0;
/// From one place in the page list to the next.
pub const PAGE_STEP: f32 = 18.0;
/// The scroller's column.
pub const SCROLLER_W: f32 = 6.0;
/// A row's name and control, from its plate's edges.
pub const INSET: f32 = 10.0;
/// The search field's height.
pub const SEARCH_H: f32 = 16.0;
/// The lines of description the strip has room for, and the height of one.
const NOTE_LINE_H: f32 = 10.0;
const DOCK_INSET: f32 = 12.0;
const DOCK_NAME_Y: f32 = 8.0;
/// A taller strip leaves the list at least this high.
const MIN_LIST_H: f32 = 60.0;
/// Between the foot's buttons, over and beside one another.
const FOOT_GAP: f32 = 4.0;

/// How fast each kind of motion settles, per second: the screen's slide and fade in, a page change
/// cross-fade, the page list's lit plate gliding to the page just picked, a row lighting up under
/// the pointer, and the list easing after the wheel.
const OPEN_RATE: f32 = 14.0;
const PAGE_RATE: f32 = 16.0;
const LIT_RATE: f32 = 20.0;
const HOVER_RATE: f32 = 18.0;
const SCROLL_RATE: f32 = 24.0;

/// One step of a first-order follow: `current` moving toward `target`, `rate` per second, over
/// `dt` seconds. Frame-independent, and exact for a step that lands on the target.
pub fn follow(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return target;
    }
    let k = 1.0 - (-rate * dt).exp();
    let next = current + (target - current) * k;
    if (target - next).abs() < 0.01 {
        target
    } else {
        next
    }
}

/// Everything that moves on a settings screen, stepped once a frame by [`Motion::step`].
///
/// A screen keeps one of these, calls `step` in its draw with the frame's `dt`, and asks for the
/// values it needs while drawing. Nothing here is a timer: with `dt` at zero (a paused frame) the
/// motion holds where it is.
#[derive(Clone, Debug)]
pub struct Motion {
    /// How far the screen has opened, 0 to 1.
    pub open: f32,
    /// How far the open page has settled, 0 to 1: a page change fades the list in again.
    pub page: f32,
    /// Where the page list's lit plate is, in its own coordinates.
    pub lit_y: f32,
    /// How far the list has visually scrolled.
    pub scroll: f32,
    /// The row lit under the pointer and how far it is lit, by row index this frame.
    hover: Vec<f32>,
    /// Set the first frame so the screen does not animate in from nowhere on a resize.
    started: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            open: 0.0,
            page: 1.0,
            lit_y: 0.0,
            scroll: 0.0,
            hover: Vec::new(),
            started: false,
        }
    }
}

impl Motion {
    /// A screen that just opened: it slides and fades in from the left.
    pub fn open(&mut self) {
        self.open = 0.0;
        self.page = 1.0;
        self.started = true;
        self.hover.clear();
    }

    /// The player picked another page: the list cross-fades, and the lit plate glides.
    pub fn page_changed(&mut self) {
        self.page = 0.0;
    }

    /// The list was reset (a search cleared, a page's own reset): jump, do not glide.
    pub fn jump_scroll(&mut self, amount: f32) {
        self.scroll = amount;
    }

    /// One frame: `dt` is the frame's time in seconds, or zero for none.
    pub fn step(&mut self, dt: f32, lit_target: f32, scroll_target: f32) {
        self.open = follow(self.open, 1.0, OPEN_RATE, dt);
        self.page = follow(self.page, 1.0, PAGE_RATE, dt);
        self.lit_y = follow(self.lit_y, lit_target, LIT_RATE, dt);
        self.scroll = follow(self.scroll, scroll_target, SCROLL_RATE, dt);
    }

    /// The pointer's row this frame: `hovered` is the row index under the pointer, if any.
    pub fn rows_stepped(&mut self, dt: f32, hovered: Option<usize>, rows: usize) {
        if self.hover.len() < rows {
            self.hover.resize(rows, 0.0);
        }
        for (i, amount) in self.hover.iter_mut().enumerate().take(rows) {
            let target = f32::from(u8::from(hovered == Some(i)));
            *amount = follow(*amount, target, HOVER_RATE, dt);
        }
    }

    /// How far row `index` is lit under the pointer, 0 to 1.
    pub fn hover(&self, index: usize) -> f32 {
        self.hover.get(index).copied().unwrap_or(0.0)
    }

    /// The screen's contents, moved in from the left and faded by how far it has opened.
    pub fn slide_x(&self) -> f32 {
        (1.0 - self.open) * -10.0
    }

    /// Alpha multiplier for everything on the screen while it opens.
    pub fn alpha(&self) -> f32 {
        0.25 + 0.75 * self.open
    }
}

/// Where a settings screen's parts are. Down the left: the mark, the search field, the page list,
/// and Undo and Done at the foot. On the right: the plate with the open page's name and its list,
/// and the strip under it that describes the hovered setting.
#[derive(Clone, Copy, Debug)]
pub struct Columns {
    pub side_x: f32,
    pub side_y: f32,
    pub search: [f32; 4],
    /// The page list: the first page's top, and each place's rect, made by `page_rect`.
    pub pages_top: f32,
    pub plate: [f32; 4],
    pub dock: [f32; 4],
    /// The list's view: left edge, width, top and bottom.
    pub list_x: f32,
    pub list_w: f32,
    pub top: f32,
    pub bottom: f32,
    /// The rail down the left: the mark, the search field, the page tabs and Done.
    pub rail: [f32; 4],
    /// The foot's Done button, and where Undo and Apply sit over it.
    pub done: [f32; 4],
    /// The strip's lines of description.
    pub note_lines: usize,
}

impl Columns {
    /// A screen `w` by `h` GUI pixels. `pages` is how many places the page list has, which decides
    /// whether the foot needs room above the list.
    pub fn of(w: f32, h: f32, _pages: usize) -> Self {
        // A rail down the left carries the mark, the search field, the page tabs and Done; the
        // plate beside it carries the open page, its rows and the strip that describes them. The
        // plate takes what width is left rather than a fixed column, so a phone in landscape
        // spends its width on the settings instead of on the margins.
        let margin = if w >= 560.0 { 12.0 } else { 6.0 };
        let top = if h >= 300.0 { 10.0 } else { 6.0 };
        let bottom = (h - 8.0).max(top + 60.0);
        let side_w = (w * 0.3).clamp(76.0, CONTROL_W).floor();
        let rail = [margin, top, side_w, bottom - top];
        let px = margin + side_w + 6.0;
        let pw = (w - margin - px).max(120.0).floor();
        let dock = [px, bottom - DOCK_H, pw, DOCK_H];
        let plate = [px, top, pw, (dock[1] - 4.0 - top).max(60.0)];
        let search = [
            rail[0] + 6.0,
            top + 24.0,
            (side_w - 12.0).max(40.0),
            style::STYLE.search_height,
        ];
        let done = [rail[0] + 6.0, bottom - 6.0 - 20.0, (side_w - 12.0).max(40.0), 20.0];
        let pages_top = search[1] + search[3] + 6.0;
        Self {
            side_x: rail[0] + 6.0,
            side_y: top,
            search,
            pages_top,
            plate,
            dock,
            rail,
            list_x: px + 8.0,
            list_w: pw - 16.0 - SCROLLER_W - 2.0,
            top: top + 26.0,
            bottom: plate[1] + plate[3] - 6.0,
            done,
            note_lines: 2,
        }
    }

    /// The strip grown up over the plate for `wanted` lines of description, as far as the list
    /// keeps its height.
    pub fn with_note_lines(mut self, wanted: usize) -> Self {
        let spare = ((self.bottom - self.top - MIN_LIST_H) / NOTE_LINE_H).max(0.0) as usize;
        let grown = wanted.saturating_sub(self.note_lines).min(spare);
        let extra = grown as f32 * NOTE_LINE_H;
        self.dock[1] -= extra;
        self.dock[3] += extra;
        self.plate[3] -= extra;
        self.bottom = self.plate[1] + self.plate[3] - 6.0;
        self.note_lines += grown;
        self
    }

    /// The rect of place `index` in the page list.
    pub fn page_rect(&self, index: usize) -> [f32; 4] {
        [
            self.rail[0] + 4.0,
            self.pages_top + index as f32 * PAGE_STEP,
            (self.rail[2] - 8.0).max(40.0),
            CONTROL_H,
        ]
    }

    /// The row at `y` in the list's content, before scrolling.
    pub fn row(&self, y: f32) -> [f32; 4] {
        [self.list_x, y, self.list_w, ROW]
    }

    /// Where a row's control is: its right edge and width.
    pub fn track(&self) -> (f32, f32) {
        (self.list_x + self.list_w - 112.0, 112.0)
    }
}

/// The backdrop: Liquid Glass on Black. The world is not drawn or captured behind the screen at
/// all; the interface is the glass, so the canvas is a flat, pitch-black void. `in_world` is kept
/// for the callers that tell the shell where they came from.
pub fn backdrop(batch: &mut HudBatch, atlas: &HudAtlas, in_world: bool, alpha: f32) {
    let _ = in_world;
    let (w, h) = (batch.width, batch.height);
    style::fill(batch, atlas, [0.0, 0.0, w, h], with_alpha(0xFF00_0000, alpha));
}

/// The mark and the screen's name over the search field.
pub fn mark(batch: &mut HudBatch, atlas: &HudAtlas, cols: &Columns, title: &str, dx: f32, alpha: f32) {
    let (x, y) = (cols.side_x + dx, cols.side_y + 4.0);
    // The mark is the accent's tile with the wordmark cut out of it, then the screen's own name
    // under the tile: what the design's rail puts at its top.
    style::fill(batch, atlas, [x, y, 11.0, 11.0], with_alpha(ink::focus(), alpha));
    let volt = Text::literal("V+");
    batch.text_styled(atlas, &volt, x + 1.0, y + 2.0, with_alpha(ink::on_accent(), alpha), true);
    let title = Text::literal(fit(atlas, title, cols.rail[2] - 12.0).to_owned());
    batch.text_styled(
        atlas,
        &title,
        x,
        y + 14.0,
        with_alpha(ink::dim(), alpha),
        true,
    );
}

/// The search field: a sunk well with its hint, its clear cross and its focus ring.
pub fn search_field(
    search: &mut ui::EditBox,
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cols: &Columns,
    cursor: (f32, f32),
    focused: bool,
    dx: f32,
    alpha: f32,
) {
    let [x, y, w, h] = cols.search;
    let x = x + dx;
    let rect = [x, y, w, h];
    style::fill(batch, atlas, rect, with_alpha(shade::well(), alpha));
    let edge = if focused {
        with_alpha(ink::text(), alpha)
    } else {
        let hover = ui::hovered(cursor, x, y, w, h);
        with_alpha(
            if hover { ink::text() } else { shade::well_edge() },
            alpha,
        )
    };
    style::ring(batch, atlas, rect, edge);
    // The edit box draws itself where the shell puts it; a slot at the field's end belongs to the
    // clear cross, so a click there does not land in the text.
    let clear_w = 12.0;
    search.x = x + 5.0;
    search.y = y + ((h - 8.0) / 2.0).floor();
    search.width = (w - 10.0 - clear_w).max(8.0);
    search.height = 10.0;
    search.text_color = with_alpha(ink::text(), alpha);
    search.bordered = false;
    search.draw(batch, atlas, None);
    if search.value.is_empty() && !focused {
        let hint = Text::literal(search.message.clone());
        batch.text_styled(atlas, &hint, search.x, search.y, with_alpha(ink::dim(), alpha), true);
    }
    if !search.value.is_empty() {
        let cx = x + w - clear_w - 2.0;
        let hover = ui::hovered(cursor, cx - 2.0, y, clear_w + 4.0, h);
        crate::widgets::widget_cursor(hover, true);
        let color = if hover {
            with_alpha(ink::text(), alpha)
        } else {
            with_alpha(ink::dim(), alpha)
        };
        ui::centered_text(batch, atlas, &Text::literal("x"), cx, search.y, clear_w, color);
    }
    if ui::hovered(cursor, x, y, w, h) {
        crate::widgets::request_cursor(crate::widgets::Cursor::PointingHand);
    }
}

/// A page in the page list: the open page on a plate with the accent's bar beside it, the others
/// bare text, the pointer's lit a little. `openers`: how far the lit plate is on this page, 0 to 1,
/// so it can be drawn on the page it is sliding from and toward.
pub fn page_tab(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: [f32; 4],
    name: &str,
    flags: (bool, bool, bool),
    cursor: (f32, f32),
    dx: f32,
    alpha: f32,
    lit: f32,
) {
    let (has, open, focused) = flags;
    let [px, py, pw, ph] = rect;
    let px = px + dx;
    crate::widgets::record(name, [px, py, pw, ph], has);
    let hover = has && ui::hovered(cursor, px, py, pw, ph);
    crate::widgets::narratable(|| {
        crate::widgets::Narratable::button(name.to_owned(), [px, py, pw, ph], has)
            .hovered(hover)
            .focused(focused)
    });
    crate::widgets::widget_cursor(hover, has);
    if has {
        crate::widgets::target_as([px, py, pw, ph], crate::widgets::Kind::Tab(open));
    }
    if lit > 0.01 {
        // The open page: a pill of aqua liquid under glass, its rim catching the light.
        let pill = [px, py, pw, ph];
        style::fill(batch, atlas, pill, with_alpha(shade::open(), alpha * lit));
        glass_rim(batch, atlas, pill, alpha * lit);
        // The bar beside it: the accent, as the glass screens draw it.
        style::fill(
            batch,
            atlas,
            [px, py + 1.0, 2.0, ph - 2.0],
            with_alpha(ink::focus(), alpha * lit),
        );
    }
    if hover && !open {
        style::fill(
            batch,
            atlas,
            [px, py, pw, ph],
            with_alpha(shade::hover(), alpha * 0.5),
        );
    }
    let color = match (open || hover, has) {
        (true, _) => with_alpha(ink::text(), alpha),
        (false, true) => with_alpha(ink::dim(), alpha),
        (false, false) => with_alpha(ink::dim(), alpha * 0.7),
    };
    let ty = py + ((ph - 8.0) / 2.0).floor();
    let shown = fit(atlas, name, pw - 14.0);
    batch.text_styled(
        atlas,
        &Text::literal(shown),
        px + 9.0,
        ty,
        color,
        true,
    );
    if focused {
        style::ring(batch, atlas, [px, py, pw, ph], with_alpha(ink::text(), alpha));
    }
}

/// The open page's name and rule over its already-painted plate.
pub fn plate(batch: &mut HudBatch, atlas: &HudAtlas, cols: &Columns, heading: &str, alpha: f32) {
    let [px, py, pw, _] = cols.plate;
    let shown = fit(atlas, heading, pw - 24.0);
    batch.text_styled(
        atlas,
        &Text::literal(shown),
        px + 12.0,
        py + 10.0,
        with_alpha(ink::text(), alpha),
        true,
    );
    style::fill(
        batch,
        atlas,
        [px + 8.0, py + 24.0, pw - 16.0, 1.0],
        with_alpha(shade::head_rule(), alpha),
    );
}

/// The plate and the strip under it, painted before their contents: two sheets of glass, a lit rim
/// along their top and left and a dim one along their bottom and right.
pub fn panels(batch: &mut HudBatch, atlas: &HudAtlas, cols: &Columns, alpha: f32) {
    for rect in [cols.rail, cols.plate, cols.dock] {
        style::fill(batch, atlas, rect, with_alpha(shade::glass(), alpha));
        glass_rim(batch, atlas, rect, alpha);
    }
}

/// The bright top-left and dim bottom-right rims of a sheet of glass, 1 px inside its edge: what
/// makes the glass read as a solid in front of the black rather than a flat tint.
pub fn glass_rim(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], alpha: f32) {
    let [x, y, w, h] = rect;
    if w < 3.0 || h < 3.0 {
        return;
    }
    let hi = with_alpha(shade::rim_hi(), alpha);
    let lo = with_alpha(shade::rim_lo(), alpha);
    style::fill(batch, atlas, [x, y, w, 1.0], hi);
    style::fill(batch, atlas, [x, y + 1.0, 1.0, h - 2.0], hi);
    style::fill(batch, atlas, [x, y + h - 1.0, w, 1.0], lo);
    style::fill(batch, atlas, [x + w - 1.0, y + 1.0, 1.0, h - 2.0], lo);
}

/// A group's panel on the plate, its rows on it.
pub fn group_panel(batch: &mut HudBatch, atlas: &HudAtlas, cols: &Columns, y: f32, h: f32, alpha: f32) {
    let rect = [cols.list_x, y, cols.list_w, h];
    style::fill(batch, atlas, rect, with_alpha(shade::group(), alpha));
    glass_rim(batch, atlas, rect, alpha);
}

/// The list's scroller on the plate's right edge: a faint track, and the thumb for `content`
/// pixels of list seen `scroll` down through a view `view_h` high.
pub fn scroller(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cols: &Columns,
    content: f32,
    scroll: f32,
    alpha: f32,
) {
    let x = cols.list_x + cols.list_w + 2.0;
    let (top, bottom) = (cols.top, cols.bottom);
    let h = (bottom - top).max(1.0);
    style::fill(batch, atlas, [x, top, SCROLLER_W, h], with_alpha(shade::groove(), alpha));
    if content <= h {
        return;
    }
    let thumb_h = (h * h / content).max(12.0);
    let travel = (h - thumb_h).max(0.0);
    let at = top + travel * (scroll / (content - h).max(1.0)).clamp(0.0, 1.0);
    style::fill(
        batch,
        atlas,
        [x, at, SCROLLER_W, thumb_h],
        with_alpha(shade::track(), alpha),
    );
}

/// The strip under the plate: the hovered setting's name, its cost square and its description.
pub fn dock(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cols: &Columns,
    name: &str,
    description: &str,
    cost: Option<crate::graphics_style::Cost>,
    alpha: f32,
) {
    let [x, y, w, _] = cols.dock;
    let mut nx = x + DOCK_INSET;
    let name_y = y + DOCK_NAME_Y;
    if let Some(cost) = cost {
        style::fill(
            batch,
            atlas,
            [nx, name_y + 2.0, 4.0, 4.0],
            with_alpha(style::cost_color(cost), alpha),
        );
        nx += 8.0;
    }
    batch.text_styled(
        atlas,
        &Text::literal(name.to_owned()),
        nx,
        name_y,
        with_alpha(ink::text(), alpha),
        true,
    );
    let lines = wrap(atlas, description, w - DOCK_INSET * 2.0, cols.note_lines);
    for (i, line) in lines.iter().enumerate() {
        batch.text_styled(
            atlas,
            &Text::literal(line.clone()),
            x + DOCK_INSET,
            name_y + NOTE_LINE_H * (i as f32 + 1.6),
            with_alpha(ink::dim(), alpha),
            true,
        );
    }
}

/// The foot's buttons: Undo while there is something to undo and Apply while changes wait for it,
/// side by side over Done. Returns the rects in that order.
pub fn foot(cols: &Columns, undo: bool, apply: bool, alpha: f32) -> Vec<([f32; 4], &'static str, bool)> {
    let _ = alpha;
    let [x, y, w, h] = cols.done;
    let shown = [(undo, "Undo"), (apply, "Apply")];
    let over: Vec<_> = shown.into_iter().filter(|s| s.0).collect();
    let n = over.len().max(1) as f32;
    let each = ((w - FOOT_GAP * (n - 1.0)) / n).floor();
    let mut out: Vec<_> = over
        .into_iter()
        .enumerate()
        .map(|(i, (_, label))| ([x + i as f32 * (each + FOOT_GAP), y - 24.0, each, 20.0], label, false))
        .collect();
    out.push(([x, y, w, h], "Done", true));
    out
}

/// A button with its label centred, the primary one in the accent.
pub fn foot_button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: [f32; 4],
    label: &str,
    flags: (bool, bool, bool),
    alpha: f32,
) {
    let (hover, live, primary) = flags;
    let [x, y, w, h] = rect;
    let _ = primary;
    // Vanilla's button: a grey face with a dark edge and a light line along its top, both of the
    // foot's buttons the same, as the light screens draw Done and Undo.
    let face = match (live, hover) {
        (false, _) => shade::well(),
        (true, false) => shade::button(),
        (true, true) => shade::button_hover(),
    };
    style::fill(batch, atlas, rect, with_alpha(face, alpha));
    style::ring(batch, atlas, rect, with_alpha(shade::button_edge(), alpha));
    if live {
        style::fill(
            batch,
            atlas,
            [x + 1.0, y + 1.0, w - 2.0, 1.0],
            with_alpha(shade::button_lip(), alpha),
        );
    }
    let color = with_alpha(if live { ink::text() } else { ink::dim() }, alpha);
    ui::centered_text(
        batch,
        atlas,
        &Text::literal(label.to_owned()),
        x + 2.0,
        y + ((h - 8.0) / 2.0).floor(),
        w - 4.0,
        color,
    );
}

/// `text` cut to `width` from the front with an ellipsis: a value gives up its first characters,
/// not its last, so `2 Chunks` stays `...unks` and never `2 Ch`.
pub fn fit_end<'a>(atlas: &HudAtlas, text: &'a str, width: f32) -> String {
    if atlas.font.width(text) <= width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut start = 0;
    while start < chars.len() && atlas.font.width(&format!("...{}", chars[start..].iter().collect::<String>())) > width {
        start += 1;
    }
    format!("...{}", chars[start.min(chars.len())..].iter().collect::<String>())
}

/// `text` cut to `width` with an ellipsis, as a long name gives way to its control.
pub fn fit<'a>(atlas: &HudAtlas, text: &'a str, width: f32) -> &'a str {
    if atlas.font.width(text) <= width {
        return text;
    }
    let n = atlas.font.fit(text, (width - 6.0).max(0.0));
    match text.char_indices().nth(n) {
        Some((i, _)) => &text[..i],
        None => text,
    }
}

/// `description` wrapped to `width`, at most `lines` lines, the last cut with an ellipsis.
pub fn wrap(atlas: &HudAtlas, description: &str, width: f32, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in description.split_whitespace() {
        let mut candidate = line.clone();
        if !candidate.is_empty() {
            candidate.push(' ');
        }
        candidate.push_str(word);
        if atlas.font.width(&candidate) > width && !line.is_empty() {
            out.push(std::mem::take(&mut line));
            if out.len() == lines {
                let last = out.last_mut().expect("pushed one");
                let cut = fit(atlas, last, width - 4.0).to_owned();
                *last = format!("{cut}...");
                return out;
            }
            line.push_str(word);
        } else if atlas.font.width(&candidate) > width {
            line.push_str(fit(atlas, word, width));
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() && out.len() < lines {
        out.push(line);
    }
    out
}

/// The plates' own colours: Liquid Glass on Black. Every surface is a sheet of glass floating in a
/// black void — a faint white tint, a bright rim along its top and left, a dim one bottom and right,
/// and the aqua accent for what is open, on or pointed at. Nothing here tints the background: the
/// black stays black, and the glass reads by its edges rather than by what is behind it.
#[allow(dead_code)]
mod shade {
    use crate::hud::rgba;

    /// A sheet of glass: a thin white wash over the black.
    pub fn glass() -> u32 {
        rgba(255, 255, 255, 14)
    }
    /// A plate's edge: the dim rim on its bottom and right.
    pub fn edge() -> u32 {
        rgba(255, 255, 255, 24)
    }
    /// The bright rim along a sheet's top and left, where the light catches the glass.
    pub fn rim_hi() -> u32 {
        rgba(255, 255, 255, 96)
    }
    /// The dim rim along its bottom and right.
    pub fn rim_lo() -> u32 {
        rgba(255, 255, 255, 22)
    }
    /// The backdrop is already black: nothing veils it.
    pub fn veil() -> u32 {
        rgba(0, 0, 0, 0)
    }
    /// A sunk well: the search field, a slider's trough. Darker glass, so it reads as a hollow.
    pub fn well() -> u32 {
        rgba(255, 255, 255, 8)
    }
    /// A well's edge.
    pub fn well_edge() -> u32 {
        rgba(255, 255, 255, 60)
    }
    /// A group's panel on the plate: a touch lighter, so a group reads as one sheet.
    pub fn group() -> u32 {
        rgba(255, 255, 255, 10)
    }
    /// The ruled line between two settings of a group: the glass's own hairline.
    pub fn rule() -> u32 {
        rgba(255, 255, 255, 18)
    }
    /// The rule under a plate's heading.
    pub fn head_rule() -> u32 {
        rgba(255, 255, 255, 34)
    }
    /// The page the page list has open: aqua liquid under glass (the list draws the bar beside it).
    pub fn open() -> u32 {
        rgba(111, 243, 214, 34)
    }
    /// A row lit under the pointer.
    pub fn hover() -> u32 {
        rgba(255, 255, 255, 26)
    }
    /// A scroller's track, and its thumb: a droplet of the accent.
    pub fn track() -> u32 {
        rgba(111, 243, 214, 220)
    }
    /// The scroller's track behind its thumb.
    pub fn groove() -> u32 {
        rgba(255, 255, 255, 16)
    }
    /// A button's face, at rest and under the pointer: glass, not vanilla's grey.
    pub fn button() -> u32 {
        rgba(255, 255, 255, 20)
    }
    pub fn button_hover() -> u32 {
        rgba(255, 255, 255, 34)
    }
    /// A button's edge, and the light line along its top.
    pub fn button_edge() -> u32 {
        rgba(255, 255, 255, 38)
    }
    pub fn button_lip() -> u32 {
        rgba(255, 255, 255, 88)
    }
}

/// The colours the screens that share this frame paint their contents with: white ink on the glass,
/// muted grey for descriptions and group names, and the aqua accent for values, sliders and focus.
#[allow(dead_code)]
pub mod ink {
    use crate::hud::rgba;

    /// A row's name, a value, a plate's heading: white, with the HUD's shadow.
    pub fn text() -> u32 {
        rgba(255, 255, 255, 255)
    }
    /// A name whose setting cannot be changed here, and the descriptions.
    pub fn dim() -> u32 {
        rgba(145, 152, 158, 255)
    }
    /// A group's name over its panel.
    pub fn group() -> u32 {
        rgba(138, 144, 149, 255)
    }
    /// The rule between two rows of a group.
    pub fn rule() -> u32 {
        rgba(255, 255, 255, 18)
    }
    /// A row's plate, lit under the pointer or held by the keyboard.
    pub fn hover() -> u32 {
        rgba(255, 255, 255, 26)
    }
    /// The bar beside the row the keyboard is on, and beside the open page: the accent.
    pub fn focus() -> u32 {
        rgba(111, 243, 214, 255)
    }
    /// A value's own control: a sheet of glass, its rim, and its rim under the pointer.
    pub fn control() -> u32 {
        rgba(255, 255, 255, 20)
    }
    pub fn control_edge() -> u32 {
        rgba(255, 255, 255, 44)
    }
    pub fn control_lit() -> u32 {
        rgba(255, 255, 255, 120)
    }
    /// The arrows beside a value, and the value's own text.
    pub fn arrow() -> u32 {
        rgba(240, 247, 249, 250)
    }
    /// The ink on the accent: the wordmark in the rail's tile.
    pub fn on_accent() -> u32 {
        rgba(4, 24, 26, 255)
    }
    /// A slider's trough and its filled part: dark glass, then the aqua liquid.
    pub fn trough() -> u32 {
        rgba(255, 255, 255, 22)
    }
    pub fn fill() -> u32 {
        rgba(111, 243, 214, 235)
    }
}
/// `color` at `alpha` (0 to 1), keeping its hue: the HUD's colours are `0xAABBGGRR`.
pub fn with_alpha(color: u32, alpha: f32) -> u32 {
    let a = (color >> 24) & 0xFF;
    let scaled = (a as f32 * alpha.clamp(0.0, 1.0)).round() as u32;
    (color & 0x00FF_FFFF) | (scaled.min(255) << 24)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A first-order follow lands on its target and never overshoots it.
    #[test]
    fn follow_is_monotonic_and_exact() {
        let mut v = 0.0;
        for _ in 0..200 {
            let next = follow(v, 1.0, 16.0, 1.0 / 60.0);
            assert!(next >= v && next <= 1.0, "{v} -> {next}");
            v = next;
        }
        assert_eq!(v, 1.0);
        assert_eq!(follow(0.0, 1.0, 16.0, 0.0), 1.0);
    }

    /// The same motion over the same time, however it is sliced into frames.
    #[test]
    fn the_same_time_gives_the_same_place_at_30_and_120_fps() {
        let mut slow = 0.0;
        for _ in 0..30 {
            slow = follow(slow, 1.0, 10.0, 1.0 / 30.0);
        }
        let mut fast = 0.0;
        for _ in 0..120 {
            fast = follow(fast, 1.0, 10.0, 1.0 / 120.0);
        }
        assert!((slow - fast).abs() < 0.01, "{slow} vs {fast}");
    }

    /// The strip grows only as far as the list keeps its height.
    #[test]
    fn a_grown_strip_leaves_the_list_its_height() {
        let cols = Columns::of(480.0, 270.0, 5);
        let tall = cols.with_note_lines(20);
        assert!(tall.bottom - tall.top >= MIN_LIST_H - 0.01);
        assert!(tall.note_lines > cols.note_lines);
    }

    /// Alpha keeps the colour and scales only its own byte.
    #[test]
    fn with_alpha_scales_only_the_alpha() {
        let color = 0xFF80_4020;
        assert_eq!(with_alpha(color, 1.0), color);
        assert_eq!(with_alpha(color, 0.0), 0x0080_4020);
        assert_eq!(with_alpha(color, 0.5) >> 24, 128);
    }

    /// A value keeps its end: cutting a number from the front leaves its last digit.
    #[test]
    fn a_value_that_does_not_fit_keeps_its_end() {
        let atlas = HudAtlas::boot();
        assert_eq!(fit_end(&atlas, "2 Chunks", 200.0), "2 Chunks");
        let cut = fit_end(&atlas, "2 Chunks", 20.0);
        assert!(cut.starts_with("..."), "{cut}");
        assert!(cut.ends_with("ks"), "{cut}");
        assert!(atlas.font.width(&cut) <= 20.0, "{cut}");
    }

    /// A description longer than its lines is cut with an ellipsis, and every line fits.
    #[test]
    fn wrap_cuts_to_its_lines() {
        let atlas = HudAtlas::boot();
        let long = "Performance, Balanced, Quality or Ultra: tunes distances, clouds and the \
                    effects together, then sets everything the presets share.";
        let lines = wrap(&atlas, long, 200.0, 2);
        assert!(!lines.is_empty() && lines.len() <= 2);
        for line in &lines {
            assert!(atlas.font.width(line) <= 200.0, "{line}");
        }
    }
}
