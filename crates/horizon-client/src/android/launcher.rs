//! A native Rust installer and version screen, sharing the game's Vulkan renderer.
use crate::catalog::{Catalog, Page};
use crate::game;
#[path = "cross_road.rs"]
mod cross_road;
#[path = "chooser.rs"]
mod chooser;
#[path = "launcher_gesture.rs"]
mod gesture;
#[path = "login.rs"]
mod login;
#[path = "launcher_pages.rs"]
mod pages;
#[path = "skin_online.rs"]
pub(super) mod skin_online;
#[path = "wardrobe.rs"]
mod wardrobe;
use horizon_client::{
    Result,
    gfx::Renderer,
    hud::{HudAtlas, HudBatch},
    ui_theme::{Face, Ui},
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, ElementState, MouseButton, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    window::{Window, WindowId},
};

struct PreparedAccount {
    key: String,
    file: PathBuf,
    appearance: crate::skins::cloud::Cache,
    /// Why the cloud appearance could not be fetched, when it could not. The
    /// session is still good; the account's last good appearance is used.
    appearance_error: Option<String>,
}
pub(super) struct Launcher {
    home: PathBuf,
    controller_edges: horizon_client::gamepad::Edges,
    controller_repeat: Option<(horizon_client::gamepad::Button, Instant, bool)>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    gui: Option<game::UiResources>,
    pub(super) audio: Option<horizon_client::audio::Audio>,
    game: Option<Box<dyn ApplicationHandler>>,
    cursor: (f64, f64),
    mouse_down: bool,
    focused: bool,
    feedback: Option<(pages::Action, Instant)>,
    install: Arc<Mutex<horizon_client::official_install::InstallProgress>>,
    install_paused: Arc<std::sync::atomic::AtomicBool>,
    install_cancelled: Arc<std::sync::atomic::AtomicBool>,
    install_transfer: crate::catalog::TransferTracker,
    installed_cache: Option<(Instant, bool)>,
    pub(super) stock_runtime_cache: Option<(Instant, PathBuf, bool)>,
    pub(super) pending_mixins_cache: Option<(Instant, PathBuf, String)>,
    road_game: Option<cross_road::RoadGame>,
    auto_launch_after_install: bool,
    pub(super) anim: pages::AnimState,
    pub(super) tutorial: pages::DashboardTutorial,
    pub(super) control_editor: Option<horizon_client::touch::TouchControls>,
    pub(super) mouse_touch: horizon_client::touch::Settings,
    worker: Option<mpsc::Receiver<std::result::Result<(), String>>>,
    error: Option<String>,
    catalog: Catalog,
    discord_presence_enabled: bool,
    hide_ui: bool,
    wallpapers_open: bool,
    wallpaper_scroll: f32,
    wallpaper_worker: Option<mpsc::Receiver<std::result::Result<(usize, String), String>>>,
    wallpaper_downloading: Option<usize>,
    wallpaper_queued_download: Option<usize>,
    wallpaper_downloaded: [bool; crate::wallpapers::WALLPAPERS.len()],
    wallpaper_previews: [Option<(u32, u32, Vec<u8>)>; crate::wallpapers::WALLPAPERS.len()],
    wallpaper_preview_palettes:
        [Option<([u8; 3], [u8; 3])>; crate::wallpapers::WALLPAPERS.len()],
    wallpaper_preview_worker: Option<
        mpsc::Receiver<(usize, u32, u32, Vec<u8>, Option<([u8; 3], [u8; 3])>)>,
    >,
    wallpaper_previews_started: bool,
    wallpaper_status: String,
    wallpaper_has_frame: bool,
    wallpaper_frame_size: [u32; 2],
    wallpaper_buffer: Vec<u8>,
    wallpaper_color: Option<[u8; 3]>,
    wallpaper_accent: Option<[u8; 3]>,
    custom_video_source_size: [u32; 2],
    custom_poster: Option<(String, u32, u32, Vec<u8>)>,
    custom_poster_dirty: bool,
    bg_poster: Option<(usize, u32, u32, Vec<u8>)>,
    bg_poster_dirty: bool,
    bg_poster_worker: Option<
        mpsc::Receiver<(usize, u32, u32, Vec<u8>, Option<([u8; 3], [u8; 3])>)>,
    >,
    bg_poster_requested: Option<usize>,
    custom_photo_rgba: Option<(u32, u32, Vec<u8>)>,
    custom_photo_dirty: bool,
    custom_photo_loaded_path: Option<String>,
    custom_photo_worker: Option<
        mpsc::Receiver<
            std::result::Result<(String, u32, u32, Vec<u8>, Option<([u8; 3], [u8; 3])>), String>,
        >,
    >,
    awaiting_custom_wallpaper: bool,
    custom_wallpaper_known: std::collections::HashSet<PathBuf>,
    targets: Vec<([f32; 4], pages::Action)>,
    list_targets: Vec<([f32; 4], pages::Action)>,
    list_view: Option<[f32; 3]>,
    pending_focus: Option<pages::Action>,
    drag: Option<gesture::Drag>,
    /// The finger that owns the current launcher touch (scroll drag, slider,
    /// tap). Other fingers are ignored by the single-pointer launcher paths:
    /// feeding every finger into one `Drag`/slider/cursor made the scroll
    /// offset, cursor and slider jump between fingers and the screen flicker
    /// whenever two or more fingers were down. (The wardrobe preview handles
    /// its own multi-touch pinch separately, before this gate.)
    touch_finger: Option<u64>,
    chooser: Option<chooser::Chooser>,
    exit_confirmation: bool,
    login: login::Login,
    wardrobe: wardrobe::Wardrobe,
    skin_online: skin_online::SkinOnlineState,
    session_worker: Option<mpsc::Receiver<std::result::Result<PreparedAccount, String>>>,
    session_ready: bool,
    prepared_session: Option<PathBuf>,
    pub(super) launching: bool,
    pub(super) launch_pending_tick: bool,
    last_discord_music: Option<String>,
    last_discord_music_poll: Instant,
    pub(super) pending_replay: Option<PathBuf>,
    pub(super) pending_world: Option<String>,
    pub(super) pending_server: Option<String>,
    pub(super) diagnostics_modal_open: bool,
    /// The last run's crash report, when there is one to read, and whether it is on screen.
    pub(super) last_run: Option<Vec<String>>,
    pub(super) last_run_open: bool,
    focus: Option<usize>,
    diagnostic_export: Option<mpsc::Receiver<std::result::Result<PathBuf, String>>>,
    pub(super) cached_game_settings: Option<(PathBuf, horizon_client::settings::Settings)>,
    pub(super) cached_touch_settings: Option<(PathBuf, horizon_client::touch::Settings)>,
    pub(super) cached_diagnostics: Option<(Instant, String, String)>,
    pub(super) last_theme_sample: Instant,
    pub(super) wallpaper_last_pull: Instant,
    pub(super) pending_config_save: bool,
    pub(super) pending_game_settings_save: bool,
    pub(super) pending_touch_settings_save: bool,
    pub(super) last_save_flush: Instant,
    save_tx: mpsc::Sender<LauncherSaveJob>,
    launcher_explicit_opengl: bool,
    last_redraw_at: Instant,
    last_rendered_at: Instant,
    consecutive_skipped_frames: u32,
    consecutive_render_errors: u32,
    rendered_frames_since_open: u32,
    vulkan_opened_at: Instant,
    vulkan_guard: Option<horizon_client::android_runtime::graphics_startup::Startup>,
    launcher_vulkan_verified: bool,
    render_fallback_attempted: bool,
    opengl_reopen_attempted: bool,
    wallpaper_fallback_disabled: bool,
}

enum LauncherSaveJob {
    Config(PathBuf, crate::catalog::Config),
    Options(PathBuf, horizon_client::settings::Settings),
    Touch(PathBuf, horizon_client::touch::Settings),
    Flush(mpsc::Sender<()>),
}

fn spawn_launcher_save_worker() -> mpsc::Sender<LauncherSaveJob> {
    let (tx, rx) = mpsc::channel::<LauncherSaveJob>();
    let _ = std::thread::Builder::new()
        .name("launcher-settings-save".into())
        .spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut cfg: Option<(PathBuf, crate::catalog::Config)> = None;
                let mut opts: Option<(PathBuf, horizon_client::settings::Settings)> = None;
                let mut touch: Option<(PathBuf, horizon_client::touch::Settings)> = None;
                let mut flush_ack: Option<mpsc::Sender<()>> = None;

                let mut take_job = |job: LauncherSaveJob| -> bool {
                    match job {
                        LauncherSaveJob::Config(home, c) => cfg = Some((home, c)),
                        LauncherSaveJob::Options(path, s) => opts = Some((path, s)),
                        LauncherSaveJob::Touch(game_home, t) => touch = Some((game_home, t)),
                        LauncherSaveJob::Flush(ack) => {
                            flush_ack = Some(ack);
                            return true;
                        }
                    }
                    false
                };

                let mut hit_flush = take_job(first);
                while !hit_flush {
                    match rx.try_recv() {
                        Ok(next) => hit_flush = take_job(next),
                        Err(_) => break,
                    }
                }
                if let Some((home, c)) = cfg {
                    let _ = c.save(&home);
                }
                if let Some((path, s)) = opts {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    crate::rust_handoff::save_launcher_options(&path, &s);
                }
                if let Some((game_home, mut t)) = touch {
                    let _ = std::fs::create_dir_all(&game_home);
                    let saved = if !t.is_default_preset() {
                        t.save_replace_preset(&game_home).is_ok()
                    } else {
                        t.save_to(&game_home.join("volt-touch.json")).is_ok()
                    };
                    if saved {
                        crate::rust_handoff::mirror_launcher_touch(&game_home);
                    }
                }
                if let Some(ack) = flush_ack {
                    let _ = ack.send(());
                }
            }
        });
    tx
}

impl Launcher {
    /// Avoid filesystem metadata reads on every launcher frame. Play itself
    /// still checks the installation directly; refresh periodically for changes
    /// made externally and immediately when the installer finishes.
    pub(super) fn installed_for_display(&mut self) -> bool {
        if let Some((checked, ready)) = self.installed_cache
            && checked.elapsed() < Duration::from_secs(2)
        {
            return ready;
        }
        // Each Volt version checks its own prepared resources: Starling for the
        // current build, the old Volt engine for the frozen 1.1.4 build.
        let ready = if self.catalog.config.volt_version.is_legacy() {
            horizon_client::official_install::ready(&self.home)
        } else {
            crate::rust_handoff::resources_ready(&self.home)
        };
        self.installed_cache = Some((Instant::now(), ready));
        ready
    }

    /// Whether tapping Play for the currently selected profile will boot stock Starling v0.9.3
    /// for active Compile v2 native mods (cached briefly per profile folder).
    pub(super) fn stock_runtime_pending_for_display(&mut self) -> bool {
        let game_home = self.catalog.config.game_home(&self.home);
        if let Some((checked, cached_home, pending)) = self.stock_runtime_cache.as_ref()
            && checked.elapsed() < Duration::from_secs(2)
            && *cached_home == game_home
        {
            return *pending;
        }
        let pending = crate::platform::is_stock_runtime_pending(&game_home);
        self.stock_runtime_cache = Some((Instant::now(), game_home, pending));
        pending
    }

    /// Comma-separated active mixin mod IDs paused to keep Volt UI (cached briefly per profile).
    pub(super) fn pending_mixins_for_display(&mut self) -> String {
        let game_home = self.catalog.config.game_home(&self.home);
        if let Some((checked, cached_home, mixins)) = self.pending_mixins_cache.as_ref()
            && checked.elapsed() < Duration::from_secs(2)
            && *cached_home == game_home
        {
            return mixins.clone();
        }
        let mixins = crate::platform::pending_mixin_mods(&game_home);
        self.pending_mixins_cache = Some((Instant::now(), game_home, mixins.clone()));
        mixins
    }

    /// Whether a new wallpaper video frame should be pulled this redraw.
    /// Pulling a frame copies a full-screen RGBA image through JNI and
    /// re-uploads it as a texture, which saturates the memory bandwidth of
    /// low-RAM phones (2–4 GiB, e.g. Infinix Hot 8) and makes the launcher
    /// look stuck; there the video updates at 10 fps instead of 60, reusing
    /// the last uploaded frame in between.
    pub(super) fn wallpaper_pull_due(&mut self) -> bool {
        if horizon_client::android_runtime::is_low_ram_android()
            && self.wallpaper_last_pull.elapsed() < Duration::from_millis(100)
        {
            return false;
        }
        self.wallpaper_last_pull = Instant::now();
        true
    }

