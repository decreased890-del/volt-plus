//! Explicit, scrollable selections. Values never cycle on repeated button taps.
use super::{
    Launcher,
    pages::{Action, button},
};
use crate::catalog::RendererMode;
use horizon_client::ui_theme::{Face, Icon, Ui, color::with_alpha, lerp_color};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChooserStyle {
    List,
    Renderer,
    Profile,
}

pub(super) enum Kind {
    Aspect,
    DisplayHz,
    CacheBudget,
    WorkerLimit,
    Renderer,
    RenderScale,
    Profile,
    Orientation,
    InputHost,
    UiScale,
    ControlProfile,
}

pub(super) struct Chooser {
    style: ChooserStyle,
    title: &'static str,
    help: &'static str,
    device: Option<String>,
    player_name: String,
    choices: Vec<(String, String, Action, bool)>,
    highlighted: usize,
    pub scroll: f32,
}

impl Launcher {
    pub(super) fn open_chooser(&mut self, kind: Kind) {
        crate::platform::hide();
        self.catalog.editing = None;
        let style = match kind {
            Kind::Renderer => ChooserStyle::Renderer,
            Kind::Profile => ChooserStyle::Profile,
            _ => ChooserStyle::List,
        };
        let device = if matches!(kind, Kind::Renderer) {
            Some(self.renderer.as_ref().map_or_else(
                || "System GPU • Vulkan / OpenGL ES".to_owned(),
                |r| {
                    let info = r.info.driver_info.trim();
                    if info.is_empty() {
                        format!("{} • {}", r.info.name, r.info.driver)
                    } else {
                        format!("{} • {} {}", r.info.name, r.info.driver, info)
                    }
                },
            ))
        } else {
            None
        };
        let c = &self.catalog.config;
        let player_name = c.name.clone();
        let (title, help, choices) = match kind {
            Kind::Aspect => (
                "Aspect ratio",
                "Fits the entire picture without stretching. Touch coordinates follow the picture. Portrait swaps width and height.",
                [
                    crate::display::Aspect::Native,
                    crate::display::Aspect::Wide,
                    crate::display::Aspect::Classic,
                    crate::display::Aspect::Square,
                ]
                .into_iter()
                .map(|a| {
                    (
                        a.label().into(),
                        String::new(),
                        Action::ChooseAspect(a),
                        c.screen.aspect == a,
                    )
                })
                .collect(),
            ),
            Kind::CacheBudget => (
                "Reusable RAM cache",
                "Decoded sounds (80%) and empty mesh buffers (20%). Recreated at the same quality. Smaller budgets can increase CPU work. Not total RAM/VRAM. Applies on next Play.",
                [0, 16, 32, 64, 128, 256]
                    .into_iter()
                    .map(|mib| {
                        (
                            if mib == 0 {
                                "Engine default (80 MiB)".into()
                            } else {
                                format!("{mib} MiB")
                            },
                            String::new(),
                            Action::ChooseCacheBudget(mib),
                            c.cache_budget_mib == mib,
                        )
                    })
                    .collect(),
            ),
            Kind::WorkerLimit => (
                "Chunk worker limit",
                "Ceiling for generation and meshing workers, not all app threads. Lower values can reduce CPU contention but slow loading. Applies on next Play.",
                (0..=64u32)
                    .map(|limit| {
                        (
                            if limit == 0 {
                                "No additional limit".into()
                            } else {
                                format!("{limit} worker(s)")
                            },
                            String::new(),
                            Action::ChooseWorkerLimit(limit),
                            c.worker_limit == limit,
                        )
                    })
                    .collect(),
            ),
            Kind::DisplayHz => (
                "Display refresh rate",
                "An Android display preference, not a game FPS cap. Unsupported rates may be ignored.",
                crate::device_preferences::DISPLAY_RATES
                    .into_iter()
                    .map(|hz| {
                        (
                            if hz == 0 {
                                "System default".into()
                            } else {
                                format!("{hz} Hz")
                            },
                            String::new(),
                            Action::ChooseDisplayHz(hz),
                            c.device.display_hz == hz,
                        )
                    })
                    .collect(),
            ),
            Kind::RenderScale => {
                let mut choices: Vec<_> = crate::display::RenderScale::PRESETS
                    .into_iter()
                    .map(|percent| {
                        (
                            format!("{percent}%"),
                            if percent == 100 {
                                "Native resolution".into()
                            } else {
                                "Lower resolution for the whole picture".into()
                            },
                            Action::ChooseRenderScale(crate::display::RenderScale::new(percent)),
                            c.render_scale.percent() == percent,
                        )
                    })
                    .collect();
                choices.push((
                    "Custom percentage...".into(),
                    "Enter a value from 25 to 100".into(),
                    Action::Field("render_scale"),
                    false,
                ));
                (
                    "Client resolution",
                    "Small screens retain a usable menu size.",
                    choices,
                )
            }
            Kind::InputHost => (
                "Input mode",
                "Mouse mode uses a physical keyboard. Touch mode keeps the Android keyboard.",
                crate::catalog::InputHost::ALL
                    .into_iter()
                    .map(|mode| {
                        (
                            mode.label().into(),
                            String::new(),
                            Action::ChooseInputHost(mode),
                            c.input_host == mode,
                        )
                    })
                    .collect(),
            ),
            Kind::Orientation => (
                "Screen orientation",
                "Applies to the launcher and game. Does not change touch bindings.",
                crate::catalog::Orientation::ALL
                    .into_iter()
                    .map(|mode| {
                        (
                            mode.label().into(),
                            String::new(),
                            Action::ChooseOrientation(mode),
                            c.orientation == mode,
                        )
                    })
                    .collect(),
            ),
            Kind::Renderer => (
                "Rendering mode",
                "Uses the system GPU driver. Applies on the next game launch.",
                vec![
                    (
                        RendererMode::OpenGl.label().into(),
                        "Legacy ES 3.0+".into(),
                        Action::ChooseRenderer(RendererMode::OpenGl),
                        c.renderer == RendererMode::OpenGl,
                    ),
                    (
                        RendererMode::Vulkan.label().into(),
                        "Prefer Vulkan".into(),
                        Action::ChooseRenderer(RendererMode::Vulkan),
                        c.renderer == RendererMode::Vulkan,
                    ),
                    (
                        RendererMode::VulkanCompatibility.label().into(),
                        "RECOMMENDED".into(),
                        Action::ChooseRenderer(RendererMode::VulkanCompatibility),
                        c.renderer == RendererMode::VulkanCompatibility,
                    ),
                ],
            ),
            Kind::Profile => {
                let mut ids = vec![0, c.profile];
                ids.extend(
                    std::fs::read_dir(self.home.join("profiles"))
                        .into_iter()
                        .flatten()
                        .flatten()
                        .filter(|e| e.path().is_dir())
                        .filter_map(|e| {
                            e.file_name()
                                .to_str()?
                                .strip_prefix("profile-")?
                                .parse::<u32>()
                                .ok()
                        }),
                );
                ids.sort_unstable();
                ids.dedup();
                let next = ids.last().copied().unwrap_or(0).checked_add(1);
                let mut choices: Vec<_> = ids
                    .into_iter()
                    .map(|id| {
                        (
                            format!("Profile {id}"),
                            if id == 0 {
                                "Default profile".into()
                            } else {
                                "Separate saves, mods and packs".into()
                            },
                            Action::ChooseProfile(id),
                            id == c.profile,
                        )
                    })
                    .collect();
                if let Some(id) = next {
                    choices.push((
                        "Create profile".into(),
                        format!("Create Profile {id}"),
                        Action::ChooseProfile(id),
                        false,
                    ));
                }
                (
                    "Choose profile",
                    "Each profile keeps its own game settings and saves.",
                    choices,
                )
            }
            Kind::UiScale => (
                "Launcher UI scale",
                "Adapts the launcher to your phone's DPI. Increase or decrease if touch controls and text feel too small or too large.",
                [
                    (
                        0u32,
                        "Auto (Phone DPI)",
                        "Automatically matches your display's DPI density",
                    ),
                    (85, "85% (Compact)", "Fits more rows on screen"),
                    (100, "100% (Default DPI)", "Standard phone DPI scaling"),
                    (115, "115% (Large)", "Larger buttons, cards and text"),
                    (
                        130,
                        "130% (Extra Large)",
                        "Maximum touch comfort on high-DPI phones",
                    ),
                ]
                .into_iter()
                .map(|(pct, title, desc)| {
                    (
                        title.into(),
                        desc.into(),
                        Action::ChooseUiScale(pct),
                        c.ui_scale_percent == pct,
                    )
                })
                .collect(),
            ),
            Kind::ControlProfile => {
                let game_home = c.game_home(&self.home);
                let touch = horizon_client::touch::Settings::load_from(
                    &game_home.join("horizon-touch.json"),
                );
                let style = touch.control_style;
                let presets = horizon_client::touch::Settings::list_presets(&game_home, style);
                let choices = presets
                    .into_iter()
                    .enumerate()
                    .map(|(idx, meta)| {
                        let active = touch.preset_id.eq_ignore_ascii_case(&meta.id);
                        let mut title = meta.name.clone();
                        if meta.is_default {
                            title.push_str("  [Protected Default]");
                        }
                        let sub = format!(
                            "{}  •  controls/{}/{}.json",
                            meta.description,
                            style.storage_subdir(),
                            meta.id
                        );
                        (title, sub, Action::ChooseControlProfile(idx as u32), active)
                    })
                    .collect();
                (
                    match style {
                        horizon_client::touch::ControlStyle::Mcpe => "MCPE Control Presets",
                        horizon_client::touch::ControlStyle::GoyControl => {
                            "GoyControl Control Presets"
                        }
                    },
                    match style {
                        horizon_client::touch::ControlStyle::Mcpe => {
                            "Independent MCPE presets stored in controls/mcpe/. Default is protected."
                        }
                        horizon_client::touch::ControlStyle::GoyControl => {
                            "Independent GoyControl presets stored in controls/goycontrol/. Default is protected."
                        }
                    },
                    choices,
                )
            }
        };
        let highlighted = choices.iter().position(|c| c.3).unwrap_or(0);
        self.chooser = Some(Chooser {
            style,
            title,
            help,
            choices,
            device,
            player_name,
            highlighted,
            scroll: 0.0,
        });
    }
}

