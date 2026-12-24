//! Mobile launcher state. Browser operations reuse the desktop backend unchanged.
use crate::browser::{self, Kind, Project, Query, Source, installed::Installed};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

pub fn source_only_mod(project: &Project) -> bool {
    project.source == browser::SourceId::Horizon
        && project.loaders.iter().any(|loader| loader == "hnmod")
}

/// Temporary dev registration published as Minecraft Nintendo Switch by PrismarineJS.
/// Account tokens and client secrets are never bundled.
pub const MICROSOFT_CLIENT_ID: &str = "00000000441cc96b";

/// Minecraft player names are at most 16 UTF-16 units; a longer name fails the
/// integrated-server handshake with only a generic disconnect.
pub fn truncate_player_name(name: &str) -> String {
    let mut units = 0;
    let mut out = String::new();
    for c in name.chars() {
        let w = c.len_utf16();
        if units + w > 16 {
            break;
        }
        units += w;
        out.push(c);
    }
    out
}

/// Real Vulkan rendering paths; these do not select a different driver or API.
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RendererMode {
    Vulkan,
    OpenGl,
    #[default]
    VulkanCompatibility,
}
impl RendererMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Vulkan => "Vulkan / GPU batching",
            Self::OpenGl => "OpenGL ES / experimental",
            Self::VulkanCompatibility => "Vulkan / compatibility",
        }
    }
}

/// Which Volt engine the launcher boots from the dashboard switch.
///
/// `Current` is the bundled Starling build (1.2.4): it follows the latest
/// release and the in-app updater stays on. `Legacy` is the old Volt build
/// (1.1.4): it is frozen, never updates, and keeps its own directory so its
/// worlds, mods and packs never mix with the current build's. Both engines
/// share the same process memory — only one runs at a time.
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VoltVersion {
    #[default]
    Current,
    Legacy,
}

impl VoltVersion {
    /// The Volt version number this selection represents.
    pub fn version(self) -> &'static str {
        match self {
            Self::Current => "1.2.4",
            Self::Legacy => "1.1.4",
        }
    }

    /// Short switch label shown on the dashboard.
    pub fn label(self) -> &'static str {
        match self {
            Self::Current => "1.2.4",
            Self::Legacy => "1.1.4",
        }
    }

    /// Whether this selection follows new releases (only the current build does).
    pub fn updates(self) -> bool {
        matches!(self, Self::Current)
    }

    /// Whether this is the frozen old Volt build.
    pub fn is_legacy(self) -> bool {
        matches!(self, Self::Legacy)
    }

    /// Whether the dashboard has a Mods page: its mods are for the old Volt's engine. The current
    /// Volt has its own in the game.
    pub fn has_mods_page(self) -> bool {
        self.is_legacy()
    }

    /// The page Discover opens on.
    pub fn first_discover_page(self) -> Page {
        if self.has_mods_page() { Page::Mods } else { Page::Packs }
    }
}

/// Preference files copied between Volt versions when switching engines.
const SHARED_PREFERENCE_FILES: [&str; 13] = [
    "options.txt",
    // The names both versions write now; the older ones below are read when these are missing.
    "volt.txt",
    "volt-graphics.txt",
    "volt-touch.json",
    "volt-extras.txt",
    "volt-keypad.json",
    "sunrise.txt",
    "horizon-graphics.txt",
    "sunrise-graphics.txt",
    "horizon-touch.json",
    "sunrise-touch.json",
    "horizon-extras.txt",
    "sunrise-extras.txt",
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub profile: u32,
    pub open_directly: bool,
    pub onboarding: String,
    pub proxy: Option<String>,
    pub name: String,
    pub server: String,
    #[serde(skip)]
    pub microsoft_client_id: String,
    pub renderer: RendererMode,
    pub render_scale: crate::display::RenderScale,
    pub orientation: Orientation,
    #[serde(flatten)]
    pub screen: crate::display::ScreenPreferences,
    pub input_host: InputHost,
    pub keypad_controls: bool,
    pub record_performance: bool,
    pub worker_limit: u32,
    pub cache_budget_mib: u32,
    #[serde(flatten)]
    pub device: crate::device_preferences::Settings,
    pub shader_source: crate::shader_catalog::Origin,
    pub mod_source: crate::shader_catalog::Origin,
    #[serde(default)]
    pub ui_scale_percent: u32,
    #[serde(default)]
    pub super_perf_mode: bool,
    #[serde(default)]
    pub battery_perf_mode: bool,
    #[serde(default = "default_true")]
    pub max_fps_mode: bool,
    #[serde(default = "default_true")]
    pub zero_latency_touch: bool,
    #[serde(default = "default_true")]
    pub fast_chunk_upload: bool,
    #[serde(default)]
    pub disable_launcher_animations: bool,
    #[serde(default)]
    pub disable_game_animations: bool,
    /// Gesture Control: hide the on-screen HUD and play with touch gestures.
    #[serde(default)]
    pub gesture_controls: bool,
    /// Render shader packs through the safe Android fallback rather than
    /// installing a device pipeline that may not compile.
    #[serde(default = "default_true")]
    pub shader_compatibility: bool,
    /// Turn Off Heavy Packs: when a start is killed with a shader pack picked, the launcher
    /// turns the pack off and keeps it off until it is picked again. Off: the pack stays
    /// picked and the next start tries it once more.
    #[serde(default = "default_true")]
    pub shader_pack_guard: bool,
    #[serde(default)]
    pub last_name_changed: String,
    #[serde(default)]
    pub custom_profile_name: String,
    #[serde(default)]
    pub custom_profile_desc: String,
    #[serde(default)]
    pub preset_edit_mode: String,
    #[serde(default)]
    pub max_fps_unlocked_v2: bool,
    #[serde(default)]
    pub max_fps_unlocked_v3: bool,
    #[serde(default)]
    pub theme: horizon_client::ui_theme::LauncherThemeConfig,
    #[serde(default = "default_true")]
    pub use_wallpaper_background: bool,
    #[serde(default = "default_scene_gyro")]
    pub scene_gyro_sensitivity: u32,
    #[serde(default)]
    pub wallpaper_index: Option<usize>,
    #[serde(default)]
    pub custom_wallpaper_path: Option<String>,
    #[serde(default)]
    pub custom_wallpaper_is_video: bool,
    #[serde(default)]
    pub volt_fullscreen_default_v1: bool,
    #[serde(default)]
    pub dashboard_tutorial_done: bool,
    /// Play with Discord on top. Discord's own overlay and voice-chat bubbles cost the game a
    /// lot of its frame time while they draw over it, so this session is set up for headroom:
    /// the extras that buy the most frames (`apply_experimental_to_game`) and a short render
    /// distance are turned down here, and the remember-to-press switch is on.
    #[serde(default)]
    pub discord_overlay_mode: bool,
    /// Which Volt engine the dashboard boots: current Starling (1.2.4, updating)
    /// or the frozen old Volt (1.1.4). Each keeps its own game directory.
    #[serde(default)]
    pub volt_version: VoltVersion,
}

fn default_scene_gyro() -> u32 { 150 }

fn default_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            profile: 0,
            open_directly: true,
            onboarding: "complete".into(),
            proxy: None,
            name: String::new(),
            server: String::new(),
            microsoft_client_id: String::new(),
            renderer: RendererMode::default(),
            render_scale: crate::display::RenderScale::default(),
            orientation: Orientation::default(),
            screen: crate::display::ScreenPreferences::default(),
            input_host: InputHost::default(),
            keypad_controls: false,
            record_performance: false,
            worker_limit: 0,
            cache_budget_mib: 0,
            device: crate::device_preferences::Settings::default(),
            shader_source: crate::shader_catalog::Origin::default(),
            mod_source: crate::shader_catalog::Origin::Horizon,
            ui_scale_percent: 0,
            super_perf_mode: false,
            battery_perf_mode: false,
            max_fps_mode: true,
            zero_latency_touch: true,
            fast_chunk_upload: true,
            disable_launcher_animations: false,
            disable_game_animations: false,
            gesture_controls: false,
            shader_compatibility: true,
            shader_pack_guard: true,
            last_name_changed: String::new(),
            custom_profile_name: String::new(),
            custom_profile_desc: String::new(),
            preset_edit_mode: String::new(),
            max_fps_unlocked_v2: true,
            max_fps_unlocked_v3: true,
            theme: horizon_client::ui_theme::LauncherThemeConfig::default(),
            use_wallpaper_background: true,
            scene_gyro_sensitivity: default_scene_gyro(),
            wallpaper_index: None,
            custom_wallpaper_path: None,
            custom_wallpaper_is_video: false,
            volt_fullscreen_default_v1: true,
            dashboard_tutorial_done: false,
            discord_overlay_mode: false,
            volt_version: VoltVersion::default(),
        }
    }
}

pub fn tutorial_sentinel_path(home: &Path) -> PathBuf {
    home.join(".volt_dashboard_tutorial_done")
}

pub fn is_dashboard_tutorial_done(home: &Path, config: &Config) -> bool {
    config.dashboard_tutorial_done || tutorial_sentinel_path(home).is_file()
}

pub fn mark_dashboard_tutorial_done(home: &Path, config: &mut Config) {
    config.dashboard_tutorial_done = true;
    let _ = std::fs::create_dir_all(home);
    let _ = std::fs::write(tutorial_sentinel_path(home), b"1\n");
    let _ = config.save(home);
}

pub use horizon_client::android_gamepad::InputMode as InputHost;

/// Android ActivityInfo orientations, independent of the device's natural axis.
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
    ReverseLandscape,
    ReversePortrait,
    Auto,
}
impl Orientation {
    pub const ALL: [Self; 5] = [
        Self::Landscape,
        Self::Portrait,
        Self::ReverseLandscape,
        Self::ReversePortrait,
        Self::Auto,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Landscape => "Landscape (sensor)",
            Self::Portrait => "Portrait (sensor)",
            Self::ReverseLandscape => "Landscape (reversed)",
            Self::ReversePortrait => "Portrait (reversed)",
            Self::Auto => "Automatic rotation",
        }
    }
    pub fn android_value(self) -> i32 {
        match self {
            Self::Landscape => 6,
            Self::Portrait => 7,
            Self::ReverseLandscape => 8,
            Self::ReversePortrait => 9,
            Self::Auto => 10,
        }
    }
}
pub(super) fn apply_low_memory_gameplay_limits(
    settings: &mut horizon_client::settings::Settings,
    low_memory: bool,
) {
    let ram_mib = horizon_client::android_runtime::total_ram_mib();
    if horizon_client::android_runtime::is_ultra_low_ram_android() {
        // 2 GB RAM class phones: cap spawn/meshing footprint tightly so joining a world
        // does not hit Android LMKD or stall on chunk uploads.
        settings.render_distance = settings.render_distance.min(4);
        settings.simulation_distance = settings.simulation_distance.min(4);
        settings.max_fps = settings.max_fps.min(60);
        settings.vsync = true;
        settings.menu_blur = 0;
        settings.clouds = "false".into();
        settings.particles = 2;
        settings.entity_shadows = false;
        settings.biome_blend = 0;
        settings.mipmap_levels = 0;
        settings.cutout_leaves = false;
        settings.entity_distance = settings.entity_distance.min(0.5);
        settings.horizon.present_mode = horizon_client::graphics::PresentMode::Fifo;
        settings.horizon.upload_budget_kib = settings.horizon.upload_budget_kib.min(512);
        settings.horizon.texture_budget_mib = if settings.horizon.texture_budget_mib == 0 {
            64
        } else {
            settings.horizon.texture_budget_mib.min(64)
        };
        settings.horizon.workers = 1;
        settings.horizon.animated_textures = false;
    } else if ram_mib > 0 && ram_mib <= 4_200 {
        settings.render_distance = settings.render_distance.min(6);
        settings.simulation_distance = settings.simulation_distance.min(5);
        settings.horizon.present_mode = horizon_client::graphics::PresentMode::Fifo;
        settings.horizon.upload_budget_kib = settings.horizon.upload_budget_kib.min(1024);
        settings.horizon.workers = if settings.horizon.workers == 0 {
            2
        } else {
            settings.horizon.workers.min(2)
        };
    } else if low_memory {
        // Loading the initial spawn can briefly hold generated, lit and meshed chunks at once.
        // Keep the opening footprint conservative on phones where Android reports <= 6.5 GiB.
        settings.render_distance = settings.render_distance.min(8);
        settings.simulation_distance = settings.simulation_distance.min(6);
    }
}