    fn live_wallpaper_disabled(&self) -> bool {
        let ram_mib = horizon_client::android_runtime::total_ram_mib();
        self.wallpaper_fallback_disabled
            || cfg!(target_pointer_width = "32")
            || (ram_mib > 0 && ram_mib <= 4_200)
    }
    fn launcher_wallpaper_size(size: [u32; 2], viewport: [u32; 2]) -> [u32; 2] {
        // 720p-class phones with 8 GB RAM (e.g. Unisoc T606 / Mali-G57 MP1)
        // bypass is_low_ram_android() yet still stall when reading back full
        // 1080p RGBA (8.3 MiB/frame) via glReadPixels; cap to 960x540 (2 MiB).
        let short_edge = viewport[0].min(viewport[1]);
        if cfg!(target_os = "android")
            && short_edge > 0
            && short_edge <= 720
            && (size[0] > 960 || size[1] > 540)
        {
            let cap = (960.0 / size[0] as f64).min(540.0 / size[1] as f64);
            [
                ((size[0] as f64 * cap).floor() as u32 & !1).max(2),
                ((size[1] as f64 * cap).floor() as u32 & !1).max(2),
            ]
        } else {
            size
        }
    }
    fn start_wallpaper(&mut self) {
        if !self.catalog.config.use_wallpaper_background {
            crate::native_ime::wallpaper_stop();
            self.wallpaper_has_frame = false;
            return;
        }
        self.custom_poster_dirty = true;
        self.bg_poster_dirty = true;
        if let Some(rel) = self.catalog.config.custom_wallpaper_path.clone() {
            let path = self.home.join(&rel);
            if path.is_file() {
                let disable_live_video = self.live_wallpaper_disabled();
                if self.catalog.config.custom_wallpaper_is_video && !disable_live_video {
                    self.custom_photo_rgba = None;
                    self.custom_photo_loaded_path = None;
                    self.custom_photo_dirty = false;
                    let src = crate::native_ime::wallpaper_probe_size(&path);
                    self.custom_video_source_size = src;
                    let viewport = self
                        .renderer
                        .as_ref()
                        .map(|r| [r.config.width, r.config.height])
                        .unwrap_or(src);
                    self.wallpaper_frame_size = Self::launcher_wallpaper_size(
                        crate::wallpapers::frame_size(src, viewport),
                        viewport,
                    );
                    if let Err(e) =
                        crate::native_ime::wallpaper_start(&path, src, self.wallpaper_frame_size)
                    {
                        self.wallpaper_status = format!("Video unavailable: {e}");
                    }
                    return;
                } else if self.catalog.config.custom_wallpaper_is_video {
                    crate::native_ime::wallpaper_stop();
                    self.wallpaper_has_frame = false;
                    return;
                } else {
                    crate::native_ime::wallpaper_stop();
                    self.wallpaper_has_frame = false;
                    if self.custom_photo_loaded_path.as_deref() == Some(rel.as_str())
                        && self.custom_photo_rgba.is_some()
                    {
                        self.custom_photo_dirty = true;
                        return;
                    }
                    if self.custom_photo_worker.is_none() {
                        let (tx, rx) = mpsc::channel();
                        self.custom_photo_worker = Some(rx);
                        let rel_bg = rel.clone();
                        let home_bg = self.home.clone();
                        std::thread::spawn(move || {
                            let res = image::open(&path)
                                .map_err(|e| format!("Could not decode photo: {e}"))
                                .map(|img| {
                                    let max_dim = 2048u32;
                                    let scaled =
                                        if img.width() > max_dim || img.height() > max_dim {
                                            img.resize(
                                                max_dim,
                                                max_dim,
                                                image::imageops::FilterType::Triangle,
                                            )
                                        } else {
                                            img
                                        };
                                    let rgba = scaled.to_rgba8();
                                    let (w, h) = (rgba.width(), rgba.height());
                                    let raw = rgba.into_raw();
                                    crate::wallpapers::save_custom_poster_rgba(
                                        &home_bg, &rel_bg, w, h, &raw,
                                    );
                                    let sample = crate::wallpapers::sample_theme_colors(&raw);
                                    (rel_bg, w, h, raw, sample)
                                });
                            let _ = tx.send(res);
                        });
                    }
                    return;
                }
            } else {
                self.catalog.config.custom_wallpaper_path = None;
                self.catalog.config.custom_wallpaper_is_video = false;
                let _ = self.catalog.config.save(&self.home);
            }
        }
        let i = crate::wallpapers::effective_index(self.catalog.config.wallpaper_index);
        if self.live_wallpaper_disabled() {
            // On 2-4 GB RAM phones (or after a Vulkan stall fallback), continuous
            // MediaPlayer + EGL glReadPixels decoding saturates GPU/memory bandwidth
            // and freezes the dashboard. Keep the crisp static poster background instead.
            crate::native_ime::wallpaper_stop();
            self.wallpaper_has_frame = false;
            return;
        }
        if i == crate::wallpapers::DEFAULT_INDEX
            && let Err(error) = crate::wallpapers::ensure_bundled_default(&self.home)
        {
            self.wallpaper_status = format!("Default video unavailable: {error}");
            return;
        }
        if let Some(item) = crate::wallpapers::WALLPAPERS.get(i)
            && let Some(path) = crate::wallpapers::path(&self.home, i)
        {
            if std::fs::metadata(&path).is_ok_and(|m| m.len() == item.size) {
                let viewport = self.renderer.as_ref().map(|r| [r.config.width, r.config.height])
                    .unwrap_or([item.width, item.height]);
                self.wallpaper_frame_size = Self::launcher_wallpaper_size(
                    crate::wallpapers::frame_size([item.width, item.height], viewport),
                    viewport,
                );
                if let Err(e) = crate::native_ime::wallpaper_start(&path, [item.width, item.height], self.wallpaper_frame_size) {
                    self.wallpaper_status = format!("Video unavailable: {e}");
                }
            } else {
                self.wallpaper_status = "Download the selected video again.".into();
            }
        }
    }
    fn recycle_wallpaper_buffer(&mut self, batch: &mut HudBatch) {
        if let Some(patch) = batch.patches.iter_mut().find(|p| p.x == u32::MAX && p.y == u32::MAX) {
            self.wallpaper_buffer = std::mem::take(&mut patch.rgba);
        }
    }
    pub(super) fn refresh_wallpaper_downloads(&mut self) {
        for i in 0..crate::wallpapers::WALLPAPERS.len() {
            self.wallpaper_downloaded[i] = crate::wallpapers::is_downloaded(&self.home, i);
        }
    }
    pub(super) fn ensure_wallpaper_previews(&mut self) {
        if self.wallpaper_previews_started {
            return;
        }
        self.wallpaper_previews_started = true;
        let home = self.home.clone();
        let active = crate::wallpapers::effective_index(self.catalog.config.wallpaper_index);
        let (tx, rx) = mpsc::channel();
        self.wallpaper_preview_worker = Some(rx);
        std::thread::spawn(move || {
            // Decode the equipped wallpaper and first visible items first.
            let mut order = Vec::with_capacity(crate::wallpapers::WALLPAPERS.len());
            if active < crate::wallpapers::WALLPAPERS.len() {
                order.push(active);
            }
            for i in 0..crate::wallpapers::WALLPAPERS.len() {
                if i != active {
                    order.push(i);
                }
            }
            for i in order {
                if let Some((w, h, rgba, palette)) =
                    crate::wallpapers::load_or_fetch_preview(&home, i)
                    && tx.send((i, w, h, rgba, palette)).is_err()
                {
                    break;
                }
            }
        });
    }
    pub(super) fn poll_wallpaper_previews(&mut self) {
        let Some(rx) = &self.wallpaper_preview_worker else {
            return;
        };
        let mut disconnected = false;
        // Drain at most 4 thumbnails per frame so atlas uploads stay silky smooth.
        for _ in 0..4 {
            match rx.try_recv() {
                Ok((idx, w, h, rgba, palette)) => {
                    if idx < self.wallpaper_previews.len() {
                        self.wallpaper_previews[idx] = Some((w, h, rgba));
                        self.wallpaper_preview_palettes[idx] = palette;
                        if self.catalog.config.custom_wallpaper_path.is_none()
                            && crate::wallpapers::effective_index(
                                self.catalog.config.wallpaper_index,
                            ) == idx
                            && self.wallpaper_color.is_none()
                            && let Some((base, accent)) = palette
                        {
                            self.wallpaper_color = Some(base);
                            self.wallpaper_accent = Some(accent);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected {
            self.wallpaper_preview_worker = None;
        }
        if let Some(rx) = &self.bg_poster_worker {
            match rx.try_recv() {
                Ok((idx, w, h, rgba, palette)) => {
                    self.bg_poster_worker = None;
                    self.bg_poster = Some((idx, w, h, rgba));
                    self.bg_poster_dirty = true;
                    if self.catalog.config.custom_wallpaper_path.is_none()
                        && crate::wallpapers::effective_index(
                            self.catalog.config.wallpaper_index,
                        ) == idx
                        && self.wallpaper_color.is_none()
                        && let Some((base, accent)) = palette
                    {
                        self.wallpaper_color = Some(base);
                        self.wallpaper_accent = Some(accent);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.bg_poster_worker = None;
                }
            }
        }
    }
    pub(super) fn equip_wallpaper(&mut self, i: usize) -> Result<()> {
        let Some(item) = crate::wallpapers::WALLPAPERS.get(i) else {
            return Ok(());
        };
        self.catalog.config.custom_wallpaper_path = None;
        self.catalog.config.custom_wallpaper_is_video = false;
        self.custom_photo_rgba = None;
        self.custom_photo_loaded_path = None;
        self.custom_photo_dirty = false;
        self.custom_poster = None;
        self.custom_poster_dirty = false;
        self.bg_poster = None;
        self.bg_poster_dirty = true;
        self.bg_poster_requested = None;
        self.bg_poster_worker = None;
        if i != crate::wallpapers::DEFAULT_INDEX
            && let Some((pw, ph, rgba, palette)) =
                crate::wallpapers::load_cached_poster(&self.home, i)
        {
            self.bg_poster = Some((i, pw, ph, rgba));
            self.wallpaper_preview_palettes[i] = palette;
        }
        self.catalog.config.wallpaper_index = Some(i);
        self.catalog.config.use_wallpaper_background = true;
        self.wallpaper_has_frame = false;
        self.catalog.config.save(&self.home)?;
        if let Some((base, accent)) = self.wallpaper_preview_palettes[i] {
            self.wallpaper_color = Some(base);
            self.wallpaper_accent = Some(accent);
        } else if let Some((w, h, rgba, palette)) =
            crate::wallpapers::load_local_preview(&self.home, i)
        {
            self.wallpaper_previews[i] = Some((w, h, rgba));
            self.wallpaper_preview_palettes[i] = palette;
            if let Some((base, accent)) = palette {
                self.wallpaper_color = Some(base);
                self.wallpaper_accent = Some(accent);
            } else {
                self.wallpaper_color = None;
                self.wallpaper_accent = None;
            }
        } else {
            self.wallpaper_color = None;
            self.wallpaper_accent = None;
        }
        self.wallpaper_status = format!("Equipped {} ({})", item.name, item.resolution);
        self.start_wallpaper();
        Ok(())
    }
    pub(super) fn begin_wallpaper_download(&mut self, i: usize) {
        if self.wallpaper_worker.is_some() || i >= crate::wallpapers::WALLPAPERS.len() {
            return;
        }
        let home = self.home.clone();
        let (sender, receiver) = mpsc::channel();
        self.wallpaper_worker = Some(receiver);
        self.wallpaper_downloading = Some(i);
        self.wallpaper_status = format!(
            "Downloading {} ({:.1} MB)...",
            crate::wallpapers::WALLPAPERS[i].name,
            crate::wallpapers::WALLPAPERS[i].size as f64 / 1_000_000.0
        );
        std::thread::spawn(move || {
            let _ = sender.send(crate::wallpapers::download(&home, i).map(|msg| (i, msg)));
        });
    }
    pub(super) fn refresh_wardrobe_account(&mut self) {
        if self.catalog.page == Page::Skins {
            self.catalog.scroll = 0.0;
        }
        // The header shows this appearance even when another page is open.
        self.wardrobe.open(
            &self.catalog.config.name,
            &self.catalog.config.microsoft_client_id,
        );
    }

    fn edit_text(&mut self, output: horizon_client::osk::Output) {
        if let Some(tc) = &mut self.control_editor {
            let game_home = self.catalog.config.game_home(&self.home);
            let prev_cwd = std::env::current_dir().ok();
            let _ = std::env::set_current_dir(&game_home);
            let mut handled = false;
            if tc.editor.as_ref().is_some_and(|ed| {
                ed.picker_step != horizon_client::touch::PickerStep::None || ed.key_picker
            }) {
                handled = match &output {
                    horizon_client::osk::Output::Text(t) => tc.capture_custom_text(t),
                    horizon_client::osk::Output::Key(code) => tc.capture_custom_key_code(*code),
                    horizon_client::osk::Output::Backspace => {
                        tc.capture_custom_key_code(winit::keyboard::KeyCode::Backspace)
                    }
                    horizon_client::osk::Output::Enter => {
                        tc.capture_custom_key_code(winit::keyboard::KeyCode::Enter)
                    }
                    horizon_client::osk::Output::Close => false,
                };
                if handled {
                    horizon_client::touch::Settings::flush_async_saves();
                    if tc.settings.save_to(&game_home.join("volt-touch.json")).is_ok() {
                        crate::rust_handoff::mirror_launcher_touch(&game_home);
                    }
                    self.pending_touch_settings_save = false;
                    crate::platform::hide();
                }
            }
            if !handled
                && (horizon_client::touch_ui::apply_editor_button_label_output(tc, &output)
                    || horizon_client::touch_ui::apply_editor_or_preset_output(
                        tc.editor.as_mut(),
                        None,
                        &output,
                    ))
            {
                horizon_client::touch::Settings::flush_async_saves();
                if tc.settings.save_to(&game_home.join("volt-touch.json")).is_ok() {
                    crate::rust_handoff::mirror_launcher_touch(&game_home);
                }
                self.pending_touch_settings_save = false;
                if horizon_client::touch_ui::output_dismisses(&output) {
                    crate::platform::hide();
                }
                handled = true;
            }
            if let Some(prev) = prev_cwd {
                let _ = std::env::set_current_dir(prev);
            }
            if handled {
                return;
            }
        }
        if self.login.edit(self.catalog.editing, &output) {
            if matches!(
                output,
                horizon_client::osk::Output::Enter | horizon_client::osk::Output::Close
            ) {
                self.catalog.editing = None;
                crate::platform::hide();
            }
        } else if self.catalog.editing == Some("skin_online_search") {
            match output {
                horizon_client::osk::Output::Text(t) => self.catalog.skin_online_query.push_str(&t),
                horizon_client::osk::Output::Backspace => {
                    self.catalog.skin_online_query.pop();
                }
                horizon_client::osk::Output::Enter => {
                    self.catalog.editing = None;
                    crate::platform::hide();
                    self.skin_online
                        .search(self.catalog.skin_online_query.clone());
                }
                horizon_client::osk::Output::Close => {
                    self.catalog.editing = None;
                    crate::platform::hide();
                }
                horizon_client::osk::Output::Key(_) => {}
            }
        } else if self.catalog.editing == Some("exclusives_pw") {
            match output {
                horizon_client::osk::Output::Text(t) => {
                    self.skin_online.password_input.push_str(&t);
                    self.skin_online.password_error = None;
                }
                horizon_client::osk::Output::Backspace => {
                    self.skin_online.password_input.pop();
                    self.skin_online.password_error = None;
                }
                horizon_client::osk::Output::Enter => {
                    self.catalog.editing = None;
                    crate::platform::hide();
                    if self.skin_online.submit_password()
                        && self.skin_online.tab == skin_online::Tab::Exclusives
                        && (self.wardrobe.camera.yaw < 70.0 || self.wardrobe.camera.yaw > 290.0)
                    {
                        self.wardrobe.camera.yaw = 155.0;
                        self.wardrobe.camera.pitch = -6.0;
                        self.wardrobe.preview();
                    }
                }
                horizon_client::osk::Output::Close => {
                    self.catalog.editing = None;
                    crate::platform::hide();
                }
                horizon_client::osk::Output::Key(_) => {}
            }
        } else {
            let was_profile = matches!(
                self.catalog.editing,
                Some("profile_name" | "profile_desc")
            );
            self.catalog.edit(output, &self.home);
            if was_profile && self.catalog.editing.is_none() {
                self.pending_touch_settings_save = false;
                self.invalidate_settings_cache();
            }
        }
    }

    pub(super) fn new(home: PathBuf) -> Self {
        // Upgrade existing installations and pre-verify structure transforms in the background
        // so pressing Play launches immediately without main-thread I/O stalls.
        let cleanup_home = home.clone();
        std::thread::spawn(move || {
            if let Err(error) =
                horizon_client::official_install::cleanup_completed_downloads(&cleanup_home)
            {
                log::warn!("Could not clean completed Minecraft downloads: {error}");
            }
            if horizon_client::official_install::ready(&cleanup_home) {
                let _ = horizon_client::android_resources::repair_structure_transforms(
                    &cleanup_home.join("engine-data.zip"),
                    &cleanup_home
                        .join(".local/horizon-client")
                        .join(horizon_core::VANILLA_VERSION),
                );
            }
        });
        let mut catalog = Catalog::new(&home);
        // Whether the status line is still the generic "the last session ended without a
        // clean exit" text, which a more specific account of that run may replace.
        let mut generic_unclean_status = false;
        if crate::diagnostics::previous_unclean(&home) {
            catalog.status = crate::diagnostics::summary(&home);
            generic_unclean_status = true;
        }
        let native_notice = home.join("native/notice");
        if let Ok(notice) = std::fs::read_to_string(&native_notice) {
            let _ = std::fs::remove_file(&native_notice);
            let trimmed = notice.trim();
            if !trimmed.is_empty() {
                catalog.status = trimmed.to_owned();
                generic_unclean_status = false;
            }
        }
        horizon_client::android_runtime::graphics_startup::configure(home.clone());
        match horizon_client::android_runtime::graphics_startup::recover_action(&home) {
            horizon_client::android_runtime::graphics_startup::RecoveryAction::None => {}
            horizon_client::android_runtime::graphics_startup::RecoveryAction::VulkanCompatibility => {
                catalog.config.renderer = crate::catalog::RendererMode::VulkanCompatibility;
                if let Err(error) = catalog.config.save(&home) {
                    log::warn!("Could not save graphics recovery choice: {error}");
                }
                catalog.status = "Previous Vulkan startup was interrupted. Using Vulkan compatibility; you can change Rendering mode in Settings.".into();
                generic_unclean_status = false;
            }
            horizon_client::android_runtime::graphics_startup::RecoveryAction::OpenGlFallback => {
                catalog.config.renderer = crate::catalog::RendererMode::OpenGl;
                if let Err(error) = catalog.config.save(&home) {
                    log::warn!("Could not save graphics recovery choice: {error}");
                }
                catalog.status = "Vulkan startup was interrupted repeatedly on this GPU. Switched to OpenGL ES for stability; you can change Rendering mode in Settings.".into();
                generic_unclean_status = false;
            }
        }
        // A shader pack that killed the previous game start is turned off here instead
        // of being launched again: a shader pack must never be able to close the game.
        let shader_home = catalog.config.game_home(&home);
        // The last run's report also goes on the screen, because the text on the clipboard is
        // only useful to a player who knows to look for it.
        let mut last_run_report: Option<Vec<String>> = None;
        // A run that ended badly leaves the report on the clipboard even when no pack took the
        // blame: the marker only survives a death inside the pack's own loading, and the rest of
        // the ways a run can end are worth the same text.
        if let Some((pack, stage)) = horizon_client::shader_guard::pending(&shader_home)
            && crate::diagnostics::previous_unclean(&home)
            && !horizon_client::shader_guard::is_blocked(&shader_home, &pack)
        {
            let report = format!(
                "renderer: {}\n{}",
                catalog.config.renderer.label(),
                horizon_client::shader_guard::crash_report(&home, &pack, &stage)
            );
            use horizon_client::clipboard::Clipboard;
            let mut board = horizon_client::clipboard::SystemClipboard::default();
            board.set(&report);
            last_run_report = Some(report.lines().map(str::to_owned).collect());
        }
        if let Some((pack, stage)) = horizon_client::shader_guard::take_pending(&shader_home) {
            // Android's own account of the death, when it left one: a native crash in the
            // driver and an ANR look the same on the screen and are not the same bug.
            let why = match horizon_client::shader_guard::last_exit(&home) {
                Some(why) => {
                    log::warn!("shader pack {pack}: previous game run ended ({why})");
                    format!(" Android reports: {why}.")
                }
                None => String::new(),
            };
            // A crash report the player can actually hand over: the stage, Android's reason, and
            // the pack's own lines from the last run, on the clipboard, because a snackbar is
            // read once and gone.
            // The backend belongs in the report: the same pack can die on OpenGL ES and run on
            // Vulkan, and that is the first thing to know.
            let report = format!(
                "renderer: {}\n{}",
                catalog.config.renderer.label(),
                horizon_client::shader_guard::crash_report(&home, &pack, &stage)
            );
            {
                use horizon_client::clipboard::Clipboard;
                let mut board = horizon_client::clipboard::SystemClipboard::default();
                board.set(&report);
                last_run_report = Some(report.lines().map(str::to_owned).collect());
            }
            let stage = horizon_client::shader_guard::stage_label(&stage);
            // Turn Off Heavy Packs, the safeguard as a switch (Settings, Shaders): on, the pack
            // is turned off and stays off until it is picked again; off, it stays picked and
            // the next start tries it once more, as the player asked.
            if !catalog.config.shader_pack_guard {
                log::warn!(
                    "shader pack {pack}: closed the game {stage}; it stays picked (Turn Off Heavy Packs is off)"
                );
                catalog.status = format!(
                    "Shader pack '{pack}' closed the game {stage}. Turn Off Heavy Packs is off, so it stays picked and the next start tries it again.{why} The report is on your clipboard."
                );
            } else {
                // Turning the pick off only lasts until the player selects the pack again;
                // the block keeps every launch safe in between, and picking the pack again
                // is what lifts it (shader_catalog::install).
                horizon_client::shader_guard::block(&shader_home, &pack);
                crate::rust_handoff::sync_graphics_to_launcher(&shader_home);
                let options = shader_home.join("options.txt");
                let mut settings = horizon_client::settings::Settings::load(&options);
                if !settings.horizon.shader_pack.trim().is_empty() {
                    settings.horizon.shader_pack.clear();
                    crate::rust_handoff::save_launcher_options(&options, &settings);
                }
                let mut changed = false;
                if !catalog.config.shader_compatibility {
                    catalog.config.shader_compatibility = true;
                    changed = true;
                }
                if changed && let Err(error) = catalog.config.save(&home) {
                    log::warn!("Could not save shader compatibility: {error}");
                }
                horizon_client::android_runtime::configure_shader_compat(true);
                catalog.status = format!(
                    "Shader pack '{pack}' closed the game {stage}, so it stays off. To keep it on, turn off Turn Off Heavy Packs in Settings. Mobile Shader Compatibility is on; pick a pack in Shaders to try one (the same pack included).{why} The report is on your clipboard."
                );
            }
        }
        // A run that did not return normally leaves the step it was in whether or not a
        // marker was left to hold it: the marker is gone once a pack has drawn its first
        // frames, and a run that dies while loading has not reached the pack yet. The same
        // report, without turning anything off.
        if last_run_report.is_none()
            && crate::diagnostics::previous_unclean(&home)
            && let Some((pack, step)) = horizon_client::shader_guard::last_launch(&shader_home)
            && !pack.is_empty()
        {
            let report = format!(
                "renderer: {}\n{}",
                catalog.config.renderer.label(),
                horizon_client::shader_guard::crash_report(&home, &pack, &step)
            );
            {
                use horizon_client::clipboard::Clipboard;
                let mut board = horizon_client::clipboard::SystemClipboard::default();
                board.set(&report);
            }
            last_run_report = Some(report.lines().map(str::to_owned).collect());
            let why = match horizon_client::shader_guard::last_exit(&home) {
                Some(why) => format!(" Android reports: {why}."),
                None => String::new(),
            };
            log::warn!("shader pack {pack}: the last game run ended without a clean exit at step {step}{why}");
            if generic_unclean_status {
                catalog.status = format!(
                    "The last game run ended without a clean exit {} with shader pack '{pack}'.{why} The report is on your clipboard and under Last run.",
                    horizon_client::shader_guard::stage_label(&step)
                )
                .into();
            }
        }
        crate::configure_input_mode(catalog.config.input_host);
        crate::device_runtime::configure(catalog.config.device);
        catalog.config.apply_experimental_to_game(&home);
        horizon_client::ui_theme::set_active_theme(catalog.config.theme.resolve());
        horizon_client::ui_theme::set_ui_scale_percent(catalog.config.ui_scale_percent);
        horizon_client::ui_theme::motion::set_launcher_animations_disabled(
            catalog.config.disable_launcher_animations,
        );
        horizon_client::ui_theme::motion::set_game_animations_disabled(
            catalog.config.disable_game_animations,
        );
        // First run: ensure independent MCPE and GoyControl storage directories exist,
        // and initialize MCPE Controls as the default active control system on fresh installs.
        let game_home = catalog.config.game_home(&home);
        let _ = std::fs::create_dir_all(game_home.join("screenshots"));
        horizon_client::touch::Settings::ensure_system_storage(
            &game_home,
            horizon_client::touch::ControlStyle::Mcpe,
        );
        horizon_client::touch::Settings::ensure_system_storage(
            &game_home,
            horizon_client::touch::ControlStyle::GoyControl,
        );
        if let Err(error) = crate::rust_handoff::sync_control_settings(&game_home) {
            log::warn!("Cannot synchronize the game's touch layout: {error}");
        }
        let touch_file = game_home.join("volt-touch.json");
        if !touch_file.exists() {
            let touch = horizon_client::touch::Settings::default_mcpe();
            if let Some(dir) = touch_file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(error) = touch.save_to(&touch_file) {
                log::warn!("Cannot write the factory touch layout: {error}");
            }
        }
        // Pre-warm Microsoft session in background at startup so pressing Play doesn't stall.
        let prewarm_session_worker = if crate::account::Accounts::load().selected().is_some() {
            let id = catalog.config.microsoft_client_id.clone();
            let game_home = catalog.config.game_home(&home);
            let wardrobe_home = home.join("wardrobe");
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let res = (|| {
                    let (account, secrets) = login::Login::session(&id)?
                        .ok_or("The selected account changed. Choose Play again.")?;
                    // A failed fetch must not hand back the default cache: it
                    // would replace a usable one the wardrobe already had.
                    let (appearance, appearance_error) =
                        match crate::skins::cloud::fetch(&account, &secrets, &wardrobe_home) {
                            Ok(cache) => (cache, None),
                            Err(error) => (crate::skins::cloud::unavailable(), Some(error)),
                        };
                    let file = crate::account::write_session_file(
                        &game_home.join("sessions"),
                        &account,
                        &secrets,
                    )?;
                    Ok(PreparedAccount {
                        key: account.key(),
                        file,
                        appearance,
                        appearance_error,
                    })
                })();
                if let Err(unsent) = tx.send(res)
                    && let Ok(prepared) = unsent.0
                {
                    let _ = std::fs::remove_file(prepared.file);
                }
            });
            Some(rx)
        } else {
            None
        };
        // Load the selected wardrobe and its last head before the first draw:
        // the account pill must have the real face instantly, not after a page visit.
        let mut wardrobe = wardrobe::Wardrobe::new(&home);
        wardrobe.open(&catalog.config.name, &catalog.config.microsoft_client_id);
        let dp_enabled = horizon_client::settings::Settings::load(
            &catalog.config.game_home(&home).join("options.txt"),
        )
        .extras
        .discord_presence;
        crate::discord_presence_android::register_sink(false);
        if dp_enabled {
            crate::discord_presence_android::install(false);
            horizon_client::discord_presence::start(true, false);
            horizon_client::discord_presence::set_detailed(
                horizon_client::discord_presence::Status::Launcher(
                    horizon_client::discord_presence::LauncherSection::Play,
                ),
                horizon_client::discord_presence::PresenceDetails {
                    launcher_profile: Some(format!("Profile {}", catalog.config.profile + 1)),
                    launcher_quick_server: (!catalog.config.server.trim().is_empty())
                        .then(|| catalog.config.server.trim().to_owned()),
                    music_now_playing: horizon_client::internet_music::now_playing_for_discord(),
                    ..Default::default()
                },
            );
        }
        crate::platform::show_documents_of(catalog.config.volt_version.is_legacy());
        let initial_game_home = catalog.config.game_home(&home);
        let _ = crate::game_launch::ensure_game_home(&initial_game_home);
        let _ = crate::rust_handoff::sync_control_settings(&initial_game_home);
        crate::rust_handoff::consolidate_volt_files(&initial_game_home, false);
        crate::rust_handoff::sync_graphics_to_launcher(&initial_game_home);
        let mouse_touch =
            horizon_client::touch::Settings::load_from(&initial_game_home.join("volt-touch.json"));
        let skin_online = skin_online::SkinOnlineState::new(&home);
        let mut wallpaper_previews = std::array::from_fn(|_| None);
        let mut wallpaper_preview_palettes = [None; crate::wallpapers::WALLPAPERS.len()];
        let mut wallpaper_color = None;
        let mut wallpaper_accent = None;
        let mut custom_poster = None;
        let mut bg_poster = None;
        let mut bg_poster_worker = None;
        let mut bg_poster_requested = None;
        if let Some(rel) = catalog.config.custom_wallpaper_path.as_deref() {
            if let Some((pw, ph, rgba, palette)) =
                crate::wallpapers::load_custom_poster(&home, rel)
            {
                if let Some((base, accent)) = palette {
                    wallpaper_color = Some(base);
                    wallpaper_accent = Some(accent);
                }
                custom_poster = Some((rel.to_owned(), pw, ph, rgba));
            }
        } else {
            let idx = crate::wallpapers::effective_index(catalog.config.wallpaper_index);
            if idx != crate::wallpapers::DEFAULT_INDEX {
                if let Some((pw, ph, rgba, palette)) =
                    crate::wallpapers::load_cached_poster(&home, idx)
                {
                    bg_poster = Some((idx, pw, ph, rgba));
                    wallpaper_preview_palettes[idx] = palette;
                    if let Some((base, accent)) = palette {
                        wallpaper_color = Some(base);
                        wallpaper_accent = Some(accent);
                    }
                } else {
                    if let Some((pw, ph, rgba, palette)) =
                        crate::wallpapers::load_local_preview(&home, idx)
                    {
                        wallpaper_previews[idx] = Some((pw, ph, rgba));
                        wallpaper_preview_palettes[idx] = palette;
                        if let Some((base, accent)) = palette {
                            wallpaper_color = Some(base);
                            wallpaper_accent = Some(accent);
                        }
                    }
                    let (tx, rx) = mpsc::channel();
                    let home_bg = home.clone();
                    bg_poster_worker = Some(rx);
                    bg_poster_requested = Some(idx);
                    std::thread::spawn(move || {
                        if let Some((pw, ph, rgba, palette)) =
                            crate::wallpapers::load_or_extract_poster(&home_bg, idx)
                        {
                            let _ = tx.send((idx, pw, ph, rgba, palette));
                        }
                    });
                }
            }
        }
        Self {
            wardrobe,
            home,
            controller_edges: Default::default(),
            controller_repeat: None,
            window: None,
            renderer: None,
            gui: None,
            audio: None,
            game: None,
            cursor: (0.0, 0.0),
            mouse_down: false,
            focused: true,
            feedback: None,
            install: Arc::default(),
            installed_cache: None,
            stock_runtime_cache: None,
            pending_mixins_cache: None,
            install_paused: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            install_cancelled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            install_transfer: Default::default(),
            road_game: None,
            touch_finger: None,
            auto_launch_after_install: false,
            anim: Default::default(),
            tutorial: Default::default(),
            control_editor: None,
            mouse_touch,
            worker: None,
            error: None,
            catalog,
            discord_presence_enabled: dp_enabled,
            hide_ui: false,
            wallpapers_open: false,
            wallpaper_scroll: 0.0,
            wallpaper_worker: None,
            wallpaper_downloading: None,
            wallpaper_queued_download: None,
            wallpaper_downloaded: [false; crate::wallpapers::WALLPAPERS.len()],
            wallpaper_previews,
            wallpaper_preview_palettes,
            wallpaper_preview_worker: None,
            wallpaper_previews_started: false,
            wallpaper_status: "Tap any wallpaper preview to download and apply it.".into(),
            wallpaper_has_frame: false,
            wallpaper_frame_size: [0, 0],
            wallpaper_buffer: Vec::new(),
            wallpaper_color,
            wallpaper_accent,
            custom_video_source_size: [1280, 720],
            custom_poster,
            custom_poster_dirty: true,
            bg_poster,
            bg_poster_dirty: true,
            bg_poster_worker,
            bg_poster_requested,
            custom_photo_rgba: None,
            custom_photo_dirty: false,
            custom_photo_loaded_path: None,
            custom_photo_worker: None,
            awaiting_custom_wallpaper: false,
            custom_wallpaper_known: std::collections::HashSet::new(),
            targets: vec![],
            list_targets: vec![],
            list_view: None,
            pending_focus: None,
            drag: None,
            chooser: None,
            exit_confirmation: false,
            login: login::Login::new(),
            skin_online,
            session_worker: prewarm_session_worker,
            session_ready: false,
            prepared_session: None,
            launching: false,
            launch_pending_tick: false,
            last_discord_music: None,
            last_discord_music_poll: Instant::now(),
            pending_replay: None,
            pending_world: None,
            pending_server: None,
            diagnostics_modal_open: false,
            last_run_open: last_run_report.is_some(),
            last_run: last_run_report,
            focus: None,
            diagnostic_export: None,
            cached_game_settings: None,
            cached_touch_settings: None,
            cached_diagnostics: None,
            last_theme_sample: Instant::now() - Duration::from_secs(1),
            wallpaper_last_pull: Instant::now() - Duration::from_secs(1),
            pending_config_save: false,
            pending_game_settings_save: false,
            pending_touch_settings_save: false,
            last_save_flush: Instant::now(),
            save_tx: spawn_launcher_save_worker(),
            launcher_explicit_opengl: false,
            last_redraw_at: Instant::now() - Duration::from_secs(1),
            last_rendered_at: Instant::now(),
            consecutive_skipped_frames: 0,
            consecutive_render_errors: 0,
            rendered_frames_since_open: 0,
            vulkan_opened_at: Instant::now(),
            vulkan_guard: None,
            launcher_vulkan_verified: false,
            render_fallback_attempted: false,
            opengl_reopen_attempted: false,
            wallpaper_fallback_disabled: false,
        }
    }

    pub(super) fn invalidate_settings_cache(&mut self) {
        self.cached_game_settings = None;
        self.cached_touch_settings = None;
        self.cached_diagnostics = None;
    }

    pub(super) fn game_settings(&mut self) -> horizon_client::settings::Settings {
        let game_home = self.catalog.config.game_home(&self.home);
        let path = game_home.join("options.txt");
        if let Some((cached_path, cached)) = &self.cached_game_settings
            && cached_path == &path
        {
            return cached.clone();
        }
        crate::rust_handoff::sync_graphics_to_launcher(&game_home);
        let loaded = horizon_client::settings::Settings::load(&path);
        self.cached_game_settings = Some((path, loaded.clone()));
        loaded
    }

    pub(super) fn touch_settings(&mut self) -> horizon_client::touch::Settings {
        let game_home = self.catalog.config.game_home(&self.home);
        let path = game_home.join("volt-touch.json");
        if let Some((cached_path, cached)) = &self.cached_touch_settings
            && cached_path == &path
        {
            return cached.clone();
        }
        let _ = crate::rust_handoff::sync_control_settings(&game_home);
        let loaded = horizon_client::touch::Settings::load_from(&path);
        self.cached_touch_settings = Some((path, loaded.clone()));
        self.mouse_touch = loaded.clone();
        loaded
    }

    pub(super) fn mark_config_dirty(&mut self) {
        self.pending_config_save = true;
    }

    pub(super) fn flush_pending_saves(&mut self, wait: bool) {
        if !wait
            && (self.pending_config_save
                || self.pending_game_settings_save
                || self.pending_touch_settings_save)
            && self.last_save_flush.elapsed() < Duration::from_millis(160)
        {
            return;
        }
        let mut queued_any = false;
        if std::mem::take(&mut self.pending_config_save) {
            let _ = self.save_tx.send(LauncherSaveJob::Config(
                self.home.clone(),
                self.catalog.config.clone(),
            ));
            queued_any = true;
        }
        if std::mem::take(&mut self.pending_game_settings_save)
            && let Some((path, settings)) = &self.cached_game_settings
        {
            let _ = self
                .save_tx
                .send(LauncherSaveJob::Options(path.clone(), settings.clone()));
            queued_any = true;
        }
        if std::mem::take(&mut self.pending_touch_settings_save) {
            let game_home = self.catalog.config.game_home(&self.home);
            if let Some((_, touch)) = &self.cached_touch_settings {
                let _ = self
                    .save_tx
                    .send(LauncherSaveJob::Touch(game_home, touch.clone()));
                queued_any = true;
            }
        }
        if queued_any {
            self.last_save_flush = Instant::now();
        }
        if wait {
            let (ack_tx, ack_rx) = mpsc::channel();
            if self.save_tx.send(LauncherSaveJob::Flush(ack_tx)).is_ok() {
                let _ = ack_rx.recv_timeout(Duration::from_secs(2));
            }
            horizon_client::touch::Settings::flush_async_saves();
        }
    }

    fn run_game_guarded<R>(&mut self, events: &ActiveEventLoop, f: impl FnOnce(&mut Box<dyn ApplicationHandler>) -> R) {
        let Some(mut game) = self.game.take() else {
            return;
        };
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut game)));
        match res {
            Ok(_) => {
                self.game = Some(game);
            }
            Err(_) => {
                // Read before the game is dropped: a panic in its `Drop` would
                // become the last panic on record, and this is the one that
                // stopped the run.
                let report_note = if horizon_client::shader_guard::pending(
                    &self.catalog.config.game_home(&self.home),
                )
                .is_some()
                {
                    " Its report is under Last run and on your clipboard."
                } else {
                    ""
                };
                let msg = match horizon_client::shader_guard::last_panic(&self.home) {
                    Some(panic) => format!(
                        "Game stopped on: {panic} (recovered safely).{report_note} If Play closed on Vulkan, switch Renderer to OpenGL in Settings > Video."
                    ),
                    None => "Game stopped unexpectedly (recovered safely). If Play closed on Vulkan, switch Renderer to OpenGL in Settings > Video.".to_owned(),
                };
                log::error!("Horizon: {msg}");
                // A panic is not a clean return: a shader pack still inside its first
                // frames stays blamed for it (`restore_launcher`).
                horizon_client::android_runtime::note_game_ended_badly();
                horizon_client::android_runtime::return_to_launcher();
                // The stopped game still holds the window's surface until it is
                // dropped, and `restore_launcher` opens the launcher's own on the
                // same window: dropping it first keeps the driver from refusing
                // that surface (`ERROR_NATIVE_WINDOW_IN_USE_KHR`), which ended the
                // process on its way back to the launcher instead of showing this.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(game)));
                self.restore_launcher(events);
                self.fail(msg);
            }
        }
    }

    fn restore_launcher(&mut self, events: &ActiveEventLoop) {
        if !horizon_client::android_runtime::take_launcher_return() {
            return;
        }
        if let Some(mut game) = self.game.take() {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                game.exiting(events);
                drop(game);
            }));
        }
        self.invalidate_settings_cache();
        // The game returned normally, so a pending shader-launch marker no longer means a
        // crash: do not turn the pack off. A run that ended with an error or a panic did
        // not return normally: its marker stays, and the next start turns the pack off and
        // says where it stopped, as it does for a process the driver killed.
        let shader_home = self.catalog.config.game_home(&self.home);
        if horizon_client::android_runtime::take_game_ended_badly() {
            horizon_client::shader_guard::launch_step(&shader_home, "ended:badly");
            if let Some((pack, stage)) = horizon_client::shader_guard::pending(&shader_home) {
                // Blocked now, so that pressing Play again in this session does not repeat
                // it; the marker is left for the next start, which puts the report on the
                // clipboard and the screen.
                let guarded = self.catalog.config.shader_pack_guard;
                if guarded {
                    horizon_client::shader_guard::block(&shader_home, &pack);
                }
                self.catalog.status = format!(
                    "The game stopped {} with shader pack '{pack}'. Its report is on your clipboard and under Last run{}.",
                    horizon_client::shader_guard::stage_label(&stage),
                    if guarded {
                        ", and the pack stays off until you pick it again"
                    } else {
                        ""
                    }
                )
                .into();
                // The report is on the clipboard and under Last run now, not only at the
                // next start: what stopped a run is worth reading while it is still the
                // thing on the screen. Its log is this run's own, which is still being
                // written (the profile's, or the launcher's when they are the same).
                let log = [shader_home.join("logs/latest.log"), self.home.join("logs/latest.log")]
                    .iter()
                    .find_map(|path| crate::diagnostics::tail(path, 1024 * 1024).ok())
                    .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
                let report = format!(
                    "renderer: {}\n{}",
                    self.catalog.config.renderer.label(),
                    horizon_client::shader_guard::stopped_run_report(
                        &self.home, &pack, &stage, log
                    )
                );
                {
                    use horizon_client::clipboard::Clipboard;
                    let mut board = horizon_client::clipboard::SystemClipboard::default();
                    board.set(&report);
                }
                self.last_run = Some(report.lines().map(str::to_owned).collect());
                self.last_run_open = true;
            }
        } else {
            horizon_client::shader_guard::launch_clean(&shader_home);
            horizon_client::shader_guard::clear_pending(&shader_home);
        }
        self.wardrobe.preview();
        crate::game::android_reset_bundled_mods();
        crate::document_store::set_game_active(false);
        crate::performance::stop();
        let _ = crate::platform::capture_mouse(false);
        crate::platform::hide();
        horizon_client::auth::clear_current();
        self.catalog.refresh_replays(&self.home);
        self.catalog.refresh_worlds(&self.home);
        self.catalog.refresh_screenshots(&self.home);
        self.mouse_touch = self.touch_settings();
        self.session_ready = false;
        self.prepared_session = None;
        self.launching = false;
        self.launch_pending_tick = false;
        self.pending_replay = None;
        self.pending_world = None;
        self.pending_server = None;
        let dp_enabled = self.game_settings().extras.discord_presence;
        self.discord_presence_enabled = dp_enabled;
        crate::discord_presence_android::register_sink(false);
        if dp_enabled {
            crate::discord_presence_android::install(false);
            self.sync_discord_presence();
        } else {
            horizon_client::discord_presence::stop();
        }
        horizon_client::ui_theme::reset_atlas();
        self.cursor = (0.0, 0.0);
        self.drag = None;
        self.chooser = None;
        self.exit_confirmation = false;
        self.focus = None;
        self.pending_focus = None;
        if let Err(error) = std::env::set_current_dir(&self.home) {
            self.fail(error);
            return;
        }
        horizon_client::android_runtime::clear_gamepads();
        self.controller_edges = Default::default();
        self.controller_repeat = None;
        self.catalog.config = crate::catalog::Config::load(&self.home);
        self.catalog.config.input_host = horizon_client::android_runtime::input_mode();
        self.catalog.refresh(&self.home);
        self.login.refresh_status();
        crate::diagnostics::heartbeat("returned_to_launcher", || serde_json::json!({}));
        self.catalog.page = Page::Play;
        if let Ok(message) = std::fs::read_to_string(self.home.join("android-error.txt")) {
            self.error = Some(message);
        }
        if let Err(error) = self.open_guarded(events) {
            let had_window = self.window.is_some();
            let msg = error.to_string();
            self.fail(error);
            if !had_window && self.renderer.is_none() && !msg.contains("Native window unavailable")
            {
                events.exit();
            }
        } else {
            self.start_wallpaper();
        }
    }
    pub(super) fn sync_discord_presence(&self) {
        use horizon_client::discord_presence::{
            self as presence, LauncherSection, PresenceDetails, Status,
        };
        if !self.discord_presence_enabled {
            presence::set(Status::Off);
            return;
        }
        let section = match self.catalog.page {
            Page::Play => LauncherSection::Play,
            Page::Worlds | Page::Inventory => LauncherSection::Worlds,
            Page::Mods => LauncherSection::Mods,
            Page::Shaders => LauncherSection::Shaders,
            Page::Packs => LauncherSection::Resources,
            Page::Skins | Page::SkinOnline => LauncherSection::Account,
            Page::Music => LauncherSection::Music,
            Page::Replays => LauncherSection::Replays,
            Page::Settings => match self.catalog.settings_category {
                crate::catalog::SettingsCategory::Diagnostics => LauncherSection::Performance,
                crate::catalog::SettingsCategory::Account => LauncherSection::Account,
                _ => LauncherSection::Settings,
            },
            Page::ControlsStudio | Page::Compiler | Page::Installed => LauncherSection::Settings,
        };
        presence::set_detailed(
            Status::Launcher(section),
            PresenceDetails {
                launcher_profile: Some(format!("Profile {}", self.catalog.config.profile + 1)),
                launcher_quick_server: (!self.catalog.config.server.trim().is_empty())
                    .then(|| self.catalog.config.server.trim().to_owned()),
                music_now_playing: horizon_client::internet_music::now_playing_for_discord(),
                ..Default::default()
            },
        );
    }

    pub(super) fn configure_screen(&self) {
        crate::native_ime::configure_screen(
            self.catalog.config.screen.immersive,
            self.catalog.config.screen.avoid_cutout,
            self.catalog.config.screen.keep_screen_on,
        );
        winit::platform::android::set_native_content_aspect(
            self.catalog.config.screen.aspect.ratio(),
        );
    }
    fn fail(&mut self, error: impl std::fmt::Display) {
        log::error!("{error}");
        self.launching = false;
        self.launch_pending_tick = false;
        crate::diagnostics::record_error(&error.to_string());
        self.error = Some(error.to_string());
        let _ = std::fs::write(self.home.join("android-error.txt"), error.to_string());
    }

    fn request_immediate_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
    fn reset_render_health(&mut self) {
        self.last_rendered_at = Instant::now();
        self.consecutive_skipped_frames = 0;
        self.consecutive_render_errors = 0;
        self.rendered_frames_since_open = 0;
    }
    fn clear_vulkan_guard(&mut self) {
        if let Some(guard) = self.vulkan_guard.take() {
            guard.complete();
        }
    }
    fn sync_vulkan_guard(&mut self) {
        let is_vulkan = self
            .renderer
            .as_ref()
            .is_some_and(|r| r.info.backend == wgpu::Backend::Vulkan);
        if is_vulkan {
            if !self.launcher_vulkan_verified {
                // Supersedes the renderer's frame-1 marker so a post-frame-1 Vulkan
                // deadlock still triggers the 2-strike OpenGL ES fallback after relaunch.
                self.vulkan_opened_at = Instant::now();
                self.vulkan_guard = horizon_client::android_runtime::graphics_startup::begin();
            }
        } else {
            self.clear_vulkan_guard();
        }
    }
    fn recover_renderer(&mut self, events: &ActiveEventLoop, reason: &str) -> bool {
        let was_vulkan = self
            .renderer
            .as_ref()
            .is_some_and(|r| r.info.backend == wgpu::Backend::Vulkan);
        let should_fallback_to_gl = was_vulkan && !self.render_fallback_attempted;
        let should_reopen_gl = !was_vulkan
            && !self.opengl_reopen_attempted
            && (self.renderer.is_none()
                || self.renderer.as_ref().is_some_and(|r| r.device_lost())
                || self.consecutive_render_errors >= 2);
        if !should_fallback_to_gl && !should_reopen_gl {
            return false;
        }
        if should_fallback_to_gl {
            self.render_fallback_attempted = true;
            self.wallpaper_fallback_disabled = true;
            self.clear_vulkan_guard();
            log::warn!("Launcher Vulkan renderer failed/stalled ({reason}); switching to OpenGL ES");
            crate::diagnostics::heartbeat("launcher_opengl_fallback", || {
                serde_json::json!({ "reason": reason })
            });
            self.catalog.config.renderer = crate::catalog::RendererMode::OpenGl;
            if let Err(error) = self.catalog.config.save(&self.home) {
                log::warn!("Could not save OpenGL ES fallback setting: {error}");
            }
            self.catalog.status = "Vulkan stalled on this device; switched to OpenGL ES for stability. You can change Rendering mode in Settings.".into();
        } else {
            self.opengl_reopen_attempted = true;
            log::warn!("Launcher renderer failed ({reason}); reopening OpenGL ES window");
            crate::diagnostics::heartbeat("launcher_renderer_reopen", || {
                serde_json::json!({ "reason": reason })
            });
        }
        crate::native_ime::wallpaper_stop();
        self.wallpaper_has_frame = false;
        if let Some(mut renderer) = self.renderer.take() {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                renderer.suspend_surface();
                let _ = renderer.device.poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(Duration::from_millis(250)),
                });
                drop(renderer);
            }));
        }
        self.gui = None;
        self.window = None;
        horizon_client::ui_theme::reset_atlas();
        self.reset_render_health();
        self.last_redraw_at = Instant::now() - Duration::from_secs(1);
        match self.open_guarded(events) {
            Ok(()) => {
                self.error = None;
                self.request_immediate_redraw();
            }
            Err(error) => {
                self.fail(error);
            }
        }
        true
    }
    fn handle_redraw_requested(&mut self, events: &ActiveEventLoop) -> Result<()> {
        let frame_start = Instant::now();
        let (res, panicked) =
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.draw_pages())) {
                Ok(res) => (res, false),
                Err(_) => {
                    horizon_client::ui_theme::reset_atlas();
                    (
                        Err("Recovered from an unexpected launcher UI draw error".into()),
                        true,
                    )
                }
            };
        let now = Instant::now();
        let presented = matches!(res, Ok(true));
        self.last_redraw_at =
            if !presented || now.saturating_duration_since(frame_start) >= Duration::from_millis(8)
            {
                now
            } else {
                frame_start
            };
        match res {
            Ok(true) => {
                self.consecutive_skipped_frames = 0;
                self.consecutive_render_errors = 0;
                self.last_rendered_at = now;
                self.rendered_frames_since_open =
                    self.rendered_frames_since_open.saturating_add(1);
                if self.vulkan_guard.is_some()
                    && self.rendered_frames_since_open >= 8
                    && now.saturating_duration_since(self.vulkan_opened_at)
                        >= Duration::from_secs(6)
                {
                    self.launcher_vulkan_verified = true;
                    self.clear_vulkan_guard();
                }
                Ok(())
            }
            Ok(false) => {
                let can_stall = self.focused
                    && self
                        .renderer
                        .as_ref()
                        .is_some_and(|r| !r.suspended && !r.surface_retry_pending());
                if can_stall {
                    self.consecutive_skipped_frames =
                        self.consecutive_skipped_frames.saturating_add(1);
                    if self.consecutive_skipped_frames >= 3
                        && now.saturating_duration_since(self.last_rendered_at)
                            >= Duration::from_secs(3)
                    {
                        self.recover_renderer(events, "repeated skipped or timed-out frames");
                    }
                }
                Ok(())
            }
            Err(error) => {
                self.consecutive_render_errors = self.consecutive_render_errors.saturating_add(1);
                let message = error.to_string();
                let inner_panic = message.contains("frame panic");
                let lost = self.renderer.as_ref().is_some_and(|r| r.device_lost())
                    || message.contains("was lost");
                if (panicked || inner_panic || lost || self.consecutive_render_errors >= 2)
                    && self.recover_renderer(events, &message)
                {
                    Ok(())
                } else {
                    Err(error)
                }
            }
        }
    }

    /// `open` with a panic in it (a graphics driver that refuses the window in
    /// a way that panics, say) turned into the error the launcher shows: the
    /// launcher must never be the thing that takes the process down.
    fn open_guarded(&mut self, events: &ActiveEventLoop) -> Result<()> {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.open(events))) {
            Ok(opened) => opened,
            Err(_) => Err(
                "The launcher could not open its window: the graphics driver panicked. Restart the app; if it keeps happening, switch Renderer to OpenGL in Settings > Video."
                    .into(),
            ),
        }
    }

    fn open(&mut self, events: &ActiveEventLoop) -> Result<()> {
        crate::platform::set_orientation(self.catalog.config.orientation);
        self.configure_screen();
        horizon_client::ui_theme::set_android_dpi(crate::platform::display_density());
        horizon_client::ui_theme::set_ui_scale_percent(self.catalog.config.ui_scale_percent);
        // Keep the native surface unscaled so 3D resolution scaling (`world_post.scale`)
        // never compounds with whole-frame scaling, blurs the overlay, or traps GUI scale at 1.
        crate::display::set_scale(crate::display::RenderScale::default());
        horizon_client::android_runtime::configure_gpu(false);
        let mut reused = false;
        if let (Some(renderer), Some(window)) = (&mut self.renderer, &self.window) {
            if let Ok(Some(size)) = crate::display::prepare(window) {
                renderer.resize(size[0], size[1]);
            }
            renderer.recreate_surface()?;
            let size = window.inner_size();
            renderer.resize(size.width, size.height);
            reused = true;
        }
        if reused {
            self.reset_render_health();
            self.sync_vulkan_guard();
            return Ok(());
        }
        let window = Arc::new(
            events.create_window(Window::default_attributes().with_title("Volt Plus"))?,
        );
        if let Err(err) = crate::display::prepare(&window) {
            log::warn!("Deferring initial render size preparation: {err}");
        }
        let vanilla_dir = self
            .home
            .join(".local/horizon-client")
            .join(horizon_core::VANILLA_VERSION);
        let atlas_root = if vanilla_dir.join("assets/minecraft/textures/gui").is_dir() {
            vanilla_dir
        } else {
            self.home.join("installer")
        };
        // Discover the adapter limit before packing any shared sprites.
        let open_api = if self.catalog.config.renderer == crate::catalog::RendererMode::OpenGl {
            self.launcher_explicit_opengl = true;
            horizon_client::graphics::GraphicsApi::OpenGl
        } else {
            self.launcher_explicit_opengl = false;
            horizon_client::graphics::GraphicsApi::Auto
        };
        let mut renderer = game::loading_renderer(
            window.clone(),
            false,
            None,
            None,
            None,
            open_api,
        )?;
        let atlas = match HudAtlas::build(&atlas_root) {
            Ok(atlas) => atlas,
            Err(error) => {
                log::warn!(
                    "Falling back to compact boot HUD atlas on {}: {error}",
                    atlas_root.display()
                );
                self.error = Some(format!("Compact UI atlas active: {error}"));
                HudAtlas::boot()
            }
        };
        let mut gui = game::UiResources {
            atlas,
            panorama: Arc::new(horizon_client::gfx::panorama::Faces {
                size: 1,
                pixels: [0u8; 4].repeat(6),
            }),
            sounds: Some(horizon_client::sound_events::SoundRegistry::load(
                &atlas_root,
            )),
        };
        if let Err(error) = renderer.set_loading_ui(&gui.atlas, gui.panorama.as_ref()) {
            log::warn!("set_loading_ui failed on full atlas ({error}); retrying boot atlas");
            let fallback_atlas = HudAtlas::boot();
            let fallback_panorama = Arc::new(horizon_client::gfx::panorama::Faces {
                size: 1,
                pixels: [0u8; 4].repeat(6),
            });
            renderer.set_loading_ui(&fallback_atlas, fallback_panorama.as_ref())?;
            gui.atlas = fallback_atlas;
            gui.panorama = fallback_panorama;
        }
        renderer.set_present_mode(true, horizon_client::graphics::PresentMode::Fifo);
        self.renderer = Some(renderer);
        self.window = Some(window);
        self.gui = Some(gui);
        self.custom_photo_dirty = true;
        self.custom_poster_dirty = true;
        self.bg_poster_dirty = true;
        self.reset_render_health();
        self.sync_vulkan_guard();
        Ok(())
    }

    fn editor_picking_key(&self) -> bool {
        self.control_editor
            .as_ref()
            .and_then(|tc| tc.editor.as_ref())
            .is_some_and(|ed| {
                ed.picker_step != horizon_client::touch::PickerStep::None || ed.key_picker
            })
    }
    fn request_back(&mut self) {
        if crate::platform::active() && self.control_editor.is_some() {
            crate::platform::hide();
            if let Some(tc) = &mut self.control_editor
                && let Some(ed) = &mut tc.editor
                && (ed.picker_step != horizon_client::touch::PickerStep::None || ed.key_picker)
            {
                ed.picker_step = horizon_client::touch::PickerStep::None;
                ed.key_picker = false;
            }
            return;
        }
        crate::platform::hide();
        if let Some(tc) = &mut self.control_editor {
            let game_home = self.catalog.config.game_home(&self.home);
            if tc.request_editor_back() {
                let saved = if !tc.settings.is_default_preset() {
                    tc.settings.save_replace_preset(&game_home).is_ok()
                } else {
                    tc.settings.save_to(&game_home.join("volt-touch.json")).is_ok()
                };
                if saved {
                    crate::rust_handoff::mirror_launcher_touch(&game_home);
                }
                self.pending_touch_settings_save = false;
                self.invalidate_settings_cache();
                self.control_editor = None;
            }
            return;
        }
        if self.hide_ui {
            self.hide_ui = false;
            return;
        }
        if self.road_game.is_some() {
            self.road_game = None;
            return;
        }
        if !self.anim.intro_done {
            self.anim.intro_done = true;
            return;
        }
        if self.tutorial.active && !self.tutorial.closing {
            self.dismiss_dashboard_tutorial();
            return;
        }
        if self.last_run_open {
            self.last_run_open = false;
            return;
        }
        if self.diagnostics_modal_open {
            self.diagnostics_modal_open = false;
        } else if self.exit_confirmation {
            self.exit_confirmation = false;
        } else if self.catalog.fm_modal.take().is_some() {
            self.catalog.editing = None;
        } else if self.catalog.project_modal.take().is_some() {
            self.catalog.modal_worker = None;
        } else if self.login.visible {
            self.login.hide();
        } else if self.chooser.take().is_some() {
            // Back dismisses the current dialog, including the exit question.
        } else if self.catalog.music_sort_modal {
            self.catalog.music_sort_modal = false;
        } else if self.catalog.music_downloads_modal {
            self.catalog.music_downloads_modal = false;
        } else if self.catalog.music_save_modal.take().is_some() {
            self.catalog.editing = None;
        } else if self.catalog.page == Page::Music {
            self.catalog.editing = None;
            self.catalog.page = self.catalog.music_return_page;
            self.catalog.scroll = 0.0;
            self.anim.trigger_page_transition();
            self.sync_discord_presence();
        } else if self.catalog.page == Page::SkinOnline {
            self.catalog.editing = None;
            self.catalog.page = self.catalog.skin_online_return_page;
            self.catalog.scroll = 0.0;
            self.anim.trigger_page_transition();
            self.sync_discord_presence();
        } else if self.catalog.page == Page::Inventory && self.catalog.world_inspection.take().is_some() {
            self.catalog.scroll = 0.0;
        } else if self.catalog.page == Page::Installed
            && self.catalog.installed_sub_tab == crate::catalog::InstalledSubTab::FileManager
            && self.catalog.fm_back(&self.home)
        {
            // Back in File Manager pops the directory history stack.
        } else if self.catalog.page == Page::Settings
            && self.catalog.settings_category != crate::catalog::SettingsCategory::Overview
        {
            self.catalog.settings_category =
                if self.catalog.settings_category == crate::catalog::SettingsCategory::Theme {
                    crate::catalog::SettingsCategory::Launcher
                } else {
                    crate::catalog::SettingsCategory::Overview
                };
            self.catalog.scroll = 0.0;
            self.anim.trigger_page_transition();
        } else if self.catalog.editing.take().is_none() {
            self.exit_confirmation = true;
        }
        self.focus = None;
        self.pending_focus = self.exit_confirmation.then_some(pages::Action::Dismiss);
        self.targets.clear();
        self.list_targets.clear();
        self.drag = None;
        if let Err(error) = self.catalog.config.save(&self.home) {
            self.fail(error);
        }
    }

    fn action(&mut self, events: &ActiveEventLoop) -> Result<()> {
        if self.exit_confirmation
            || self.chooser.is_some()
            || self.worker.is_some()
            || self.launch_pending_tick
        {
            return Ok(());
        }
        if self.login.pending() {
            return Ok(());
        }
        if self.session_worker.is_some() {
            // A background session pre-warm may already be running when Play is tapped; mark
            // the launch pending so completion proceeds directly into the game.
            if !self.launching {
                self.launching = true;
                self.error = None;
                self.catalog.status = "Preparing account session and appearance...".into();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            return Ok(());
        }
        crate::diagnostics::heartbeat(
            "play_requested",
            || serde_json::json!({"renderer":self.catalog.config.renderer.label(),"resolution_percent":self.catalog.config.render_scale.percent()}),
        );
        horizon_client::android_runtime::configure_worker_limit(self.catalog.config.worker_limit);
        horizon_client::android_runtime::configure_cache_budget(
            self.catalog.config.cache_budget_mib,
        );
        crate::configure_input_mode(self.catalog.config.input_host);
        crate::device_runtime::configure(self.catalog.config.device);
        let replay_for_volt = self.pending_replay.is_some();
        // The dashboard switch picks the engine: the current Starling build
        // (1.2.4) boots through the bundled `rust` activity, while the frozen
        // old Volt (1.1.4) boots the in-process engine below. Replays always
        // use the old Volt engine.
        let use_legacy = self.catalog.config.volt_version.is_legacy();
        if !replay_for_volt && !use_legacy {
            if !crate::rust_handoff::resources_ready(&self.home) {
                self.launching = false;
                if self.worker.is_none() {
                    let Some(library_dir) = crate::platform::native_library_dir() else {
                        return Err("Android could not locate the app's native libraries.".into());
                    };
                    let Some(kit_bytes) = crate::platform::read_apk_asset("prepare-kit.zip") else {
                        return Err(
                            "The bundled prepare-kit.zip asset is missing from this APK.".into(),
                        );
                    };
                    crate::native_ime::wallpaper_stop();
                    self.wallpaper_has_frame = false;
                    self.error = None;
                    *self
                        .install
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Default::default();
                    self.install_paused
                        .store(false, std::sync::atomic::Ordering::Relaxed);
                    self.install_cancelled
                        .store(false, std::sync::atomic::Ordering::Relaxed);
                    self.install_transfer.reset();
                    let home = self.home.clone();
                    let install = self.install.clone();
                    let paused = self.install_paused.clone();
                    let cancelled = self.install_cancelled.clone();
                    let (sender, receiver) = mpsc::channel();
                    self.worker = Some(receiver);
                    std::thread::spawn(move || {
                        let result = crate::rust_handoff::install_controlled(
                            &home,
                            &library_dir,
                            &kit_bytes,
                            |update| {
                                while paused.load(std::sync::atomic::Ordering::Relaxed)
                                    && !cancelled.load(std::sync::atomic::Ordering::Relaxed)
                                {
                                    std::thread::sleep(Duration::from_millis(50));
                                }
                                if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                                    return false;
                                }
                                let mut current = install
                                    .lock()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                                let done = if current.stage == update.stage {
                                    current.done.max(update.done)
                                } else {
                                    update.done
                                };
                                *current = horizon_client::official_install::InstallProgress {
                                    done,
                                    ..update
                                };
                                true
                            },
                        );
                        let _ = sender.send(result);
                    });
                }
                return Ok(());
            }
            if !self.launching {
                self.launching = true;
                self.error = None;
                self.catalog.status = "Starting rust...".into();
                let game_home = self.catalog.config.game_home(&self.home);
                if !self.session_ready && crate::account::Accounts::load().selected().is_some() {
                    let id = self.catalog.config.microsoft_client_id.clone();
                    let wardrobe_home = self.home.join("wardrobe");
                    let (sender, receiver) = mpsc::channel();
                    self.session_worker = Some(receiver);
                    self.catalog.status = "Preparing account session and appearance...".into();
                    std::thread::spawn(move || {
                        let result = (|| {
                            let (account, secrets) = login::Login::session(&id)?
                                .ok_or("The selected account changed. Choose Play again.")?;
                            let (appearance, appearance_error) =
                                match crate::skins::cloud::fetch(&account, &secrets, &wardrobe_home) {
                                    Ok(cache) => (cache, None),
                                    Err(error) => (crate::skins::cloud::unavailable(), Some(error)),
                                };
                            let file = crate::account::write_session_file(
                                &game_home.join("sessions"),
                                &account,
                                &secrets,
                            )?;
                            Ok(PreparedAccount {
                                key: account.key(),
                                file,
                                appearance,
                                appearance_error,
                            })
                        })();
                        if let Err(unsent) = sender.send(result)
                            && let Ok(prepared) = unsent.0
                        {
                            let _ = std::fs::remove_file(prepared.file);
                        }
                    });
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                    return Ok(());
                }
                self.launch_pending_tick = true;
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return Ok(());
            }

            crate::platform::hide();
            self.flush_pending_saves(true);
            self.catalog.config.save(&self.home)?;
            self.catalog.config.apply_experimental_to_game(&self.home);
            let keypad_path = self
                .catalog
                .config
                .game_home(&self.home)
                .join("volt-keypad.json");
            if self.catalog.config.keypad_controls && !keypad_path.exists() {
                if let Some(dir) = keypad_path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                horizon_client::keypad::Settings {
                    enabled: true,
                    ..Default::default()
                }
                .save(&keypad_path)?;
            }
            self.catalog.config.keypad_controls = false;
            let game_home = self.catalog.config.game_home(&self.home);
            if !self.session_ready && crate::account::Accounts::load().selected().is_some() {
                let id = self.catalog.config.microsoft_client_id.clone();
                let wardrobe_home = self.home.join("wardrobe");
                let (sender, receiver) = mpsc::channel();
                self.session_worker = Some(receiver);
                self.catalog.status = "Preparing account session and appearance...".into();
                std::thread::spawn(move || {
                    let result = (|| {
                        let (account, secrets) = login::Login::session(&id)?
                            .ok_or("The selected account changed. Choose Play again.")?;
                        let (appearance, appearance_error) =
                            match crate::skins::cloud::fetch(&account, &secrets, &wardrobe_home) {
                                Ok(cache) => (cache, None),
                                Err(error) => (crate::skins::cloud::unavailable(), Some(error)),
                            };
                        let file = crate::account::write_session_file(
                            &game_home.join("sessions"),
                            &account,
                            &secrets,
                        )?;
                        Ok(PreparedAccount {
                            key: account.key(),
                            file,
                            appearance,
                            appearance_error,
                        })
                    })();
                    if let Err(unsent) = sender.send(result)
                        && let Ok(prepared) = unsent.0
                    {
                        let _ = std::fs::remove_file(prepared.file);
                    }
                });
                return Ok(());
            }
            self.session_ready = false;
            std::fs::create_dir_all(&game_home)?;
            if self.wardrobe.is_busy() {
                self.wardrobe
                    .wait_pending_sync(std::time::Duration::from_secs(5));
            }
            self.wardrobe
                .prepare_game(&self.catalog.config.name, &game_home)?;
            let extra_arguments = if crate::PUBLIC_BUILD {
                Vec::new()
            } else {
                match std::fs::read(self.home.join("android-launch.json")) {
                    Ok(bytes) => serde_json::from_slice::<Vec<String>>(&bytes)?,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
                    Err(e) => return Err(e.into()),
                }
            };
            self.audio = None;
            self.error = None;
            let _ = std::fs::remove_file(self.home.join("android-error.txt"));
            horizon_client::android_runtime::clear_gamepads();
            self.controller_edges = Default::default();
            self.controller_repeat = None;
            let world = self.pending_world.take();
            let explicit_server = if world.is_some() {
                None
            } else {
                self.pending_server.take()
            };
            let handoff = crate::rust_handoff::RustHandoff {
                private_home: self.home.clone(),
                game_home,
                profile: self.catalog.config.profile,
                session_file: self.prepared_session.take(),
                offline_name: crate::catalog::truncate_player_name(&self.catalog.config.name),
                server: if world.is_some() {
                    String::new()
                } else {
                    explicit_server
                        .unwrap_or_else(|| self.catalog.config.server.clone())
                        .trim()
                        .to_owned()
                },
                world,
                extra_arguments,
                open_gl: self.catalog.config.renderer == crate::catalog::RendererMode::OpenGl,
                gpu_batching: self.catalog.config.renderer == crate::catalog::RendererMode::Vulkan,
            };
            self.flush_pending_saves(true);
            self.clear_vulkan_guard();
            crate::native_ime::wallpaper_stop();
            self.wallpaper_has_frame = false;
            crate::rust_handoff::launch(&handoff)?;
            self.invalidate_settings_cache();
            self.launching = false;
            self.installed_cache = None;
            self.stock_runtime_cache = None;
            self.pending_mixins_cache = None;
            self.catalog.status = "rust is running.".into();
            return Ok(());
        }
        if horizon_client::official_install::ready(&self.home) {
            if !self.launching {
                self.launching = true;
                self.error = None;
                self.catalog.status = "Starting volt...".into();
                let game_home = self.catalog.config.game_home(&self.home);
                if !self.session_ready && crate::account::Accounts::load().selected().is_some() {
                    let id = self.catalog.config.microsoft_client_id.clone();
                    let wardrobe_home = self.home.join("wardrobe");
                    let (sender, receiver) = mpsc::channel();
                    self.session_worker = Some(receiver);
                    self.catalog.status = "Preparing account session and appearance...".into();
                    std::thread::spawn(move || {
                        let result = (|| {
                            let (account, secrets) = login::Login::session(&id)?
                                .ok_or("The selected account changed. Choose Play again.")?;
                            let (appearance, appearance_error) =
                                match crate::skins::cloud::fetch(&account, &secrets, &wardrobe_home) {
                                    Ok(cache) => (cache, None),
                                    Err(error) => (crate::skins::cloud::unavailable(), Some(error)),
                                };
                            let file = crate::account::write_session_file(
                                &game_home.join("sessions"),
                                &account,
                                &secrets,
                            )?;
                            Ok(PreparedAccount {
                                key: account.key(),
                                file,
                                appearance,
                                appearance_error,
                            })
                        })();
                        if let Err(unsent) = sender.send(result)
                            && let Ok(prepared) = unsent.0
                        {
                            let _ = std::fs::remove_file(prepared.file);
                        }
                    });
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                    return Ok(());
                }
                self.launch_pending_tick = true;
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return Ok(());
            }
            horizon_client::android_resources::repair_structure_transforms(
                &self.home.join("engine-data.zip"),
                &self
                    .home
                    .join(".local/horizon-client")
                    .join(horizon_core::VANILLA_VERSION),
            )?;
            crate::platform::hide();
            self.catalog.config.save(&self.home)?;
            self.catalog.config.apply_experimental_to_game(&self.home);
            // Migrate the earlier launcher preset once; subsequent edits belong to Key Binds.
            let keypad_path = self
                .catalog
                .config
                .game_home(&self.home)
                .join("volt-keypad.json");
            if self.catalog.config.keypad_controls && !keypad_path.exists() {
                if let Some(dir) = keypad_path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                horizon_client::keypad::Settings {
                    enabled: true,
                    ..Default::default()
                }
                .save(&keypad_path)?;
            }
            self.catalog.config.keypad_controls = false;
            let game_home = self.catalog.config.game_home(&self.home);
            if !self.session_ready && crate::account::Accounts::load().selected().is_some() {
                let id = self.catalog.config.microsoft_client_id.clone();
                let wardrobe_home = self.home.join("wardrobe");
                let (sender, receiver) = mpsc::channel();
                self.session_worker = Some(receiver);
                self.catalog.status = "Preparing account session and appearance...".into();
                std::thread::spawn(move || {
                    let result = (|| {
                        let (account, secrets) = login::Login::session(&id)?
                            .ok_or("The selected account changed. Choose Play again.")?;
                        let (appearance, appearance_error) =
                            match crate::skins::cloud::fetch(&account, &secrets, &wardrobe_home) {
                                Ok(cache) => (cache, None),
                                Err(error) => (crate::skins::cloud::unavailable(), Some(error)),
                            };
                        let file = crate::account::write_session_file(
                            &game_home.join("sessions"),
                            &account,
                            &secrets,
                        )?;
                        Ok(PreparedAccount {
                            key: account.key(),
                            file,
                            appearance,
                            appearance_error,
                        })
                    })();
                    if let Err(unsent) = sender.send(result)
                        && let Ok(prepared) = unsent.0
                    {
                        let _ = std::fs::remove_file(prepared.file);
                    }
                });
                return Ok(());
            }
            self.session_ready = false;
            std::fs::create_dir_all(&game_home)?;
            // Wait briefly for any in-flight skin upload/sync before launching so Mojang's
            // servers and horizon-appearance.json always reflect the newly equipped skin/cape.
            if self.wardrobe.is_busy() {
                self.wardrobe
                    .wait_pending_sync(std::time::Duration::from_secs(5));
            }
            self.wardrobe
                .prepare_game(&self.catalog.config.name, &game_home)?;
            let mut extra_arguments = if crate::PUBLIC_BUILD {
                Vec::new()
            } else {
                match std::fs::read(self.home.join("android-launch.json")) {
                    Ok(bytes) => serde_json::from_slice::<Vec<String>>(&bytes)?,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
                    Err(e) => return Err(e.into()),
                }
            };
            self.audio = None;
            self.error = None;
            let _ = std::fs::remove_file(self.home.join("android-error.txt"));
            if self.catalog.config.record_performance || self.catalog.config.device.gpu_profile {
                crate::performance::start(
                    &self.home,
                    serde_json::json!({
                        "renderer": self.catalog.config.renderer.label(),
                        "resolution_percent": self.catalog.config.render_scale.percent(),
                        "source_commit": option_env!("HORIZON_ANDROID_BUILD_COMMIT"),
                        "source_dirty": option_env!("HORIZON_ANDROID_BUILD_DIRTY"),
                        "performance_recording": self.catalog.config.record_performance,
                        "gpu_profiling": self.catalog.config.device.gpu_profile,
                    }),
                )?;
            }
            // The A press that launches the game must not accept its first menu too.
            horizon_client::android_runtime::clear_gamepads();
            self.controller_edges = Default::default();
            self.controller_repeat = None;
            let replay_path = self.pending_replay.take();
            let world = if replay_path.is_some() {
                None
            } else {
                self.pending_world.take()
            };
            let explicit_server = if replay_path.is_some() || world.is_some() {
                None
            } else {
                self.pending_server.take()
            };
            let request = crate::game_launch::LaunchRequest {
                resources: self
                    .home
                    .join(".local/horizon-client")
                    .join(horizon_core::VANILLA_VERSION),
                game_home,
                session_file: self.prepared_session.take(),
                offline_name: crate::catalog::truncate_player_name(&self.catalog.config.name),
                server: if replay_path.is_some() || world.is_some() {
                    String::new()
                } else {
                    explicit_server
                        .unwrap_or_else(|| self.catalog.config.server.clone())
                        .trim()
                        .to_owned()
                },
                world,
                replay_path,
                control_socket: (!crate::PUBLIC_BUILD).then(|| self.home.join("control.json")),
                extra_arguments,
                open_gl: self.catalog.config.renderer == crate::catalog::RendererMode::OpenGl,
                gpu_batching: self.catalog.config.renderer == crate::catalog::RendererMode::Vulkan,
            };
            // Remember which shader pack this launch uses: if the process dies while its
            // pipelines are built, the next launcher start turns that pack off.
            let guard_home = self.catalog.config.game_home(&self.home);
            let pack = horizon_client::settings::Settings::load(&guard_home.join("options.txt"))
                .horizon
                .shader_pack;
            horizon_client::shader_guard::mark_pending(&guard_home, &pack);
            // The panics a report shows are the ones this run leaves: an older
            // run's must not be read as this one's.
            for stale in ["last-rust-panic.txt", "previous-rust-panic.txt"] {
                let _ = std::fs::remove_file(self.home.join("performance").join(stale));
            }
            // Flush any debounced launcher/settings/touch saves before handing off to the game.
            self.flush_pending_saves(true);
            let can_reuse_renderer = self
                .renderer
                .as_ref()
                .zip(self.window.as_ref())
                .is_some_and(|(renderer, _)| {
                    if renderer.suspended {
                        return false;
                    }
                    let want_opengl =
                        self.catalog.config.renderer == crate::catalog::RendererMode::OpenGl;
                    match renderer.info.backend {
                        wgpu::Backend::Gl => want_opengl || !self.launcher_explicit_opengl,
                        wgpu::Backend::Vulkan => !want_opengl,
                        _ => false,
                    }
                });
            crate::document_store::set_game_active(true);
            let game = match crate::game_launch::start_with_handoff(request, || {
                // Stop decoding while the game owns the Android window.
                self.clear_vulkan_guard();
                crate::native_ime::wallpaper_stop();
                self.wallpaper_has_frame = false;
                self.custom_photo_dirty = true;
                self.custom_poster_dirty = true;
                self.bg_poster_dirty = true;
                self.gui = None;
                self.wardrobe.release_runtime_cache();
                horizon_client::ui_theme::reset_atlas();
                if can_reuse_renderer
                    && let (Some(window), Some(mut renderer)) =
                        (self.window.take(), self.renderer.take())
                {
                    // Reuse the live window & GPU surface via ReplacementContext so Android never
                    // tears down and recreates VkSurfaceKHR/EGLSurface on the same ANativeWindow.
                    let context = renderer.take_replacement_context();
                    drop(renderer);
                    Some(crate::game::AndroidLauncherHandoff { window, context })
                } else {
                    // Drain GPU work and detach the surface before opening a different backend.
                    if let Some(mut renderer) = self.renderer.take() {
                        renderer.suspend_surface();
                        let _ = renderer.device.poll(wgpu::PollType::wait_indefinitely());
                    }
                    self.window = None;
                    None
                }
            }) {
                Ok(game) => game,
                Err(error) => {
                    crate::document_store::set_game_active(false);
                    crate::performance::stop();
                    return Err(error);
                }
            };
            self.game = Some(game);
            // A new game starts with its window in sight: the hidden flag is the game's own.
            crate::device_runtime::set_out_of_sight(false);
            self.run_game_guarded(events, |g| g.resumed(events));
            self.restore_launcher(events);
            self.configure_screen();
            crate::platform::hide_os_pointer();
        } else {
            if !self.home.join("engine-data.zip").is_file() {
                return Err(
                    "This APK is missing its engine data. Install a complete build.".into(),
                );
            }
            self.error = None;
            *self
                .install
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Default::default();
            self.install_paused
                .store(false, std::sync::atomic::Ordering::Relaxed);
            self.install_cancelled
                .store(false, std::sync::atomic::Ordering::Relaxed);
            self.install_transfer.reset();
            let home = self.home.clone();
            let install = self.install.clone();
            let paused = self.install_paused.clone();
            let cancelled = self.install_cancelled.clone();
            let (sender, receiver) = mpsc::channel();
            self.worker = Some(receiver);
            std::thread::spawn(move || {
                let result =
                    horizon_client::official_install::install_controlled(&home, |update| {
                        while paused.load(std::sync::atomic::Ordering::Relaxed)
                            && !cancelled.load(std::sync::atomic::Ordering::Relaxed)
                        {
                            std::thread::sleep(Duration::from_millis(50));
                        }
                        if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                            return false;
                        }
                        let mut current = install
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        let done = if current.stage == update.stage {
                            current.done.max(update.done)
                        } else {
                            update.done
                        };
                        *current =
                            horizon_client::official_install::InstallProgress { done, ..update };
                        true
                    });
                let _ = sender.send(result.map_err(|e| e.to_string()));
            });
        }
        Ok(())
    }
}