fn renderer_modal_rect(w: f32, h: f32, slide: f32) -> [f32; 4] {
    let mw = (w - 40.0).clamp(300.0, 720.0);
    let mh = (h - 24.0).clamp(244.0, 336.0);
    [(w - mw) * 0.5, (h - mh) * 0.5 + slide, mw, mh]
}

fn profile_modal_rect(w: f32, h: f32, slide: f32) -> [f32; 4] {
    let mw = (w - 44.0).clamp(300.0, 580.0);
    let mh = (h - 24.0).clamp(248.0, 326.0);
    [(w - mw) * 0.5, (h - mh) * 0.5 + slide, mw, mh]
}

fn stroke_dashed_rounded(ui: &mut Ui, x: f32, y: f32, w: f32, h: f32, radius: f32, color: u32) {
    let r = radius.min(w * 0.4).min(h * 0.4);
    let dash: f32 = 6.0;
    let gap: f32 = 5.0;
    let step = dash + gap;
    let mut t = r;
    while t < w - r {
        let seg = dash.min((w - r) - t);
        ui.fill(x + t, y, seg, 1.3, color);
        ui.fill(x + t, y + h - 1.3, seg, 1.3, color);
        t += step;
    }
    let mut v = r;
    while v < h - r {
        let seg = dash.min((h - r) - v);
        ui.fill(x, y + v, 1.3, seg, color);
        ui.fill(x + w - 1.3, y + v, 1.3, seg, color);
        v += step;
    }
    // Soft corner caps
    for (cx, cy) in [
        (x + 2.0, y + 2.0),
        (x + w - 6.0, y + 2.0),
        (x + 2.0, y + h - 6.0),
        (x + w - 6.0, y + h - 6.0),
    ] {
        ui.rounded(cx, cy, 4.0, 4.0, 2.0, with_alpha(color, 0.75));
    }
}

