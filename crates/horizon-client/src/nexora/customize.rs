//! Nexora's Customize panel, from the title's Customize button: the skin, the
//! cape and the account, changed in the game. The panel draws in the
//! launcher's design language (`Ui`, dp) over the title; what it shows and
//! changes comes from the launcher's [`platform`]: its wardrobe's portrait,
//! skins and capes, and its sign-in. Without one (the desktop launcher) the
//! panel says so and changes nothing.
use crate::hud::{HudAtlas, HudBatch};

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    (a as u32) << 24 | (b as u32) << 16 | (g as u32) << 8 | r as u32
}
use crate::nexora::platform::{self, Platform};
use crate::ui_theme::{Face, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Skin,
    Capes,
    Account,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Done,
    Tab(Page),
    Entry(usize),
    Import,
    Slim,
    CapeHidden,
    ScrollUp,
    ScrollDown,
    SignIn,
    CopyCode,
    OpenLink,
    SignOut,
    Avatar,
}

const ROW_HEIGHT: f32 = 34.0;
const ACCENT: u32 = rgba(150, 16, 28, 255);
const ACCENT_EDGE: u32 = rgba(255, 90, 90, 200);
const SURFACE: u32 = rgba(40, 20, 24, 255);
const SURFACE_EDGE: u32 = rgba(120, 60, 70, 160);
const CARD: u32 = rgba(16, 8, 10, 240);
const TEXT: u32 = rgba(255, 228, 228, 255);
const MUTED: u32 = rgba(200, 150, 155, 255);
const CODE: u32 = rgba(255, 90, 90, 255);

pub struct Panel {
    pub page: Page,
    /// The widgets as last drawn, dp: where a click lands.
    hits: Vec<(Hit, [f32; 4])>,
    /// The first entry of the list shown.
    scroll: usize,
    /// The list as last drawn: how many entries, how many rows.
    list: (usize, usize),
    /// The title's GUI pixels per dp as last drawn.
    scale: f32,
    density: f32,
    drag_last: Option<(f32, f32)>,
    note: String,
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

impl Panel {
    pub fn new() -> Self {
        Self {
            page: Page::Skin,
            hits: Vec::new(),
            scroll: 0,
            list: (0, 1),
            scale: 1.0,
            density: 1.0,
            drag_last: None,
            note: String::new(),
        }
    }

    pub fn draw(&mut self, batch: &mut HudBatch, atlas: &HudAtlas, cursor: (f32, f32)) {
        self.poll_inbox();
        self.scale = batch.scale;
        let mut ui = Ui::new(atlas, batch, cursor);
        self.density = ui.density;
        self.hits.clear();
        let (w, h) = (ui.w, ui.h);
        ui.rounded(0.0, 0.0, w, h, 0.0, rgba(0, 0, 0, 150));
        let pw = (w - 48.0).min(780.0);
        let ph = (h - 40.0).min(540.0);
        let (x, y) = ((w - pw) / 2.0, (h - ph) / 2.0);
        ui.rounded(x, y, pw, ph, 18.0, CARD);
        ui.border(x, y, pw, ph, 18.0, ACCENT_EDGE);
        ui.text(Face::SemiBold, 22.0, x + 24.0, y + 18.0, TEXT, "Customize");
        self.button(&mut ui, [x + pw - 24.0 - 96.0, y + 16.0, 96.0, 32.0], "Done", Hit::Done, true);
        let tabs: [(Page, &str); 3] = [(Page::Skin, "Skin"), (Page::Capes, "Capes"), (Page::Account, "Account")];
        for (i, (page, label)) in tabs.into_iter().enumerate() {
            let r = [x + 24.0 + i as f32 * 128.0, y + 62.0, 120.0, 30.0];
            let selected = page == self.page;
            ui.rounded(r[0], r[1], r[2], r[3], 15.0, if selected { ACCENT } else { SURFACE });
            ui.border(r[0], r[1], r[2], r[3], 15.0, if selected { ACCENT_EDGE } else { SURFACE_EDGE });
            ui.centered_fit(Face::Medium, 14.0, r, TEXT, label);
            self.hits.push((Hit::Tab(page), r));
        }
        let cy = y + 62.0 + 30.0 + 14.0;
        let ch = y + ph - 16.0 - cy;
        match self.page {
            Page::Skin | Page::Capes => self.draw_wardrobe(&mut ui, x + 24.0, cy, pw - 48.0, ch),
            Page::Account => self.draw_account(&mut ui, x + 24.0, cy),
        }
        if !self.note.is_empty() {
            ui.text(Face::Regular, 12.0, x + 24.0, y + ph - 28.0, MUTED, &self.note);
        }
        ui.finish();
    }