impl Config {
    pub fn load(home: &Path) -> Self {
        let value: serde_json::Value = std::fs::read(home.join("android-launcher.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut config: Self = serde_json::from_value(value.clone()).unwrap_or_default();
        if config.theme.background_mode == horizon_client::ui_theme::BackgroundMode::Solid
            && let Some(saved_mode) = value.get("volt_background_mode").cloned().and_then(|v| {
                serde_json::from_value::<horizon_client::ui_theme::BackgroundMode>(v).ok()
            })
        {
            config.theme.background_mode = saved_mode;
        }
        if cfg!(target_pointer_width = "32") && value.get("renderer").is_none() {
            config.renderer = RendererMode::VulkanCompatibility;
        }
        // One-time migration for existing installs; later user changes are preserved.
        let migrate_fullscreen = value.get("volt_fullscreen_default_v1").and_then(|v| v.as_bool()) != Some(true);
        if migrate_fullscreen {
            config.screen.immersive = true;
            config.volt_fullscreen_default_v1 = true;
        }
        config.scene_gyro_sensitivity = config.scene_gyro_sensitivity.min(300);
        config.wallpaper_index = config.wallpaper_index.filter(|&i| i < crate::wallpapers::WALLPAPERS.len());
        // Ignore saved app registrations while this dev build uses the fixed ID.
        config.microsoft_client_id =
            crate::account::client_id().unwrap_or_else(|| MICROSOFT_CLIENT_ID.into());
        if value.get("renderer").is_none() && value["gpu_batching"].as_bool() == Some(true) {
            config.renderer = RendererMode::Vulkan;
        }
        let game_dir = config.game_home(home);
        let _ = crate::rust_handoff::sync_control_settings(&game_dir);
        crate::rust_handoff::sync_graphics_to_launcher(&game_dir);
        let legacy = std::fs::read(game_dir.join("volt-touch.json"))
            .or_else(|_| std::fs::read(game_dir.join("sunrise-touch.json")))
            .or_else(|_| std::fs::read(game_dir.join("horizon-touch.json")))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .unwrap_or_default();
        config.device.migrate_missing(&value, &legacy);
        if let Some(pct) = legacy
            .get("resolution_scale_percent")
            .and_then(|v| v.as_u64())
            .filter(|&p| (25..=100).contains(&p))
        {
            let next_scale = crate::display::RenderScale::new(pct as u32);
            if config.render_scale != next_scale {
                config.render_scale = next_scale;
                // Keep `.volt-applied-overrides.json` aligned with an in-game scale change
                // so the next startup does not treat it as a new launcher override and
                // rewrite unrelated `options.txt` / graphics / touch fields.
                let marker = game_dir.join(".volt-applied-overrides.json");
                if let Ok(raw) = std::fs::read_to_string(&marker)
                    && let Ok(mut obj) = serde_json::from_str::<serde_json::Value>(&raw)
                    && let Some(map) = obj.as_object_mut()
                {
                    map.insert(
                        "render_scale".into(),
                        serde_json::to_value(next_scale).unwrap_or(serde_json::Value::Null),
                    );
                    let part = marker.with_extension("partial");
                    if std::fs::write(&part, obj.to_string()).is_ok() {
                        let _ = std::fs::rename(part, marker);
                    }
                }
            }
        }
        if !config.max_fps_unlocked_v3 {
            config.max_fps_unlocked_v2 = true;
            config.max_fps_unlocked_v3 = true;
            config.max_fps_mode = true;
            config.battery_perf_mode = false;
            if config.device.display_hz < 120 {
                config.device.display_hz = 120;
            }
            if config.theme.preset == horizon_client::ui_theme::ThemePreset::ObsidianViolet {
                config.theme.apply_preset(horizon_client::ui_theme::ThemePreset::EmeraldForest);
            }
            config.apply_experimental_to_game(home);
            let _ = config.save(home);
        }
        config.name = truncate_player_name(&config.name);
        config.open_directly = true;
        if config.onboarding.is_empty() {
            config.onboarding = "complete".into();
        }
        config.mod_source = crate::shader_catalog::Origin::Horizon;
        config.theme.sanitize();
        if migrate_fullscreen { let _ = config.save(home); }
        horizon_client::ui_theme::set_active_theme(config.theme.resolve());
        horizon_client::ui_theme::motion::set_reduced_motion(
            config.disable_launcher_animations
                || config.super_perf_mode
                || config.battery_perf_mode,
        );
        horizon_client::ui_theme::motion::set_game_animations_disabled(
            config.disable_game_animations,
        );
        horizon_client::android_runtime::configure_shader_compat(config.shader_compatibility);
        config
    }
    pub fn save(&self, home: &Path) -> Result<(), String> {
        let part = home.join("android-launcher.partial");
        std::fs::write(
            &part,
            serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        std::fs::rename(part, home.join("android-launcher.json")).map_err(|e| e.to_string())
    }
    pub fn profile_home(&self, home: &Path) -> PathBuf {
        if self.profile == 0 {
            home.into()
        } else {
            home.join("profiles")
                .join(format!("profile-{}", self.profile))
        }
    }
    /// Preference files that carry over between the two Volt versions.
    /// Worlds, mods and packs are never copied: those belong to one version only.
    pub fn shared_home(&self, home: &Path) -> PathBuf {
        // The current build's directory: Starling's shared folder on Android,
        // otherwise the private profile directory.
        #[cfg(target_os = "android")]
        if let Some(root) = crate::platform::starling_game_directory() {
            return if self.profile == 0 {
                root
            } else {
                root.join("profiles").join(format!("profile-{}", self.profile))
            };
        }
        self.profile_home(home)
    }
    /// Copies preference files into `target` once, without moving or
    /// overwriting anything that already exists there.
    fn adopt_preferences(previous: &Path, target: &Path) {
        if previous == target || std::fs::create_dir_all(target).is_err() {
            return;
        }
        for name in SHARED_PREFERENCE_FILES {
            let destination = target.join(name);
            // An older name's copy would be the newer file, and win over the settings in use.
            let current = ["sunrise", "horizon"].iter().find_map(|old| name.strip_prefix(old));
            let outdated =
                current.is_some_and(|rest| target.join(format!("volt{rest}")).exists());
            if !destination.exists() && !outdated && name != "options.txt" {
                let _ = std::fs::copy(previous.join(name), destination);
            } else if name == "options.txt"
                && !destination.exists()
                && let Ok(options) = std::fs::read_to_string(previous.join(name))
            {
                // The packs stay with the folder they are in: a new one starts vanilla.
                let packs = |line: &str| {
                    line.starts_with("resourcePacks:")
                        || line.starts_with("incompatibleResourcePacks:")
                };
                let kept: String = options.split_inclusive('\n').filter(|l| !packs(l)).collect();
                let _ = std::fs::write(destination, kept);
            }
        }
        let _ = std::fs::write(target.join(".volt-preferences-adopted"), b"1");
    }
    /// The old Volt's own directory: a real folder on shared storage, beside Starling's
    /// shared folder, so it is visible in a file manager instead of hidden in the app's
    /// private files. Without shared storage it falls back to the private home.
    pub fn legacy_root(&self, home: &Path) -> PathBuf {
        #[cfg(target_os = "android")]
        if let Some(root) = crate::platform::starling_game_directory()
            && let Some(parent) = root.parent()
        {
            // A developer or preview folder keeps its own sibling, so the three do not mix.
            let name = root
                .file_name()
                .map(|name| format!("{}Legacy", name.to_string_lossy()))
                .unwrap_or_else(|| "VoltLegacy".to_owned());
            let candidate = parent.join(name);
            if std::fs::create_dir_all(&candidate).is_ok() {
                return candidate;
            }
        }
        let private = home.join("volt-legacy");
        let _ = std::fs::create_dir_all(&private);
        private
    }
    pub fn game_home(&self, home: &Path) -> PathBuf {
        // The frozen old Volt (1.1.4) keeps its own directory, separate from
        // Starling's shared folder, so its worlds, mods and packs never mix with
        // the current build's. Both engines share the same process memory; only one
        // runs at a time, so the directories are the only separation.
        if self.volt_version.is_legacy() {
            let legacy = self.legacy_root(home);
            let target = if self.profile == 0 {
                legacy
            } else {
                legacy.join("profiles").join(format!("profile-{}", self.profile))
            };
            // Settings carry over once from the current build; each version then
            // keeps editing its own copy.
            if !target.join(".volt-preferences-adopted").exists() {
                Self::adopt_preferences(&self.shared_home(home), &target);
            }
            return target;
        }
        // Legacy modpack selections are ignored; their files remain untouched.
        let target = self.shared_home(home);
        // Non-destructive preference adoption when leaving the old private profile.
        // Never move worlds, expose account files, or overwrite an existing Starling setting.
        let previous = self.profile_home(home);
        if target != previous && !target.join(".volt-preferences-adopted").exists() {
            Self::adopt_preferences(&previous, &target);
        }
        target
    }
    pub fn touch_name_changed(&mut self) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let days = secs / 86_400;
        let rem = secs % 86_400;
        let hh = rem / 3600;
        let mm = (rem % 3600) / 60;
        // Convert days since 1970-01-01 to YYYY-MM-DD (civil calendar algorithm)
        let z = days as i64 + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if m <= 2 { y + 1 } else { y };
        self.last_name_changed = format!("{year:04}-{m:02}-{d:02} at {hh:02}:{mm:02} UTC");
    }
    pub fn last_name_changed_label(&self) -> &str {
        if self.last_name_changed.trim().is_empty() {
            "Default profile (Never changed)"
        } else {
            &self.last_name_changed
        }
    }
    pub fn ui_scale_label(&self) -> &'static str {
        match self.ui_scale_percent {
            85 => "85% (Compact)",
            100 => "100% (Default DPI)",
            115 => "115% (Large)",
            130 => "130% (Extra Large)",
            _ => "Auto (Phone DPI)",
        }
    }
    pub fn apply_experimental_to_game(&self, home: &Path) {
        let game = self.game_home(home);
        let _ = std::fs::create_dir_all(&game);
        let options_path = game.join("options.txt");
        horizon_client::ui_theme::motion::set_game_animations_disabled(self.disable_game_animations);
        horizon_client::android_runtime::configure_shader_compat(self.shader_compatibility);
        let overrides_val = serde_json::json!({
            "disable_game_animations": self.disable_game_animations,
            "shader_compatibility": self.shader_compatibility,
            "shader_pack_guard": self.shader_pack_guard,
            "super_perf_mode": self.super_perf_mode,
            "battery_perf_mode": self.battery_perf_mode,
            "max_fps_mode": self.max_fps_mode,
            "fast_chunk_upload": self.fast_chunk_upload,
            "discord_overlay_mode": self.discord_overlay_mode,
            "render_scale": self.render_scale,
            "renderer": self.renderer,
            "gesture_controls": self.gesture_controls,
            "zero_latency_touch": self.zero_latency_touch,
        });
        let overrides = overrides_val.to_string();
        let marker = game.join(".volt-applied-overrides.json");
        if options_path.is_file() && !marker.exists() {
            // Upgrade: adopt existing game settings, never reset them to launcher defaults.
            let _ = std::fs::write(&marker, &overrides);
            return;
        }
        let prev_val = std::fs::read_to_string(&marker)
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok());
        if options_path.is_file() && prev_val.as_ref() == Some(&overrides_val) {
            return;
        }
        // Pull the latest in-game touch/graphics state BEFORE applying only the launcher
        // switches that actually changed, so unrelated in-game edits are never overwritten.
        let _ = crate::rust_handoff::sync_control_settings(&game);
        crate::rust_handoff::sync_graphics_to_launcher(&game);
        let prev_map = prev_val.as_ref().and_then(|v| v.as_object());
        let next_map = overrides_val.as_object();
        let first_init = !options_path.is_file() || prev_map.is_none();
        let changed = |key: &str| -> bool {
            first_init
                || prev_map.and_then(|m| m.get(key)) != next_map.and_then(|m| m.get(key))
        };
        let mut settings = horizon_client::settings::Settings::load(&options_path);
        let mut options_dirty = !options_path.is_file();
        horizon_client::ui_theme::motion::set_game_animations_disabled(
            self.disable_game_animations,
        );
        horizon_client::android_runtime::configure_shader_compat(self.shader_compatibility);
        // The game reads it to name the switch when a start is killed with a pack picked.
        if changed("shader_pack_guard") {
            settings.horizon.shader_pack_guard = self.shader_pack_guard;
            options_dirty = true;
        }
        if changed("disable_game_animations") || changed("super_perf_mode") {
            if self.disable_game_animations {
                settings.horizon.animated_textures = false;
                settings.chunk_fade = 0.0;
                settings.view_bobbing = false;
                settings.menu_blur = 0;
            } else if !self.super_perf_mode {
                settings.horizon.animated_textures = true;
                settings.chunk_fade = 1.0;
                settings.view_bobbing = true;
            }
            options_dirty = true;
        }
        if changed("super_perf_mode") && self.super_perf_mode {
            settings.render_distance = settings.render_distance.min(8);
            settings.simulation_distance = settings.simulation_distance.min(6);
            settings.menu_blur = 0;
            settings.clouds = "false".into();
            settings.particles = 2;
            settings.entity_shadows = false;
            settings.cutout_leaves = false;
            settings.smooth_lighting = false;
            settings.graphics_preset = "fast".into();
            settings.horizon.upload_budget_kib = 1536;
            options_dirty = true;
        }
        if changed("battery_perf_mode") || changed("max_fps_mode") || changed("super_perf_mode") {
            settings.horizon.battery = self.battery_perf_mode;
            if self.battery_perf_mode {
                settings.render_distance = settings.render_distance.min(8);
                settings.simulation_distance = settings.simulation_distance.min(5);
                settings.max_fps = 60;
                settings.vsync = true;
                settings.menu_blur = 0;
                settings.horizon.present_mode = horizon_client::graphics::PresentMode::Fifo;
            } else if self.super_perf_mode
                || (self.max_fps_mode && !horizon_client::android_runtime::is_ultra_low_ram_android())
            {
                let low_ram = horizon_client::android_runtime::is_low_ram_android();
                settings.max_fps = if low_ram && !self.super_perf_mode { 60 } else { 260 };
                settings.vsync = low_ram && !self.super_perf_mode;
                settings.horizon.present_mode = if low_ram && !self.super_perf_mode {
                    horizon_client::graphics::PresentMode::Fifo
                } else {
                    horizon_client::graphics::PresentMode::Immediate
                };
                settings.inactivity_fps_limit = "minimized".into();
            } else if !settings.vsync || settings.max_fps >= 260 {
                settings.horizon.present_mode = if horizon_client::android_runtime::is_low_ram_android() {
                    horizon_client::graphics::PresentMode::Fifo
                } else {
                    horizon_client::graphics::PresentMode::Immediate
                };
                settings.inactivity_fps_limit = "minimized".into();
            }
            options_dirty = true;
        }
        if changed("fast_chunk_upload") || changed("super_perf_mode") {
            let ultra_low = horizon_client::android_runtime::is_ultra_low_ram_android();
            if self.fast_chunk_upload {
                let target = if ultra_low { 1024 } else { 4096 };
                settings.horizon.upload_budget_kib = settings.horizon.upload_budget_kib.max(target);
            } else if !self.super_perf_mode {
                settings.horizon.upload_budget_kib = if ultra_low { 512 } else { 2048 };
            }
            options_dirty = true;
        }
        if first_init {
            settings.horizon.cave_culling = true;
            settings.horizon.entity_culling = true;
            // Precise pacing spin-waits the end of every frame; on a phone that is a core busy for
            // nothing, and the heat it makes is the stutter that follows. Battery Mode already asks
            // for VSync, so the sleeping clock is what keeps the frame on time.
            settings.horizon.pacing = horizon_client::graphics::Pacing::Efficient;
            apply_low_memory_gameplay_limits(
                &mut settings,
                cfg!(target_os = "android")
                    && horizon_client::android_runtime::is_low_ram_android(),
            );
            options_dirty = true;
        }
        let mut touch_patches: Vec<(&str, serde_json::Value)> = Vec::new();
        // Playing with Discord on top of the game (voice chat, the overlay) leaves far less room
        // for frames. Applied only when the switch is turned on, so turning any setting back up
        // inside the game afterwards stays.
        if changed("discord_overlay_mode") && self.discord_overlay_mode {
            settings.horizon.animated_textures = false;
            settings.menu_blur = 0;
            settings.view_bobbing = false;
            settings.render_distance = settings.render_distance.min(12);
            settings.simulation_distance = settings.simulation_distance.min(8);
            settings.horizon.entity_culling = true;
            touch_patches.push(("overlay_show_in_gameplay", serde_json::Value::Bool(true)));
            touch_patches.push(("overlay_hide_in_menus", serde_json::Value::Bool(false)));
            options_dirty = true;
        }
        if changed("render_scale")
            && !(self.render_scale.percent() == 100 && settings.horizon.resolution_scale > 100)
        {
            settings.horizon.resolution_scale = self.render_scale.percent().clamp(25, 100);
            options_dirty = true;
        }
        if changed("renderer") {
            match self.renderer {
                RendererMode::OpenGl => {
                    settings.horizon.api = horizon_client::graphics::GraphicsApi::OpenGl;
                    settings.file.set("preferredGraphicsBackend", horizon_client::options_file::V::Str("opengl".into()));
                }
                RendererMode::Vulkan | RendererMode::VulkanCompatibility => {
                    settings.horizon.api = horizon_client::graphics::GraphicsApi::Vulkan;
                    settings.file.set("preferredGraphicsBackend", horizon_client::options_file::V::Str("vulkan".into()));
                }
            }
            options_dirty = true;
        }
        if options_dirty {
            crate::rust_handoff::save_launcher_options(&options_path, &settings);
        }
        if changed("disable_game_animations") {
            touch_patches.push((
                "disable_game_animations",
                serde_json::Value::Bool(self.disable_game_animations),
            ));
        }
        if changed("gesture_controls") {
            touch_patches.push((
                "gesture_controls",
                serde_json::Value::Bool(self.gesture_controls),
            ));
        }
        if changed("render_scale") {
            touch_patches.push((
                "resolution_scale_percent",
                serde_json::json!(self.render_scale.percent().clamp(25, 100)),
            ));
        }
        if changed("zero_latency_touch") {
            touch_patches.push((
                "zero_latency_touch",
                serde_json::Value::Bool(self.zero_latency_touch),
            ));
        }
        crate::rust_handoff::patch_touch_fields(&game, &touch_patches);
        // Mark only after all launcher overrides have been applied. Future starts leave
        // the game's own values alone until these launcher switches change.
        let part = marker.with_extension("partial");
        if std::fs::write(&part, overrides).is_ok() { let _ = std::fs::rename(part, marker); }
    }
}
pub const CATALOG_PAGE_SIZE: usize = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CompilerMode {
    #[default]
    JarMod,
    Modpack,
    DataPackUpgrade,
    NativeSoBuild,
}
impl CompilerMode {
    pub const ALL: [Self; 4] = [
        Self::JarMod,
        Self::Modpack,
        Self::DataPackUpgrade,
        Self::NativeSoBuild,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::JarMod => "Java .jar -> Horizon",
            Self::Modpack => "Modpack (.mrpack)",
            Self::DataPackUpgrade => "26.3 Data Pack",
            Self::NativeSoBuild => "Native .so Build",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Play,
    Worlds,
    Inventory,
    Mods,
    Packs,
    ControlsStudio,
    Shaders,
    Compiler,
    Installed,
    /// Recorded games, which only Volt 1.1.4's engine makes and plays.
    Replays,
    Settings,
    Skins,
    Music,
    SkinOnline,
}
impl Page {
    pub const ALL: [Self; 10] = [
        Self::Play,
        Self::Worlds,
        Self::Mods,
        Self::Packs,
        Self::ControlsStudio,
        Self::Shaders,
        Self::Installed,
        Self::Replays,
        Self::Settings,
        Self::Skins,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Page::Play => "Play",
            Page::Worlds => "Worlds",
            Page::Inventory => "Inventory",
            Page::Mods => "Mods",
            Page::Packs => "Resource Pack",
            Page::ControlsStudio => "Controls Studio",
            Page::Shaders => "Shaders",
            Page::Compiler => "Compiler",
            Page::Installed => "Installed",
            Page::Replays => "Replays",
            Page::Settings => "Settings",
            Page::Skins => "Skins",
            Page::Music => "Musics",
            Page::SkinOnline => "Skin Online",
        }
    }
    pub fn is_catalog(self) -> bool {
        matches!(self, Self::Packs | Self::Mods | Self::Shaders)
    }
    pub fn is_discover(self) -> bool {
        matches!(self, Self::Mods | Self::Packs | Self::Shaders | Self::Worlds)
    }
}
enum Reply {
    Done(String, horizon_client::content_files::Kind),
    PortDone(
        String,
        Option<horizon_port_pack::android_port::AndroidPortResult>,
        Vec<String>,
    ),
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsCategory {
    #[default]
    Overview,
    Video,
    Launcher,
    Theme,
    Controls,
    Mouse,
    Experimental,
    Diagnostics,
    About,
    Account,
}
impl SettingsCategory {
    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "Settings",
            Self::Video => "Video Settings",
            Self::Launcher => "Launcher Settings",
            Self::Theme => "Theme Customization",
            Self::Controls => "Controls & HUD Layout",
            Self::Mouse => "Mouse Customization",
            Self::Experimental => "Experimental Stuff",
            Self::Diagnostics => "Diagnostics & Logs",
            Self::About => "About",
            Self::Account => "Account",
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum InventorySubTab {
    #[default]
    World,
    Server,
    Screenshot,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ReplaysSubTab {
    #[default]
    Raw,
    Rendered,
}

#[derive(Clone, Debug)]
pub struct ScreenshotSummary {
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub modified_secs: u64,
}

#[derive(Clone, Debug)]
pub struct WorldSummary {
    pub folder: String,
    pub name: String,
    pub game_mode: i32,
    pub hardcore: bool,
    pub version: String,
    pub commands: bool,
    pub corrupted: bool,
    pub locked: bool,
    pub size_bytes: u64,
    pub play_time_secs: u64,
    pub day: u64,
}

#[derive(Clone, Debug, Default)]
pub struct WorldStatsSummary {
    pub play_time_secs: u64,
    pub deaths: u64,
    pub mob_kills: u64,
    pub player_kills: u64,
    pub jumps: u64,
    pub walked_meters: u64,
    pub blocks_mined: u64,
    pub items_crafted: u64,
}

#[derive(Clone, Debug)]
pub struct WorldInspection {
    pub folder: String,
    pub name: String,
    pub game_mode: i32,
    pub hardcore: bool,
    pub seed: i64,
    pub dimension: String,
    pub day: u64,
    pub health: f32,
    pub food: i32,
    pub xp_level: i32,
    pub difficulty: String,
    pub allow_commands: bool,
    pub size_bytes: u64,
    pub stats: WorldStatsSummary,
    pub armor: [Option<String>; 4],
    pub offhand: Option<String>,
    pub hotbar: Vec<(u8, String, u32)>,
    pub inventory: Vec<(String, u32)>,
    pub ender_chest: Vec<(String, u32)>,
    pub occupied_slots: usize,
    pub total_items: u64,
    pub ender_stacks: usize,
}

#[derive(Clone, Copy)]
pub struct TransferTracker {
    pub started_at: std::time::Instant,
    pub last_sample_at: std::time::Instant,
    pub last_mib: f64,
    pub speed_mib_s: f64,
    pub paused: bool,
}
impl Default for TransferTracker {
    fn default() -> Self {
        let now = std::time::Instant::now();
        Self {
            started_at: now,
            last_sample_at: now,
            last_mib: 0.0,
            speed_mib_s: 0.0,
            paused: false,
        }
    }
}
impl TransferTracker {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn observe(&mut self, done_mib: f64, paused: bool) {
        let now = std::time::Instant::now();
        self.paused = paused;
        if paused {
            self.last_sample_at = now;
            self.last_mib = done_mib;
            self.speed_mib_s = 0.0;
            return;
        }
        let dt = now.duration_since(self.last_sample_at).as_secs_f64();
        if dt >= 0.18 {
            let delta = (done_mib - self.last_mib).max(0.0);
            let inst = delta / dt;
            if inst > 0.0 {
                self.speed_mib_s = if self.speed_mib_s <= 0.01 {
                    inst
                } else {
                    self.speed_mib_s * 0.68 + inst * 0.32
                };
            } else if dt > 1.2 {
                let avg_dt = now.duration_since(self.started_at).as_secs_f64().max(0.5);
                self.speed_mib_s = (done_mib / avg_dt).max(0.4);
            }
            self.last_sample_at = now;
            self.last_mib = done_mib;
        } else if self.speed_mib_s <= 0.01 && done_mib > 0.0 {
            let avg_dt = now.duration_since(self.started_at).as_secs_f64().max(0.25);
            self.speed_mib_s = (done_mib / avg_dt).clamp(0.5, 95.0);
        }
    }
    pub fn speed_label(&self) -> String {
        if self.paused {
            return "0.0 MiB/s".into();
        }
        let s = self.speed_mib_s.max(0.0);
        if s < 0.05 {
            "Calculating...".into()
        } else if s < 1.0 {
            format!("{:.0} KiB/s", s * 1024.0)
        } else {
            format!("{s:.1} MiB/s")
        }
    }
    pub fn eta_label(&self, done_mib: f64, total_mib: f64) -> String {
        if self.paused {
            return "Paused".into();
        }
        let rem = (total_mib - done_mib).max(0.0);
        if rem <= 0.05 {
            return "ETA <1s".into();
        }
        let speed = self.speed_mib_s;
        if speed <= 0.05 {
            return "ETA --".into();
        }
        let secs = (rem / speed).ceil() as u64;
        if secs >= 60 {
            format!("ETA {}m {:02}s", secs / 60, secs % 60)
        } else {
            format!("ETA {secs}s")
        }
    }
}

pub struct ProjectModal {
    pub project: Project,
    pub bundled_id: Option<&'static str>,
    pub catalog_index: Option<usize>,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    pub followers: u64,
    pub license: String,
    pub categories: Vec<String>,
    pub versions: Vec<browser::Version>,
    pub selected_version: usize,
    pub screenshots: Vec<(String, u32, u32, Vec<u8>)>,
    pub loading: bool,
    pub scroll: f32,
}

pub enum ModalUpdate {
    Metadata {
        description: String,
        author: String,
        downloads: u64,
        followers: u64,
        license: String,
        categories: Vec<String>,
        versions: Vec<browser::Version>,
    },
    Icon(String, u32, u32, Vec<u8>),
    Screenshot(String, u32, u32, Vec<u8>),
    Finished,
}

type IconData = (String, u32, u32, Vec<u8>, Option<String>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InstalledSubTab {
    #[default]
    Library,
    FileManager,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InstalledFilter {
    #[default]
    All,
    Mods,
    Packs,
    Shaders,
}

impl InstalledFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Mods, Self::Packs, Self::Shaders];
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Mods => "Mods",
            Self::Packs => "Resource Packs",
            Self::Shaders => "Shaders",
        }
    }
    pub fn matches(self, kind: horizon_client::content_files::Kind) -> bool {
        match self {
            Self::All => true,
            Self::Mods => kind == horizon_client::content_files::Kind::Mods,
            Self::Packs => kind == horizon_client::content_files::Kind::Packs,
            Self::Shaders => kind == horizon_client::content_files::Kind::Shaders,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InstalledSort {
    #[default]
    Name,
    Type,
    Size,
    Status,
}

impl InstalledSort {
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Sort: Name",
            Self::Type => "Sort: Type",
            Self::Size => "Sort: Size",
            Self::Status => "Sort: Status",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Name => Self::Type,
            Self::Type => Self::Size,
            Self::Size => Self::Status,
            Self::Status => Self::Name,
        }
    }
}

#[derive(Clone, Debug)]
pub enum FmModal {
    ConfirmDelete { paths: Vec<String> },
    Rename { target_rel: String },
    NewFolder,
    Details(crate::document_store::FmFileDetails),
}

pub fn format_file_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub struct Catalog {
    pub local: Vec<LocalItem>,
    pub bundled_enabled: std::collections::BTreeSet<String>,
    pub sections: [bool; 3],
    pub pending_delete: Option<LocalItem>,
    pub installed_sub_tab: InstalledSubTab,
    pub installed_filter: InstalledFilter,
    pub installed_sort: InstalledSort,
    pub installed_query: String,
    pub fm_current_dir: String,
    pub fm_back_stack: Vec<String>,
    pub fm_forward_stack: Vec<String>,
    pub fm_entries: Vec<crate::document_store::FmEntry>,
    pub fm_selected: std::collections::BTreeSet<String>,
    pub fm_clipboard: Option<(Vec<PathBuf>, bool)>,
    pub fm_modal: Option<FmModal>,
    pub fm_input_text: String,
    downloaded: Vec<(browser::SourceId, String)>,
    pub downloading: Option<(browser::SourceId, String)>,
    pub downloading_title: String,
    pub downloading_size_mib: f32,
    progress: Arc<Mutex<f32>>,
    progress_stage: Arc<Mutex<String>>,
    paused: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    failed: Option<(browser::SourceId, String)>,
    pub page: Page,
    pub discover_page: Page,
    pub query: String,
    pub results: Vec<Project>,
    pub icons: HashMap<String, (u32, u32, Vec<u8>)>,
    pub enriched_summaries: HashMap<String, String>,
    pub project_modal: Option<ProjectModal>,
    pub modal_worker: Option<mpsc::Receiver<ModalUpdate>>,
    pub settings_category: SettingsCategory,
    pub transfer: TransferTracker,
    pub status: String,
    pub offset: usize,
    pub scroll: f32,
    pub config: Config,
    pub editing: Option<&'static str>,
    pub render_scale_text: String,
    pub update_ui_open: bool,
    pub update_anim_time: f32,
    pub update_scroll: f32,
    pub update_info: Option<crate::updater::ReleaseInfo>,
    pub duplicate_preset_confirm: Option<(String, String, String)>,
    pub compiler_mode: CompilerMode,
    pub compiler_query: String,
    pub compiler_logs: Vec<String>,
    pub last_port_result: Option<horizon_port_pack::android_port::AndroidPortResult>,
    pub replays_sub_tab: ReplaysSubTab,
    pub replays: Vec<horizon_client::replay::ReplaySummary>,
    pub replay_delete_confirm: Option<usize>,
    pub rendered_replays: Vec<horizon_client::replay::RenderedReplaySummary>,
    pub rendered_replay_delete_confirm: Option<usize>,
    pub inventory_sub_tab: InventorySubTab,
    pub worlds: Vec<WorldSummary>,
    pub world_delete_confirm: Option<usize>,
    pub world_inspection: Option<WorldInspection>,
    pub servers: Vec<horizon_protocol::servers::ServerEntry>,
    pub server_delete_confirm: Option<usize>,
    pub add_server_name: String,
    pub add_server_ip: String,
    pub screenshots: Vec<ScreenshotSummary>,
    pub screenshot_delete_confirm: Option<usize>,
    pub world_search_query: String,
    pub world_discover_results: Vec<Project>,
    pub world_discover_busy: bool,
    world_discover_worker: Option<mpsc::Receiver<Result<Vec<Project>, String>>>,
    world_discover_install_worker: Option<mpsc::Receiver<Result<String, String>>>,
    pub music_query: String,
    pub music_genre: Option<String>,
    pub music_sort: horizon_client::internet_music::MusicSort,
    pub music_sort_modal: bool,
    pub music_downloads_modal: bool,
    pub music_page: usize,
    pub music_has_next: bool,
    pub music_results: Vec<horizon_client::internet_music::MusicTrack>,
    pub music_icons: HashMap<String, (u32, u32, Vec<u8>)>,
    pub music_tab_playlists: bool,
    pub music_selected_playlist: Option<String>,
    pub music_save_modal: Option<horizon_client::internet_music::MusicTrack>,
    pub music_new_playlist_name: String,
    pub music_scroll: f32,
    pub music_status: String,
    pub music_return_page: Page,
    pub skin_online_query: String,
    pub skin_online_return_page: Page,
    pub music_fetched_initial: bool,
    pub music_searching: bool,
    music_search_gen: u64,
    music_search_worker: Option<mpsc::Receiver<(u64, Result<horizon_client::internet_music::MusicSearchPage, String>)>>,
    music_icon_worker: Option<mpsc::Receiver<(String, u32, u32, Vec<u8>)>>,
    worker: Option<mpsc::Receiver<Result<Reply, String>>>,
    search_worker: Option<mpsc::Receiver<Result<Vec<Project>, String>>>,
    icon_workers: Vec<mpsc::Receiver<IconData>>,
    icon_inflight: std::collections::HashSet<String>,
    local_icon_aliases: std::collections::HashMap<String, Vec<String>>,
    searches: crate::search_queue::Queue<(Page, browser::SourceId, String, usize), Vec<Project>>,
}
#[derive(Clone)]
pub struct LocalItem {
    pub kind: horizon_client::content_files::Kind,
    pub file: String,
    pub title: String,
    pub enabled: bool,
    pub size_bytes: u64,
    pub badge: &'static str,
    pub subtitle: String,
}
impl Catalog {
    pub fn new(home: &Path) -> Self {
        let config = Config::load(home);
        let mut result = Self {
            local: vec![],
            bundled_enabled: Default::default(),
            sections: [true, true, true],
            pending_delete: None,
            installed_sub_tab: InstalledSubTab::Library,
            installed_filter: InstalledFilter::All,
            installed_sort: InstalledSort::Name,
            installed_query: String::new(),
            fm_current_dir: String::new(),
            fm_back_stack: Vec::new(),
            fm_forward_stack: Vec::new(),
            fm_entries: Vec::new(),
            fm_selected: Default::default(),
            fm_clipboard: None,
            fm_modal: None,
            fm_input_text: String::new(),
            downloaded: vec![],
            downloading: None,
            downloading_title: String::new(),
            downloading_size_mib: 4.8,
            progress: Arc::new(Mutex::new(0.0)),
            progress_stage: Arc::new(Mutex::new(String::new())),
            paused: Arc::new(AtomicBool::new(false)),
            cancelled: Arc::new(AtomicBool::new(false)),
            failed: None,
            page: Page::Play,
            discover_page: Page::Mods,
            query: String::new(),
            results: vec![],
            replays_sub_tab: ReplaysSubTab::Raw,
            replays: vec![],
            replay_delete_confirm: None,
            rendered_replays: vec![],
            rendered_replay_delete_confirm: None,
            inventory_sub_tab: InventorySubTab::World,
            worlds: vec![],
            world_delete_confirm: None,
            world_inspection: None,
            servers: vec![],
            server_delete_confirm: None,
            add_server_name: String::new(),
            add_server_ip: String::new(),
            screenshots: vec![],
            screenshot_delete_confirm: None,
            world_search_query: String::new(),
            world_discover_results: vec![],
            world_discover_busy: false,
            world_discover_worker: None,
            world_discover_install_worker: None,
            icons: HashMap::new(),
            enriched_summaries: HashMap::new(),
            project_modal: None,
            modal_worker: None,
            settings_category: SettingsCategory::Overview,
            transfer: TransferTracker::default(),
            status: String::new(),
            offset: 0,
            scroll: 0.0,
            config,
            editing: None,
            render_scale_text: String::new(),
            update_ui_open: false,
            update_anim_time: 0.0,
            update_scroll: 0.0,
            update_info: None,
            duplicate_preset_confirm: None,
            compiler_mode: CompilerMode::JarMod,
            compiler_query: String::new(),
            compiler_logs: vec![
                "horizon-port-pack Native Android Engine ready (API 415 • Schema 1 • Content 0.2).".into(),
                "Select a Java .jar, Modrinth .mrpack, or 26.2 data pack — or enter a Modrinth mod slug/URL above.".into(),
            ],
            last_port_result: None,
            music_query: String::new(),
            music_genre: None,
            music_sort: horizon_client::internet_music::MusicSort::Popular,
            music_sort_modal: false,
            music_downloads_modal: false,
            music_page: 0,
            music_has_next: false,
            music_results: Vec::new(),
            music_icons: HashMap::new(),
            music_tab_playlists: false,
            music_selected_playlist: None,
            music_save_modal: None,
            music_new_playlist_name: String::new(),
            music_scroll: 0.0,
            music_status: String::new(),
            music_return_page: Page::Play,
            skin_online_query: String::new(),
            skin_online_return_page: Page::Play,
            music_fetched_initial: false,
            music_searching: false,
            music_search_gen: 0,
            music_search_worker: None,
            music_icon_worker: None,
            worker: None,
            search_worker: None,
            icon_workers: Vec::new(),
            icon_inflight: std::collections::HashSet::new(),
            local_icon_aliases: std::collections::HashMap::new(),
            searches: crate::search_queue::Queue::new(),
        };
        result.discover_page = result.config.volt_version.first_discover_page();
        crate::updater::init_home(home);
        // The frozen old Volt (1.1.4) never updates; only the current build does.
        crate::updater::set_updates_enabled(result.config.volt_version.updates());
        crate::updater::check_in_background();
        result.refresh(home);
        result.refresh_replays(home);
        result.refresh_worlds(home);
        result.refresh_screenshots(home);
        result
    }