fn draw_gpu_chip_badge(ui: &mut Ui, x: f32, y: f32, size: f32, accent: u32) {
    let inset = 6.0;
    let body = size - inset * 2.0;
    ui.rounded(
        x + inset,
        y + inset,
        body,
        body,
        7.0,
        with_alpha(accent, 0.14),
    );
    ui.stroke_rounded(
        x + inset,
        y + inset,
        body,
        body,
        7.0,
        1.5,
        with_alpha(accent, 0.90),
    );
    let pin_color = with_alpha(accent, 0.85);
    for i in 0..4 {
        let off = x + inset + 5.0 + i as f32 * ((body - 12.0) / 3.0);
        ui.fill(off, y + 1.5, 2.0, 4.5, pin_color);
        ui.fill(off, y + size - 6.0, 2.0, 4.5, pin_color);
        let voff = y + inset + 5.0 + i as f32 * ((body - 12.0) / 3.0);
        ui.fill(x + 1.5, voff, 4.5, 2.0, pin_color);
        ui.fill(x + size - 6.0, voff, 4.5, 2.0, pin_color);
    }
    ui.text_centered(
        Face::SemiBold,
        10.0,
        x + size * 0.5,
        y + (size - 14.5) * 0.5,
        accent,
        "GPU",
    );
}

impl Chooser {
    pub(super) fn confirm_delete(name: String) -> Self {
        Self {
            style: ChooserStyle::List,
            title: "Remove add-on?",
            help: "Deletes only the selected file from this profile. This cannot be undone.",
            device: Some(name),
            player_name: String::new(),
            choices: vec![
                (
                    "Remove".into(),
                    String::new(),
                    Action::ConfirmDeleteLocal,
                    false,
                ),
                ("Cancel".into(), String::new(), Action::Dismiss, true),
            ],
            highlighted: 1,
            scroll: 0.0,
        }
    }

    pub(super) fn highlight_or_confirm(&mut self, idx: usize) -> Option<Action> {
        let choice = self.choices.get(idx)?;
        if self.highlighted == idx {
            Some(choice.2)
        } else {
            self.highlighted = idx;
            None
        }
    }

    pub(super) fn confirmed_action(&self) -> Option<Action> {
        self.choices.get(self.highlighted).map(|c| c.2)
    }