impl ApplicationHandler for Launcher {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        self.configure_screen();
        if self.game.is_some() {
            self.run_game_guarded(events, |g| g.resumed(events));
            self.restore_launcher(events);
            return;
        }
        let had_window = self.window.is_some();
        if !self.pending_game_settings_save && !self.pending_touch_settings_save {
            horizon_client::touch::Settings::flush_async_saves();
            let game_home = self.catalog.config.game_home(&self.home);
            let _ = crate::rust_handoff::sync_control_settings(&game_home);
            crate::rust_handoff::consolidate_volt_files(
                &game_home,
                crate::platform::is_stock_runtime_pending(&game_home),
            );
            crate::rust_handoff::sync_graphics_to_launcher(&game_home);
            self.invalidate_settings_cache();
        }
        self.login.wake();
        if let Err(error) = self.open_guarded(events) {
            let msg = error.to_string();
            self.fail(error);
            if !had_window && self.renderer.is_none() && !msg.contains("Native window unavailable")
            {
                events.exit();
            }
        } else {
            // Some Android 9/10 skins (e.g. XOS/HiOS) omit a fresh Focused(true)
            // after Resumed, leaving the loop idle after suspended() cleared
            // self.focused. Restore focus and request an immediate redraw.
            self.focused = true;
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            self.start_wallpaper();
        }
    }
    fn suspended(&mut self, events: &ActiveEventLoop) {
        crate::diagnostics::heartbeat("suspended", || serde_json::json!({}));
        self.flush_pending_saves(true);
        if self.game.is_some() {
            self.run_game_guarded(events, |g| g.suspended(events));
            self.restore_launcher(events);
            return;
        }
        self.drag = None;
        self.focused = false;
        self.clear_vulkan_guard();
        crate::native_ime::wallpaper_stop();
        // Keep the last texture while Android briefly loses focus (screenshots,
        // notification shade); decoding restarts after the surface resumes.
        let _ = crate::device_runtime::gyro(false, 1.0, 0);
        if let Some(renderer) = &mut self.renderer {
            renderer.suspend_surface();
            // Another app is in front: hand back every cache the launcher remakes on return, so
            // being backgrounded is not what makes Android kill the process.
            renderer.release_memory();
        }
    }
    /// `onLowMemory`: give the renderer's rebuildable caches back before Android kills us.
    fn memory_warning(&mut self, events: &ActiveEventLoop) {
        crate::diagnostics::heartbeat("low_memory", || serde_json::json!({}));
        if self.game.is_some() {
            self.run_game_guarded(events, |g| g.memory_warning(events));
            self.restore_launcher(events);
            return;
        }
        if let Some(renderer) = &mut self.renderer {
            renderer.release_memory();
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if crate::documents::handle_event(&event) {
            return;
        }
        if matches!(event, WindowEvent::Resized(_)) {
            let _ = crate::native_ime::viewport_bottom();
        }
        if let WindowEvent::Focused(focused) = &event {
            self.focused = *focused;
            if *focused { self.configure_screen(); }
            crate::device_runtime::set_out_of_sight(!*focused);
        }
        if self.game.is_some() {
            self.run_game_guarded(events, |g| g.window_event(events, id, event));
            self.restore_launcher(events);
            return;
        }
        let result = match event {
            WindowEvent::CloseRequested => {
                self.request_back();
                Ok(())
            }
            WindowEvent::Resized(size) => {
                if let Some(r) = &mut self.renderer {
                    r.resize(size.width, size.height);
                }
                let viewport = self
                    .renderer
                    .as_ref()
                    .map(|r| [r.config.width, r.config.height])
                    .unwrap_or([size.width, size.height]);
                if !self.live_wallpaper_disabled() {
                    if self.catalog.config.custom_wallpaper_path.is_some()
                        && self.catalog.config.custom_wallpaper_is_video
                    {
                        let target = Self::launcher_wallpaper_size(
                            crate::wallpapers::frame_size(self.custom_video_source_size, viewport),
                            viewport,
                        );
                        if size.width > 0 && size.height > 0 && target != self.wallpaper_frame_size
                        {
                            self.start_wallpaper();
                        }
                    } else if self.catalog.config.custom_wallpaper_path.is_none()
                        && let Some(item) = crate::wallpapers::WALLPAPERS.get(
                            crate::wallpapers::effective_index(self.catalog.config.wallpaper_index),
                        )
                    {
                        let target = Self::launcher_wallpaper_size(
                            crate::wallpapers::frame_size([item.width, item.height], viewport),
                            viewport,
                        );
                        if size.width > 0 && size.height > 0 && target != self.wallpaper_frame_size
                        {
                            self.start_wallpaper();
                        }
                    }
                }
                self.request_immediate_redraw();
                Ok(())
            }
            WindowEvent::CursorMoved { position, .. } => {
                crate::touch_input(false);
                self.focus = None;
                self.pending_focus = None;
                self.cursor = (position.x, position.y);
                if self.control_editor.is_some() && self.mouse_down {
                    self.control_editor_pointer(
                        u64::MAX,
                        position.x,
                        position.y,
                        TouchPhase::Moved,
                    );
                }
                self.request_immediate_redraw();
                Ok(())
            }
            WindowEvent::Touch(touch) => {
                crate::touch_input(true);
                if touch.phase == TouchPhase::Started
                    && !self.focused
                    && self.renderer.as_ref().is_some_and(|r| !r.suspended)
                {
                    // HiOS/XOS overlays can send Focused(false) and omit Focused(true);
                    // a direct touch on the live window confirms it is back in front.
                    self.focused = true;
                    self.reset_render_health();
                    crate::device_runtime::set_out_of_sight(false);
                    self.request_immediate_redraw();
                }
                self.touch_event(events, touch)
            }
            WindowEvent::Focused(true) => {
                self.reset_render_health();
                self.request_immediate_redraw();
                Ok(())
            }
            WindowEvent::Focused(false) => {
                crate::diagnostics::heartbeat("launcher_background", || serde_json::json!({}));
                horizon_client::android_runtime::clear_gamepads();
                self.controller_repeat = None;
                self.mouse_down = false;
                self.drag = None;
                let _ = crate::device_runtime::gyro(false, 1.0, 0);
                Ok(())
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                crate::touch_input(false);
                self.request_immediate_redraw();
                if self.control_editor.is_some() {
                    if state == ElementState::Pressed {
                        self.mouse_down = true;
                        self.control_editor_pointer(
                            u64::MAX,
                            self.cursor.0,
                            self.cursor.1,
                            TouchPhase::Started,
                        );
                    } else if std::mem::take(&mut self.mouse_down) {
                        self.control_editor_pointer(
                            u64::MAX,
                            self.cursor.0,
                            self.cursor.1,
                            TouchPhase::Ended,
                        );
                    }
                    Ok(())
                } else if state == ElementState::Pressed {
                    self.mouse_down = true;
                    Ok(())
                } else if std::mem::take(&mut self.mouse_down) {
                    self.activate(events)
                } else {
                    Ok(())
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                crate::touch_input(false);
                if self.exit_confirmation {
                    return;
                }
                let y = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y * 42.0,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32 / self.ui_density(),
                };
                if let Some(chooser) = &mut self.chooser {
                    chooser.scroll = (chooser.scroll - y).max(0.0);
                } else if self.wallpapers_open {
                    self.wallpaper_scroll = (self.wallpaper_scroll - y).max(0.0);
                } else if self.catalog.page == Page::SkinOnline {
                    self.skin_online.scroll = (self.skin_online.scroll - y).max(0.0);
                } else {
                    self.catalog.scroll = (self.catalog.scroll - y).max(0.0);
                }
                self.request_immediate_redraw();
                Ok(())
            }
            WindowEvent::RedrawRequested => self.handle_redraw_requested(events),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.request_immediate_redraw();
                if self.editor_picking_key() {
                    if !event.repeat {
                        self.type_key(event);
                    }
                    Ok(())
                } else if event.physical_key
                    == winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Escape)
                    || event.logical_key
                        == winit::keyboard::Key::Named(winit::keyboard::NamedKey::BrowserBack)
                {
                    self.type_key(event);
                    Ok(())
                } else if self.navigate(&event) {
                    Ok(())
                } else if self.catalog.editing.is_none()
                    && !event.repeat
                    && matches!(
                        event.logical_key,
                        winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter)
                    )
                {
                    self.activate(events)
                } else {
                    self.type_key(event);
                    Ok(())
                }
            }
            WindowEvent::Ime(winit::event::Ime::Commit(text)) => {
                self.edit_text(horizon_client::osk::Output::Text(text));
                self.request_immediate_redraw();
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.fail(error);
        }
    }
    fn device_event(&mut self, events: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        if matches!(event, DeviceEvent::Removed) {
            self.mouse_down = false;
            self.drag = None;
        }
        if self.game.is_some() {
            self.run_game_guarded(events, |g| g.device_event(events, id, event));
        } else {
            horizon_client::android_runtime::gamepad_event(
                winit::platform::android::native_device_id(id),
                &event,
            );
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if self.game.is_some() {
            self.run_game_guarded(events, |g| g.about_to_wait(events));
            self.restore_launcher(events);
            return;
        }
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.about_to_wait_launcher(events);
        }))
        .is_err()
        {
            self.fail("Recovered from an unexpected launcher tick error");
        }
        self.flush_pending_saves(false);
        if self.game.is_some() {
            return;
        }
        let suspended = self.renderer.as_ref().map_or(true, |r| r.suspended);
        let low_ram = horizon_client::android_runtime::is_low_ram_android();
        if suspended || !self.focused {
            let wait_ms = if self.login.pending() { 150 } else { 250 };
            events.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(wait_ms),
            ));
        } else {
            let live_wallpaper =
                self.wallpaper_has_frame && self.catalog.config.use_wallpaper_background;
            let theme_animated = !low_ram && {
                let theme = horizon_client::ui_theme::active_theme();
                (theme.is_horizon || theme.is_nightly || theme.is_custom)
                    && !horizon_client::ui_theme::motion::reduced_motion()
                    && !horizon_client::ui_theme::motion::launcher_animations_disabled()
            };
            let active_ui = self.worker.is_some()
                || self.wallpaper_worker.is_some()
                || self.tutorial.is_animating()
                || self.launching
                || self.session_worker.is_some()
                || self.catalog.busy()
                || self.drag.is_some()
                || self.control_editor.is_some()
                || self
                    .catalog
                    .project_modal
                    .as_ref()
                    .is_some_and(|m| m.loading)
                || self.anim.is_active()
                || theme_animated
                || self.wardrobe.is_animating()
                || (self.catalog.page == Page::SkinOnline && self.skin_online.is_animating())
                || self
                    .feedback
                    .is_some_and(|(_, t)| t.elapsed() < Duration::from_millis(280));
            let frame_ms = if active_ui {
                if low_ram || self.catalog.config.battery_perf_mode { 33 } else { 16 }
            } else if live_wallpaper {
                100
            } else if self.login.pending() {
                120
            } else if low_ram {
                200
            } else {
                80
            };
            // On Android winit, calling request_redraw() unconditionally here sets
            // ALooper's poll timeout to Duration::ZERO, defeating frame_ms pacing and
            // busy-spinning the single-core GPU / main thread.
            let now = Instant::now();
            let interval = Duration::from_millis(frame_ms);
            let elapsed = now.saturating_duration_since(self.last_redraw_at);
            if elapsed >= interval {
                if let Some(window) = &self.window {
                    window.request_redraw();
                    self.last_redraw_at = now;
                }
                events.set_control_flow(ControlFlow::WaitUntil(now + interval));
            } else {
                events.set_control_flow(ControlFlow::WaitUntil(self.last_redraw_at + interval));
            }
        }
    }
    fn exiting(&mut self, events: &ActiveEventLoop) {
        self.flush_pending_saves(true);
        self.clear_vulkan_guard();
        if let Some(game) = &mut self.game {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                game.exiting(events);
            }));
        }
    }
}