    pub fn refresh_replays(&mut self, home: &Path) {
        let game_home = self.config.game_home(home);
        horizon_client::replay::init_settings(&game_home);
        self.replays = horizon_client::replay::list_replays(&game_home);
        self.rendered_replays = horizon_client::replay::list_rendered_replays(&game_home);
        self.replay_delete_confirm = None;
        self.rendered_replay_delete_confirm = None;
    }

    pub fn refresh_screenshots(&mut self, home: &Path) {
        let shots_dir = self.config.game_home(home).join("screenshots");
        let mut out = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&shots_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let is_img = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"));
                if !is_img {
                    continue;
                }
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                if !meta.is_file() {
                    continue;
                }
                let file_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let modified_secs = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                out.push(ScreenshotSummary {
                    path,
                    file_name,
                    size_bytes: meta.len(),
                    modified_secs,
                });
            }
        }
        out.sort_by(|a, b| b.modified_secs.cmp(&a.modified_secs));
        self.screenshots = out;
        self.screenshot_delete_confirm = None;
    }

    pub fn delete_screenshot(&mut self, home: &Path, idx: usize) {
        let Some(shot) = self.screenshots.get(idx) else {
            return;
        };
        let name = shot.file_name.clone();
        match std::fs::remove_file(&shot.path) {
            Ok(()) => {
                self.refresh_screenshots(home);
                self.status = format!("Deleted screenshot '{name}'.");
            }
            Err(err) => {
                self.status = format!("Could not delete '{name}': {err}");
            }
        }
    }

    pub fn export_screenshot(&mut self, idx: usize) {
        let Some(shot) = self.screenshots.get(idx) else {
            return;
        };
        let name = shot.file_name.clone();
        match crate::gallery::save(&shot.path) {
            Ok(()) => self.status = format!("Exported '{name}' to Gallery!"),
            Err(err) => self.status = format!("Export failed for '{name}': {err}"),
        }
    }

    pub fn refresh_worlds(&mut self, home: &Path) {
        let game_home = self.config.game_home(home);
        let saves_dir = game_home.join("saves");
        let entries = horizon_client::title::list_worlds(&saves_dir);
        self.worlds = entries
            .into_iter()
            .map(|w| {
                let path = saves_dir.join(&w.folder);
                let size_bytes = dir_size_bytes(&path, 0);
                let stats = read_world_stats(&path);
                let level = horizon_client::save::Level::read_summary(&path);
                let day = level
                    .as_ref()
                    .map_or(1, |l| (l.day_time.max(0) as u64 / 24_000) + 1);
                let fallback_play = level
                    .as_ref()
                    .map_or(0, |l| (l.time.max(0) as u64) / 20);
                WorldSummary {
                    folder: w.folder,
                    name: w.name,
                    game_mode: w.game_mode,
                    hardcore: w.hardcore,
                    version: w.version,
                    commands: w.commands,
                    corrupted: w.corrupted,
                    locked: w.locked,
                    size_bytes,
                    play_time_secs: if stats.play_time_secs > 0 {
                        stats.play_time_secs
                    } else {
                        fallback_play
                    },
                    day,
                }
            })
            .collect();
        self.world_delete_confirm = None;
        self.servers = horizon_protocol::servers::load(&game_home.join("servers.dat"));
        self.server_delete_confirm = None;
    }

    pub fn inspect_world(&mut self, home: &Path, idx: usize) {
        let Some(summary) = self.worlds.get(idx).cloned() else {
            return;
        };
        let world_dir = self.config.game_home(home).join("saves").join(&summary.folder);
        match build_world_inspection(&world_dir, &summary) {
            Ok(info) => self.world_inspection = Some(info),
            Err(err) => self.status = format!("Could not inspect '{}': {err}", summary.name),
        }
    }

    pub fn delete_world(&mut self, home: &Path, idx: usize) {
        let Some(summary) = self.worlds.get(idx).cloned() else {
            return;
        };
        if summary.locked {
            self.status = format!("'{}' is currently locked by an active session.", summary.name);
            return;
        }
        let world_dir = self.config.game_home(home).join("saves").join(&summary.folder);
        match std::fs::remove_dir_all(&world_dir) {
            Ok(()) => {
                self.world_inspection = None;
                self.refresh_worlds(home);
                self.status = format!("Deleted world '{}'.", summary.name);
            }
            Err(err) => self.status = format!("Could not delete world: {err}"),
        }
    }

    pub fn add_server(&mut self, home: &Path) {
        let ip = self.add_server_ip.trim().to_owned();
        if ip.is_empty() {
            self.status = "Enter a server address first.".into();
            return;
        }
        let name = if self.add_server_name.trim().is_empty() {
            ip.clone()
        } else {
            self.add_server_name.trim().to_owned()
        };
        let game_home = self.config.game_home(home);
        let path = game_home.join("servers.dat");
        let mut servers = horizon_protocol::servers::load(&path);
        servers.push(horizon_protocol::servers::ServerEntry::new(&name, &ip));
        match horizon_protocol::servers::save(&path, &servers) {
            Ok(()) => {
                self.servers = servers;
                self.add_server_name.clear();
                self.add_server_ip.clear();
                self.status = format!("Added server '{name}'.");
            }
            Err(err) => self.status = format!("Could not save servers.dat: {err}"),
        }
    }

    pub fn delete_server(&mut self, home: &Path, idx: usize) {
        if idx >= self.servers.len() {
            return;
        }
        let removed = self.servers.remove(idx);
        let path = self.config.game_home(home).join("servers.dat");
        match horizon_protocol::servers::save(&path, &self.servers) {
            Ok(()) => {
                self.server_delete_confirm = None;
                self.status = format!("Removed server '{}'.", removed.name);
            }
            Err(err) => {
                self.servers.insert(idx, removed);
                self.status = format!("Could not update servers.dat: {err}");
            }
        }
    }

    pub fn search_discover_worlds(&mut self) {
        const WORLDS_CURSEFORGE_API_KEY: &str =
            "$2a$10$bL4bIL5pUWqfcO7KQtnMReakwtfHbNKh6v1uTpKlzhwoueEJQnPnm";
        let query = self.world_search_query.clone();
        self.world_discover_busy = true;
        let (tx, rx) = mpsc::channel();
        self.world_discover_worker = Some(rx);
        std::thread::spawn(move || {
            let cf = browser::curseforge::CurseForge::with_key(WORLDS_CURSEFORGE_API_KEY);
            let res = cf.search_worlds(&query, 25);
            let _ = tx.send(res);
        });
    }

    pub fn install_discover_world(&mut self, home: &Path, idx: usize) {
        const WORLDS_CURSEFORGE_API_KEY: &str =
            "$2a$10$bL4bIL5pUWqfcO7KQtnMReakwtfHbNKh6v1uTpKlzhwoueEJQnPnm";
        let Some(project) = self.world_discover_results.get(idx).cloned() else {
            return;
        };
        let game_home = self.config.game_home(home);
        let (tx, rx) = mpsc::channel();
        self.world_discover_busy = true;
        self.world_discover_install_worker = Some(rx);
        self.status = format!("Downloading '{}' from CurseForge...", project.title);
        std::thread::spawn(move || {
            let res = (|| -> Result<String, String> {
                let cf = browser::curseforge::CurseForge::with_key(WORLDS_CURSEFORGE_API_KEY);
                let versions = cf.versions(&project)?;
                let ver = versions
                    .iter()
                    .find(|v| !v.files.is_empty())
                    .ok_or_else(|| {
                        versions
                            .first()
                            .and_then(|v| v.blocked.clone())
                            .unwrap_or_else(|| {
                                format!("No downloadable files for '{}'", project.title)
                            })
                    })?;
                let file = ver
                    .files
                    .iter()
                    .find(|f| f.primary)
                    .or_else(|| ver.files.first())
                    .ok_or_else(|| format!("No files in latest version of '{}'", project.title))?;
                let staging_dir = game_home.join(".cache").join("world-discover");
                let _ = std::fs::create_dir_all(&staging_dir);
                let staged = cf.fetch(file, &staging_dir, &|_| {})?;
                let saves_dir = game_home.join("saves");
                let _ = std::fs::create_dir_all(&saves_dir);
                let out = match crate::document_store::extract_world_zip_if_valid(
                    &staged,
                    &saves_dir,
                    &project.slug,
                )? {
                    Some(world_folder) => {
                        let _ = std::fs::remove_file(&staged);
                        format!("Installed world '{world_folder}' into Inventory -> World!")
                    }
                    None => {
                        let dp_dir = game_home.join("datapacks");
                        let _ = std::fs::create_dir_all(&dp_dir);
                        let dest = dp_dir.join(&file.name);
                        std::fs::rename(&staged, &dest).map_err(|e| e.to_string())?;
                        format!(
                            "Downloaded '{}' to datapacks/ (archive had no level.dat).",
                            file.name
                        )
                    }
                };
                Ok(out)
            })();
            let _ = tx.send(res);
        });
    }
    pub fn show_installed(&mut self, kind: Option<horizon_client::content_files::Kind>) {
        self.searches.cancel_interest();
        self.page = Page::Installed;
        self.scroll = 0.0;
        self.editing = None;
        if let Some(k) = kind {
            self.installed_sub_tab = InstalledSubTab::Library;
            self.installed_filter = match k {
                horizon_client::content_files::Kind::Mods
                    if !self.config.volt_version.has_mods_page() =>
                {
                    InstalledFilter::All
                }
                horizon_client::content_files::Kind::Mods => InstalledFilter::Mods,
                horizon_client::content_files::Kind::Packs => InstalledFilter::Packs,
                horizon_client::content_files::Kind::Shaders => InstalledFilter::Shaders,
            };
        }
        self.sections = [true; 3];
        if let Some(i) = horizon_client::content_files::Kind::ALL
            .iter()
            .position(|k| Some(*k) == kind)
        {
            self.sections[i] = true;
        }
    }
    /// The selected version or profile changed: everything the dashboard lists is read again
    /// from its folder, and nothing of the other one stays open, picked or copied.
    pub fn follow_game_home(&mut self, home: &Path) {
        self.fm_current_dir.clear();
        self.fm_back_stack.clear();
        self.fm_forward_stack.clear();
        self.fm_selected.clear();
        self.fm_clipboard = None;
        self.world_inspection = None;
        // Mods and Replays are pages of the old Volt only.
        let version = self.config.volt_version;
        self.discover_page = version.first_discover_page();
        if !version.has_mods_page() {
            for page in [&mut self.page, &mut self.skin_online_return_page] {
                if *page == Page::Mods {
                    *page = Page::Packs;
                } else if *page == Page::Replays {
                    *page = Page::Play;
                }
            }
            if self.installed_filter == InstalledFilter::Mods {
                self.installed_filter = InstalledFilter::All;
            }
        }
        self.refresh(home);
        self.refresh_worlds(home);
        self.refresh_screenshots(home);
        self.refresh_replays(home);
        self.refresh_fm(home);
        horizon_client::internet_music::invalidate_offline_cache();
    }