    pub(super) fn navigation(&self, width: f32) -> Vec<([f32; 4], Action)> {
        match self.style {
            ChooserStyle::Renderer => {
                let [mx, my, mw, mh] = renderer_modal_rect(width, 360.0, 0.0);
                let pad = 22.0;
                let gap = 12.0;
                let cw = (mw - pad * 2.0 - gap * 2.0) / 3.0;
                let ch = (mh - 148.0).clamp(110.0, 180.0);
                let mut nav: Vec<_> = (0..self.choices.len())
                    .map(|i| {
                        (
                            [mx + pad + i as f32 * (cw + gap), my + 82.0, cw, ch],
                            Action::ChooserHighlight(i),
                        )
                    })
                    .collect();
                nav.push(([mx + mw - 110.0, my + mh - 50.0, 88.0, 34.0], Action::ChooserConfirm));
                nav.push(([mx + mw - 208.0, my + mh - 50.0, 88.0, 34.0], Action::Dismiss));
                nav
            }
            ChooserStyle::Profile => {
                let [mx, my, mw, mh] = profile_modal_rect(width, 360.0, 0.0);
                let pad = 22.0;
                let gap = 12.0;
                let cw = (mw - pad * 2.0 - gap) * 0.5;
                let ch = 122.0;
                let row_h = 132.0;
                let top = my + 82.0;
                let mut nav: Vec<_> = (0..self.choices.len())
                    .map(|i| {
                        let col = (i % 2) as f32;
                        let row = (i / 2) as f32;
                        (
                            [
                                mx + pad + col * (cw + gap),
                                top + row * row_h - self.scroll,
                                cw,
                                ch,
                            ],
                            Action::ChooserHighlight(i),
                        )
                    })
                    .collect();
                let bw = (mw - pad * 2.0 - gap) * 0.5;
                nav.push(([mx + pad + bw + gap, my + mh - 50.0, bw, 34.0], Action::ChooserConfirm));
                nav.push(([mx + pad, my + mh - 50.0, bw, 34.0], Action::Dismiss));
                nav
            }
            ChooserStyle::List => self
                .choices
                .iter()
                .enumerate()
                .map(|(i, (_, _, action, _))| {
                    (
                        [
                            32.0,
                            137.0 + i as f32 * 84.0 - self.scroll,
                            width - 64.0,
                            76.0,
                        ],
                        *action,
                    )
                })
                .collect(),
        }
    }

