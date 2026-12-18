//! The options screens: OptionsScreen, Video Settings, Music & Sounds,
//! Controls, Key Binds, Mouse Settings, Chat Settings, Accessibility,
//! Language and Resource Packs, laid out like vanilla's HeaderAndFooter /
//! OptionsList screens and drawn with the shared widgets.
use std::time::Instant;

pub use crate::settings::Opt;

use crate::{
    cosmetics::{CosmeticCategory, CosmeticToggle},
    gamepad::{self, GlyphStyle},
    hud::{HudAtlas, HudBatch, rgba},
    keybinds::{self, CATEGORIES, KeyBinds, MAPPINGS},
    lang::{self, LanguageInfo},
    settings::{SOUND_SOURCES, Settings},
    text::{self, Style, Text},
    ui,
};

fn tr(key: &str) -> Text {
    Text::translate(key, &[])
}
fn generic(caption: &str, value: Text) -> Text {
    Text::translate("options.generic_value", &[tr(caption), value])
}
fn percent(caption: &str, value: f32) -> Text {
    Text::translate(
        "options.percent_value",
        &[
            tr(caption),
            Text::literal(((f64::from(value) * 100.0) as i32).to_string()),
        ],
    )
}
fn on_off(v: bool) -> Text {
    tr(if v { "options.on" } else { "options.off" })
}
fn chat_px(caption: &str, px: f32) -> Text {
    Text::translate(
        "options.pixel_value",
        &[tr(caption), Text::literal((px as i32).to_string())],
    )
}
pub(crate) enum Kind {
    /// Slider position 0..1.
    Slider(f32),
    Cycle,
}
/// `PlayerModelPart` keys, in vanilla's bit order (`modelPart_*` in options.txt).
const MODEL_PART_KEYS: [&str; 7] = [
    "modelPart_cape",
    "modelPart_jacket",
    "modelPart_left_sleeve",
    "modelPart_right_sleeve",
    "modelPart_left_pants_leg",
    "modelPart_right_pants_leg",
    "modelPart_hat",
];
/// The Accessibility Settings page:
/// `AccessibilityOptionsScreen.options`, with the Controls link inserted separately.
pub(crate) const ACCESSIBILITY_OPTIONS: &[Opt] = &[
    Opt::Narrator,
    Opt::ShowSubtitles,
    #[cfg(target_os = "android")]
    Opt::TouchHorizontalMargin,
    #[cfg(target_os = "android")]
    Opt::TouchVerticalMargin,
    Opt::HighContrast,
    Opt::MenuBlur,
    Opt::TextBackgroundOpacity,
    Opt::TextBackground,
    Opt::ChatOpacity,
    Opt::ChatLineSpacing,
    Opt::ChatDelay,
    Opt::NotificationDisplayTime,
    Opt::ViewBobbing,
    Opt::DistortionEffects,
    Opt::FovEffects,
    Opt::DarknessPulsing,
    Opt::DamageTilt,
    Opt::GlintSpeed,
    Opt::GlintStrength,
    Opt::HideLightningFlashes,
    Opt::MonochromeLogo,
    Opt::PanoramaSpeed,
    Opt::HideSplashTexts,
    Opt::NarratorHotkey,
    Opt::RotateWithMinecarts,
    Opt::HighContrastBlockOutlines,
];

/// `ControlsScreen.options`: the controls added by Java Edition 26.3, in
/// their vanilla order. The macOS-only Control-click switch is omitted on
/// other platforms just as `InputQuirks.EMULATE_RIGHT_CLICK_WITH_CTRL_KEY`
/// does in Java.
pub(crate) fn vanilla_control_options() -> Vec<Opt> {
    if cfg!(target_os = "android") {
        return vec![Opt::ToggleCrouch, Opt::ToggleSprint, Opt::AutoJump];
    }
    let mut options = vec![
        Opt::ToggleCrouch,
        Opt::ToggleSprint,
        Opt::ToggleAttack,
        Opt::ToggleUse,
        Opt::AutoJump,
        Opt::SprintWindow,
        Opt::QuitShortcuts,
    ];
    if cfg!(target_os = "macos") {
        options.push(Opt::CtrlClickEmulatesRightClick);
    }
    options.push(Opt::OperatorItemsTab);
    options
}

/// `MouseSettingsScreen.options` in Java Edition 26.3, in vanilla order.
pub(crate) const MOUSE_OPTIONS: &[Opt] = &[
    Opt::Sensitivity,
    Opt::WheelSensitivity,
    Opt::DiscreteScroll,
    Opt::InvertX,
    Opt::InvertY,
    Opt::AllowCursorChanges,
];

impl Opt {
    /// Keep controls visible while their underlying systems are still missing.
    pub(crate) fn available(self) -> bool {
        if cfg!(target_os = "android") && self == Opt::GraphicsBackend {
            return false;
        }
        !matches!(
            self,
            Opt::ChatDelay
                // Stored, but there are no blocked players, signed chat or
                // chat drafts yet.
                | Opt::HideMatchedNames
                | Opt::OnlySecureChat
                | Opt::SaveChatDrafts
                | Opt::RotateWithMinecarts
                // Saved, but no Horizon system reads them yet: no Realms, no
                // friends list, no directional audio, no now-playing toast.
                | Opt::RealmsNotifications
                | Opt::InGameNotification
                | Opt::SharePresence
                | Opt::DirectionalAudio
                | Opt::MusicToast
                // Saved, but nothing in rendering reads them yet.
                | Opt::ChunkFade
                | Opt::ImprovedTransparency
                | Opt::ChunkBuilder
                // Saved, but the mouse doesn't read it yet.
                | Opt::CtrlClickEmulatesRightClick
        )
    }
    fn file_key(self) -> Option<&'static str> {
        Some(match self {
            Opt::Narrator => "narrator",
            Opt::TextBackground => "backgroundForChatOnly",
            Opt::ChatDelay => "chatDelay",
            Opt::HideMatchedNames => "hideMatchedNames",
            Opt::OnlySecureChat => "onlyShowSecureChat",
            Opt::SaveChatDrafts => "saveChatDrafts",
            Opt::DistortionEffects => "screenEffectScale",
            Opt::FovEffects => "fovEffectScale",
            Opt::DarknessPulsing => "darknessEffectScale",
            Opt::DamageTilt => "damageTiltStrength",
            Opt::GlintSpeed => "glintSpeed",
            Opt::GlintStrength => "glintStrength",
            Opt::HideLightningFlashes => "hideLightningFlashes",
            Opt::MonochromeLogo => "darkMojangStudiosBackground",
            Opt::PanoramaSpeed => "panoramaScrollSpeed",
            Opt::HideSplashTexts => "hideSplashTexts",
            Opt::NarratorHotkey => "narratorHotkey",
            Opt::RotateWithMinecarts => "rotateWithMinecart",
            Opt::HighContrastBlockOutlines => "highContrastBlockOutline",
            Opt::MusicFrequency => "musicFrequency",
            Opt::SoundDevice => "soundDevice",
            Opt::OperatorItemsTab => "operatorItemsTab",
            Opt::QuitShortcuts => "quitShortcuts",
            Opt::CtrlClickEmulatesRightClick => "ctrlClickEmulatesRightClick",
            Opt::ModelPart(i) => MODEL_PART_KEYS[i],
            Opt::AllowServerListing => "allowServerListing",
            Opt::RealmsNotifications => "realmsNotifications",
            Opt::InGameNotification => "inGameNotification",
            Opt::SharePresence => "sharePresence",
            Opt::DirectionalAudio => "directionalAudio",
            Opt::MusicToast => "musicToast",
            _ => return None,
        })
    }

    pub(crate) fn caption(self) -> &'static str {
        match self {
            Opt::TouchMode => "Control scheme",
            Opt::TouchCrosshairGestures => "Touch gestures",
            Opt::TouchAttackButtonLook => "Look while attacking",
            Opt::TouchMouseSensitivity => "Virtual mouse sensitivity",
            Opt::TouchAnalog => "360-degree movement",
            Opt::TouchCircleSize => "Touch circle size",
            Opt::TouchAttackSide => "Attack indicator side",
            Opt::TouchHorizontalMargin => "HUD margins: left / right",
            Opt::TouchVerticalMargin => "HUD margins: top / bottom",
            Opt::WaveyCapes => "Wavey Capes",
            Opt::TouchSensitivity => "Touch sensitivity",
            Opt::TouchSensitivityHorizontal => "Horizontal sensitivity",
            Opt::TouchSensitivityVertical => "Vertical sensitivity",
            Opt::TouchOffhand => "Swap hands button",
            Opt::TouchShield => "Raise shield with",
            Opt::TouchButtonScale => "Control button size",
            Opt::TouchInteract => "Interact button",
            Opt::TouchLeftHand => "Left handed",
            Opt::TouchSprintButton => "Sprint button",
            Opt::TouchSprintToggle => "Toggle sprint button",
            Opt::TouchInventoryControls => "Controls in inventory",
            Opt::TouchDynamicJoystick => "Dynamic joystick",
            Opt::TouchDynamicAreaX => "Dynamic joystick width",
            Opt::TouchDynamicAreaY => "Dynamic joystick height",
            Opt::AndroidGyroscope => "Gyroscope aiming",
            Opt::AndroidGyroSensitivity => "Gyroscope sensitivity",
            Opt::AndroidInputMode => "Input device",
            Opt::TouchSwapJumpSneak => "Swap jump / sneak",
            Opt::TouchAutoSprint => "Auto Sprint",
            Opt::Fov => "options.fov",
            Opt::RenderDistance => "options.renderDistance",
            Opt::SimulationDistance => "options.simulationDistance",
            Opt::Sensitivity => "options.sensitivity",
            Opt::WheelSensitivity => "options.mouseWheelSensitivity",
            Opt::InvertX => "options.invertMouseX",
            Opt::InvertY => "options.invertMouseY",
            Opt::DiscreteScroll => "options.discrete_mouse_scroll",
            Opt::AllowCursorChanges => "options.allowCursorChanges",
            Opt::Volume(_) => "soundCategory.master",
            Opt::SoundDevice => "options.audioDevice",
            Opt::GuiScale => "options.guiScale",
            Opt::DebugGuiScale => "F3 text scale",
            Opt::ViewBobbing => "options.viewBobbing",
            Opt::Gamma => "options.gamma",
            Opt::MaxFps => "options.framerateLimit",
            Opt::Vsync => "options.vsync",
            Opt::Fullscreen => "options.fullscreen",
            Opt::ExclusiveFullscreen => "options.exclusiveFullscreen",
            Opt::ExclusiveMode => "options.fullscreen.exclusive.mode",
            Opt::GraphicsBackend => "options.graphicsApi",
            Opt::TextureFiltering => "options.textureFiltering",
            Opt::MaxAnisotropy => "options.maxAnisotropy",
            Opt::SmoothLighting => "options.ao",
            Opt::Clouds => "options.renderClouds",
            Opt::CloudRange => "options.renderCloudsDistance",
            Opt::Particles => "options.particles",
            Opt::EntityDistance => "options.entityDistanceScaling",
            Opt::EntityShadows => "options.entityShadows",
            Opt::BiomeBlend => "options.biomeBlendRadius",
            Opt::Preset => "options.graphics.preset",
            Opt::Mipmaps => "options.mipmapLevels",
            Opt::WeatherRadius => "options.weatherRadius",
            Opt::ChunkFade => "options.chunkFade",
            Opt::Vignette => "options.vignette",
            Opt::Autosave => "options.autosaveIndicator",
            Opt::CutoutLeaves => "options.cutoutLeaves",
            Opt::ImprovedTransparency => "options.improvedTransparency",
            Opt::AttackIndicator => "options.attackIndicator",
            Opt::InactivityFps => "options.inactivityFpsLimit",
            Opt::ChunkBuilder => "options.prioritizeChunkUpdates",
            Opt::MenuBlur => "options.accessibility.menu_background_blurriness",
            Opt::ToggleCrouch => "key.sneak",
            Opt::ToggleSprint => "key.sprint",
            Opt::ToggleAttack => "key.attack",
            Opt::ToggleUse => "key.use",
            Opt::AutoJump => "options.autoJump",
            Opt::SprintWindow => "options.sprintWindow",
            Opt::QuitShortcuts => "options.quitShortcuts",
            Opt::CtrlClickEmulatesRightClick => "options.ctrlClickEmulatesRightClick",
            Opt::OperatorItemsTab => "options.operatorItemsTab",
            Opt::ChatVisibility => "options.chat.visibility",
            Opt::ChatColors => "options.chat.color",
            Opt::ChatLinks => "options.chat.links",
            Opt::ChatLinksPrompt => "options.chat.links.prompt",
            Opt::ChatOpacity => "options.chat.opacity",
            Opt::TextBackgroundOpacity => "options.accessibility.text_background_opacity",
            Opt::ChatScale => "options.chat.scale",
            Opt::ChatWidth => "options.chat.width",
            Opt::ChatHeightFocused => "options.chat.height.focused",
            Opt::ChatHeightUnfocused => "options.chat.height.unfocused",
            Opt::ChatLineSpacing => "options.chat.line_spacing",
            Opt::AutoSuggestions => "options.autoSuggestCommands",
            Opt::HideMatchedNames => "options.hideMatchedNames",
            Opt::OnlySecureChat => "options.onlyShowSecureChat",
            Opt::SaveChatDrafts => "options.chat.drafts",
            Opt::ReducedDebugInfo => "options.reducedDebugInfo",
            Opt::HighContrast => "options.accessibility.high_contrast",
            Opt::ShowSubtitles => "options.showSubtitles",
            Opt::MusicFrequency => "options.music_frequency",
            Opt::NotificationDisplayTime => "options.notifications.display_time",
            Opt::Narrator => "options.narrator",
            Opt::TextBackground => "options.accessibility.text_background",
            Opt::ChatDelay => "horizon.options.chat_delay",
            Opt::DistortionEffects => "options.screenEffectScale",
            Opt::FovEffects => "options.fovEffectScale",
            Opt::DarknessPulsing => "options.darknessEffectScale",
            Opt::DamageTilt => "options.damageTiltStrength",
            Opt::GlintSpeed => "options.glintSpeed",
            Opt::GlintStrength => "options.glintStrength",
            Opt::HideLightningFlashes => "options.hideLightningFlashes",
            Opt::MonochromeLogo => "options.darkMojangStudiosBackgroundColor",
            Opt::PanoramaSpeed => "options.accessibility.panorama_speed",
            Opt::HideSplashTexts => "options.hideSplashTexts",
            Opt::NarratorHotkey => "options.accessibility.narrator_hotkey",
            Opt::RotateWithMinecarts => "options.rotateWithMinecart",
            Opt::HighContrastBlockOutlines => "options.accessibility.high_contrast_block_outline",
            Opt::ForceUnicode => "options.forceUnicodeFont",
            Opt::JapaneseGlyphs => "options.japaneseGlyphVariants",
            // Horizon's own options: vanilla has no keys for them, so they read
            // the namespace the client bundles (assets/horizon/lang).
            Opt::PadEnabled => "horizon.options.controller",
            Opt::PadVibration => "horizon.options.vibration",
            Opt::PadAdaptiveTriggers => "horizon.options.adaptive_triggers",
            Opt::PadLightbar => "horizon.options.lightbar",
            Opt::PadLookSensitivity => "horizon.options.look_sensitivity",
            Opt::PadInvertX => "horizon.options.invert_x",
            Opt::PadInvertY => "horizon.options.invert_y",
            Opt::PadToggleSneak => "horizon.options.sneak_button",
            Opt::PadMoveDeadzone => "horizon.options.move_deadzone",
            Opt::PadLookDeadzone => "horizon.options.look_deadzone",
            Opt::PadGlyphs => "horizon.options.button_glyphs",
            Opt::PadMenuNav => "horizon.options.menu_navigation",
            Opt::PadKeyboard => "horizon.options.on_screen_keyboard",
            Opt::ModelPart(i) => [
                "options.modelPart.cape",
                "options.modelPart.jacket",
                "options.modelPart.left_sleeve",
                "options.modelPart.right_sleeve",
                "options.modelPart.left_pants_leg",
                "options.modelPart.right_pants_leg",
                "options.modelPart.hat",
            ][i],
            Opt::MainHand => "options.mainHand",
            Opt::AllowServerListing => "options.allowServerListing",
            Opt::RealmsNotifications => "options.realmsNotifications.button",
            Opt::InGameNotification => "options.inGameNotification",
            Opt::SharePresence => "options.sharePresence",
            Opt::DirectionalAudio => "options.directionalAudio",
            Opt::MusicToast => "options.musicToast",
        }
    }
    pub(crate) fn kind(self, s: &Settings) -> Kind {
        let unit = |v: f32, lo: f32, hi: f32| Kind::Slider(((v - lo) / (hi - lo)).clamp(0.0, 1.0));
        match self {
            Opt::FovEffects | Opt::DarknessPulsing => {
                Kind::Slider(s.file.double(self.file_key().unwrap()).sqrt() as f32)
            }
            Opt::DistortionEffects
            | Opt::DamageTilt
            | Opt::GlintSpeed
            | Opt::GlintStrength
            | Opt::PanoramaSpeed => Kind::Slider(s.file.double(self.file_key().unwrap()) as f32),
            Opt::TouchCircleSize => unit(s.touch.circle_size, 16.0, 64.0),
            Opt::TouchDynamicAreaX => unit(s.touch.dynamic_area_x, 0.0, 1.0),
            Opt::TouchDynamicAreaY => unit(s.touch.dynamic_area_y, 0.0, 1.0),
            Opt::TouchHorizontalMargin => unit(s.touch.horizontal_margin, 0.0, 0.12),
            Opt::TouchVerticalMargin => unit(s.touch.vertical_margin, 0.0, 0.12),
            Opt::DebugGuiScale => unit(s.file.int("debugGuiScale").max(0) as f32, 0.0, 6.0),
            Opt::AndroidGyroSensitivity => unit(s.touch.gyro_sensitivity, 0.1, 3.0),
            Opt::TouchSensitivity => unit(s.touch.sensitivity, 0.1, 3.0),
            Opt::TouchSensitivityHorizontal => unit(s.touch.sensitivity_horizontal, 0.1, 3.0),
            Opt::TouchSensitivityVertical => unit(s.touch.sensitivity_vertical, 0.1, 3.0),
            Opt::TouchMouseSensitivity => unit(s.touch.virtual_mouse_sensitivity, 0.25, 3.0),
            Opt::TouchButtonScale => unit(s.touch.button_scale, 0.5, 2.0),
            Opt::Fov => unit(s.fov, 30.0, 110.0),
            Opt::RenderDistance => unit(
                s.render_distance as f32,
                2.0,
                crate::options_file::MAX_RENDER_DISTANCE as f32,
            ),
            Opt::SimulationDistance => unit(s.simulation_distance as f32, 5.0, 32.0),
            Opt::Sensitivity => Kind::Slider(s.sensitivity),
            Opt::WheelSensitivity => unit(s.mouse_wheel_sensitivity, 0.01, 10.0),
            Opt::Volume(i) => Kind::Slider(if i == 0 {
                s.master_volume
            } else {
                s.volumes[i]
            }),
            Opt::Gamma => Kind::Slider(s.gamma),
            Opt::MaxFps => unit(s.max_fps as f32, 10.0, 260.0),
            Opt::CloudRange => unit(s.cloud_range as f32, 2.0, 128.0),
            Opt::EntityDistance => unit(s.entity_distance, 0.5, 5.0),
            Opt::BiomeBlend => unit(s.biome_blend as f32, 0.0, 7.0),
            Opt::Preset => unit(preset_index(&s.graphics_preset) as f32, 0.0, 3.0),
            Opt::Mipmaps => unit(s.mipmap_levels as f32, 0.0, 4.0),
            Opt::MaxAnisotropy => unit(s.file.int("maxAnisotropyBit") as f32, 1.0, 3.0),
            Opt::ExclusiveMode => {
                let last = s.video_modes.len() as f32 - 1.0;
                if last < 0.0 {
                    Kind::Slider(0.0)
                } else {
                    unit(s.video_mode_index() as f32, -1.0, last)
                }
            }
            Opt::WeatherRadius => unit(s.weather_radius as f32, 3.0, 10.0),
            Opt::ChunkFade => unit(s.chunk_fade, 0.0, 2.0),
            Opt::MenuBlur => unit(s.menu_blur as f32, 0.0, 10.0),
            Opt::NotificationDisplayTime => unit(s.notification_display_time, 0.5, 10.0),
            Opt::ChatOpacity => Kind::Slider(s.chat_opacity),
            Opt::TextBackgroundOpacity => Kind::Slider(s.text_background_opacity),
            Opt::ChatScale => Kind::Slider(s.chat_scale),
            Opt::ChatWidth => Kind::Slider(s.chat_width),
            Opt::ChatHeightFocused => Kind::Slider(s.chat_height_focused),
            Opt::ChatHeightUnfocused => Kind::Slider(s.chat_height_unfocused),
            Opt::ChatLineSpacing => Kind::Slider(s.chat_line_spacing),
            Opt::PadLookSensitivity => Kind::Slider(s.controller.look_sensitivity),
            Opt::PadMoveDeadzone => unit(s.controller.move_deadzone, 0.0, 0.5),
            Opt::PadLookDeadzone => unit(s.controller.look_deadzone, 0.0, 0.5),
            Opt::SprintWindow => unit(s.sprint_window as f32, 0.0, 10.0),
            _ => Kind::Cycle,
        }
    }
    /// OptionInstance's static or value-dependent tooltip translation.
    fn tooltip_key(self, s: &Settings) -> String {
        let key = match self {
            Opt::InactivityFps => {
                if s.inactivity_fps_limit == "minimized" {
                    "options.inactivityFpsLimit.minimized"
                } else {
                    "options.inactivityFpsLimit.afk"
                }
            }
            Opt::ChunkBuilder => [
                "options.prioritizeChunkUpdates.none",
                "options.prioritizeChunkUpdates.byPlayer",
                "options.prioritizeChunkUpdates.nearby",
            ][usize::from(s.prioritize_chunk_updates.min(2))],
            // Options.exclusiveFullscreen: a tooltip per value.
            Opt::ExclusiveFullscreen => {
                if s.file.bool("exclusiveFullscreen") {
                    "options.exclusiveFullscreen.on"
                } else {
                    "options.exclusiveFullscreen.off"
                }
            }
            Opt::TextureFiltering => [
                "options.textureFiltering.none",
                "options.textureFiltering.rgss",
                "options.textureFiltering.anisotropic",
            ][s.file.int("textureFiltering").clamp(0, 2) as usize],
            // InputQuirks.REPLACE_CTRL_KEY_WITH_CMD_KEY: Cmd+B on macOS.
            Opt::NarratorHotkey if cfg!(target_os = "macos") => {
                "options.accessibility.narrator_hotkey.mac"
            }
            _ => self.caption(),
        };
        format!("{key}.tooltip")
    }
    /// A slider's position (0..1), or `None` for a cycle button.
    pub fn slider_position(self, s: &Settings) -> Option<f32> {
        match self.kind(s) {
            Kind::Slider(v) => Some(v),
            Kind::Cycle => None,
        }
    }
    /// The discrete step count for stepped sliders, or `None` if continuous.
    pub fn slider_steps(self) -> Option<u32> {
        match self {
            Opt::Fov => Some(80),
            Opt::RenderDistance => Some((crate::options_file::MAX_RENDER_DISTANCE - 2) as u32),
            Opt::SimulationDistance => Some(27),
            Opt::MaxFps => Some(25),
            Opt::CloudRange => Some(126),
            Opt::EntityDistance => Some(18),
            Opt::BiomeBlend => Some(7),
            Opt::Preset => Some(3),
            Opt::Mipmaps => Some(4),
            Opt::WeatherRadius => Some(7),
            Opt::ChunkFade => Some(40),
            Opt::MenuBlur => Some(10),
            Opt::NotificationDisplayTime => Some(95),
            Opt::PadMoveDeadzone | Opt::PadLookDeadzone => Some(50),
            Opt::SprintWindow => Some(10),
            _ => None,
        }
    }
    /// Step a slider forward or backward, derived from its own slider definition and step count.
    pub fn step_slider(self, s: &mut Settings, forward: bool, width: f32) {
        if !self.available() {
            return;
        }
        let Some(pos) = self.slider_position(s) else {
            return;
        };
        let next_pos = if let Some(steps) = self.slider_steps() {
            let steps = steps as f32;
            let current = (pos * steps).round();
            let next = if forward {
                current + 1.0
            } else {
                current - 1.0
            };
            (next / steps).clamp(0.0, 1.0)
        } else {
            let delta = 1.0 / (width - 8.0).max(1.0);
            if forward {
                (pos + delta).min(1.0)
            } else {
                (pos - delta).max(0.0)
            }
        };
        set_slider(self, s, next_pos);
    }
    /// The widget message (OptionInstance.toString / CycleButton full name).
    pub fn label(self, s: &Settings) -> Text {
        let c = self.caption();
        let touch_value = match self {
            Opt::TouchMode => Some(
                crate::touch::Mode::SCHEMES
                    .iter()
                    .find(|(mode, split, _)| {
                        *mode == s.touch.mode
                            && (!matches!(mode, crate::touch::Mode::Dpad | crate::touch::Mode::Tap)
                                || *split == s.touch.split_controls)
                    })
                    .map_or("Joystick & aim crosshair", |(_, _, label)| *label)
                    .to_owned(),
            ),
            Opt::TouchCircleSize => Some(format!("{} px", s.touch.circle_size.round())),
            Opt::TouchAttackSide => Some(
                if s.touch.attack_indicator_left {
                    "Left"
                } else {
                    "Right"
                }
                .into(),
            ),
            Opt::TouchHorizontalMargin => {
                Some(format!("{:.1}%", s.touch.horizontal_margin * 100.0))
            }
            Opt::TouchVerticalMargin => Some(format!("{:.1}%", s.touch.vertical_margin * 100.0)),
            Opt::DebugGuiScale => Some(match s.file.int("debugGuiScale") {
                n if n <= 0 => "Auto".into(),
                n => format!("{n}x"),
            }),
            Opt::AndroidGyroscope => Some(if s.touch.gyroscope { "ON" } else { "OFF" }.into()),
            Opt::AndroidGyroSensitivity => {
                Some(format!("{:.0}%", s.touch.gyro_sensitivity * 100.0))
            }
            Opt::TouchSensitivity => Some(format!("{:.0}%", s.touch.sensitivity * 100.0)),
            Opt::TouchSensitivityHorizontal => {
                Some(format!("{:.0}%", s.touch.sensitivity_horizontal * 100.0))
            }
            Opt::TouchSensitivityVertical => {
                Some(format!("{:.0}%", s.touch.sensitivity_vertical * 100.0))
            }
            Opt::TouchOffhand => Some(if s.touch.offhand_button { "On" } else { "Off" }.into()),
            Opt::TouchShield => Some(
                if s.touch.shield_button {
                    "Button"
                } else {
                    "Sneak"
                }
                .into(),
            ),
            Opt::TouchMouseSensitivity => {
                Some(format!("{:.0}%", s.touch.virtual_mouse_sensitivity * 100.0))
            }
            Opt::TouchAttackButtonLook => Some(
                if s.touch.attack_button_look {
                    "ON"
                } else {
                    "OFF"
                }
                .into(),
            ),
            Opt::TouchCrosshairGestures => Some(
                if s.touch.crosshair_gestures {
                    "ON"
                } else {
                    "OFF"
                }
                .into(),
            ),
            Opt::TouchButtonScale => Some(format!("{:.0}%", s.touch.button_scale * 100.0)),
            Opt::TouchAnalog => Some(if s.touch.analog_movement { "ON" } else { "OFF" }.into()),
            Opt::TouchInteract => Some(
                if s.touch.contextual_interact {
                    "ON"
                } else {
                    "OFF"
                }
                .into(),
            ),
            Opt::TouchLeftHand => Some(if s.touch.left_handed { "ON" } else { "OFF" }.into()),
            Opt::TouchSprintButton => Some(if s.touch.sprint_button { "ON" } else { "OFF" }.into()),
            Opt::TouchSprintToggle => Some(if s.touch.sprint_toggle { "ON" } else { "OFF" }.into()),
            Opt::TouchInventoryControls => Some(
                if s.touch.inventory_controls {
                    "ON"
                } else {
                    "OFF"
                }
                .into(),
            ),
            Opt::TouchDynamicJoystick => Some(
                if s.touch.dynamic_joystick {
                    "ON"
                } else {
                    "OFF"
                }
                .into(),
            ),
            Opt::TouchDynamicAreaX => Some(format!("{:.0}%", s.touch.dynamic_area_x * 100.0)),
            Opt::TouchDynamicAreaY => Some(format!("{:.0}%", s.touch.dynamic_area_y * 100.0)),
            Opt::AndroidInputMode => Some(crate::android_runtime::input_mode().label().into()),
            Opt::TouchSwapJumpSneak => {
                Some(if s.touch.swap_jump_sneak { "ON" } else { "OFF" }.into())
            }
            Opt::TouchAutoSprint => Some(
                if s.touch.sprint_with_joystick {
                    "ON"
                } else {
                    "OFF"
                }
                .into(),
            ),
            _ => None,
        };
        if let Some(value) = touch_value {
            return Text::literal(format!("{c}: {value}"));
        }
        match self {
            Opt::ChatDelay => tr("options.chat.delay_none"),
            Opt::FovEffects
            | Opt::DarknessPulsing
            | Opt::DistortionEffects
            | Opt::DamageTilt
            | Opt::GlintSpeed
            | Opt::GlintStrength => {
                let value = s.file.double(self.file_key().unwrap()) as f32;
                if value == 0.0 {
                    generic(c, tr("options.off"))
                } else {
                    percent(c, value)
                }
            }
            Opt::PanoramaSpeed => percent(c, s.file.double("panoramaScrollSpeed") as f32),
            Opt::SprintWindow => {
                let value = if s.sprint_window == 0 {
                    tr("options.off")
                } else {
                    Text::tr("options.value", &[&s.sprint_window])
                };
                generic(c, value)
            }
            Opt::Fov => match s.fov as i32 {
                70 => generic(c, tr("options.fov.min")),
                110 => generic(c, tr("options.fov.max")),
                v => generic(c, Text::literal(v.to_string())),
            },
            Opt::RenderDistance => generic(c, Text::tr("options.chunks", &[&s.render_distance])),
            Opt::SimulationDistance => {
                generic(c, Text::tr("options.chunks", &[&s.simulation_distance]))
            }
            Opt::Sensitivity => {
                if s.sensitivity == 0.0 {
                    generic(c, tr("options.sensitivity.min"))
                } else if s.sensitivity == 1.0 {
                    generic(c, tr("options.sensitivity.max"))
                } else {
                    percent(c, 2.0 * s.sensitivity)
                }
            }
            Opt::WheelSensitivity => generic(
                c,
                Text::literal(format!("{:.2}", s.mouse_wheel_sensitivity)),
            ),
            Opt::Volume(i) => {
                let v = if i == 0 {
                    s.master_volume
                } else {
                    s.volumes[i]
                };
                let caption = format!("soundCategory.{}", SOUND_SOURCES[i]);
                if v == 0.0 {
                    generic(&caption, tr("options.off"))
                } else {
                    percent(&caption, v)
                }
            }
            Opt::GuiScale => {
                let value = if s.gui_scale == 0 {
                    tr("options.guiScale.auto")
                } else {
                    Text::literal(s.gui_scale.to_string())
                };
                generic(c, value)
            }
            Opt::Gamma => match (f64::from(s.gamma) * 100.0) as i32 {
                0 => generic(c, tr("options.gamma.min")),
                50 => generic(c, tr("options.gamma.default")),
                100 => generic(c, tr("options.gamma.max")),
                v => generic(c, Text::literal(v.to_string())),
            },
            Opt::MaxFps => {
                if s.max_fps >= 260 {
                    generic(c, tr("options.framerateLimit.max"))
                } else {
                    generic(c, Text::tr("options.framerate", &[&s.max_fps]))
                }
            }
            Opt::CloudRange => generic(c, Text::tr("options.chunks", &[&s.cloud_range])),
            Opt::EntityDistance => percent(c, s.entity_distance),
            Opt::BiomeBlend => generic(
                c,
                tr(&format!(
                    "options.biomeBlendRadius.{}",
                    s.biome_blend * 2 + 1
                )),
            ),
            Opt::Preset => generic(c, tr(&format!("options.graphics.{}", s.graphics_preset))),
            Opt::MaxAnisotropy => match s.file.int("maxAnisotropyBit") {
                0 => generic(c, tr("options.off")),
                bit => generic(c, Text::tr("options.multiplier", &[&(1 << bit)])),
            },
            Opt::ExclusiveMode => match s.video_modes.get(s.video_mode_index().max(0) as usize) {
                None if s.video_modes.is_empty() => tr("options.fullscreen.unavailable"),
                Some(mode) if s.video_mode_index() >= 0 => generic(
                    c,
                    Text::tr(
                        "options.fullscreen.entry",
                        &[
                            &mode.width,
                            &mode.height,
                            &mode.refresh_rate_label(),
                            &mode.bits(),
                        ],
                    ),
                ),
                _ => generic(c, tr("options.fullscreen.current")),
            },
            Opt::Mipmaps => {
                if s.mipmap_levels == 0 {
                    generic(c, tr("options.off"))
                } else {
                    generic(c, Text::literal(s.mipmap_levels.to_string()))
                }
            }
            Opt::WeatherRadius => generic(c, Text::tr("options.blocks", &[&s.weather_radius])),
            Opt::ChunkFade => {
                if s.chunk_fade <= 0.0 {
                    tr("options.chunkFade.none")
                } else {
                    Text::tr(
                        "options.chunkFade.seconds",
                        &[&format!("{:.2}", s.chunk_fade)],
                    )
                }
            }
            Opt::MenuBlur => {
                if s.menu_blur == 0 {
                    generic(c, tr("options.off"))
                } else {
                    generic(c, Text::literal(s.menu_blur.to_string()))
                }
            }
            Opt::ChatOpacity => percent(c, s.chat_opacity * 0.9 + 0.1),
            Opt::TextBackgroundOpacity => percent(c, s.text_background_opacity),
            Opt::ChatScale => {
                if s.chat_scale == 0.0 {
                    generic(c, tr("options.off"))
                } else {
                    percent(c, s.chat_scale)
                }
            }
            Opt::ChatWidth => chat_px(c, (s.chat_width * 280.0 + 40.0).floor()),
            Opt::ChatHeightFocused => chat_px(c, (s.chat_height_focused * 160.0 + 20.0).floor()),
            Opt::ChatHeightUnfocused => {
                chat_px(c, (s.chat_height_unfocused * 160.0 + 20.0).floor())
            }
            Opt::ChatLineSpacing => percent(c, s.chat_line_spacing),
            Opt::NotificationDisplayTime => generic(
                c,
                Text::tr(
                    "options.multiplier",
                    &[&format!("{:.1}", s.notification_display_time)],
                ),
            ),
            Opt::PadLookSensitivity => percent(c, 2.0 * s.controller.look_sensitivity),
            Opt::PadMoveDeadzone | Opt::PadLookDeadzone => {
                let v = if self == Opt::PadMoveDeadzone {
                    s.controller.move_deadzone
                } else {
                    s.controller.look_deadzone
                };
                Text::translate(
                    "options.percent_value",
                    &[
                        tr(c),
                        Text::literal(((v * 100.0).round() as i32).to_string()),
                    ],
                )
            }
            _ => generic(c, self.value_text(s)),
        }
    }
    fn value_text(self, s: &Settings) -> Text {
        match self {
            Opt::TextBackground => tr(if s.file.bool("backgroundForChatOnly") {
                "options.accessibility.text_background.chat"
            } else {
                "options.accessibility.text_background.everywhere"
            }),
            // Options.narrator's caption: the status while the narrator is
            // there, "Not Available" otherwise.
            Opt::Narrator => tr(if horizon_narrator::is_active() {
                s.narrator().key()
            } else {
                "options.narrator.notavailable"
            }),
            Opt::ChatDelay => tr("options.chat.delay_none"),
            Opt::HideLightningFlashes => on_off(s.file.bool("hideLightningFlashes")),
            Opt::MonochromeLogo => on_off(s.file.bool("darkMojangStudiosBackground")),
            Opt::HideSplashTexts => on_off(s.file.bool("hideSplashTexts")),
            Opt::HideMatchedNames
            | Opt::OnlySecureChat
            | Opt::SaveChatDrafts
            | Opt::ModelPart(_)
            | Opt::AllowServerListing
            | Opt::RealmsNotifications
            | Opt::InGameNotification
            | Opt::DirectionalAudio => on_off(s.file.bool(self.file_key().unwrap())),
            Opt::MainHand => tr(if s.main_hand_left {
                "options.mainHand.left"
            } else {
                "options.mainHand.right"
            }),
            Opt::WaveyCapes => on_off(crate::skins::appearance::wavey_capes_enabled()),
            Opt::SharePresence => tr([
                "options.sharePresence.none",
                "options.sharePresence.limited",
                "options.sharePresence.all",
            ][s.file.int("sharePresence").clamp(0, 2) as usize]),
            Opt::MusicToast => tr([
                "options.musicToast.never",
                "options.musicToast.pauseMenu",
                "options.musicToast.pauseMenuAndToast",
            ][s.file.int("musicToast").clamp(0, 2) as usize]),
            Opt::NarratorHotkey => on_off(s.file.bool("narratorHotkey")),
            Opt::RotateWithMinecarts => on_off(s.file.bool("rotateWithMinecart")),
            Opt::HighContrastBlockOutlines => on_off(s.file.bool("highContrastBlockOutline")),
            Opt::InvertX => on_off(s.invert_x),
            Opt::InvertY => on_off(s.invert_y),
            Opt::DiscreteScroll => on_off(s.discrete_scroll),
            Opt::AllowCursorChanges => on_off(s.allow_cursor_changes),
            Opt::ViewBobbing => on_off(s.view_bobbing),
            Opt::Vsync => on_off(s.vsync),
            Opt::Fullscreen => on_off(s.fullscreen),
            Opt::ExclusiveFullscreen => on_off(s.file.bool("exclusiveFullscreen")),
            Opt::TextureFiltering => tr([
                "options.textureFiltering.none",
                "options.textureFiltering.rgss",
                "options.textureFiltering.anisotropic",
            ][s.file.int("textureFiltering").clamp(0, 2) as usize]),
            Opt::GraphicsBackend => tr(
                match if cfg!(target_os = "android") {
                    crate::android_runtime::graphics_api()
                } else {
                    s.horizon.api
                } {
                    crate::graphics::GraphicsApi::OpenGl => "options.graphicsApi.opengl",
                    crate::graphics::GraphicsApi::Vulkan => "options.graphicsApi.vulkan",
                    _ => "options.graphicsApi.default",
                },
            ),
            Opt::SmoothLighting => on_off(s.smooth_lighting),
            Opt::Clouds => tr(match s.clouds.as_str() {
                "false" => "options.off",
                "fast" => "options.clouds.fast",
                _ => "options.clouds.fancy",
            }),
            Opt::Particles => tr([
                "options.particles.all",
                "options.particles.decreased",
                "options.particles.minimal",
            ][usize::from(s.particles.min(2))]),
            Opt::EntityShadows => on_off(s.entity_shadows),
            Opt::Vignette => on_off(s.vignette),
            Opt::Autosave => on_off(s.autosave_indicator),
            Opt::CutoutLeaves => on_off(s.cutout_leaves),
            Opt::ImprovedTransparency => on_off(s.improved_transparency),
            Opt::AttackIndicator => tr([
                "options.off",
                "options.attack.crosshair",
                "options.attack.hotbar",
            ][usize::from(s.attack_indicator.min(2))]),
            Opt::InactivityFps => tr(if s.inactivity_fps_limit == "minimized" {
                "options.inactivityFpsLimit.minimized"
            } else {
                "options.inactivityFpsLimit.afk"
            }),
            Opt::ChunkBuilder => tr([
                "options.prioritizeChunkUpdates.none",
                "options.prioritizeChunkUpdates.byPlayer",
                "options.prioritizeChunkUpdates.nearby",
            ][usize::from(s.prioritize_chunk_updates.min(2))]),
            Opt::ToggleCrouch => tr(if s.toggle_crouch {
                "options.key.toggle"
            } else {
                "options.key.hold"
            }),
            Opt::ToggleSprint => tr(if s.toggle_sprint {
                "options.key.toggle"
            } else {
                "options.key.hold"
            }),
            Opt::ToggleAttack => tr(if s.toggle_attack {
                "options.key.toggle"
            } else {
                "options.key.hold"
            }),
            Opt::ToggleUse => tr(if s.toggle_use {
                "options.key.toggle"
            } else {
                "options.key.hold"
            }),
            Opt::AutoJump => on_off(s.auto_jump),
            Opt::QuitShortcuts => on_off(s.quit_shortcuts),
            Opt::CtrlClickEmulatesRightClick => on_off(s.ctrl_click_emulates_right_click),
            Opt::OperatorItemsTab => on_off(s.operator_items_tab),
            Opt::ChatVisibility => tr([
                "options.chat.visibility.full",
                "options.chat.visibility.system",
                "options.chat.visibility.hidden",
            ][usize::from(s.chat_visibility.min(2))]),
            Opt::ChatColors => on_off(s.chat_colors),
            Opt::ChatLinks => on_off(s.chat_links),
            Opt::ChatLinksPrompt => on_off(s.chat_links_prompt),
            Opt::AutoSuggestions => on_off(s.auto_suggestions),
            Opt::ReducedDebugInfo => on_off(s.reduced_debug_info),
            Opt::HighContrast => on_off(s.high_contrast),
            Opt::ShowSubtitles => on_off(s.show_subtitles),
            Opt::SoundDevice => {
                if s.sound_device.is_empty() {
                    tr("options.audioDevice.default")
                } else {
                    Text::literal(&s.sound_device)
                }
            }
            Opt::MusicFrequency => tr([
                "options.music_frequency.default",
                "options.music_frequency.frequent",
                "options.music_frequency.constant",
            ][s.file.int("musicFrequency").clamp(0, 2) as usize]),
            Opt::ForceUnicode => on_off(s.force_unicode),
            Opt::JapaneseGlyphs => on_off(s.japanese_glyphs),
            Opt::PadEnabled => on_off(s.controller.enabled),
            Opt::PadVibration => on_off(s.controller.vibration),
            Opt::PadAdaptiveTriggers => on_off(s.controller.adaptive_triggers),
            Opt::PadInvertX => on_off(s.controller.invert_x),
            Opt::PadInvertY => on_off(s.controller.invert_y),
            Opt::PadToggleSneak => tr(if s.controller.toggle_sneak {
                "options.key.toggle"
            } else {
                "options.key.hold"
            }),
            Opt::PadLightbar => tr(match s.controller.lightbar {
                gamepad::Lightbar::Health => "horizon.options.lightbar.health",
                gamepad::Lightbar::Dimension => "horizon.options.lightbar.dimension",
                gamepad::Lightbar::Off => "options.off",
            }),
            Opt::PadGlyphs => tr(match s.controller.glyphs {
                GlyphStyle::Auto => "horizon.options.glyphs.auto",
                GlyphStyle::Xbox => "horizon.options.glyphs.xbox",
                GlyphStyle::PlayStation => "horizon.options.glyphs.playstation",
                GlyphStyle::Nintendo => "horizon.options.glyphs.nintendo",
            }),
            Opt::PadMenuNav => tr(match s.controller.menu_nav {
                gamepad::MenuNav::Focus => "horizon.options.menu_focus",
                gamepad::MenuNav::Pointer => "horizon.options.menu_pointer",
            }),
            Opt::PadKeyboard => tr(match s.controller.keyboard {
                gamepad::TextKeyboard::Auto => "horizon.options.keyboard.auto",
                gamepad::TextKeyboard::Horizon => "horizon.options.keyboard.horizon",
                gamepad::TextKeyboard::Steam => "horizon.options.keyboard.steam",
            }),
            _ => Text::empty(),
        }
    }
    /// Set a slider from its 0..1 position (OptionInstance value sets).
    pub fn set_slider(self, s: &mut Settings, v: f32) {
        if !self.available() {
            return;
        }
        let v = v.clamp(0.0, 1.0);
        let step = |lo: f32, hi: f32| (lo + v * (hi - lo)).round();
        match self {
            Opt::TouchCircleSize => s.touch.circle_size = step(16.0, 64.0),
            Opt::TouchDynamicAreaX => s.touch.dynamic_area_x = (v * 100.0).round() / 100.0,
            Opt::TouchDynamicAreaY => s.touch.dynamic_area_y = (v * 100.0).round() / 100.0,
            Opt::TouchHorizontalMargin => s.touch.horizontal_margin = (v * 120.0).round() / 1000.0,
            Opt::TouchVerticalMargin => s.touch.vertical_margin = (v * 120.0).round() / 1000.0,
            Opt::DebugGuiScale => s.file.set(
                "debugGuiScale",
                crate::options_file::V::Int(step(0.0, 6.0) as i32),
            ),
            Opt::AndroidGyroSensitivity => s.touch.gyro_sensitivity = 0.1 + v * 2.9,
            Opt::TouchSensitivity => s.touch.sensitivity = 0.1 + v * 2.9,
            Opt::TouchSensitivityHorizontal => s.touch.sensitivity_horizontal = 0.1 + v * 2.9,
            Opt::TouchSensitivityVertical => s.touch.sensitivity_vertical = 0.1 + v * 2.9,
            Opt::TouchMouseSensitivity => s.touch.virtual_mouse_sensitivity = 0.25 + v * 2.75,
            Opt::TouchButtonScale => s.touch.button_scale = 0.5 + v * 1.5,
            Opt::FovEffects | Opt::DarknessPulsing => s.file.set(
                self.file_key().unwrap(),
                crate::options_file::V::Double(f64::from(v).powi(2)),
            ),
            Opt::DistortionEffects
            | Opt::DamageTilt
            | Opt::PanoramaSpeed
            | Opt::GlintSpeed
            | Opt::GlintStrength => s.file.set(
                self.file_key().unwrap(),
                crate::options_file::V::Double(f64::from(v)),
            ),
            Opt::Fov => s.fov = step(30.0, 110.0),
            Opt::RenderDistance => {
                s.render_distance =
                    step(2.0, crate::options_file::MAX_RENDER_DISTANCE as f32) as i32
            }
            Opt::SimulationDistance => s.simulation_distance = step(5.0, 32.0) as i32,
            Opt::Sensitivity => s.sensitivity = v,
            Opt::WheelSensitivity => s.mouse_wheel_sensitivity = 0.01 + v * 9.99,
            Opt::Volume(0) => s.master_volume = v,
            Opt::Volume(i) => s.volumes[i] = v,
            Opt::Gamma => s.gamma = v,
            Opt::MaxFps => s.max_fps = (step(1.0, 26.0) as u32) * 10,
            Opt::CloudRange => s.cloud_range = step(2.0, 128.0) as i32,
            Opt::EntityDistance => s.entity_distance = step(2.0, 20.0) / 4.0,
            Opt::BiomeBlend => s.biome_blend = step(0.0, 7.0) as i32,
            Opt::Preset => s.graphics_preset = PRESETS[step(0.0, 3.0) as usize].into(),
            Opt::Mipmaps => s.mipmap_levels = step(0.0, 4.0) as i32,
            Opt::MaxAnisotropy => s.file.set(
                "maxAnisotropyBit",
                crate::options_file::V::Int(step(1.0, 3.0) as i32),
            ),
            Opt::ExclusiveMode => {
                // Window.setPreferredFullscreenVideoMode: -1 is the desktop's own mode.
                let Some(last) = s.video_modes.len().checked_sub(1) else {
                    return;
                };
                let index = step(-1.0, last as f32) as i32;
                s.file.fullscreen_resolution = usize::try_from(index)
                    .ok()
                    .map(|i| s.video_modes[i].write());
            }
            Opt::WeatherRadius => s.weather_radius = step(3.0, 10.0) as i32,
            Opt::ChunkFade => s.chunk_fade = step(0.0, 40.0) / 20.0,
            Opt::MenuBlur => s.menu_blur = step(0.0, 10.0) as i32,
            Opt::NotificationDisplayTime => s.notification_display_time = step(5.0, 100.0) / 10.0,
            Opt::ChatOpacity => s.chat_opacity = v,
            Opt::TextBackgroundOpacity => s.text_background_opacity = v,
            Opt::ChatScale => s.chat_scale = v,
            Opt::ChatWidth => s.chat_width = v,
            Opt::ChatHeightFocused => s.chat_height_focused = v,
            Opt::ChatHeightUnfocused => s.chat_height_unfocused = v,
            Opt::ChatLineSpacing => s.chat_line_spacing = v,
            Opt::PadLookSensitivity => s.controller.look_sensitivity = v,
            Opt::PadMoveDeadzone => s.controller.move_deadzone = step(0.0, 50.0) / 100.0,
            Opt::PadLookDeadzone => s.controller.look_deadzone = step(0.0, 50.0) / 100.0,
            Opt::SprintWindow => s.sprint_window = step(0.0, 10.0) as i32,
            _ => {}
        }
        if self.affects_preset() {
            s.graphics_preset = "custom".into();
        }
    }
    fn affects_preset(self) -> bool {
        matches!(
            self,
            Opt::RenderDistance
                | Opt::SimulationDistance
                | Opt::SmoothLighting
                | Opt::Clouds
                | Opt::CloudRange
                | Opt::Particles
                | Opt::EntityDistance
                | Opt::EntityShadows
                | Opt::BiomeBlend
                | Opt::Mipmaps
                | Opt::WeatherRadius
                | Opt::CutoutLeaves
                | Opt::ImprovedTransparency
                | Opt::MenuBlur
                | Opt::ChunkBuilder
                | Opt::TextureFiltering
                | Opt::MaxAnisotropy
        )
    }
    /// Advance a cycle button (CycleButton.cycleValue).
    pub fn cycle(self, s: &mut Settings, back: bool, framebuffer: [i32; 2]) {
        if !self.available() {
            return;
        }
        let next = |n: u8, count: u8| {
            if back {
                (n + count - 1) % count
            } else {
                (n + 1) % count
            }
        };
        match self {
            Opt::TouchMode => {
                let i = crate::touch::Mode::SCHEMES
                    .iter()
                    .position(|(mode, split, _)| {
                        *mode == s.touch.mode
                            && (!matches!(mode, crate::touch::Mode::Dpad | crate::touch::Mode::Tap)
                                || *split == s.touch.split_controls)
                    })
                    .unwrap_or(0);
                let (mode, split, _) = crate::touch::Mode::SCHEMES
                    [usize::from(next(i as u8, crate::touch::Mode::SCHEMES.len() as u8))];
                s.touch.mode = mode;
                s.touch.split_controls = split;
            }
            Opt::AndroidGyroscope => s.touch.gyroscope ^= true,
            Opt::TouchAnalog => s.touch.analog_movement ^= true,
            Opt::TouchInteract => s.touch.contextual_interact ^= true,
            Opt::TouchOffhand => s.touch.offhand_button ^= true,
            Opt::TouchShield => s.touch.shield_button ^= true,
            Opt::TouchLeftHand => s.touch.left_handed ^= true,
            Opt::TouchSprintButton => s.touch.sprint_button ^= true,
            Opt::TouchSprintToggle => s.touch.sprint_toggle ^= true,
            Opt::TouchInventoryControls => s.touch.inventory_controls ^= true,
            Opt::TouchDynamicJoystick => s.touch.dynamic_joystick ^= true,
            Opt::TouchCrosshairGestures => s.touch.crosshair_gestures ^= true,
            Opt::TouchAttackButtonLook => s.touch.attack_button_look ^= true,
            Opt::AndroidInputMode => {
                let all = crate::android_gamepad::InputMode::ALL;
                let i = all
                    .iter()
                    .position(|m| *m == crate::android_runtime::input_mode())
                    .unwrap_or(0);
                crate::android_runtime::configure_input(
                    all[usize::from(next(i as u8, all.len() as u8))],
                );
            }
            Opt::TouchAttackSide => s.touch.attack_indicator_left ^= true,
            Opt::TouchSwapJumpSneak => s.touch.swap_jump_sneak ^= true,
            Opt::TouchAutoSprint => s.touch.sprint_with_joystick ^= true,
            Opt::GuiScale => {
                let auto_max = crate::window::calculate_scale(framebuffer, 0, s.force_unicode) as u32;
                #[cfg(target_os = "android")]
                let max = auto_max.max(4).min(
                    (framebuffer[0].max(1) / 80)
                        .min(framebuffer[1].max(1) / 60)
                        .max(1) as u32,
                );
                #[cfg(not(target_os = "android"))]
                let max = auto_max;
                let value = s.gui_scale.min(max);
                s.gui_scale = if back {
                    if value == 0 { max } else { value - 1 }
                } else if value == max {
                    0
                } else {
                    value + 1
                };
            }
            Opt::TextBackground
            | Opt::HideLightningFlashes
            | Opt::HideSplashTexts
            | Opt::HighContrastBlockOutlines
            | Opt::MonochromeLogo
            | Opt::HideMatchedNames
            | Opt::OnlySecureChat
            | Opt::SaveChatDrafts
            | Opt::ModelPart(_)
            | Opt::AllowServerListing
            | Opt::RealmsNotifications
            | Opt::InGameNotification
            | Opt::DirectionalAudio
            | Opt::NarratorHotkey => {
                let key = self.file_key().unwrap();
                s.file
                    .set(key, crate::options_file::V::Bool(!s.file.bool(key)));
            }
            // OptionInstance.Enum over NarratorStatus.values().
            Opt::Narrator => {
                let n = next(s.narrator().id() as u8, 4);
                s.set_narrator(horizon_narrator::Status::by_id(i32::from(n)));
            }
            Opt::InvertX => s.invert_x = !s.invert_x,
            Opt::InvertY => s.invert_y = !s.invert_y,
            Opt::DiscreteScroll => s.discrete_scroll = !s.discrete_scroll,
            Opt::AllowCursorChanges => s.allow_cursor_changes = !s.allow_cursor_changes,
            Opt::ViewBobbing => s.view_bobbing = !s.view_bobbing,
            Opt::Vsync => s.vsync = !s.vsync,
            Opt::Fullscreen => s.fullscreen = !s.fullscreen,
            Opt::ExclusiveFullscreen => {
                let on = s.file.bool("exclusiveFullscreen");
                s.file
                    .set("exclusiveFullscreen", crate::options_file::V::Bool(!on));
            }
            Opt::TextureFiltering => {
                let n = next(s.file.int("textureFiltering").clamp(0, 2) as u8, 3);
                s.file.set(
                    "textureFiltering",
                    crate::options_file::V::Int(i32::from(n)),
                );
            }
            Opt::GraphicsBackend => {
                // PreferredGraphicsApi: Default, OpenGL, Vulkan; a platform lacking one skips it.
                use crate::graphics::GraphicsApi::{Auto, OpenGl, Vulkan};
                let offered: Vec<_> = [Auto, OpenGl, Vulkan]
                    .into_iter()
                    .filter(|a| crate::graphics::GraphicsApi::choices().contains(a))
                    .collect();
                let at = offered
                    .iter()
                    .position(|a| *a == s.horizon.api)
                    .unwrap_or(0);
                let count = offered.len();
                let api = offered[if back {
                    (at + count - 1) % count
                } else {
                    (at + 1) % count
                }];
                s.horizon.api = api;
                s.file.set_name(
                    "preferredGraphicsBackend",
                    match api {
                        OpenGl => "opengl",
                        Vulkan => "vulkan",
                        _ => "default",
                    },
                );
            }
            Opt::SmoothLighting => s.smooth_lighting = !s.smooth_lighting,
            Opt::Clouds => {
                let order = ["false", "fast", "true"];
                let i = order.iter().position(|c| *c == s.clouds).unwrap_or(2) as u8;
                s.clouds = order[usize::from(next(i, 3))].into();
            }
            Opt::Particles => s.particles = next(s.particles, 3),
            Opt::EntityShadows => s.entity_shadows = !s.entity_shadows,
            Opt::Vignette => s.vignette = !s.vignette,
            Opt::Autosave => s.autosave_indicator = !s.autosave_indicator,
            Opt::CutoutLeaves => s.cutout_leaves = !s.cutout_leaves,
            Opt::ImprovedTransparency => s.improved_transparency = !s.improved_transparency,
            Opt::AttackIndicator => s.attack_indicator = next(s.attack_indicator, 3),
            Opt::InactivityFps => {
                s.inactivity_fps_limit = if s.inactivity_fps_limit == "afk" {
                    "minimized".into()
                } else {
                    "afk".into()
                }
            }
            Opt::ChunkBuilder => s.prioritize_chunk_updates = next(s.prioritize_chunk_updates, 3),
            Opt::ToggleCrouch => s.toggle_crouch = !s.toggle_crouch,
            Opt::ToggleSprint => s.toggle_sprint = !s.toggle_sprint,
            Opt::ToggleAttack => s.toggle_attack = !s.toggle_attack,
            Opt::ToggleUse => s.toggle_use = !s.toggle_use,
            Opt::AutoJump => s.auto_jump = !s.auto_jump,
            Opt::QuitShortcuts => s.quit_shortcuts = !s.quit_shortcuts,
            Opt::CtrlClickEmulatesRightClick => {
                s.ctrl_click_emulates_right_click = !s.ctrl_click_emulates_right_click
            }
            Opt::OperatorItemsTab => s.operator_items_tab = !s.operator_items_tab,
            Opt::ChatVisibility => s.chat_visibility = next(s.chat_visibility, 3),
            Opt::ChatColors => s.chat_colors = !s.chat_colors,
            Opt::ChatLinks => s.chat_links = !s.chat_links,
            Opt::ChatLinksPrompt => s.chat_links_prompt = !s.chat_links_prompt,
            Opt::AutoSuggestions => s.auto_suggestions = !s.auto_suggestions,
            Opt::ReducedDebugInfo => s.reduced_debug_info = !s.reduced_debug_info,
            Opt::HighContrast => s.high_contrast = !s.high_contrast,
            Opt::ShowSubtitles => s.show_subtitles = !s.show_subtitles,
            Opt::SoundDevice => {
                let devices = crate::audio::output_devices();
                let mut all = vec![String::new()];
                for d in devices {
                    if !all.contains(&d) {
                        all.push(d);
                    }
                }
                let current_idx = all.iter().position(|d| d == &s.sound_device).unwrap_or(0);
                let count = all.len();
                let next_idx = if back {
                    (current_idx + count - 1) % count
                } else {
                    (current_idx + 1) % count
                };
                s.sound_device = all[next_idx].clone();
            }
            Opt::MusicFrequency => {
                let n = next(s.file.int("musicFrequency").clamp(0, 2) as u8, 3);
                s.file
                    .set("musicFrequency", crate::options_file::V::Int(i32::from(n)));
            }
            Opt::MainHand => s.main_hand_left = !s.main_hand_left,
            Opt::WaveyCapes => {
                crate::skins::appearance::set_wavey_capes(
                    !crate::skins::appearance::wavey_capes_enabled(),
                );
            }
            Opt::SharePresence => {
                let n = next(s.file.int("sharePresence").clamp(0, 2) as u8, 3);
                s.file
                    .set("sharePresence", crate::options_file::V::Int(i32::from(n)));
            }
            Opt::MusicToast => {
                let n = next(s.file.int("musicToast").clamp(0, 2) as u8, 3);
                s.file
                    .set("musicToast", crate::options_file::V::Int(i32::from(n)));
            }
            Opt::ForceUnicode => s.force_unicode = !s.force_unicode,
            Opt::JapaneseGlyphs => s.japanese_glyphs = !s.japanese_glyphs,
            Opt::PadEnabled => s.controller.enabled = !s.controller.enabled,
            Opt::PadVibration => s.controller.vibration = !s.controller.vibration,
            Opt::PadAdaptiveTriggers => {
                s.controller.adaptive_triggers = !s.controller.adaptive_triggers
            }
            Opt::PadInvertX => s.controller.invert_x = !s.controller.invert_x,
            Opt::PadInvertY => s.controller.invert_y = !s.controller.invert_y,
            Opt::PadToggleSneak => s.controller.toggle_sneak = !s.controller.toggle_sneak,
            Opt::PadLightbar => {
                let all = gamepad::Lightbar::ALL;
                let i = all
                    .iter()
                    .position(|l| *l == s.controller.lightbar)
                    .unwrap_or(0) as u8;
                s.controller.lightbar = all[usize::from(next(i, 3))];
            }
            Opt::PadGlyphs => {
                let i = GlyphStyle::ALL
                    .iter()
                    .position(|g| *g == s.controller.glyphs)
                    .unwrap_or(0) as u8;
                s.controller.glyphs = GlyphStyle::ALL[usize::from(next(i, 4))];
            }
            Opt::PadMenuNav => {
                s.controller.menu_nav = match s.controller.menu_nav {
                    gamepad::MenuNav::Focus => gamepad::MenuNav::Pointer,
                    gamepad::MenuNav::Pointer => gamepad::MenuNav::Focus,
                }
            }
            Opt::PadKeyboard => {
                let all = gamepad::TextKeyboard::ALL;
                let i = all
                    .iter()
                    .position(|k| *k == s.controller.keyboard)
                    .unwrap_or(0) as u8;
                s.controller.keyboard = all[usize::from(next(i, 3))];
            }
            _ => {}
        }
        if self.affects_preset() {
            s.graphics_preset = "custom".into();
        }
    }
}
const PRESETS: [&str; 4] = ["fast", "fancy", "fabulous", "custom"];
fn preset_index(p: &str) -> usize {
    PRESETS.iter().position(|x| *x == p).unwrap_or(1)
}
/// A slider moved to `v` (OptionInstance.set): the graphics preset applies
/// its options when its value changes (`Options.applyGraphicsPreset`).
pub fn set_slider(opt: Opt, s: &mut Settings, v: f32) {
    let preset = preset_index(&s.graphics_preset);
    opt.set_slider(s, v);
    if opt == Opt::Preset && preset_index(&s.graphics_preset) != preset {
        apply_preset(s);
    }
}
/// A slider pressed or dragged to `v`: apply it live, and tell the game when
/// a category volume changed (`Options.createSoundSliderOptionInstance`'s
/// callback, which `OptionInstance.set` runs only for a new value).
fn drag_slider(opt: Opt, s: &mut Settings, v: f32, events: &mut Vec<Event>) {
    let volume = |s: &Settings| match opt {
        Opt::Volume(0) => Some(s.master_volume),
        Opt::Volume(i) => Some(s.volumes[i]),
        _ => None,
    };
    let before = volume(s);
    set_slider(opt, s, v);
    events.push(Event::SliderDrag);
    if let (Opt::Volume(source), Some(after)) = (opt, volume(s))
        && before != Some(after)
    {
        events.push(Event::Volume(source, after));
    }
}
/// GraphicsPreset.apply: the options Fast, Fancy and Fabulous set.
pub fn apply_preset(s: &mut Settings) {
    let fabulous = s.graphics_preset == "fabulous";
    match s.graphics_preset.as_str() {
        "fast" => {
            s.biome_blend = 1;
            s.render_distance = 8;
            s.prioritize_chunk_updates = 0;
            s.simulation_distance = 6;
            s.smooth_lighting = false;
            s.clouds = "fast".into();
            s.particles = 1;
            s.mipmap_levels = 2;
            s.entity_shadows = false;
            s.entity_distance = 0.75;
            s.menu_blur = 2;
            s.cloud_range = 32;
            s.cutout_leaves = false;
            s.improved_transparency = false;
            s.weather_radius = 5;
            set_filtering(s, 1, 0);
        }
        "fancy" | "fabulous" => {
            s.biome_blend = 2;
            s.render_distance = if fabulous { 32 } else { 16 };
            s.prioritize_chunk_updates = 1;
            s.simulation_distance = 12;
            s.smooth_lighting = true;
            s.clouds = "true".into();
            s.particles = 0;
            s.mipmap_levels = 4;
            s.entity_shadows = true;
            s.entity_distance = if fabulous { 1.25 } else { 1.0 };
            s.menu_blur = 5;
            s.cloud_range = if fabulous { 128 } else { 64 };
            s.cutout_leaves = true;
            s.improved_transparency = fabulous;
            s.weather_radius = 10;
            // Fabulous takes anisotropic filtering (RGSS on a device with known issues, which
            // wgpu does not report).
            set_filtering(
                s,
                if fabulous { 2 } else { 1 },
                if fabulous { 2 } else { 1 },
            );
        }
        _ => {}
    }
}
/// The preset's `maxAnisotropyBit` and `textureFiltering` (0 none, 1 RGSS, 2 anisotropic).
fn set_filtering(s: &mut Settings, anisotropy_bit: i32, filtering: i32) {
    use crate::options_file::V;
    s.file.set("maxAnisotropyBit", V::Int(anisotropy_bit));
    s.file.set("textureFiltering", V::Int(filtering));
}

/// `Options.preferredGraphicsBackend`'s tooltip: the restart note once the choice differs from
/// the startup one, the description, and Vulkan's warning.
fn graphics_api_tooltip(s: &Settings) -> Text {
    if cfg!(target_os = "android") {
        return Text::literal("Selected in Horizon Android launcher > Setup.");
    }
    let line = |key: &str| lang::get_or(key, key);
    let mut lines = Vec::new();
    if s.horizon.api != s.startup_api {
        lines.push(line("options.needsRestart"));
        lines.push(String::new());
    }
    lines.push(line("options.graphicsApi.tooltip"));
    if s.horizon.api == crate::graphics::GraphicsApi::Vulkan {
        lines.push(String::new());
        lines.push(line("options.graphicsApi.tooltip.vulkan"));
    }
    Text::literal(lines.join("\n"))
}

/// `selected_key` while a native mod's key waits (`selected_native_key`).
const NATIVE_KEY: &str = "horizon.nativeModKey";

/// The horizontal groups on the redesigned Settings landing screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum MainSection {
    General,
    Display,
    Quality,
    Performance,
    Shaders,
    ResourcePacks,
    Advanced,
    Hdr,
}
impl MainSection {
    const ALL: [Self; 8] = [
        Self::General,
        Self::Display,
        Self::Quality,
        Self::Performance,
        Self::Shaders,
        Self::ResourcePacks,
        Self::Advanced,
        Self::Hdr,
    ];
    const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Display => "Display",
            Self::Quality => "Quality",
            Self::Performance => "Performance",
            Self::Shaders => "Shaders",
            Self::ResourcePacks => "Resource Packs",
            Self::Advanced => "Advanced",
            Self::Hdr => "HDR",
        }
    }
    const fn compact_label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Display => "Display",
            Self::Quality => "Quality",
            Self::Performance => "Perf",
            Self::Shaders => "Shader",
            Self::ResourcePacks => "Packs",
            Self::Advanced => "More",
            Self::Hdr => "HDR",
        }
    }
    const fn description(self) -> &'static str {
        match self {
            Self::General => "How far you see, the window and the HUD.",
            Self::Display => "Window, frame-rate, brightness and interface scale.",
            Self::Quality => "Balance visual clarity with the work each frame requires.",
            Self::Performance => "Tune Horizon's renderer and device-specific options.",
            Self::Shaders => "Choose one shader pack and open its options.",
            Self::ResourcePacks => "Manage the textures, sounds and bundled content used by the game.",
            Self::Advanced => "Controls, sound, chat, accessibility and other detailed options.",
            Self::Hdr => "Configure high dynamic range output and calibration.",
        }
    }
    const fn options(self) -> &'static [Opt] {
        match self {
            Self::General => &[Opt::Fov, Opt::ViewBobbing, Opt::AttackIndicator],
            Self::Display => &[
                Opt::Fullscreen,
                Opt::GuiScale,
                Opt::MaxFps,
                Opt::Vsync,
                Opt::Gamma,
            ],
            Self::Quality => &[
                Opt::Preset,
                Opt::RenderDistance,
                Opt::SimulationDistance,
                Opt::BiomeBlend,
                Opt::EntityDistance,
                Opt::SmoothLighting,
                Opt::Clouds,
                Opt::Particles,
                Opt::Mipmaps,
                Opt::EntityShadows,
            ],
            Self::Performance
            | Self::Shaders
            | Self::ResourcePacks
            | Self::Advanced
            | Self::Hdr => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MainEntry {
    Option(Opt),
    Page(Page, bool),
    ShaderOptions(bool),
}

#[derive(Clone, Copy)]
struct MainGeometry {
    panel_x: f32,
    panel_y: f32,
    panel_w: f32,
    panel_h: f32,
    search_x: f32,
    search_y: f32,
    search_w: f32,
    search_h: f32,
    tabs_x: f32,
    tabs_y: f32,
    tabs_w: f32,
    tabs_h: f32,
    list_x: f32,
    list_y: f32,
    list_w: f32,
    list_bottom: f32,
    details_x: f32,
    details_w: f32,
    footer_y: f32,
    has_details: bool,
}
fn main_geometry(w: f32, h: f32) -> MainGeometry {
    let panel_w = (w - 12.0).max(1.0).min(1080.0);
    let panel_h = (h - 10.0).max(1.0);
    let panel_x = ((w - panel_w) * 0.5).max(0.0);
    let panel_y = ((h - panel_h) * 0.5).max(0.0);
    let inner_x = panel_x + 12.0;
    let inner_w = (panel_w - 24.0).max(1.0);
    let search_w = (panel_w * 0.34).clamp(128.0, 310.0).min(panel_w * 0.48);
    let search_h = 18.0_f32.min((panel_h - 12.0).max(10.0));
    let search_x = panel_x + panel_w - 12.0 - search_w;
    let search_y = panel_y + 11.0;
    let tabs_y = panel_y + 42.0;
    let tabs_h = 24.0;
    let has_details = panel_w >= 650.0 && panel_h >= 320.0;
    let list_w = if has_details {
        (inner_w * 0.60).max(1.0)
    } else {
        inner_w
    };
    let details_x = inner_x + list_w + 10.0;
    let details_w = (panel_x + panel_w - 12.0 - details_x).max(0.0);
    let list_y = tabs_y + tabs_h + 9.0;
    let footer_y = panel_y + panel_h - 28.0;
    let list_bottom = (footer_y - 11.0).max(list_y + 16.0);
    MainGeometry {
        panel_x,
        panel_y,
        panel_w,
        panel_h,
        search_x,
        search_y,
        search_w,
        search_h,
        tabs_x: inner_x,
        tabs_y,
        tabs_w: inner_w,
        tabs_h,
        list_x: inner_x,
        list_y,
        list_w,
        list_bottom,
        details_x,
        details_w,
        footer_y,
        has_details,
    }
}

fn main_entries(section: MainSection, split_guest: bool, s: &Settings) -> Vec<MainEntry> {
    use MainEntry::{Option as Setting, Page as Open};
    match section {
        MainSection::General => vec![
            Setting(Opt::Fov),
            Setting(Opt::ViewBobbing),
            Setting(Opt::AttackIndicator),
            Open(Page::Skin, true),
            Open(Page::Cosmetics, true),
            Open(Page::Online, true),
        ],
        MainSection::Display => vec![
            Setting(Opt::Fullscreen),
            Setting(Opt::GuiScale),
            Setting(Opt::MaxFps),
            Setting(Opt::Vsync),
            Setting(Opt::Gamma),
            Open(Page::Video, true),
        ],
        MainSection::Quality => vec![
            Setting(Opt::Preset),
            Setting(Opt::RenderDistance),
            Setting(Opt::SimulationDistance),
            Setting(Opt::BiomeBlend),
            Setting(Opt::EntityDistance),
            Setting(Opt::SmoothLighting),
            Setting(Opt::Clouds),
            Setting(Opt::Particles),
            Setting(Opt::Mipmaps),
            Setting(Opt::EntityShadows),
            Open(Page::Graphics, true),
        ],
        MainSection::Performance => vec![
            Open(Page::GraphicsAdvanced, true),
            Open(Page::Horizon, true),
            Open(Page::Mods, true),
        ],
        MainSection::Shaders => vec![
            Open(Page::ShaderPacks, true),
            MainEntry::ShaderOptions(!s.horizon.shader_pack.is_empty()),
        ],
        MainSection::ResourcePacks => vec![Open(Page::Packs, !split_guest)],
        MainSection::Advanced => vec![
            Open(Page::Controls, true),
            Open(Page::Mouse, true),
            Open(Page::Sound, true),
            Open(Page::Chat, true),
            Open(Page::Accessibility, true),
            Open(Page::Language, !split_guest),
            Open(Page::Font, true),
            Open(Page::Credits, true),
        ],
        MainSection::Hdr => vec![Open(Page::GraphicsHdr, true)],
    }
}

fn main_entry_label(entry: MainEntry) -> Text {
    match entry {
        MainEntry::Option(opt) => tr(opt.caption()),
        MainEntry::Page(page, _) => tr(OptionsUi::title(page)).append("..."),
        MainEntry::ShaderOptions(_) => tr("horizon.shader_options.open"),
    }
}

fn main_entry_matches(section: MainSection, entry: MainEntry, s: &Settings, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    let mut search = format!("{} {}", section.label(), main_entry_label(entry).plain())
        .to_lowercase();
    match entry {
        MainEntry::Option(opt) => {
            search.push(' ');
            search.push_str(&opt.label(s).plain().to_lowercase());
            search.push(' ');
            search.push_str(&option_value(opt, s).to_lowercase());
        }
        MainEntry::Page(_, _) | MainEntry::ShaderOptions(_) => {}
    }
    search.contains(&query)
}

fn main_section_changed(section: MainSection, s: &Settings) -> bool {
    let defaults = Settings::default();
    section.options().iter().any(|opt| {
        match (opt.kind(s), opt.kind(&defaults)) {
            (Kind::Slider(current), Kind::Slider(default)) => {
                current != default || option_value(*opt, s) != option_value(*opt, &defaults)
            }
            (Kind::Cycle, Kind::Cycle) => option_value(*opt, s) != option_value(*opt, &defaults),
            _ => true,
        }
    })
}

/// Reset only the direct options in the selected dashboard section. Companion files such as
/// keypad and touch settings are never rewritten or replaced by this action.
fn reset_main_section(section: MainSection, s: &mut Settings, framebuffer: [i32; 2]) {
    let defaults = Settings::default();
    if section == MainSection::Quality {
        s.graphics_preset = defaults.graphics_preset.clone();
        apply_preset(s);
    }
    for opt in section.options() {
        if *opt == Opt::Preset {
            continue;
        }
        match opt.kind(&defaults) {
            Kind::Slider(value) => opt.set_slider(s, value),
            Kind::Cycle => {
                let target = option_value(*opt, &defaults);
                for _ in 0..64 {
                    if option_value(*opt, s) == target {
                        break;
                    }
                    opt.cycle(s, false, framebuffer);
                }
            }
        }
    }
    if section == MainSection::Quality {
        // Resetting the individual sliders marks the preset Custom; restore the selected default
        // preset after its applied values have been restored.
        s.graphics_preset = defaults.graphics_preset.clone();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Video,
    Sound,
    Controls,
    KeyBinds,
    Mouse,
    Chat,
    Accessibility,
    Language,
    Font,
    Packs,
    Mods,
    /// A native mod's settings page: its index in `mods.installed`.
    NativeMod(usize),
    /// Horizon's shader packs, either kind (`shader_pack_list`).
    ShaderPacks,
    /// The options of `s.shader_packs[.0]`, a Horizon pack: its `[[pages]]` entry `.1`, the
    /// first the one the button opens.
    NativePackOptions(usize, u8),
    /// The picked `shaders/` pack's options (`shader_options`), one of its screens at a time.
    ShaderOptions,
    /// Horizon's graphics settings (`graphics_ui`).
    Graphics,
    GraphicsAdvanced,
    GraphicsHdr,
    /// HDR calibration, full screen (`calibration`).
    HdrCalibration,
    /// Horizon's controller settings and button binds.
    Controller,
    Touch,
    PadBinds,
    Extras,
    /// CreditsAndAttributionScreen.
    Credits,
    /// Horizon Settings: every page Horizon adds, as a mod's settings
    /// screen hangs off vanilla's Options.
    Horizon,
    /// AI Agent: agent control on or off, whether an agent is connected, the connection details.
    Agent,
    /// SkinCustomizationScreen: the skin layers and Main Hand.
    Skin,
    /// Local-only Volt cosmetics; never sent to a server.
    Cosmetics,
    /// OnlineOptionsScreen: server listing, Realms and friends notifications.
    Online,
    /// Splitscreen: the profile another player joins as (`split_profiles`).
    SplitProfiles,
}
#[derive(Clone, Debug, PartialEq)]
enum Act {
    None,
    Push(Page),
    Done,
    SelectMainSection(MainSection),
    ResetMainSection,
    Cycle(Opt),
    CosmeticCycle(CosmeticCategory),
    CosmeticToggle(CosmeticToggle),
    CosmeticPalette,
    CosmeticApplyCollection,
    CosmeticApplyLoadout,
    CosmeticSaveLoadout,
    Extra(crate::extras::Item),
    Key(&'static str),
    ResetKey(&'static str),
    ResetKeys,
    KeyboardProfile,
    /// Controller binds: wait for a button, reset one, reset all.
    PadKey(&'static str),
    ResetPadKey(&'static str),
    ResetPadKeys,
    ToggleMod(usize),
    /// Pick `s.shader_packs[i]`, or turn it off when it is the pick.
    PickShaderPack(usize),
    OpenShaderPackFolder,
    /// Open the picked pack's Shader Options page.
    ShaderOptions,
    /// Open the options page of the Horizon pack `s.shader_packs[.0]`.
    NativePackOptions(usize),
    /// Option `.1` of that pack: its next value.
    NativePackOption(usize, usize),
    /// Every option of that pack back to its default.
    NativePackReset(usize),
    /// Shader Options: the next value of an option, a screen of the pack, the next profile,
    /// every option back to its default.
    ShaderOption(String),
    ShaderScreen(String),
    ShaderProfile,
    ShaderReset,
    /// The installed native mod's settings page.
    ModSettings(usize),
    /// A native mod's key (mod, key) waits for a key; a button of its page.
    NativeKey(usize, usize),
    NativeButton(usize, usize),
    OpenModFolder,
    /// Credits & Attribution's Credits button (WinScreen without the poem).
    Credits,
    CopyAgentDetails,
    #[cfg(target_os = "android")]
    TouchControls,
}
enum WKind {
    Button {
        label: Text,
        active: bool,
        act: Act,
    },
    Slider {
        label: Text,
        value: f32,
        opt: Opt,
    },
    /// An option of a shader pack the pack shows as a slider: its value's place in its list.
    ShaderSlider {
        label: Text,
        value: f32,
        name: String,
    },
    Text {
        text: Text,
        color: u32,
        centered: bool,
    },
    /// The caption side of a setting row on the redesigned Main page.
    MainLabel {
        text: Text,
        option: Opt,
        section: MainSection,
    },
    LanguageRow {
        label: Text,
        selected: bool,
        code: String,
    },
}

fn apply_cosmetic_action(act: &Act, settings: &mut Settings) -> bool {
    use CosmeticCategory as Category;
    use CosmeticToggle as Toggle;
    let cosmetics = &mut settings.cosmetics;
    match act {
        Act::CosmeticCycle(category) => {
            if *category == Category::LoadoutPresets {
                let slot = (cosmetics.active_loadout() + 1) % 3;
                cosmetics.select_loadout(slot);
                cosmetics.set_selection(*category, slot as u8);
            } else {
                cosmetics.cycle_selection(*category, 1);
            }
            true
        }
        Act::CosmeticToggle(kind) => {
            match kind {
                Toggle::Enabled => cosmetics.enabled = !cosmetics.enabled,
                Toggle::ReducedEffects => cosmetics.reduced_effects = !cosmetics.reduced_effects,
                Toggle::Animated => cosmetics.animated = !cosmetics.animated,
                Toggle::HideInFirstPerson => {
                    cosmetics.hide_in_first_person = !cosmetics.hide_in_first_person;
                }
            }
            true
        }
        Act::CosmeticPalette => {
            cosmetics.palette = (cosmetics.palette + 1) % 4;
            true
        }
        Act::CosmeticApplyCollection => {
            cosmetics.apply_collection(usize::from(cosmetics.selection(Category::Collections)));
            true
        }
        Act::CosmeticApplyLoadout => {
            cosmetics.apply_loadout(cosmetics.active_loadout());
            true
        }
        Act::CosmeticSaveLoadout => {
            cosmetics.save_loadout(cosmetics.active_loadout());
            true
        }
        _ => false,
    }
}

struct Widget {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    kind: WKind,
    /// Scrolls with the list (clipped to the list area).
    list: bool,
    /// The list row it sits in (`ContainerObjectSelectionList`'s entry).
    row: usize,
}

/// The keyboard-focused UI target on an options page.
#[derive(Clone, Debug, PartialEq)]
enum FocusId {
    Search,
    MainOption(Opt),
    Slider(Opt),
    Cycle(Opt),
    Act(Act),
    Lang(String),
    Index(usize),
}

fn focus_id(page: Page, i: usize, wd: &Widget) -> FocusId {
    match &wd.kind {
        WKind::MainLabel { option, .. } if page == Page::Main => FocusId::MainOption(*option),
        WKind::Slider { opt, .. } if page == Page::Main => FocusId::MainOption(*opt),
        WKind::Button {
            act: Act::Cycle(opt),
            ..
        } if page == Page::Main => FocusId::MainOption(*opt),
        WKind::Slider { opt, .. } => FocusId::Slider(*opt),
        WKind::Button {
            act: Act::Cycle(opt),
            ..
        } => FocusId::Cycle(*opt),
        WKind::Button { act, .. } if *act != Act::None => FocusId::Act(act.clone()),
        WKind::LanguageRow { code, .. } => FocusId::Lang(code.clone()),
        _ => FocusId::Index(i),
    }
}

fn matches_focus(id: &FocusId, i: usize, wd: &Widget) -> bool {
    match (id, &wd.kind) {
        (FocusId::MainOption(a), WKind::MainLabel { option, .. }) => a == option,
        (FocusId::MainOption(a), WKind::Slider { opt, .. }) => a == opt,
        (
            FocusId::MainOption(a),
            WKind::Button {
                act: Act::Cycle(opt),
                ..
            },
        ) => a == opt,
        (FocusId::Slider(a), WKind::Slider { opt, .. }) => a == opt,
        (
            FocusId::Cycle(a),
            WKind::Button {
                act: Act::Cycle(opt),
                ..
            },
        ) => a == opt,
        (FocusId::Act(a), WKind::Button { act, .. }) => a == act,
        (FocusId::Lang(a), WKind::LanguageRow { code, .. }) => a == code,
        (FocusId::Index(idx), _) => *idx == i,
        _ => false,
    }
}
/// What the game must do after an interaction.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// An accepted button press or the release of a slider.
    ButtonClick,
    /// Close the options screens (back to the pause menu or title).
    Close,
    /// Settings changed: apply and save them.
    Changed,
    /// A slider is being dragged: apply settings live but defer saving.
    SliderDrag,
    /// A category volume slider (`SoundSource` index) moved to a new value,
    /// after its `SliderDrag` (the sound slider's `onValueUpdate`).
    Volume(usize, f32),
    /// The language changed (reload translations).
    Language(String),
    /// The pack selection changed (reload resources).
    Packs(Vec<String>),
    /// Create World's Data Packs screen closed with a new selection.
    DataPacks(Vec<String>),
    OpenPackFolder,
    /// Data Packs' Open Pack Folder: create the folder if needed and open it.
    OpenDataPackFolder(std::path::PathBuf),
    OpenModFolder,
    /// The Shader Packs page opened: list `shaderpacks/` into `shader_packs`.
    ListShaderPacks,
    /// A shader pack was picked or turned off: save and apply it.
    ShaderPack,
    OpenShaderPackFolder,
    /// Open the mod's own settings page (capability `ui`): the installed
    /// mod's index in `mods.installed`.
    ModSettings(usize),
    /// The Shader Options page opened: read the picked pack's options into `shader_options`.
    OpenShaderOptions,
    /// The Shader Options page closed with changes: save them and load the pack again.
    ShaderOptions,
    /// The options of `shader_packs[.0]`, a Horizon pack, changed: save them (the pack reloads
    /// with them).
    NativePackOptions(usize),
    /// Native mod `.0`'s page opened: the game asks the mod for its labels
    /// again (they were made with the list, maybe in another language).
    NativeSettings(usize),
    /// Button `.1` of native mod `.0`'s page was pressed: the game tells the
    /// mod and refreshes the page.
    NativeButton(usize, usize),
    /// Roll the credits (`CreditsAndAttributionScreen.openCreditsScreen`).
    Credits,
    /// Copy how an agent connects (the AI Agent page).
    CopyAgentDetails,
    #[cfg(target_os = "android")]
    TouchControls,
    /// The narrator option changed (after its `Changed`): the option's
    /// `onValueUpdate`, `GameNarrator.updateNarratorStatus`.
    Narrator,
}
/// `SliderableValueSet.applyValueImmediately`: these apply 600 ms after
/// the last change (`OptionInstanceSliderButton.delayedApplyAt`).
fn delays_apply(opt: Opt) -> bool {
    matches!(
        opt,
        Opt::RenderDistance | Opt::SimulationDistance | Opt::BiomeBlend | Opt::WheelSensitivity
    )
}
/// Whether a slider still shows its own position: while held, or for a
/// delayed one until its value applies (both then `resetValue`).
fn slider_unsnapped(opt: Opt, held: bool, moved: Instant) -> bool {
    if delays_apply(opt) {
        moved.elapsed().as_millis() < 600
    } else {
        held
    }
}
pub struct OptionsUi {
    pub stack: Vec<Page>,
    scroll: f32,
    pub(crate) dragging: Option<Opt>,
    /// The shader pack option whose slider is held, and the handle's own position: it follows
    /// the pointer while the option takes the nearest of its values.
    shader_dragging: Option<(String, f32)>,
    /// Shift is held during the click (it resets a shader pack option to its default).
    pub shift: bool,
    /// The pressed slider's own position (`AbstractSliderButton.value`) and
    /// when it last moved: the handle follows the pointer while the option
    /// keeps its stepped value, then snaps to it (`resetValue`).
    slider_value: Option<(Opt, f32, Instant)>,
    /// The pointer's last y while a scrollbar is held.
    pub(crate) scrollbar_drag_y: Option<f32>,
    /// Key Binds: the mapping waiting for a key ([`NATIVE_KEY`]: a native
    /// mod's, `selected_native_key`).
    pub selected_key: Option<&'static str>,
    touch_key_page: usize,
    /// The cell of the touch key picker held down, as an index into the page's
    /// keys: the picker draws it pressed until the finger lifts.
    touch_key_pressed: Option<usize>,
    /// Whether the picker has seen the press of the gesture that is now ending.
    /// The tap that opens the picker must not bind the cell it opened over.
    touch_key_armed: bool,
    /// The native mod's key waiting: (mod, key) in `mods.installed`.
    selected_native_key: Option<(usize, usize)>,
    /// Controller Binds: the action waiting for a pad button.
    pub selected_pad_action: Option<&'static str>,
    /// The glyphs the binds list shows (the setting, else the pad's family).
    pub pad_style: GlyphStyle,
    pub languages: Vec<LanguageInfo>,
    language_choice: Option<String>,
    language_search: ui::EditBox,
    pub(crate) settings_search: ui::EditBox,
    /// Packs: the packs found and the selection the screen opens with.
    pub pack_infos: Vec<crate::pack_screen::PackInfo>,
    pub pack_selection: Vec<String>,
    /// The open pack screen, made at its first frame.
    pub pack_screen: Option<crate::pack_screen::PackScreen>,
    /// The Packs page is Create World's Data Packs screen on this folder.
    data_pack_dir: Option<std::path::PathBuf>,
    /// The game's resources, for the built-in data pack's icon.
    data_pack_resources: std::path::PathBuf,
    /// The folder's entries when its packs were listed, and when they were
    /// last compared with it.
    data_pack_stamp: (Vec<(String, Option<std::time::SystemTime>)>, Instant),
    /// A reload failure, dismissed before returning to the current page.
    pub resource_error: Option<String>,
    /// When the pack screen's search box took the focus (its cursor blink).
    pack_focus: Instant,
    /// The selection carried over from a pack screen made again over a changed pack list
    /// (`update_pack_infos`) differs from the settings'.
    pack_reselected: bool,
    pub in_world: bool,
    /// Scroll the selected language into the middle on the next layout.
    center_language: bool,
    pub graphics: crate::graphics_ui::GraphicsUi,
    pub volt_video: crate::volt_video_ui::VoltVideoUi,
    pub volt_mods: crate::volt_pages_ui::VoltModsUi,
    pub volt_horizon: crate::volt_pages_ui::VoltHorizonUi,
    pub split_profiles: crate::split_profiles::SplitProfiles,
    /// HDR calibration while its page is open.
    pub calibration: Option<crate::hdr_calibration::Calibration>,
    /// Whether the window was fullscreen before calibration made it so (the game keeps it).
    pub calibration_fullscreen: Option<bool>,
    /// The AI Agent page's status lines (set by the game while it shows).
    pub agent_status: Vec<String>,
    /// Keyboard focus: the interactive target currently focused.
    focus: Option<FocusId>,
    /// Whether a focused slider is in value-editing mode (`AbstractSliderButton.canChangeValue`).
    pub(crate) can_change_value: bool,
    /// The current GUI size (w, h).
    pub size: (f32, f32),
    /// The current window framebuffer dimensions [w, h].
    pub framebuffer: [i32; 2],
    /// Splitscreen: another player's options. Language and resource packs are the whole
    /// process's (every player's text and textures), so they're P1's to change.
    pub split_guest: bool,
    /// The tab selected on the redesigned Settings landing screen.
    main_section: MainSection,
    /// The list's rows as last laid out: each row's top and bottom (GUI
    /// pixels), for the narration's row under the mouse.
    row_bands: Vec<[f32; 2]>,
}
impl Default for OptionsUi {
    fn default() -> Self {
        let mut search = ui::EditBox::new(0.0, 0.0, 200.0, 15.0);
        search.max_length = 32;
        let mut settings_search = ui::EditBox::new(0.0, 0.0, 200.0, 15.0);
        settings_search.focused = false;
        Self {
            stack: vec![Page::Main],
            scroll: 0.0,
            dragging: None,
            shader_dragging: None,
            shift: false,
            slider_value: None,
            scrollbar_drag_y: None,
            selected_key: None,
            touch_key_page: 0,
            touch_key_pressed: None,
            touch_key_armed: false,
            selected_native_key: None,
            selected_pad_action: None,
            pad_style: GlyphStyle::Xbox,
            languages: Vec::new(),
            language_choice: None,
            language_search: search,
            settings_search,
            pack_infos: Vec::new(),
            pack_selection: Vec::new(),
            pack_screen: None,
            data_pack_dir: None,
            data_pack_resources: Default::default(),
            data_pack_stamp: (Vec::new(), Instant::now()),
            resource_error: None,
            pack_focus: Instant::now(),
            pack_reselected: false,
            in_world: false,
            center_language: false,
            graphics: Default::default(),
            volt_video: Default::default(),
            volt_mods: Default::default(),
            volt_horizon: Default::default(),
            split_profiles: Default::default(),
            calibration: None,
            calibration_fullscreen: None,
            agent_status: Vec::new(),
            focus: None,
            can_change_value: false,
            size: (427.0, 240.0),
            framebuffer: [1280, 720],
            split_guest: false,
            main_section: MainSection::General,
            row_bands: Vec::new(),
        }
    }
}
/// Volt Graphics sub-pages use a brighter frosted-slate violet theme; the redesigned Main
/// dashboard has its own lime-accented shell. Colors use the ABGR layout of
/// `crate::hud::rgba(r, g, b, a)`.
const fn volt_rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((a as u32) << 24) | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
}

const GLASS_PLATE: u32 = volt_rgba(46, 43, 66, 238);
const GLASS_PLATE_HOVER: u32 = volt_rgba(68, 63, 98, 245);
const GLASS_PLATE_OFF: u32 = volt_rgba(34, 32, 48, 232);
const GLASS_EDGE: u32 = volt_rgba(255, 255, 255, 62);
const GLASS_EDGE_HOVER: u32 = volt_rgba(140, 118, 248, 255);
const GLASS_ACCENT: u32 = volt_rgba(116, 92, 235, 255);
const GLASS_ACCENT_HI: u32 = volt_rgba(140, 118, 248, 255);
const GLASS_ACCENT_EDGE: u32 = volt_rgba(180, 164, 255, 225);
const GLASS_TEXT: u32 = volt_rgba(248, 247, 255, 255);
const GLASS_MUTED: u32 = volt_rgba(182, 180, 200, 255);
const MAIN_PANEL: u32 = volt_rgba(9, 12, 16, 224);
const MAIN_SURFACE: u32 = volt_rgba(20, 24, 29, 224);
const MAIN_SURFACE_ALT: u32 = volt_rgba(15, 19, 24, 212);
const MAIN_EDGE: u32 = volt_rgba(255, 255, 255, 48);
const MAIN_ACCENT: u32 = volt_rgba(152, 232, 62, 255);
const MAIN_ACCENT_DIM: u32 = volt_rgba(120, 186, 48, 200);
const MAIN_TEXT: u32 = volt_rgba(246, 248, 241, 255);
const MAIN_MUTED: u32 = volt_rgba(179, 188, 177, 255);

fn glass_plate(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    active: bool,
    hover: bool,
) {
    let fill = if !active {
        GLASS_PLATE_OFF
    } else if hover {
        GLASS_PLATE_HOVER
    } else {
        GLASS_PLATE
    };
    let edge = if active && hover {
        GLASS_EDGE_HOVER
    } else {
        GLASS_EDGE
    };
    batch.fill(atlas, x, y, w, h, fill);
    batch.fill(atlas, x, y, w, 1.0, edge);
    batch.fill(atlas, x, y + h - 1.0, w, 1.0, edge);
    batch.fill(atlas, x, y, 1.0, h, edge);
    batch.fill(atlas, x + w - 1.0, y, 1.0, h, edge);
}

#[allow(clippy::too_many_arguments)]
fn glass_button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &Text,
    active: bool,
    hover: bool,
) {
    glass_plate(batch, atlas, x, y, w, h, active, hover);
    let color = if active { GLASS_TEXT } else { GLASS_MUTED };
    ui::centered_text(batch, atlas, label, x + 2.0, y + 6.0, w - 4.0, color);
}

#[allow(clippy::too_many_arguments)]
fn glass_slider(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &Text,
    value: f32,
    hover: bool,
    active: bool,
) {
    glass_plate(batch, atlas, x, y, w, h, active, hover);
    let track_w = (w - 8.0).max(4.0);
    let track_y = y + h - 6.0;
    let t = value.clamp(0.0, 1.0);
    batch.fill(atlas, x + 4.0, track_y, track_w, 2.0, crate::hud::rgba(255, 255, 255, 58));
    let filled = (t * track_w).floor();
    if filled >= 1.0 {
        batch.fill(atlas, x + 4.0, track_y, filled, 2.0, GLASS_ACCENT);
    }
    let knob_x = x + 4.0 + (t * track_w).floor();
    batch.fill(atlas, knob_x - 1.0, track_y - 2.0, 4.0, 6.0, 0xFFFF_FFFF);
    let color = if active { GLASS_TEXT } else { GLASS_MUTED };
    ui::centered_text(batch, atlas, label, x + 2.0, y + 4.0, w - 4.0, color);
}

fn button(x: f32, y: f32, w: f32, label: Text, act: Act) -> Widget {
    Widget {
        x,
        y,
        w,
        h: 20.0,
        kind: WKind::Button {
            label,
            active: true,
            act,
        },
        list: false,
        row: 0,
    }
}
fn inactive(mut w: Widget) -> Widget {
    if let WKind::Button { active, .. } = &mut w.kind {
        *active = false;
    }
    w
}
fn option_widget(s: &Settings, opt: Opt, x: f32, y: f32, w: f32) -> Widget {
    let touch_available = match opt {
        Opt::TouchAnalog | Opt::TouchAutoSprint | Opt::TouchDynamicJoystick => {
            s.touch.mode != crate::touch::Mode::Dpad
        }
        Opt::TouchDynamicAreaX | Opt::TouchDynamicAreaY => {
            s.touch.dynamic_joystick && s.touch.mode != crate::touch::Mode::Dpad
        }
        Opt::TouchSprintButton => {
            s.touch.mode != crate::touch::Mode::Dpad && !s.touch.sprint_with_joystick
        }
        Opt::TouchInteract => !s.touch.crosshair(),
        Opt::TouchCrosshairGestures | Opt::TouchAttackButtonLook => s.touch.crosshair(),
        Opt::TouchSwapJumpSneak => s.touch.mode == crate::touch::Mode::Dpad,
        _ => true,
    };
    if !opt.available()
        || !touch_available
        || opt == Opt::Narrator && !horizon_narrator::is_active()
    {
        return inactive(button(x, y, w, opt.label(s), Act::Cycle(opt)));
    }
    // VideoSettingsScreen.tick: Max Anisotropy only works with Anisotropic filtering.
    if opt == Opt::MaxAnisotropy && s.file.int("textureFiltering") != 2 {
        return inactive(button(x, y, w, opt.label(s), Act::Cycle(opt)));
    }
    match opt.kind(s) {
        Kind::Slider(v) => Widget {
            x,
            y,
            w,
            h: 20.0,
            kind: WKind::Slider {
                label: opt.label(s),
                value: v,
                opt,
            },
            list: false,
            row: 0,
        },
        Kind::Cycle => button(x, y, w, opt.label(s), Act::Cycle(opt)),
    }
}
/// What a button opening one of Horizon's pages says on hover.
fn horizon_page_tooltip(page: Page) -> Option<&'static str> {
    Some(match page {
        Page::Horizon => "horizon.pages.settings.tooltip",
        Page::Graphics => "horizon.pages.graphics.tooltip",
        Page::GraphicsAdvanced => "horizon.pages.graphics_advanced.tooltip",
        Page::Controller => "horizon.pages.controller.tooltip",
        Page::Extras => "horizon.pages.extras.tooltip",
        Page::Agent => "horizon.pages.agent.tooltip",
        Page::SplitProfiles => "horizon.pages.split_profiles.tooltip",
        Page::ShaderPacks => "horizon.pages.shader_packs.tooltip",
        Page::Mods => "horizon.pages.mods.tooltip",
        _ => return None,
    })
}
/// The open screen of the picked pack: its title, then its items two to a row (one when the
/// pack asks for a single column).
/// A list's slot with nothing in it: text takes no clicks.
fn blank_slot(w: f32) -> Widget {
    Widget {
        x: 0.0,
        y: 0.0,
        w,
        h: 20.0,
        kind: WKind::Text {
            text: Text::literal(""),
            color: 0,
            centered: false,
        },
        list: false,
        row: 0,
    }
}
/// Page `at` of the options of the Horizon pack `s.shader_packs[i]`: the pack's own layout,
/// else every option two a row.
fn native_pack_option_rows(s: &Settings, i: usize, at: u8) -> Vec<Row> {
    use horizon_shader_api::PageItem;
    let Some(pack) = s.shader_packs.get(i) else {
        return Vec::new();
    };
    let count = pack.options.len().min(pack.values.len());
    let (columns, items) = match pack.pages.get(usize::from(at)) {
        Some(page) => (usize::from(page.columns), page.items.clone()),
        None => (2, (0..count).map(PageItem::Option).collect()),
    };
    let width = if columns == 1 { 310.0 } else { 150.0 };
    let widget = |item: &PageItem| match *item {
        PageItem::Option(o) if o < count => {
            let option = &pack.options[o];
            let value = crate::shader_pack_list::show_value(&option.kind, pack.values[o]);
            let label = Text::literal(format!("{}: {value}", option.name));
            button(0.0, 0.0, width, label, Act::NativePackOption(i, o))
        }
        PageItem::Page(p) if p < pack.pages.len() => {
            let label = Text::literal(format!("{}...", pack.pages[p].name));
            let page = Page::NativePackOptions(i, p as u8);
            button(0.0, 0.0, width, label, Act::Push(page))
        }
        _ => blank_slot(width),
    };
    let mut rows = Vec::new();
    if at == 0 {
        rows.push(Row::Note(pack.title.clone()));
    }
    rows.extend(
        items
            .chunks(columns)
            .map(|row| Row::Buttons(widget(&row[0]), row.get(1).map(widget))),
    );
    rows
}
fn shader_option_rows(s: &Settings) -> Vec<Row> {
    let Some(options) = &s.shader_options else {
        return vec![Row::Header("horizon.shader_options.loading")];
    };
    let columns = options
        .screens
        .screen(options.screen())
        .map_or(2, |(_, c)| c);
    let blank = || blank_slot(150.0);
    let width = if columns == 1 { 310.0 } else { 150.0 };
    let widget = |item: &horizon_shaders::ScreenItem| -> Option<Widget> {
        use horizon_shaders::ScreenItem;
        Some(match item {
            ScreenItem::Empty if columns > 2 => return None,
            ScreenItem::Empty => blank(),
            ScreenItem::Profile => {
                button(0.0, 0.0, width, options.profile_label(), Act::ShaderProfile)
            }
            ScreenItem::Screen(name) => button(
                0.0,
                0.0,
                width,
                options.screen_label(name),
                Act::ShaderScreen(name.clone()),
            ),
            ScreenItem::Option(name) => match options.slider_position(name) {
                Some(value) => Widget {
                    x: 0.0,
                    y: 0.0,
                    w: width,
                    h: 20.0,
                    kind: WKind::ShaderSlider {
                        label: options.option_label(name),
                        value,
                        name: name.clone(),
                    },
                    list: false,
                    row: 0,
                },
                None => button(
                    0.0,
                    0.0,
                    width,
                    options.option_label(name),
                    Act::ShaderOption(name.clone()),
                ),
            },
        })
    };
    let widgets: Vec<Widget> = options.items().iter().filter_map(widget).collect();
    let mut rows = vec![Row::Note(options.title().strip_legacy().plain())];
    if columns == 1 {
        rows.extend(widgets.into_iter().map(|w| Row::Buttons(w, None)));
        return rows;
    }
    let mut widgets = widgets.into_iter();
    while let Some(a) = widgets.next() {
        rows.push(Row::Buttons(a, widgets.next()));
    }
    rows
}
/// Rows of an OptionsList: (big?, options) or a header.
enum Row {
    Big(Opt),
    Pair(Opt, Option<Opt>),
    Header(&'static str),
    /// A line of grey text (a path).
    Note(String),
    Buttons(Widget, Option<Widget>),
}
/// A widget's tooltip (`setTooltip`), unwrapped: drawn while hovered, and
/// its narration's hint.
fn tooltip_text(s: &Settings, wd: &Widget) -> Option<Text> {
    let pack_text = match &wd.kind {
        WKind::Button {
            act: Act::NativePackOption(pack, option),
            ..
        } => Some(&s.shader_packs.get(*pack)?.options.get(*option)?.description),
        WKind::Button {
            act: Act::Push(Page::NativePackOptions(pack, at)),
            ..
        } => Some(
            &s.shader_packs
                .get(*pack)?
                .pages
                .get(usize::from(*at))?
                .description,
        ),
        _ => None,
    };
    if let Some(text) = pack_text {
        return (!text.is_empty()).then(|| Text::literal(text));
    }
    let WKind::Button { act, .. } = &wd.kind else {
        let WKind::Slider { opt, .. } = &wd.kind else {
            return None;
        };
        let key = opt.tooltip_key(s);
        return lang::has(&key).then(|| tr(&key));
    };
    let mut tip = None;
    if let Act::Extra(item) = act {
        tip = Some(Text::literal(item.description()));
    }
    if let Act::CosmeticCycle(category) = act {
        tip = Some(Text::literal(category.description()));
    }
    if matches!(act, Act::CosmeticToggle(_) | Act::CosmeticPalette) {
        tip = Some(Text::literal(
            "Visual-only local choices. These settings do not change gameplay or server data.",
        ));
    }
    if let Act::Push(page) = act
        && let Some(text) = horizon_page_tooltip(*page)
    {
        tip = Some(tr(text));
    }
    let key = match act {
        Act::Cycle(opt) => Some(opt.tooltip_key(s)),
        Act::Push(Page::Language) => Some("options.language.tooltip".into()),
        Act::Push(Page::Accessibility) => Some("options.accessibility.tooltip".into()),
        _ => None,
    };
    if let Some(key) = key.filter(|key| lang::has(key)) {
        tip = Some(tr(&key));
    }
    if let Act::Cycle(Opt::GraphicsBackend) = act {
        tip = Some(graphics_api_tooltip(s));
    }
    match act {
        Act::Cycle(opt) if !opt.available() => Some(tr("horizon.options.unavailable")),
        Act::ToggleMod(i) => match s.mods.installed.get(*i) {
            Some(installed) => {
                let description = installed
                    .problem
                    .as_deref()
                    .unwrap_or(&installed.description);
                Some(Text::literal(format!("{}\n{description}", installed.title)))
            }
            None => tip,
        },
        Act::Key(name) => {
            let conflicts = s.keys.conflicts(name);
            if conflicts.is_empty() {
                return tip;
            }
            let names = conflicts
                .iter()
                .map(|c| lang::get(c))
                .collect::<Vec<_>>()
                .join(", ");
            Some(Text::translate(
                "controls.keybinds.duplicateKeybinds",
                &[Text::literal(names)],
            ))
        }
        _ => tip,
    }
}
/// The value part of an option's message (`CycleButton.createLabelForValue`):
/// its `options.generic_value` message without the caption.
fn option_value(opt: Opt, s: &Settings) -> String {
    let full = opt.label(s).plain();
    let marker = "\u{1}";
    let template = generic(opt.caption(), Text::literal(marker)).plain();
    match template.split_once(marker) {
        Some((before, after))
            if full.len() >= before.len() + after.len()
                && full.starts_with(before)
                && full.ends_with(after) =>
        {
            full[before.len()..full.len() - after.len()].to_owned()
        }
        _ => full,
    }
}
/// What widget `wd` narrates, over what `ui::button` or `ui::slider`
/// recorded for it (`n`): a cycle button the value a click moves to (worked
/// out only while it may be narrated: under the mouse or focused), a key
/// bind's buttons `narrator.controls.*`, its tooltip as a hint; a list row's
/// widget belongs to the list keyed `list`.
fn narrate_widget(
    n: &mut crate::widgets::Narratable,
    s: &Settings,
    wd: &Widget,
    hover: bool,
    list: u64,
    framebuffer: [i32; 2],
) {
    use crate::widgets::What;
    if let WKind::Button { label, active, act } = &wd.kind {
        let t = |key: &str, args: &[Text]| Text::translate(key, args).plain();
        let bind = |name: Text, bound: bool| {
            if bound {
                let button = Text::translate("gui.narrate.button", std::slice::from_ref(label));
                t("narrator.controls.bound", &[name, button])
            } else {
                t("narrator.controls.unbound", &[name])
            }
        };
        let active = *active;
        match act {
            Act::Cycle(opt) if active => {
                let next = if hover || crate::widgets::narration_focused(n.rect) {
                    let mut next = s.clone();
                    opt.cycle(&mut next, false, framebuffer);
                    option_value(*opt, &next)
                } else {
                    String::new()
                };
                n.what = What::Cycle {
                    message: label.plain(),
                    next,
                    active,
                };
            }
            Act::Key(name) => {
                let bound = s.keys.get(name) != "key.keyboard.unknown";
                n.what = What::Named {
                    title: bind(tr(name), bound),
                    active,
                };
            }
            Act::PadKey(action) => {
                let bound = s.controller.binding(action).is_some();
                n.what = What::Named {
                    title: bind(tr(gamepad::action_caption(action)), bound),
                    active,
                };
            }
            Act::ResetKey(name) => {
                n.what = What::Named {
                    title: t("narrator.controls.reset", &[tr(name)]),
                    active,
                };
            }
            Act::ResetPadKey(action) => {
                n.what = What::Named {
                    title: t(
                        "narrator.controls.reset",
                        &[tr(gamepad::action_caption(action))],
                    ),
                    active,
                };
            }
            _ => {}
        }
    }
    n.hint = tooltip_text(s, wd).map(|tip| tip.plain());
    if wd.list {
        // Stable while the list scrolls: its row and column.
        n.key = crate::widgets::key_of(&(list, wd.row, wd.x.round() as i32));
        n.parent = Some((list, wd.row));
    }
}
/// A list's rows as they are laid out: the row of each widget pushed and
/// each row's band, for the narration (`ContainerObjectSelectionList`'s
/// entries and the one under the mouse).
#[derive(Default)]
struct ListRows {
    start: usize,
    top: f32,
    bands: Vec<[f32; 2]>,
}
impl ListRows {
    /// A row starts at `y` with the next widget pushed.
    fn begin(&mut self, out: &[Widget], y: f32) {
        self.start = out.len();
        self.top = y;
    }
    /// The row ends at `y`: the widgets pushed since `begin` are in it.
    fn end(&mut self, out: &mut [Widget], y: f32) {
        let row = self.bands.len();
        out[self.start..].iter_mut().for_each(|w| w.row = row);
        self.bands.push([self.top, y]);
    }
}
fn pairs(opts: &[Opt]) -> Vec<Row> {
    opts.chunks(2)
        .map(|c| Row::Pair(c[0], c.get(1).copied()))
        .collect()
}
impl OptionsUi {
    /// A switch of `horizon-extras.txt` as the Extras page draws it: "Caption: On".
    fn extra_button(&self, s: &Settings, item: crate::extras::Item) -> Widget {
        let label = format!("{}: {}", item.caption(), item.value(&s.extras));
        button(0.0, 0.0, 150.0, Text::literal(label), Act::Extra(item))
    }
    fn select_main_section(&mut self, section: MainSection) {
        self.main_section = section;
        self.scroll = 0.0;
        self.settings_search.set_value("");
        self.settings_search.focused = false;
        self.focus = Some(FocusId::Act(Act::SelectMainSection(section)));
        self.can_change_value = false;
    }
    fn sync_main_search_focus(&mut self) {
        if self.page() == Page::Main {
            self.settings_search.focused = self.focus == Some(FocusId::Search);
        }
    }
    fn settings_search_active(&self) -> bool {
        self.settings_search.focused
            && matches!(
                self.page(),
                Page::Main
                    | Page::Video
                    | Page::Mods
                    | Page::Horizon
                    | Page::Controls
                    | Page::KeyBinds
            )
    }
    #[cfg(target_os = "android")]
    pub fn android_edit_value(&mut self, atlas: &HudAtlas) -> String {
        if self.page() == Page::Packs
            && let Some(pack) = &mut self.pack_screen
        {
            return pack.android_edit_value(&crate::screen_draw::Measure(&atlas.font));
        }
        let edit = if self.page() == Page::Language {
            &mut self.language_search
        } else {
            &mut self.settings_search
        };
        edit.move_cursor_to_end(false);
        edit.value.clone()
    }
    /// Whether the resource pack screen is open (not Create World's data packs on the same
    /// page).
    pub fn resource_packs_open(&self) -> bool {
        self.page() == Page::Packs && self.data_pack_dir.is_none()
    }
    /// The packs in `resourcepacks/` changed while the pack screen is open
    /// (`PackSelectionScreen`'s directory watcher): the screen is made again over
    /// `infos`, keeping the selection made on it so far.
    pub fn update_pack_infos(&mut self, infos: Vec<crate::pack_screen::PackInfo>) {
        if let Some(p) = self.pack_screen.take()
            && p.changed
        {
            self.pack_selection = p.commit();
            self.pack_reselected = true;
        }
        self.pack_infos = infos;
    }
    pub fn page(&self) -> Page {
        *self.stack.last().unwrap_or(&Page::Main)
    }
    /// Whether the screen's focus is a search box that takes the keys (an
    /// `EditBox` that `canConsumeInput`): the language list's, the settings
    /// search, or the pack screen's.
    pub fn typing(&self) -> bool {
        self.resource_error.is_none()
            && match self.page() {
                Page::Language => true,
                Page::Packs => self
                    .pack_screen
                    .as_ref()
                    .is_some_and(|p| p.search_focused()),
                _ => self.settings_search_active(),
            }
    }
    /// Jump straight to a page (control socket / tests).
    pub fn show(&mut self, page: Page) {
        if page != Page::Main {
            self.push(page);
        }
    }
    pub fn open(&mut self, in_world: bool) {
        self.open_at(in_world, Page::Main);
    }
    /// Create World's Data Packs (`openDataPackSelectionScreen`): the Packs
    /// page on the new world's pack folder `dir`, `selected` chosen;
    /// `resources` holds the built-in pack's icon.
    pub fn open_data_packs(
        &mut self,
        dir: std::path::PathBuf,
        selected: Vec<String>,
        resources: std::path::PathBuf,
    ) {
        self.open_at(false, Page::Packs);
        self.pack_infos = crate::datapack::screen_packs(&dir, &resources);
        self.data_pack_resources = resources;
        self.pack_selection = selected;
        self.data_pack_stamp = (crate::datapack::folder_stamp(&dir), Instant::now());
        self.data_pack_dir = Some(dir);
    }
    /// `PackSelectionScreen.tick`'s watcher: once a second, the Data Packs
    /// folder's packs are listed again if it changed, the selection kept
    /// (the search text and scroll start over).
    fn watch_data_packs(&mut self, atlas: &HudAtlas, size: (f32, f32)) {
        let Some(dir) = &self.data_pack_dir else {
            return;
        };
        if self.data_pack_stamp.1.elapsed().as_secs() < 1 {
            return;
        }
        let stamp = crate::datapack::folder_stamp(dir);
        let changed = stamp != self.data_pack_stamp.0;
        self.data_pack_stamp = (stamp, Instant::now());
        if !changed {
            return;
        }
        self.pack_infos = crate::datapack::screen_packs(dir, &self.data_pack_resources);
        if let Some(p) = self.pack_screen.take() {
            self.pack_selection = p.commit();
            self.packs(atlas, size).changed = p.changed;
        }
    }
    /// Steps a slider option forward or backward, derived from its own slider definition.
    pub fn step_slider_option(
        &mut self,
        s: &mut Settings,
        opt: Opt,
        forward: bool,
        width: f32,
    ) -> Vec<Event> {
        let volume = |s: &Settings| match opt {
            Opt::Volume(0) => Some(s.master_volume),
            Opt::Volume(i) => Some(s.volumes[i]),
            _ => None,
        };
        let before_vol = volume(s);
        opt.step_slider(s, forward, width);
        self.slider_value = None;
        let mut events = vec![Event::Changed, Event::SliderDrag];
        if let (Opt::Volume(source), Some(after)) = (opt, volume(s))
            && before_vol != Some(after)
        {
            events.push(Event::Volume(source, after));
        }
        events
    }
    /// Open a page whose Done/Escape returns directly to the calling screen.
    pub fn open_at(&mut self, in_world: bool, page: Page) {
        self.stack.clear();
        self.data_pack_dir = None;
        self.focus = None;
        self.can_change_value = false;
        self.main_section = MainSection::General;
        if page == Page::Main {
            self.settings_search.set_value("");
            self.settings_search.focused = false;
        }
        self.push(page);
        self.in_world = in_world;
        self.selected_key = None;
    }
    fn push(&mut self, page: Page) {
        self.stack.push(page);
        self.scroll = 0.0;
        self.scrollbar_drag_y = None;
        self.focus = None;
        self.can_change_value = false;
        if matches!(
            page,
            Page::Main
                | Page::Cosmetics
                | Page::Video
                | Page::Mods
                | Page::Horizon
                | Page::Controls
                | Page::KeyBinds
        ) {
            self.settings_search.set_value("");
            self.settings_search.focused = false;
        }
        if page == Page::Video {
            self.volt_video.reset();
        }
        if page == Page::Mods {
            self.volt_mods.reset();
        }
        if page == Page::Horizon {
            self.volt_horizon.reset();
        }
        if page == Page::Language {
            self.language_choice = None;
            self.language_search.set_value("");
            self.center_language = true;
        }
        if page == Page::Packs {
            self.pack_screen = None;
        }
        if matches!(
            page,
            Page::Graphics | Page::GraphicsAdvanced | Page::GraphicsHdr
        ) {
            self.graphics.reset();
        }
        if page == Page::SplitProfiles {
            self.split_profiles.reset();
        }
    }
    /// The graphics screen level of `page`, if it is one.
    fn graphics_level(page: Page) -> Option<crate::graphics_ui::Level> {
        match page {
            Page::Graphics => Some(crate::graphics_ui::Level::Simple),
            Page::GraphicsAdvanced => Some(crate::graphics_ui::Level::Advanced),
            Page::GraphicsHdr => Some(crate::graphics_ui::Level::Hdr),
            _ => None,
        }
    }
    /// The name of a Horizon pack's options page past its first, as the page's title.
    fn pack_page_title(s: &Settings, page: Page) -> Option<Text> {
        let Page::NativePackOptions(pack, at @ 1..) = page else {
            return None;
        };
        let page = s.shader_packs.get(pack)?.pages.get(usize::from(at))?;
        Some(Text::literal(&page.name))
    }
    fn title(page: Page) -> &'static str {
        match page {
            Page::Main => "options.title",
            Page::Video => "options.videoTitle",
            Page::Sound => "options.sounds.title",
            Page::Skin => "options.skinCustomisation.title",
            Page::Cosmetics => "horizon.pages.cosmetics",
            Page::Online => "options.online.title",
            Page::Controls => "controls.title",
            Page::KeyBinds => "controls.keybinds.title",
            Page::Mouse => "options.mouse_settings.title",
            Page::Chat => "options.chat.title",
            Page::Accessibility => "options.accessibility.title",
            Page::Language => "options.language.title",
            Page::Font => "options.font.title",
            Page::Packs => "resourcePack.title",
            Page::Mods => "horizon.pages.mods",
            Page::NativeMod(_) => "Mod Settings",
            Page::ShaderPacks => "horizon.pages.shader_packs",
            Page::ShaderOptions | Page::NativePackOptions(..) => "horizon.pages.shader_options",
            Page::Graphics | Page::GraphicsAdvanced | Page::GraphicsHdr | Page::HdrCalibration => {
                "options.videoTitle"
            }
            Page::Controller => "horizon.pages.controller",
            Page::PadBinds => "horizon.pages.controller_binds",
            Page::Extras => "horizon.pages.extras",
            Page::Touch => "Touch Controls",
            Page::Credits => "credits_and_attribution.screen.title",
            Page::Horizon => "horizon.pages.settings",
            Page::Agent => "horizon.pages.agent",
            Page::SplitProfiles => "horizon.pages.split_profiles",
        }
    }
    fn scrollbar_x(&self, width: f32) -> f32 {
        if self.page() == Page::Main {
            let geometry = main_geometry(width, self.size.1);
            geometry.list_x + geometry.list_w - 7.0
        } else {
            (width / 2.0).floor()
                + match self.page() {
                    Page::KeyBinds | Page::PadBinds => 178.0,
                    Page::Language => 118.0,
                    _ => 163.0,
                }
        }
    }
    fn filter_option_rows(&self, rows: Vec<Row>) -> Vec<Row> {
        let query = self.settings_search.value.to_lowercase();
        if query.is_empty() {
            return rows;
        }
        let mut filtered = Vec::new();
        let mut pending_header = None;
        for row in rows {
            let matches = |opt: Opt| lang::get(opt.caption()).to_lowercase().contains(&query);
            let visible = match row {
                Row::Header(key) => {
                    pending_header = Some(key);
                    continue;
                }
                Row::Big(opt) if matches(opt) => vec![Row::Big(opt)],
                Row::Pair(a, b) => pairs(
                    &[Some(a), b]
                        .into_iter()
                        .flatten()
                        .filter(|opt| matches(*opt))
                        .collect::<Vec<_>>(),
                ),
                // Keep navigation available regardless of the query.
                Row::Buttons(a, b) => {
                    filtered.push(Row::Buttons(a, b));
                    continue;
                }
                _ => Vec::new(),
            };
            if !visible.is_empty() {
                // Emit a section heading only when its first matching option is found.
                if let Some(key) = pending_header.take() {
                    filtered.push(Row::Header(key));
                }
                filtered.extend(visible);
            }
        }
        filtered
    }

    /// A native mod's page: its name, its keys as Key Binds rows (the
    /// player's choice, else the default), then its buttons.
    fn native_rows(&self, s: &Settings, i: usize) -> Vec<Row> {
        let Some(m) = s.mods.installed.get(i) else {
            return Vec::new();
        };
        let mut rows = vec![Row::Note(m.title.clone())];
        let Some(page) = &m.native else {
            return rows;
        };
        let chosen = s.mods.keys.get(&m.id);
        for (k, [name, label, default]) in page.keys.iter().enumerate() {
            let key = chosen.and_then(|c| c.get(name)).unwrap_or(default);
            let mut message = keybinds::display_name(key);
            if self.selected_native_key == Some((i, k)) {
                message = Text::literal("> ")
                    .append(message.with_color(text::WHITE))
                    .append(" <")
                    .with_color(text::YELLOW);
            }
            let caption = button(0.0, 0.0, 150.0, Text::literal(label.clone()), Act::None);
            let change = button(0.0, 0.0, 150.0, message, Act::NativeKey(i, k));
            rows.push(Row::Buttons(inactive(caption), Some(change)));
        }
        for (b, label) in page.buttons.iter().enumerate() {
            let widget = button(
                0.0,
                0.0,
                310.0,
                Text::literal(label.clone()),
                Act::NativeButton(i, b),
            );
            rows.push(Row::Buttons(widget, None));
        }
        rows
    }

    fn cosmetics_rows(&self, s: &Settings) -> Vec<Row> {
        use CosmeticCategory as Category;
        use CosmeticToggle as Toggle;
        let cosmetics = &s.cosmetics;
        let toggle = |kind: Toggle, name: &str, enabled: bool| {
            button(
                0.0,
                0.0,
                150.0,
                Text::literal(format!("{name}: {}", on_off(enabled).plain())),
                Act::CosmeticToggle(kind),
            )
        };
        let choice = |category: Category| {
            let value = if category == Category::LoadoutPresets {
                cosmetics.loadouts[cosmetics.active_loadout()].name.clone()
            } else {
                category.choices()[usize::from(cosmetics.selection(category))].to_owned()
            };
            button(
                0.0,
                0.0,
                150.0,
                Text::literal(format!("{}: {value}", category.label())),
                Act::CosmeticCycle(category),
            )
        };
        let palette = ["Volt Green", "Aurora Blue", "Prism Violet", "Ember Orange"]
            [usize::from(cosmetics.palette % 4)];
        let mut rows = vec![
            Row::Note("Local-only appearance. Nothing here is sent to a server.".into()),
            Row::Header("Cosmetics & Clarity"),
            Row::Buttons(
                toggle(Toggle::Enabled, "Cosmetics", cosmetics.enabled),
                Some(toggle(
                    Toggle::ReducedEffects,
                    "Reduced Effects",
                    cosmetics.reduced_effects,
                )),
            ),
            Row::Buttons(
                toggle(Toggle::Animated, "Animated", cosmetics.animated),
                Some(toggle(
                    Toggle::HideInFirstPerson,
                    "Hide in First Person",
                    cosmetics.hide_in_first_person,
                )),
            ),
            Row::Header("Color & Loadouts"),
            Row::Buttons(
                button(
                    0.0,
                    0.0,
                    150.0,
                    Text::literal(format!("Palette: {palette}")),
                    Act::CosmeticPalette,
                ),
                Some(choice(Category::LoadoutPresets)),
            ),
            Row::Buttons(
                choice(Category::Collections),
                Some(button(
                    0.0,
                    0.0,
                    150.0,
                    Text::literal("Apply Collection"),
                    Act::CosmeticApplyCollection,
                )),
            ),
            Row::Buttons(
                button(
                    0.0,
                    0.0,
                    150.0,
                    Text::literal("Apply Active Loadout"),
                    Act::CosmeticApplyLoadout,
                ),
                Some(button(
                    0.0,
                    0.0,
                    150.0,
                    Text::literal("Save Current Look"),
                    Act::CosmeticSaveLoadout,
                )),
            ),
            Row::Header("Appearance"),
        ];
        let categories: Vec<_> = Category::ALL
            .into_iter()
            .filter(|category| {
                !matches!(
                    *category,
                    Category::Collections | Category::LoadoutPresets | Category::CosmeticSounds
                )
            })
            .collect();
        for pair in categories.chunks(2) {
            rows.push(Row::Buttons(
                choice(pair[0]),
                pair.get(1).copied().map(choice),
            ));
        }
        rows
    }

    fn list_rows(&self, s: &Settings) -> Vec<Row> {
        match self.page() {
            Page::Extras => {
                // Each section's switches two to a row, as vanilla's
                // OptionsList.addSmall lays out an options screen.
                let extra = |item: crate::extras::Item| {
                    let value = format!("{}: {}", item.caption(), item.value(&s.extras));
                    let label = if item.key_name().is_some() && self.selected_key == item.key_name()
                    {
                        Text::literal(format!("> {value} <")).with_color(text::YELLOW)
                    } else {
                        Text::literal(value)
                    };
                    let widget = button(0.0, 0.0, 150.0, label, Act::Extra(item));
                    // A setting of a switch that is off does nothing: inactive,
                    // as vanilla greys out an option that can't apply.
                    if item
                        .parent()
                        .is_some_and(|parent| parent.switch(&s.extras) == Some(false))
                    {
                        inactive(widget)
                    } else {
                        widget
                    }
                };
                let mut rows = Vec::new();
                let mut section = Vec::new();
                let flush = |rows: &mut Vec<Row>, section: &mut Vec<crate::extras::Item>| {
                    rows.extend(
                        section
                            .chunks(2)
                            .map(|c| Row::Buttons(extra(c[0]), c.get(1).map(|&b| extra(b)))),
                    );
                    section.clear();
                };
                for row in crate::extras::rows() {
                    match row {
                        Err(header) => {
                            flush(&mut rows, &mut section);
                            rows.push(Row::Header(header));
                        }
                        Ok(item) => section.push(item),
                    }
                }
                flush(&mut rows, &mut section);
                rows
            }
            Page::Horizon => {
                // Two to a row, as vanilla's OptionsList.addSmall lays out
                // buttons; each opens a page built from vanilla's widgets.
                let open =
                    |key: &str, page: Page| button(0.0, 0.0, 150.0, tr(key), Act::Push(page));
                vec![
                    Row::Buttons(
                        open("horizon.pages.open.graphics", Page::Graphics),
                        Some(open(
                            "horizon.pages.open.graphics_advanced",
                            Page::GraphicsAdvanced,
                        )),
                    ),
                    Row::Buttons(
                        open("horizon.pages.open.shader_packs", Page::ShaderPacks),
                        Some(open("horizon.pages.open.controller", Page::Controller)),
                    ),
                    Row::Buttons(
                        open("horizon.pages.open.extras", Page::Extras),
                        Some(open("horizon.pages.open.mods", Page::Mods)),
                    ),
                    Row::Buttons(
                        self.extra_button(s, crate::extras::Item::DiscordPresence),
                        Some(self.extra_button(s, crate::extras::Item::DiscordOverlay)),
                    ),
                    // No AI hides the AI Agent page and everything AI.
                    Row::Buttons(
                        if s.extras.no_ai {
                            self.extra_button(s, crate::extras::Item::NoAi)
                        } else {
                            open("horizon.pages.open.agent", Page::Agent)
                        },
                        None,
                    ),
                ]
                .into_iter()
                .chain(
                    (!s.extras.no_ai).then(|| {
                        Row::Buttons(self.extra_button(s, crate::extras::Item::NoAi), None)
                    }),
                )
                .collect()
            }
            Page::Agent => {
                let mut rows = vec![Row::Buttons(
                    self.extra_button(s, crate::extras::Item::AgentControl),
                    Some(button(
                        0.0,
                        0.0,
                        150.0,
                        tr("horizon.agent.copy_details"),
                        Act::CopyAgentDetails,
                    )),
                )];
                rows.extend(self.agent_status.iter().cloned().map(Row::Note));
                rows
            }
            Page::Video => {
                // Horizon's graphics screens, Simple and Advanced.
                let mut rows = vec![Row::Buttons(
                    button(
                        0.0,
                        0.0,
                        150.0,
                        tr("horizon.pages.open.horizon_graphics"),
                        Act::Push(Page::Graphics),
                    ),
                    Some(button(
                        0.0,
                        0.0,
                        150.0,
                        tr("horizon.pages.open.graphics_advanced"),
                        Act::Push(Page::GraphicsAdvanced),
                    )),
                )];
                rows.push(Row::Header("options.video.display.header"));
                rows.push(Row::Big(Opt::ExclusiveMode));
                rows.extend(pairs(&[
                    Opt::MaxFps,
                    Opt::Vsync,
                    Opt::InactivityFps,
                    Opt::GuiScale,
                    Opt::Fullscreen,
                    Opt::ExclusiveFullscreen,
                    Opt::Gamma,
                    Opt::GraphicsBackend,
                ]));
                rows.push(Row::Header("options.video.quality.header"));
                rows.push(Row::Big(Opt::Preset));
                rows.extend(pairs(&[
                    Opt::BiomeBlend,
                    Opt::RenderDistance,
                    Opt::ChunkBuilder,
                    Opt::SimulationDistance,
                    Opt::SmoothLighting,
                    Opt::Clouds,
                    Opt::Particles,
                    Opt::Mipmaps,
                    Opt::EntityShadows,
                    Opt::EntityDistance,
                    Opt::MenuBlur,
                    Opt::CloudRange,
                    Opt::CutoutLeaves,
                    Opt::ImprovedTransparency,
                    Opt::TextureFiltering,
                    Opt::MaxAnisotropy,
                    Opt::WeatherRadius,
                ]));
                rows.push(Row::Header("options.video.preferences.header"));
                rows.extend(pairs(&[
                    Opt::Autosave,
                    Opt::Vignette,
                    Opt::AttackIndicator,
                    Opt::ChunkFade,
                ]));
                self.filter_option_rows(rows)
            }
            Page::Sound => {
                // SoundOptionsScreen, without Audio Device: Horizon opens the
                // output device itself and cannot switch it.
                let mut rows = vec![Row::Big(Opt::Volume(0))];
                let others: Vec<Opt> = (1..SOUND_SOURCES.len()).map(Opt::Volume).collect();
                rows.extend(pairs(&others));
                rows.extend(pairs(&[Opt::ShowSubtitles, Opt::DirectionalAudio]));
                rows.extend(pairs(&[Opt::MusicFrequency, Opt::MusicToast]));
                rows.push(Row::Big(Opt::SoundDevice));
                rows
            }
            Page::Skin => {
                // SkinCustomizationScreen: the seven layers, Wavey Capes, then Main Hand.
                let mut opts: Vec<Opt> = (0..MODEL_PART_KEYS.len()).map(Opt::ModelPart).collect();
                opts.push(Opt::WaveyCapes);
                opts.push(Opt::MainHand);
                pairs(&opts)
            }
            Page::Cosmetics => self.cosmetics_rows(s),
            Page::Online => {
                // OnlineOptionsScreen without the Xbox and friends-list parts.
                let mut rows = vec![Row::Header("options.online.friends.header")];
                rows.extend(pairs(&[Opt::InGameNotification, Opt::SharePresence]));
                rows.push(Row::Header("options.online.servers.header"));
                rows.push(Row::Big(Opt::AllowServerListing));
                rows.push(Row::Header("options.online.realms.header"));
                rows.push(Row::Big(Opt::RealmsNotifications));
                rows
            }
            Page::Controls => {
                let mut rows = vec![Row::Buttons(
                    button(
                        0.0,
                        0.0,
                        150.0,
                        tr("options.mouse_settings"),
                        Act::Push(Page::Mouse),
                    ),
                    Some(button(
                        0.0,
                        0.0,
                        150.0,
                        tr("controls.keybinds"),
                        Act::Push(Page::KeyBinds),
                    )),
                )];
                #[cfg(target_os = "android")]
                rows.insert(0, Row::Big(Opt::AndroidInputMode));
                let controls = vanilla_control_options();
                #[cfg(target_os = "android")]
                let controls = {
                    let mut controls = controls;
                    controls.push(Opt::TouchAutoSprint);
                    controls
                };
                rows.extend(pairs(&controls));
                rows.push(Row::Buttons(
                    button(
                        0.0,
                        0.0,
                        if cfg!(target_os = "android") {
                            150.0
                        } else {
                            310.0
                        },
                        Text::literal("Controller Settings..."),
                        Act::Push(Page::Controller),
                    ),
                    {
                        #[cfg(target_os = "android")]
                        {
                            Some(button(
                                0.0,
                                0.0,
                                150.0,
                                Text::literal("Touch Controls..."),
                                Act::Push(Page::Touch),
                            ))
                        }
                        #[cfg(not(target_os = "android"))]
                        {
                            None
                        }
                    },
                ));
                self.filter_option_rows(rows)
            }
            Page::Touch => {
                let mut rows = vec![Row::Header("Movement & Look Sensitivity")];
                rows.push(Row::Big(Opt::TouchMode));
                rows.extend(pairs(&[
                    Opt::TouchCrosshairGestures,
                    Opt::TouchAttackButtonLook,
                    Opt::TouchSensitivity,
                    Opt::TouchSensitivityHorizontal,
                    Opt::TouchSensitivityVertical,
                ]));
                rows.push(Row::Header("HUD Buttons & Layout"));
                rows.extend(pairs(&[
                    Opt::TouchOffhand,
                    Opt::TouchShield,
                    Opt::TouchButtonScale,
                    Opt::TouchCircleSize,
                    Opt::TouchAttackSide,
                    Opt::DebugGuiScale,
                    Opt::TouchLeftHand,
                    Opt::TouchSwapJumpSneak,
                ]));
                rows.push(Row::Header("Joystick, Actions & Gyroscope"));
                rows.extend(pairs(&[
                    Opt::TouchAnalog,
                    Opt::TouchSprintButton,
                    Opt::TouchSprintToggle,
                    Opt::TouchInventoryControls,
                    Opt::TouchInteract,
                    Opt::TouchDynamicJoystick,
                    Opt::TouchDynamicAreaX,
                    Opt::TouchDynamicAreaY,
                    Opt::AndroidGyroscope,
                    Opt::AndroidGyroSensitivity,
                ]));
                #[cfg(target_os = "android")]
                rows.push(Row::Buttons(
                    button(
                        0.0,
                        0.0,
                        310.0,
                        Text::literal("Customize Touch & GoyControl Layout..."),
                        Act::TouchControls,
                    ),
                    None,
                ));
                self.filter_option_rows(rows)
            }
            Page::Controller => {
                let mut rows = vec![Row::Buttons(
                    button(
                        0.0,
                        0.0,
                        310.0,
                        tr("horizon.pages.open.controller_binds"),
                        Act::Push(Page::PadBinds),
                    ),
                    None,
                )];
                rows.extend(pairs(&[
                    Opt::PadEnabled,
                    Opt::PadVibration,
                    Opt::PadAdaptiveTriggers,
                    Opt::PadLightbar,
                    Opt::PadLookSensitivity,
                    Opt::PadToggleSneak,
                    Opt::PadInvertX,
                    Opt::PadInvertY,
                    Opt::PadMoveDeadzone,
                    Opt::PadLookDeadzone,
                    Opt::PadGlyphs,
                    Opt::PadMenuNav,
                    Opt::PadKeyboard,
                ]));
                rows
            }
            Page::Mouse => pairs(MOUSE_OPTIONS),
            Page::Chat => pairs(&[
                Opt::ChatVisibility,
                Opt::ChatColors,
                Opt::ChatLinks,
                Opt::ChatLinksPrompt,
                Opt::ChatOpacity,
                Opt::TextBackgroundOpacity,
                Opt::ChatScale,
                Opt::ChatLineSpacing,
                Opt::ChatWidth,
                Opt::ChatHeightFocused,
                Opt::ChatHeightUnfocused,
                Opt::Narrator,
                Opt::AutoSuggestions,
                Opt::HideMatchedNames,
                Opt::ReducedDebugInfo,
                Opt::OnlySecureChat,
                Opt::SaveChatDrafts,
            ]),
            Page::Accessibility => {
                let mut rows = vec![Row::Buttons(
                    option_widget(s, Opt::Narrator, 0.0, 0.0, 150.0),
                    Some(button(
                        0.0,
                        0.0,
                        150.0,
                        tr("options.controls"),
                        Act::Push(Page::Controls),
                    )),
                )];
                rows.extend(pairs(&ACCESSIBILITY_OPTIONS[1..]));
                rows
            }
            Page::Font => pairs(&[Opt::ForceUnicode, Opt::JapaneseGlyphs]),
            Page::Mods => {
                if s.mods.installed.is_empty() {
                    return vec![Row::Header("horizon.mods.empty")];
                }
                s.mods
                    .installed
                    .iter()
                    .enumerate()
                    .map(|(i, installed)| {
                        let mut label = Text::literal(format!("{}: ", installed.title))
                            .append(on_off(s.mods.is_on(i)));
                        if installed.problem.as_deref() == Some(crate::mod_list::NOT_BUILT) {
                            label = label.append(tr("horizon.mods.not_built"));
                        } else if installed.problem.is_some() {
                            label = label.append(tr("horizon.mods.stopped"));
                        } else if installed.dev {
                            label = label.append(tr("horizon.mods.dev"));
                        }
                        let dead = installed.dev || installed.id.is_empty();
                        // Only native mods with actual settings need a second button.
                        if installed.has_settings
                            || installed.native.as_ref().is_some_and(|page| {
                                !page.keys.is_empty() || !page.buttons.is_empty()
                            })
                        {
                            let toggle = button(0.0, 0.0, 150.0, label, Act::ToggleMod(i));
                            let settings = button(
                                0.0,
                                0.0,
                                150.0,
                                tr("horizon.mods.settings"),
                                Act::ModSettings(i),
                            );
                            Row::Buttons(
                                if dead { inactive(toggle) } else { toggle },
                                Some(settings),
                            )
                        } else {
                            let widget = button(0.0, 0.0, 310.0, label, Act::ToggleMod(i));
                            Row::Buttons(if dead { inactive(widget) } else { widget }, None)
                        }
                    })
                    .collect()
            }
            Page::NativeMod(i) => self.native_rows(s, i),
            Page::ShaderPacks => {
                if s.shader_packs.is_empty() {
                    return vec![Row::Header("horizon.shader_packs.empty")];
                }
                let picked = s
                    .shader_packs
                    .iter()
                    .position(|p| p.file == s.horizon.shader_pack);
                let options = picked.and_then(|i| {
                    let pack = &s.shader_packs[i];
                    let act = match pack.kind {
                        crate::shader_pack_list::Kind::Classic => Act::ShaderOptions,
                        _ if pack.options.is_empty() => return None,
                        crate::shader_pack_list::Kind::Horizon => Act::NativePackOptions(i),
                    };
                    let label = tr("horizon.shader_options.open");
                    Some(Row::Buttons(button(0.0, 0.0, 310.0, label, act), None))
                });
                options
                    .into_iter()
                    .chain(s.shader_packs.iter().enumerate().map(|(i, pack)| {
                        let kind = match pack.kind {
                            crate::shader_pack_list::Kind::Horizon => {
                                lang::get("horizon.shader_packs.kind_horizon")
                            }
                            crate::shader_pack_list::Kind::Classic => String::new(),
                        };
                        let label = Text::literal(format!("{}{kind}: ", pack.title))
                            .append(on_off(s.horizon.shader_pack == pack.file));
                        Row::Buttons(button(0.0, 0.0, 310.0, label, Act::PickShaderPack(i)), None)
                    }))
                    .collect()
            }
            Page::ShaderOptions => shader_option_rows(s),
            Page::NativePackOptions(i, at) => native_pack_option_rows(s, i, at),
            _ => {
                let _ = s;
                Vec::new()
            }
        }
    }
    /// Build every widget of the current page.
    fn layout(&mut self, s: &Settings, w: f32, h: f32) -> (Vec<Widget>, f32, f32, f32) {
        let mut out = Vec::new();
        let mut rows = ListRows::default();
        let page = self.page();
        let cx = (w / 2.0).floor();
        if page == Page::Main {
            let geometry = main_geometry(w, h);
            self.settings_search.x = geometry.search_x;
            self.settings_search.y = geometry.search_y;
            self.settings_search.width = geometry.search_w;
            self.settings_search.height = geometry.search_h;
        } else if matches!(page, Page::Video | Page::Controls | Page::KeyBinds) {
            self.settings_search.x = cx - 100.0;
            self.settings_search.y = 17.0;
            self.settings_search.width = 200.0;
            self.settings_search.height = 15.0;
        }
        let done = |y: f32| button(cx - 100.0, y, 200.0, tr("gui.done"), Act::Done);
        // (list top, list bottom, content height)
        let (mut top, mut bottom, mut content) = (33.0, h - 33.0, 0.0);
        match page {
            Page::Main => {
                let geometry = main_geometry(w, h);
                let compact = geometry.panel_w < 600.0;
                let tab_w = geometry.tabs_w / MainSection::ALL.len() as f32;
                for (index, section) in MainSection::ALL.into_iter().enumerate() {
                    let label = if compact {
                        section.compact_label()
                    } else {
                        section.label()
                    };
                    out.push(button(
                        geometry.tabs_x + index as f32 * tab_w + 1.0,
                        geometry.tabs_y + 2.0,
                        (tab_w - 2.0).max(1.0),
                        Text::literal(label),
                        Act::SelectMainSection(section),
                    ));
                }

                top = geometry.list_y;
                bottom = geometry.list_bottom;
                let query = self.settings_search.value.trim().to_lowercase();
                let sections: &[MainSection] = if query.is_empty() {
                    std::slice::from_ref(&self.main_section)
                } else {
                    &MainSection::ALL
                };
                let entries: Vec<_> = sections
                    .iter()
                    .copied()
                    .flat_map(|section| {
                        main_entries(section, self.split_guest, s)
                            .into_iter()
                            .map(move |entry| (section, entry))
                    })
                    .filter(|(section, entry)| main_entry_matches(*section, *entry, s, &query))
                    .collect();
                let row_h = 30.0;
                let mut y = top + 5.0 - self.scroll;
                if entries.is_empty() {
                    rows.begin(&out, y);
                    out.push(Widget {
                        x: geometry.list_x + 12.0,
                        y: y + 4.0,
                        w: (geometry.list_w - 24.0).max(1.0),
                        h: 12.0,
                        kind: WKind::Text {
                            text: Text::literal("No settings match your search."),
                            color: GLASS_MUTED,
                            centered: false,
                        },
                        list: true,
                        row: 0,
                    });
                    y += row_h;
                    rows.end(&mut out, y);
                } else {
                    for (section, entry) in entries {
                        let row_start = out.len();
                        rows.begin(&out, y);
                        match entry {
                            MainEntry::Option(opt) => {
                                let base_label = tr(opt.caption());
                                let label = if query.is_empty() {
                                    base_label
                                } else {
                                    Text::literal(format!(
                                        "{}  ·  {}",
                                        section.label(),
                                        base_label.plain()
                                    ))
                                };
                                let label_w = (geometry.list_w * 0.49).max(72.0);
                                out.push(Widget {
                                    x: geometry.list_x + 12.0,
                                    y: y + 2.0,
                                    w: (label_w - 16.0).max(1.0),
                                    h: 20.0,
                                    kind: WKind::MainLabel {
                                        text: label,
                                        option: opt,
                                        section,
                                    },
                                    list: true,
                                    row: 0,
                                });
                                let control_x = geometry.list_x + label_w;
                                let control_w = (geometry.list_w - label_w - 12.0).max(1.0);
                                let mut control =
                                    option_widget(s, opt, control_x, y + 2.0, control_w);
                                control.list = true;
                                out.push(control);
                            }
                            MainEntry::Page(page, enabled) => {
                                let widget = button(
                                    geometry.list_x + 8.0,
                                    y + 2.0,
                                    (geometry.list_w - 16.0).max(1.0),
                                    main_entry_label(entry),
                                    Act::Push(page),
                                );
                                out.push(if enabled { widget } else { inactive(widget) });
                            }
                            MainEntry::ShaderOptions(enabled) => {
                                let widget = button(
                                    geometry.list_x + 8.0,
                                    y + 2.0,
                                    (geometry.list_w - 16.0).max(1.0),
                                    main_entry_label(entry),
                                    Act::ShaderOptions,
                                );
                                out.push(if enabled { widget } else { inactive(widget) });
                            }
                        }
                        y += row_h;
                        out[row_start..].iter_mut().for_each(|widget| widget.list = true);
                        rows.end(&mut out, y);
                    }
                }
                content = y + self.scroll - top + 2.0;

                let done_w = 110.0;
                let reset_w = 142.0;
                let done_x = geometry.panel_x + geometry.panel_w - 12.0 - done_w;
                let reset_x = done_x - 8.0 - reset_w;
                let reset = button(
                    reset_x,
                    geometry.footer_y,
                    reset_w,
                    Text::literal("Reset to Defaults"),
                    Act::ResetMainSection,
                );
                out.push(if main_section_changed(self.main_section, s) {
                    reset
                } else {
                    inactive(reset)
                });
                out.push(button(done_x, geometry.footer_y, done_w, tr("gui.done"), Act::Done));
            }
            Page::Credits => {
                // CreditsAndAttributionScreen: the title header, three 210-wide
                // buttons 8 apart (HeaderAndFooterLayout: 30 below the header
                // unless the footer is closer), Done.
                out.push(Widget {
                    x: 0.0,
                    y: 12.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr(Self::title(page)),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                    row: 0,
                });
                let y = (33.0 + 30.0f32).min(h - 33.0 - 76.0);
                let x = cx - 105.0;
                out.push(button(
                    x,
                    y,
                    210.0,
                    tr("credits_and_attribution.button.credits"),
                    Act::Credits,
                ));
                // ConfirmLinkScreen to minecraft.net: Horizon opens no links.
                for (i, key) in [
                    "credits_and_attribution.button.attribution",
                    "credits_and_attribution.button.licenses",
                ]
                .into_iter()
                .enumerate()
                {
                    let y = y + 28.0 * (i + 1) as f32;
                    out.push(inactive(button(x, y, 210.0, tr(key), Act::None)));
                }
                out.push(done(h - 27.0));
                top = 0.0;
                bottom = 0.0;
            }
            Page::KeyBinds => {
                top = 38.0;
                out.push(Widget {
                    x: 0.0,
                    y: 4.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr(Self::title(page)),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                    row: 0,
                });
                let keypad = s.keypad.enabled;
                if cfg!(target_os = "android") || keypad {
                    top = 64.0;
                    out.push(button(
                        cx - 150.0,
                        39.0,
                        300.0,
                        Text::literal(if keypad {
                            "Input profile: D-pad / keypad"
                        } else {
                            "Input profile: Keyboard"
                        }),
                        Act::KeyboardProfile,
                    ));
                }
                let label = |name: &str| {
                    crate::keypad::ACTIONS
                        .iter()
                        .find(|a| a.0 == name)
                        .map_or_else(|| lang::get(name), |a| a.1.to_owned())
                };
                let mut mappings: Vec<(&str, &str)> = if keypad {
                    crate::keypad::ACTIONS
                        .iter()
                        .map(|a| (a.0, "movement"))
                        .collect()
                } else {
                    MAPPINGS.iter().map(|(n, _, c)| (*n, *c)).collect()
                };
                let query = self.settings_search.value.to_lowercase();
                mappings.retain(|(name, _)| {
                    query.is_empty() || label(name).to_lowercase().contains(&query)
                });
                mappings.sort_by(|a, b| {
                    let ca = CATEGORIES.iter().position(|c| *c == a.1).unwrap_or(99);
                    let cb = CATEGORIES.iter().position(|c| *c == b.1).unwrap_or(99);
                    ca.cmp(&cb).then_with(|| label(a.0).cmp(&label(b.0)))
                });
                let row_left = cx - 170.0;
                let scrollbar_x = row_left + 340.0 + 6.0 + 2.0;
                // VideoSettingsScreen.addTitle: a changed graphics API needs a restart.
                if page == Page::Video && s.horizon.api != s.startup_api {
                    out.push(Widget {
                        x: 0.0,
                        y: 15.0,
                        w,
                        h: 9.0,
                        kind: WKind::Text {
                            text: tr("options.restartRequired"),
                            color: rgba(223, 80, 80, 255),
                            centered: true,
                        },
                        list: false,
                        row: 0,
                    });
                }
                let list_start = out.len();
                let mut y = top + 2.0 - self.scroll;
                let mut last_category = "";
                for (name, category) in mappings {
                    if category != last_category {
                        last_category = category;
                        rows.begin(&out, y);
                        let label =
                            Text::translate(&format!("key.category.minecraft.{category}"), &[])
                                .with_style(&Style {
                                    bold: Some(true),
                                    underlined: Some(true),
                                    ..Style::default()
                                });
                        out.push(Widget {
                            x: 0.0,
                            y: y + 7.0,
                            w,
                            h: 9.0,
                            kind: WKind::Text {
                                text: label,
                                color: u32::MAX,
                                centered: true,
                            },
                            list: false,
                            row: 0,
                        });
                        y += 20.0;
                        rows.end(&mut out, y);
                    }
                    rows.begin(&out, y);
                    out.push(Widget {
                        x: row_left + 2.0,
                        y: y + 6.0,
                        w: 200.0,
                        h: 9.0,
                        kind: WKind::Text {
                            text: if keypad {
                                Text::literal(label(name))
                            } else {
                                tr(name)
                            },
                            color: u32::MAX,
                            centered: false,
                        },
                        list: false,
                        row: 0,
                    });
                    let key = if keypad {
                        s.keypad
                            .keys(name)
                            .first()
                            .cloned()
                            .unwrap_or_else(|| "key.keyboard.unknown".into())
                    } else {
                        s.keys.get(name).to_owned()
                    };
                    let mut message = keybinds::display_name(&key);
                    let conflicts: Vec<_> = if keypad {
                        crate::keypad::ACTIONS
                            .iter()
                            .filter(|a| {
                                a.0 != name
                                    && s.keypad.keys(a.0).contains(&key)
                                    && key != "key.keyboard.unknown"
                            })
                            .map(|a| a.0)
                            .collect()
                    } else {
                        s.keys.conflicts(name)
                    };
                    if !conflicts.is_empty() {
                        message = Text::literal("[ ")
                            .append(message.with_color(text::WHITE))
                            .append(" ]")
                            .with_color(text::YELLOW);
                    }
                    if self.selected_key == Some(name) {
                        message = Text::literal("> ")
                            .append(message.with_style(&Style {
                                color: Some(text::WHITE),
                                underlined: Some(true),
                                ..Style::default()
                            }))
                            .append(" <")
                            .with_color(text::YELLOW);
                    }
                    let reset_x = scrollbar_x - 50.0 - 10.0;
                    let change_x = reset_x - 5.0 - 75.0;
                    let name_static = if keypad {
                        crate::keypad::ACTIONS
                            .iter()
                            .find(|a| a.0 == name)
                            .map_or("", |a| a.0)
                    } else {
                        MAPPINGS.iter().find(|m| m.0 == name).map_or("", |m| m.0)
                    };
                    out.push(button(change_x, y, 75.0, message, Act::Key(name_static)));
                    if !conflicts.is_empty() {
                        out.push(Widget {
                            x: change_x - 6.0,
                            y: y + 1.0,
                            w: 3.0,
                            h: 18.0,
                            kind: WKind::Text {
                                text: Text::empty(),
                                color: rgba(255, 255, 0, 255),
                                centered: false,
                            },
                            list: false,
                            row: 0,
                        });
                    }
                    let reset = button(
                        reset_x,
                        y,
                        50.0,
                        tr("controls.reset"),
                        Act::ResetKey(name_static),
                    );
                    out.push(
                        if (keypad && !s.keypad.bindings.contains_key(name))
                            || (!keypad && s.keys.is_default(name))
                        {
                            inactive(reset)
                        } else {
                            reset
                        },
                    );
                    y += 20.0;
                    rows.end(&mut out, y);
                }
                content = y + self.scroll - top + 2.0;
                out[list_start..].iter_mut().for_each(|w| w.list = true);
                out.push(button(
                    cx - 154.0,
                    h - 27.0,
                    150.0,
                    tr("controls.resetAll"),
                    Act::ResetKeys,
                ));
                out.push(button(cx + 4.0, h - 27.0, 150.0, tr("gui.done"), Act::Done));
            }
            Page::PadBinds => {
                out.push(Widget {
                    x: 0.0,
                    y: 12.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr(Self::title(page)),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                    row: 0,
                });
                let row_left = cx - 170.0;
                let scrollbar_x = row_left + 340.0 + 6.0 + 2.0;
                let list_start = out.len();
                let mut y = top + 2.0 - self.scroll;
                let pad = &s.controller;
                for (action, _) in gamepad::ACTIONS {
                    rows.begin(&out, y);
                    out.push(Widget {
                        x: row_left + 2.0,
                        y: y + 6.0,
                        w: 200.0,
                        h: 9.0,
                        kind: WKind::Text {
                            text: tr(gamepad::action_caption(action)),
                            color: u32::MAX,
                            centered: false,
                        },
                        list: false,
                        row: 0,
                    });
                    let mut message = match pad.binding(action) {
                        Some(b) => {
                            let [r, g, bl] = b.color(self.pad_style);
                            Text::literal(b.label(self.pad_style))
                                .with_color(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(bl))
                        }
                        None => tr("key.keyboard.unknown"),
                    };
                    if pad.conflicts(action) {
                        message = Text::literal("[ ")
                            .append(message)
                            .append(" ]")
                            .with_color(text::YELLOW);
                    }
                    if self.selected_pad_action == Some(*action) {
                        message = Text::literal("> ")
                            .append(message.with_style(&Style {
                                underlined: Some(true),
                                ..Style::default()
                            }))
                            .append(" <")
                            .with_color(text::YELLOW);
                    }
                    let reset_x = scrollbar_x - 50.0 - 10.0;
                    let change_x = reset_x - 5.0 - 75.0;
                    out.push(button(change_x, y, 75.0, message, Act::PadKey(action)));
                    let reset = button(
                        reset_x,
                        y,
                        50.0,
                        tr("controls.reset"),
                        Act::ResetPadKey(action),
                    );
                    out.push(if pad.is_default(action) {
                        inactive(reset)
                    } else {
                        reset
                    });
                    y += 20.0;
                    rows.end(&mut out, y);
                }
                content = y + self.scroll - top + 2.0;
                out[list_start..].iter_mut().for_each(|w| w.list = true);
                out.push(button(
                    cx - 154.0,
                    h - 27.0,
                    150.0,
                    tr("controls.resetAll"),
                    Act::ResetPadKeys,
                ));
                out.push(button(cx + 4.0, h - 27.0, 150.0, tr("gui.done"), Act::Done));
            }
            Page::Language => {
                top = 36.0;
                bottom = h - 53.0;
                out.push(Widget {
                    x: 0.0,
                    y: 4.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr(Self::title(page)),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                    row: 0,
                });
                self.language_search.x = cx - 100.0;
                self.language_search.y = 17.0;
                let query = self.language_search.value.to_lowercase();
                let current = self
                    .language_choice
                    .clone()
                    .unwrap_or_else(|| s.language.clone());
                if std::mem::take(&mut self.center_language)
                    && let Some(i) = self.languages.iter().position(|l| l.code == current)
                {
                    // AbstractSelectionList.centerScrollOn.
                    self.scroll = (i as f32 * 18.0 + 9.0 - (bottom - top) / 2.0).max(0.0);
                }
                let list_start = out.len();
                let mut y = top + 2.0 - self.scroll;
                for l in &self.languages {
                    if !query.is_empty()
                        && !l.label().to_lowercase().contains(&query)
                        && !l.code.contains(&query)
                    {
                        continue;
                    }
                    rows.begin(&out, y);
                    out.push(Widget {
                        x: cx - 110.0,
                        y,
                        w: 220.0,
                        h: 18.0,
                        kind: WKind::LanguageRow {
                            label: Text::literal(l.label()),
                            selected: l.code == current,
                            code: l.code.clone(),
                        },
                        list: false,
                        row: 0,
                    });
                    y += 18.0;
                    rows.end(&mut out, y);
                }
                content = y + self.scroll - top + 2.0;
                out[list_start..].iter_mut().for_each(|w| w.list = true);
                out.push(Widget {
                    x: 0.0,
                    y: h - 45.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr("options.languageAccuracyWarning"),
                        color: rgba(0xBA, 0xBA, 0xBA, 255),
                        centered: true,
                    },
                    list: false,
                    row: 0,
                });
                out.push(button(
                    cx - 154.0,
                    h - 28.0,
                    150.0,
                    tr("options.font"),
                    Act::Push(Page::Font),
                ));
                out.push(button(cx + 4.0, h - 28.0, 150.0, tr("gui.done"), Act::Done));
            }
            // Drawn by `pack_screen`.
            Page::Packs => {}
            _ => {
                if matches!(page, Page::Video | Page::Controls) {
                    top = 38.0;
                }
                out.push(Widget {
                    x: 0.0,
                    y: if matches!(page, Page::Video | Page::Controls) {
                        4.0
                    } else {
                        12.0
                    },
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: Self::pack_page_title(s, page)
                            .unwrap_or_else(|| tr(Self::title(page))),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                    row: 0,
                });
                let list_start = out.len();
                let mut y = top + 2.0 - self.scroll;
                for row in self.list_rows(s) {
                    rows.begin(&out, y);
                    match row {
                        Row::Header(key) => {
                            let padding = if y + self.scroll <= top + 2.0 {
                                0.0
                            } else {
                                18.0
                            };
                            let label = tr(key).with_style(&Style {
                                bold: Some(true),
                                underlined: Some(true),
                                ..Style::default()
                            });
                            out.push(Widget {
                                x: 0.0,
                                y: y + 2.0 + padding + 4.0,
                                w,
                                h: 9.0,
                                kind: WKind::Text {
                                    text: label,
                                    color: u32::MAX,
                                    centered: true,
                                },
                                list: false,
                                row: 0,
                            });
                            y += padding + 18.0;
                        }
                        Row::Note(text) => {
                            out.push(Widget {
                                x: 0.0,
                                y: y + 4.0,
                                w,
                                h: 9.0,
                                kind: WKind::Text {
                                    text: Text::literal(text),
                                    color: 0xFFA0A0A0,
                                    centered: true,
                                },
                                list: false,
                                row: 0,
                            });
                            y += 16.0;
                        }
                        Row::Big(opt) => {
                            out.push(option_widget(s, opt, cx - 155.0, y + 2.0, 310.0));
                            y += 25.0;
                        }
                        Row::Pair(a, b) => {
                            out.push(option_widget(s, a, cx - 155.0, y + 2.0, 150.0));
                            if let Some(b) = b {
                                out.push(option_widget(s, b, cx + 5.0, y + 2.0, 150.0));
                            }
                            y += 25.0;
                        }
                        Row::Buttons(mut a, b) => {
                            a.x = cx - 155.0;
                            a.y = y + 2.0;
                            out.push(a);
                            if let Some(mut b) = b {
                                b.x = cx + 5.0;
                                b.y = y + 2.0;
                                out.push(b);
                            }
                            y += 25.0;
                        }
                    }
                    rows.end(&mut out, y);
                }
                content = y + self.scroll - top + 2.0;
                out[list_start..].iter_mut().for_each(|w| w.list = true);
                let folder = match page {
                    Page::Mods => Some(("horizon.mods.open_folder", Act::OpenModFolder)),
                    Page::ShaderPacks => Some(("pack.openFolder", Act::OpenShaderPackFolder)),
                    Page::ShaderOptions => Some(("controls.reset", Act::ShaderReset)),
                    Page::NativePackOptions(i, _) => {
                        Some(("controls.reset", Act::NativePackReset(i)))
                    }
                    _ => None,
                };
                if let Some((label, act)) = folder {
                    out.push(button(cx - 154.0, h - 27.0, 150.0, tr(label), act));
                    out.push(button(cx + 4.0, h - 27.0, 150.0, tr("gui.done"), Act::Done));
                } else {
                    out.push(done(h - 27.0));
                }
            }
        }
        // Layout may change the offset (language centering), or the list may
        // shrink after a resize/search. Correct the rows in this same frame.
        let previous_scroll = self.scroll;
        self.clamp_scroll(top, bottom, content);
        for widget in &mut out {
            if widget.list {
                widget.y += previous_scroll - self.scroll;
            }
        }
        self.row_bands = rows
            .bands
            .into_iter()
            .map(|band| band.map(|y| y + previous_scroll - self.scroll))
            .collect();
        (out, top, bottom, content)
    }
    fn clamp_scroll(&mut self, top: f32, bottom: f32, content: f32) {
        let max = (content - (bottom - top)).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
    }
    /// The page's list as the narrator reads it: Language's
    /// `ObjectSelectionList` ("Selected: <language>"), or the
    /// `ContainerObjectSelectionList` the rows' widgets belong to, with the row
    /// under the mouse (`getEntryAtPosition`: within the row's width).
    fn main_widget_detail(
        &self,
        s: &Settings,
        widgets: &[Widget],
        wd: &Widget,
    ) -> Option<(Text, Text)> {
        let option_section = |opt: Opt| {
            widgets
                .iter()
                .find_map(|candidate| match &candidate.kind {
                    WKind::MainLabel {
                        option, section, ..
                    } if *option == opt => Some(*section),
                    _ => None,
                })
                .unwrap_or(self.main_section)
        };
        let option_detail = |opt: Opt, section: MainSection| {
            let key = opt.tooltip_key(s);
            let context = if lang::has(&key) {
                tr(&key).plain()
            } else {
                section.description().to_owned()
            };
            let description = Text::literal(format!(
                "{context}\nCurrent value: {}",
                option_value(opt, s)
            ));
            (tr(opt.caption()), description)
        };
        match &wd.kind {
            WKind::MainLabel {
                option, section, ..
            } => Some(option_detail(*option, *section)),
            WKind::Slider { opt, .. } => Some(option_detail(*opt, option_section(*opt))),
            WKind::Button { act, .. } => match act {
                Act::SelectMainSection(section) => Some((
                    Text::literal(section.label()),
                    Text::literal(section.description()),
                )),
                Act::Cycle(opt) => Some(option_detail(*opt, option_section(*opt))),
                Act::Push(page) => {
                    let title = tr(Self::title(*page));
                    let description = horizon_page_tooltip(*page)
                        .map(tr)
                        .unwrap_or_else(|| Text::literal(match page {
                            Page::Video => "Open the full display and graphics settings list.",
                            Page::Sound => "Adjust the master volume, sound groups and subtitles.",
                            Page::Skin => "Choose which parts of your skin are visible.",
                            Page::Cosmetics => "Choose local-only appearance accents and loadouts.",
                            Page::Online => "Choose how your game appears in multiplayer.",
                            Page::Controls | Page::KeyBinds | Page::Mouse => {
                                "Configure movement, mouse behavior and key bindings."
                            }
                            Page::Chat => "Adjust chat visibility, layout and message behavior.",
                            Page::Accessibility => "Make menus and visual effects more comfortable.",
                            Page::Language | Page::Font => {
                                "Choose the language and text presentation used by the game."
                            }
                            Page::Packs => "Choose the resource packs used by this game.",
                            Page::ShaderPacks => "Choose a shader pack to render the world.",
                            Page::Graphics => "Adjust Horizon's simple graphics settings.",
                            Page::GraphicsAdvanced => {
                                "Detailed graphics controls for performance and image quality."
                            }
                            Page::GraphicsHdr => "Configure HDR output and calibration.",
                            Page::Credits => "Credits and attribution for the people behind the game.",
                            _ => "Open this settings page.",
                        }));
                    Some((title, description))
                }
                Act::ShaderOptions => Some((
                    tr("horizon.pages.shader_options"),
                    Text::literal("Configure the options exposed by the selected shader pack."),
                )),
                Act::ResetMainSection => Some((
                    Text::literal("Reset to Defaults"),
                    Text::literal(
                        "Reset only the direct options in this tab. Other pages and companion settings stay unchanged.",
                    ),
                )),
                Act::Done => Some((
                    tr("gui.done"),
                    Text::literal(
                        "Return to the previous screen. Changes are saved through the normal options flow.",
                    ),
                )),
                _ => None,
            },
            _ => None,
        }
    }

    fn draw_main_chrome(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        _s: &Settings,
        widgets: &[Widget],
        top: f32,
        bottom: f32,
        _content: f32,
    ) {
        let geometry = main_geometry(batch.width, batch.height);
        let g = geometry;
        batch.fill(atlas, g.panel_x, g.panel_y, g.panel_w, g.panel_h, MAIN_PANEL);
        batch.fill(atlas, g.panel_x, g.panel_y, g.panel_w, 1.0, MAIN_EDGE);
        batch.fill(atlas, g.panel_x, g.panel_y + g.panel_h - 1.0, g.panel_w, 1.0, MAIN_EDGE);
        batch.fill(atlas, g.panel_x, g.panel_y, 1.0, g.panel_h, MAIN_EDGE);
        batch.fill(atlas, g.panel_x + g.panel_w - 1.0, g.panel_y, 1.0, g.panel_h, MAIN_EDGE);
        batch.fill(atlas, g.panel_x + 1.0, g.panel_y + 1.0, g.panel_w - 2.0, 2.0, MAIN_ACCENT_DIM);

        let mark_x = g.panel_x + 12.0;
        let mark_y = g.panel_y + 10.0;
        batch.fill(atlas, mark_x, mark_y, 28.0, 28.0, MAIN_ACCENT);
        ui::centered_text(
            batch,
            atlas,
            &Text::literal("V+"),
            mark_x + 1.0,
            mark_y + 10.0,
            26.0,
            volt_rgba(18, 26, 13, 255),
        );
        batch.text_styled(
            atlas,
            &tr("horizon.pages.settings"),
            mark_x + 37.0,
            g.panel_y + 12.0,
            MAIN_TEXT,
            true,
        );
        batch.text_styled(
            atlas,
            &Text::literal(format!("VOLT CLIENT  •  {}", self.main_section.label().to_uppercase())),
            mark_x + 37.0,
            g.panel_y + 24.0,
            MAIN_MUTED,
            true,
        );
        batch.fill(
            atlas,
            g.panel_x + 12.0,
            g.panel_y + 38.0,
            g.panel_w - 24.0,
            1.0,
            MAIN_EDGE,
        );

        batch.fill(atlas, g.tabs_x, g.tabs_y, g.tabs_w, g.tabs_h, MAIN_SURFACE_ALT);
        batch.fill(atlas, g.tabs_x, g.tabs_y, g.tabs_w, 1.0, MAIN_EDGE);
        batch.fill(atlas, g.tabs_x, g.tabs_y + g.tabs_h - 1.0, g.tabs_w, 1.0, MAIN_EDGE);
        batch.fill(atlas, g.list_x, top - 3.0, g.list_w, bottom - top + 6.0, MAIN_SURFACE);
        batch.fill(atlas, g.list_x, top - 3.0, g.list_w, 1.0, MAIN_EDGE);
        batch.fill(atlas, g.list_x, bottom + 2.0, g.list_w, 1.0, MAIN_EDGE);
        batch.fill(atlas, g.list_x, top - 3.0, 2.0, bottom - top + 6.0, MAIN_ACCENT_DIM);
        if g.has_details {
            batch.fill(
                atlas,
                g.details_x,
                top - 3.0,
                g.details_w,
                bottom - top + 6.0,
                MAIN_SURFACE,
            );
            batch.fill(atlas, g.details_x, top - 3.0, g.details_w, 1.0, MAIN_EDGE);
            batch.fill(atlas, g.details_x, bottom + 2.0, g.details_w, 1.0, MAIN_EDGE);
            batch.fill(atlas, g.details_x, top - 3.0, 2.0, bottom - top + 6.0, MAIN_ACCENT_DIM);
        }
        let mut rows = Vec::new();
        for widget in widgets.iter().filter(|widget| widget.list) {
            if rows.contains(&widget.row) {
                continue;
            }
            rows.push(widget.row);
            let y = widget.y + widget.h + 4.0;
            if y >= top && y < bottom {
                batch.fill(
                    atlas,
                    g.list_x + 10.0,
                    y,
                    (g.list_w - 20.0).max(1.0),
                    1.0,
                    volt_rgba(255, 255, 255, 24),
                );
            }
        }
        batch.fill(
            atlas,
            g.panel_x + 12.0,
            g.footer_y - 6.0,
            g.panel_w - 24.0,
            1.0,
            MAIN_EDGE,
        );
        let hint = Text::literal("Changes apply immediately  •  Tab to navigate");
        let hint_width = (g.panel_w - 292.0).max(1.0).min(360.0);
        let hint_plain = hint.plain();
        let hint = crate::settings_shell::fit(atlas, &hint_plain, hint_width);
        batch.text_styled(
            atlas,
            &Text::literal(hint.to_owned()),
            g.panel_x + 14.0,
            g.footer_y + 6.0,
            MAIN_MUTED,
            true,
        );
    }

    fn draw_main_details(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        s: &Settings,
        detail: Option<&(Text, Text)>,
        geometry: MainGeometry,
    ) {
        let g = geometry;
        if !g.has_details || g.details_w <= 32.0 {
            return;
        }
        let x = g.details_x + 13.0;
        let width = (g.details_w - 26.0).max(1.0);
        let top = g.list_y + 10.0;
        let (title, description) = detail.cloned().unwrap_or_else(|| {
            (
                Text::literal(self.main_section.label()),
                Text::literal(self.main_section.description()),
            )
        });
        batch.text_styled(
            atlas,
            &Text::literal("SETTINGS"),
            x,
            top,
            MAIN_ACCENT,
            true,
        );
        let title_lines = atlas.font.split(&title, width);
        let mut y = top + 17.0;
        for line in title_lines.iter().take(2) {
            batch.text_styled(atlas, line, x, y, MAIN_TEXT, true);
            y += 12.0;
        }
        let description_lines = atlas.font.split(&description, width);
        y += 5.0;
        for line in description_lines.iter().take(5) {
            batch.text_styled(atlas, line, x, y, MAIN_MUTED, true);
            y += 10.0;
        }
        let card_h = 58.0;
        let card_y = g.list_bottom - card_h - 4.0;
        let card_w = (g.details_w - 20.0).max(1.0);
        batch.fill(atlas, g.details_x + 10.0, card_y, card_w, card_h, MAIN_SURFACE_ALT);
        batch.fill(atlas, g.details_x + 10.0, card_y, card_w, 1.0, MAIN_EDGE);
        batch.text_styled(
            atlas,
            &Text::literal("CURRENT VIEW"),
            g.details_x + 18.0,
            card_y + 7.0,
            MAIN_MUTED,
            true,
        );
        let values = [
            ("RENDER", option_value(Opt::RenderDistance, s)),
            ("SIMULATION", option_value(Opt::SimulationDistance, s)),
            ("DETAIL", option_value(Opt::Preset, s)),
        ];
        let col_w = (card_w - 12.0) / 3.0;
        for (index, (label, value)) in values.iter().enumerate() {
            let col_x = g.details_x + 14.0 + index as f32 * col_w;
            ui::centered_text(
                batch,
                atlas,
                &Text::literal(*label),
                col_x,
                card_y + 22.0,
                col_w,
                MAIN_MUTED,
            );
            ui::centered_text(
                batch,
                atlas,
                &Text::literal(value.clone()),
                col_x,
                card_y + 37.0,
                col_w,
                MAIN_TEXT,
            );
            if index < 2 {
                batch.fill(
                    atlas,
                    col_x + col_w - 2.0,
                    card_y + 20.0,
                    1.0,
                    30.0,
                    MAIN_EDGE,
                );
            }
        }
    }

    fn narrate_list(
        &self,
        widgets: &[Widget],
        key: u64,
        (top, bottom): (f32, f32),
        w: f32,
        cursor: (f32, f32),
    ) {
        use crate::widgets::{ListKind, Narratable, Row as Narrated};
        let (left, width) = if self.page() == Page::Main {
            let geometry = main_geometry(w, self.size.1);
            (geometry.list_x, geometry.list_w)
        } else {
            (0.0, w)
        };
        let rect = [left, top, width, bottom - top];
        let in_list = cursor.0 >= left && cursor.0 < left + width && cursor.1 >= top && cursor.1 < bottom;
        if self.page() == Page::Language {
            crate::widgets::narratable(|| {
                let rows: Vec<(&Widget, &Text, bool)> = widgets
                    .iter()
                    .filter_map(|wd| match &wd.kind {
                        WKind::LanguageRow {
                            label, selected, ..
                        } => Some((wd, label, *selected)),
                        _ => None,
                    })
                    .collect();
                let narrated = |(wd, label, _): &(&Widget, &Text, bool)| {
                    Narrated::new(
                        wd.row,
                        Text::translate("narrator.select", &[(*label).clone()]).plain(),
                    )
                };
                let hovered = rows
                    .iter()
                    .find(|(wd, ..)| in_list && ui::hovered(cursor, wd.x, wd.y, wd.w, wd.h));
                let selected = rows.iter().find(|(_, _, selected)| *selected);
                Narratable::list(
                    ListKind::Object,
                    rows.len(),
                    hovered.map(narrated),
                    selected.map(narrated),
                    rect,
                )
                .key(key)
            });
            return;
        }
        // OptionsList rows are 310 wide, KeyBindsList's 340.
        let half = if matches!(self.page(), Page::KeyBinds | Page::PadBinds) {
            170.0
        } else {
            155.0
        };
        let in_row_area = if self.page() == Page::Main {
            in_list
        } else {
            in_list && (cursor.0 - (w / 2.0).floor()).abs() < half
        };
        let hovered_row = in_row_area
            .then(|| {
                self.row_bands
                    .iter()
                    .position(|[a, b]| cursor.1 >= *a && cursor.1 < *b)
            })
            .flatten();
        crate::widgets::narratable(|| {
            Narratable::container_list(self.row_bands.len(), hovered_row, rect).key(key)
        });
    }
    pub fn draw(
        &mut self,
        s: &Settings,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
    ) {
        let (w, h) = (batch.width, batch.height);
        if let Some(error) = &self.resource_error {
            ui::menu_background(batch, atlas, 0.0, 0.0, w, h, self.in_world);
            let title = tr("resourcePack.load_fail");
            // An alert: its title and its message.
            crate::widgets::begin_screen(|| {
                crate::widgets::ScreenInfo::new(
                    "options/resource_error",
                    crate::widgets::join_for_narration(&[&title.plain(), error]),
                )
            });
            batch.text_styled(
                atlas,
                &title,
                ((w - atlas.font.width_text(&title)) / 2.0).floor(),
                30.0,
                u32::MAX,
                true,
            );
            let lines = atlas.font.split(&Text::literal(error), (w - 50.0).max(1.0));
            let limit = ((h - 110.0) / 9.0).max(1.0) as usize;
            for (i, line) in lines.iter().take(limit).enumerate() {
                batch.text_styled(
                    atlas,
                    line,
                    ((w - atlas.font.width_text(line)) / 2.0).floor(),
                    60.0 + i as f32 * 9.0,
                    u32::MAX,
                    true,
                );
            }
            ui::button(
                batch,
                atlas,
                w / 2.0 - 100.0,
                h - 28.0,
                200.0,
                20.0,
                &tr("gui.done"),
                true,
                ui::hovered(cursor, w / 2.0 - 100.0, h - 28.0, 200.0, 20.0),
            );
            return;
        }
        // The page is its own screen (OptionsScreen, VideoSettingsScreen...).
        let page = self.page();
        let screen_title = if page == Page::Main {
            tr("horizon.pages.settings").plain()
        } else {
            tr(Self::title(page)).plain()
        };
        crate::widgets::begin_screen(|| {
            crate::widgets::ScreenInfo::new(format!("options/{page:?}"), screen_title)
        });
        if self.page() == Page::HdrCalibration
            && let Some(c) = &self.calibration
        {
            c.draw(batch, atlas, cursor);
            return;
        }
        if let Some(level) = Self::graphics_level(self.page()) {
            self.graphics.binding = self.selected_key;
            self.graphics
                .draw(level, s, batch, atlas, cursor, self.in_world);
            if cfg!(target_os = "android") && self.selected_key.is_some() {
                self.draw_touch_key_picker(batch, atlas);
            }
            return;
        }
        if self.page() == Page::Video {
            self.size = (w, h);
            self.volt_video.draw_shell(
                s,
                batch,
                atlas,
                cursor,
                self.in_world,
                &mut self.settings_search,
                self.selected_key,
            );
            if cfg!(target_os = "android") && self.selected_key.is_some() {
                self.draw_touch_key_picker(batch, atlas);
            }
            return;
        }
        if self.page() == Page::Mods {
            self.size = (w, h);
            self.volt_mods.draw(
                s,
                batch,
                atlas,
                cursor,
                self.in_world,
                &mut self.settings_search,
            );
            return;
        }
        if self.page() == Page::Horizon {
            self.size = (w, h);
            self.volt_horizon.draw_shell(
                s,
                batch,
                atlas,
                cursor,
                self.in_world,
                &mut self.settings_search,
                self.selected_key,
            );
            if cfg!(target_os = "android") && self.selected_key.is_some() {
                self.draw_touch_key_picker(batch, atlas);
            }
            return;
        }
        if self.page() == Page::SplitProfiles {
            self.split_profiles
                .draw(batch, atlas, cursor, self.in_world, self.pad_style);
            return;
        }
        if self.page() == Page::Packs {
            self.watch_data_packs(atlas, (w, h));
            // Pack screens are full-screen overlays. Keep the world/title panorama from showing
            // through the browser and its lists.
            batch.fill(atlas, 0.0, 0.0, w, h, crate::hud::rgba(0, 0, 0, 255));
            let blink = self.pack_focus.elapsed().as_millis() as u64;
            let m = crate::screen_draw::Measure(&atlas.font);
            let mouse = (cursor.0.floor() as i32, cursor.1.floor() as i32);
            let packs = self.packs(atlas, (w, h));
            let mut draws = packs.draw(&m, mouse, blink);
            packs.bind_icons(&mut draws, atlas, &mut batch.patches);
            crate::screen_draw::paint(batch, atlas, &draws);
            return;
        }
        let (widgets, top, bottom, content) = self.layout(s, w, h);
        self.size = (w, h);
        let in_world = self.in_world;
        let black_overlay = matches!(page, Page::ShaderPacks);
        if black_overlay {
            // The in-game shader-pack page should be an opaque overlay, not a tinted window onto
            // the scene behind it.
            batch.fill(atlas, 0.0, 0.0, w, h, crate::hud::rgba(0, 0, 0, 255));
        } else {
            ui::menu_background(batch, atlas, 0.0, 0.0, w, h, in_world);
        }
        let list = bottom > top;
        if page == Page::Main {
            self.draw_main_chrome(batch, atlas, s, &widgets, top, bottom, content);
        } else if list && !black_overlay {
            ui::list_background(batch, atlas, top, bottom, in_world);
        }
        let visible = |wd: &Widget| !wd.list || (wd.y < bottom && wd.y + wd.h > top);
        // The list's narration: the language list is an ObjectSelectionList,
        // the others ContainerObjectSelectionLists whose rows' widgets are
        // recorded as they are drawn.
        let list_key = crate::widgets::key_of(&format!("options/{page:?}/list"));
        let framebuffer = [(w * batch.scale) as i32, (h * batch.scale) as i32];
        if list {
            self.narrate_list(&widgets, list_key, (top, bottom), w, cursor);
        }
        let mut tooltip = None;
        let mut main_detail = (page == Page::Main).then(|| {
            (
                Text::literal(self.main_section.label()),
                Text::literal(self.main_section.description()),
            )
        });
        for (wd_idx, wd) in widgets.iter().enumerate() {
            if !visible(wd) {
                continue;
            }
            let is_focused = self
                .focus
                .as_ref()
                .is_some_and(|fid| matches_focus(fid, wd_idx, wd));
            let start = batch.vertices.len();
            let hover = (ui::hovered(cursor, wd.x, wd.y, wd.w, wd.h)
                && (!wd.list || cursor.1 >= top && cursor.1 < bottom))
                || is_focused;
            if page == Page::Main && hover {
                if let Some(detail) = self.main_widget_detail(s, &widgets, wd) {
                    main_detail = Some(detail);
                }
            }
            // A pack's option: its label within the widget (the name shortened), and on hover
            // the whole label when it was, then what the pack says of it.
            let shader = s.shader_options.as_ref();
            let option = match &wd.kind {
                WKind::Button {
                    act: Act::ShaderOption(name),
                    ..
                }
                | WKind::ShaderSlider { name, .. } => Some(name),
                _ => None,
            };
            let fitted = shader.zip(option).map(|(o, name)| {
                o.option_label_within(name, wd.w - 8.0, |t| atlas.font.width_text(t))
            });
            if hover && let Some(o) = shader {
                let comment = match (&wd.kind, option) {
                    (_, Some(name)) => o.comment(&format!("option.{name}")),
                    (
                        WKind::Button {
                            act: Act::ShaderScreen(screen),
                            ..
                        },
                        _,
                    ) => o.comment(&format!("screen.{screen}")),
                    (
                        WKind::Button {
                            act: Act::ShaderProfile,
                            ..
                        },
                        _,
                    ) => o.comment("profile"),
                    _ => None,
                };
                let whole = option
                    .filter(|_| fitted.as_ref().is_some_and(|f| f.1))
                    .map(|name| o.option_label(name));
                let lines: Vec<Text> = whole
                    .into_iter()
                    .chain(comment)
                    .flat_map(|t| atlas.font.split(&t, 200.0))
                    .collect();
                if !lines.is_empty() {
                    tooltip = Some(lines);
                }
            }
            if page != Page::Main && hover && let Some(tip) = tooltip_text(s, wd) {
                tooltip = Some(match &wd.kind {
                    // The duplicate keybinds tooltip keeps its own lines.
                    WKind::Button {
                        act: Act::Key(_), ..
                    } => tip
                        .plain()
                        .split('\n')
                        .map(|l| Text::literal(l.to_owned()))
                        .collect::<Vec<_>>(),
                    _ => atlas.font.split(&tip, 170.0),
                });
            }
            let restyled_plate = matches!(
                page,
                Page::Main
                    | Page::NativeMod(_)
                    | Page::Graphics
                    | Page::GraphicsAdvanced
                    | Page::GraphicsHdr
                    | Page::HdrCalibration
                    | Page::ShaderPacks
                    | Page::ShaderOptions
                    | Page::NativePackOptions(..)
                    | Page::Controller
                    | Page::PadBinds
                    | Page::Extras
                    | Page::Agent
                    | Page::Touch
                    | Page::KeyBinds
            );
            match &wd.kind {
                WKind::Button { label, active, act } => {
                    let label = fitted.as_ref().map_or(label, |f| &f.0);
                    let main_value = match act {
                        Act::Cycle(opt) if page == Page::Main => {
                            Some(Text::literal(option_value(*opt, s)))
                        }
                        _ => None,
                    };
                    let visible_label = main_value.as_ref().unwrap_or(label);
                    if page == Page::Main
                        && let Act::SelectMainSection(section) = act
                    {
                        let selected = *section == self.main_section;
                        let fill = if selected {
                            volt_rgba(40, 56, 27, 248)
                        } else if hover {
                            volt_rgba(44, 51, 43, 245)
                        } else {
                            MAIN_SURFACE_ALT
                        };
                        batch.fill(atlas, wd.x, wd.y, wd.w, wd.h, fill);
                        batch.fill(
                            atlas,
                            wd.x,
                            wd.y,
                            wd.w,
                            1.0,
                            if selected || hover { MAIN_ACCENT } else { MAIN_EDGE },
                        );
                        if selected {
                            batch.fill(
                                atlas,
                                wd.x + 3.0,
                                wd.y + wd.h - 2.0,
                                wd.w - 6.0,
                                2.0,
                                MAIN_ACCENT,
                            );
                        }
                        ui::centered_text(
                            batch,
                            atlas,
                            label,
                            wd.x + 2.0,
                            wd.y + 6.0,
                            wd.w - 4.0,
                            if selected { MAIN_ACCENT } else { MAIN_TEXT },
                        );
                    } else if page == Page::Main && *act == Act::Done {
                        let fill = if hover { volt_rgba(183, 248, 99, 255) } else { MAIN_ACCENT };
                        batch.fill(atlas, wd.x, wd.y, wd.w, wd.h, fill);
                        batch.fill(atlas, wd.x, wd.y, wd.w, 1.0, volt_rgba(220, 255, 177, 255));
                        ui::centered_text(
                            batch,
                            atlas,
                            label,
                            wd.x + 2.0,
                            wd.y + 6.0,
                            wd.w - 4.0,
                            volt_rgba(20, 28, 15, 255),
                        );
                    } else if restyled_plate && *act == Act::Done {
                        let plate = if !*active {
                            GLASS_PLATE_OFF
                        } else if hover {
                            GLASS_ACCENT_HI
                        } else {
                            GLASS_ACCENT
                        };
                        batch.fill(atlas, wd.x, wd.y, wd.w, wd.h, plate);
                        batch.fill(atlas, wd.x, wd.y, wd.w, 1.0, GLASS_ACCENT_EDGE);
                        ui::centered_text(
                            batch,
                            atlas,
                            label,
                            wd.x + 2.0,
                            wd.y + 6.0,
                            wd.w - 4.0,
                            GLASS_TEXT,
                        );
                    } else {
                        ui::button(batch, atlas, wd.x, wd.y, wd.w, wd.h, label, *active, hover);
                        if restyled_plate {
                            glass_button(
                                batch,
                                atlas,
                                wd.x,
                                wd.y,
                                wd.w,
                                wd.h,
                                visible_label,
                                *active,
                                hover,
                            );
                        }
                    }
                    crate::widgets::last_narratable(|n| {
                        narrate_widget(n, s, wd, hover, list_key, framebuffer);
                    });
                }
                WKind::Slider { label, value, opt } => {
                    let dragging = self.dragging == Some(*opt);
                    let shown = self.slider_shown(*opt, *value);
                    ui::slider_ext(
                        batch,
                        atlas,
                        wd.x,
                        wd.y,
                        wd.w,
                        label,
                        shown,
                        hover || dragging,
                        is_focused,
                        self.can_change_value && is_focused,
                        true,
                        dragging,
                    );
                    if restyled_plate {
                        let display_label = if page == Page::Main {
                            Text::literal(option_value(*opt, s))
                        } else {
                            label.clone()
                        };
                        glass_slider(
                            batch,
                            atlas,
                            wd.x,
                            wd.y,
                            wd.w,
                            wd.h,
                            &display_label,
                            shown,
                            hover || dragging,
                            true,
                        );
                    }
                    crate::widgets::last_narratable(|n| {
                        narrate_widget(n, s, wd, hover, list_key, framebuffer);
                    });
                }
                WKind::ShaderSlider { label, value, name } => {
                    let label = fitted.as_ref().map_or(label, |f| &f.0);
                    let held = self.shader_dragging.as_ref().filter(|(n, _)| n == name);
                    let dragging = held.is_some();
                    let shown = held.map_or(*value, |h| h.1);
                    ui::slider(
                        batch,
                        atlas,
                        wd.x,
                        wd.y,
                        wd.w,
                        label,
                        shown,
                        hover || dragging,
                        true,
                        dragging,
                    );
                    if restyled_plate {
                        glass_slider(
                            batch,
                            atlas,
                            wd.x,
                            wd.y,
                            wd.w,
                            wd.h,
                            label,
                            shown,
                            hover || dragging,
                            true,
                        );
                    }
                }
                WKind::Text {
                    text,
                    color,
                    centered,
                } => {
                    if text.is_empty() {
                        batch.fill(atlas, wd.x, wd.y, wd.w, wd.h, *color);
                    } else if *centered {
                        let tw = atlas.font.width_text(text);
                        // A list's header row (OptionsList.HeaderEntry,
                        // KeyBindsList.CategoryEntry): a FocusableTextWidget
                        // narrating its text, 4 pixels of padding round it.
                        if wd.list && *color == u32::MAX {
                            crate::widgets::narratable(|| {
                                let x = wd.x + ((wd.w - tw) / 2.0).floor();
                                crate::widgets::Narratable::text(
                                    text.plain(),
                                    [x - 4.0, wd.y - 4.0, tw + 8.0, 17.0],
                                )
                                .key(crate::widgets::key_of(&(list_key, wd.row)))
                                .child_of(list_key, wd.row)
                            });
                        }
                        batch.text_styled(
                            atlas,
                            text,
                            wd.x + ((wd.w - tw) / 2.0).floor(),
                            wd.y,
                            *color,
                            true,
                        );
                    } else {
                        batch.text_styled(atlas, text, wd.x, wd.y, *color, true);
                    }
                }
                WKind::MainLabel { text, .. } => {
                    let plain = text.plain();
                    let fitted = crate::settings_shell::fit(atlas, &plain, (wd.w - 4.0).max(1.0));
                    let label = Text::literal(fitted.to_owned());
                    if is_focused {
                        batch.fill(
                            atlas,
                            wd.x - 2.0,
                            wd.y + 1.0,
                            wd.w + 4.0,
                            wd.h - 2.0,
                            volt_rgba(49, 61, 38, 230),
                        );
                        batch.fill(atlas, wd.x - 2.0, wd.y + 1.0, 2.0, wd.h - 2.0, MAIN_ACCENT);
                    }
                    batch.text_styled(
                        atlas,
                        &label,
                        wd.x,
                        wd.y + 6.0,
                        if hover { MAIN_TEXT } else { MAIN_MUTED },
                        true,
                    );
                }
                WKind::LanguageRow {
                    label, selected, ..
                } => {
                    let rect = [wd.x, wd.y, wd.w, wd.h];
                    crate::widgets::record_as(
                        &label.plain(),
                        rect,
                        true,
                        crate::widgets::Kind::Row,
                    );
                    crate::widgets::target_as(rect, crate::widgets::Kind::Row);
                    if *selected || is_focused {
                        batch.fill(atlas, wd.x, wd.y, wd.w, wd.h, u32::MAX);
                        batch.fill(
                            atlas,
                            wd.x + 1.0,
                            wd.y + 1.0,
                            wd.w - 2.0,
                            wd.h - 2.0,
                            rgba(0, 0, 0, 255),
                        );
                    }
                    let tw = atlas.font.width_text(label);
                    batch.text_styled(
                        atlas,
                        label,
                        wd.x + ((wd.w - tw) / 2.0).floor(),
                        wd.y + 2.0 + 7.0 - 4.0,
                        u32::MAX,
                        true,
                    );
                }
            }
            if wd.list && (wd.y < top || wd.y + wd.h > bottom) {
                if page == Page::Main {
                    let geometry = main_geometry(w, h);
                    batch.clip_since(
                        start,
                        geometry.list_x,
                        top,
                        geometry.list_x + geometry.list_w,
                        bottom,
                    );
                } else {
                    batch.clip_since(start, 0.0, top, w, bottom);
                }
            }
        }
        if list {
            if page == Page::Main {
                let geometry = main_geometry(w, h);
                if let Some((thumb_y, thumb_h)) =
                    ui::scrollbar_thumb(top, bottom, content, self.scroll)
                {
                    let x = geometry.list_x + geometry.list_w - 7.0;
                    batch.fill(atlas, x, top, 3.0, bottom - top, volt_rgba(255, 255, 255, 32));
                    batch.fill(atlas, x - 1.0, thumb_y, 5.0, thumb_h, MAIN_ACCENT_DIM);
                }
                if geometry.has_details {
                    self.draw_main_details(batch, atlas, s, main_detail.as_ref(), geometry);
                }
            } else {
                ui::separators(batch, atlas, top, bottom, in_world);
                let sx = self.scrollbar_x(w);
                ui::scrollbar(batch, atlas, sx, top, bottom, content, self.scroll);
            }
        }
        if self.page() == Page::Language {
            let mut search = self.language_search.clone();
            if self.focus == Some(FocusId::Search) {
                search.focused = true;
            }
            search.draw(batch, atlas, None);
            // LanguageSelectScreen's header search box (no message), added
            // before the list.
            crate::widgets::last_narratable(|n| n.order = -1);
            if search.value.is_empty() && !search.focused {
                batch.text_styled(
                    atlas,
                    &tr("gui.language.search").with_color(text::GRAY).italic(),
                    search.text_x(),
                    search.text_y(),
                    u32::MAX,
                    true,
                );
            }
            self.language_search = search;
        }
        if matches!(self.page(), Page::Main | Page::Video | Page::Controls | Page::KeyBinds) {
            let mut search = self.settings_search.clone();
            if self.focus == Some(FocusId::Search) {
                search.focused = true;
            }
            search.draw(batch, atlas, None);
            // Horizon's search box sits in the header, before the list.
            crate::widgets::last_narratable(|n| {
                n.order = -1;
                if let crate::widgets::What::EditBox { message, .. } = &mut n.what {
                    *message = tr("horizon.options.search").plain();
                }
            });
            if search.value.is_empty() && !search.focused {
                batch.text_styled(
                    atlas,
                    &tr("horizon.options.search").with_color(text::GRAY).italic(),
                    search.text_x(),
                    search.text_y(),
                    u32::MAX,
                    true,
                );
            }
            self.settings_search = search;
        }
        self.draw_warm_chrome(batch, atlas);
        if let Some(lines) = tooltip {
            ui::tooltip(batch, atlas, &lines, cursor);
        }
        if cfg!(target_os = "android") && self.selected_key.is_some() {
            self.draw_touch_key_picker(batch, atlas);
        }
    }

    /// Volt Graphics chrome on Volt+ Settings sub-pages: a thin violet rule under
    /// the title, a subtle white rule above the footer, and a violet rail down the left edge.
    fn draw_warm_chrome(&self, batch: &mut HudBatch, atlas: &HudAtlas) {
        let page = self.page();
        let restyled = matches!(
            page,
            Page::NativeMod(_)
                | Page::Graphics
                | Page::GraphicsAdvanced
                | Page::GraphicsHdr
                | Page::HdrCalibration
                | Page::ShaderPacks
                | Page::ShaderOptions
                | Page::NativePackOptions(..)
                | Page::Controller
                | Page::PadBinds
                | Page::Extras
                | Page::Agent
                | Page::Touch
                | Page::KeyBinds
        );
        if !restyled {
            return;
        }
        let (w, h) = (batch.width, batch.height);
        batch.fill(atlas, 0.0, 31.0, w, 1.0, rgba(140, 118, 248, 210));
        batch.fill(atlas, 0.0, h - 32.0, w, 1.0, rgba(255, 255, 255, 62));
        batch.fill(
            atlas,
            0.0,
            32.0,
            2.0,
            (h - 64.0).max(0.0),
            rgba(116, 92, 235, 165),
        );
    }
    fn touch_picker_geometry(size: (f32, f32)) -> (f32, f32, f32, f32) {
        let width = (size.0 - 24.0).min(440.0).max(40.0);
        let row_h = ((size.1 - 80.0) / 8.0).clamp(8.0, 24.0);
        ((size.0 - width) * 0.5, 28.0, width, row_h)
    }
    /// The key of the picker's current page under `(x, y)`, if any: the touch
    /// and the virtual-mouse paths share it, so both hit the same cells.
    fn touch_picker_key_at(&self, size: (f32, f32), x: f32, y: f32) -> Option<usize> {
        let (left, top, width, row_h) = Self::touch_picker_geometry(size);
        if !(left..left + width).contains(&x) || !(top..top + row_h * 8.0).contains(&y) {
            return None;
        }
        let keys = keybinds::available_keys();
        let pages = keys.len().div_ceil(32);
        let page = self.touch_key_page.min(pages.saturating_sub(1));
        let col = (((x - left) / (width / 4.0)) as usize).min(3);
        let row = (((y - top) / row_h) as usize).min(7);
        (page * 32 + row * 4 + col < keys.len()).then_some(row * 4 + col)
    }
    /// A paged Minecraft-style picker, covering every registered keyboard key.
    /// The held cell is drawn pressed, so a tap on a touchscreen and a click
    /// from the virtual mouse both answer immediately.
    pub fn draw_touch_key_picker(&self, batch: &mut HudBatch, atlas: &HudAtlas) {
        if self.selected_key.is_none() { return; }
        let size = (batch.width, batch.height);
        let (left, top, width, row_h) = Self::touch_picker_geometry(size);
        batch.fill(atlas, 0.0, 0.0, size.0, size.1, rgba(18, 17, 28, 185));
        let grid_h = row_h * 8.0;
        let nav_y = top + grid_h + 6.0;
        batch.fill(
            atlas,
            left - 5.0,
            top - 5.0,
            width + 10.0,
            grid_h + 6.0 + 32.0,
            rgba(34, 32, 48, 240),
        );
        for (x, y, w, h) in [
            (left - 5.0, top - 5.0, width + 10.0, 1.0),
            (left - 5.0, nav_y + 24.0, width + 10.0, 1.0),
        ] {
            batch.fill(atlas, x, y, w, h, GLASS_ACCENT_HI);
        }
        let heading = Text::literal("Tap a key to bind it").with_color(text::YELLOW);
        batch.text_styled(atlas, &heading, (size.0 - atlas.font.width_text(&heading)) * 0.5, 12.0, u32::MAX, true);
        let keys = keybinds::available_keys();
        let pages = keys.len().div_ceil(32);
        let page = self.touch_key_page.min(pages.saturating_sub(1));
        let cell_w = width / 4.0;
        for (i, (token, _)) in keys.iter().skip(page * 32).take(32).enumerate() {
            let x = left + (i % 4) as f32 * cell_w;
            let y = top + (i / 4) as f32 * row_h;
            let label = keybinds::display_name(token);
            let held = self.touch_key_pressed == Some(i);
            let w = (cell_w - 2.0).max(6.0);
            let h = (row_h - 2.0).max(6.0);
            glass_button(batch, atlas, x + 1.0, y + 1.0, w, h, &label, true, held);
            if held {
                batch.fill(atlas, x + 1.0, y + h - 1.0, w, 2.0, GLASS_ACCENT);
                batch.fill(atlas, x + 1.0, y + 1.0, w, 1.0, GLASS_ACCENT_EDGE);
            }
        }
        glass_button(batch, atlas, left, nav_y, width * 0.28, 20.0, &Text::literal("< Previous"), page > 0, false);
        glass_button(batch, atlas, left + width * 0.36, nav_y, width * 0.28, 20.0, &Text::literal("Cancel"), true, false);
        glass_button(batch, atlas, left + width * 0.72, nav_y, width * 0.28, 20.0, &Text::literal("Next >"), page + 1 < pages, false);
        if nav_y + 34.0 < size.1 {
            let count =
                Text::literal(format!("{} / {}  •  {} keys", page + 1, pages.max(1), keys.len()));
            batch.text_styled(
                atlas,
                &count,
                left + width - atlas.font.width_text(&count),
                nav_y + 25.0,
                GLASS_ACCENT_HI,
                false,
            );
            let hint = Text::literal("A mouse button outside the grid binds it");
            batch.text_styled(
                atlas,
                &hint,
                left,
                nav_y + 25.0,
                GLASS_MUTED,
                false,
            );
        }
    }
    /// A finger or the virtual mouse went down on the picker: remembers which
    /// cell is held so the next frame draws it pressed. Returns whether the
    /// press landed on the grid (a press outside it can bind a mouse button).
    pub fn touch_key_picker_press(&mut self, size: (f32, f32), x: f32, y: f32) -> bool {
        if self.selected_key.is_none() {
            return false;
        }
        let pressed = self.touch_picker_key_at(size, x, y);
        self.touch_key_pressed = pressed;
        self.touch_key_armed = true;
        pressed.is_some()
    }
    /// The finger left the screen or the press was cancelled: drop the held cell
    /// without binding it.
    pub fn touch_key_picker_cancel(&mut self) {
        self.touch_key_pressed = None;
        self.touch_key_armed = false;
    }
    /// Whether a press on the open picker is waiting for its release.
    pub fn picker_armed(&self) -> bool {
        self.touch_key_armed
    }
    /// Whether `(x, y)` is over the picker's plate, grid or its buttons: the
    /// virtual mouse clicks these instead of binding its own button.
    pub fn touch_key_picker_contains(&self, size: (f32, f32), x: f32, y: f32) -> bool {
        if self.selected_key.is_none() {
            return false;
        }
        let (left, top, width, row_h) = Self::touch_picker_geometry(size);
        let nav_y = top + row_h * 8.0 + 6.0;
        (left - 6.0..left + width + 6.0).contains(&x) && (top - 6.0..nav_y + 26.0).contains(&y)
    }
    /// Called for touch releases and virtual-mouse clicks, not physical mouse
    /// presses; binding follows the normal save path.
    pub fn touch_key_picker(&mut self, s: &mut Settings, size: (f32, f32), x: f32, y: f32) -> Vec<Event> {
        self.touch_key_pressed = None;
        if self.selected_key.is_none() { return Vec::new(); }
        // Only a release that follows a press on the open picker may bind: the tap
        // that opened it would otherwise pick whatever cell it happened to be over.
        if !self.touch_key_armed {
            return Vec::new();
        }
        self.touch_key_armed = false;
        let (left, top, width, row_h) = Self::touch_picker_geometry(size);
        let keys = keybinds::available_keys();
        let pages = keys.len().div_ceil(32);
        let page = self.touch_key_page.min(pages.saturating_sub(1));
        if let Some(index) = self.touch_picker_key_at(size, x, y) {
            if let Some((token, _)) = keys.get(page * 32 + index) {
                self.touch_key_page = 0;
                return self.bind_key(s, (*token).to_owned());
            }
            return Vec::new();
        }
        let nav_y = top + row_h * 8.0 + 6.0;
        if y >= nav_y && y < nav_y + 20.0 && x >= left && x < left + width {
            let t = (x - left) / width;
            if t < 0.28 { self.touch_key_page = page.saturating_sub(1); }
            else if (0.36..0.64).contains(&t) {
                self.selected_key = None;
                self.selected_native_key = None;
                self.touch_key_page = 0;
            } else if t >= 0.72 { self.touch_key_page = (page + 1).min(pages.saturating_sub(1)); }
            return vec![Event::ButtonClick];
        }
        Vec::new()
    }
    /// Mouse press/drag. Returns events for the game.
    pub fn click(
        &mut self,
        s: &mut Settings,
        atlas: &HudAtlas,
        x: f32,
        y: f32,
        size: (f32, f32),
        framebuffer: [i32; 2],
        drag: bool,
        right: bool,
    ) -> Vec<Event> {
        if self.resource_error.is_some() {
            if !drag
                && !right
                && ui::hovered((x, y), size.0 / 2.0 - 100.0, size.1 - 28.0, 200.0, 20.0)
            {
                self.resource_error = None;
                return vec![Event::ButtonClick];
            }
            return Vec::new();
        }
        if self.page() == Page::SplitProfiles {
            use crate::split_profiles::Click;
            if right || drag {
                return Vec::new();
            }
            return match self.split_profiles.click(atlas, (x, y), size) {
                Click::Nothing => Vec::new(),
                Click::Pressed => vec![Event::ButtonClick],
                Click::Done => {
                    let mut events = vec![Event::ButtonClick];
                    events.extend(self.back(s));
                    events
                }
            };
        }
        if self.page() == Page::HdrCalibration
            && let Some(c) = &mut self.calibration
        {
            if right {
                return Vec::new();
            }
            let outcome = c.click((x, y), size, drag);
            return self.calibration_outcome(s, outcome);
        }
        if let Some(level) = Self::graphics_level(self.page()) {
            use crate::graphics_ui::Action;
            // Waiting on a key: a mouse button binds, as on Key Binds.
            if self.selected_key.is_some() && !drag {
                let button = if right {
                    winit::event::MouseButton::Right
                } else {
                    winit::event::MouseButton::Left
                };
                return self.bind_mouse(s, button);
            }
            let mut events = Vec::new();
            for action in self
                .graphics
                .click(level, s, (x, y), size, framebuffer, drag, right)
            {
                match action {
                    Action::ButtonClick => events.push(Event::ButtonClick),
                    Action::Changed => events.push(Event::Changed),
                    Action::SliderDrag => events.push(Event::SliderDrag),
                    Action::OpenAdvanced => self.push(Page::GraphicsAdvanced),
                    Action::OpenHdr => self.push(Page::GraphicsHdr),
                    Action::BindKey(name) => self.selected_key = Some(name),
                    Action::Calibrate => {
                        self.calibration = Some(crate::hdr_calibration::Calibration::new(s));
                        self.push(Page::HdrCalibration);
                    }
                    Action::OpenSimple => {
                        if self.stack.len() >= 2
                            && self.stack[self.stack.len() - 2] == Page::Graphics
                        {
                            events.extend(self.back(s));
                        } else {
                            self.stack.pop();
                            self.push(Page::Graphics);
                        }
                    }
                    Action::Done => events.extend(self.back(s)),
                }
            }
            return events;
        }
        if self.page() == Page::Video {
            self.size = size;
            self.framebuffer = framebuffer;
            if self.selected_key.is_some() && !drag {
                let button = if right {
                    winit::event::MouseButton::Right
                } else {
                    winit::event::MouseButton::Left
                };
                return self.bind_mouse(s, button);
            }
            let actions = self.volt_video.click(
                s,
                atlas,
                (x, y),
                size,
                framebuffer,
                drag,
                right,
                &mut self.settings_search,
            );
            self.focus = match self.volt_video.focus {
                Some(crate::volt_video_ui::VoltFocus::Search) => Some(FocusId::Search),
                _ => None,
            };
            return self.volt_actions(s, actions);
        }
        if self.page() == Page::Mods {
            self.size = size;
            self.framebuffer = framebuffer;
            if right {
                return Vec::new();
            }
            let actions = self.volt_mods.click(
                s,
                atlas,
                (x, y),
                size,
                drag,
                &mut self.settings_search,
            );
            self.focus = match self.volt_mods.focus {
                Some(crate::volt_pages_ui::ModsFocus::Search) => Some(FocusId::Search),
                _ => None,
            };
            return self.volt_mods_actions(s, actions);
        }
        if self.page() == Page::Horizon {
            self.size = size;
            self.framebuffer = framebuffer;
            if self.selected_key.is_some() && !drag {
                let button = if right {
                    winit::event::MouseButton::Right
                } else {
                    winit::event::MouseButton::Left
                };
                return self.bind_mouse(s, button);
            }
            let actions = self.volt_horizon.click(
                s,
                atlas,
                (x, y),
                size,
                drag,
                right,
                &mut self.settings_search,
            );
            self.focus = match self.volt_horizon.focus {
                Some(crate::volt_pages_ui::HorizonFocus::Search) => Some(FocusId::Search),
                _ => None,
            };
            return self.volt_horizon_actions(s, actions);
        }
        if self.page() == Page::Packs {
            let mut events = Vec::new();
            if drag {
                self.packs(atlas, size).drag(y as f64);
                return events;
            }
            if right {
                return events;
            }
            let m = crate::screen_draw::Measure(&atlas.font);
            let p = self.packs(atlas, size);
            if p.button_at(&m, x as f64, y as f64) {
                events.push(Event::ButtonClick);
            }
            let before = p.search_focused();
            let action = p.click(&m, x as f64, y as f64);
            if !before && p.search_focused() {
                self.pack_focus = Instant::now();
            }
            match action {
                crate::pack_screen::Action::OpenFolder => events.push(match &self.data_pack_dir {
                    Some(dir) => Event::OpenDataPackFolder(dir.clone()),
                    None => Event::OpenPackFolder,
                }),
                crate::pack_screen::Action::Done => events.extend(self.back(s)),
                crate::pack_screen::Action::None => {}
            }
            return events;
        }
        let (widgets, top, bottom, content) = self.layout(s, size.0, size.1);
        self.size = size;
        self.framebuffer = framebuffer;
        let mut events = Vec::new();
        let page = self.page();
        if !drag && matches!(page, Page::Main | Page::Video | Page::Controls | Page::KeyBinds) {
            let search = &mut self.settings_search;
            search.focused = ui::hovered((x, y), search.x, search.y, search.width, search.height);
            if search.focused {
                self.focus = Some(FocusId::Search);
                self.can_change_value = false;
                search.click(atlas, x, false, false);
                self.scroll = 0.0;
                events.push(Event::ButtonClick);
                return events;
            }
            if page == Page::Main && self.focus == Some(FocusId::Search) {
                self.focus = None;
                self.can_change_value = false;
                search.focused = false;
            }
        }
        if !drag && self.page() == Page::Language {
            let search = &mut self.language_search;
            search.focused = ui::hovered((x, y), search.x, search.y, search.width, search.height);
            if search.focused {
                self.focus = Some(FocusId::Search);
                self.can_change_value = false;
                search.click(atlas, x, false, false);
                self.scroll = 0.0;
                return events;
            }
        }
        if drag {
            if let Some(previous_y) = self.scrollbar_drag_y {
                if let Some((_, thumb)) = ui::scrollbar_thumb(top, bottom, content, self.scroll) {
                    let max = content - (bottom - top);
                    self.scroll = if y < top {
                        0.0
                    } else if y > bottom {
                        max
                    } else {
                        self.scroll + (y - previous_y) * max / (bottom - top - thumb)
                    };
                    self.clamp_scroll(top, bottom, content);
                    self.scrollbar_drag_y = Some(y);
                } else {
                    self.scrollbar_drag_y = None;
                }
                return events;
            }
            if let Some((name, at)) = &mut self.shader_dragging
                && let Some(wd) = widgets
                    .iter()
                    .find(|wd| matches!(&wd.kind, WKind::ShaderSlider { name: n, .. } if n == name))
                && let Some(options) = &mut s.shader_options
            {
                *at = ui::slider_value(wd.x, wd.w, x);
                options.set_position(name, *at);
            }
            if let Some(opt) = self.dragging
                && let Some(wd) = widgets
                    .iter()
                    .find(|wd| matches!(&wd.kind, WKind::Slider { opt: o, .. } if *o == opt))
            {
                let v = ui::slider_value(wd.x, wd.w, x);
                self.slider_value = Some((opt, v, Instant::now()));
                drag_slider(opt, s, v, &mut events);
            }
            return events;
        }
        // Controller Binds: a click cancels the wait.
        if self.selected_pad_action.take().is_some() {
            return events;
        }
        // Key Binds: a mouse button pressed while waiting binds it.
        if self.selected_key.is_some() {
            let button = if right {
                winit::event::MouseButton::Right
            } else {
                winit::event::MouseButton::Left
            };
            return self.bind_mouse(s, button);
        }
        // AbstractWidget accepts only the primary button. Rebinding above
        // accepts other mouse buttons, but is not a widget activation. A pack's option steps
        // back with the other one.
        if right {
            let name = widgets.iter().find_map(|wd| match &wd.kind {
                WKind::Button {
                    active: true,
                    act: Act::ShaderOption(name),
                    ..
                } if ui::hovered((x, y), wd.x, wd.y, wd.w, wd.h)
                    && !(wd.list && (y < top || y >= bottom)) =>
                {
                    Some(name.clone())
                }
                _ => None,
            });
            if let Some(name) = name
                && let Some(options) = &mut s.shader_options
            {
                options.cycle(&name, true);
                events.push(Event::ButtonClick);
            }
            let native = widgets.iter().find_map(|wd| match wd.kind {
                WKind::Button {
                    active: true,
                    act: Act::NativePackOption(pack, option),
                    ..
                } if ui::hovered((x, y), wd.x, wd.y, wd.w, wd.h)
                    && !(wd.list && (y < top || y >= bottom)) =>
                {
                    Some((pack, option))
                }
                _ => None,
            });
            if let Some((pack, option)) = native
                && let Some(entry) = s.shader_packs.get_mut(pack)
                && entry.step_option(option, true, false)
            {
                events.push(Event::ButtonClick);
                events.push(Event::NativePackOptions(pack));
            }
            let cosmetic = widgets.iter().find_map(|wd| match &wd.kind {
                WKind::Button {
                    active: true,
                    act: Act::CosmeticCycle(category),
                    ..
                } if ui::hovered((x, y), wd.x, wd.y, wd.w, wd.h)
                    && !(wd.list && (y < top || y >= bottom)) =>
                {
                    Some(*category)
                }
                _ => None,
            });
            if let Some(category) = cosmetic {
                if category == CosmeticCategory::LoadoutPresets {
                    let slot = (s.cosmetics.active_loadout() + 2) % 3;
                    s.cosmetics.select_loadout(slot);
                    s.cosmetics.set_selection(category, slot as u8);
                } else {
                    s.cosmetics.cycle_selection(category, -1);
                }
                events.extend([Event::ButtonClick, Event::Changed]);
            } else if widgets.iter().any(|wd| {
                matches!(
                    &wd.kind,
                    WKind::Button {
                        active: true,
                        act: Act::CosmeticPalette,
                        ..
                    }
                ) && ui::hovered((x, y), wd.x, wd.y, wd.w, wd.h)
                    && !(wd.list && (y < top || y >= bottom))
            }) {
                s.cosmetics.palette = (s.cosmetics.palette + 3) % 4;
                events.extend([Event::ButtonClick, Event::Changed]);
            }
            return events;
        }
        if ui::scrollbar_thumb(top, bottom, content, self.scroll).is_some()
            && ui::hovered((x, y), self.scrollbar_x(size.0), top, 6.0, bottom - top)
        {
            self.scrollbar_drag_y = Some(y);
            return events;
        }
        for (wd_idx, wd) in widgets.into_iter().enumerate() {
            if !ui::hovered((x, y), wd.x, wd.y, wd.w, wd.h) {
                continue;
            }
            if wd.list && (y < top || y >= bottom) {
                continue;
            }
            if self.page() == Page::Main
                && matches!(&wd.kind, WKind::Button { active: false, .. })
            {
                continue;
            }
            self.focus = Some(focus_id(self.page(), wd_idx, &wd));
            match wd.kind {
                WKind::Button {
                    active: true, act, ..
                } => {
                    self.can_change_value = false;
                    events.push(Event::ButtonClick);
                    match act {
                        Act::SelectMainSection(section) => self.select_main_section(section),
                        Act::ResetMainSection => {
                            if main_section_changed(self.main_section, s) {
                                reset_main_section(self.main_section, s, framebuffer);
                                self.focus = Some(FocusId::Act(Act::Done));
                                self.can_change_value = false;
                                events.push(Event::Changed);
                            }
                        }
                        Act::Push(p) => {
                            if p == Page::ShaderPacks {
                                events.push(Event::ListShaderPacks);
                            }
                            self.push(p)
                        }
                        Act::Done => events.extend(self.back(s)),
                        Act::Cycle(opt) => {
                            events.extend(self.cycle_option(s, opt, right, framebuffer));
                        }
                        Act::CosmeticCycle(_)
                        | Act::CosmeticToggle(_)
                        | Act::CosmeticPalette
                        | Act::CosmeticApplyCollection
                        | Act::CosmeticApplyLoadout
                        | Act::CosmeticSaveLoadout => {
                            if apply_cosmetic_action(&act, s) {
                                events.push(Event::Changed);
                            }
                        }
                        Act::Extra(item) => {
                            if let Some(name) = item.key_name() {
                                self.selected_key = Some(name);
                            } else {
                                // The Discord headroom switch changes the graphics options the
                                // moment it goes on (`Game::apply_discord_overlay`).
                                item.cycle(&mut s.extras, right);
                                events.push(Event::Changed);
                            }
                        }
                        Act::Key(name) => self.selected_key = Some(name),
                        Act::KeyboardProfile => {
                            s.keypad.enabled = !s.keypad.enabled;
                            self.scroll = 0.0;
                            self.selected_key = None;
                            events.push(Event::Changed);
                        }
                        Act::ResetKey(name) => {
                            if name.starts_with("key.keypad.") {
                                s.keypad.bindings.remove(name);
                            } else {
                                s.keys.set(name, KeyBinds::default_of(name));
                            }
                            events.push(Event::Changed);
                        }
                        Act::ResetKeys => {
                            if s.keypad.enabled {
                                s.keypad.bindings.clear();
                            } else {
                                s.keys.reset_all();
                            }
                            events.push(Event::Changed);
                        }
                        Act::PadKey(action) => self.selected_pad_action = Some(action),
                        Act::ResetPadKey(action) => {
                            s.controller
                                .bind(action, gamepad::PadSettings::default_of(action));
                            events.push(Event::Changed);
                        }
                        Act::ResetPadKeys => {
                            s.controller.reset_bindings();
                            events.push(Event::Changed);
                        }
                        Act::ToggleMod(i) => {
                            s.mods.toggle(i);
                            events.push(Event::Changed);
                        }
                        Act::ModSettings(i) => {
                            events.push(Event::ButtonClick);
                            if s.mods.installed.get(i).is_some_and(|m| m.native.is_some()) {
                                self.push(Page::NativeMod(i));
                                events.push(Event::NativeSettings(i));
                            } else {
                                events.push(Event::ModSettings(i));
                            }
                        }
                        Act::NativeKey(i, k) => {
                            self.selected_key = Some(NATIVE_KEY);
                            self.selected_native_key = Some((i, k));
                        }
                        Act::NativeButton(i, b) => events.push(Event::NativeButton(i, b)),
                        Act::OpenModFolder => events.push(Event::OpenModFolder),
                        Act::PickShaderPack(i) => {
                            if let Some(pack) = s.shader_packs.get(i) {
                                s.horizon.shader_pack = if s.horizon.shader_pack == pack.file {
                                    String::new()
                                } else {
                                    pack.file.clone()
                                };
                                events.push(Event::ShaderPack);
                            }
                        }
                        Act::OpenShaderPackFolder => events.push(Event::OpenShaderPackFolder),
                        Act::ShaderOptions => {
                            s.shader_options = None;
                            self.push(Page::ShaderOptions);
                            events.push(Event::OpenShaderOptions);
                        }
                        Act::ShaderOption(name) => {
                            if let Some(options) = &mut s.shader_options {
                                if self.shift {
                                    options.reset_option(&name);
                                } else {
                                    options.cycle(&name, false);
                                }
                            }
                        }
                        Act::ShaderScreen(screen) => {
                            if let Some(options) = &mut s.shader_options {
                                options.path.push(screen);
                                self.scroll = 0.0;
                            }
                        }
                        Act::ShaderProfile => {
                            if let Some(options) = &mut s.shader_options {
                                options.next_profile();
                            }
                        }
                        Act::ShaderReset => {
                            if let Some(options) = &mut s.shader_options {
                                options.reset();
                            }
                        }
                        Act::NativePackOptions(i) => {
                            self.push(Page::NativePackOptions(i, 0));
                        }
                        Act::NativePackOption(pack, option) => {
                            if let Some(entry) = s.shader_packs.get_mut(pack)
                                && entry.step_option(option, false, self.shift)
                            {
                                events.push(Event::NativePackOptions(pack));
                            }
                        }
                        Act::NativePackReset(pack) => {
                            if let Some(entry) = s.shader_packs.get_mut(pack) {
                                entry.reset_options();
                                events.push(Event::NativePackOptions(pack));
                            }
                        }
                        Act::Credits => events.push(Event::Credits),
                        Act::CopyAgentDetails => events.push(Event::CopyAgentDetails),
                        #[cfg(target_os = "android")]
                        Act::TouchControls => events.push(Event::TouchControls),
                        Act::None => {}
                    }
                }
                WKind::ShaderSlider { name, .. } => {
                    let at = ui::slider_value(wd.x, wd.w, x);
                    if let Some(options) = &mut s.shader_options {
                        if self.shift {
                            // Sounds as a released slider does: no drag follows.
                            options.reset_option(&name);
                            events.extend([Event::ButtonClick, Event::Changed]);
                            break;
                        }
                        options.set_position(&name, at);
                    }
                    self.shader_dragging = Some((name, at));
                }
                WKind::MainLabel { .. } => {
                    self.can_change_value = false;
                }
                WKind::Slider { opt, .. } => {
                    self.can_change_value = true;
                    self.dragging = Some(opt);
                    let v = ui::slider_value(wd.x, wd.w, x);
                    self.slider_value = Some((opt, v, Instant::now()));
                    drag_slider(opt, s, v, &mut events);
                }
                WKind::LanguageRow { code, .. } => {
                    self.can_change_value = false;
                    if self.language_choice.as_deref() == Some(code.as_str()) {
                        events.extend(self.back(s));
                    } else {
                        self.language_choice = Some(code);
                    }
                }
                _ => {}
            }
            break;
        }
        events
    }
    /// Where a slider's handle sits: its own position while held (or until
    /// a delayed one applies), else the option's stepped value.
    fn slider_shown(&self, opt: Opt, value: f32) -> f32 {
        match self.slider_value {
            Some((o, v, at)) if o == opt && slider_unsnapped(o, self.dragging == Some(o), at) => v,
            _ => value,
        }
    }
    fn volt_actions(
        &mut self,
        s: &mut Settings,
        actions: Vec<crate::volt_video_ui::VoltAction>,
    ) -> Vec<Event> {
        use crate::volt_video_ui::VoltAction;
        let mut events = Vec::new();
        for action in actions {
            match action {
                VoltAction::ButtonClick => events.push(Event::ButtonClick),
                VoltAction::Changed => events.push(Event::Changed),
                VoltAction::SliderDrag => events.push(Event::SliderDrag),
                VoltAction::BindKey(name) => self.selected_key = Some(name),
                VoltAction::Calibrate => {
                    self.calibration = Some(crate::hdr_calibration::Calibration::new(s));
                    self.push(Page::HdrCalibration);
                }
                VoltAction::Done => events.extend(self.back(s)),
            }
        }
        events
    }
    fn volt_mods_actions(
        &mut self,
        s: &mut Settings,
        actions: Vec<crate::volt_pages_ui::VoltModsAction>,
    ) -> Vec<Event> {
        use crate::volt_pages_ui::VoltModsAction;
        let mut events = Vec::new();
        for action in actions {
            match action {
                VoltModsAction::ButtonClick => events.push(Event::ButtonClick),
                VoltModsAction::Changed => events.push(Event::Changed),
                VoltModsAction::Toggle(_) => {}
                VoltModsAction::Settings(i) => {
                    let is_native = s.mods.installed.get(i).is_some_and(|m| m.native.is_some());
                    if is_native {
                        self.push(Page::NativeMod(i));
                        events.push(Event::NativeSettings(i));
                    } else {
                        events.push(Event::ModSettings(i));
                    }
                }
                VoltModsAction::OpenFolder => events.push(Event::OpenModFolder),
                VoltModsAction::Done => events.extend(self.back(s)),
            }
        }
        events
    }
    fn volt_horizon_actions(
        &mut self,
        s: &mut Settings,
        actions: Vec<crate::volt_pages_ui::VoltHorizonAction>,
    ) -> Vec<Event> {
        use crate::volt_pages_ui::VoltHorizonAction;
        let mut events = Vec::new();
        for action in actions {
            match action {
                VoltHorizonAction::ButtonClick => events.push(Event::ButtonClick),
                VoltHorizonAction::Changed => events.push(Event::Changed),
                VoltHorizonAction::Extras => {}
                VoltHorizonAction::OpenPage(page) => {
                    if page == Page::ShaderPacks {
                        events.push(Event::ListShaderPacks);
                    }
                    self.push(page);
                }
                VoltHorizonAction::BindKey(name) => self.selected_key = Some(name),
                VoltHorizonAction::Done => events.extend(self.back(s)),
            }
        }
        events
    }
    pub fn release(&mut self) -> Vec<Event> {
        self.scrollbar_drag_y = None;
        if let Some(p) = &mut self.pack_screen {
            p.release();
        }
        // AbstractSliderButton suppresses the press sound and plays once on
        // release, even if the pointer has left the widget or its value stayed.
        let slider = self.dragging.take().is_some() | self.shader_dragging.take().is_some();
        let graphics_slider = self.graphics.release();
        let volt_slider = self.volt_video.release();
        self.volt_mods.release();
        self.volt_horizon.release();
        let calibration_slider = self.calibration.as_mut().is_some_and(|c| c.release());
        if slider || graphics_slider || volt_slider || calibration_slider {
            vec![Event::ButtonClick, Event::Changed]
        } else {
            Vec::new()
        }
    }
    pub fn scroll(&mut self, s: &Settings, size: (f32, f32), amount: f32) {
        let (_, top, bottom, content) = self.layout(s, size.0, size.1);
        self.scroll -= amount * 18.0;
        self.clamp_scroll(top, bottom, content);
    }
    /// `CycleButton.cycleValue` on an option, then what the option changes:
    /// the preset's values, High Contrast's built-in pack.
    fn cycle_option(
        &mut self,
        s: &mut Settings,
        opt: Opt,
        back: bool,
        framebuffer: [i32; 2],
    ) -> Vec<Event> {
        let mut events = Vec::new();
        opt.cycle(s, back, framebuffer);
        if opt == Opt::Preset {
            apply_preset(s);
        }
        if opt == Opt::HighContrast {
            // Options.highContrast: the built-in pack follows the option.
            let on = s.resource_packs.iter().any(|id| id == "high_contrast");
            if on != s.high_contrast {
                s.resource_packs.retain(|id| id != "high_contrast");
                if s.high_contrast {
                    s.resource_packs.push("high_contrast".into());
                }
                // PackSelectionScreen reads the repository each time it
                // opens: the next one starts from this selection.
                self.pack_selection = s.resource_packs.clone();
                self.pack_screen = None;
                events.push(Event::Packs(s.resource_packs.clone()));
            }
        }
        events.push(Event::Changed);
        if opt == Opt::Narrator {
            events.push(Event::Narrator);
        }
        events
    }
    /// The mouse wheel at the cursor. Over a cycle button it takes the step
    /// (`CycleButton.mouseScrolled`: up goes back) and the list stays put;
    /// over a slider it nudges the slider up or down.
    ///
    /// **Horizon improvement (diverges from Vanilla 26.3):** when a slider or
    /// cycle button is keyboard-focused (highlighted), the wheel steps or
    /// cycles that widget regardless of where the cursor is. Vanilla 26.3
    /// does not intercept the wheel for sliders at all; this makes keyboard
    /// navigation far more usable.
    pub fn wheel(
        &mut self,
        s: &mut Settings,
        size: (f32, f32),
        cursor: (f32, f32),
        framebuffer: [i32; 2],
        amount: f32,
    ) -> Vec<Event> {
        self.size = size;
        self.framebuffer = framebuffer;
        if let Some(level) = Self::graphics_level(self.page()) {
            use crate::graphics_ui::Action;
            let actions = self
                .graphics
                .wheel(level, s, cursor, size, framebuffer, amount);
            let mut events = Vec::new();
            for action in actions {
                match action {
                    Action::ButtonClick => events.push(Event::ButtonClick),
                    Action::Changed => events.push(Event::Changed),
                    Action::SliderDrag => events.push(Event::SliderDrag),
                    Action::OpenAdvanced => self.push(Page::GraphicsAdvanced),
                    Action::OpenHdr => self.push(Page::GraphicsHdr),
                    Action::OpenSimple => {
                        if self.stack.len() >= 2
                            && self.stack[self.stack.len() - 2] == Page::Graphics
                        {
                            events.extend(self.back(s));
                        } else {
                            self.stack.pop();
                            self.push(Page::Graphics);
                        }
                    }
                    Action::BindKey(name) => self.selected_key = Some(name),
                    Action::Calibrate => {
                        self.calibration = Some(crate::hdr_calibration::Calibration::new(s));
                        self.push(Page::HdrCalibration);
                    }
                    Action::Done => events.extend(self.back(s)),
                }
            }
            return events;
        }
        if self.page() == Page::Video {
            let actions = self.volt_video.wheel(
                s,
                cursor,
                size,
                framebuffer,
                amount,
                &self.settings_search.value,
            );
            return self.volt_actions(s, actions);
        }
        if self.page() == Page::Mods {
            self.volt_mods
                .scroll(s, size, &self.settings_search.value, amount);
            return Vec::new();
        }
        if self.page() == Page::Horizon {
            self.volt_horizon
                .scroll(s, size, &self.settings_search.value, amount);
            return Vec::new();
        }
        let plain = self.resource_error.is_none()
            && !(self.pack_screen.is_some() && self.stack.last() == Some(&Page::Packs));
        if !plain {
            self.scroll_at(s, size, cursor, amount);
            return Vec::new();
        }
        // Horizon improvement: a keyboard-focused slider or cycle button
        // intercepts the wheel before hover detection (see doc-comment above).
        if amount != 0.0 {
            let (widgets, _, _, _) = self.layout(s, size.0, size.1);
            match &self.focus {
                Some(FocusId::MainOption(opt)) => {
                    let opt = *opt;
                    let width = widgets
                        .iter()
                        .find(|wd| matches!(&wd.kind, WKind::Slider { opt: found, .. } if *found == opt))
                        .map_or(150.0, |wd| wd.w);
                    return match opt.kind(s) {
                        Kind::Slider(_) => self.step_slider_option(s, opt, amount > 0.0, width),
                        Kind::Cycle => {
                            let mut events = vec![Event::ButtonClick];
                            events.extend(self.cycle_option(s, opt, amount > 0.0, framebuffer));
                            events
                        }
                    };
                }
                Some(FocusId::Slider(opt)) => {
                    let opt = *opt;
                    let width = widgets
                        .iter()
                        .find(|wd| matches!(&wd.kind, WKind::Slider { opt: o, .. } if *o == opt))
                        .map_or(150.0, |wd| wd.w);
                    return self.step_slider_option(s, opt, amount > 0.0, width);
                }
                Some(FocusId::Cycle(opt)) => {
                    let opt = *opt;
                    let mut events = vec![Event::ButtonClick];
                    events.extend(self.cycle_option(s, opt, amount > 0.0, framebuffer));
                    return events;
                }
                _ => {}
            }
        }
        enum HoveredControl {
            Cycle(Opt),
            Extra(crate::extras::Item),
        }
        let (widgets, top, bottom, _) = self.layout(s, size.0, size.1);
        let hovered = widgets.iter().find_map(|wd| match &wd.kind {
            WKind::Button {
                active: true,
                act: Act::Cycle(opt),
                ..
            } if ui::hovered(cursor, wd.x, wd.y, wd.w, wd.h)
                && !(wd.list && (cursor.1 < top || cursor.1 >= bottom)) =>
            {
                Some(HoveredControl::Cycle(*opt))
            }
            WKind::Button {
                active: true,
                act: Act::Extra(item),
                ..
            } if ui::hovered(cursor, wd.x, wd.y, wd.w, wd.h)
                && !(wd.list && (cursor.1 < top || cursor.1 >= bottom)) =>
            {
                Some(HoveredControl::Extra(*item))
            }
            _ => None,
        });
        match hovered {
            Some(HoveredControl::Cycle(opt)) if amount != 0.0 => {
                self.cycle_option(s, opt, amount > 0.0, framebuffer)
            }
            Some(HoveredControl::Extra(item)) if amount != 0.0 => {
                item.cycle(&mut s.extras, amount > 0.0);
                vec![Event::Changed]
            }
            Some(_) => Vec::new(),
            None => {
                self.scroll_at(s, size, cursor, amount);
                Vec::new()
            }
        }
    }
    /// Touch uses direct manipulation rather than sticky keyboard selection.
    /// Text-editor focus is independent and is retained for the IME.
    pub fn touch_start(&mut self) {
        self.focus = None;
        self.graphics.focus = None;
        self.volt_video.focus = None;
        self.volt_video.can_change_value = false;
        self.volt_mods.focus = None;
        self.volt_horizon.focus = None;
    }
    /// A touchscreen scroll moves the list, never the last focused or hovered
    /// option. Keep physical wheel handling in `wheel` separate.
    pub fn touch_scroll(
        &mut self,
        s: &Settings,
        size: (f32, f32),
        cursor: (f32, f32),
        amount: f32,
    ) {
        self.touch_start();
        self.scroll_at(s, size, cursor, amount);
    }
    /// The mouse wheel at the cursor.
    pub fn scroll_at(&mut self, s: &Settings, size: (f32, f32), cursor: (f32, f32), amount: f32) {
        if self.resource_error.is_some() {
            return;
        }
        if let Some(level) = Self::graphics_level(self.page()) {
            self.graphics.scroll(level, s, size.1, amount);
            return;
        }
        if self.page() == Page::Video {
            self.volt_video
                .scroll(s, size, &self.settings_search.value, amount);
            return;
        }
        if self.page() == Page::Mods {
            self.volt_mods
                .scroll(s, size, &self.settings_search.value, amount);
            return;
        }
        if self.page() == Page::Horizon {
            self.volt_horizon
                .scroll(s, size, &self.settings_search.value, amount);
            return;
        }
        if self.page() == Page::Main {
            let geometry = main_geometry(size.0, size.1);
            if !ui::hovered(
                cursor,
                geometry.list_x,
                geometry.list_y,
                geometry.list_w,
                geometry.list_bottom - geometry.list_y,
            ) {
                return;
            }
        }
        match &mut self.pack_screen {
            Some(p) if self.stack.last() == Some(&Page::Packs) => {
                p.scroll(cursor.0 as f64, cursor.1 as f64, amount as f64)
            }
            _ => self.scroll(s, size, amount),
        }
    }
    /// `VideoSettingsScreen.mouseScrolled`: with Ctrl held the wheel steps the GUI scale
    /// (auto counts as one past the maximum) and the list goes back to the top.
    pub fn video_wheel_gui_scale(
        &mut self,
        s: &mut Settings,
        framebuffer: [i32; 2],
        amount: f32,
    ) -> Vec<Event> {
        let auto_max = i64::from(crate::window::calculate_scale(
            framebuffer,
            0,
            s.force_unicode,
        ));
        #[cfg(target_os = "android")]
        let max = auto_max.max(4).min(i64::from(
            (framebuffer[0].max(1) / 80)
                .min(framebuffer[1].max(1) / 60)
                .max(1),
        ));
        #[cfg(not(target_os = "android"))]
        let max = auto_max;
        let old = if s.gui_scale == 0 {
            max + 1
        } else {
            i64::from(s.gui_scale)
        };
        let step = i64::from(amount > 0.0) - i64::from(amount < 0.0);
        let new = old + step;
        if new == 0 || new > max {
            return Vec::new();
        }
        s.gui_scale = new as u32;
        self.scroll = 0.0;
        vec![Event::Changed]
    }
    /// The pack screen at this GUI size, made on first use.
    fn packs(&mut self, atlas: &HudAtlas, size: (f32, f32)) -> &mut crate::pack_screen::PackScreen {
        let m = crate::screen_draw::Measure(&atlas.font);
        let (w, h) = (size.0 as i32, size.1 as i32);
        match &mut self.pack_screen {
            Some(p) => {
                if p.width != w || p.height != h {
                    p.resize(&m, w, h);
                }
            }
            None => {
                self.pack_focus = Instant::now();
                let title = if self.data_pack_dir.is_some() {
                    "dataPack.title"
                } else {
                    "resourcePack.title"
                };
                let mut screen = crate::pack_screen::PackScreen::new(
                    &m,
                    crate::text::Text::translate(title, &[]),
                    w,
                    h,
                    self.in_world,
                    self.pack_infos.clone(),
                    &self.pack_selection,
                );
                screen.changed = std::mem::take(&mut self.pack_reselected);
                self.pack_screen = Some(screen);
            }
        }
        self.pack_screen.as_mut().expect("made above")
    }
    /// Escape or Done: leave the current page, applying page results.
    /// After an input on HDR calibration: Save keeps what it landed on, Cancel what was
    /// set before; both go back to Graphics: HDR.
    fn calibration_outcome(
        &mut self,
        s: &mut Settings,
        outcome: crate::hdr_calibration::Outcome,
    ) -> Vec<Event> {
        use crate::hdr_calibration::Outcome;
        match outcome {
            Outcome::Nothing | Outcome::Changed => Vec::new(),
            Outcome::Click => vec![Event::ButtonClick],
            Outcome::Save | Outcome::Cancel => {
                if let Some(c) = self.calibration.take()
                    && outcome == Outcome::Save
                {
                    c.save(s);
                }
                let mut events = vec![Event::ButtonClick];
                events.extend(self.back(s));
                events
            }
        }
    }
    /// HDR calibration's test picture, while its page is open: the step, its nits and
    /// where the controls start (a share of the height `h`).
    pub fn calibration_picture(&self, h: f32) -> Option<(crate::hdr_calibration::Step, f32, f32)> {
        self.calibration
            .as_ref()
            .filter(|_| self.page() == Page::HdrCalibration)
            .map(|c| c.picture(h))
    }
    pub fn back(&mut self, s: &mut Settings) -> Vec<Event> {
        let mut events = Vec::new();
        // A pack's screen goes back to the one that opened it.
        if self.page() == Page::ShaderOptions
            && let Some(options) = &mut s.shader_options
            && options.path.pop().is_some()
        {
            self.scroll = 0.0;
            return events;
        }
        let page = self.stack.pop().unwrap_or(Page::Main);
        self.scroll = 0.0;
        self.scrollbar_drag_y = None;
        self.dragging = None;
        self.slider_value = None;
        self.selected_key = None;
        self.selected_pad_action = None;
        self.focus = None;
        self.settings_search.focused = false;
        self.language_search.focused = false;
        self.can_change_value = false;
        self.volt_video.release();
        self.volt_video.focus = None;
        self.volt_video.can_change_value = false;
        match page {
            Page::ShaderOptions => {
                if s.shader_options.as_ref().is_some_and(|o| o.changed) {
                    events.push(Event::ShaderOptions);
                } else {
                    s.shader_options = None;
                }
            }
            Page::Language => {
                if let Some(code) = self.language_choice.take()
                    && code != s.language
                {
                    s.language = code.clone();
                    events.push(Event::Language(code));
                }
            }
            Page::Packs => {
                // PackSelectionScreen.onClose: PackSelectionModel.commit.
                let data = self.data_pack_dir.take();
                if let Some(p) = self.pack_screen.take()
                    && p.changed
                {
                    let ids = p.commit();
                    if data.is_some() {
                        events.push(Event::DataPacks(ids));
                    } else {
                        // `PackSelectionModel.commit` already drops `server/…`
                        // ids; keep the same filter if the screen is rebuilt.
                        let ids = crate::packs::player_pack_ids(ids);
                        s.resource_packs = ids.clone();
                        self.pack_selection = ids.clone();
                        events.push(Event::Packs(ids));
                    }
                }
            }
            _ => {}
        }
        events.push(Event::Changed);
        if self.stack.is_empty() {
            events.push(Event::Close);
        }
        events
    }
    /// Typed text (the language search box).
    pub fn type_text(&mut self, atlas: &HudAtlas, text: &str) {
        if self.resource_error.is_some() {
            return;
        }
        if self.page() == Page::Packs
            && let Some(p) = &mut self.pack_screen
        {
            p.type_text(&crate::screen_draw::Measure(&atlas.font), text);
            return;
        }
        if self.page() == Page::Language {
            self.language_search.insert_text(text);
            self.scroll = 0.0;
        } else if self.page() == Page::SplitProfiles {
            self.split_profiles.type_text(text);
        } else if self.settings_search_active() {
            self.settings_search.insert_text(text);
            self.scroll = 0.0;
            if self.page() == Page::Video {
                self.volt_video.reset_scroll();
            } else if self.page() == Page::Mods {
                self.volt_mods.reset_scroll();
            } else if self.page() == Page::Horizon {
                self.volt_horizon.reset_scroll();
            }
        }
    }
    /// Ctrl+A/C/V/X in the language or pack search box; false when neither
    /// is shown with the focus.
    pub fn shortcut(
        &mut self,
        atlas: &HudAtlas,
        shortcut: crate::clipboard::EditShortcut,
        clipboard: &mut dyn crate::clipboard::Clipboard,
    ) -> bool {
        if self.resource_error.is_some() || self.selected_key.is_some() {
            return false;
        }
        if self.page() == Page::Packs
            && let Some(p) = &mut self.pack_screen
        {
            let m = crate::screen_draw::Measure(&atlas.font);
            return p.shortcut(&m, shortcut, clipboard);
        }
        if self.page() == Page::Language {
            if self.language_search.shortcut(shortcut, clipboard) {
                self.scroll = 0.0;
            }
            return true;
        }
        if self.page() == Page::SplitProfiles {
            return self.split_profiles.shortcut(shortcut, clipboard);
        }
        if self.settings_search_active() {
            if self.settings_search.shortcut(shortcut, clipboard) {
                self.scroll = 0.0;
                if self.page() == Page::Video {
                    self.volt_video.reset_scroll();
                } else if self.page() == Page::Mods {
                    self.volt_mods.reset_scroll();
                } else if self.page() == Page::Horizon {
                    self.volt_horizon.reset_scroll();
                }
            }
            return true;
        }
        false
    }
    fn bind_key(&mut self, s: &mut Settings, value: String) -> Vec<Event> {
        let Some(name) = self.selected_key.take() else {
            return Vec::new();
        };
        if name == NATIVE_KEY {
            let (i, k) = self.selected_native_key.take().unwrap_or_default();
            let Some(m) = s.mods.installed.get(i) else {
                return Vec::new();
            };
            let Some([key, ..]) = m.native.as_ref().and_then(|p| p.keys.get(k)) else {
                return Vec::new();
            };
            let keys = s.mods.keys.entry(m.id.clone()).or_default();
            keys.insert(key.clone(), value);
            return vec![Event::Changed];
        }
        if name.starts_with("key.keypad.") {
            s.keypad.set(name, value);
        } else if !s.extras.set_key(name, value.clone()) && !s.horizon.set_key(name, value.clone())
        {
            s.keys.set(name, &value);
        }
        vec![Event::Changed]
    }
    /// Mouse bindings use the same settings and persistence as keyboard bindings.
    pub fn bind_mouse(
        &mut self,
        s: &mut Settings,
        button: winit::event::MouseButton,
    ) -> Vec<Event> {
        self.bind_key(s, keybinds::mouse_name(button))
    }
    /// Keys while the options are open. Returns events; `handled` false lets
    /// Escape fall through.
    pub fn key(
        &mut self,
        s: &mut Settings,
        atlas: &HudAtlas,
        key: winit::keyboard::KeyCode,
        text: Option<&str>,
    ) -> Vec<Event> {
        self.key_modifiers(s, atlas, key, text, false)
    }

    /// Keys while the options are open, including Shift modifier state.
    pub fn key_modifiers(
        &mut self,
        s: &mut Settings,
        atlas: &HudAtlas,
        key: winit::keyboard::KeyCode,
        text: Option<&str>,
        shift: bool,
    ) -> Vec<Event> {
        use winit::keyboard::KeyCode as K;
        if self.page() == Page::HdrCalibration
            && let Some(c) = &mut self.calibration
        {
            let outcome = c.key(key);
            return self.calibration_outcome(s, outcome);
        }
        if self.resource_error.is_some() {
            if matches!(key, K::Escape | K::Enter | K::NumpadEnter) {
                self.resource_error = None;
            }
            return Vec::new();
        }
        if self.page() == Page::Packs
            && let Some(p) = &mut self.pack_screen
        {
            let m = crate::screen_draw::Measure(&atlas.font);
            match key {
                // ConfirmScreen.keyPressed: Escape answers no.
                K::Escape if p.confirming() => {
                    p.cancel_confirm(&m);
                    return Vec::new();
                }
                K::Backspace => {
                    p.erase(&m, 1);
                    return Vec::new();
                }
                _ => {}
            }
        }
        if let Some(action) = self.selected_pad_action.take() {
            // As on Key Binds, Escape unbinds; other keys cancel.
            if key == K::Escape {
                s.controller.bind(action, None);
            }
            return vec![Event::Changed];
        }
        if self.selected_key.is_some() {
            // KeyBindsScreen.keyPressed: Escape unbinds.
            let value = if key == K::Escape {
                "key.keyboard.unknown".to_owned()
            } else {
                keybinds::key_name(key)
                    .unwrap_or("key.keyboard.unknown")
                    .to_owned()
            };
            return self.bind_key(s, value);
        }
        if self.page() == Page::SplitProfiles && self.split_profiles.key(key, text) {
            return Vec::new();
        }

        if let Some(level) = Self::graphics_level(self.page()) {
            use crate::graphics_ui::Action;
            let size = (self.size.0.max(480.0), self.size.1.max(240.0));
            let fb = [self.framebuffer[0].max(480), self.framebuffer[1].max(240)];
            let (actions, handled) = self.graphics.key_modifiers(level, s, key, shift, size, fb);
            let mut events = Vec::new();
            for action in actions {
                match action {
                    Action::ButtonClick => events.push(Event::ButtonClick),
                    Action::Changed => events.push(Event::Changed),
                    Action::SliderDrag => events.push(Event::SliderDrag),
                    Action::OpenAdvanced => self.push(Page::GraphicsAdvanced),
                    Action::OpenHdr => self.push(Page::GraphicsHdr),
                    Action::OpenSimple => {
                        if self.stack.len() >= 2
                            && self.stack[self.stack.len() - 2] == Page::Graphics
                        {
                            events.extend(self.back(s));
                        } else {
                            self.stack.pop();
                            self.push(Page::Graphics);
                        }
                    }
                    Action::BindKey(name) => self.selected_key = Some(name),
                    Action::Calibrate => {
                        self.calibration = Some(crate::hdr_calibration::Calibration::new(s));
                        self.push(Page::HdrCalibration);
                    }
                    Action::Done => events.extend(self.back(s)),
                }
            }
            if key == K::Escape {
                events.extend(self.back(s));
                return events;
            }
            if handled {
                return events;
            }
            return events;
        }

        if self.page() == Page::Video {
            let size = (self.size.0.max(427.0), self.size.1.max(240.0));
            let fb = [self.framebuffer[0].max(480), self.framebuffer[1].max(240)];
            let (actions, _) = self.volt_video.key_modifiers(
                s,
                key,
                text,
                shift,
                size,
                fb,
                &mut self.settings_search,
            );
            self.focus = match self.volt_video.focus {
                Some(crate::volt_video_ui::VoltFocus::Search) => Some(FocusId::Search),
                _ => None,
            };
            return self.volt_actions(s, actions);
        }

        if self.page() == Page::Mods {
            let size = (self.size.0.max(427.0), self.size.1.max(240.0));
            let (actions, _) = self.volt_mods.key_modifiers(
                s,
                key,
                text,
                shift,
                size,
                &mut self.settings_search,
            );
            self.focus = match self.volt_mods.focus {
                Some(crate::volt_pages_ui::ModsFocus::Search) => Some(FocusId::Search),
                _ => None,
            };
            return self.volt_mods_actions(s, actions);
        }

        if self.page() == Page::Horizon {
            let size = (self.size.0.max(427.0), self.size.1.max(240.0));
            let (actions, _) = self.volt_horizon.key_modifiers(
                s,
                key,
                text,
                shift,
                size,
                &mut self.settings_search,
            );
            self.focus = match self.volt_horizon.focus {
                Some(crate::volt_pages_ui::HorizonFocus::Search) => Some(FocusId::Search),
                _ => None,
            };
            return self.volt_horizon_actions(s, actions);
        }

        if key == K::Escape {
            return self.back(s);
        }

        // Search field text entry when search box is focused
        if self.focus == Some(FocusId::Search) {
            if key != K::Tab && key != K::ArrowDown {
                let search = if self.page() == Page::Language {
                    &mut self.language_search
                } else {
                    &mut self.settings_search
                };
                if !search.key(key, false, shift)
                    && let Some(t) = text
                {
                    let typed: String = t.chars().filter(|c| !c.is_control()).collect();
                    if !typed.is_empty() {
                        search.insert_text(&typed);
                    }
                }
                self.scroll = 0.0;
                return Vec::new();
            }
        } else if self.page() == Page::Language && self.focus.is_none() {
            if !self.language_search.key(key, false, shift)
                && let Some(t) = text
            {
                let typed: String = t.chars().filter(|c| !c.is_control()).collect();
                if !typed.is_empty() {
                    self.language_search.insert_text(&typed);
                }
            }
            self.scroll = 0.0;
        } else if self.settings_search_active() && self.focus.is_none() {
            if !self.settings_search.key(key, false, shift)
                && let Some(t) = text
            {
                let typed: String = t.chars().filter(|c| !c.is_control()).collect();
                if !typed.is_empty() {
                    self.settings_search.insert_text(&typed);
                }
            }
            self.scroll = 0.0;
        }

        // Gather focusables on the current page
        let (widgets, top, bottom, content) = self.layout(s, self.size.0, self.size.1);
        let has_search = self.page() == Page::Main
            || self.page() == Page::Language
            || self.settings_search_active();
        let mut focusables: Vec<(FocusId, [f32; 4], bool)> = Vec::new();
        if has_search {
            let search = if self.page() == Page::Language {
                &self.language_search
            } else {
                &self.settings_search
            };
            focusables.push((
                FocusId::Search,
                [search.x, search.y, search.width, search.height],
                false,
            ));
        }
        for (i, wd) in widgets.iter().enumerate() {
            match wd.kind {
                WKind::Button { active: true, .. }
                | WKind::Slider { .. }
                | WKind::LanguageRow { .. } => {
                    focusables.push((
                        focus_id(self.page(), i, wd),
                        [wd.x, wd.y, wd.w, wd.h],
                        wd.list,
                    ));
                }
                _ => {}
            }
        }
        if focusables.is_empty() {
            return Vec::new();
        }

        // 1. Tab / Shift+Tab navigation
        if key == K::Tab {
            let at = self
                .focus
                .as_ref()
                .and_then(|fid| focusables.iter().position(|(id, ..)| id == fid));
            let next_idx = match at {
                None => {
                    if shift {
                        focusables.len() - 1
                    } else {
                        0
                    }
                }
                Some(p) => {
                    if shift {
                        (p + focusables.len() - 1) % focusables.len()
                    } else {
                        (p + 1) % focusables.len()
                    }
                }
            };
            let (next_id, rect, in_list) = &focusables[next_idx];
            self.focus = Some(next_id.clone());
            self.can_change_value = match next_id {
                FocusId::Slider(_) => true,
                FocusId::MainOption(opt) => matches!(opt.kind(s), Kind::Slider(_)),
                _ => false,
            };
            self.sync_main_search_focus();
            if *in_list {
                if rect[1] < top {
                    self.scroll -= (top - rect[1]) + 4.0;
                } else if rect[1] + rect[3] > bottom {
                    self.scroll += (rect[1] + rect[3] - bottom) + 4.0;
                }
                self.clamp_scroll(top, bottom, content);
            }
            return Vec::new();
        }

        // 2. Left / Right Arrow keys
        if matches!(key, K::ArrowLeft | K::ArrowRight) {
            let forward = key == K::ArrowRight;
            // If focused on a slider and in can_change_value mode: adjust the slider value!
            if let Some(FocusId::Slider(opt) | FocusId::MainOption(opt)) = self.focus
                && self.can_change_value
                && matches!(opt.kind(s), Kind::Slider(_))
            {
                let width = widgets
                    .iter()
                    .find(|wd| matches!(wd.kind, WKind::Slider { opt: o, .. } if o == opt))
                    .map_or(150.0, |wd| wd.w);
                return self.step_slider_option(s, opt, forward, width);
            }
            // Otherwise, navigate horizontally using 2D focus stepping
            if let Some(fid) = &self.focus {
                if let Some(cur_pos) = focusables.iter().position(|(id, ..)| id == fid) {
                    let from = focusables[cur_pos].1;
                    let rects: Vec<[f32; 4]> = focusables.iter().map(|f| f.1).collect();
                    let dir = if forward {
                        gamepad::Button::DPadRight
                    } else {
                        gamepad::Button::DPadLeft
                    };
                    if let Some(next_idx) = gamepad::focus_step_rect(from, dir, &rects) {
                        let (next_id, rect, in_list) = &focusables[next_idx];
                        self.focus = Some(next_id.clone());
                        self.can_change_value = false;
                        self.sync_main_search_focus();
                        if *in_list {
                            if rect[1] < top {
                                self.scroll -= (top - rect[1]) + 4.0;
                            } else if rect[1] + rect[3] > bottom {
                                self.scroll += (rect[1] + rect[3] - bottom) + 4.0;
                            }
                            self.clamp_scroll(top, bottom, content);
                        }
                    }
                }
            } else {
                self.focus = Some(focusables[0].0.clone());
                self.can_change_value = false;
                self.sync_main_search_focus();
            }
            return Vec::new();
        }

        // 3. Up / Down Arrow keys
        if matches!(key, K::ArrowUp | K::ArrowDown) {
            let down = key == K::ArrowDown;
            if let Some(fid) = &self.focus {
                if let Some(cur_pos) = focusables.iter().position(|(id, ..)| id == fid) {
                    let from = focusables[cur_pos].1;
                    let rects: Vec<[f32; 4]> = focusables.iter().map(|f| f.1).collect();
                    let dir = if down {
                        gamepad::Button::DPadDown
                    } else {
                        gamepad::Button::DPadUp
                    };
                    let step = gamepad::focus_step_strict(from, dir, &rects)
                        .or_else(|| gamepad::focus_step_vague(from, dir, &rects));
                    if let Some(next_idx) = step {
                        let (next_id, rect, in_list) = &focusables[next_idx];
                        self.focus = Some(next_id.clone());
                        self.can_change_value = false;
                        self.sync_main_search_focus();
                        if *in_list {
                            if rect[1] < top {
                                self.scroll -= (top - rect[1]) + 4.0;
                            } else if rect[1] + rect[3] > bottom {
                                self.scroll += (rect[1] + rect[3] - bottom) + 4.0;
                            }
                            self.clamp_scroll(top, bottom, content);
                        }
                    } else {
                        // Off the edge of visible rows: scroll the list
                        self.scroll += if down { 18.0 } else { -18.0 };
                        self.clamp_scroll(top, bottom, content);
                    }
                }
            } else {
                self.focus = Some(focusables[0].0.clone());
                self.can_change_value = false;
                self.sync_main_search_focus();
            }
            return Vec::new();
        }

        // 4. Enter / Space selection keys
        if matches!(key, K::Enter | K::NumpadEnter | K::Space) {
            if self.page() == Page::Main
                && let Some(focused) = self.focus.as_ref()
                && !focusables.iter().any(|(id, ..)| id == focused)
            {
                self.focus = None;
                self.can_change_value = false;
                self.sync_main_search_focus();
                return Vec::new();
            }
            match &self.focus {
                Some(FocusId::MainOption(opt)) => {
                    let opt = *opt;
                    return match opt.kind(s) {
                        Kind::Slider(_) => {
                            self.can_change_value = !self.can_change_value;
                            Vec::new()
                        }
                        Kind::Cycle => {
                            let mut events = vec![Event::ButtonClick];
                            events.extend(self.cycle_option(s, opt, shift, self.framebuffer));
                            events
                        }
                    };
                }
                Some(FocusId::Slider(_)) => {
                    self.can_change_value = !self.can_change_value;
                    return Vec::new();
                }
                Some(FocusId::Cycle(opt)) => {
                    let mut events = vec![Event::ButtonClick];
                    events.extend(self.cycle_option(s, *opt, shift, self.framebuffer));
                    return events;
                }
                Some(FocusId::Act(act)) => {
                    let act = act.clone();
                    if act == Act::ResetMainSection && !main_section_changed(self.main_section, s) {
                        self.focus = None;
                        self.can_change_value = false;
                        return Vec::new();
                    }
                    let mut events = vec![Event::ButtonClick];
                    match act {
                        Act::SelectMainSection(section) => self.select_main_section(section),
                        Act::ResetMainSection => {
                            reset_main_section(self.main_section, s, self.framebuffer);
                            self.focus = Some(FocusId::Act(Act::Done));
                            self.can_change_value = false;
                            events.push(Event::Changed);
                        }
                        Act::Push(p) => {
                            self.focus = None;
                            self.can_change_value = false;
                            if p == Page::ShaderPacks {
                                events.push(Event::ListShaderPacks);
                            }
                            self.push(p);
                        }
                        Act::Done => {
                            self.focus = None;
                            self.can_change_value = false;
                            events.extend(self.back(s));
                        }
                        Act::Cycle(opt) => {
                            events.extend(self.cycle_option(s, opt, shift, self.framebuffer));
                        }
                        Act::CosmeticCycle(_)
                        | Act::CosmeticToggle(_)
                        | Act::CosmeticPalette
                        | Act::CosmeticApplyCollection
                        | Act::CosmeticApplyLoadout
                        | Act::CosmeticSaveLoadout => {
                            if apply_cosmetic_action(&act, s) {
                                events.push(Event::Changed);
                            }
                        }
                        Act::Extra(item) => {
                            if let Some(name) = item.key_name() {
                                self.selected_key = Some(name);
                            } else {
                                item.cycle(&mut s.extras, shift);
                                events.push(Event::Changed);
                            }
                        }
                        Act::Key(name) => self.selected_key = Some(name),
                        Act::ResetKey(name) => {
                            s.keys.set(name, KeyBinds::default_of(name));
                            events.push(Event::Changed);
                        }
                        Act::ResetKeys => {
                            s.keys.reset_all();
                            events.push(Event::Changed);
                        }
                        Act::PadKey(action) => self.selected_pad_action = Some(action),
                        Act::ResetPadKey(action) => {
                            s.controller
                                .bind(action, gamepad::PadSettings::default_of(action));
                            events.push(Event::Changed);
                        }
                        Act::ResetPadKeys => {
                            s.controller.reset_bindings();
                            events.push(Event::Changed);
                        }
                        Act::ToggleMod(i) => {
                            s.mods.toggle(i);
                            events.push(Event::Changed);
                        }
                        Act::ModSettings(i) => {
                            self.focus = None;
                            self.can_change_value = false;
                            if s.mods.installed.get(i).is_some_and(|m| m.native.is_some()) {
                                self.push(Page::NativeMod(i));
                                events.push(Event::NativeSettings(i));
                            } else {
                                events.push(Event::ModSettings(i));
                            }
                        }
                        Act::NativeKey(i, k) => {
                            self.selected_key = Some(NATIVE_KEY);
                            self.selected_native_key = Some((i, k));
                        }
                        Act::NativeButton(i, b) => events.push(Event::NativeButton(i, b)),
                        Act::OpenModFolder => events.push(Event::OpenModFolder),
                        Act::PickShaderPack(i) => {
                            if let Some(pack) = s.shader_packs.get(i) {
                                s.horizon.shader_pack = if s.horizon.shader_pack == pack.file {
                                    String::new()
                                } else {
                                    pack.file.clone()
                                };
                                events.push(Event::ShaderPack);
                            }
                        }
                        Act::OpenShaderPackFolder => events.push(Event::OpenShaderPackFolder),
                        // The shader options page's buttons, as a click does them.
                        Act::ShaderOptions => {
                            self.focus = None;
                            self.can_change_value = false;
                            s.shader_options = None;
                            self.push(Page::ShaderOptions);
                            events.push(Event::OpenShaderOptions);
                        }
                        Act::ShaderOption(name) => {
                            if let Some(options) = &mut s.shader_options {
                                if shift {
                                    options.reset_option(&name);
                                } else {
                                    options.cycle(&name, false);
                                }
                            }
                        }
                        Act::ShaderScreen(screen) => {
                            if let Some(options) = &mut s.shader_options {
                                self.focus = None;
                                options.path.push(screen);
                                self.scroll = 0.0;
                            }
                        }
                        Act::ShaderProfile => {
                            if let Some(options) = &mut s.shader_options {
                                options.next_profile();
                            }
                        }
                        Act::ShaderReset => {
                            if let Some(options) = &mut s.shader_options {
                                options.reset();
                            }
                        }
                        Act::NativePackOptions(i) => {
                            self.push(Page::NativePackOptions(i, 0));
                        }
                        Act::NativePackOption(pack, option) => {
                            if let Some(entry) = s.shader_packs.get_mut(pack)
                                && entry.step_option(option, false, shift)
                            {
                                events.push(Event::NativePackOptions(pack));
                            }
                        }
                        Act::NativePackReset(pack) => {
                            if let Some(entry) = s.shader_packs.get_mut(pack) {
                                entry.reset_options();
                                events.push(Event::NativePackOptions(pack));
                            }
                        }
                        Act::KeyboardProfile => {
                            s.keypad.enabled = !s.keypad.enabled;
                            self.scroll = 0.0;
                            self.selected_key = None;
                            events.push(Event::Changed);
                        }
                        #[cfg(target_os = "android")]
                        Act::TouchControls => events.push(Event::TouchControls),
                        Act::Credits => events.push(Event::Credits),
                        Act::CopyAgentDetails => events.push(Event::CopyAgentDetails),
                        Act::None => {}
                    }
                    return events;
                }
                Some(FocusId::Lang(code)) => {
                    let mut events = vec![Event::ButtonClick];
                    if self.language_choice.as_deref() == Some(code.as_str()) {
                        events.extend(self.back(s));
                    } else {
                        self.language_choice = Some(code.clone());
                    }
                    return events;
                }
                _ => {}
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessibility_sliders_and_toggles_survive_options_round_trip() {
        let mut s = Settings::default();
        for opt in [
            Opt::FovEffects,
            Opt::DarknessPulsing,
            Opt::DamageTilt,
            Opt::PanoramaSpeed,
        ] {
            for position in [0.0, 0.5, 1.0] {
                opt.set_slider(&mut s, position);
                let loaded = Settings::parse(&s.serialize());
                assert_eq!(opt.slider_position(&loaded), Some(position));
                let expected = if matches!(opt, Opt::FovEffects | Opt::DarknessPulsing) {
                    f64::from(position).powi(2)
                } else {
                    f64::from(position)
                };
                assert_eq!(loaded.file.double(opt.file_key().unwrap()), expected);
            }
        }
        assert!(Opt::MonochromeLogo.available());
        for opt in [
            Opt::TextBackground,
            Opt::HideLightningFlashes,
            Opt::HideSplashTexts,
            Opt::MonochromeLogo,
        ] {
            let key = opt.file_key().unwrap();
            let before = s.file.bool(key);
            opt.cycle(&mut s, false, [854, 480]);
            assert_eq!(Settings::parse(&s.serialize()).file.bool(key), !before);
        }
        Opt::TextBackground.cycle(&mut s, false, [854, 480]);
        let chat_only = s.text_background(0.0);
        Opt::TextBackground.cycle(&mut s, false, [854, 480]);
        assert_ne!(s.text_background(0.0), chat_only);
    }

    #[test]
    fn mouse_settings_match_java_26_3_option_order() {
        let mut ui = OptionsUi::default();
        ui.show(Page::Mouse);
        let mut options = Vec::new();
        for row in ui.list_rows(&Settings::default()) {
            if let Row::Pair(a, b) = row {
                options.push(a);
                if let Some(b) = b {
                    options.push(b);
                }
            }
        }
        assert_eq!(
            options,
            vec![
                Opt::Sensitivity,
                Opt::WheelSensitivity,
                Opt::DiscreteScroll,
                Opt::InvertX,
                Opt::InvertY,
                Opt::AllowCursorChanges,
            ]
        );
    }

    #[test]
    fn mouse_settings_round_trip_with_java_defaults() {
        let mut settings = Settings::default();
        assert!(!settings.invert_x);
        assert!(settings.allow_cursor_changes);
        Opt::InvertX.cycle(&mut settings, false, [854, 480]);
        Opt::AllowCursorChanges.cycle(&mut settings, false, [854, 480]);
        let loaded = Settings::parse(&settings.serialize());
        assert!(loaded.invert_x);
        assert!(!loaded.allow_cursor_changes);
        assert!(!loaded.file.bool("allowCursorChanges"));
    }

    #[test]
    fn accessibility_has_all_options_and_disabled_placeholders() {
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Accessibility);
        let (widgets, _, _, _) = ui.layout(&s, 480.0, 1200.0);
        let options: Vec<_> = widgets
            .iter()
            .filter_map(|w| match w.kind {
                WKind::Button {
                    act: Act::Cycle(opt),
                    ..
                }
                | WKind::Slider { opt, .. } => Some(opt),
                _ => None,
            })
            .collect();
        assert_eq!(options, ACCESSIBILITY_OPTIONS);
        for &opt in ACCESSIBILITY_OPTIONS {
            let widget = widgets
                .iter()
                .find(|w| match w.kind {
                    WKind::Button {
                        act: Act::Cycle(o), ..
                    }
                    | WKind::Slider { opt: o, .. } => o == opt,
                    _ => false,
                })
                .expect("every accessibility option has a control");
            if !opt.available() {
                assert!(matches!(widget.kind, WKind::Button { active: false, .. }));
                let before = s.serialize();
                opt.cycle(&mut s, false, [854, 480]);
                opt.set_slider(&mut s, 0.0);
                assert_eq!(s.serialize(), before);
            }
        }
        assert!(widgets.iter().any(|w| matches!(
            w.kind,
            WKind::Button {
                act: Act::Push(Page::Controls),
                active: true,
                ..
            }
        )));
    }

    #[test]
    fn the_narrator_option_cycles_its_four_statuses_and_announces_them() {
        use horizon_narrator::Status;
        let mut s = Settings::default();
        for want in [Status::All, Status::Chat, Status::System, Status::Off] {
            Opt::Narrator.cycle(&mut s, false, [854, 480]);
            assert_eq!(s.narrator(), want);
        }
        Opt::Narrator.cycle(&mut s, true, [854, 480]);
        assert_eq!(s.narrator(), Status::System);
        let mut ui = OptionsUi::default();
        assert_eq!(
            ui.cycle_option(&mut s, Opt::Narrator, false, [854, 480]),
            [Event::Changed, Event::Narrator]
        );
        assert_eq!(
            ui.cycle_option(&mut s, Opt::NarratorHotkey, false, [854, 480]),
            [Event::Changed]
        );
        assert!(!s.file.bool("narratorHotkey"));
    }

    #[test]
    fn without_speech_the_narrator_button_is_inactive_and_not_available() {
        // Tests never open the narrator: text2speech's Narrator.EMPTY.
        let s = Settings::default();
        let widget = option_widget(&s, Opt::Narrator, 0.0, 0.0, 150.0);
        assert!(matches!(widget.kind, WKind::Button { active: false, .. }));
        assert_eq!(
            Opt::Narrator.value_text(&s).plain(),
            tr("options.narrator.notavailable").plain()
        );
        let hotkey = option_widget(&s, Opt::NarratorHotkey, 0.0, 0.0, 150.0);
        assert!(matches!(hotkey.kind, WKind::Button { active: true, .. }));
    }

    #[test]
    fn chat_settings_show_the_narrator_where_vanilla_does() {
        let mut ui = OptionsUi::default();
        ui.show(Page::Chat);
        let options: Vec<Opt> = ui
            .list_rows(&Settings::default())
            .into_iter()
            .flat_map(|row| match row {
                Row::Big(opt) => vec![opt],
                Row::Pair(a, b) => std::iter::once(a).chain(b).collect(),
                _ => Vec::new(),
            })
            .collect();
        let at = options.iter().position(|o| *o == Opt::Narrator).unwrap();
        assert_eq!(options[at - 1], Opt::ChatHeightUnfocused);
        assert_eq!(options[at + 1], Opt::AutoSuggestions);
    }

    #[test]
    fn controls_match_java_26_3_option_order() {
        let mut ui = OptionsUi::default();
        ui.show(Page::Controls);
        let options =
            ui.list_rows(&Settings::default())
                .into_iter()
                .fold(Vec::new(), |mut options, row| {
                    match row {
                        Row::Big(opt) => options.push(opt),
                        Row::Pair(a, b) => {
                            options.push(a);
                            options.extend(b);
                        }
                        _ => {}
                    }
                    options
                });
        assert_eq!(options, vanilla_control_options());
    }

    #[test]
    fn sprint_window_and_new_control_switches_round_trip() {
        let mut settings = Settings::default();
        set_slider(Opt::SprintWindow, &mut settings, 0.5);
        settings.operator_items_tab = true;
        settings.quit_shortcuts = false;
        settings.ctrl_click_emulates_right_click = true;
        settings.toggle_attack = true;
        settings.toggle_use = true;
        let loaded = Settings::parse(&settings.serialize());
        assert_eq!(loaded.sprint_window, 5);
        assert!(loaded.operator_items_tab);
        assert!(!loaded.quit_shortcuts);
        assert!(loaded.ctrl_click_emulates_right_click);
        assert!(loaded.toggle_attack && loaded.toggle_use);
    }

    #[test]
    fn quit_shortcuts_option_can_be_switched() {
        assert!(Opt::QuitShortcuts.available());
        let s = Settings::default();
        assert_eq!(Opt::QuitShortcuts.caption(), "options.quitShortcuts");
        assert_eq!(
            Opt::QuitShortcuts.tooltip_key(&s),
            "options.quitShortcuts.tooltip"
        );
    }

    #[test]
    fn operator_items_tab_option_can_be_switched() {
        // The creative screen reads it (CreativeModeInventoryScreen.hasPermissions).
        assert!(Opt::OperatorItemsTab.available());
        let mut s = Settings::default();
        assert!(!s.operator_items_tab);
        Opt::OperatorItemsTab.cycle(&mut s, false, [854, 480]);
        assert!(s.operator_items_tab);
    }

    #[test]
    fn render_distance_slider_round_trips_through_extended_options_range() {
        let mut s = Settings::default();
        for (position, distance) in [(0.0, 2), (0.5, 65), (1.0, 128)] {
            set_slider(Opt::RenderDistance, &mut s, position);
            assert_eq!(s.render_distance, distance);
            let reloaded = Settings::parse(&s.serialize());
            assert_eq!(reloaded.render_distance, distance);
            assert_eq!(
                Opt::RenderDistance.slider_position(&reloaded),
                Some(position)
            );
        }
        let mut file = crate::options_file::OptionsFile::default();
        file.set_text("renderDistance", "128").unwrap();
        assert!(file.set_text("renderDistance", "129").is_err());
        assert!(file.set_text("renderDistance", "1").is_err());
        assert_eq!(file.int("renderDistance"), 128);
    }
    fn atlas() -> HudAtlas {
        HudAtlas::build(std::path::Path::new("/nonexistent/horizon-test-assets")).unwrap()
    }

    #[test]
    fn a_horizon_packs_options_step_both_ways_from_the_picked_packs_button() {
        let atlas = atlas();
        let size = (960.0, 540.0);
        let mut s = Settings::default();
        s.horizon.shader_pack = "p".into();
        s.shader_packs = vec![crate::shader_pack_list::Entry {
            file: "p".into(),
            title: "P".into(),
            kind: crate::shader_pack_list::Kind::Horizon,
            options: vec![horizon_shader_api::PackOption {
                id: "a".into(),
                name: "A".into(),
                description: String::new(),
                kind: horizon_shader_api::OptionKind::Float {
                    default: 1.0,
                    min: 0.0,
                    max: 2.0,
                    step: 0.5,
                },
            }],
            values: vec![1.0],
            pages: vec![
                horizon_shader_api::OptionPage {
                    id: "main".into(),
                    name: "P".into(),
                    description: String::new(),
                    columns: 2,
                    items: vec![horizon_shader_api::PageItem::Page(1)],
                },
                horizon_shader_api::OptionPage {
                    id: "more".into(),
                    name: "More".into(),
                    description: String::new(),
                    columns: 1,
                    items: vec![horizon_shader_api::PageItem::Option(0)],
                },
            ],
        }];
        let mut ui = OptionsUi::default();
        ui.show(Page::ShaderPacks);
        let find = |ui: &mut OptionsUi, s: &Settings, want: &Act| {
            let (widgets, ..) = ui.layout(s, size.0, size.1);
            let w = widgets
                .into_iter()
                .find(|w| matches!(&w.kind, WKind::Button { act, .. } if act == want))
                .expect("button");
            (w.x + w.w / 2.0, w.y + w.h / 2.0)
        };
        let (x, y) = find(&mut ui, &s, &Act::NativePackOptions(0));
        ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false);
        assert_eq!(ui.page(), Page::NativePackOptions(0, 0));
        // The option is on the pack's second page, behind a button on its first.
        let (x, y) = find(&mut ui, &s, &Act::Push(Page::NativePackOptions(0, 1)));
        ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false);
        assert_eq!(ui.page(), Page::NativePackOptions(0, 1));
        let (x, y) = find(&mut ui, &s, &Act::NativePackOption(0, 0));
        let events = ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false);
        assert!(events.contains(&Event::NativePackOptions(0)));
        assert_eq!(s.shader_packs[0].values, [1.5]);
        ui.click(&mut s, &atlas, x, y, size, [854, 480], false, true);
        ui.click(&mut s, &atlas, x, y, size, [854, 480], false, true);
        assert_eq!(s.shader_packs[0].values, [0.5]);
        // Shift-click: the option's default.
        ui.shift = true;
        ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false);
        ui.shift = false;
        assert_eq!(s.shader_packs[0].values, [1.0]);
        ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false);
        let (x, y) = find(&mut ui, &s, &Act::NativePackReset(0));
        ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false);
        assert_eq!(s.shader_packs[0].values, [1.0]);
        ui.back(&mut s);
        assert_eq!(ui.page(), Page::NativePackOptions(0, 0));
    }

    #[test]
    fn resource_reload_error_blocks_options_until_dismissed() {
        use winit::keyboard::KeyCode;
        let atlas = atlas();
        let mut settings = Settings::default();
        let mut ui = OptionsUi {
            resource_error: Some("broken pack".into()),
            ..Default::default()
        };
        let stack = ui.stack.clone();
        assert!(
            ui.click(
                &mut settings,
                &atlas,
                10.0,
                10.0,
                (480.0, 270.0),
                [960, 540],
                false,
                false
            )
            .is_empty()
        );
        assert!(ui.resource_error.is_some());
        assert!(
            ui.key(&mut settings, &atlas, KeyCode::KeyW, None)
                .is_empty()
        );
        assert!(ui.resource_error.is_some());
        ui.key(&mut settings, &atlas, KeyCode::Escape, None);
        assert!(ui.resource_error.is_none());
        assert_eq!(ui.stack, stack);
        ui.resource_error = Some("broken pack".into());
        assert_eq!(
            ui.click(
                &mut settings,
                &atlas,
                240.0,
                250.0,
                (480.0, 270.0),
                [960, 540],
                false,
                false
            ),
            vec![Event::ButtonClick]
        );
        assert!(ui.resource_error.is_none());
    }

    #[test]
    fn volt_mods_page_toggles_mods_and_keeps_dev_and_invalid_entries_inactive() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        let size = (480.0, 240.0);
        assert!(ui.layout(&s, size.0, size.1).0.iter().any(|w| {
            matches!(
                w.kind,
                WKind::Button {
                    active: true,
                    act: Act::Push(Page::Mods),
                    ..
                }
            )
        }));
        ui.show(Page::Mods);
        let en = crate::lang::Language::load(&[], "en_us");
        assert!(
            en.get("horizon.mods.empty")
                .is_some_and(|line| line.contains(".hmod"))
        );
        let open_folder = crate::volt_pages_ui::VoltModsUi::test_open_folder_rect(size.0, size.1);
        assert_eq!(
            ui.click(
                &mut s,
                &atlas,
                open_folder[0] + 2.0,
                open_folder[1] + 2.0,
                size,
                [480, 240],
                false,
                false,
            ),
            vec![Event::ButtonClick, Event::OpenModFolder]
        );
        for (id, dev) in [("normal", false), ("dev", true), ("", false)] {
            s.mods.installed.push(crate::mod_list::Installed {
                id: id.into(),
                title: id.into(),
                description: "May show HUD panels.".into(),
                problem: id.is_empty().then(|| "Invalid package".into()),
                dev,
                has_settings: false,
                native: None,
            });
        }
        let rows = ui.volt_mods.test_row_rects(&s, size, "");
        assert_eq!(rows.len(), 3);
        for (i, (_, rect, _)) in rows.iter().enumerate() {
            let events = ui.click(
                &mut s,
                &atlas,
                rect[0] + 4.0,
                rect[1] + 4.0,
                size,
                [480, 240],
                false,
                false,
            );
            if i == 0 {
                assert!(events.contains(&Event::Changed));
                assert!(events.contains(&Event::ButtonClick));
            } else {
                assert!(events.is_empty());
            }
        }
        assert!(s.mods.is_on(0));
        assert!(s.mods.is_on(1));
        assert!(!s.mods.is_on(2));
        assert_eq!(s.mods.serialize(), "mod.normal:true\n");
        let rect = rows[0].1;
        ui.click(
            &mut s,
            &atlas,
            rect[0] + 4.0,
            rect[1] + 4.0,
            size,
            [480, 240],
            false,
            false,
        );
        assert!(!s.mods.is_on(0));
        assert!(!ui.back(&mut s).contains(&Event::Close));
        assert_eq!(ui.page(), Page::Main);
    }

    #[test]
    fn opening_a_native_mods_page_asks_the_game_for_its_labels_again() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        let size = (480.0, 240.0);
        s.mods.installed.push(crate::mod_list::Installed {
            id: "native".into(),
            title: "Native 1.0".into(),
            description: String::new(),
            problem: None,
            dev: false,
            has_settings: false,
            native: Some(crate::mod_list::NativePage {
                buttons: vec!["Setting".into()],
                ..Default::default()
            }),
        });
        ui.show(Page::Mods);
        let rows = ui.volt_mods.test_row_rects(&s, size, "");
        let settings = rows[0].2.expect("a native mod's row has a Settings button");
        let events = ui.click(
            &mut s,
            &atlas,
            settings[0] + 2.0,
            settings[1] + 2.0,
            size,
            [480, 240],
            false,
            false,
        );
        // Its labels were made with the list, maybe in another language.
        assert_eq!(events.last(), Some(&Event::NativeSettings(0)));
        assert_eq!(ui.page(), Page::NativeMod(0));
    }

    #[test]
    fn native_mod_without_settings_has_no_settings_button() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        s.mods.installed.push(crate::mod_list::Installed {
            id: "no_settings".into(),
            title: "Native 1.0".into(),
            description: String::new(),
            problem: None,
            dev: false,
            has_settings: false,
            native: Some(crate::mod_list::NativePage::default()),
        });
        ui.show(Page::Mods);
        let rows = ui.volt_mods.test_row_rects(&s, (480.0, 240.0), "");
        assert_eq!(rows.len(), 1);
        assert!(rows[0].2.is_none());
        let rect = rows[0].1;
        let events = ui.click(
            &mut s,
            &atlas,
            rect[0] + 4.0,
            rect[1] + 4.0,
            (480.0, 240.0),
            [480, 240],
            false,
            false,
        );
        assert!(events.contains(&Event::Changed));
        assert!(!s.mods.is_on(0));
        assert!(s.mods.disabled.contains("no_settings"));
    }

    #[test]
    fn main_page_draws_the_horizontal_settings_shell_with_lime_accents() {
        let atlas = atlas();
        let s = Settings::default();
        let mut ui = OptionsUi::default();
        let geometry = main_geometry(960.0, 540.0);
        assert!(geometry.has_details, "a wide settings window gets the context panel");
        let mut batch = HudBatch::new([960, 540]);
        ui.draw(&s, &mut batch, &atlas, (0.0, 0.0));
        assert!(
            batch.vertices.iter().any(|v| v.color == MAIN_ACCENT),
            "Page::Main should draw the Volt lime accent in its new shell"
        );
    }

    #[test]
    fn a_native_mods_key_shows_and_keeps_the_key_pressed() {
        // #3539: Zoom's key set to R showed another key.
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        let size = (480.0, 240.0);
        s.mods.installed.push(crate::mod_list::Installed {
            id: "zoom".into(),
            title: "Zoom 2.0.0".into(),
            description: String::new(),
            problem: None,
            dev: false,
            has_settings: false,
            native: Some(crate::mod_list::NativePage {
                keys: vec![["zoom".into(), "Zoom key".into(), "key.keyboard.z".into()]],
                buttons: Vec::new(),
            }),
        });
        ui.show(Page::NativeMod(0));
        let key_label = |ui: &mut OptionsUi, s: &Settings| {
            let (widgets, ..) = ui.layout(s, size.0, size.1);
            widgets.into_iter().find_map(|w| match w.kind {
                WKind::Button {
                    label,
                    act: Act::NativeKey(0, 0),
                    ..
                } => Some((label.plain(), w.x, w.y)),
                _ => None,
            })
        };
        let (label, x, y) = key_label(&mut ui, &s).expect("the key's row");
        assert_eq!(label, "Z");
        ui.click(
            &mut s,
            &atlas,
            x + 1.0,
            y + 1.0,
            size,
            [480, 240],
            false,
            false,
        );
        assert_eq!(
            ui.key(&mut s, &atlas, winit::keyboard::KeyCode::KeyR, Some("r")),
            vec![Event::Changed]
        );
        assert_eq!(key_label(&mut ui, &s).unwrap().0, "R");
        let saved = crate::mod_list::ModList::parse(&s.mods.serialize());
        assert_eq!(saved.keys_of("zoom"), vec![("zoom", "key.keyboard.r")]);
    }

    fn mode(width: i32, rate: f32) -> crate::window::VideoMode {
        crate::window::VideoMode {
            width,
            height: width * 9 / 16,
            red_bits: 8,
            green_bits: 8,
            blue_bits: 8,
            refresh_rate: rate,
        }
    }

    #[test]
    fn video_page_lists_vanilla_display_and_quality_options_in_order() {
        use crate::graphics_ui::{H, Item};
        use crate::volt_video_ui::{VideoRow, VoltTab, tab_rows};
        let collect = |tab: VoltTab| -> Vec<Item> {
            tab_rows(tab)
                .into_iter()
                .filter_map(|r| match r {
                    VideoRow::Entry(e) => Some(e.item),
                    VideoRow::Header(_) => None,
                })
                .collect()
        };
        let general = collect(VoltTab::General);
        assert_eq!(
            &general[..7],
            [
                Item::Horizon(H::Preset),
                Item::Vanilla(Opt::RenderDistance),
                Item::Vanilla(Opt::SimulationDistance),
                Item::Horizon(H::ResolutionScale),
                Item::Vanilla(Opt::GuiScale),
                Item::Vanilla(Opt::Fov),
                Item::Vanilla(Opt::MaxFps),
            ]
        );
        let quality = collect(VoltTab::Quality);
        let at_q = |o| quality.iter().position(|x| *x == Item::Vanilla(o)).unwrap();
        assert!(at_q(Opt::TextureFiltering) < at_q(Opt::MaxAnisotropy));
        assert!(at_q(Opt::Clouds) < at_q(Opt::CloudRange));
        assert!(at_q(Opt::WeatherRadius) < at_q(Opt::Particles));
    }

    #[test]
    fn exclusive_fullscreen_mode_picks_a_monitor_mode_or_the_current_one() {
        let mut s = Settings::default();
        // No monitor mode: the slider changes nothing.
        Opt::ExclusiveMode.set_slider(&mut s, 1.0);
        assert_eq!(s.file.fullscreen_resolution, None);
        s.video_modes = vec![mode(1280, 60.0), mode(1920, 144.0), mode(2560, 59.94)];
        assert_eq!(s.video_mode_index(), -1);
        // IntRange(-1, 2): the slider's thirds are -1, 0, 1, 2.
        Opt::ExclusiveMode.set_slider(&mut s, 2.0 / 3.0);
        assert_eq!(s.video_mode_index(), 1);
        assert_eq!(Opt::ExclusiveMode.slider_position(&s), Some(2.0 / 3.0));
        Opt::ExclusiveMode.set_slider(&mut s, 1.0);
        assert_eq!(s.video_mode_index(), 2);
        Opt::ExclusiveMode.set_slider(&mut s, 0.0);
        assert_eq!(s.file.fullscreen_resolution, None);
    }

    #[test]
    fn exclusive_fullscreen_and_its_tooltips_follow_the_option() {
        let mut s = Settings::default();
        assert!(!s.file.bool("exclusiveFullscreen"));
        assert_eq!(
            Opt::ExclusiveFullscreen.tooltip_key(&s),
            "options.exclusiveFullscreen.off.tooltip"
        );
        Opt::ExclusiveFullscreen.cycle(&mut s, false, [854, 480]);
        assert!(s.file.bool("exclusiveFullscreen"));
        assert_eq!(
            Opt::ExclusiveFullscreen.tooltip_key(&s),
            "options.exclusiveFullscreen.on.tooltip"
        );
        // The mode row's own tooltip says it only matters with Exclusive Fullscreen.
        assert_eq!(
            Opt::ExclusiveMode.tooltip_key(&s),
            "options.fullscreen.exclusive.mode.tooltip"
        );
    }

    #[test]
    fn the_graphics_api_option_cycles_default_opengl_vulkan_and_asks_for_a_restart() {
        use crate::graphics::GraphicsApi;
        let mut s = Settings::default();
        s.startup_api = s.horizon.api;
        let offered = GraphicsApi::choices();
        let mut seen = vec![s.horizon.api];
        for _ in 1..offered.len() {
            Opt::GraphicsBackend.cycle(&mut s, false, [854, 480]);
            seen.push(s.horizon.api);
        }
        // Dx12 is Horizon's own Graphics page's; this option has the three of vanilla.
        assert!(!seen.contains(&GraphicsApi::Dx12));
        assert_eq!(seen[0], GraphicsApi::Auto);
        if offered.len() == 3 {
            assert_eq!(seen[1..], [GraphicsApi::OpenGl, GraphicsApi::Vulkan]);
            assert_eq!(s.file.name("preferredGraphicsBackend"), "vulkan");
            Opt::GraphicsBackend.cycle(&mut s, false, [854, 480]);
            assert_eq!(s.horizon.api, GraphicsApi::Auto);
            assert_eq!(s.file.name("preferredGraphicsBackend"), "default");
        }
    }

    #[test]
    fn texture_filtering_rows_exist_and_the_presets_set_them() {
        let mut s = Settings::default();
        for (preset, bit, filtering) in [("fast", 1, 0), ("fancy", 1, 1), ("fabulous", 2, 2)] {
            s.graphics_preset = preset.into();
            apply_preset(&mut s);
            assert_eq!(s.file.int("maxAnisotropyBit"), bit, "{preset}");
            assert_eq!(s.file.int("textureFiltering"), filtering, "{preset}");
        }
        assert!(Opt::TextureFiltering.available());
        assert!(Opt::MaxAnisotropy.available());
        // The anisotropy slider only works with Anisotropic filtering (VideoSettingsScreen.tick).
        let grey = |s: &Settings| {
            matches!(
                option_widget(s, Opt::MaxAnisotropy, 0.0, 0.0, 150.0).kind,
                WKind::Button { active: false, .. }
            )
        };
        s.file
            .set("textureFiltering", crate::options_file::V::Int(1));
        assert!(grey(&s));
        s.file
            .set("textureFiltering", crate::options_file::V::Int(2));
        assert!(!grey(&s));
    }

    #[test]
    #[ignore = "requires prepared language data in HORIZON_TEST_RESOURCES; run alone"]
    fn the_new_video_options_read_as_vanilla_words_them() {
        use crate::graphics::GraphicsApi;
        let root = std::path::PathBuf::from(
            std::env::var_os("HORIZON_TEST_RESOURCES").expect("HORIZON_TEST_RESOURCES"),
        );
        lang::set(lang::Language::load(&[&root], "en_us"));
        let mut s = Settings::default();
        assert_eq!(Opt::ExclusiveMode.label(&s).plain(), "Setting unavailable");
        s.video_modes = vec![mode(1280, 60.0), mode(1920, 144.0), mode(2560, 59.94)];
        assert_eq!(
            Opt::ExclusiveMode.label(&s).plain(),
            "Exclusive Fullscreen Mode: Current"
        );
        Opt::ExclusiveMode.set_slider(&mut s, 2.0 / 3.0);
        assert_eq!(
            Opt::ExclusiveMode.label(&s).plain(),
            "Exclusive Fullscreen Mode: 1920x1080@144 (24bit)"
        );
        Opt::ExclusiveMode.set_slider(&mut s, 1.0);
        assert_eq!(
            Opt::ExclusiveMode.label(&s).plain(),
            "Exclusive Fullscreen Mode: 2560x1440@59.94 (24bit)"
        );
        s.horizon.api = GraphicsApi::Vulkan;
        assert_eq!(
            Opt::GraphicsBackend.label(&s).plain(),
            "Graphics API: Prefer Vulkan (Experimental)"
        );
        assert!(
            graphics_api_tooltip(&s)
                .plain()
                .starts_with("Requires a game restart to take effect.\n\n")
        );
        s.startup_api = GraphicsApi::Vulkan;
        assert!(
            graphics_api_tooltip(&s)
                .plain()
                .starts_with("Which graphics API")
        );
        s.file
            .set("maxAnisotropyBit", crate::options_file::V::Int(2));
        s.file
            .set("textureFiltering", crate::options_file::V::Int(2));
        assert_eq!(
            Opt::MaxAnisotropy.label(&s).plain(),
            "Anisotropic Filtering: 4x"
        );
        assert_eq!(
            Opt::TextureFiltering.label(&s).plain(),
            "Texture Filtering: Anisotropic"
        );
    }

    #[test]
    fn option_tooltip_keys_follow_value_dependent_descriptions() {
        let mut s = Settings::default();
        assert_eq!(
            Opt::InactivityFps.tooltip_key(&s),
            "options.inactivityFpsLimit.afk.tooltip"
        );
        s.inactivity_fps_limit = "minimized".into();
        assert_eq!(
            Opt::InactivityFps.tooltip_key(&s),
            "options.inactivityFpsLimit.minimized.tooltip"
        );
        for (value, name) in ["none", "byPlayer", "nearby"].iter().enumerate() {
            s.prioritize_chunk_updates = value as u8;
            assert_eq!(
                Opt::ChunkBuilder.tooltip_key(&s),
                format!("options.prioritizeChunkUpdates.{name}.tooltip")
            );
        }
        assert_eq!(
            Opt::MenuBlur.tooltip_key(&s),
            "options.accessibility.menu_background_blurriness.tooltip"
        );
    }

    #[test]
    #[ignore = "requires prepared language data in HORIZON_TEST_RESOURCES; run alone"]
    fn classic_hover_draws_the_selected_options_wrapped_tooltip() {
        use crate::graphics_ui::Item;
        let root = std::path::PathBuf::from(
            std::env::var_os("HORIZON_TEST_RESOURCES").expect("HORIZON_TEST_RESOURCES"),
        );
        lang::set(lang::Language::load(&[&root], "en_us"));
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Video);
        for mode in ["afk", "minimized"] {
            s.inactivity_fps_limit = mode.into();
            let size = (480.0, 480.0);
            let (rect, _) = ui
                .volt_video
                .test_row_rect(&s, size, "", Item::Vanilla(Opt::InactivityFps))
                .unwrap();
            let cursor = (rect[0] + 4.0, rect[1] + 4.0);
            let mut actual = HudBatch::new([480, 480]);
            ui.draw(&s, &mut actual, &atlas, cursor);
            assert!(!actual.vertices.is_empty());
            assert_eq!(
                ui.volt_video.inspected,
                Some(Item::Vanilla(Opt::InactivityFps))
            );
        }
    }

    #[test]
    fn classic_video_search_keeps_only_headings_with_matching_options() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Video);
        let size = (480.0, 320.0);
        ui.settings_search.set_value("render distance");
        assert!(
            ui.volt_video
                .test_row_rect(
                    &s,
                    size,
                    &ui.settings_search.value,
                    crate::graphics_ui::Item::Vanilla(Opt::RenderDistance)
                )
                .is_some()
        );
        assert!(
            ui.volt_video
                .test_row_rect(
                    &s,
                    size,
                    &ui.settings_search.value,
                    crate::graphics_ui::Item::Vanilla(Opt::Autosave)
                )
                .is_none()
        );
        // Cross-tab search finds options on Quality/Advanced/HDR too.
        ui.settings_search.set_value("autosave");
        assert!(
            ui.volt_video
                .test_row_rect(
                    &s,
                    size,
                    &ui.settings_search.value,
                    crate::graphics_ui::Item::Vanilla(Opt::Autosave)
                )
                .is_some()
        );
        let mut batch = HudBatch::new([480, 320]);
        ui.draw(&s, &mut batch, &atlas, (0.0, 0.0));
        assert!(!batch.vertices.is_empty());
        ui.settings_search.set_value("no matching video setting");
        assert!(
            ui.volt_video
                .test_row_rect(
                    &s,
                    size,
                    &ui.settings_search.value,
                    crate::graphics_ui::Item::Vanilla(Opt::RenderDistance)
                )
                .is_none()
        );
        ui.settings_search.set_value("");
        assert_eq!(s.render_distance, Settings::default().render_distance);
    }

    #[test]
    fn classic_search_emits_each_matching_heading_once_in_section_order() {
        let mut ui = OptionsUi::default();
        ui.settings_search
            .set_value(&lang::get(Opt::Fullscreen.caption()));
        let rows = ui.filter_option_rows(vec![
            Row::Header("empty"),
            Row::Header("display"),
            Row::Pair(Opt::Fullscreen, Some(Opt::Fullscreen)),
            Row::Big(Opt::Fullscreen),
            Row::Header("quality"),
            Row::Big(Opt::Fullscreen),
            Row::Header("trailing empty"),
        ]);
        assert!(matches!(
            rows.as_slice(),
            [
                Row::Header("display"),
                Row::Pair(Opt::Fullscreen, Some(Opt::Fullscreen)),
                Row::Big(Opt::Fullscreen),
                Row::Header("quality"),
                Row::Big(Opt::Fullscreen),
            ]
        ));
    }

    #[test]
    fn classic_video_gui_scale_cycles_on_press_without_dragging() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Video);
        let size = (480.0, 480.0);
        let (rect, ctrl) = ui
            .volt_video
            .test_row_rect(&s, size, "", crate::graphics_ui::Item::Vanilla(Opt::GuiScale))
            .expect("GUI Scale must be present on General tab");
        // Click the right half of the `< Auto >` control to cycle forward.
        let (x, y) = (ctrl[0] + ctrl[2] - 8.0, rect[1] + 6.0);
        assert!(Opt::GuiScale.slider_position(&s).is_none());
        for expected in [1, 2, 0] {
            assert_eq!(
                ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false),
                vec![Event::ButtonClick, Event::Changed]
            );
            assert_eq!(s.gui_scale, expected);
            assert!(
                ui.click(&mut s, &atlas, x + 100.0, y, size, [854, 480], true, false)
                    .is_empty()
            );
            assert_eq!(s.gui_scale, expected);
            assert!(ui.release().is_empty());
        }
        // Right-clicking cycles backward (0 -> 2).
        assert_eq!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], false, true),
            vec![Event::ButtonClick, Event::Changed]
        );
        assert_eq!(s.gui_scale, 2);
    }

    #[test]
    fn cosmetics_controls_are_local_cyclable_and_support_loadouts() {
        use CosmeticCategory as Category;
        use CosmeticToggle as Toggle;
        let atlas = atlas();
        let size = (854.0, 1200.0);
        let mut settings = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Cosmetics);
        let click_act = |ui: &mut OptionsUi, settings: &mut Settings, act: Act| {
            let (widgets, _, _, _) = ui.layout(settings, size.0, size.1);
            let widget = widgets
                .iter()
                .find(|w| matches!(&w.kind, WKind::Button { act: a, active: true, .. } if *a == act))
                .expect("cosmetics control is visible");
            ui.click(
                settings,
                &atlas,
                widget.x + 2.0,
                widget.y + 2.0,
                size,
                [1708, 2400],
                false,
                false,
            )
        };
        assert_eq!(ui.page(), Page::Cosmetics);
        assert_eq!(
            click_act(&mut ui, &mut settings, Act::CosmeticCycle(Category::Wings)),
            vec![Event::ButtonClick, Event::Changed]
        );
        assert_eq!(settings.cosmetics.selection(Category::Wings), 1);
        assert_eq!(
            click_act(&mut ui, &mut settings, Act::CosmeticToggle(Toggle::Enabled)),
            vec![Event::ButtonClick, Event::Changed]
        );
        assert!(!settings.cosmetics.enabled);
        click_act(&mut ui, &mut settings, Act::CosmeticToggle(Toggle::Enabled));
        click_act(&mut ui, &mut settings, Act::CosmeticCycle(Category::Collections));
        assert_eq!(settings.cosmetics.selection(Category::Collections), 1);
        click_act(&mut ui, &mut settings, Act::CosmeticApplyCollection);
        assert_eq!(settings.cosmetics.selection(Category::Wings), 2);
        click_act(&mut ui, &mut settings, Act::CosmeticCycle(Category::LoadoutPresets));
        assert_eq!(settings.cosmetics.active_loadout(), 1);
        click_act(&mut ui, &mut settings, Act::CosmeticSaveLoadout);
        click_act(&mut ui, &mut settings, Act::CosmeticCycle(Category::Wings));
        assert_eq!(settings.cosmetics.selection(Category::Wings), 0);
        click_act(&mut ui, &mut settings, Act::CosmeticApplyLoadout);
        assert_eq!(settings.cosmetics.selection(Category::Wings), 2);
    }

    #[test]
    fn extras_from_horizon_settings_edit_shared_settings_and_return() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        let size = (480.0, 480.0);
        let click = |ui: &mut OptionsUi, s: &mut Settings, act: Act| {
            let (widgets, _, _, _) = ui.layout(s, size.0, size.1);
            let widget = widgets
                .iter()
                .find(
                    |w| matches!(&w.kind, WKind::Button { act: a, active: true, .. } if *a == act),
                )
                .unwrap();
            ui.click(
                s,
                &atlas,
                widget.x + 1.0,
                widget.y + 1.0,
                size,
                [960, 960],
                false,
                false,
            )
        };
        assert_eq!(
            click(&mut ui, &mut s, Act::Push(Page::Horizon)),
            vec![Event::ButtonClick]
        );
        assert_eq!(ui.page(), Page::Horizon);
        let extras_rect = ui
            .volt_horizon
            .test_row_rect(
                &s,
                size,
                "",
                crate::volt_pages_ui::HorizonItem::OpenPage(Page::Extras),
            )
            .expect("VoltHorizonUi has Extras row");
        assert_eq!(
            ui.click(
                &mut s,
                &atlas,
                extras_rect[0] + 4.0,
                extras_rect[1] + 4.0,
                size,
                [960, 960],
                false,
                false,
            ),
            vec![Event::ButtonClick]
        );
        assert_eq!(ui.page(), Page::Extras);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        assert_eq!(
            widgets
                .iter()
                .filter(|w| matches!(
                    w.kind,
                    WKind::Button {
                        act: Act::Extra(_),
                        ..
                    }
                ))
                .count(),
            crate::extras::rows().iter().filter(|r| r.is_ok()).count()
        );
        assert_eq!(
            click(&mut ui, &mut s, Act::Extra(crate::extras::Item::Sort)),
            vec![Event::ButtonClick, Event::Changed]
        );
        assert!(s.extras.sort);
        assert_eq!(
            click(&mut ui, &mut s, Act::Extra(crate::extras::Item::SortKey)),
            vec![Event::ButtonClick]
        );
        assert_eq!(ui.selected_key, Some(crate::extras::SORT_KEY));
        assert_eq!(
            ui.key(&mut s, &atlas, winit::keyboard::KeyCode::KeyC, None),
            vec![Event::Changed]
        );
        assert_eq!(s.extras.sort_key, "key.keyboard.c");
        assert_eq!(
            crate::extras::Extras::parse(&s.extras.serialize()),
            s.extras
        );
        // In a window too short for the page, the wheel scrolls to its end.
        let short = (480.0, 180.0);
        ui.scroll(&s, short, -1000.0);
        let (_, top, bottom, content) = ui.layout(&s, short.0, short.1);
        assert!(content > bottom - top);
        assert_eq!(ui.scroll, content - (bottom - top));
        assert_eq!(
            ui.key(&mut s, &atlas, winit::keyboard::KeyCode::Escape, None),
            vec![Event::Changed]
        );
        assert_eq!(ui.page(), Page::Horizon);
    }

    #[test]
    fn classic_graphics_presets_set_the_distances() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Video);
        ui.volt_video.select_tab(crate::volt_video_ui::VoltTab::Advanced);
        let size = (480.0, 480.0);
        let (rect, ctrl) = ui
            .volt_video
            .test_row_rect(&s, size, "", crate::graphics_ui::Item::Vanilla(Opt::Preset))
            .expect("the vanilla Graphics preset slider is in Advanced tab");
        let y = rect[1] + 8.0;
        let track_x = ctrl[0] + 6.0;
        let track_w = ctrl[2] - 12.0;
        let mut seen = Vec::new();
        ui.click(
            &mut s,
            &atlas,
            track_x,
            y,
            size,
            [854, 480],
            false,
            false,
        );
        for step in 0..=20 {
            let x = track_x + track_w * step as f32 / 20.0;
            ui.click(&mut s, &atlas, x, y, size, [854, 480], true, false);
            seen.push((
                s.graphics_preset.clone(),
                s.render_distance,
                s.simulation_distance,
                s.cloud_range,
            ));
        }
        ui.release();
        for expected in [
            ("fast", 8, 6, 32),
            ("fancy", 16, 12, 64),
            ("fabulous", 32, 12, 128),
        ] {
            assert!(
                seen.iter()
                    .any(|(p, r, d, c)| (p.as_str(), *r, *d, *c) == expected),
                "{expected:?} in {seen:?}"
            );
        }
    }

    #[test]
    fn gui_scale_cycle_handles_reverse_and_out_of_range_saved_values() {
        for (framebuffer, force_unicode, max) in [
            ([854, 480], false, 2),
            ([1920, 1080], false, 4),
            ([1280, 720], true, 4),
            ([3840, 2160], false, 9),
            ([320, 240], false, 1),
        ] {
            let mut s = Settings {
                force_unicode,
                ..Settings::default()
            };
            for expected in (0..=max).rev() {
                Opt::GuiScale.cycle(&mut s, true, framebuffer);
                assert_eq!(s.gui_scale, expected);
            }
            for expected in (1..=max).chain([0]) {
                Opt::GuiScale.cycle(&mut s, false, framebuffer);
                assert_eq!(s.gui_scale, expected);
            }
            s.gui_scale = u32::MAX;
            Opt::GuiScale.cycle(&mut s, false, framebuffer);
            assert_eq!(s.gui_scale, 0);
            s.gui_scale = u32::MAX;
            Opt::GuiScale.cycle(&mut s, true, framebuffer);
            assert_eq!(s.gui_scale, max - 1);
        }
        let mut s = Settings {
            gui_scale: 4,
            ..Settings::default()
        };
        // A resized window supplies a new maximum on the next interaction.
        Opt::GuiScale.cycle(&mut s, true, [854, 480]);
        assert_eq!(s.gui_scale, 1);
    }

    #[test]
    fn classic_buttons_sound_but_disabled_and_nonprimary_clicks_are_silent() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Mouse);
        let size = (480.0, 320.0);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let button = widgets
            .iter()
            .find(|wd| {
                matches!(
                    wd.kind,
                    WKind::Button {
                        active: true,
                        act: Act::Cycle(_),
                        ..
                    }
                )
            })
            .unwrap();
        let (x, y) = (button.x + 1.0, button.y + 1.0);
        assert!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], false, true)
                .is_empty()
        );
        assert_eq!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false),
            vec![Event::ButtonClick, Event::Changed]
        );
        assert!(ui.release().is_empty());
        assert!(
            ui.click(&mut s, &atlas, 0.0, 0.0, size, [854, 480], false, false)
                .is_empty()
        );
        ui.show(Page::KeyBinds);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let disabled = widgets
            .iter()
            .find(|wd| matches!(wd.kind, WKind::Button { active: false, .. }))
            .unwrap();
        assert!(
            ui.click(
                &mut s,
                &atlas,
                disabled.x + 1.0,
                disabled.y + 1.0,
                size,
                [854, 480],
                false,
                false
            )
            .is_empty()
        );
    }

    #[test]
    fn classic_sliders_sound_once_on_release_including_unchanged_values() {
        let atlas = atlas();
        let size = (480.0, 320.0);
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Sound);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let slider = widgets
            .iter()
            .find(|wd| {
                matches!(
                    wd.kind,
                    WKind::Slider {
                        opt: Opt::Volume(0),
                        ..
                    }
                )
            })
            .unwrap();
        let (x, y) = (slider.x + slider.w - 1.0, slider.y + 1.0);
        assert_eq!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false),
            vec![Event::SliderDrag]
        );
        assert_eq!(s.master_volume, 1.0);
        assert_eq!(ui.release(), vec![Event::ButtonClick, Event::Changed]);
        assert!(ui.release().is_empty());
        assert_eq!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false),
            vec![Event::SliderDrag]
        );
        for cx in [-100.0, 250.0, 1000.0] {
            assert_eq!(
                ui.click(&mut s, &atlas, cx, -100.0, size, [854, 480], true, false),
                vec![Event::SliderDrag, Event::Volume(0, s.master_volume)]
            );
        }
        assert_eq!(ui.release(), vec![Event::ButtonClick, Event::Changed]);
        assert!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], true, false)
                .is_empty()
        );
    }

    #[test]
    fn a_moved_volume_slider_reports_its_category_and_value() {
        let atlas = atlas();
        let size = (480.0, 320.0);
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Sound);
        let hostile = SOUND_SOURCES.iter().position(|n| *n == "hostile").unwrap();
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let slider = widgets
            .iter()
            .find(|wd| matches!(wd.kind, WKind::Slider { opt: Opt::Volume(i), .. } if i == hostile))
            .unwrap();
        let y = slider.y + 1.0;
        let x = slider.x + 4.0 + (slider.w - 8.0) * 0.5;
        let events = ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false);
        let volume = s.volumes[hostile];
        assert!((volume - 0.5).abs() < 1e-3, "{volume}");
        assert_eq!(
            events,
            vec![Event::SliderDrag, Event::Volume(hostile, volume)]
        );
        // OptionInstance.set: an unchanged value runs no callback.
        assert_eq!(
            ui.click(&mut s, &atlas, x, -50.0, size, [854, 480], true, false),
            vec![Event::SliderDrag]
        );
    }

    #[test]
    fn classic_sliders_follow_the_pointer_and_snap_on_release() {
        let atlas = atlas();
        let size = (480.0, 320.0);
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Sound);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let slider = widgets
            .iter()
            .find(|wd| {
                matches!(
                    wd.kind,
                    WKind::Slider {
                        opt: Opt::Volume(0),
                        ..
                    }
                )
            })
            .unwrap();
        let (x, y) = (slider.x + 4.0 + (slider.w - 8.0) * 0.3, slider.y + 1.0);
        ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false);
        let raw = ui::slider_value(slider.x, slider.w, x);
        // Held: the handle stays under the pointer whatever the stepped value.
        assert_eq!(ui.slider_shown(Opt::Volume(0), 0.25), raw);
        assert_eq!(ui.slider_shown(Opt::Volume(1), 0.25), 0.25);
        ui.click(
            &mut s,
            &atlas,
            x + 10.0,
            -50.0,
            size,
            [854, 480],
            true,
            false,
        );
        let raw = ui::slider_value(slider.x, slider.w, x + 10.0);
        assert_eq!(ui.slider_shown(Opt::Volume(0), 0.25), raw);
        ui.release();
        assert_eq!(ui.slider_shown(Opt::Volume(0), 0.25), 0.25);
        // Render distance applies late (applyValueImmediately = false) and
        // keeps its position until then, even once released.
        ui.slider_value = Some((Opt::RenderDistance, 0.51, Instant::now()));
        assert_eq!(ui.slider_shown(Opt::RenderDistance, 0.5), 0.51);
        ui.slider_value = Some((
            Opt::RenderDistance,
            0.51,
            Instant::now() - std::time::Duration::from_millis(600),
        ));
        assert_eq!(ui.slider_shown(Opt::RenderDistance, 0.5), 0.5);
    }

    #[test]
    fn classic_language_rows_and_text_fields_are_silent() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi {
            languages: languages(),
            ..Default::default()
        };
        ui.show(Page::Language);
        let size = (480.0, 320.0);
        let (widgets, top, bottom, _) = ui.layout(&s, size.0, size.1);
        let row = widgets
            .iter()
            .find(|wd| {
                matches!(wd.kind, WKind::LanguageRow { .. }) && wd.y >= top && wd.y + wd.h <= bottom
            })
            .unwrap();
        assert!(
            ui.click(
                &mut s,
                &atlas,
                row.x + 1.0,
                row.y + 1.0,
                size,
                [854, 480],
                false,
                false
            )
            .is_empty()
        );
        assert!(ui.release().is_empty());
        let search = ui.language_search.clone();
        assert!(
            ui.click(
                &mut s,
                &atlas,
                search.x + 1.0,
                search.y + 1.0,
                size,
                [854, 480],
                false,
                false
            )
            .is_empty()
        );
    }

    #[test]
    fn language_search_hint_does_not_overlap_the_focused_caret() {
        let atlas = atlas();
        let settings = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Language);
        let draw_hint = |ui: &mut OptionsUi| {
            let mut batch = HudBatch::new([960, 640]);
            ui.draw(&settings, &mut batch, &atlas, (-1.0, -1.0));
            let search = &ui.language_search;
            batch.vertices.iter().any(|v| {
                v.color == rgba(170, 170, 170, 255)
                    && v.pos[0] >= search.text_x()
                    && v.pos[0] < search.x + search.width
                    && v.pos[1] >= search.text_y()
                    && v.pos[1] < search.y + search.height
            })
        };
        ui.language_search.focused = false;
        assert!(draw_hint(&mut ui));
        ui.language_search.focused = true;
        assert!(!draw_hint(&mut ui));
        ui.language_search.focused = false;
        ui.language_search.set_value("english");
        assert!(!draw_hint(&mut ui));
        ui.language_search.set_value("");
        assert!(draw_hint(&mut ui));
    }

    fn languages() -> Vec<LanguageInfo> {
        (0..30)
            .map(|i| LanguageInfo {
                code: format!("language_{i}"),
                name: format!("Language {i}"),
                region: String::new(),
                bidirectional: false,
            })
            .collect()
    }

    #[test]
    fn classic_scroll_stops_at_both_limits_before_layout() {
        let s = Settings::default();
        let size = (480.0, 120.0);
        for page in [Page::KeyBinds, Page::Chat, Page::Sound, Page::Language] {
            let mut ui = OptionsUi {
                languages: languages(),
                ..Default::default()
            };
            ui.show(page);
            let (_, top, bottom, content) = ui.layout(&s, size.0, size.1);
            let max = content - (bottom - top);
            assert!(max > 4.5, "{page:?}");
            for _ in 0..3 {
                ui.scroll_at(&s, size, (240.0, 60.0), 1000.0);
                assert_eq!(ui.scroll, 0.0, "{page:?}");
            }
            for _ in 0..3 {
                ui.scroll_at(&s, size, (240.0, 60.0), -1000.0);
                assert_eq!(ui.scroll, max, "{page:?}");
            }
            ui.scroll_at(&s, size, (240.0, 60.0), 0.25);
            assert_eq!(ui.scroll, max - 4.5, "{page:?}");
            ui.scroll_at(&s, size, (240.0, 60.0), 1000.0);
            ui.scroll_at(&s, size, (240.0, 60.0), -0.25);
            assert_eq!(ui.scroll, 4.5, "{page:?}");
        }
    }

    #[test]
    fn partially_visible_keybind_rows_are_clipped_and_clickable() {
        let mut atlas = atlas();
        let button = crate::hud::Rect {
            u0: 0.25,
            v0: 0.25,
            u1: 0.5,
            v1: 0.5,
            w: 20,
            h: 20,
        };
        for name in ["button", "button_disabled", "button_highlighted"] {
            atlas
                .sprites
                .insert(format!("gui/sprites/widget/{name}"), button);
        }
        for above in [true, false] {
            let mut s = Settings::default();
            let mut ui = OptionsUi::default();
            ui.show(Page::KeyBinds);
            let mut batch = HudBatch::new([480, 240]);
            let size = (batch.width, batch.height);
            let (widgets, top, bottom, _) = ui.layout(&s, size.0, size.1);
            let row = widgets
                .iter()
                .filter(|w| {
                    matches!(
                        w.kind,
                        WKind::Button {
                            act: Act::Key(_),
                            ..
                        }
                    )
                })
                .nth(10)
                .unwrap();
            let WKind::Button {
                act: Act::Key(key), ..
            } = row.kind
            else {
                unreachable!()
            };
            let row_y = if above { top - 5.0 } else { bottom - 16.0 };
            ui.scroll = row.y - row_y;
            let (x, width, height) = (row.x, row.w, row.h);
            ui.draw(&s, &mut batch, &atlas, (-1.0, -1.0));
            let vertices: Vec<_> = batch
                .vertices
                .iter()
                .filter(|v| {
                    (0.25..=0.5).contains(&v.uv[0])
                        && (0.25..=0.5).contains(&v.uv[1])
                        && v.pos[0] >= x
                        && v.pos[0] <= x + width
                        && v.pos[1] >= row_y
                        && v.pos[1] <= row_y + height
                })
                .collect();
            assert!(!vertices.is_empty());
            let lo = vertices
                .iter()
                .map(|v| v.pos[1])
                .fold(f32::INFINITY, f32::min);
            let hi = vertices
                .iter()
                .map(|v| v.pos[1])
                .fold(f32::NEG_INFINITY, f32::max);
            assert_eq!(lo, row_y.max(top));
            assert_eq!(hi, (row_y + height).min(bottom));
            let hidden_y = if above {
                row_y + 1.0
            } else {
                row_y + height - 1.0
            };
            assert!(
                ui.click(
                    &mut s,
                    &atlas,
                    x + 1.0,
                    hidden_y,
                    size,
                    [480, 240],
                    false,
                    false
                )
                .is_empty()
            );
            assert_eq!(ui.selected_key, None);
            assert_eq!(
                ui.click(
                    &mut s,
                    &atlas,
                    x + 1.0,
                    (lo + hi) / 2.0,
                    size,
                    [480, 240],
                    false,
                    false
                ),
                vec![Event::ButtonClick]
            );
            assert_eq!(ui.selected_key, Some(key));
        }
    }

    #[test]
    fn touch_scroll_after_click_moves_list_without_changing_options() {
        let atlas = atlas();
        let size = (480.0, 160.0);
        for slider in [false, true] {
            let mut settings = Settings::default();
            let mut ui = OptionsUi::default();
            ui.show(Page::Chat);
            let (widgets, _, _, _) = ui.layout(&settings, size.0, size.1);
            let widget = widgets
                .iter()
                .find(|w| {
                    if slider {
                        matches!(w.kind, WKind::Slider { .. })
                    } else {
                        matches!(
                            w.kind,
                            WKind::Button {
                                act: Act::Cycle(_),
                                ..
                            }
                        )
                    }
                })
                .unwrap();
            let cursor = (widget.x + widget.w / 2.0, widget.y + widget.h / 2.0);
            ui.click(
                &mut settings,
                &atlas,
                cursor.0,
                cursor.1,
                size,
                [960, 320],
                false,
                false,
            );
            ui.release();
            let before = (settings.chat_visibility, settings.chat_opacity);
            ui.touch_scroll(&settings, size, cursor, -2.0);
            assert_eq!(ui.scroll, 36.0);
            assert_eq!((settings.chat_visibility, settings.chat_opacity), before);
            assert!(ui.focus.is_none());
        }
    }

    #[test]
    fn classic_scrollbar_drag_is_bounded_silent_and_stops_on_release() {
        let atlas = atlas();
        let size = (480.0, 160.0);
        for page in [Page::KeyBinds, Page::PadBinds, Page::Language, Page::Chat] {
            let mut s = Settings::default();
            let mut ui = OptionsUi {
                languages: languages(),
                ..Default::default()
            };
            ui.show(page);
            let (_, top, bottom, content) = ui.layout(&s, size.0, size.1);
            let max = content - (bottom - top);
            assert!(max > 0.0, "{page:?}");
            let x = ui.scrollbar_x(size.0) + 2.0;
            let (_, thumb) = ui::scrollbar_thumb(top, bottom, content, ui.scroll).unwrap();
            let y = top + thumb / 2.0;
            assert!(
                ui.click(&mut s, &atlas, x, y, size, [960, 480], false, true)
                    .is_empty()
            );
            assert_eq!(ui.scrollbar_drag_y, None);
            assert!(
                ui.click(&mut s, &atlas, x, y, size, [960, 480], false, false)
                    .is_empty()
            );
            assert_eq!(ui.scrollbar_drag_y, Some(y));
            let delta = 5.0;
            assert!(
                ui.click(
                    &mut s,
                    &atlas,
                    x - 100.0,
                    y + delta,
                    size,
                    [960, 480],
                    true,
                    false
                )
                .is_empty()
            );
            assert!((ui.scroll - delta * max / (bottom - top - thumb)).abs() < 0.001);
            for (y, expected) in [(bottom + 100.0, max), (top - 100.0, 0.0)] {
                assert!(
                    ui.click(&mut s, &atlas, x, y, size, [960, 480], true, false)
                        .is_empty()
                );
                assert!((ui.scroll - expected).abs() < 0.001, "{page:?}");
            }
            assert!(ui.release().is_empty());
            assert_eq!(ui.scrollbar_drag_y, None);
            assert!(
                ui.click(
                    &mut s,
                    &atlas,
                    x,
                    bottom + 100.0,
                    size,
                    [960, 480],
                    true,
                    false
                )
                .is_empty()
            );
            assert_eq!(ui.scroll, 0.0);
            assert_eq!(s.keys, Settings::default().keys);
            ui.click(&mut s, &atlas, x, top + 1.0, size, [960, 480], false, false);
            assert!(ui.scrollbar_drag_y.is_some());
            ui.show(Page::Mouse);
            assert_eq!(ui.scrollbar_drag_y, None);
        }
    }

    #[test]
    fn extras_and_vanilla_bindings_accept_mouse_buttons() {
        use crate::extras::{Extras, SORT_KEY};
        use winit::event::MouseButton;
        for button in [
            MouseButton::Left,
            MouseButton::Right,
            MouseButton::Middle,
            MouseButton::Back,
            MouseButton::Forward,
        ] {
            for name in [SORT_KEY, crate::graphics::HDR_KEY, "key.jump"] {
                let mut ui = OptionsUi::default();
                let mut s = Settings::default();
                ui.selected_key = Some(name);
                assert_eq!(ui.bind_mouse(&mut s, button), vec![Event::Changed]);
                assert_eq!(ui.selected_key, None);
                let value = keybinds::mouse_name(button);
                match name {
                    SORT_KEY => assert_eq!(s.extras.sort_key, value),
                    crate::graphics::HDR_KEY => assert_eq!(s.horizon.hdr_key, value),
                    _ => assert_eq!(s.keys.get(name), value),
                }
                assert_eq!(Extras::parse(&s.extras.serialize()), s.extras);
                if name != "key.jump" {
                    assert_eq!(s.keys, Settings::default().keys);
                }
                assert!(ui.bind_mouse(&mut s, button).is_empty());
            }
        }
    }

    #[test]
    fn horizon_extra_mouse_binding_consumes_the_click() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Extras);
        for (right, expected) in [(false, "key.mouse.left"), (true, "key.mouse.right")] {
            ui.selected_key = Some(crate::extras::SORT_KEY);
            assert_eq!(
                ui.click(
                    &mut s,
                    &atlas,
                    2.0,
                    2.0,
                    (480.0, 240.0),
                    [960, 480],
                    false,
                    right
                ),
                vec![Event::Changed]
            );
            assert_eq!(s.extras.sort_key, expected);
            assert_eq!(ui.selected_key, None);
            assert_eq!(ui.page(), Page::Extras);
        }
    }

    #[test]
    fn key_rebinding_takes_precedence_over_scrollbar_dragging() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::KeyBinds);
        ui.selected_key = Some("key.jump");
        let x = ui.scrollbar_x(480.0) + 2.0;
        assert_eq!(
            ui.click(
                &mut s,
                &atlas,
                x,
                50.0,
                (480.0, 240.0),
                [960, 480],
                false,
                false
            ),
            vec![Event::Changed]
        );
        assert_eq!(s.keys.get("key.jump"), "key.mouse.left");
        assert_eq!(ui.scrollbar_drag_y, None);
        assert!(ui.release().is_empty());
    }

    #[test]
    fn classic_pages_without_overflow_do_not_scroll() {
        let s = Settings::default();
        for page in [Page::Main, Page::Font, Page::Mouse] {
            let mut ui = OptionsUi::default();
            ui.show(page);
            for amount in [-1000.0, 1000.0, -0.25] {
                ui.scroll(&s, (480.0, 720.0), amount);
                assert_eq!(ui.scroll, 0.0, "{page:?}");
            }
        }
    }

    #[test]
    fn classic_resize_positions_rows_at_the_clamped_offset() {
        let s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::KeyBinds);
        ui.scroll(&s, (480.0, 120.0), -1000.0);
        assert!(ui.scroll > 0.0);
        let (widgets, _, _, _) = ui.layout(&s, 480.0, 4000.0);
        assert_eq!(ui.scroll, 0.0);
        let (expected, _, _, _) = ui.layout(&s, 480.0, 4000.0);
        assert_eq!(
            widgets.iter().map(|w| w.y).collect::<Vec<_>>(),
            expected.iter().map(|w| w.y).collect::<Vec<_>>()
        );
    }

    #[test]
    fn language_centering_and_filtering_use_bounded_row_positions() {
        let s = Settings {
            language: "language_29".into(),
            ..Default::default()
        };
        let mut ui = OptionsUi {
            languages: languages(),
            ..Default::default()
        };
        ui.show(Page::Language);
        let (widgets, top, bottom, content) = ui.layout(&s, 480.0, 240.0);
        assert_eq!(ui.scroll, content - (bottom - top));
        let (expected, _, _, _) = ui.layout(&s, 480.0, 240.0);
        assert_eq!(
            widgets.iter().map(|w| w.y).collect::<Vec<_>>(),
            expected.iter().map(|w| w.y).collect::<Vec<_>>()
        );
        ui.language_search.set_value("language_29");
        let (widgets, top, _, _) = ui.layout(&s, 480.0, 240.0);
        assert_eq!(ui.scroll, 0.0);
        assert_eq!(widgets.iter().find(|w| w.list).unwrap().y, top + 2.0);
    }

    #[test]
    fn title_shortcuts_initialize_pages_and_return_directly_to_the_title() {
        let mut ui = OptionsUi::default();
        let mut s = Settings::default();
        for page in [Page::Accessibility, Page::Language] {
            ui.language_choice = Some("de_de".into());
            ui.language_search.set_value("old query");
            ui.open_at(false, page);
            assert_eq!(ui.page(), page);
            assert!(!ui.in_world);
            if page == Page::Language {
                assert_eq!(ui.language_choice, None);
                assert!(ui.language_search.value.is_empty());
                assert!(ui.center_language);
            }
            assert!(ui.back(&mut s).contains(&Event::Close));
            assert_eq!(s.language, "en_us");
            ui.open(false);
            ui.show(page);
            assert!(!ui.back(&mut s).contains(&Event::Close));
            assert_eq!(ui.page(), Page::Main);
        }
        ui.open_at(false, Page::Language);
        ui.language_choice = Some("de_de".into());
        let events = ui.back(&mut s);
        assert!(events.contains(&Event::Language("de_de".into())));
        assert!(events.contains(&Event::Close));
        assert_eq!(s.language, "de_de");
    }

    #[test]
    fn horizon_settings_hang_off_options_and_reach_every_horizon_page() {
        let s = Settings::default();
        let mut ui = OptionsUi::default();
        let pushes = |ui: &mut OptionsUi| -> Vec<Page> {
            let (widgets, _, _, _) = ui.layout(&s, 427.0, 240.0);
            widgets
                .iter()
                .filter_map(|w| match &w.kind {
                    WKind::Button {
                        act: Act::Push(page),
                        active: true,
                        ..
                    } => Some(*page),
                    _ => None,
                })
                .collect()
        };
        // The redesigned landing page spreads the classic destinations across tabs.
        let mut main = Vec::new();
        for section in MainSection::ALL {
            ui.main_section = section;
            main.extend(pushes(&mut ui));
        }
        for page in [
            Page::Skin,
            Page::Cosmetics,
            Page::Online,
            Page::Video,
            Page::Graphics,
            Page::GraphicsAdvanced,
            Page::Horizon,
            Page::Mods,
            Page::ShaderPacks,
            Page::Packs,
            Page::Controls,
            Page::Mouse,
            Page::Sound,
            Page::Chat,
            Page::Accessibility,
            Page::Language,
            Page::Font,
            Page::Credits,
            Page::GraphicsHdr,
        ] {
            assert!(main.contains(&page), "Main tabs should link to {page:?}");
        }
        ui.push(Page::Horizon);
        assert_eq!(
            pushes(&mut ui),
            [
                Page::Graphics,
                Page::GraphicsAdvanced,
                Page::ShaderPacks,
                Page::Controller,
                Page::Extras,
                Page::Mods,
                Page::Agent,
            ]
        );
        // No AI hides the AI Agent page.
        let mut no_ai = Settings::default();
        no_ai.extras.no_ai = true;
        let (widgets, _, _, _) = ui.layout(&no_ai, 427.0, 240.0);
        assert!(!widgets.iter().any(|w| matches!(
            &w.kind,
            WKind::Button {
                act: Act::Push(Page::Agent),
                ..
            }
        )));
        // The AI Agent page: the switch, Copy and the status the game sets.
        ui.push(Page::Agent);
        ui.agent_status = vec!["Waiting for an agent.".into()];
        let (widgets, _, _, _) = ui.layout(&s, 427.0, 240.0);
        let acts: Vec<&Act> = widgets
            .iter()
            .filter_map(|w| match &w.kind {
                WKind::Button { act, .. } => Some(act),
                _ => None,
            })
            .collect();
        assert!(acts.contains(&&Act::Extra(crate::extras::Item::AgentControl)));
        assert!(acts.contains(&&Act::CopyAgentDetails));
        // Video Settings uses the unified Volt Graphics tabbed screen.
        ui.stack = vec![Page::Main, Page::Video];
        assert_eq!(ui.page(), Page::Video);
        assert_eq!(ui.volt_video.tab, crate::volt_video_ui::VoltTab::General);
        ui.stack = vec![Page::Main, Page::Controls];
        assert!(pushes(&mut ui).contains(&Page::Controller));
    }
    #[test]
    fn touch_options_cycle_four_schemes_and_adjust_circle_and_sensitivity() {
        let mut settings = Settings::default();
        for i in 0..crate::touch::Mode::SCHEMES.len() {
            let (mode, split, _) = crate::touch::Mode::SCHEMES[i];
            assert_eq!(settings.touch.mode, mode);
            assert_eq!(settings.touch.crosshair(), i == 0 || i == 3);
            if mode == crate::touch::Mode::Dpad {
                assert_eq!(settings.touch.split_controls, split);
            }
            Opt::TouchMode.cycle(&mut settings, false, [1280, 720]);
        }
        Opt::TouchAnalog.cycle(&mut settings, false, [1280, 720]);
        Opt::TouchSprintButton.cycle(&mut settings, false, [1280, 720]);
        assert!(settings.touch.analog_movement);
        assert!(!settings.touch.visible(crate::touch::Control::Sprint));
        Opt::TouchCircleSize.set_slider(&mut settings, 0.75);
        assert_eq!(settings.touch.circle_size, 52.0);
        Opt::TouchHorizontalMargin.set_slider(&mut settings, 0.5);
        Opt::TouchVerticalMargin.set_slider(&mut settings, 1.0);
        assert_eq!(settings.touch.horizontal_margin, 0.06);
        assert_eq!(settings.touch.vertical_margin, 0.12);
        Opt::DebugGuiScale.set_slider(&mut settings, 0.5);
        assert_eq!(settings.file.int("debugGuiScale"), 3);
        Opt::TouchSensitivity.set_slider(&mut settings, 0.0);
        assert!((settings.touch.sensitivity - 0.1).abs() < 0.0001);
        let mut ui = OptionsUi::default();
        ui.push(Page::Touch);
        let (widgets, _, _, _) = ui.layout(&settings, 427.0, 240.0);
        assert!(widgets.iter().any(|w| matches!(
            w.kind,
            WKind::Slider {
                opt: Opt::TouchCircleSize,
                ..
            }
        )));
    }

    #[test]
    fn sound_device_button_in_sound_page_and_cycles() {
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Sound);
        let rows = ui.list_rows(&s);
        assert!(
            rows.iter().any(|r| matches!(r, Row::Big(Opt::SoundDevice))),
            "Sound page should contain Row::Big(Opt::SoundDevice)"
        );
        assert_eq!(s.sound_device, "");
        let devices = crate::audio::output_devices();
        let count = 1 + devices.len();
        // Cycling forward 'count' times wraps around back to the initial selection ("")
        for _ in 0..count {
            Opt::SoundDevice.cycle(&mut s, false, [854, 480]);
        }
        assert_eq!(s.sound_device, "");
        // Cycling backward 'count' times also wraps around back to ""
        for _ in 0..count {
            Opt::SoundDevice.cycle(&mut s, true, [854, 480]);
        }
        assert_eq!(s.sound_device, "");
    }

    #[test]
    fn main_tabs_keep_keyboard_focus_and_search_state_synchronized() {
        use winit::keyboard::KeyCode;
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.size = (960.0, 540.0);

        ui.key(&mut s, &atlas, KeyCode::Tab, None);
        assert_eq!(ui.focus, Some(FocusId::Search));
        assert!(ui.settings_search.focused);
        assert!(ui.typing());
        ui.settings_search.set_value("quality");
        let size = ui.size;
        let (filtered, ..) = ui.layout(&s, size.0, size.1);
        assert!(filtered.iter().any(|wd| matches!(
            &wd.kind,
            WKind::MainLabel {
                option: Opt::RenderDistance,
                section: MainSection::Quality,
                ..
            }
        )));

        ui.key(&mut s, &atlas, KeyCode::Tab, None);
        assert_eq!(
            ui.focus,
            Some(FocusId::Act(Act::SelectMainSection(MainSection::General)))
        );
        assert!(!ui.settings_search.focused);
        assert!(!ui.typing());
        ui.key(&mut s, &atlas, KeyCode::Tab, None);
        assert_eq!(
            ui.focus,
            Some(FocusId::Act(Act::SelectMainSection(MainSection::Display)))
        );

        let events = ui.key(&mut s, &atlas, KeyCode::Enter, None);
        assert!(events.contains(&Event::ButtonClick));
        assert_eq!(ui.main_section, MainSection::Display);
        assert_eq!(
            ui.focus,
            Some(FocusId::Act(Act::SelectMainSection(MainSection::Display))),
            "activating a tab should retain focus there for further navigation"
        );
        assert!(ui.settings_search.value.is_empty());

        ui.key(&mut s, &atlas, KeyCode::ArrowRight, None);
        assert_eq!(
            ui.focus,
            Some(FocusId::Act(Act::SelectMainSection(MainSection::Quality)))
        );
        let events = ui.key(&mut s, &atlas, KeyCode::Space, None);
        assert!(events.contains(&Event::ButtonClick));
        assert_eq!(ui.main_section, MainSection::Quality);
        assert_eq!(
            ui.focus,
            Some(FocusId::Act(Act::SelectMainSection(MainSection::Quality)))
        );
    }

    #[test]
    fn main_preset_slider_keyboard_steps_run_the_preset_apply_callback() {
        use winit::keyboard::KeyCode;
        let atlas = atlas();
        let mut s = Settings::default();
        s.graphics_preset = "fast".into();
        apply_preset(&mut s);
        let mut ui = OptionsUi::default();
        ui.main_section = MainSection::Quality;
        ui.size = (960.0, 540.0);
        ui.focus = Some(FocusId::MainOption(Opt::Preset));
        ui.can_change_value = true;

        let events = ui.key(&mut s, &atlas, KeyCode::ArrowRight, None);

        assert!(events.contains(&Event::Changed));
        assert_eq!(s.graphics_preset, "fancy");
        assert_eq!(s.render_distance, 16);
        assert_eq!(s.simulation_distance, 12);
    }

    #[test]
    fn main_quality_reset_restores_visible_defaults_without_touching_general_options() {
        let defaults = Settings::default();
        let mut s = Settings::default();
        s.graphics_preset = "fast".into();
        apply_preset(&mut s);
        s.fov = 88.0;
        let fov = s.fov;
        assert!(main_section_changed(MainSection::Quality, &s));

        reset_main_section(MainSection::Quality, &mut s, [1920, 1080]);

        assert_eq!(s.graphics_preset, defaults.graphics_preset);
        assert_eq!(s.fov, fov);
        for &opt in MainSection::Quality.options() {
            assert_eq!(
                option_value(opt, &s),
                option_value(opt, &defaults),
                "{opt:?} should return to its displayed default"
            );
        }
        assert!(!main_section_changed(MainSection::Quality, &s));
    }

    #[test]
    fn main_search_click_focus_clears_when_a_tab_is_clicked() {
        let atlas = atlas();
        let size = (960.0, 540.0);
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        let _ = ui.layout(&s, size.0, size.1);
        let search_at = (
            ui.settings_search.x + 4.0,
            ui.settings_search.y + ui.settings_search.height * 0.5,
        );
        ui.click(
            &mut s,
            &atlas,
            search_at.0,
            search_at.1,
            size,
            [1920, 1080],
            false,
            false,
        );
        assert_eq!(ui.focus, Some(FocusId::Search));
        assert!(ui.settings_search.focused);
        ui.type_text(&atlas, "render");
        assert_eq!(ui.settings_search.value, "render");

        let (widgets, ..) = ui.layout(&s, size.0, size.1);
        let tab = widgets
            .iter()
            .find(|wd| matches!(
                wd.kind,
                WKind::Button {
                    act: Act::SelectMainSection(MainSection::Advanced),
                    ..
                }
            ))
            .expect("Advanced tab");
        let events = ui.click(
            &mut s,
            &atlas,
            tab.x + tab.w * 0.5,
            tab.y + tab.h * 0.5,
            size,
            [1920, 1080],
            false,
            false,
        );
        assert!(events.contains(&Event::ButtonClick));
        assert_eq!(ui.main_section, MainSection::Advanced);
        assert!(ui.settings_search.value.is_empty());
        assert!(!ui.settings_search.focused);
        assert!(!ui.typing());
        assert_eq!(
            ui.focus,
            Some(FocusId::Act(Act::SelectMainSection(MainSection::Advanced)))
        );
    }

    #[test]
    fn main_reset_activates_by_pointer_and_keyboard_and_ignores_stale_focus() {
        use winit::keyboard::KeyCode;
        let atlas = atlas();
        let size = (960.0, 540.0);
        let framebuffer = [1920, 1080];
        let mut s = Settings::default();
        let defaults = Settings::default();
        let mut ui = OptionsUi::default();
        ui.size = size;
        s.fov = 90.0;

        let (widgets, ..) = ui.layout(&s, size.0, size.1);
        let reset = widgets
            .iter()
            .find(|wd| matches!(wd.kind, WKind::Button { act: Act::ResetMainSection, .. }))
            .expect("Reset to Defaults footer button");
        let events = ui.click(
            &mut s,
            &atlas,
            reset.x + reset.w * 0.5,
            reset.y + reset.h * 0.5,
            size,
            framebuffer,
            false,
            false,
        );
        assert!(events.contains(&Event::Changed));
        assert_eq!(s.fov, defaults.fov);
        assert_eq!(
            ui.focus,
            Some(FocusId::Act(Act::Done)),
            "focus moves to the next active footer action after reset"
        );

        let (widgets, ..) = ui.layout(&s, size.0, size.1);
        let reset = widgets
            .iter()
            .find(|wd| matches!(wd.kind, WKind::Button { act: Act::ResetMainSection, .. }))
            .expect("Reset to Defaults remains visible");
        assert!(matches!(reset.kind, WKind::Button { active: false, .. }));
        let events = ui.click(
            &mut s,
            &atlas,
            reset.x + reset.w * 0.5,
            reset.y + reset.h * 0.5,
            size,
            framebuffer,
            false,
            false,
        );
        assert!(events.is_empty(), "an inactive reset should not activate");

        s.fov = 88.0;
        ui.focus = Some(FocusId::Act(Act::ResetMainSection));
        let events = ui.key(&mut s, &atlas, KeyCode::Enter, None);
        assert!(events.contains(&Event::Changed));
        assert_eq!(s.fov, defaults.fov);
        assert_eq!(ui.focus, Some(FocusId::Act(Act::Done)));

        ui.focus = Some(FocusId::Act(Act::ResetMainSection));
        let events = ui.key(&mut s, &atlas, KeyCode::Enter, None);
        assert!(events.is_empty(), "a stale, now-inactive reset must be ignored");
        assert_eq!(ui.focus, None);
    }

    #[test]
    fn slider_keyboard_navigation_and_selection_toggle_parity() {
        use winit::keyboard::KeyCode;
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Main);
        let size = (480.0, 270.0);
        s.fov = 70.0;

        // Focus the FOV slider through the redesigned row, then use the same
        // value-edit path as the classic options screen.
        let (widgets, ..) = ui.layout(&s, size.0, size.1);
        let slider = widgets
            .iter()
            .find(|wd| matches!(wd.kind, WKind::Slider { opt: Opt::Fov, .. }))
            .expect("the General tab has a FOV slider");
        let (x, y) = (slider.x + slider.w * 0.5, slider.y + slider.h * 0.5);
        ui.click(&mut s, &atlas, x, y, size, [960, 540], false, false);
        assert_eq!(ui.focus, Some(FocusId::MainOption(Opt::Fov)));
        assert!(ui.can_change_value);

        let events = ui.key(&mut s, &atlas, KeyCode::ArrowRight, None);
        assert_eq!(s.fov, 71.0);
        assert!(events.contains(&Event::Changed));
        ui.key(&mut s, &atlas, KeyCode::ArrowLeft, None);
        assert_eq!(s.fov, 70.0);
        ui.key(&mut s, &atlas, KeyCode::ArrowLeft, None);
        assert_eq!(s.fov, 69.0);

        ui.key(&mut s, &atlas, KeyCode::Space, None);
        assert!(!ui.can_change_value);
        ui.key(&mut s, &atlas, KeyCode::ArrowRight, None);
        assert_eq!(s.fov, 69.0, "a navigation arrow must not move the slider");
        assert_ne!(ui.focus, Some(FocusId::MainOption(Opt::Fov)));

        ui.focus = Some(FocusId::MainOption(Opt::Fov));
        ui.can_change_value = false;
        ui.key(&mut s, &atlas, KeyCode::Enter, None);
        assert!(ui.can_change_value);
        ui.key(&mut s, &atlas, KeyCode::ArrowRight, None);
        assert_eq!(s.fov, 70.0);

        let events = ui.key(&mut s, &atlas, KeyCode::Escape, None);
        assert!(!ui.can_change_value);
        assert_eq!(ui.page(), Page::Main);
        assert!(events.contains(&Event::Close));
    }

    #[test]
    fn escape_closes_options_with_search_focused() {
        use winit::keyboard::KeyCode;
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Video);
        ui.focus = Some(FocusId::Search);
        ui.settings_search.focused = true;

        let events = ui.key(&mut s, &atlas, KeyCode::Escape, None);
        assert!(events.contains(&Event::Changed));
        assert_eq!(ui.page(), Page::Main);
        assert_eq!(ui.focus, None);
        assert!(!ui.settings_search.focused);
    }

    #[test]
    fn slider_mouse_wheel_scrolls_list_parity() {
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Main);
        s.fov = 70.0;
        let size: (f32, f32) = (427.0, 240.0);
        let (widgets, ..) = ui.layout(&s, size.0, size.1);
        let fov = widgets
            .iter()
            .find(|wd| matches!(wd.kind, WKind::Slider { opt: Opt::Fov, .. }))
            .expect("the General tab has a FOV slider");
        let cursor = (fov.x + fov.w * 0.5, fov.y + fov.h * 0.5);
        // Wheel input over the un-focused slider scrolls the Main list, not its value.
        ui.wheel(&mut s, size, cursor, [854, 480], -1.0);
        assert_eq!(s.fov, 70.0);
        assert!(ui.scroll > 0.0, "the Main list owns wheel scrolling");

        // Sound page: Master Volume slider
        ui.show(Page::Sound);
        s.master_volume = 0.5;
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let master = widgets
            .iter()
            .find(|w| {
                matches!(
                    w.kind,
                    WKind::Slider {
                        opt: Opt::Volume(0),
                        ..
                    }
                )
            })
            .unwrap();
        let cursor = (master.x + 10.0, master.y + 10.0);
        let events = ui.wheel(&mut s, size, cursor, [854, 480], 1.0);
        assert_eq!(s.master_volume, 0.5);
        assert!(!events.iter().any(|e| matches!(e, Event::Volume(0, _))));
    }

    #[test]
    fn horizon_pages_slider_and_wheel_parity() {
        use winit::keyboard::KeyCode as K;
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();

        // 1. Extras page: scrolling wheel on Sort switch cycles it
        ui.show(Page::Extras);
        let size = (480.0, 600.0);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let sort_wd = widgets
            .iter()
            .find(|w| {
                matches!(
                    w.kind,
                    WKind::Button {
                        act: Act::Extra(crate::extras::Item::Sort),
                        ..
                    }
                )
            })
            .unwrap();
        let cursor = (sort_wd.x + 5.0, sort_wd.y + 5.0);
        assert!(!s.extras.sort);
        ui.wheel(&mut s, size, cursor, [854, 480], 1.0);
        assert!(s.extras.sort);
        ui.wheel(&mut s, size, cursor, [854, 480], 1.0);
        assert!(!s.extras.sort);

        // 2. Horizon Graphics page through OptionsUi:
        // Tab onto ChunkUpdates slider, ArrowRight adjusts value, Space toggles can_change_value
        ui.show(Page::GraphicsAdvanced);
        s.horizon.chunk_updates = 10;
        ui.size = size;
        ui.framebuffer = [854, 480];

        // Tab into controls
        for _ in 0..15 {
            ui.key(&mut s, &atlas, K::Tab, None);
            if ui.graphics.focus
                == Some(crate::graphics_ui::Target::Item(
                    crate::graphics_ui::Item::Horizon(crate::graphics_ui::H::ChunkUpdates),
                ))
            {
                break;
            }
        }
        assert_eq!(
            ui.graphics.focus,
            Some(crate::graphics_ui::Target::Item(
                crate::graphics_ui::Item::Horizon(crate::graphics_ui::H::ChunkUpdates)
            ))
        );
        assert!(ui.graphics.can_change_value);

        // Right arrow steps ChunkUpdates to 11
        let events = ui.key(&mut s, &atlas, K::ArrowRight, None);
        assert_eq!(s.horizon.chunk_updates, 11);
        assert!(events.contains(&Event::SliderDrag));

        // Space toggles can_change_value to false
        ui.key(&mut s, &atlas, K::Space, None);
        assert!(!ui.graphics.can_change_value);

        // ArrowRight does not change ChunkUpdates when can_change_value is false
        ui.key(&mut s, &atlas, K::ArrowRight, None);
        assert_eq!(s.horizon.chunk_updates, 11);
    }

    #[test]
    fn options_step_slider_matches_set_slider_for_all_stepped_options() {
        let stepped_opts = [
            Opt::Fov,
            Opt::RenderDistance,
            Opt::SimulationDistance,
            Opt::MaxFps,
            Opt::CloudRange,
            Opt::EntityDistance,
            Opt::BiomeBlend,
            Opt::Preset,
            Opt::Mipmaps,
            Opt::WeatherRadius,
            Opt::ChunkFade,
            Opt::MenuBlur,
            Opt::NotificationDisplayTime,
            Opt::PadMoveDeadzone,
            Opt::PadLookDeadzone,
            Opt::SprintWindow,
        ];
        for opt in stepped_opts {
            let steps = opt.slider_steps().expect("slider steps");
            for i in 0..steps {
                let pos = i as f32 / steps as f32;
                let mut s1 = Settings::default();
                let mut s2 = Settings::default();
                opt.set_slider(&mut s1, pos);

                opt.step_slider(&mut s1, true, 200.0);
                let next_pos = (i + 1) as f32 / steps as f32;
                opt.set_slider(&mut s2, next_pos);
                assert_eq!(
                    opt.slider_position(&s1),
                    opt.slider_position(&s2),
                    "{opt:?} forward from {i}"
                );
            }
            for i in 1..=steps {
                let pos = i as f32 / steps as f32;
                let mut s1 = Settings::default();
                let mut s2 = Settings::default();
                opt.set_slider(&mut s1, pos);

                opt.step_slider(&mut s1, false, 200.0);
                let prev_pos = (i - 1) as f32 / steps as f32;
                opt.set_slider(&mut s2, prev_pos);
                assert_eq!(
                    opt.slider_position(&s1),
                    opt.slider_position(&s2),
                    "{opt:?} backward from {i}"
                );
            }
        }
    }

    #[test]
    fn options_keyboard_space_enter_emits_button_click_for_cycle_and_default_buttons() {
        use winit::keyboard::KeyCode;
        let mut ui = OptionsUi::default();
        let mut s = Settings::default();
        let atlas = atlas();

        // 1. Focus a cycle button (e.g. Opt::ViewBobbing)
        ui.focus = Some(FocusId::Cycle(Opt::ViewBobbing));
        let events = ui.key(&mut s, &atlas, KeyCode::Space, None);
        assert!(
            events.contains(&Event::ButtonClick),
            "Space on FocusId::Cycle must emit Event::ButtonClick"
        );
        assert!(events.contains(&Event::Changed));

        let events = ui.key(&mut s, &atlas, KeyCode::Enter, None);
        assert!(
            events.contains(&Event::ButtonClick),
            "Enter on FocusId::Cycle must emit Event::ButtonClick"
        );
        assert!(events.contains(&Event::Changed));

        // 2. Focus a default/action button (e.g. Act::Done)
        ui.focus = Some(FocusId::Act(Act::Done));
        let events = ui.key(&mut s, &atlas, KeyCode::Space, None);
        assert!(
            events.contains(&Event::ButtonClick),
            "Space on FocusId::Act must emit Event::ButtonClick"
        );

        ui.focus = Some(FocusId::Act(Act::Done));
        let events = ui.key(&mut s, &atlas, KeyCode::Enter, None);
        assert!(
            events.contains(&Event::ButtonClick),
            "Enter on FocusId::Act must emit Event::ButtonClick"
        );
    }
}