    fn button(&mut self, ui: &mut Ui, r: [f32; 4], label: &str, hit: Hit, accent: bool) {
        ui.rounded(r[0], r[1], r[2], r[3], 10.0, if accent { ACCENT } else { SURFACE });
        ui.border(r[0], r[1], r[2], r[3], 10.0, if accent { ACCENT_EDGE } else { SURFACE_EDGE });
        ui.centered_fit(Face::Medium, 13.0, r, TEXT, label);
        self.hits.push((hit, r));
    }

    /// The character at the left, turning under the finger, and the wardrobe's
    /// skins or capes at the right.
    fn draw_wardrobe(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32) {
        let capes = self.page == Page::Capes;
        let launcher: Option<&dyn Platform> = platform::platform();
        let pw = (w * 0.36).clamp(140.0, 240.0);
        let preview = [x, y, pw, (h - 48.0).max(80.0)];
        ui.rounded(preview[0], preview[1], preview[2], preview[3], 14.0, rgba(8, 4, 6, 200));
        ui.border(preview[0], preview[1], preview[2], preview[3], 14.0, SURFACE_EDGE);
        match launcher.and_then(|l| l.avatar()) {
            Some(avatar) => {
                // The portrait, as large as the box allows in its own shape.
                let (aw, ah) = (avatar.width.max(1) as f32, avatar.height.max(1) as f32);
                let s = ((preview[2] - 16.0) / aw).min((preview[3] - 16.0) / ah);
                let (dw, dh) = (aw * s, ah * s);
                ui.scene_avatar(
                    avatar.width,
                    avatar.height,
                    &avatar.rgba,
                    avatar.revision,
                    preview[0] + (preview[2] - dw) / 2.0,
                    preview[1] + (preview[3] - dh) / 2.0,
                    dw,
                    dh,
                );
            }
            None => ui.centered_fit(
                Face::Regular,
                13.0,
                [preview[0] + 8.0, preview[1], preview[2] - 16.0, preview[3]],
                MUTED,
                "The wardrobe's portrait appears here",
            ),
        }
        self.hits.push((Hit::Avatar, preview));
        let by = preview[1] + preview[3] + 8.0;
        let toggle = match (launcher, capes) {
            (Some(launcher), true) if launcher.wardrobe_cape_hidden() => "Cape: hidden",
            (Some(_), true) => "Cape: shown",
            (Some(launcher), false) if launcher.wardrobe_slim() => "Model: slim",
            _ => "Model: wide",
        };
        self.button(
            ui,
            [x, by, pw * 0.55, 30.0],
            toggle,
            if capes { Hit::CapeHidden } else { Hit::Slim },
            false,
        );
        self.button(
            ui,
            [x + pw * 0.58, by, pw * 0.42, 30.0],
            if capes { "Import cape" } else { "Import skin" },
            Hit::Import,
            false,
        );
        // The list.
        let lx = x + pw + 16.0;
        let lw = w - pw - 16.0;
        let entries: Vec<(String, bool)> = launcher.map(|l| l.wardrobe_entries(capes)).unwrap_or_default();
        let rows = ((h - 8.0) / ROW_HEIGHT).max(1.0) as usize;
        self.list = (entries.len(), rows);
        let scrolling = entries.len() > rows;
        let list_w = if scrolling { lw - 40.0 } else { lw };
        if entries.is_empty() {
            let text = if launcher.is_none() {
                "The wardrobe is in the Android launcher."
            } else if capes {
                "No capes yet: Import cape adds one."
            } else {
                "No skins yet: Import skin adds one."
            };
            ui.text(Face::Regular, 13.0, lx, y + 4.0, MUTED, text);
        }
        ui.set_clip(Some([lx - 2.0, y - 2.0, list_w + 4.0, rows as f32 * ROW_HEIGHT + 4.0]));
        for (shown, (index, (name, selected))) in entries.iter().enumerate().skip(self.scroll).take(rows).enumerate() {
            let r = [lx, y + shown as f32 * ROW_HEIGHT, list_w, ROW_HEIGHT - 4.0];
            ui.rounded(r[0], r[1], r[2], r[3], 10.0, if *selected { ACCENT } else { SURFACE });
            ui.border(r[0], r[1], r[2], r[3], 10.0, if *selected { ACCENT_EDGE } else { SURFACE_EDGE });
            let label = if *selected { format!("✓ {name}") } else { name.clone() };
            ui.centered_fit(Face::Medium, 13.0, [r[0] + 12.0, r[1], r[2] - 24.0, r[3]], TEXT, &label);
            self.hits.push((Hit::Entry(index), r));
        }
        ui.set_clip(None);
        if scrolling {
            let bx = lx + list_w + 4.0;
            self.button(ui, [bx, y, 34.0, 30.0], "▲", Hit::ScrollUp, false);
            self.button(ui, [bx, y + 36.0, 34.0, 30.0], "▼", Hit::ScrollDown, false);
        }
    }