impl Launcher {
    fn about_to_wait_launcher(&mut self, events: &ActiveEventLoop) {
        crate::diagnostics::heartbeat("launcher", || serde_json::json!({}));
        if let Some(result) = self
            .diagnostic_export
            .as_ref()
            .and_then(|r| r.try_recv().ok())
        {
            self.diagnostic_export = None;
            self.catalog.status = match result {
                Ok(path) => match crate::documents::export_file(&self.home, 0, &path) {
                    Ok(message) => format!(
                        "{} Review the ZIP before sharing; nothing was uploaded.",
                        message
                    ),
                    Err(error) => format!(
                        "Diagnostic ZIP created, but could not open save picker: {error}"
                    ),
                },
                Err(error) => format!("Diagnostic export failed: {error}"),
            };
        }
        crate::platform::poll_gamepad_connections();
        if let Err(error) = self.controller_frame(events) {
            self.fail(error);
        }
        if let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer)
            && let Err(error) = crate::display::apply(window, renderer)
        {
            crate::display::set_scale(crate::display::RenderScale::default());
            self.fail(error);
        }
        if let Some(result) = self.worker.as_ref().and_then(|w| w.try_recv().ok()) {
            self.worker = None;
            self.installed_cache = None;
            self.stock_runtime_cache = None;
            self.pending_mixins_cache = None;
            if self.install_cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                self.road_game = None;
                self.auto_launch_after_install = false;
                self.catalog.status = "Game preparation cancelled. Completed downloads are kept.".into();
            } else if let Err(error) = result {
                self.road_game = None;
                self.auto_launch_after_install = false;
                let message = error.to_string();
                if message.contains("Dns Failed") || message.contains("lookup address") {
                    self.fail("Minecraft download interrupted: DNS could not resolve the download host. Check your connection, VPN or Private DNS, then retry Download. Completed files are kept.");
                } else {
                    self.fail(error);
                }
            } else if self.auto_launch_after_install {
                // Keep the request pending while account pre-warming or another
                // modal blocks launching; do not silently drop the handoff.
                self.road_game = None;
            }
        }
        if let Some(tc) = &mut self.control_editor
            && let Some(ed) = &mut tc.editor
            && std::mem::take(&mut ed.keyboard_request)
        {
            if ed.picker_step != horizon_client::touch::PickerStep::None || ed.key_picker {
                crate::platform::show_key_capture();
            } else {
                let text = if ed.editing_button_label {
                    ed.button_label_input.clone()
                } else if ed.editing_save_desc {
                    ed.save_desc_input.clone()
                } else {
                    ed.save_name_input.clone()
                };
                crate::platform::show(&text);
            }
        }
        for out in crate::platform::poll() {
            if matches!(out, horizon_client::osk::Output::Enter) {
                crate::platform::hide();
            }
            self.edit_text(out);
        }
        if let Some(audio) = &mut self.audio {
            audio.tick(false, &Default::default());
        }
        self.catalog.poll(&self.home);
        if self.last_discord_music_poll.elapsed() >= std::time::Duration::from_millis(800) {
            self.last_discord_music_poll = Instant::now();
            let now_music = horizon_client::internet_music::now_playing_for_discord();
            if now_music != self.last_discord_music {
                self.last_discord_music = now_music;
                self.sync_discord_presence();
            }
        }
        self.wardrobe.poll();
        self.skin_online.poll();
        if let Some(notice) = crate::documents::poll() {
            horizon_client::internet_music::invalidate_offline_cache();
            horizon_client::internet_music::register_extra_root(
                &self.catalog.config.game_home(&self.home),
            );
            self.wardrobe.reload();
            if self.catalog.page == Page::Music {
                self.catalog.music_status = notice.text.clone();
            }
            self.catalog.status = notice.text;
            if notice.changed {
                self.catalog.refresh(&self.home);
                self.catalog.refresh_worlds(&self.home);
                self.catalog.refresh_screenshots(&self.home);
                if notice.kind.is_some()
                    || (self.catalog.page != Page::Inventory
                        && self.catalog.page != Page::Skins
                        && self.catalog.page != Page::Music)
                {
                    self.catalog.show_installed(notice.kind);
                }
            }
        }
        for result in crate::gallery::poll() {
            self.catalog.status = result.unwrap_or_else(|e| format!("File export failed: {e}"));
        }
        if self.login.poll() {
            self.session_worker = None;
            self.prepared_session = None;
            self.session_ready = false;
            self.refresh_wardrobe_account();
        }
        if let Some(result) = self.session_worker.as_ref().and_then(|w| w.try_recv().ok()) {
            let launch_pending = self.launching
                || self.catalog.status == "Preparing account session and appearance...";
            self.session_worker = None;
            match result {
                Ok(prepared) => {
                    // Only the current selection may publish the game handoff.
                    if crate::account::Accounts::load()
                        .selected()
                        .is_none_or(|a| a.key() != prepared.key)
                    {
                        self.launching = false;
                        self.launch_pending_tick = false;
                        let _ = std::fs::remove_file(prepared.file);
                        self.catalog.status =
                            "The selected account changed. Choose Play again.".into();
                    } else {
                        let root = self.home.join("wardrobe");
                        // A failed fetch left no appearance to hand the game, so
                        // the account's last good cloud cache stands in; a
                        // failed prewarm must not take it away.
                        let cache = prepared.appearance;
                        // The pre-warm's cache also spares the gallery a second
                        // fetch; the wardrobe keeps its own if it already has a
                        // better one or a fetch of its own in flight.
                        let _ = self.wardrobe.accept_prefetched(&prepared.key, cache.clone());
                        // The wardrobe's own successful cache wins over the
                        // pre-warm's: it is the same account's, fetched at
                        // least as recently.
                        let cloud = self.wardrobe.game_cloud(&prepared.key, Some(&cache));
                        let appearance =
                            crate::skins::library::Library::load(&root).and_then(|library| {
                                library.prepare_game(
                                     &root,
                                     &prepared.key,
                                     &self.catalog.config.game_home(&self.home),
                                     cloud.as_ref(),
                                 )
                             });
                        match appearance {
                            Ok(()) => {
                                self.prepared_session = Some(prepared.file);
                                self.session_ready = true;
                                if let Some(error) = prepared.appearance_error {
                                    log::warn!("Cloud appearance unavailable: {error}");
                                }
                                if launch_pending {
                                    self.catalog.status.clear();
                                    if let Err(e) = self.action(events) {
                                        self.fail(e);
                                    }
                                }
                            }
                            Err(error) => {
                                let _ = std::fs::remove_file(prepared.file);
                                self.fail(error);
                            }
                        }
                    }
                }
                Err(e) => {
                    if launch_pending {
                        self.fail(e);
                    } else {
                        log::warn!("Background session pre-warm notice: {e}");
                    }
                }
            }
        }

        if self.auto_launch_after_install
            && self.worker.is_none()
            && self.session_worker.is_none()
            && !self.exit_confirmation
            && self.chooser.is_none()
            && !self.login.pending()
            && !self.launch_pending_tick
        {
            self.auto_launch_after_install = false;
            if let Err(error) = self.action(events) { self.fail(error); }
        }

        if self.launch_pending_tick {
            self.launch_pending_tick = false;
            if let Err(error) = self.action(events) {
                self.fail(error);
            }
        }
    }
    fn controller_frame(&mut self, events: &ActiveEventLoop) -> Result<()> {
        use horizon_client::gamepad::Button;
        use winit::keyboard::{Key, NamedKey};
        let mut state = horizon_client::android_runtime::gamepad_state();
        for (b, held) in [
            (Button::DPadLeft, state.left[0] < -0.55),
            (Button::DPadRight, state.left[0] > 0.55),
            (Button::DPadUp, state.left[1] > 0.55),
            (Button::DPadDown, state.left[1] < -0.55),
        ] {
            state.set(b, held || state.held(b));
        }
        let now = Instant::now();
        let mut pressed: Vec<_> = self
            .controller_edges
            .update(&state, 0.5)
            .into_iter()
            .filter_map(|(b, down)| down.then_some(b))
            .collect();
        if let Some((button, last, repeating)) = self.controller_repeat {
            if !state.held(button) {
                self.controller_repeat = None;
            } else if now.duration_since(last).as_secs_f32() >= if repeating { 0.09 } else { 0.35 }
            {
                pressed.push(button);
                self.controller_repeat = Some((button, now, true));
            }
        }
        for b in pressed {
            let direction = match b {
                Button::DPadUp => Some(NamedKey::ArrowUp),
                Button::DPadDown => Some(NamedKey::ArrowDown),
                Button::DPadLeft => Some(NamedKey::ArrowLeft),
                Button::DPadRight => Some(NamedKey::ArrowRight),
                _ => None,
            };
            if let Some(key) = direction {
                self.navigate_key(&Key::Named(key));
                if self.controller_repeat.is_none_or(|(old, _, _)| old != b) {
                    self.controller_repeat = Some((b, now, false));
                }
            } else if b == Button::South {
                self.activate(events)?;
            } else if b == Button::East {
                crate::platform::hide();
                self.catalog.editing = None;
                if self.chooser.take().is_none() {
                    if self.login.visible {
                        self.login.visible = false;
                    } else {
                        self.catalog.page = Page::Play;
                    }
                }
                self.focus = None;
            }
        }
        Ok(())
    }
}