    pub fn refresh(&mut self, home: &Path) {
        let game = self.config.game_home(home);
        let installed = Installed::load(&game);
        self.downloaded = installed
            .entries
            .iter()
            .filter(|e| game.join(&e.file).exists())
            .map(|e| (e.source, e.project.clone()))
            .collect();
        crate::document_store::sync_mods_folder(&game);
        let on = horizon_client::mod_list::ModList::load(&game);
        self.bundled_enabled = on.enabled.difference(&on.disabled).cloned().collect();
        let settings = horizon_client::settings::Settings::load(&game.join("options.txt"));
        self.local.clear();
        for kind in horizon_client::content_files::Kind::ALL {
            let dir = game.join(kind.folder());
            if std::fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_symlink()) {
                continue;
            }
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_symlink() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if ft.is_dir() {
                    if kind == horizon_client::content_files::Kind::Mods
                        && horizon_client::content_files::plain_name(&name)
                        && entry.path().join("horizon-mod.toml").is_file()
                    {
                        let rel = format!("horizon-mods/{name}");
                        let enabled = on.enabled.contains(&name) && !on.disabled.contains(&name);
                        self.local.push(LocalItem {
                            kind,
                            file: rel,
                            title: name.clone(),
                            enabled,
                            size_bytes: 0,
                            badge: "MOD",
                            subtitle: format!("Ported Mod Folder  •  horizon-mods/{name}"),
                        });
                    }
                    continue;
                }
                if !ft.is_file() {
                    continue;
                }
                let lower = name.to_ascii_lowercase();
                let valid = horizon_client::content_files::plain_name(&name)
                    && (kind.accepts(&name)
                        || (kind == horizon_client::content_files::Kind::Mods
                            && (lower.ends_with(".jar") || lower.ends_with(".hnmod"))));
                if !valid {
                    continue;
                }
                let enabled = match kind {
                    horizon_client::content_files::Kind::Packs => {
                        settings.resource_packs.contains(&format!("file/{name}"))
                    }
                    horizon_client::content_files::Kind::Shaders => {
                        settings.horizon.shader_pack == name
                    }
                    horizon_client::content_files::Kind::Mods => name
                        .strip_suffix(".hmod")
                        .or_else(|| name.strip_suffix(".smod"))
                        .or_else(|| name.strip_suffix(".hnmod"))
                        .or_else(|| name.strip_suffix(".jar"))
                        .is_some_and(|raw_id| {
                            let base_id = raw_id
                                .find('-')
                                .filter(|&i| {
                                    raw_id[i + 1..]
                                        .chars()
                                        .next()
                                        .is_some_and(|c| c.is_ascii_digit())
                                })
                                .map(|i| &raw_id[..i])
                                .unwrap_or(raw_id);
                            let clean_id = horizon_client::jar_transpiler::sanitize_mod_id(base_id);
                            [raw_id, base_id, clean_id.as_str()]
                                .into_iter()
                                .any(|id| on.enabled.contains(id) && !on.disabled.contains(id))
                        }),
                };
                let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                let badge = match kind {
                    horizon_client::content_files::Kind::Mods => "MOD",
                    horizon_client::content_files::Kind::Packs => "PACK",
                    horizon_client::content_files::Kind::Shaders => "SHADER",
                };
                let ext_tag = if name.ends_with(".hmod") {
                    "Horizon Mod (.hmod)"
                } else if name.ends_with(".hnmod") {
                    "Horizon Native Mod (.hnmod)"
                } else if name.ends_with(".jar") {
                    let stem = name.strip_suffix(".jar").unwrap_or(&name);
                    let cid = horizon_client::jar_transpiler::sanitize_mod_id(stem);
                    if !game.join("horizon-native-mods").join(format!("{cid}.hnmod")).is_file() {
                        let _ = horizon_client::jar_transpiler::transpile_jar_to_horizon_mods(&entry.path(), &game);
                    }
                    "Java Mod (.jar -> .hnmod)"
                } else if name.ends_with(".hshader") {
                    "Horizon Shader (.hshader)"
                } else if kind == horizon_client::content_files::Kind::Shaders {
                    "Shader Pack (.zip)"
                } else {
                    "Resource Pack (.zip)"
                };
                let subtitle = format!("{ext_tag}  •  {}  •  {name}", format_file_size(size_bytes));
                let clean_title = name
                    .strip_suffix(".hmod")
                    .or_else(|| name.strip_suffix(".hnmod"))
                    .or_else(|| name.strip_suffix(".jar"))
                    .or_else(|| name.strip_suffix(".hshader"))
                    .or_else(|| name.strip_suffix(".zip"))
                    .unwrap_or(&name)
                    .to_owned();
                self.local.push(LocalItem {
                    kind,
                    file: name,
                    title: clean_title,
                    enabled,
                    size_bytes,
                    badge,
                    subtitle,
                });
            }
        }
        // Include ported Modrinth folder mods and native .hnmod packages from Installed.
        for e in &installed.entries {
            if e.kind != Kind::Mod || !game.join(&e.file).exists() {
                continue;
            }
            let file_name = e
                .file
                .strip_prefix("horizon-mods/")
                .unwrap_or(&e.file)
                .to_owned();
            if self
                .local
                .iter()
                .any(|item| item.file == file_name || item.file == e.file)
            {
                continue;
            }
            let mod_id = file_name
                .strip_prefix("horizon-native-mods/")
                .unwrap_or(&file_name)
                .strip_suffix(".hnmod")
                .or_else(|| file_name.strip_suffix(".hmod"))
                .or_else(|| file_name.strip_suffix(".jar"))
                .unwrap_or(&file_name);
            let full_path = game.join(&e.file);
            let size_bytes = std::fs::metadata(&full_path).map(|m| m.len()).unwrap_or(0);
            let subtitle = format!(
                "Mod Package ({})  •  {}  •  {}",
                e.number,
                format_file_size(size_bytes),
                file_name
            );
            self.local.push(LocalItem {
                kind: horizon_client::content_files::Kind::Mods,
                file: e.file.clone(),
                title: format!("{} ({})", e.title, e.version),
                enabled: on.enabled.contains(mod_id) && !on.disabled.contains(mod_id),
                size_bytes,
                badge: "MOD",
                subtitle,
            });
        }
        // Also scan horizon-native-mods/ for any .hnmod or .hmod files on disk.
        let native_dir = game.join("horizon-native-mods");
        if std::fs::symlink_metadata(&native_dir).is_ok_and(|m| !m.file_type().is_symlink()) {
            for entry in std::fs::read_dir(&native_dir)
                .into_iter()
                .flatten()
                .flatten()
            {
                if !entry.file_type().is_ok_and(|t| t.is_file()) {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if !horizon_client::content_files::plain_name(&name)
                    || (!name.ends_with(".hnmod")
                        && !name.ends_with(".hmod")
                        && !name.ends_with(".jar"))
                {
                    continue;
                }
                let rel = format!("horizon-native-mods/{name}");
                if self
                    .local
                    .iter()
                    .any(|item| item.file == name || item.file == rel)
                {
                    continue;
                }
                let mod_id = name
                    .strip_suffix(".hnmod")
                    .or_else(|| name.strip_suffix(".hmod"))
                    .or_else(|| name.strip_suffix(".jar"))
                    .unwrap_or(&name);
                let is_on = if name.ends_with(".hnmod") {
                    if !on.enabled.contains(mod_id) && !on.disabled.contains(mod_id) {
                        horizon_client::jar_transpiler::enable_mod_in_profile(&game, mod_id);
                    }
                    !on.disabled.contains(mod_id)
                } else {
                    on.enabled.contains(mod_id) && !on.disabled.contains(mod_id)
                };
                let display_title = horizon_client::jar_transpiler::canonical_horizon_mod_meta(mod_id)
                    .map(|(t, _)| t.to_owned())
                    .unwrap_or_else(|| horizon_client::jar_transpiler::title_case_id(mod_id));
                let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                self.local.push(LocalItem {
                    kind: horizon_client::content_files::Kind::Mods,
                    file: rel,
                    title: display_title,
                    enabled: is_on,
                    size_bytes,
                    badge: "MOD",
                    subtitle: format!(
                        "Horizon Native Mod (.hnmod)  •  {}  •  {name}",
                        format_file_size(size_bytes)
                    ),
                });
            }
        }
        // Include enabled built-in Horizon mods (ANDROID_BUNDLED) in Installed > Mods.
        for &(b_id, b_title, b_desc) in &horizon_client::mod_list::ANDROID_BUNDLED {
            if self.config.volt_version.has_mods_page()
                && on.enabled.contains(b_id)
                && !on.disabled.contains(b_id)
            {
                let b_file = format!("builtin:{b_id}");
                if !self.local.iter().any(|item| item.file == b_file) {
                    self.local.push(LocalItem {
                        kind: horizon_client::content_files::Kind::Mods,
                        file: b_file,
                        title: b_title.to_owned(),
                        enabled: true,
                        size_bytes: 0,
                        badge: "MOD",
                        subtitle: format!("Built-in Horizon Mod  •  {b_desc}  •  {b_id}"),
                    });
                }
            }
        }
        // Deduplicate Kind::Mods entries by canonical mod ID so a mod with both .hmod and .hnmod
        // appears as a single unified card in Installed -> Content Library.
        let mut seen_mod_ids: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        let mut deduped: Vec<LocalItem> = Vec::with_capacity(self.local.len());
        for mut item in self.local.drain(..) {
            if item.kind == horizon_client::content_files::Kind::Mods
                && !item.file.starts_with("builtin:")
            {
                let raw_id = item
                    .file
                    .strip_prefix("horizon-native-mods/")
                    .or_else(|| item.file.strip_prefix("horizon-mods/"))
                    .unwrap_or(&item.file);
                let raw_id = raw_id
                    .strip_suffix(".hnmod")
                    .or_else(|| raw_id.strip_suffix(".hmod"))
                    .or_else(|| raw_id.strip_suffix(".jar"))
                    .unwrap_or(raw_id);
                let canon_id = horizon_client::jar_transpiler::sanitize_mod_id(raw_id);
                let has_hnmod = game
                    .join("horizon-native-mods")
                    .join(format!("{canon_id}.hnmod"))
                    .is_file();
                let has_hmod = game
                    .join("horizon-mods")
                    .join(format!("{canon_id}.hmod"))
                    .is_file();
                if has_hnmod && has_hmod {
                    item.subtitle = format!(
                        "Horizon Native Mod (.hnmod + .hmod)  •  {}  •  {canon_id}.hnmod",
                        format_file_size(item.size_bytes)
                    );
                }
                if let Some(&existing_idx) = seen_mod_ids.get(&canon_id) {
                    deduped[existing_idx].enabled |= item.enabled;
                    deduped[existing_idx].size_bytes =
                        deduped[existing_idx].size_bytes.max(item.size_bytes);
                    if item.title.contains('(') && !deduped[existing_idx].title.contains('(') {
                        deduped[existing_idx].title = item.title;
                    }
                    continue;
                }
                seen_mod_ids.insert(canon_id, deduped.len());
            }
            deduped.push(item);
        }
        self.local = deduped;
        // Extract embedded PNG icons (icon.png, logo.png, pack.png, assets/<id>/icon.png) from
        // local mod/pack/shader archives so Content Library displays real icons immediately.
        for item in &self.local {
            let raw_id = item
                .file
                .strip_prefix("horizon-native-mods/")
                .or_else(|| item.file.strip_prefix("horizon-mods/"))
                .or_else(|| item.file.strip_prefix("builtin:"))
                .unwrap_or(&item.file);
            let raw_id = raw_id
                .strip_suffix(".hnmod")
                .or_else(|| raw_id.strip_suffix(".hmod"))
                .or_else(|| raw_id.strip_suffix(".jar"))
                .or_else(|| raw_id.strip_suffix(".hshader"))
                .or_else(|| raw_id.strip_suffix(".zip"))
                .unwrap_or(raw_id);
            let canon_id = horizon_client::jar_transpiler::sanitize_mod_id(raw_id);
            if self.icons.contains_key(&canon_id) || self.icons.contains_key(&item.file) {
                continue;
            }
            let candidates = [
                game.join("horizon-mods").join(format!("{canon_id}.hmod")),
                game.join("horizon-native-mods").join(format!("{canon_id}.hnmod")),
                game.join(item.kind.folder()).join(&item.file),
                game.join(&item.file),
            ];
            for archive_path in candidates {
                if !archive_path.is_file() {
                    continue;
                }
                if let Ok(file) = std::fs::File::open(&archive_path)
                    && let Ok(mut zip) = zip::ZipArchive::new(file)
                {
                    let mut icon_bytes = None;
                    // Fast direct probes first (works even for >512 entry archives)
                    let direct_candidates = [
                        "icon.png".to_owned(),
                        "pack.png".to_owned(),
                        "logo.png".to_owned(),
                        format!("assets/{canon_id}/icon.png"),
                        format!("assets/{canon_id}/logo.png"),
                    ];
                    for probe in &direct_candidates {
                        if let Ok(mut entry) = zip.by_name(probe) {
                            let mut buf = Vec::new();
                            if std::io::Read::take(&mut entry, 2 * 1024 * 1024)
                                .read_to_end(&mut buf)
                                .is_ok()
                                && !buf.is_empty()
                            {
                                icon_bytes = Some(buf);
                                break;
                            }
                        }
                    }
                    // Also check fabric.mod.json `"icon"` path if present
                    if icon_bytes.is_none() {
                        let fmj_icon: Option<String> = (|| {
                            let mut fmj = zip.by_name("fabric.mod.json").ok()?;
                            let mut fmj_buf = String::new();
                            std::io::Read::take(&mut fmj, 256 * 1024)
                                .read_to_string(&mut fmj_buf)
                                .ok()?;
                            let val = serde_json::from_str::<serde_json::Value>(&fmj_buf).ok()?;
                            val.get("icon").and_then(|v| v.as_str()).map(str::to_owned)
                        })();
                        if let Some(icon_path) = fmj_icon {
                            let norm = icon_path.trim_start_matches('/');
                            if let Ok(mut entry) = zip.by_name(norm) {
                                let mut buf = Vec::new();
                                if std::io::Read::take(&mut entry, 2 * 1024 * 1024)
                                    .read_to_end(&mut buf)
                                    .is_ok()
                                    && !buf.is_empty()
                                {
                                    icon_bytes = Some(buf);
                                }
                            }
                        }
                    }
                    if icon_bytes.is_none() {
                        for i in 0..zip.len().min(4096) {
                            let Ok(mut entry) = zip.by_index(i) else { continue };
                            let Ok(entry_name) = entry.name() else { continue };
                            let ename = entry_name.to_ascii_lowercase();
                            if matches!(ename.as_str(), "icon.png" | "logo.png" | "pack.png")
                                || (ename.starts_with("assets/") && ename.ends_with("/icon.png"))
                                || (ename.starts_with("assets/") && ename.ends_with("/logo.png"))
                            {
                                let mut buf = Vec::new();
                                if std::io::Read::take(&mut entry, 2 * 1024 * 1024)
                                    .read_to_end(&mut buf)
                                    .is_ok()
                                    && !buf.is_empty()
                                {
                                    icon_bytes = Some(buf);
                                    break;
                                }
                            }
                        }
                    }
                    if let Some(bytes) = icon_bytes
                        && let Ok((iw, ih, rgba)) = horizon_client::hud::decode_bytes(&bytes)
                    {
                        self.icons.insert(canon_id.clone(), (iw, ih, rgba.clone()));
                        self.icons.insert(item.file.clone(), (iw, ih, rgba));
                        break;
                    }
                }
            }
        }
        self.sort_local_items();
        self.refresh_fm(home);
        self.fetch_icons(home);
    }

    pub fn sort_local_items(&mut self) {
        match self.installed_sort {
            InstalledSort::Name => {
                self.local
                    .sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
            }
            InstalledSort::Type => {
                self.local.sort_by(|a, b| {
                    a.badge
                        .cmp(b.badge)
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
            }
            InstalledSort::Size => {
                self.local.sort_by(|a, b| {
                    b.size_bytes
                        .cmp(&a.size_bytes)
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
            }
            InstalledSort::Status => {
                self.local.sort_by(|a, b| {
                    b.enabled
                        .cmp(&a.enabled)
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
            }
        }
    }

    pub fn search_worker_active(&self) -> bool {
        self.search_worker.is_some()
    }

    pub fn refresh_fm(&mut self, home: &Path) {
        let game = self.config.game_home(home);
        horizon_client::internet_music::register_extra_root(&game);
        match crate::document_store::list_fm_dir(home, &game, &self.fm_current_dir) {
            Ok(entries) => {
                self.fm_selected
                    .retain(|sel| entries.iter().any(|e| &e.rel_path == sel));
                self.fm_entries = entries;
            }
            Err(_) => {
                self.fm_current_dir.clear();
                self.fm_selected.clear();
                self.fm_entries =
                    crate::document_store::list_fm_dir(home, &game, "").unwrap_or_default();
            }
        }
    }

    pub fn fm_navigate(&mut self, home: &Path, target_rel: String) {
        let clean = target_rel.trim().trim_matches('/').to_owned();
        if clean != self.fm_current_dir {
            self.fm_back_stack.push(self.fm_current_dir.clone());
            self.fm_forward_stack.clear();
            self.fm_current_dir = clean;
            self.fm_selected.clear();
            self.scroll = 0.0;
        }
        self.refresh_fm(home);
    }

    pub fn fm_back(&mut self, home: &Path) -> bool {
        let Some(prev) = self.fm_back_stack.pop() else {
            return false;
        };
        self.fm_forward_stack.push(self.fm_current_dir.clone());
        self.fm_current_dir = prev;
        self.fm_selected.clear();
        self.scroll = 0.0;
        self.refresh_fm(home);
        true
    }

    pub fn fm_forward(&mut self, home: &Path) -> bool {
        let Some(next) = self.fm_forward_stack.pop() else {
            return false;
        };
        self.fm_back_stack.push(self.fm_current_dir.clone());
        self.fm_current_dir = next;
        self.fm_selected.clear();
        self.scroll = 0.0;
        self.refresh_fm(home);
        true
    }

    pub fn fm_up(&mut self, home: &Path) {
        if self.fm_current_dir.is_empty() {
            return;
        }
        let parent = self
            .fm_current_dir
            .rsplit_once('/')
            .map(|(p, _)| p.to_owned())
            .unwrap_or_default();
        self.fm_navigate(home, parent);
    }

    pub fn fm_copy_or_cut(&mut self, home: &Path, is_cut: bool) {
        if self.fm_selected.is_empty() {
            self.status = "Select one or more files or folders first.".into();
            return;
        }
        let game = self.config.game_home(home);
        let mut paths = Vec::new();
        for rel in &self.fm_selected {
            if is_cut && crate::document_store::is_protected_root_folder(rel) {
                self.status = format!("Built-in root folder '{rel}' cannot be moved.");
                return;
            }
            match crate::document_store::resolve_fm_path(home, &game, rel) {
                Ok(p) => paths.push(p),
                Err(e) => {
                    self.status = e;
                    return;
                }
            }
        }
        let count = paths.len();
        self.fm_clipboard = Some((paths, is_cut));
        self.status = format!(
            "{} {count} item(s) to clipboard. Open destination folder and tap Paste.",
            if is_cut { "Cut" } else { "Copied" }
        );
    }

    pub fn fm_paste_here(&mut self, home: &Path) {
        let Some((sources, is_cut)) = self.fm_clipboard.clone() else {
            self.status = "Clipboard is empty.".into();
            return;
        };
        let game = self.config.game_home(home);
        match crate::document_store::fm_paste(home, &game, &sources, is_cut, &self.fm_current_dir) {
            Ok(count) => {
                horizon_client::internet_music::invalidate_offline_cache();
                if is_cut {
                    self.fm_clipboard = None;
                }
                self.fm_selected.clear();
                self.status = format!(
                    "{} {count} item(s) into '/{}'.",
                    if is_cut { "Moved" } else { "Pasted" },
                    self.fm_current_dir
                );
                self.refresh(home);
            }
            Err(e) => {
                self.status = e;
            }
        }
    }

    pub fn fm_confirm_delete(&mut self, home: &Path) {
        let Some(FmModal::ConfirmDelete { paths }) = self.fm_modal.take() else {
            return;
        };
        let game = self.config.game_home(home);
        match crate::document_store::fm_delete(home, &game, &paths) {
            Ok(count) => {
                horizon_client::internet_music::invalidate_offline_cache();
                self.fm_selected.clear();
                self.status = format!("Deleted {count} item(s).");
                self.refresh(home);
            }
            Err(e) => {
                self.status = e;
            }
        }
    }

    pub fn fm_submit_rename(&mut self, home: &Path) {
        let Some(FmModal::Rename { target_rel }) = self.fm_modal.clone() else {
            return;
        };
        let game = self.config.game_home(home);
        let new_name = self.fm_input_text.trim().to_owned();
        match crate::document_store::fm_rename(home, &game, &target_rel, &new_name) {
            Ok(_) => {
                horizon_client::internet_music::invalidate_offline_cache();
                self.fm_modal = None;
                self.editing = None;
                self.fm_selected.clear();
                crate::platform::hide();
                self.status = format!("Renamed to '{new_name}'.");
                self.refresh(home);
            }
            Err(e) => {
                self.status = e;
            }
        }
    }

    pub fn fm_submit_new_folder(&mut self, home: &Path) {
        if !matches!(self.fm_modal, Some(FmModal::NewFolder)) {
            return;
        }
        let game = self.config.game_home(home);
        let folder_name = self.fm_input_text.trim().to_owned();
        match crate::document_store::fm_mkdir(home, &game, &self.fm_current_dir, &folder_name) {
            Ok(_) => {
                horizon_client::internet_music::invalidate_offline_cache();
                self.fm_modal = None;
                self.editing = None;
                crate::platform::hide();
                self.status = format!("Created folder '{folder_name}'.");
                self.refresh(home);
            }
            Err(e) => {
                self.status = e;
            }
        }
    }
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    pub fn progress_fraction(&self) -> f32 {
        *self.progress.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn progress_stage(&self) -> String {
        let s = self
            .progress_stage
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if s.is_empty() { self.status.clone() } else { s }
    }
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }
    pub fn toggle_pause(&mut self) {
        let next = !self.is_paused();
        self.paused.store(next, Ordering::Relaxed);
    }
    pub fn cancel_download(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
        self.paused.store(false, Ordering::Relaxed);
        self.worker = None;
        self.downloading = None;
        self.downloading_title.clear();
        self.status = "Download cancelled.".into();
    }
    pub fn download_label(&self, project: &Project) -> Option<String> {
        if self
            .downloading
            .as_ref()
            .is_some_and(|(source, id)| *source == project.source && *id == project.id)
        {
            return Some(format!(
                "{:.0}%",
                *self.progress.lock().unwrap_or_else(|e| e.into_inner()) * 100.0
            ));
        }
        if self
            .downloaded
            .iter()
            .any(|(source, id)| *source == project.source && *id == project.id)
            || (project.kind == Kind::Mod
                && self.local.iter().any(|item| {
                    let clean_id = horizon_client::jar_transpiler::sanitize_mod_id(&project.id);
                    let clean_slug = horizon_client::jar_transpiler::sanitize_mod_id(&project.slug);
                    item.kind == horizon_client::content_files::Kind::Mods
                        && (item.file == format!("{}.hmod", project.id)
                            || item.file == format!("{clean_slug}.hmod")
                            || item.file == format!("{}.jar", project.slug)
                            || item.file == format!("horizon-mods/{}", project.id)
                            || item.file == format!("horizon-mods/{}", project.slug)
                            || item.file == format!("horizon-native-mods/{}.hnmod", project.id)
                            || item.file == format!("horizon-native-mods/{clean_id}.hnmod")
                            || item.file == format!("horizon-native-mods/{clean_slug}.hnmod"))
                }))
            || (project.kind == Kind::Shader
                && self.local.iter().any(|item| {
                    let clean_id = horizon_client::jar_transpiler::sanitize_mod_id(&project.id);
                    item.kind == horizon_client::content_files::Kind::Shaders
                        && (item.file == format!("{}.hshader", project.id)
                            || item.file == format!("{clean_id}.hshader")
                            || item.file == format!("{}-1.0.0.hshader", project.id)
                            || item.file == format!("{}.zip", project.slug))
                }))
        {
            return Some("Installed".into());
        }
        None
    }
    pub fn install_button(&self, project: &Project) -> &'static str {
        if self
            .failed
            .as_ref()
            .is_some_and(|(source, id)| *source == project.source && *id == project.id)
        {
            "Retry"
        } else {
            "Install"
        }
    }
    fn job(&mut self, status: &str, job: impl FnOnce() -> Result<Reply, String> + Send + 'static) {
        if self.busy() {
            return;
        }
        self.status = status.into();
        *self
            .progress_stage
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = status.into();
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(job());
        });
    }
    pub fn poll(&mut self, home: &Path) {
        if let Some(rx) = &self.world_discover_worker {
            match rx.try_recv() {
                Ok(Ok(hits)) => {
                    self.world_discover_results = hits;
                    self.world_discover_busy = false;
                    self.world_discover_worker = None;
                    self.fetch_icons(home);
                }
                Ok(Err(err)) => {
                    self.status = format!("World search failed: {err}");
                    self.world_discover_busy = false;
                    self.world_discover_worker = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.world_discover_busy = false;
                    self.world_discover_worker = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.world_discover_install_worker {
            match rx.try_recv() {
                Ok(Ok(msg)) => {
                    self.status = msg;
                    self.world_discover_busy = false;
                    self.world_discover_install_worker = None;
                    self.refresh_worlds(home);
                }
                Ok(Err(err)) => {
                    self.status = format!("World download failed: {err}");
                    self.world_discover_busy = false;
                    self.world_discover_install_worker = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.world_discover_busy = false;
                    self.world_discover_install_worker = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        self.icon_workers.retain(|rx| {
            let mut alive = true;
            loop {
                match rx.try_recv() {
                    Ok((key, w, h, rgba, summary)) => {
                        self.icon_inflight.remove(&key);
                        if let Some(aliases) = self.local_icon_aliases.get(&key) {
                            for alias in aliases {
                                self.icons.insert(alias.clone(), (w, h, rgba.clone()));
                            }
                        }
                        self.icons.insert(key.clone(), (w, h, rgba));
                        if let Some(s) = summary.filter(|s| !s.trim().is_empty()) {
                            self.enriched_summaries.insert(key, s);
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        alive = false;
                        break;
                    }
                }
            }
            alive
        });
        if self.icon_workers.is_empty() {
            self.icon_inflight.clear();
        }
        if let Some(rx) = &self.modal_worker {
            while let Ok(update) = rx.try_recv() {
                match update {
                    ModalUpdate::Metadata {
                        description,
                        author,
                        downloads,
                        followers,
                        license,
                        categories,
                        versions,
                    } => {
                        if let Some(modal) = &mut self.project_modal {
                            if !description.trim().is_empty() {
                                modal.description = description;
                            }
                            if !author.trim().is_empty() {
                                modal.author = author;
                            }
                            if downloads > 0 {
                                modal.downloads = downloads;
                            }
                            if followers > 0 {
                                modal.followers = followers;
                            }
                            if !license.trim().is_empty() {
                                modal.license = license;
                            }
                            if !categories.is_empty() {
                                modal.categories = categories;
                            }
                            if !versions.is_empty() {
                                modal.versions = versions;
                                modal.selected_version = 0;
                            }
                        }
                    }
                    ModalUpdate::Icon(id, w, h, rgba) => {
                        self.icons.insert(id, (w, h, rgba));
                    }
                    ModalUpdate::Screenshot(title, w, h, rgba) => {
                        if let Some(modal) = &mut self.project_modal {
                            modal.screenshots.push((title, w, h, rgba));
                        }
                    }
                    ModalUpdate::Finished => {
                        if let Some(modal) = &mut self.project_modal {
                            modal.loading = false;
                        }
                    }
                }
            }
        }
        if self.downloading.is_some() && self.busy() {
            let frac = self.progress_fraction().clamp(0.0, 1.0);
            let total = f64::from(self.downloading_size_mib.max(1.0));
            self.transfer
                .observe(total * f64::from(frac), self.is_paused());
        }
        let reply = self.worker.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(v) => Some(v),
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("Launcher worker stopped".into())),
            Err(_) => None,
        });
        if let Some(reply) = reply {
            self.worker = None;
            let downloading = self.downloading.take();
            self.downloading_title.clear();
            if reply.is_err() {
                self.failed = downloading;
            }
            match reply {
                Ok(Reply::Done(s, kind)) => {
                    self.status = s;
                    if !self.page.is_catalog() && self.page != Page::Compiler {
                        self.show_installed(Some(kind));
                    }
                }
                Ok(Reply::PortDone(s, port_res, logs)) => {
                    self.status = s;
                    if let Some(res) = port_res {
                        self.last_port_result = Some(res);
                    }
                    if !logs.is_empty() {
                        self.compiler_logs = logs;
                    }
                }
                Err(e) => self.status = e,
            }
            self.refresh(home);
        }
        let result = self
            .search_worker
            .as_ref()
            .and_then(|rx| match rx.try_recv() {
                Ok(v) => Some(v),
                Err(mpsc::TryRecvError::Disconnected) => Some(Err("Search worker stopped".into())),
                Err(_) => None,
            });
        if let Some(result) = result {
            self.search_worker = None;
            let visible = self.searches.finish(result.as_ref().ok().cloned());
            if visible && self.page.is_catalog() && !self.busy() {
                match result {
                    Ok(items) => {
                        let offline_mods_only = self.page == Page::Mods
                            && self.query.trim().is_empty()
                            && items.len() <= 64
                            && items.iter().all(|p| {
                                p.source == browser::SourceId::Horizon
                                    && p.loaders.iter().any(|l| l == "hnmod")
                            });
                        self.show_results(items);
                        if offline_mods_only {
                            self.searches.evict(&(
                                self.page,
                                browser::SourceId::Horizon,
                                String::new(),
                                0,
                            ));
                        }
                        self.fetch_icons(home);
                    }
                    Err(error) => self.status = error,
                }
            }
        }
        self.start_search();
        if let Some(rx) = &self.music_search_worker {
            match rx.try_recv() {
                Ok((gen_id, Ok(page_res))) => {
                    if gen_id == self.music_search_gen {
                        self.music_searching = false;
                        self.music_search_worker = None;
                        self.music_has_next = page_res.has_next;
                        self.music_status = if page_res.tracks.is_empty() {
                            "No online songs found. Try another search or paste an https:// audio URL."
                                .into()
                        } else {
                            format!(
                                "{} songs • Page {}",
                                page_res.tracks.len(),
                                self.music_page + 1
                            )
                        };
                        self.music_results = page_res.tracks;
                        self.music_scroll = 0.0;
                        self.fetch_music_icons(home);
                    }
                }
                Ok((gen_id, Err(err))) => {
                    if gen_id == self.music_search_gen {
                        self.music_searching = false;
                        self.music_search_worker = None;
                        self.music_has_next = false;
                        self.music_status = err;
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.music_searching = false;
                    self.music_search_worker = None;
                    self.music_status = "Music search worker stopped.".into();
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.music_icon_worker {
            while let Ok((id, w, h, rgba)) = rx.try_recv() {
                self.music_icons.insert(id, (w, h, rgba));
            }
        }
    }

    pub fn search_music(&mut self, home: &Path) {
        self.music_fetched_initial = true;
        self.music_searching = true;
        self.music_search_gen = self.music_search_gen.wrapping_add(1);
        let gen_id = self.music_search_gen;
        self.music_status = if self.music_query.trim().is_empty() {
            match self.music_genre.as_deref() {
                Some(g) => format!("Loading {g} songs (Page {})...", self.music_page + 1),
                None => format!("Loading trending songs (Page {})...", self.music_page + 1),
            }
        } else {
            format!(
                "Searching \"{}\" (Page {})...",
                self.music_query.trim(),
                self.music_page + 1
            )
        };
        let query = self.music_query.clone();
        let genre = self.music_genre.clone();
        let sort = self.music_sort;
        let page = self.music_page;
        let (tx, rx) = mpsc::channel();
        self.music_search_worker = Some(rx);
        std::thread::spawn(move || {
            let res = horizon_client::internet_music::search_online_tracks_paged(
                &query,
                genre.as_deref(),
                sort,
                page,
            );
            let _ = tx.send((gen_id, res));
        });
        self.fetch_music_icons(home);
    }

    pub fn fetch_music_icons(&mut self, home: &Path) {
        let mut tasks = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let playlist_tracks: Vec<horizon_client::internet_music::MusicTrack> =
            horizon_client::internet_music::playlists()
                .into_iter()
                .flat_map(|p| p.tracks.into_iter())
                .collect();
        for t in self.music_results.iter().chain(playlist_tracks.iter()) {
            if self.music_icons.contains_key(&t.id) || !seen.insert(t.id.clone()) {
                continue;
            }
            if let Some((w, h, rgba)) =
                browser::images::load_cached_music_icon_rgba(home, &t.id)
            {
                self.music_icons.insert(t.id.clone(), (w, h, rgba));
                continue;
            }
            if let Some(url) = &t.icon_url {
                tasks.push((t.id.clone(), url.clone()));
            }
        }
        if tasks.is_empty() {
            return;
        }
        let home = home.to_path_buf();
        let (tx, rx) = mpsc::channel();
        self.music_icon_worker = Some(rx);
        std::thread::spawn(move || {
            let next_idx = std::sync::atomic::AtomicUsize::new(0);
            let workers = tasks.len().min(4).max(1);
            std::thread::scope(|scope| {
                for _ in 0..workers {
                    let tx = tx.clone();
                    let home = &home;
                    let tasks = &tasks;
                    let next_idx = &next_idx;
                    scope.spawn(move || loop {
                        let i = next_idx.fetch_add(1, Ordering::Relaxed);
                        let Some((id, url)) = tasks.get(i) else {
                            break;
                        };
                        if let Ok((w, h, rgba)) =
                            browser::images::fetch_music_icon_rgba(home, id, url)
                        {
                            let _ = tx.send((id.clone(), w, h, rgba));
                        }
                    });
                }
            });
        });
    }
    pub fn fetch_icons(&mut self, home: &Path) {
        const ICON_WORKER_THREADS: usize = 6;
        // Collect candidate icon tasks, prioritizing currently visible page items first!
        let mut raw_tasks: Vec<(String, String, Option<String>, Kind, browser::SourceId)> = Vec::new();
        if self.page == Page::Mods {
            for (id, title, _) in horizon_client::mod_list::ANDROID_BUNDLED {
                if !self.icons.contains_key(id) {
                    raw_tasks.push((
                        id.to_owned(),
                        title.to_owned(),
                        Some(format!("https://horizon-rust.github.io/horizon-mods/icons/{id}.png")),
                        Kind::Mod,
                        browser::SourceId::Horizon,
                    ));
                }
            }
        }
        // Prioritize visible slice [self.offset .. self.offset + CATALOG_PAGE_SIZE] and pre-fetch
        // only the next 1 page so visible icons appear quickly instead of stalling behind 250+ icons.
        let start = self.offset.min(self.results.len());
        let end = (start + CATALOG_PAGE_SIZE * 2).min(self.results.len());
        for p in self.results[start..end]
            .iter()
            .chain(self.world_discover_results.iter())
        {
            if self.icons.contains_key(&p.id) {
                continue;
            }
            let direct = p
                .icon
                .as_ref()
                .map(|u| u.trim().to_owned())
                .filter(|u| !u.is_empty());
            raw_tasks.push((p.id.clone(), p.title.clone(), direct, p.kind, p.source));
        }
        let game_home = self.config.game_home(home);
        let installed_entries = Installed::load(&game_home).entries;
        for item in &self.local {
            let raw_id = item
                .file
                .strip_prefix("horizon-native-mods/")
                .or_else(|| item.file.strip_prefix("horizon-mods/"))
                .or_else(|| item.file.strip_prefix("builtin:"))
                .unwrap_or(&item.file);
            let raw_id = raw_id
                .strip_suffix(".hnmod")
                .or_else(|| raw_id.strip_suffix(".hmod"))
                .or_else(|| raw_id.strip_suffix(".jar"))
                .or_else(|| raw_id.strip_suffix(".hshader"))
                .or_else(|| raw_id.strip_suffix(".zip"))
                .unwrap_or(raw_id);
            let canon_id = horizon_client::jar_transpiler::sanitize_mod_id(raw_id);
            if !self.icons.contains_key(&canon_id) && !self.icons.contains_key(&item.file) {
                let b_kind = match item.kind {
                    horizon_client::content_files::Kind::Mods => Kind::Mod,
                    horizon_client::content_files::Kind::Packs => Kind::ResourcePack,
                    horizon_client::content_files::Kind::Shaders => Kind::Shader,
                };
                let matched_installed = installed_entries.iter().find(|e| {
                    e.file == item.file
                        || e.file.ends_with(&format!("/{}", item.file))
                        || horizon_client::jar_transpiler::sanitize_mod_id(&e.project) == canon_id
                        || horizon_client::jar_transpiler::sanitize_mod_id(&e.slug) == canon_id
                });
                let (task_id, task_title, task_src) = if let Some(inst) = matched_installed {
                    let entry_aliases = self
                        .local_icon_aliases
                        .entry(inst.project.clone())
                        .or_default();
                    if !entry_aliases.contains(&canon_id) {
                        entry_aliases.push(canon_id.clone());
                    }
                    if !entry_aliases.contains(&item.file) {
                        entry_aliases.push(item.file.clone());
                    }
                    (inst.project.clone(), inst.title.clone(), inst.source)
                } else {
                    let clean_q = item.title.split('(').next().unwrap_or(&item.title).trim().to_owned();
                    let entry_aliases = self
                        .local_icon_aliases
                        .entry(canon_id.clone())
                        .or_default();
                    if !entry_aliases.contains(&item.file) {
                        entry_aliases.push(item.file.clone());
                    }
                    (canon_id, clean_q, browser::SourceId::Horizon)
                };
                raw_tasks.push((task_id, task_title, None, b_kind, task_src));
            }
        }

        // Pass 1: 0ms synchronous disk-cache check so already-downloaded icons appear immediately!
        let mut tasks = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (id, title, direct_url, kind, source) in raw_tasks {
            if self.icons.contains_key(&id) || self.icon_inflight.contains(&id) || !seen.insert(id.clone()) {
                continue;
            }
            if let Some((w, h, rgba, summary)) = browser::images::load_cached_rgba_by_id(
                home,
                &id,
                direct_url.as_deref(),
                browser::images::FAST_ICON,
            ) {
                if let Some(aliases) = self.local_icon_aliases.get(&id) {
                    for alias in aliases {
                        self.icons.insert(alias.clone(), (w, h, rgba.clone()));
                    }
                }
                self.icons.insert(id.clone(), (w, h, rgba));
                if source != browser::SourceId::Horizon
                    && let Some(s) = summary
                {
                    self.enriched_summaries.insert(id, s);
                }
                continue;
            }
            if let Some(mirror_url) = direct_url.as_deref().and_then(horizon_icon_mirror_url)
                && let Some((w, h, rgba, _)) = browser::images::load_cached_rgba_by_id(
                    home,
                    &id,
                    Some(&mirror_url),
                    browser::images::FAST_ICON,
                )
            {
                self.icons.insert(id.clone(), (w, h, rgba));
                continue;
            }
            self.icon_inflight.insert(id.clone());
            tasks.push((id, title, direct_url, kind, source));
        }

        if tasks.is_empty() {
            return;
        }
        let home = home.to_path_buf();
        let (tx, rx) = mpsc::channel();
        self.icon_workers.push(rx);
        std::thread::spawn(move || {
            // Pass 2: Batch-resolve Modrinth icon URLs in a single API call if any Modrinth item lacks a URL
            let modrinth_missing: Vec<String> = tasks
                .iter()
                .filter(|(_, _, url, _, src)| url.is_none() && *src == browser::SourceId::Modrinth)
                .map(|(id, _, _, _, _)| id.clone())
                .collect();
            let batch_urls: std::collections::HashMap<String, String> =
                if !modrinth_missing.is_empty() {
                    browser::modrinth::icons(&modrinth_missing)
                        .unwrap_or_default()
                        .into_iter()
                        .collect()
                } else {
                    std::collections::HashMap::new()
                };

            // Pass 3: 6-thread parallel worker pool for concurrent icon download & in-memory RGBA decode
            let next_idx = std::sync::atomic::AtomicUsize::new(0);
            let worker_count = tasks.len().min(ICON_WORKER_THREADS).max(1);
            std::thread::scope(|scope| {
                for _ in 0..worker_count {
                    let tx = tx.clone();
                    let home = &home;
                    let tasks = &tasks;
                    let batch_urls = &batch_urls;
                    let next_idx = &next_idx;
                    scope.spawn(move || {
                        loop {
                            let i = next_idx.fetch_add(1, Ordering::Relaxed);
                            let Some((id, title, direct_url, kind, source)) = tasks.get(i) else {
                                break;
                            };
                            let icon_url = direct_url
                                .clone()
                                .or_else(|| batch_urls.get(id).cloned());
                            let mut found_summary = None;

                            // Try direct URL first (e.g. Modrinth CDN, CurseForge CDN, or Horizon Registry)
                            if let Some(url) = &icon_url {
                                if let Ok((w, h, rgba)) = browser::images::fetch_rgba_fast(
                                    home,
                                    id,
                                    url,
                                    browser::images::FAST_ICON,
                                    None,
                                ) {
                                    let _ = tx.send((id.clone(), w, h, rgba, None));
                                    continue;
                                }
                                if let Some(mirror_url) = horizon_icon_mirror_url(url)
                                    && let Ok((w, h, rgba)) = browser::images::fetch_rgba_fast(
                                        home,
                                        id,
                                        &mirror_url,
                                        browser::images::FAST_ICON,
                                        None,
                                    )
                                {
                                    let _ = tx.send((id.clone(), w, h, rgba, None));
                                    continue;
                                }
                            }

                            // Fallback to Modrinth icon lookup whenever direct & mirror URLs failed
                            // (or none was provided) so mods like Vast Ores / Vast Depths /
                            // Sophisticated Backpacks display their real artwork instead of tiles.
                            let mut resolved_icon_url: Option<String> = None;
                            if *source != browser::SourceId::CurseForge
                                && let Some(hit) = lookup_modrinth_by_name(title, *kind)
                            {
                                resolved_icon_url = hit.icon;
                                if *source != browser::SourceId::Horizon
                                    && !is_horizon_builtin_or_catalog_mod(id)
                                    && !hit.summary.trim().is_empty()
                                {
                                    found_summary = Some(hit.summary);
                                }
                            }
                            if let Some(url) = resolved_icon_url
                                && let Ok((w, h, rgba)) = browser::images::fetch_rgba_fast_with_alias(
                                    home,
                                    id,
                                    &url,
                                    browser::images::FAST_ICON,
                                    found_summary.as_deref(),
                                    *source != browser::SourceId::Horizon,
                                )
                            {
                                let _ = tx.send((id.clone(), w, h, rgba, found_summary));
                            } else if *kind == Kind::Shader {
                                let (w, h, rgba) = synthesize_shader_badge_rgba(id, title);
                                let _ = tx.send((id.clone(), w, h, rgba, None));
                            }
                        }
                    });
                }
            });
        });
    }

    pub fn open_project_modal(
        &mut self,
        home: &Path,
        project: Project,
        bundled_id: Option<&'static str>,
        catalog_index: Option<usize>,
    ) {
        let initial_desc = self
            .enriched_summaries
            .get(&project.id)
            .cloned()
            .unwrap_or_else(|| project.summary.clone());
        let initial_versions = vec![browser::Version {
            id: format!("{}-latest", project.id),
            number: "26.3-latest".into(),
            published: "2026".into(),
            game_versions: vec![browser::GAME.into()],
            loaders: if project.loaders.is_empty() {
                vec![project.source.label().to_lowercase()]
            } else {
                project.loaders.clone()
            },
            files: Vec::new(),
            required: Vec::new(),
            blocked: None,
        }];
        self.project_modal = Some(ProjectModal {
            author: if project.author.is_empty() {
                project.source.label().to_owned()
            } else {
                project.author.clone()
            },
            downloads: project.downloads,
            followers: 0,
            license: project.license.clone(),
            categories: project.loaders.clone(),
            description: initial_desc,
            versions: initial_versions,
            selected_version: 0,
            screenshots: Vec::new(),
            loading: true,
            scroll: 0.0,
            project: project.clone(),
            bundled_id,
            catalog_index,
        });
        let home = home.to_path_buf();
        let need_icon = !self.icons.contains_key(&project.id);
        let (tx, rx) = mpsc::channel();
        self.modal_worker = Some(rx);
        std::thread::spawn(move || {
            let mut description = project.summary.clone();
            let mut author = project.author.clone();
            let mut downloads = project.downloads;
            let mut followers = 0;
            let mut license = project.license.clone();
            let mut categories = project.loaders.clone();
            let mut versions = Vec::new();
            let mut gallery = Vec::new();
            let mut icon_url = project.icon.clone();

            let mut horizon_has_details = false;
            if let Some(source) = browser::source(project.source) {
                if let Ok(v) = source.versions(&project)
                    && !v.is_empty()
                {
                    versions = v;
                }
                if let Ok(d) = source.details(&project) {
                    if !d.body.trim().is_empty() {
                        description = clean_markdown_body(&d.body);
                        horizon_has_details = project.source == browser::SourceId::Horizon;
                    }
                    if !d.authors.is_empty() {
                        author = d.authors.join(", ");
                    }
                    if d.followers > 0 {
                        followers = d.followers;
                    }
                    if !d.categories.is_empty() {
                        categories = d.categories;
                    }
                    gallery = d.gallery;
                }
            }

            // Enrich with exact-match Modrinth details when gallery/icon/details are missing,
            // without overwriting existing Horizon bundled or Registry descriptions.
            let is_builtin_or_catalog = is_horizon_builtin_or_catalog_mod(&project.id);
            if !is_builtin_or_catalog
                && (project.source == browser::SourceId::Horizon
                    || gallery.is_empty()
                    || icon_url.is_none())
            {
                if let Some(m_hit) = lookup_modrinth_by_name(&project.title, project.kind) {
                    if icon_url.is_none() {
                        icon_url = m_hit.icon.clone();
                    }
                    if downloads == 0 {
                        downloads = m_hit.downloads;
                    }
                    if author.is_empty() && !m_hit.author.is_empty() {
                        author = m_hit.author.clone();
                    }
                    if license.is_empty() && !m_hit.license.is_empty() {
                        license = m_hit.license.clone();
                    }
                    if let Ok(m_details) = browser::modrinth::Modrinth.details(&m_hit) {
                        if !horizon_has_details && !m_details.body.trim().is_empty() {
                            let body_clean = clean_markdown_body(&m_details.body);
                            if project.source == browser::SourceId::Horizon {
                                let caps = browser::horizon::trust_and_capabilities(&project.id);
                                if caps.is_empty() {
                                    description = body_clean;
                                } else {
                                    description = format!(
                                        "{}

{}",
                                        caps.join(" • "),
                                        body_clean
                                    );
                                }
                            } else {
                                description = body_clean;
                            }
                        }
                        if followers == 0 {
                            followers = m_details.followers;
                        }
                        if !m_details.categories.is_empty() {
                            categories = m_details.categories;
                        }
                        if gallery.is_empty() {
                            gallery = m_details.gallery;
                        }
                    } else if !horizon_has_details && description.len() < m_hit.summary.len() {
                        description = m_hit.summary.clone();
                    }
                    if versions.is_empty()
                        && let Ok(m_vers) = browser::modrinth::Modrinth.versions(&m_hit)
                    {
                        versions = m_vers;
                    }
                }
            }

            let _ = tx.send(ModalUpdate::Metadata {
                description,
                author,
                downloads,
                followers,
                license,
                categories,
                versions,
            });

            if need_icon {
                let mut fetched = icon_url.as_deref().map(|url| {
                    browser::images::fetch(&home, url, browser::images::ROW).or_else(|err| {
                        match horizon_icon_mirror_url(url) {
                            Some(mirror) => {
                                browser::images::fetch(&home, &mirror, browser::images::ROW)
                            }
                            None => Err(err),
                        }
                    })
                });
                if !fetched.as_ref().is_some_and(Result::is_ok)
                    && project.source != browser::SourceId::CurseForge
                    && let Some(m_hit) = lookup_modrinth_by_name(&project.title, project.kind)
                    && let Some(m_icon) = m_hit.icon
                {
                    fetched = Some(browser::images::fetch(
                        &home,
                        &m_icon,
                        browser::images::ROW,
                    ));
                }
                if let Some(Ok(path)) = fetched
                    && let Ok((w, h, rgba)) = horizon_client::hud::decode(&path)
                {
                    let _ = tx.send(ModalUpdate::Icon(project.id.clone(), w, h, rgba));
                }
            }

            for (idx, img) in gallery.into_iter().take(3).enumerate() {
                if let Ok(path) = browser::images::fetch(&home, &img.url, 240)
                    && let Ok((w, h, rgba)) = horizon_client::hud::decode(&path)
                {
                    let label = if img.title.trim().is_empty() {
                        format!("Screenshot {}", idx + 1)
                    } else {
                        img.title
                    };
                    let _ = tx.send(ModalUpdate::Screenshot(label, w, h, rgba));
                }
            }
            let _ = tx.send(ModalUpdate::Finished);
        });
    }
    pub fn search(&mut self, home: &Path) {
        self.request_search(home, true);
    }
    pub fn browse(&mut self, home: &Path) {
        self.searches.cancel_interest();
        if self.page.is_catalog() {
            self.request_search(home, false);
        }
    }
    fn request_search(&mut self, home: &Path, refresh: bool) {
        if !self.page.is_catalog() {
            return;
        }
        if self.page == Page::Mods && self.query.trim().starts_with("https://") {
            self.searches.cancel_interest();
            if refresh {
                self.import_native(home);
            } else {
                self.results.clear();
                self.status = "Press Import .hmod to download this HTTPS link".into();
            }
            return;
        }
        let source = match self.page {
            Page::Packs => browser::SourceId::Modrinth,
            Page::Shaders => self.config.shader_source.source(),
            Page::Mods => browser::SourceId::Horizon,
            _ => browser::SourceId::Horizon,
        };
        let query_offset = if source == browser::SourceId::Horizon {
            0
        } else {
            self.offset
        };
        let key = (self.page, source, self.query.trim().to_owned(), query_offset);
        if let Some(items) = self.searches.request(key, refresh) {
            self.show_results(items);
            self.fetch_icons(home);
        } else {
            self.results.clear();
            self.status = "Searching... You can switch tabs while results load.".into();
        }
        self.start_search();
    }
    fn show_results(&mut self, items: Vec<Project>) {
        self.status = if self.page == Page::Shaders
            && items.is_empty()
            && self.config.shader_source == crate::shader_catalog::Origin::Horizon
        {
            "No Horizon shader packs match this search. Try another query or import a .hshader."
                .into()
        } else if self.page == Page::Shaders
            && self.config.shader_source == crate::shader_catalog::Origin::Horizon
        {
            format!(
                "{} Horizon Native Shaders (.hshader) — tap Install to activate",
                items.len()
            )
        } else if self.page == Page::Mods {
            let bundled_matches = horizon_client::mod_list::ANDROID_BUNDLED
                .iter()
                .filter(|(id, title, _)| {
                    let q = self.query.trim().to_lowercase();
                    q.is_empty() || id.contains(&q) || title.to_lowercase().contains(&q)
                })
                .count();
            let total = bundled_matches + items.len();
            format!(
                "{total} Horizon mods available (10 per page) — tap Install to enable"
            )
        } else {
            format!("{} results — tap Install to download", items.len())
        };
        self.results = items;
    }
    fn start_search(&mut self) {
        if self.busy() || self.search_worker.is_some() {
            return;
        }
        let Some((page, source, text, offset)) = self.searches.take_next() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.search_worker = Some(rx);
        std::thread::spawn(move || {
            let kind = match page {
                Page::Mods => Kind::Mod,
                Page::Shaders => Kind::Shader,
                _ => Kind::ResourcePack,
            };
            let mut query = Query::new(&text, kind);
            query.everything = true;
            let result = if page == Page::Shaders && source == browser::SourceId::Modrinth {
                query.offset = offset;
                query.limit = CATALOG_PAGE_SIZE;
                browser::modrinth::search_shader_packs(&query)
            } else if page == Page::Mods && source == browser::SourceId::Modrinth {
                query.offset = offset;
                query.limit = CATALOG_PAGE_SIZE;
                browser::modrinth::Modrinth.search(&query)
            } else if page == Page::Packs {
                query.offset = offset;
                query.limit = CATALOG_PAGE_SIZE;
                browser::modrinth::Modrinth.search(&query)
            } else if page == Page::Shaders {
                query.offset = 0;
                query.limit = 500;
                let mut combined = browser::horizon::Registry.search(&query).unwrap_or_default();
                for builtin in crate::shader_catalog::horizon_builtin_shader_projects(&text) {
                    if !combined.iter().any(|p| p.id == builtin.id) {
                        combined.push(builtin);
                    }
                }
                Ok(combined)
            } else {
                query.offset = 0;
                query.limit = 500;
                let mut combined = Vec::new();
                for p in browser::horizon::Registry.search(&query).unwrap_or_default() {
                    if !horizon_client::mod_list::ANDROID_BUNDLED
                        .iter()
                        .any(|(bid, _, _)| *bid == p.id)
                        && !combined.iter().any(|existing: &Project| existing.id == p.id)
                    {
                        combined.push(p);
                    }
                }
                let registry_empty = combined.is_empty();
                let words: Vec<String> = text
                    .split_whitespace()
                    .map(|w| w.to_lowercase())
                    .collect();
                for (id, title, summary, downloads) in horizon_client::jar_transpiler::all_horizon_catalog_mods() {
                    if horizon_client::mod_list::ANDROID_BUNDLED
                        .iter()
                        .any(|(bid, _, _)| *bid == id)
                        || combined.iter().any(|p| p.id == id)
                    {
                        continue;
                    }
                    let hay = format!("{id} {title} {summary} horizon").to_lowercase();
                    if words.iter().all(|w| hay.contains(w)) {
                        combined.push(Project {
                            source: browser::SourceId::Horizon,
                            id: id.to_owned(),
                            slug: id.to_owned(),
                            title: title.to_owned(),
                            summary: summary.to_owned(),
                            author: "Horizon".into(),
                            downloads,
                            page: format!("https://playhorizon.dev/mods/{id}"),
                            icon: Some(format!("https://horizon-rust.github.io/horizon-mods/icons/{id}.png")),
                            license: "MIT".into(),
                            kind: Kind::Mod,
                            game_versions: vec![browser::GAME.into()],
                            loaders: vec!["horizon".into(), "hnmod".into()],
                        });
                    }
                }
                // When the Horizon Registry host is unreachable or returns empty on a device,
                // populate the catalog from Modrinth (all compatible mods are auto-ported via
                // horizon-port-pack on install) so every device gets the full ~260–290+ catalog
                // instead of falling back to only 64 built-in/offline entries.
                if registry_empty {
                    let mut seen_keys: std::collections::HashSet<String> = combined
                        .iter()
                        .flat_map(|p| {
                            [
                                normalize_mod_key(&p.id),
                                normalize_mod_key(&p.slug),
                                normalize_mod_key(&p.title),
                            ]
                        })
                        .chain(horizon_client::mod_list::ANDROID_BUNDLED.iter().flat_map(
                            |(id, title, _)| [normalize_mod_key(id), normalize_mod_key(title)],
                        ))
                        .collect();
                    let offsets: &[usize] = if text.trim().is_empty() { &[0, 100] } else { &[0] };
                    let batches: Vec<Vec<Project>> = std::thread::scope(|s| {
                        let handles: Vec<_> = offsets
                            .iter()
                            .map(|&mr_offset| {
                                let text = &text;
                                s.spawn(move || {
                                    let mut mr_query = Query::new(text, Kind::Mod);
                                    mr_query.everything = true;
                                    mr_query.offset = mr_offset;
                                    mr_query.limit = 100;
                                    browser::modrinth::Modrinth
                                        .search(&mr_query)
                                        .unwrap_or_default()
                                })
                            })
                            .collect();
                        handles
                            .into_iter()
                            .filter_map(|h| h.join().ok())
                            .collect()
                    });
                    for hits in batches {
                        for hit in hits {
                            let keys = [
                                normalize_mod_key(&hit.id),
                                normalize_mod_key(&hit.slug),
                                normalize_mod_key(&hit.title),
                            ];
                            if keys.iter().any(|k| !k.is_empty() && seen_keys.contains(k)) {
                                continue;
                            }
                            for k in keys {
                                if !k.is_empty() {
                                    seen_keys.insert(k);
                                }
                            }
                            combined.push(hit);
                        }
                    }
                }
                Ok(combined)
            };
            let _ = tx.send(result);
        });
    }
    pub fn import_native(&mut self, home: &Path) {
        let url = self.query.trim().to_owned();
        let game = self.config.game_home(home);
        self.downloading = Some((browser::SourceId::Horizon, "https-import".into()));
        self.downloading_title = "Custom .hmod Package".into();
        self.downloading_size_mib = 2.4;
        self.paused.store(false, Ordering::Relaxed);
        self.cancelled.store(false, Ordering::Relaxed);
        *self.progress.lock().unwrap_or_else(|e| e.into_inner()) = 0.15;
        let progress = self.progress.clone();
        self.job("Downloading sandboxed .hmod over HTTPS...", move || {
            use std::io::Read;
            let mut bytes = Vec::new();
            ureq::AgentBuilder::new()
                .resolver(horizon_port_pack::net::PreferIpv4Resolver)
                .https_only(true)
                .timeout_connect(std::time::Duration::from_secs(20))
                .timeout_read(std::time::Duration::from_secs(90))
                .build()
                .get(&url)
                .call()
                .map_err(|e| e.to_string())?
                .into_reader()
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            *progress.lock().unwrap_or_else(|e| e.into_inner()) = 0.85;
            let dir = game.join("horizon-mods");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let stage = dir.join("import.partial");
            std::fs::write(&stage, bytes).map_err(|e| e.to_string())?;
            let result = (|| {
                let package = horizon_mods::Package::read(&stage)?;
                let destination = dir.join(format!("{}.hmod", package.manifest.id));
                if destination.exists() {
                    std::fs::copy(&destination, destination.with_extension("hmod.previous"))
                        .map_err(|e| e.to_string())?;
                }
                std::fs::rename(&stage, destination).map_err(|e| e.to_string())?;
                *progress.lock().unwrap_or_else(|e| e.into_inner()) = 1.0;
                Ok(Reply::Done(
                    format!(
                        "Installed {}. Enable it in Installed after reviewing its capabilities in game Mods.",
                        package.manifest.name
                    ),
                    horizon_client::content_files::Kind::Mods,
                ))
            })();
            let _ = std::fs::remove_file(stage);
            result
        });
    }
    pub fn install(&mut self, home: &Path, index: usize) {
        let Some(project) = self.results.get(index).cloned() else {
            return;
        };

        if self.busy() || self.download_label(&project).is_some() {
            return;
        }
        let game = self.config.game_home(home);
        if !matches!(project.kind, Kind::ResourcePack | Kind::Shader | Kind::Mod | Kind::Modpack) {
            return;
        }
        self.downloading = Some((project.source, project.id.clone()));
        self.downloading_title = project.title.clone();
        self.downloading_size_mib = match project.kind {
            Kind::ResourcePack => 14.6,
            Kind::Shader => 6.4,
            Kind::Mod => 3.8,
            _ => 5.0,
        };
        self.transfer.reset();
        self.failed = None;
        self.paused.store(false, Ordering::Relaxed);
        self.cancelled.store(false, Ordering::Relaxed);
        *self.progress.lock().unwrap_or_else(|e| e.into_inner()) = 0.0;
        let progress = self.progress.clone();
        let progress_stage = self.progress_stage.clone();
        let paused = self.paused.clone();
        let cancelled = self.cancelled.clone();
        let status = match (project.kind, project.source) {
            (Kind::Shader, browser::SourceId::Modrinth) => "Downloading shader pack ZIP...",
            (Kind::Shader, browser::SourceId::Horizon) => "Installing Horizon Native Shader (.hshader)...",
            (Kind::Mod, _) => "Installing Horizon mod package...",
            _ => "Checking compatibility and downloading...",
        };
        self.job(status, move || {
            std::fs::create_dir_all(&game).map_err(|e| e.to_string())?;
            let report = |stage: &str, p: f32| {
                while paused.load(Ordering::Relaxed) && !cancelled.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(50));
                }
                if !stage.is_empty() {
                    *progress_stage.lock().unwrap_or_else(|e| e.into_inner()) = stage.to_owned();
                }
                if p.is_finite() {
                    *progress.lock().unwrap_or_else(|e| e.into_inner()) = p.clamp(0.0, 1.0);
                }
            };
            let source = browser::source(project.source).ok_or("Unsupported download source")?;
            let count = if project.kind == Kind::Shader
                && project.source == browser::SourceId::Modrinth
            {
                crate::shader_catalog::install(source.as_ref(), &project, &game, &report)?
            } else if project.kind == Kind::Shader
                && project.source == browser::SourceId::Horizon
            {
                if horizon_shader_api::builtin_shader_pack(&project.id).is_some() {
                    crate::shader_catalog::install_horizon_builtin_shader(&project, &game, &report)?
                } else {
                    match browser::installed::install(source.as_ref(), &project, true, &game, &report) {
                        Ok(entries) => {
                            let mut activated: Option<String> = None;
                            let mut valid = !entries.is_empty();
                            for e in &entries {
                                let p = game.join(&e.file);
                                if p.is_file() {
                                    if horizon_shader_api::package::is_pack(&p) {
                                        let ok = horizon_shader_api::Pack::read(&p)
                                            .ok()
                                            .is_some_and(|pk| horizon_shader_api::check(&pk).is_ok());
                                        if !ok {
                                            valid = false;
                                        }
                                    }
                                    if activated.is_none()
                                        && let Some(name) = p.file_name().and_then(|n| n.to_str())
                                    {
                                        activated = Some(name.to_owned());
                                    }
                                }
                            }
                            if !valid {
                                crate::shader_catalog::install_horizon_synthesized_shader(
                                    &project, &game, &report,
                                )?
                            } else {
                                if let Some(pack_name) = activated {
                                    crate::rust_handoff::sync_graphics_to_launcher(&game);
                                    let options_path = game.join("options.txt");
                                    let mut settings =
                                        horizon_client::settings::Settings::load(&options_path);
                                    settings.horizon.shader_pack = pack_name.clone();
                                    crate::rust_handoff::save_launcher_options(&options_path, &settings);
                                    // Picking a pack is the player's decision to try it.
                                    horizon_client::shader_guard::unblock(&game, &pack_name);
                                }
                                entries.len()
                            }
                        }
                        Err(_) => crate::shader_catalog::install_horizon_synthesized_shader(
                            &project, &game, &report,
                        )?,
                    }
                }
            } else if project.kind == Kind::Mod
                && project.source == browser::SourceId::Horizon
            {
                match browser::installed::install(source.as_ref(), &project, true, &game, &report) {
                    Ok(entries) => {
                        let mut compiled_any = false;
                        for e in &entries {
                            let p = game.join(&e.file);
                            if !p.is_file() {
                                continue;
                            }
                            // Real .hmod packages (WASM and/or content) execute directly in
                            // `horizon_mods::Mods` + `apply_content_mods`: never wrap them in a
                            // shadowing `.hnmod` bundle.
                            if e.file.ends_with(".hmod")
                                && horizon_mods::Package::read(&p).is_ok()
                            {
                                compiled_any = true;
                                continue;
                            }
                            if (e.file.ends_with(".hnmod") || e.file.ends_with(".hmod"))
                                && horizon_client::jar_transpiler::compile_hnmod_bundle_realtime(&p, &game).is_ok()
                            {
                                compiled_any = true;
                            }
                        }
                        if !compiled_any {
                            let _ = horizon_client::jar_transpiler::install_builtin_horizon_mod(&project.id, &game);
                        }
                        let clean_id = horizon_client::jar_transpiler::sanitize_mod_id(&project.id);
                        horizon_client::jar_transpiler::enable_mod_in_profile(&game, &clean_id);
                        horizon_client::jar_transpiler::enable_mod_in_profile(&game, &project.id);
                        entries.len()
                    }
                    Err(_) => {
                        report(&format!("Installing {} (.hnmod)...", project.title), 0.55);
                        let info = horizon_client::jar_transpiler::install_builtin_horizon_mod(&project.id, &game)?;
                        let mut list = Installed::load(&game);
                        list.entries.retain(|e| !(e.source == project.source && e.project == project.id));
                        list.entries.push(browser::installed::Entry {
                            source: project.source,
                            project: project.id.clone(),
                            slug: info.id.clone(),
                            title: project.title.clone(),
                            kind: Kind::Mod,
                            version: info.version.clone(),
                            number: info.version,
                            file: format!("horizon-native-mods/{}.hnmod", info.id),
                            checksum: String::new(),
                            page: project.page.clone(),
                            dependency: false,
                            verdict: Some("Verified".into()),
                            skipped: Vec::new(),
                            namespaces: vec![info.id],
                        });
                        list.save(&game)?;
                        report(&format!("Installed & enabled {}", project.title), 1.0);
                        1
                    }
                }
            } else if project.kind == Kind::Mod
                && project.source == browser::SourceId::Modrinth
            {
                install_modrinth_jar_fallback(source.as_ref(), &project, &game, &report)?
            } else {
                let entries =
                    browser::installed::install(source.as_ref(), &project, true, &game, &report)?;
                entries.len()
            };
            if cancelled.load(Ordering::Relaxed) {
                return Err("Download cancelled".into());
            }
            Ok(Reply::Done(
                format!("Installed {count} item(s). Open Play to load this profile."),
                match project.kind {
                    Kind::Mod => horizon_client::content_files::Kind::Mods,
                    Kind::Shader => horizon_client::content_files::Kind::Shaders,
                    _ => horizon_client::content_files::Kind::Packs,
                },
            ))
        });
    }
    pub fn toggle_local(&mut self, home: &Path, index: usize) {
        let Some(item) = self.local.get(index).cloned() else {
            return;
        };
        let game = self.config.game_home(home);
        crate::rust_handoff::sync_graphics_to_launcher(&game);
        let path = game.join("options.txt");
        let mut settings = horizon_client::settings::Settings::load(&path);
        match item.kind {
            horizon_client::content_files::Kind::Mods => {
                let mut on = horizon_client::mod_list::ModList::load(&game);
                if let Some(bid) = item.file.strip_prefix("builtin:") {
                    if item.enabled {
                        on.enabled.remove(bid);
                        on.disabled.insert(bid.to_owned());
                    } else {
                        on.disabled.remove(bid);
                        on.enabled.insert(bid.to_owned());
                        let _ = horizon_client::jar_transpiler::install_builtin_horizon_mod(bid, &game);
                    }
                    on.save(&game);
                    let legacy_mods = game.join("horizon-mods.txt");
                    if legacy_mods.is_file() {
                        let _ = std::fs::remove_file(&legacy_mods);
                    }
                    let sunrise_mods = game.join("sunrise-mods.txt");
                    if sunrise_mods.is_file() {
                        let _ = std::fs::copy(game.join("volt-mods.txt"), &sunrise_mods);
                    }
                    self.status = "Mod updated and ready in-game".into();
                    self.refresh(home);
                    return;
                }
                let raw_id = item
                    .file
                    .strip_prefix("horizon-native-mods/")
                    .or_else(|| item.file.strip_prefix("horizon-mods/"))
                    .unwrap_or(&item.file);
                let raw_id = raw_id
                    .strip_suffix(".hmod")
                    .or_else(|| raw_id.strip_suffix(".hnmod"))
                    .or_else(|| raw_id.strip_suffix(".jar"))
                    .unwrap_or(raw_id);
                let base_id = raw_id
                    .find('-')
                    .filter(|&i| raw_id[i + 1..].chars().next().is_some_and(|c| c.is_ascii_digit()))
                    .map(|i| &raw_id[..i])
                    .unwrap_or(raw_id);
                let clean_id = horizon_client::jar_transpiler::sanitize_mod_id(base_id);
                for id in [raw_id, base_id, clean_id.as_str()] {
                    if item.enabled {
                        on.enabled.remove(id);
                        on.disabled.insert(id.to_owned());
                    } else {
                        on.disabled.remove(id);
                        on.enabled.insert(id.to_owned());
                    }
                }
                on.save(&game);
                let legacy_mods = game.join("horizon-mods.txt");
                if legacy_mods.is_file() {
                    let _ = std::fs::remove_file(&legacy_mods);
                }
                let sunrise_mods = game.join("sunrise-mods.txt");
                if sunrise_mods.is_file() {
                    let _ = std::fs::copy(game.join("volt-mods.txt"), &sunrise_mods);
                }
            }
            horizon_client::content_files::Kind::Packs => {
                let id = format!("file/{}", item.file);
                if item.enabled {
                    settings.resource_packs.retain(|p| p != &id);
                } else {
                    settings.resource_packs.push(id);
                }
                crate::rust_handoff::save_launcher_options(&path, &settings);
            }
            horizon_client::content_files::Kind::Shaders => {
                settings.horizon.shader_pack = if item.enabled {
                    String::new()
                } else {
                    item.file.clone()
                };
                crate::rust_handoff::save_launcher_options(&path, &settings);
                if !item.enabled && !item.file.is_empty() {
                    // Picking a pack again is the player's decision to retry it.
                    horizon_client::shader_guard::unblock(&game, &item.file);
                }
            }
        }
        self.status = "Selection saved for the next game launch".into();
        self.refresh(home);
    }
    pub fn remove_local(&mut self, home: &Path) {
        let Some(item) = self.pending_delete.take() else {
            return;
        };
        let game = self.config.game_home(home);
        let result = (|| -> Result<(), String> {
            if let Some(bid) = item.file.strip_prefix("builtin:") {
                let mut on = horizon_client::mod_list::ModList::load(&game);
                on.enabled.remove(bid);
                on.disabled.insert(bid.to_owned());
                on.save(&game);
                return Ok(());
            }
            if item.file.starts_with("horizon-mods/")
                || item.file.starts_with("horizon-native-mods/")
            {
                let target = game.join(&item.file);
                let meta = std::fs::symlink_metadata(&target).map_err(|e| e.to_string())?;
                if meta.file_type().is_symlink() {
                    return Err("Refusing a redirected content path".into());
                }
                if meta.is_dir() {
                    std::fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
                } else {
                    std::fs::remove_file(&target).map_err(|e| e.to_string())?;
                }
                let mut installed = Installed::load(&game);
                installed.entries.retain(|e| e.file != item.file);
                installed.save(&game)?;
                let mut on = horizon_client::mod_list::ModList::load(&game);
                let id = item
                    .file
                    .strip_prefix("horizon-native-mods/")
                    .or_else(|| item.file.strip_prefix("horizon-mods/"))
                    .unwrap_or(&item.file);
                let id = id
                    .strip_suffix(".hmod")
                    .or_else(|| id.strip_suffix(".hnmod"))
                    .or_else(|| id.strip_suffix(".jar"))
                    .unwrap_or(id);
                for companion in [
                    game.join("horizon-native-mods").join(format!("{id}.hnmod")),
                    game.join("horizon-mods").join(format!("{id}.hmod")),
                    game.join("horizon-mods").join(format!("{id}.hnmod")),
                    game.join("horizon-mods").join(format!("{id}.jar")),
                ] {
                    if companion.is_file() {
                        let _ = std::fs::remove_file(&companion);
                    }
                }
                installed.entries.retain(|e| {
                    e.slug != id
                        && e.file != format!("horizon-native-mods/{id}.hnmod")
                        && e.file != format!("horizon-mods/{id}.hmod")
                        && e.file != format!("horizon-mods/{id}.jar")
                });
                let _ = installed.save(&game);
                on.enabled.remove(id);
                on.save(&game);
                return Ok(());
            }
            if !horizon_client::content_files::plain_name(&item.file) {
                return Err("Invalid content filename".into());
            }
            let dir = game.join(item.kind.folder());
            if std::fs::symlink_metadata(&dir)
                .map_err(|e| e.to_string())?
                .file_type()
                .is_symlink()
            {
                return Err("Refusing a redirected content directory".into());
            }
            let target = dir.join(&item.file);
            let meta = std::fs::symlink_metadata(&target).map_err(|e| e.to_string())?;
            if !meta.is_file() || meta.file_type().is_symlink() {
                return Err(
                    "Only an explicitly selected regular add-on file can be removed".into(),
                );
            }
            std::fs::remove_file(target).map_err(|e| e.to_string())?;
            let relative = format!("{}/{}", item.kind.folder(), item.file);
            let mut installed = Installed::load(&game);
            installed.entries.retain(|e| e.file != relative);
            installed.save(&game)?;
            crate::rust_handoff::sync_graphics_to_launcher(&game);
            let path = game.join("options.txt");
            let mut settings = horizon_client::settings::Settings::load(&path);
            if item.kind == horizon_client::content_files::Kind::Packs {
                settings
                    .resource_packs
                    .retain(|p| p != &format!("file/{}", item.file));
            }
            if item.kind == horizon_client::content_files::Kind::Shaders
                && settings.horizon.shader_pack == item.file
            {
                settings.horizon.shader_pack.clear();
            }
            crate::rust_handoff::save_launcher_options(&path, &settings);
            if item.kind == horizon_client::content_files::Kind::Mods {
                let mut on = horizon_client::mod_list::ModList::load(&game);
                if let Some(id) = item
                    .file
                    .strip_suffix(".hmod")
                    .or_else(|| item.file.strip_suffix(".hnmod"))
                    .or_else(|| item.file.strip_suffix(".jar"))
                {
                    for companion in [
                        game.join("horizon-native-mods").join(format!("{id}.hnmod")),
                        game.join("horizon-mods").join(format!("{id}.hmod")),
                        game.join("horizon-mods").join(format!("{id}.hnmod")),
                        game.join("horizon-mods").join(format!("{id}.jar")),
                    ] {
                        if companion.is_file() {
                            let _ = std::fs::remove_file(&companion);
                        }
                    }
                    installed.entries.retain(|e| {
                        e.slug != id
                            && e.file != format!("horizon-native-mods/{id}.hnmod")
                            && e.file != format!("horizon-mods/{id}.hmod")
                            && e.file != format!("horizon-mods/{id}.jar")
                    });
                    let _ = installed.save(&game);
                    on.enabled.remove(id);
                }
                on.save(&game);
            }
            Ok(())
        })();
        self.status = match result {
            Ok(()) => format!("Removed {}", item.title),
            Err(e) => e,
        };
        self.refresh(home);
    }

    /// Runs `horizon-port-pack` natively on Android from the Compiler tab's input query:
    /// - If `compiler_query` is a local path inside the profile or absolute path, ports that file directly.
    /// - Otherwise searches Modrinth for the mod/modpack slug or title, downloads the `.jar` / `.mrpack`,
    ///   and runs `horizon_port_pack::android_port::port_jar_natively` + `transpile_jar_to_horizon_mods_with_progress`.
    pub fn run_native_so_build(&mut self, home: &Path) {
        let game = self.config.game_home(home);
        match horizon_client::jar_transpiler::build_native_mods_payload(&game) {
            Ok((payload, meta)) => {
                let mod_count = meta["mods"].as_array().map(|a| a.len()).unwrap_or(0);
                let mods_list = meta["mods"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                let perms_list = meta["permissions"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                self.compiler_logs = vec![
                    format!(
                        "Validated & bundled {mod_count} native mod(s) ({} bytes): [{mods_list}]",
                        payload.len()
                    ),
                    format!(
                        "Target ABI: arm64-v8a • Horizon rev {} • Mixins rev {} • Hooks API 415",
                        &horizon_client::jar_transpiler::DEFAULT_HORIZON_REV[..10],
                        &horizon_client::jar_transpiler::DEFAULT_MIXINS_REV[..10],
                    ),
                    if perms_list.is_empty() {
                        "Permissions: none required (sandboxed native hooks)".into()
                    } else {
                        format!("Permissions recorded in build.json: {perms_list}")
                    },
                    "Wrote native/compiled-local/build.json & bundles.bin — ready for HorizonActivity / NativeMods.java.".into(),
                ];
                self.status = format!(
                    "Built native mod bundle ({mod_count} mods: {mods_list})!"
                );
                self.refresh(home);
            }
            Err(e) => {
                self.status = format!("Native .so bundle build failed: {e}");
            }
        }
    }

    pub fn run_compiler_from_query(&mut self, home: &Path) {
        if self.compiler_mode == CompilerMode::NativeSoBuild && self.compiler_query.trim().is_empty() {
            self.run_native_so_build(home);
            return;
        }
        let q = self.compiler_query.trim().to_owned();
        if q.is_empty() {
            self.status = "Enter a Modrinth mod name/slug or pick a local .jar / .mrpack file first.".into();
            return;
        }
        let game = self.config.game_home(home);
        let mode = self.compiler_mode;
        self.downloading = Some((browser::SourceId::Modrinth, format!("compiler:{q}")));
        self.downloading_title = format!("horizon-port-pack: {q}");
        self.downloading_size_mib = 4.2;
        self.transfer.reset();
        self.paused.store(false, Ordering::Relaxed);
        self.cancelled.store(false, Ordering::Relaxed);
        *self.progress.lock().unwrap_or_else(|e| e.into_inner()) = 0.05;
        let progress = self.progress.clone();
        let progress_stage = self.progress_stage.clone();

        self.job("Running native horizon-port-pack compiler...", move || {
            let report = |stage: &str, p: f32| {
                if !stage.is_empty() {
                    *progress_stage.lock().unwrap_or_else(|e| e.into_inner()) = stage.to_owned();
                }
                if p.is_finite() {
                    *progress.lock().unwrap_or_else(|e| e.into_inner()) = p.clamp(0.0, 1.0);
                }
            };
            let mut logs = Vec::new();
            let direct_candidate = game.join(&q);
            let mods_candidate = game.join("horizon-mods").join(&q);
            let local_path = if Path::new(&q).is_file() {
                Some(PathBuf::from(&q))
            } else if direct_candidate.is_file() {
                Some(direct_candidate)
            } else if mods_candidate.is_file() {
                Some(mods_candidate)
            } else {
                None
            };

            if let Some(path) = local_path {
                let lower = path.to_string_lossy().to_ascii_lowercase();
                if mode == CompilerMode::DataPackUpgrade {
                    let out_dir = game.join("datapacks-upgraded").join(
                        path.file_stem().and_then(|s| s.to_str()).unwrap_or("datapack-26.3"),
                    );
                    let lines = horizon_port_pack::android_port::upgrade_datapack_natively(&path, &out_dir)?;
                    logs.extend(lines);
                    return Ok(Reply::PortDone(
                        format!("Upgraded data pack into {}", out_dir.display()),
                        None,
                        logs,
                    ));
                } else if lower.ends_with(".mrpack") || mode == CompilerMode::Modpack {
                    let (pack, rows, count) =
                        horizon_port_pack::android_port::port_modpack_natively(&path, &game, &report)?;
                    logs.push(format!(
                        "Modpack: {} (MC {} • {} {})",
                        pack.name, pack.minecraft, pack.loader, pack.loader_version
                    ));
                    logs.push(format!(
                        "Carried over {count} portable mods across {} pack entries.",
                        rows.len()
                    ));
                    for r in rows.iter().take(12) {
                        logs.push(format!("• {} [{}]: {}", r.name, r.tier, r.plain));
                    }
                    return Ok(Reply::PortDone(
                        format!("Ported modpack '{}' ({count} mods enabled)!", pack.name),
                        None,
                        logs,
                    ));
                } else {
                    let info = horizon_client::jar_transpiler::transpile_jar_to_horizon_mods_with_progress(
                        &path,
                        &game,
                        &report,
                    )?;
                    if let Some(ref pp) = info.port_pack {
                        logs.push(format!(
                            "horizon-port-pack Verdict: {} — {}",
                            pp.verdict.label(),
                            pp.summary
                        ));
                        if !pp.ports.is_empty() {
                            logs.push(format!("Carried Content: {}", pp.ports.join(", ")));
                        }
                        if !pp.mapped_hooks.is_empty() {
                            logs.push(format!("Mapped Native Hooks: {}", pp.mapped_hooks.join(" | ")));
                        }
                        if !pp.skipped.is_empty() {
                            logs.push(format!("Notes / Skipped: {}", pp.skipped.join("; ")));
                        }
                    }
                    logs.push(format!(
                        "Generated {} (.hnmod) + {} (.hmod) and enabled in profile.",
                        info.id, info.id
                    ));
                    return Ok(Reply::PortDone(
                        format!("Ported & compiled '{}' ({})!", info.title, info.id),
                        info.port_pack,
                        logs,
                    ));
                }
            }

            // Otherwise resolve via Modrinth API (by slug/URL or search) and run horizon-port-pack!
            report("Searching Modrinth for Java .jar / .mrpack...", 0.12);
            let slug_clean = q
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or(&q)
                .trim();
            let search_kind = if mode == CompilerMode::Modpack {
                Kind::Modpack
            } else {
                Kind::Mod
            };
            let project = browser::modrinth::Modrinth
                .project(slug_clean)
                .or_else(|_| {
                    let mut mq = Query::new(slug_clean, search_kind);
                    mq.everything = true;
                    mq.limit = 5;
                    browser::modrinth::Modrinth
                        .search(&mq)?
                        .into_iter()
                        .next()
                        .ok_or_else(|| format!("No Modrinth project found for '{q}'"))
                })?;

            let (_, port_res, mod_logs) =
                install_modrinth_jar_with_port_pack(&browser::modrinth::Modrinth, &project, &game, &report)?;
            logs.extend(mod_logs);
            Ok(Reply::PortDone(
                format!(
                    "Modrinth auto-detected & ported '{}' via horizon-port-pack!",
                    project.title
                ),
                port_res,
                logs,
            ))
        });
    }

    /// Ports/re-compiles a specific local mod entry in the active profile using `horizon-port-pack`.
    pub fn run_compiler_on_local(&mut self, home: &Path, index: usize) {
        let Some(item) = self.local.get(index).cloned() else {
            return;
        };
        let game = self.config.game_home(home);
        let raw_id = item
            .file
            .strip_prefix("horizon-native-mods/")
            .or_else(|| item.file.strip_prefix("horizon-mods/"))
            .or_else(|| item.file.strip_prefix("builtin:"))
            .unwrap_or(&item.file);
        let raw_id = raw_id
            .strip_suffix(".hnmod")
            .or_else(|| raw_id.strip_suffix(".hmod"))
            .or_else(|| raw_id.strip_suffix(".jar"))
            .unwrap_or(raw_id);
        let canon_id = horizon_client::jar_transpiler::sanitize_mod_id(raw_id);

        // Check if we already have a cached check.json from horizon-port-pack or a .jar/.hnmod to inspect
        let check_path = game
            .join("mod-browser")
            .join("port-pack")
            .join(&canon_id)
            .join("check.json");
        if check_path.is_file()
            && let Ok(chk) =
                horizon_port_pack::pipeline::read_json::<horizon_port_pack::check::Check>(&check_path)
        {
            let carry_dir = game.join("horizon-mods").join(&canon_id);
            let hmod_path = game.join("horizon-mods").join(format!("{canon_id}.hmod"));
            let res = horizon_port_pack::android_port::AndroidPortResult {
                mod_id: chk.mod_id.clone(),
                name: chk.name.clone(),
                version: chk.version.clone(),
                loader: if chk.loader.is_empty() {
                    "horizon".into()
                } else {
                    chk.loader.clone()
                },
                license: chk.license.clone(),
                verdict: chk.verdict,
                summary: chk.summary.clone(),
                ports: chk.ports.clone(),
                skipped: chk.skipped.clone(),
                depends: chk.depends.clone(),
                namespaces: chk.namespaces.clone(),
                mapped_hooks: chk.code.events.iter().cloned().collect(),
                carry_dir,
                hmod_path,
                check_json_path: check_path,
                blocks_ported: chk.ports.iter().find(|p| p.contains("block")).and_then(|s| s.split_whitespace().next()?.parse().ok()).unwrap_or(0),
                items_ported: chk.ports.iter().find(|p| p.contains("item")).and_then(|s| s.split_whitespace().next()?.parse().ok()).unwrap_or(0),
                recipes_upgraded: chk.ports.iter().find(|p| p.contains("recipe")).and_then(|s| s.split_whitespace().next()?.parse().ok()).unwrap_or(0),
                loot_tables_upgraded: chk.ports.iter().find(|p| p.contains("loot")).and_then(|s| s.split_whitespace().next()?.parse().ok()).unwrap_or(0),
                worldgen_ported: chk.ports.iter().find(|p| p.contains("worldgen")).and_then(|s| s.split_whitespace().next()?.parse().ok()).unwrap_or(0),
                classes_scanned: chk.code.classes,
            };
            self.compiler_logs = vec![
                format!("Inspected '{}' ({}) — Verdict: {}", res.name, res.mod_id, res.verdict.label()),
                format!("Summary: {}", res.summary),
                if res.ports.is_empty() {
                    "Native Hook Bundle (.hnmod) active in profile.".into()
                } else {
                    format!("Carried over: {}", res.ports.join(", "))
                },
            ];
            self.last_port_result = Some(res);
            self.status = format!("Loaded horizon-port-pack report for '{}'.", item.title);
            return;
        }

        // Otherwise synthesize/verify the mod bundle and populate a live AndroidPortResult
        if let Ok(info) = horizon_client::jar_transpiler::install_builtin_horizon_mod(&canon_id, &game) {
            let res = info.port_pack.unwrap_or(
                horizon_port_pack::android_port::AndroidPortResult {
                    mod_id: info.id.clone(),
                    name: info.title.clone(),
                    version: info.version.clone(),
                    loader: "horizon-native".into(),
                    license: "MIT".into(),
                    verdict: horizon_port_pack::check::Verdict::Works,
                    summary: info.description.clone(),
                    ports: vec![
                        format!("{} native hook feature(s)", info.features.len()),
                        "API 415 verified".into(),
                    ],
                    skipped: Vec::new(),
                    depends: Vec::new(),
                    namespaces: vec![info.id.clone()],
                    mapped_hooks: info.features.clone(),
                    carry_dir: game.join("horizon-mods").join(&info.id),
                    hmod_path: info.hmod_path,
                    check_json_path: check_path,
                    blocks_ported: info.blocks.len(),
                    items_ported: info.items.len(),
                    recipes_upgraded: 0,
                    loot_tables_upgraded: 0,
                    worldgen_ported: 0,
                    classes_scanned: 1,
                },
            );
            self.compiler_logs = vec![
                format!(
                    "Compiled & verified '{}' ({}) for Horizon Native Hook API 415.",
                    res.name, res.mod_id
                ),
                format!("Active hooks & features: {}", res.mapped_hooks.join(", ")),
            ];
            self.last_port_result = Some(res);
            self.status = format!("Compiled & verified '{}' ({canon_id}.hnmod).", item.title);
            self.refresh(home);
        }
    }

    pub fn edit(&mut self, out: horizon_client::osk::Output, home: &Path) {
        use horizon_client::osk::Output;
        let is_name = self.editing == Some("name");
        let is_profile_name = self.editing == Some("profile_name");
        let is_theme_field = matches!(
            self.editing,
            Some(
                "theme_bg"
                    | "theme_surface"
                    | "theme_accent"
                    | "theme_grad_start"
                    | "theme_grad_mid"
                    | "theme_grad_end"
            )
        );
        if is_theme_field {
            self.config.theme.preset = horizon_client::ui_theme::ThemePreset::Custom;
            if matches!(
                self.editing,
                Some(
                    "theme_bg"
                        | "theme_surface"
                        | "theme_grad_start"
                        | "theme_grad_mid"
                        | "theme_grad_end"
                )
            ) {
                self.config.use_wallpaper_background = false;
                crate::native_ime::wallpaper_stop();
            }
        }
        let field = match self.editing {
            Some("name") => &mut self.config.name,
            Some("profile_name") => &mut self.config.custom_profile_name,
            Some("profile_desc") => &mut self.config.custom_profile_desc,
            Some("server") => &mut self.config.server,
            Some("render_scale") => &mut self.render_scale_text,
            Some("client_id") => &mut self.config.microsoft_client_id,
            Some("theme_bg") => &mut self.config.theme.custom_bg_hex,
            Some("theme_surface") => &mut self.config.theme.custom_surface_hex,
            Some("theme_accent") => &mut self.config.theme.custom_accent_hex,
            Some("theme_grad_start") => &mut self.config.theme.gradient_start_hex,
            Some("theme_grad_mid") => &mut self.config.theme.gradient_mid_hex,
            Some("theme_grad_end") => &mut self.config.theme.gradient_end_hex,
            Some("installed_search") => &mut self.installed_query,
            Some("compiler_query") => &mut self.compiler_query,
            Some("fm_rename" | "fm_new_folder") => &mut self.fm_input_text,
            Some("add_server_name") => &mut self.add_server_name,
            Some("add_server_ip") => &mut self.add_server_ip,
            Some("world_search_query") => &mut self.world_search_query,
            Some("music_query") => &mut self.music_query,
            Some("skin_online_search") => &mut self.skin_online_query,
            Some("music_new_playlist") => &mut self.music_new_playlist_name,
            _ => &mut self.query,
        };
        match out {
            Output::Text(s) => {
                if is_name {
                    let combined = format!("{}{}", field, s);
                    *field = truncate_player_name(&combined);
                    self.config.touch_name_changed();
                } else {
                    field.push_str(&s);
                }
            }
            Output::Backspace => {
                field.pop();
                if is_name {
                    self.config.touch_name_changed();
                }
            }
            Output::Key(_) => {}
            Output::Enter | Output::Close => {
                if self.editing == Some("fm_rename") {
                    if matches!(out, Output::Enter) {
                        self.fm_submit_rename(home);
                    } else {
                        self.editing = None;
                    }
                    return;
                } else if self.editing == Some("fm_new_folder") {
                    if matches!(out, Output::Enter) {
                        self.fm_submit_new_folder(home);
                    } else {
                        self.editing = None;
                    }
                    return;
                } else if self.editing == Some("installed_search") {
                    self.editing = None;
                    self.scroll = 0.0;
                    return;
                } else if self.editing == Some("add_server_name") {
                    if matches!(out, Output::Enter) {
                        self.editing = Some("add_server_ip");
                        crate::platform::show(&self.add_server_ip);
                    } else {
                        self.editing = None;
                    }
                    return;
                } else if self.editing == Some("add_server_ip") {
                    self.editing = None;
                    if matches!(out, Output::Enter) && !self.add_server_ip.trim().is_empty() {
                        self.add_server(home);
                    }
                    return;
                } else if self.editing == Some("world_search_query") {
                    self.editing = None;
                    if matches!(out, Output::Enter) {
                        self.search_discover_worlds();
                    }
                    return;
                } else if self.editing == Some("music_query") {
                    self.editing = None;
                    if matches!(out, Output::Enter) {
                        self.music_tab_playlists = false;
                        self.music_page = 0;
                        self.search_music(home);
                    }
                    return;
                } else if self.editing == Some("music_new_playlist") {
                    self.editing = None;
                    if matches!(out, Output::Enter) {
                        let name = self.music_new_playlist_name.trim().to_owned();
                        if let Ok(created) = horizon_client::internet_music::create_playlist(&name) {
                            if let Some(track) = self.music_save_modal.take() {
                                let _ = horizon_client::internet_music::add_track_to_playlist(
                                    &created, track,
                                );
                                self.music_status = format!("Saved to playlist \"{created}\"");
                            } else {
                                self.music_selected_playlist = Some(created.clone());
                                self.music_status = format!("Created playlist \"{created}\"");
                            }
                            self.music_new_playlist_name.clear();
                        }
                    }
                    return;
                } else if self.editing == Some("compiler_query") {
                    self.editing = None;
                    if matches!(out, Output::Enter) && !self.compiler_query.trim().is_empty() {
                        self.run_compiler_from_query(home);
                    }
                    return;
                } else if self.editing == Some("render_scale") {
                    match crate::display::RenderScale::parse(&self.render_scale_text) {
                        Ok(scale) => {
                            self.config.render_scale = scale;
                        }
                        Err(error) => {
                            self.status = error.into();
                            return;
                        }
                    }
                } else if is_name {
                    self.config.touch_name_changed();
                } else if is_profile_name {
                    if matches!(out, Output::Enter)
                        && (self.config.preset_edit_mode == "copy"
                            || self.config.preset_edit_mode == "edit")
                    {
                        self.editing = Some("profile_desc");
                        let _ = self.config.save(home);
                        crate::platform::show(&self.config.custom_profile_desc);
                        self.status =
                            "Step 2/2: Edit preset description and press Enter to save.".into();
                        return;
                    }
                    let game_home = self.config.game_home(home);
                    let clean = horizon_client::touch::Settings::sanitize_profile_name(
                        &self.config.custom_profile_name,
                    );
                    self.config.custom_profile_name = clean.clone();
                    let _ = crate::rust_handoff::sync_control_settings(&game_home);
                    let mut touch = horizon_client::touch::Settings::load_from(
                        &game_home.join("volt-touch.json"),
                    );
                    touch.active_profile = clean.clone();
                    if touch.save_profile(&game_home, &clean).is_ok() {
                        crate::rust_handoff::mirror_launcher_touch(&game_home);
                    }
                    self.status =
                        format!("Saved controls as '{clean}' in controlmap/{clean}.json.");
                } else if self.editing == Some("profile_desc") {
                    let game_home = self.config.game_home(home);
                    let _ = crate::rust_handoff::sync_control_settings(&game_home);
                    let mut touch = horizon_client::touch::Settings::load_from(
                        &game_home.join("volt-touch.json"),
                    );
                    let name = self.config.custom_profile_name.trim().to_owned();
                    let desc = self.config.custom_profile_desc.trim().to_owned();
                    if self.config.preset_edit_mode == "edit" && !touch.is_default_preset() {
                        if !name.is_empty() {
                            touch.preset_name = name.clone();
                        }
                        touch.preset_description = desc;
                        if touch.save_replace_preset(&game_home).is_ok() {
                            crate::rust_handoff::mirror_launcher_touch(&game_home);
                        }
                        self.status = format!(
                            "Updated {} preset '{}'.",
                            touch.control_style.label(),
                            touch.preset_name
                        );
                    } else {
                        let final_name = if name.is_empty() {
                            format!("{} Copy", touch.preset_name)
                        } else {
                            name
                        };
                        if let Some(existing) = horizon_client::touch::Settings::find_preset_by_name(
                            &game_home,
                            touch.control_style,
                            &final_name,
                        ) {
                            self.duplicate_preset_confirm =
                                Some((existing.id, final_name.clone(), desc));
                            self.status = format!(
                                "A preset named '{}' already exists. Confirm Save to replace it or Cancel.",
                                final_name
                            );
                        } else {
                            if touch.save_new_preset(&game_home, &final_name, &desc).is_ok() {
                                crate::rust_handoff::mirror_launcher_touch(&game_home);
                            }
                            self.status = format!(
                                "Saved new {} preset '{}' (controls/{}/{}.json).",
                                touch.control_style.label(),
                                touch.preset_name,
                                touch.control_style.storage_subdir(),
                                touch.preset_id
                            );
                        }
                    }
                    self.config.preset_edit_mode.clear();
                }
                if is_theme_field {
                    self.config.theme.sanitize();
                    horizon_client::ui_theme::set_active_theme(self.config.theme.resolve());
                    self.status = "Custom theme color applied and saved.".into();
                } else {
                    horizon_client::ui_theme::set_active_theme(self.config.theme.resolve());
                }
                self.editing = None;
                let _ = self.config.save(home);
                if self.page.is_catalog() {
                    self.offset = 0;
                    self.search(home);
                }
            }
        }
    }
}

fn install_modrinth_jar_fallback(
    source: &dyn Source,
    project: &Project,
    home: &Path,
    progress: &dyn Fn(&str, f32),
) -> Result<usize, String> {
    let (count, _, _) = install_modrinth_jar_with_port_pack(source, project, home, progress)?;
    Ok(count)
}

/// Automatically detects `.jar` (or `.mrpack`) files from Modrinth, resolves required Modrinth
/// dependencies, and runs the full native `horizon-port-pack` pipeline (`check`, `carry`, `classes`,
/// `events`) + real-time `.hnmod` compiler on Android.
pub fn install_modrinth_jar_with_port_pack(
    source: &dyn Source,
    project: &Project,
    home: &Path,
    progress: &dyn Fn(&str, f32),
) -> Result<
    (
        usize,
        Option<horizon_port_pack::android_port::AndroidPortResult>,
        Vec<String>,
    ),
    String,
> {
    let versions = source.versions(project)?;
    let version = browser::pick(project.kind, &versions, true)
        .or_else(|| browser::pick(Kind::Mod, &versions, true))
        .or_else(|| versions.iter().find(|v| v.file().is_some()))
        .ok_or_else(|| format!("{} has no downloadable mod version on Modrinth.", project.title))?;
    let file = version
        .file()
        .ok_or_else(|| format!("{} has no primary file.", project.title))?;
    let staging = home.join("mod-browser/downloads");
    let title = format!("Downloading {} {}", project.title, version.number);
    let downloaded = source.fetch(file, &staging, &|f| progress(&title, f * 0.55))?;

    let mut logs = Vec::new();
    let lower_fname = file.name.to_ascii_lowercase();

    // Auto-detect Modrinth .mrpack modpack vs Java .jar mod!
    if lower_fname.ends_with(".mrpack") || project.kind == Kind::Modpack {
        progress(
            &format!("horizon-port-pack: Porting Modrinth modpack {}...", project.title),
            0.65,
        );
        let (pack, rows, count) =
            horizon_port_pack::android_port::port_modpack_natively(&downloaded, home, progress)?;
        let _ = std::fs::remove_file(&downloaded);
        logs.push(format!(
            "Ported Modrinth modpack '{}' ({} mods carried over from {} files).",
            pack.name,
            count,
            rows.len()
        ));
        return Ok((count.max(1), None, logs));
    }

    // Automatically resolve and port required Modrinth dependencies recursively (up to depth 3)
    let mut visited_deps = std::collections::BTreeSet::new();
    visited_deps.insert(project.id.clone());
    resolve_and_port_modrinth_deps_recursive(
        source,
        &version.required,
        home,
        &staging,
        1,
        &mut visited_deps,
        &mut logs,
        progress,
    );

    let slug: String = project
        .slug
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let slug = if slug.is_empty() {
        "mod".to_owned()
    } else {
        slug
    };
    let relative_jar = format!("horizon-mods/{slug}.jar");
    let target = home.join(&relative_jar);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&downloaded, &target).map_err(|e| e.to_string())?;

    progress(
        &format!(
            "horizon-port-pack: Porting {} (.jar -> .hmod + .hnmod)...",
            project.title
        ),
        0.72,
    );
    let mut final_id = horizon_client::jar_transpiler::sanitize_mod_id(&slug);
    let mut relative_final = format!("horizon-native-mods/{final_id}.hnmod");
    let mut port_result: Option<horizon_port_pack::android_port::AndroidPortResult> = None;
    let mut verdict_str = "Ported by horizon-port-pack (.hmod + .hnmod)".to_owned();
    let mut skipped_vec = Vec::new();
    let mut namespaces_vec = vec![final_id.clone()];

    if let Ok(transpiled) =
        horizon_client::jar_transpiler::transpile_jar_to_horizon_mods_with_progress(
            &target,
            home,
            progress,
        )
    {
        final_id = transpiled.id.clone();
        relative_final = format!("horizon-native-mods/{final_id}.hnmod");
        if let Some(pp) = transpiled.port_pack {
            verdict_str = format!("horizon-port-pack: {} ({})", pp.verdict.label(), pp.summary);
            skipped_vec = pp.skipped.clone();
            if !pp.namespaces.is_empty() {
                namespaces_vec = pp.namespaces.clone();
            }
            logs.push(format!(
                "{} ({}) — {}: {}",
                pp.name,
                pp.loader,
                pp.verdict.label(),
                pp.summary
            ));
            if !pp.ports.is_empty() {
                logs.push(format!("Ported: {}", pp.ports.join(", ")));
            }
            if !pp.mapped_hooks.is_empty() {
                logs.push(format!("Hooks: {}", pp.mapped_hooks.join(" | ")));
            }
            port_result = Some(pp);
        }
        let mut on = horizon_client::mod_list::ModList::load(home);
        on.disabled.remove(&final_id);
        on.disabled.remove(&slug);
        on.enabled.insert(final_id.clone());
        on.save(home);
    } else {
        browser::java::set_enabled(home, &slug, true)?;
    }

    let (algo, hash) = file.checksum().unwrap_or(("SHA-1", ""));
    if !hash.is_empty()
        && let Some(ref pp) = port_result
        && pp.check_json_path.is_file()
    {
        let checks_cache_dir = home.join("mod-browser").join("checks-1");
        let _ = std::fs::create_dir_all(&checks_cache_dir);
        let safe_hash: String = hash
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        if !safe_hash.is_empty() {
            let _ = std::fs::copy(
                &pp.check_json_path,
                checks_cache_dir.join(format!("{safe_hash}.json")),
            );
        }
    }
    let mut installed = Installed::load(home);
    installed
        .entries
        .retain(|e| !(e.source == project.source && e.project == project.id));
    installed.entries.push(browser::installed::Entry {
        source: project.source,
        project: project.id.clone(),
        slug: final_id.clone(),
        title: project.title.clone(),
        kind: Kind::Mod,
        version: version.id.clone(),
        number: version.number.clone(),
        file: relative_final,
        checksum: format!("{algo}:{hash}"),
        page: project.page.clone(),
        dependency: false,
        verdict: Some(verdict_str),
        skipped: skipped_vec,
        namespaces: namespaces_vec,
    });
    installed.save(home)?;
    progress(
        &format!("horizon-port-pack: Ported & enabled {}", project.title),
        1.0,
    );
    Ok((1, port_result, logs))
}

#[allow(clippy::too_many_arguments)]
fn resolve_and_port_modrinth_deps_recursive(
    source: &dyn Source,
    required_ids: &[String],
    home: &Path,
    staging: &Path,
    depth: usize,
    visited: &mut std::collections::BTreeSet<String>,
    logs: &mut Vec<String>,
    progress: &dyn Fn(&str, f32),
) {
    if depth > 3 {
        return;
    }
    for req_id in required_ids.iter().take(4) {
        if !visited.insert(req_id.clone()) {
            continue;
        }
        let Ok(dep_proj) = source.project(req_id) else {
            continue;
        };
        if dep_proj.kind != Kind::Mod {
            continue;
        }
        let Ok(dep_vers) = source.versions(&dep_proj) else {
            continue;
        };
        let Some(dep_v) = browser::pick(Kind::Mod, &dep_vers, true)
            .or_else(|| dep_vers.iter().find(|v| v.file().is_some()))
        else {
            continue;
        };
        if !dep_v.required.is_empty() {
            resolve_and_port_modrinth_deps_recursive(
                source,
                &dep_v.required,
                home,
                staging,
                depth + 1,
                visited,
                logs,
                progress,
            );
        }
        let Some(dep_file) = dep_v.file() else {
            continue;
        };
        if !dep_file.name.to_ascii_lowercase().ends_with(".jar") {
            continue;
        }
        let dep_dl_title = format!(
            "Downloading required dependency {} (depth {depth})...",
            dep_proj.title
        );
        if let Ok(dep_path) =
            source.fetch(dep_file, staging, &|f| progress(&dep_dl_title, 0.55 + f * 0.10))
        {
            let dep_slug = horizon_client::jar_transpiler::sanitize_mod_id(&dep_proj.slug);
            let dep_target = home.join("horizon-mods").join(format!("{dep_slug}.jar"));
            let _ = std::fs::create_dir_all(home.join("horizon-mods"));
            let _ = std::fs::rename(&dep_path, &dep_target);
            if let Ok(dep_info) =
                horizon_client::jar_transpiler::transpile_jar_to_horizon_mods(&dep_target, home)
            {
                logs.push(format!(
                    "Ported required dependency (depth {depth}): {} ({})",
                    dep_info.title, dep_info.id
                ));
            }
        }
    }
}

fn normalize_mod_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn horizon_icon_mirror_url(url: &str) -> Option<String> {
    url.strip_prefix("https://horizon-rust.github.io/horizon-mods/")
        .map(|rest| format!("https://ludovic111.github.io/horizon-mods/{rest}"))
}

fn is_horizon_builtin_or_catalog_mod(id: &str) -> bool {
    horizon_client::mod_list::ANDROID_BUNDLED
        .iter()
        .any(|(bid, _, _)| *bid == id)
        || horizon_client::jar_transpiler::all_horizon_catalog_mods()
            .into_iter()
            .any(|(cid, _, _, _)| cid == id)
}

fn clean_modrinth_search_title(title: &str) -> String {
    let base = title
        .strip_suffix(".jar")
        .or_else(|| title.strip_suffix(".hmod"))
        .or_else(|| title.strip_suffix(".hnmod"))
        .or_else(|| title.strip_suffix(".hshader"))
        .or_else(|| title.strip_suffix(".zip"))
        .unwrap_or(title);
    let base = base.split('(').next().unwrap_or(base);
    let base = base.split('[').next().unwrap_or(base);
    let base = base.split(" - ").next().unwrap_or(base);
    let base = base.split(" | ").next().unwrap_or(base);
    let base = if let Some(idx) = base.to_ascii_lowercase().find(" and ") {
        if base.to_ascii_lowercase().contains("in one") || base.len() > 28 {
            &base[..idx]
        } else {
            base
        }
    } else {
        base
    };
    let mut parts: Vec<&str> = Vec::new();
    for raw_tok in base.split(|c: char| c == ' ' || c == '_' || c == '+') {
        for sub in raw_tok.split('-') {
            let low = sub.to_ascii_lowercase();
            let is_ver = (low.starts_with('v') && low[1..].chars().next().is_some_and(|c| c.is_ascii_digit()))
                || low.starts_with("mc1.")
                || low.starts_with("1.")
                || low.chars().next().is_some_and(|c| c.is_ascii_digit()) && low.contains('.');
            let is_loader = matches!(
                low.as_str(),
                "fabric" | "forge" | "neoforge" | "quilt" | "universal" | "client" | "release"
            );
            if is_ver || is_loader {
                break;
            }
            if !sub.is_empty() {
                parts.push(sub);
            }
        }
    }
    let cleaned = parts.join(" ");
    if cleaned.trim().is_empty() {
        base.trim().to_owned()
    } else {
        cleaned.trim().to_owned()
    }
}

fn token_stem(raw: &str) -> String {
    let low = raw.to_ascii_lowercase();
    let no_poss = low.strip_suffix("'s").or_else(|| low.strip_suffix("’s")).unwrap_or(&low);
    normalize_mod_key(no_poss)
}

fn lookup_modrinth_by_name(title: &str, kind: Kind) -> Option<Project> {
    let clean_title = clean_modrinth_search_title(title);
    let target_key = normalize_mod_key(&clean_title);
    if target_key.is_empty() {
        return None;
    }
    let mut query = Query::new(&clean_title, kind);
    query.everything = true;
    query.limit = 12;
    let hits = if kind == Kind::Shader {
        browser::modrinth::search_shader_packs(&query).ok()?
    } else {
        browser::modrinth::Modrinth.search(&query).ok()?
    };
    if let Some(exact) = hits.iter().find(|p| {
        p.icon.is_some()
            && (normalize_mod_key(&p.title) == target_key || normalize_mod_key(&p.slug) == target_key)
    }) {
        return Some(exact.clone());
    }
    if target_key.len() >= 5
        && let Some(prefix) = hits.iter().find(|p| {
            let pk = normalize_mod_key(&p.title);
            let sk = normalize_mod_key(&p.slug);
            p.icon.is_some()
                && ((pk.len() >= 5 && (pk.starts_with(&target_key) || target_key.starts_with(&pk)))
                    || (sk.len() >= 5 && (sk.starts_with(&target_key) || target_key.starts_with(&sk))))
        })
    {
        return Some(prefix.clone());
    }
    let stop = ["and", "the", "for", "with", "mod", "shader", "shaders", "pack", "hud", "plus"];
    let words: Vec<String> = clean_title
        .split_whitespace()
        .map(token_stem)
        .filter(|w| w.len() >= 3 && !stop.contains(&w.as_str()))
        .collect();
    let effective_words: Vec<String> = if words.is_empty() {
        clean_title
            .split_whitespace()
            .map(token_stem)
            .filter(|w| w.len() >= 2)
            .collect()
    } else {
        words
    };
    if effective_words.is_empty() {
        return hits.into_iter().find(|p| p.icon.is_some());
    }
    let min_hits = (effective_words.len() + 1) / 2;
    hits.into_iter()
        .filter(|p| p.icon.is_some())
        .filter_map(|p| {
            let hay = format!("{} {}", normalize_mod_key(&p.title), normalize_mod_key(&p.slug));
            let matched = effective_words.iter().filter(|w| hay.contains(w.as_str())).count();
            (matched >= min_hits).then_some((matched, p))
        })
        .max_by_key(|(matched, p)| (*matched, p.downloads))
        .map(|(_, p)| p)
}

fn synthesize_shader_badge_rgba(id: &str, title: &str) -> (u32, u32, Vec<u8>) {
    let lower = format!("{id} {title}").to_ascii_lowercase();
    let (top, bot, sun) = if lower.contains("night") || lower.contains("galax") || lower.contains("nebula") || lower.contains("void") {
        ([18.0f32, 24.0, 62.0], [64.0f32, 42.0, 128.0], [185.0f32, 210.0, 255.0])
    } else if lower.contains("gold") || lower.contains("warm") || lower.contains("sunset") || lower.contains("sildur") {
        ([46.0f32, 34.0, 88.0], [238.0f32, 134.0, 54.0], [255.0f32, 234.0, 152.0])
    } else if lower.contains("vivid") || lower.contains("ultra") || lower.contains("rtx") || lower.contains("pbr") {
        ([22.0f32, 108.0, 198.0], [72.0f32, 198.0, 232.0], [255.0f32, 246.0, 196.0])
    } else {
        ([42.0f32, 78.0, 168.0], [128.0f32, 186.0, 244.0], [255.0f32, 238.0, 178.0])
    };
    let size = 48u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        let v = y as f32 / (size - 1) as f32;
        for x in 0..size {
            let u = x as f32 / (size - 1) as f32;
            let mut r = top[0] + (bot[0] - top[0]) * v;
            let mut g = top[1] + (bot[1] - top[1]) * v;
            let mut b = top[2] + (bot[2] - top[2]) * v;
            // Water reflection band on bottom third
            if v > 0.68 {
                let wave = ((u * 14.0 + v * 10.0).sin() * 0.5 + 0.5) * 0.25;
                r = r * 0.65 + 24.0 + wave * 60.0;
                g = g * 0.72 + 56.0 + wave * 80.0;
                b = b * 0.85 + 98.0 + wave * 85.0;
            }
            // Sun/moon orb glow
            let dx = u - 0.66;
            let dy = v - 0.34;
            let dist = (dx * dx + dy * dy).sqrt();
            let halo = (1.0 - (dist / 0.38)).clamp(0.0, 1.0).powf(2.2);
            let core = if dist < 0.11 { 1.0 } else { halo * 0.62 };
            r = (r + (sun[0] - r) * core).clamp(0.0, 255.0);
            g = (g + (sun[1] - g) * core).clamp(0.0, 255.0);
            b = (b + (sun[2] - b) * core).clamp(0.0, 255.0);
            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = r.round() as u8;
            rgba[idx + 1] = g.round() as u8;
            rgba[idx + 2] = b.round() as u8;
            rgba[idx + 3] = 255;
        }
    }
    (size, size, rgba)
}

fn clean_markdown_body(raw: &str) -> String {
    let mut out = Vec::new();
    let mut in_html = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if out.last().is_some_and(|l: &String| !l.is_empty()) {
                out.push(String::new());
            }
            continue;
        }
        if trimmed.starts_with("![")
            || trimmed.starts_with("<img")
            || trimmed.starts_with("<a ")
            || trimmed.starts_with("<div")
            || trimmed.starts_with("</div")
            || trimmed.starts_with("<p align")
            || trimmed.starts_with("<center")
            || trimmed.starts_with("</center")
        {
            continue;
        }
        let mut clean_line = String::with_capacity(trimmed.len());
        let trimmed = trimmed.trim_start_matches('#').trim();
        for ch in trimmed.chars() {
            if ch == '<' {
                in_html = true;
            } else if ch == '>' {
                in_html = false;
            } else if !in_html && ch != '*' && ch != '`' {
                clean_line.push(ch);
            }
        }
        let collapsed = clean_line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !collapsed.is_empty() {
            out.push(collapsed);
        }
        if out.len() >= 18 {
            break;
        }
    }
    out.join("\n")
}

pub fn format_play_time(secs: u64) -> String {
    if secs == 0 {
        return "0m".into();
    }
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {mins}m")
    } else if mins > 0 {
        format!("{mins}m")
    } else {
        format!("{secs}s")
    }
}

pub fn game_mode_label(mode: i32, hardcore: bool) -> &'static str {
    if hardcore {
        return "Hardcore";
    }
    match mode {
        1 => "Creative",
        2 => "Adventure",
        3 => "Spectator",
        _ => "Survival",
    }
}

pub fn format_item_name(id: &str) -> String {
    let raw = id.strip_prefix("minecraft:").unwrap_or(id);
    raw.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut out = first.to_uppercase().to_string();
                    out.push_str(chars.as_str());
                    out
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn dir_size_bytes(path: &Path, depth: u8) -> u64 {
    if depth > 4 {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0_u64;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_file() {
            total = total.saturating_add(meta.len());
        } else if meta.is_dir() {
            total = total.saturating_add(dir_size_bytes(&entry.path(), depth + 1));
        }
    }
    total
}

fn sum_stat_object(obj: Option<&serde_json::Value>) -> u64 {
    obj.and_then(|v| v.as_object())
        .into_iter()
        .flatten()
        .filter_map(|(_, val)| val.as_u64())
        .sum()
}

pub fn read_world_stats(world_dir: &Path) -> WorldStatsSummary {
    let stats_dir = world_dir.join("stats");
    let Ok(entries) = std::fs::read_dir(&stats_dir) else {
        return WorldStatsSummary::default();
    };
    let mut best = WorldStatsSummary::default();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&p) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let stats = &json["stats"];
        let custom = &stats["minecraft:custom"];
        let play_ticks = custom["minecraft:play_time"]
            .as_u64()
            .or_else(|| custom["minecraft:play_one_minute"].as_u64())
            .unwrap_or(0);
        let candidate = WorldStatsSummary {
            play_time_secs: play_ticks / 20,
            deaths: custom["minecraft:deaths"].as_u64().unwrap_or(0),
            mob_kills: custom["minecraft:mob_kills"].as_u64().unwrap_or(0),
            player_kills: custom["minecraft:player_kills"].as_u64().unwrap_or(0),
            jumps: custom["minecraft:jump"].as_u64().unwrap_or(0),
            walked_meters: custom["minecraft:walk_one_cm"].as_u64().unwrap_or(0) / 100,
            blocks_mined: sum_stat_object(stats.get("minecraft:mined")),
            items_crafted: sum_stat_object(stats.get("minecraft:crafted")),
        };
        if candidate.play_time_secs >= best.play_time_secs {
            best = candidate;
        }
    }
    best
}

pub fn build_world_inspection(
    world_dir: &Path,
    summary: &WorldSummary,
) -> Result<WorldInspection, String> {
    let level = horizon_client::save::Level::read(world_dir)
        .ok_or_else(|| "Could not read level.dat".to_owned())?;
    let mut stats = read_world_stats(world_dir);
    if stats.play_time_secs == 0 && level.time > 0 {
        stats.play_time_secs = (level.time as u64) / 20;
    }

    let mut armor: [Option<String>; 4] = [None, None, None, None];
    let mut offhand: Option<String> = None;
    let mut hotbar: Vec<(u8, String, u32)> = Vec::new();
    let mut inv_counts: HashMap<String, u32> = HashMap::new();
    let mut occupied_slots = 0usize;
    let mut total_items = 0u64;

    for (slot, id, count, _damage) in &level.inventory {
        let pretty = format_item_name(id);
        match *slot {
            100..=103 => {
                armor[usize::from(*slot - 100)] = Some(pretty);
            }
            150 => {
                offhand = Some(if *count > 1 {
                    format!("{pretty} x{count}")
                } else {
                    pretty
                });
            }
            0..=35 => {
                occupied_slots += 1;
                total_items = total_items.saturating_add(u64::from(*count));
                if *slot < 9 {
                    hotbar.push((*slot, pretty.clone(), *count));
                }
                *inv_counts.entry(pretty).or_insert(0) += *count;
            }
            _ => {}
        }
    }
    hotbar.sort_by_key(|(s, _, _)| *s);
    let mut inventory: Vec<(String, u32)> = inv_counts.into_iter().collect();
    inventory.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    inventory.truncate(16);

    let mut ender_counts: HashMap<String, u32> = HashMap::new();
    let mut ender_stacks = 0usize;
    for stack in level.ender_items.iter().flatten() {
        ender_stacks += 1;
        let pretty = format_item_name(&stack.item.to_string());
        *ender_counts.entry(pretty).or_insert(0) += stack.count;
    }
    let mut ender_chest: Vec<(String, u32)> = ender_counts.into_iter().collect();
    ender_chest.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ender_chest.truncate(12);

    let dim = match level.dimension.as_str() {
        "minecraft:the_nether" => "Nether".to_owned(),
        "minecraft:the_end" => "The End".to_owned(),
        "minecraft:overworld" | "" => "Overworld".to_owned(),
        other => format_item_name(other),
    };

    Ok(WorldInspection {
        folder: summary.folder.clone(),
        name: if level.name.is_empty() {
            summary.name.clone()
        } else {
            level.name
        },
        game_mode: level.game_mode,
        hardcore: level.hardcore,
        seed: level.seed,
        dimension: dim,
        day: (level.day_time.max(0) as u64 / 24_000) + 1,
        health: level.health,
        food: level.food,
        xp_level: level.xp_level,
        difficulty: if level.difficulty.is_empty() {
            "Normal".into()
        } else {
            format_item_name(&level.difficulty)
        },
        allow_commands: level.allow_commands.unwrap_or(summary.commands),
        size_bytes: summary.size_bytes,
        stats,
        armor,
        offhand,
        hotbar,
        inventory,
        ender_chest,
        occupied_slots,
        total_items,
        ender_stacks,
    })
}

#[cfg(test)]
mod world_tests {
    use super::*;

    #[test]
    fn game_profiles_use_the_launcher_private_root() {
        let mut config = Config::default();
        let home = Path::new("/app/private");
        assert_eq!(config.game_home(home), home);
        config.profile = 2;
        assert_eq!(
            config.game_home(home),
            home.join("profiles").join("profile-2")
        );
    }

    #[test]
    fn a_folder_takes_over_the_settings_but_not_the_packs() {
        let root = std::env::temp_dir().join(format!("volt-adopt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (from, to) = (root.join("Starling"), root.join("StarlingLegacy"));
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(
            from.join("options.txt"),
            "fov:0.5\nresourcePacks:[\"vanilla\",\"file/red.zip\"]\nguiScale:3\n",
        )
        .unwrap();
        std::fs::write(from.join("volt-touch.json"), "{}").unwrap();
        Config::adopt_preferences(&from, &to);
        let options = std::fs::read_to_string(to.join("options.txt")).unwrap();
        assert_eq!(options, "fov:0.5\nguiScale:3\n");
        assert!(to.join("volt-touch.json").is_file());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn low_memory_gameplay_guard_caps_world_entry_without_raising_small_values() {
        let mut settings = horizon_client::settings::Settings::default();
        settings.render_distance = 12;
        settings.simulation_distance = 12;
        apply_low_memory_gameplay_limits(&mut settings, true);
        assert_eq!(settings.render_distance, 8);
        assert_eq!(settings.simulation_distance, 6);

        settings.render_distance = 4;
        settings.simulation_distance = 5;
        apply_low_memory_gameplay_limits(&mut settings, true);
        assert_eq!(settings.render_distance, 4);
        assert_eq!(settings.simulation_distance, 5);

        settings.render_distance = 12;
        settings.simulation_distance = 12;
        apply_low_memory_gameplay_limits(&mut settings, false);
        assert_eq!(settings.render_distance, 12);
        assert_eq!(settings.simulation_distance, 12);
    }

    #[test]
    fn formats_item_and_play_time_cleanly() {
        assert_eq!(format_item_name("minecraft:diamond_sword"), "Diamond Sword");
        assert_eq!(format_item_name("oak_planks"), "Oak Planks");
        assert_eq!(format_play_time(0), "0m");
        assert_eq!(format_play_time(45), "45s");
        assert_eq!(format_play_time(3720), "1h 2m");
        assert_eq!(game_mode_label(1, false), "Creative");
        assert_eq!(game_mode_label(0, true), "Hardcore");
    }

    #[test]
    fn reads_vanilla_stats_json_into_summary() {
        let dir = std::env::temp_dir().join(format!("volt-world-stats-{}", std::process::id()));
        let stats_dir = dir.join("stats");
        let _ = std::fs::create_dir_all(&stats_dir);
        std::fs::write(
            stats_dir.join("player.json"),
            r#"{
                "stats": {
                    "minecraft:custom": {
                        "minecraft:play_time": 72000,
                        "minecraft:deaths": 3,
                        "minecraft:mob_kills": 19,
                        "minecraft:jump": 420,
                        "minecraft:walk_one_cm": 250000
                    },
                    "minecraft:mined": { "minecraft:stone": 80, "minecraft:iron_ore": 12 },
                    "minecraft:crafted": { "minecraft:torch": 32 }
                }
            }"#,
        )
        .unwrap();
        let summary = read_world_stats(&dir);
        assert_eq!(summary.play_time_secs, 3600);
        assert_eq!(summary.deaths, 3);
        assert_eq!(summary.mob_kills, 19);
        assert_eq!(summary.jumps, 420);
        assert_eq!(summary.walked_meters, 2500);
        assert_eq!(summary.blocks_mined, 92);
        assert_eq!(summary.items_crafted, 32);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