    /// The account: the sign-in's state, the Microsoft device-code sign-in,
    /// sign out, and the offline name.
    fn draw_account(&mut self, ui: &mut Ui, x: f32, y: f32) {
        let launcher: Option<&dyn Platform> = platform::platform();
        let name = launcher.and_then(|l| l.account_name());
        let status = launcher
            .map(|l| l.account_status())
            .unwrap_or_else(|| "Accounts are managed by the Android launcher.".to_owned());
        let offline = launcher.map(|l| l.offline_name()).unwrap_or_default();
        ui.text(
            Face::Medium,
            15.0,
            x,
            y,
            TEXT,
            &format!("Account: {}", name.as_deref().unwrap_or("offline")),
        );
        ui.text(Face::Regular, 13.0, x, y + 26.0, MUTED, &status);
        ui.text(Face::Regular, 13.0, x, y + 46.0, MUTED, &format!("Offline name: {offline}"));
        let mut by = y + 80.0;
        let Some(launcher) = launcher else {
            return;
        };
        if name.is_none() {
            self.button(ui, [x, by, 220.0, 34.0], "Sign in with Microsoft", Hit::SignIn, true);
            by += 42.0;
            if let Some(code) = launcher.account_device_code() {
                ui.text(Face::Mono, 16.0, x, by, CODE, &format!("Code: {code}"));
                self.button(ui, [x, by + 26.0, 110.0, 30.0], "Copy code", Hit::CopyCode, false);
                self.button(ui, [x + 118.0, by + 26.0, 120.0, 30.0], "Open page", Hit::OpenLink, false);
            }
        } else {
            self.button(ui, [x, by, 150.0, 34.0], "Sign out", Hit::SignOut, false);
        }
    }