    pub(super) fn viewport(&self, height: f32) -> [f32; 3] {
        match self.style {
            ChooserStyle::Renderer => [0.0, height, 0.0],
            ChooserStyle::Profile => {
                let [_, my, _, mh] = profile_modal_rect(640.0, height, 0.0);
                let top = my + 82.0;
                let bottom = my + mh - 66.0;
                let rows = self.choices.len().div_ceil(2);
                let content_h = (rows as f32 * 132.0 - 10.0).max(0.0);
                [top, bottom, (content_h - (bottom - top)).max(0.0)]
            }
            ChooserStyle::List => [
                137.0,
                height - 100.0,
                (self.choices.len() as f32 * 84.0 - (height - 237.0)).max(0.0),
            ],
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, targets: &mut Vec<([f32; 4], Action)>, modal_anim: f32) {
        match self.style {
            ChooserStyle::Renderer => self.draw_renderer_modal(ui, targets, modal_anim),
            ChooserStyle::Profile => self.draw_profile_modal(ui, targets, modal_anim),
            ChooserStyle::List => self.draw_list(ui, targets, modal_anim),
        }
    }

    fn draw_renderer_modal(
        &mut self,
        ui: &mut Ui,
        targets: &mut Vec<([f32; 4], Action)>,
        modal_anim: f32,
    ) {
        let (w, h) = (ui.w, ui.h);
        let theme = horizon_client::ui_theme::active_theme();
        let spring_t =
            horizon_client::ui_theme::motion::spring_expressive_default(modal_anim.clamp(0.0, 1.0));
        let slide = (1.0 - spring_t) * 14.0;
        let accent = lerp_color(theme.accent, 0xFF4F_E3C1, 0.35);
        targets.clear();

        // Dimmed backdrop keeping the launcher softly visible behind
        ui.fill(0.0, 0.0, w, h, 0xC607_0B10);

        let [mx, my, mw, mh] = renderer_modal_rect(w, h, slide);
        let modal_bg = with_alpha(lerp_color(theme.surface, 0xFF0E_1419, 0.72), 0.96);
        ui.rounded(mx, my, mw, mh, 20.0, modal_bg);
        ui.stroke_rounded(mx, my, mw, mh, 20.0, 1.6, with_alpha(accent, 0.55));

        // Header: GPU badge, title + subtitle, top-right close circle
        draw_gpu_chip_badge(ui, mx + 22.0, my + 18.0, 42.0, accent);
        ui.text(
            Face::SemiBold,
            20.0,
            mx + 76.0,
            my + 17.0,
            0xFFF3_F7FA,
            self.title,
        );
        ui.text_clipped(
            Face::Regular,
            12.0,
            mx + 76.0,
            my + 44.0,
            (mw - 140.0).max(80.0),
            0xFFA9_B6C2,
            self.help,
        );

        let close_rect = [mx + mw - 54.0, my + 20.0, 32.0, 32.0];
        ui.rounded(
            close_rect[0],
            close_rect[1],
            close_rect[2],
            close_rect[3],
            16.0,
            0xFF20_2830,
        );
        ui.stroke_rounded(
            close_rect[0],
            close_rect[1],
            close_rect[2],
            close_rect[3],
            16.0,
            1.0,
            with_alpha(0xFFFF_FFFF, 0.14),
        );
        ui.icon(
            Icon::Close,
            close_rect[0] + 8.0,
            close_rect[1] + 8.0,
            16.0,
            0xFFDCE4EC,
        );
        targets.push((close_rect, Action::Dismiss));

        // 3-column card grid
        let pad = 22.0;
        let gap = 12.0;
        let cw = (mw - pad * 2.0 - gap * 2.0) / 3.0;
        let cy = my + 78.0;
        let ch = (mh - 78.0 - 66.0).clamp(112.0, 182.0);

        for (i, (label, badge, _, _)) in self.choices.iter().enumerate() {
            let cx = mx + pad + i as f32 * (cw + gap);
            let card_rect = [cx, cy, cw, ch];
            let selected = self.highlighted == i;
            let card_bg = if selected {
                lerp_color(0xFF16_2428, accent, 0.14)
            } else {
                0xFF17_1E25
            };
            ui.rounded(cx, cy, cw, ch, 14.0, card_bg);
            ui.stroke_rounded(
                cx,
                cy,
                cw,
                ch,
                14.0,
                if selected { 1.8 } else { 1.0 },
                if selected {
                    accent
                } else {
                    with_alpha(0xFFFF_FFFF, 0.10)
                },
            );

            // Top-right toggle checkmark pill on selected card
            if selected {
                let px = cx + cw - 42.0;
                let py = cy + 10.0;
                ui.rounded(px, py, 32.0, 18.0, 9.0, with_alpha(accent, 0.28));
                ui.rounded(px + 14.0, py + 1.0, 16.0, 16.0, 8.0, accent);
                ui.icon(Icon::Check, px + 16.0, py + 3.0, 12.0, 0xFF08_1C18);
            }

            let mid_x = cx + cw * 0.5;
            // Brand wordmark + accent swoosh
            let brand = match i {
                0 => "OpenGL",
                1 => "Vulkan",
                _ => "Auto",
            };
            let brand_y = cy + 20.0;
            ui.rounded(mid_x - 30.0, brand_y - 2.0, 52.0, 3.0, 1.5, 0xFFE6_EEF4);
            ui.text_centered(
                Face::SemiBold,
                18.0,
                mid_x,
                brand_y + 2.0,
                0xFFF5_FAFD,
                brand,
            );

            // Card title across 1-2 centered lines
            let (line1, line2) = match i {
                0 => ("OpenGL ES /", "experimental"),
                1 => ("Vulkan / GPU", "batching"),
                _ => (label.as_str(), ""),
            };
            let ty = cy + ch * 0.45;
            if line2.is_empty() {
                let fitted = ui.fit_text(Face::SemiBold, 13.0, label, cw - 14.0);
                ui.text_centered(
                    Face::SemiBold,
                    13.0,
                    mid_x,
                    ty + 5.0,
                    0xFFEBF2F7,
                    &fitted,
                );
            } else {
                ui.text_centered(Face::SemiBold, 13.0, mid_x, ty, 0xFFEBF2F7, line1);
                ui.text_centered(Face::SemiBold, 13.0, mid_x, ty + 16.0, 0xFFEBF2F7, line2);
            }

            // Pill badge (RECOMMENDED is glowing teal, others are dark slate capsules)
            let is_rec = i == 2;
            let pill_w = (ui.measure(Face::SemiBold, 10.5, badge) + 22.0).clamp(74.0, cw - 16.0);
            let pill_h = 22.0;
            let pill_x = mid_x - pill_w * 0.5;
            let pill_y = cy + ch - 46.0;
            ui.rounded(
                pill_x,
                pill_y,
                pill_w,
                pill_h,
                11.0,
                if is_rec { accent } else { 0xFF28_323B },
            );
            ui.centered_fit(
                Face::SemiBold,
                10.5,
                [pill_x, pill_y, pill_w, pill_h],
                if is_rec { 0xFF07_211B } else { 0xFFD0_DBE4 },
                badge,
            );

            // Bottom subtle glyph on the batching and compatibility cards
            if i == 1 {
                // Compact performance gauge arc bars
                let gx = mid_x - 16.0;
                let gy = cy + ch - 18.0;
                ui.rounded(gx, gy + 5.0, 12.0, 2.5, 1.2, with_alpha(accent, 0.55));
                ui.rounded(gx + 14.0, gy + 1.0, 18.0, 6.0, 3.0, with_alpha(accent, 0.85));
            } else if i == 2 {
                ui.icon(Icon::ArrowRight, mid_x - 12.0, cy + ch - 21.0, 13.0, accent);
                ui.icon(Icon::ArrowRight, mid_x - 3.0, cy + ch - 21.0, 13.0, accent);
            }

            targets.push((card_rect, Action::ChooserHighlight(i)));
        }

        // Footer bar: GPU info pill on left, Cancel + Done on right
        let fy = my + mh - 50.0;
        if let Some(device) = &self.device {
            let pill_w = (mw - 246.0).max(110.0);
            ui.rounded(mx + 22.0, fy, pill_w, 34.0, 17.0, 0xFF19_2027);
            ui.stroke_rounded(
                mx + 22.0,
                fy,
                pill_w,
                34.0,
                17.0,
                1.0,
                with_alpha(0xFFFF_FFFF, 0.10),
            );
            ui.rounded(mx + 32.0, fy + 9.0, 16.0, 16.0, 4.0, with_alpha(accent, 0.22));
            ui.stroke_rounded(mx + 32.0, fy + 9.0, 16.0, 16.0, 4.0, 1.0, accent);
            ui.text_clipped(
                Face::Medium,
                11.5,
                mx + 55.0,
                fy + 9.0,
                (pill_w - 44.0).max(40.0),
                0xFFD4_DFE8,
                device,
            );
        }

        let cancel_rect = [mx + mw - 208.0, fy, 88.0, 34.0];
        ui.rounded(cancel_rect[0], cancel_rect[1], cancel_rect[2], cancel_rect[3], 17.0, 0xFF20_2830);
        ui.stroke_rounded(
            cancel_rect[0],
            cancel_rect[1],
            cancel_rect[2],
            cancel_rect[3],
            17.0,
            1.0,
            with_alpha(0xFFFF_FFFF, 0.14),
        );
        ui.centered_fit(Face::Medium, 13.5, cancel_rect, 0xFFE9_F0F5, "Cancel");
        targets.push((cancel_rect, Action::Dismiss));

        let done_rect = [mx + mw - 110.0, fy, 88.0, 34.0];
        ui.rounded(done_rect[0], done_rect[1], done_rect[2], done_rect[3], 17.0, accent);
        ui.centered_fit(Face::SemiBold, 13.5, done_rect, 0xFF06_1E18, "Done");
        targets.push((done_rect, Action::ChooserConfirm));
    }

    fn draw_profile_modal(
        &mut self,
        ui: &mut Ui,
        targets: &mut Vec<([f32; 4], Action)>,
        modal_anim: f32,
    ) {
        let (w, h) = (ui.w, ui.h);
        let theme = horizon_client::ui_theme::active_theme();
        let spring_t =
            horizon_client::ui_theme::motion::spring_expressive_default(modal_anim.clamp(0.0, 1.0));
        let slide = (1.0 - spring_t) * 14.0;
        let accent = lerp_color(theme.accent, 0xFF4F_E3C1, 0.35);
        targets.clear();

        // Dimmed backdrop keeping the launcher scene visible behind
        ui.fill(0.0, 0.0, w, h, 0xC607_0B10);

        let [mx, my, mw, mh] = profile_modal_rect(w, h, slide);
        let modal_bg = with_alpha(lerp_color(theme.surface, 0xFF0E_1419, 0.72), 0.96);
        ui.rounded(mx, my, mw, mh, 20.0, modal_bg);
        ui.stroke_rounded(mx, my, mw, mh, 20.0, 1.6, with_alpha(accent, 0.55));

        // Header: user-group icon badge, centered title + subtitle, top-right Close
        let badge_rect = [mx + 22.0, my + 20.0, 34.0, 34.0];
        ui.rounded(
            badge_rect[0],
            badge_rect[1],
            badge_rect[2],
            badge_rect[3],
            17.0,
            with_alpha(accent, 0.16),
        );
        ui.stroke_rounded(
            badge_rect[0],
            badge_rect[1],
            badge_rect[2],
            badge_rect[3],
            17.0,
            1.0,
            with_alpha(accent, 0.45),
        );
        ui.icon(
            Icon::Skins,
            badge_rect[0] + 8.0,
            badge_rect[1] + 8.0,
            18.0,
            accent,
        );

        let title_cx = mx + mw * 0.5;
        ui.text_centered(
            Face::SemiBold,
            20.0,
            title_cx,
            my + 17.0,
            0xFFF3_F7FA,
            self.title,
        );
        let fitted_help = ui.fit_text(Face::Regular, 12.0, self.help, (mw - 150.0).max(120.0));
        ui.text_centered(
            Face::Regular,
            12.0,
            title_cx,
            my + 45.0,
            0xFFA9_B6C2,
            &fitted_help,
        );

        let close_rect = [mx + mw - 82.0, my + 20.0, 62.0, 28.0];
        ui.icon(
            Icon::Close,
            close_rect[0] + 6.0,
            close_rect[1] + 7.0,
            13.0,
            accent,
        );
        ui.text(
            Face::Medium,
            12.5,
            close_rect[0] + 22.0,
            close_rect[1] + 5.0,
            accent,
            "Close",
        );
        targets.push((close_rect, Action::Dismiss));

        // 2-column scrollable card grid
        let pad = 22.0;
        let gap = 12.0;
        let cw = (mw - pad * 2.0 - gap) * 0.5;
        let ch = 122.0;
        let row_h = 132.0;
        let top = my + 80.0;
        let bottom = my + mh - 66.0;
        let rows = self.choices.len().div_ceil(2);
        let content_h = (rows as f32 * row_h - 10.0).max(0.0);
        self.scroll = self.scroll.clamp(0.0, (content_h - (bottom - top)).max(0.0));

        ui.set_clip(Some([mx + 8.0, top, mw - 16.0, (bottom - top).max(1.0)]));
        for (i, (label, detail, _, is_active)) in self.choices.iter().enumerate() {
            let col = (i % 2) as f32;
            let row = (i / 2) as f32;
            let cx = mx + pad + col * (cw + gap);
            let cy = top + row * row_h - self.scroll;
            if cy + ch < top || cy > bottom {
                continue;
            }
            let selected = self.highlighted == i;
            let is_create = label == "Create profile";

            if is_create {
                ui.rounded(
                    cx,
                    cy,
                    cw,
                    ch,
                    14.0,
                    if selected {
                        lerp_color(0xFF15_2226, accent, 0.12)
                    } else {
                        0xFF14_1B22
                    },
                );
                stroke_dashed_rounded(
                    ui,
                    cx,
                    cy,
                    cw,
                    ch,
                    14.0,
                    if selected {
                        accent
                    } else {
                        with_alpha(0xFFFF_FFFF, 0.24)
                    },
                );
                // Dashed/soft circular plus badge
                ui.rounded(
                    cx + 14.0,
                    cy + 14.0,
                    34.0,
                    34.0,
                    17.0,
                    with_alpha(accent, 0.14),
                );
                stroke_dashed_rounded(
                    ui,
                    cx + 14.0,
                    cy + 14.0,
                    34.0,
                    34.0,
                    17.0,
                    with_alpha(accent, 0.65),
                );
                ui.icon(Icon::Plus, cx + 23.0, cy + 23.0, 16.0, accent);

                ui.text_clipped(
                    Face::SemiBold,
                    16.0,
                    cx + 14.0,
                    cy + 56.0,
                    cw - 28.0,
                    0xFFF3_F7FA,
                    label,
                );
                let sub = format!("{detail} — fresh saves, mods & packs");
                let line1 = ui.fit_text(Face::Regular, 12.0, &sub, cw - 28.0);
                let rest = sub.strip_prefix(line1.trim_end_matches("...")).unwrap_or("");
                if line1.ends_with("...") && !rest.is_empty() {
                    // Word-boundary split for crisp two-line description
                    let words: Vec<&str> = sub.split_whitespace().collect();
                    let mut first = String::new();
                    let mut split_at = words.len();
                    for (wi, word) in words.iter().enumerate() {
                        let cand = if first.is_empty() {
                            (*word).to_owned()
                        } else {
                            format!("{first} {word}")
                        };
                        if ui.measure(Face::Regular, 12.0, &cand) <= cw - 28.0 {
                            first = cand;
                        } else {
                            split_at = wi;
                            break;
                        }
                    }
                    let second = words[split_at..].join(" ");
                    ui.text_clipped(Face::Regular, 12.0, cx + 14.0, cy + 79.0, cw - 28.0, 0xFF9E_ACB8, &first);
                    if !second.is_empty() {
                        ui.text_clipped(Face::Regular, 12.0, cx + 14.0, cy + 96.0, cw - 28.0, 0xFF9E_ACB8, &second);
                    }
                } else {
                    ui.text_clipped(Face::Regular, 12.0, cx + 14.0, cy + 79.0, cw - 28.0, 0xFF9E_ACB8, &sub);
                }
            } else {
                ui.rounded(
                    cx,
                    cy,
                    cw,
                    ch,
                    14.0,
                    if selected {
                        lerp_color(0xFF16_2428, accent, 0.14)
                    } else {
                        0xFF17_1E25
                    },
                );
                ui.stroke_rounded(
                    cx,
                    cy,
                    cw,
                    ch,
                    14.0,
                    if selected { 1.8 } else { 1.0 },
                    if selected {
                        accent
                    } else {
                        with_alpha(0xFFFF_FFFF, 0.12)
                    },
                );
                // Minecraft avatar head + ACTIVE / SELECTED capsule
                ui.avatar_head_2d(cx + 14.0, cy + 12.0, 34.0, &self.player_name);
                if *is_active || selected {
                    let badge_text = if *is_active { "ACTIVE" } else { "SELECTED" };
                    let bw = ui.measure(Face::SemiBold, 10.0, badge_text) + 18.0;
                    ui.rounded(
                        cx + 56.0,
                        cy + 19.0,
                        bw,
                        20.0,
                        10.0,
                        if *is_active {
                            accent
                        } else {
                            with_alpha(accent, 0.25)
                        },
                    );
                    ui.centered_fit(
                        Face::SemiBold,
                        10.0,
                        [cx + 56.0, cy + 19.0, bw, 20.0],
                        if *is_active { 0xFF06_201A } else { accent },
                        badge_text,
                    );
                }

                ui.text_clipped(
                    Face::SemiBold,
                    16.0,
                    cx + 14.0,
                    cy + 52.0,
                    cw - 28.0,
                    0xFFF3_F7FA,
                    label,
                );
                ui.text_clipped(
                    Face::Regular,
                    12.0,
                    cx + 14.0,
                    cy + 74.0,
                    cw - 28.0,
                    0xFF9E_ACB8,
                    detail,
                );
                // Bottom metadata pill
                let tags = "Saves • Mods • Packs";
                let tw = (ui.measure(Face::Medium, 11.0, tags) + 20.0).min(cw - 28.0);
                ui.rounded(cx + 14.0, cy + 95.0, tw, 20.0, 10.0, 0xFF23_2D35);
                ui.centered_fit(
                    Face::Medium,
                    11.0,
                    [cx + 14.0, cy + 95.0, tw, 20.0],
                    0xFFC8_D5E0,
                    tags,
                );
            }

            if let Some(c) = ui.clip_rect([cx, cy, cw, ch]) {
                targets.push((c, Action::ChooserHighlight(i)));
            }
        }
        ui.set_clip(None);

        // Footer divider + equal Cancel / Select pills
        ui.fill(mx + 20.0, my + mh - 60.0, mw - 40.0, 1.0, with_alpha(0xFFFF_FFFF, 0.10));
        let fy = my + mh - 50.0;
        let bw = (mw - pad * 2.0 - gap) * 0.5;

        let cancel_rect = [mx + pad, fy, bw, 34.0];
        ui.rounded(cancel_rect[0], cancel_rect[1], cancel_rect[2], cancel_rect[3], 17.0, 0xFF19_2027);
        ui.stroke_rounded(
            cancel_rect[0],
            cancel_rect[1],
            cancel_rect[2],
            cancel_rect[3],
            17.0,
            1.0,
            with_alpha(0xFFFF_FFFF, 0.18),
        );
        ui.centered_fit(Face::Medium, 13.5, cancel_rect, 0xFFE9_F0F5, "Cancel");
        targets.push((cancel_rect, Action::Dismiss));

        let confirm_label = if self
            .choices
            .get(self.highlighted)
            .is_some_and(|(lbl, _, _, _)| lbl == "Create profile")
        {
            "Create"
        } else {
            "Select"
        };
        let select_rect = [mx + pad + bw + gap, fy, bw, 34.0];
        ui.rounded(select_rect[0], select_rect[1], select_rect[2], select_rect[3], 17.0, accent);
        ui.centered_fit(Face::SemiBold, 13.5, select_rect, 0xFF06_1E18, confirm_label);
        targets.push((select_rect, Action::ChooserConfirm));
    }

    fn draw_list(&mut self, ui: &mut Ui, targets: &mut Vec<([f32; 4], Action)>, modal_anim: f32) {
        let (w, h) = (ui.w, ui.h);
        let theme = horizon_client::ui_theme::active_theme();
        let spring_t =
            horizon_client::ui_theme::motion::spring_expressive_default(modal_anim.clamp(0.0, 1.0));
        let slide = (1.0 - spring_t) * 16.0;
        targets.clear();
        ui.draw_theme_background(0.0, 0.0, w, h, &theme);
        ui.text(
            Face::SemiBold,
            24.0,
            32.0,
            32.0 + slide,
            theme.text_primary,
            self.title,
        );
        ui.text(
            Face::Regular,
            14.0,
            32.0,
            74.0 + slide,
            theme.text_muted,
            self.help,
        );
        if let Some(device) = &self.device {
            ui.hint_line(32.0, 100.0 + slide, w - 64.0, device, theme.accent);
        }
        let top = 132.0 + slide;
        let bottom = h - 94.0;
        self.scroll = self.scroll.clamp(
            0.0,
            (self.choices.len() as f32 * 84.0 - (bottom - top)).max(0.0),
        );
        ui.set_clip(Some([0.0, top, w, (bottom - top).max(1.0)]));
        for (i, (label, detail, action, selected)) in self.choices.iter().enumerate() {
            let y = top + i as f32 * 84.0 - self.scroll;
            if y + 76.0 < top || y > bottom {
                continue;
            }
            ui.rounded(
                32.0,
                y,
                w - 64.0,
                74.0,
                10.0,
                if *selected {
                    theme.surface_selected
                } else {
                    theme.surface
                },
            );
            ui.stroke_rounded(
                32.0,
                y,
                w - 64.0,
                74.0,
                10.0,
                if *selected { 1.6 } else { 1.0 },
                if *selected {
                    theme.accent
                } else {
                    theme.border
                },
            );
            ui.stroke_rounded(
                48.0,
                y + 26.0,
                22.0,
                22.0,
                11.0,
                1.8,
                if *selected {
                    theme.accent
                } else {
                    theme.text_muted
                },
            );
            if *selected {
                ui.rounded(53.0, y + 31.0, 12.0, 12.0, 6.0, theme.accent);
            }
            ui.text(
                Face::SemiBold,
                17.0,
                84.0,
                y + 11.0,
                theme.text_primary,
                label,
            );
            ui.text(
                Face::Regular,
                13.0,
                84.0,
                y + 40.0,
                theme.text_muted,
                detail,
            );
            if let Some(c) = ui.clip_rect([32.0, y, w - 64.0, 74.0]) {
                targets.push((c, *action));
            }
        }
        ui.set_clip(None);
        button(
            ui,
            targets,
            [32.0, h - 74.0, 160.0, 44.0],
            "Cancel",
            Action::Dismiss,
            false,
        );
    }
}