    /// A click at the title's GUI `(x, y)`: `true` closes the panel.
    pub fn click(&mut self, x: f32, y: f32) -> bool {
        let (dx, dy) = self.to_dp(x, y);
        let Some(hit) = self
            .hits
            .iter()
            .rev()
            .find(|(_, [rx, ry, rw, rh])| dx >= *rx && dx < rx + rw && dy >= *ry && dy < ry + rh)
            .map(|(hit, _)| *hit)
        else {
            return false;
        };
        let launcher: Option<&dyn Platform> = platform::platform();
        match hit {
            Hit::Done => return true,
            Hit::Tab(page) => {
                self.page = page;
                self.scroll = 0;
            }
            Hit::Entry(index) => {
                let capes = self.page == Page::Capes;
                if let Some(launcher) = launcher {
                    launcher.wardrobe_select(capes, index);
                }
            }
            Hit::Import => {
                // The file picker is the launcher's: a PNG dropped on the window, or
                // put in the wardrobe's `inbox/`, is taken (see `poll_inbox`).
                let capes = self.page == Page::Capes;
                let _ = launcher.is_some_and(|l| l.wardrobe_import(capes));
                self.note = format!(
                    "Drop a {} PNG on the window, or put it in {}",
                    if capes { "cape" } else { "skin" },
                    crate::nexora::wardrobe::launcher_home().join("wardrobe/inbox").display()
                );
            }
            Hit::Slim => {
                if let Some(launcher) = launcher {
                    launcher.wardrobe_toggle_slim();
                }
            }
            Hit::CapeHidden => {
                if let Some(launcher) = launcher {
                    launcher.wardrobe_toggle_cape_hidden();
                }
            }
            Hit::ScrollUp => self.scroll = self.scroll.saturating_sub(1),
            Hit::ScrollDown => {
                let (len, rows) = self.list;
                self.scroll = (self.scroll + 1).min(len.saturating_sub(rows));
            }
            Hit::SignIn => {
                if let Some(launcher) = launcher {
                    launcher.account_sign_in();
                }
                self.note = "In-game Microsoft sign-in is not available yet.".into();
            }
            Hit::CopyCode => {
                if let Some(launcher) = launcher {
                    launcher.account_copy_code();
                }
            }
            Hit::OpenLink => {
                if let Some(launcher) = launcher {
                    launcher.account_open_link();
                }
            }
            Hit::SignOut => {
                if let Some(launcher) = launcher {
                    launcher.account_sign_out();
                }
                self.note = "In-game sign-out is not available yet.".into();
            }
            Hit::Avatar => {}
        }
        false
    }

    /// A drag at GUI `(x, y)`: over the portrait, it turns.
    pub fn drag(&mut self, x: f32, y: f32) {
        let (dx, dy) = self.to_dp(x, y);
        let over = self.hits.iter().any(|(hit, [rx, ry, rw, rh])| {
            *hit == Hit::Avatar && dx >= *rx && dx < rx + rw && dy >= *ry && dy < ry + rh
        });
        if let (Some((lx, ly)), Some(launcher)) = (self.drag_last, platform::platform())
            && over
        {
            launcher.avatar_orbit(dx - lx, dy - ly);
        }
        self.drag_last = Some((dx, dy));
    }

    pub fn release(&mut self) {
        self.drag_last = None;
    }

    /// Takes the PNGs put in the wardrobe's `inbox/` since last (the desktop
    /// launcher's folder): each is imported as a skin or a cape by its shape.
    pub fn poll_inbox(&mut self) {
        for path in platform::files::take_inbox() {
            match platform::files::import_file(&path, self.page == Page::Capes) {
                Ok(kind) => {
                    self.note = format!("Imported {} {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), kind);
                    let _ = std::fs::remove_file(&path);
                    self.scroll = 0;
                }
                Err(error) => self.note = error,
            }
        }
    }

    /// A file dropped on the window while the panel is open.
    pub fn import_dropped(&mut self, path: &std::path::Path) {
        match platform::files::import_file(path, self.page == Page::Capes) {
            Ok(kind) => {
                self.note = format!(
                    "Imported {} as a {kind}",
                    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                );
                self.page = if kind == "cape" { Page::Capes } else { Page::Skin };
                self.scroll = 0;
            }
            Err(error) => self.note = error,
        }
    }

    /// The title's GUI pixels to the panel's dp.
    fn to_dp(&self, x: f32, y: f32) -> (f32, f32) {
        let k = self.scale / self.density.max(0.001);
        (x * k, y * k)
    }
}
