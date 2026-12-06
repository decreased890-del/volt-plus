//! The built-in platform: the launcher's wardrobe **files** as the game reads
//! them, the same `wardrobe/` folder the launcher's Skins page writes
//! (`wardrobe.json` and the PNGs it imported), so what Customize changes here is
//! what the launcher shows next. The portrait is the launcher's software
//! renderer on a thread of its own, rendered again when the selection or the
//! camera changes.
//!
//! The account is the game's own ([`crate::auth::current`]): the library keys
//! its selections by the account (`offline:<name>` offline, the UUID signed
//! in), as the launcher does. A change is written to `wardrobe.json` and to the
//! game's `horizon-appearance.json`, which is read again, so the local player
//! wears the new skin now.
use super::{Avatar, Platform};
use crate::nexora::wardrobe::{
    self,
    library::{Kind, Library},
    preview, Model,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The portrait's size, the launcher's own (4:5).
const PORTRAIT_SIZE: [u32; 2] = [384, 480];

pub struct FilePlatform {
    root: PathBuf,
    /// The library as last read, and when.
    library: Mutex<(Instant, Library)>,
}

impl FilePlatform {
    pub fn new() -> Self {
        Self {
            root: wardrobe::launcher_home().join("wardrobe"),
            library: Mutex::new((
                Instant::now() - Duration::from_secs(3600),
                Library::default(),
            )),
        }
    }

    /// The library, read again at most every half second (the launcher may
    /// have written it).
    fn library(&self) -> Library {
        let mut guard = self.library.lock().unwrap_or_else(|p| p.into_inner());
        if guard.0.elapsed() > Duration::from_millis(500) {
            if let Ok(loaded) = Library::load(&self.root) {
                guard.1 = loaded;
            }
            guard.0 = Instant::now();
        }
        guard.1.clone()
    }

    fn save(&self, library: &Library) {
        let _ = library.save(&self.root);
        let mut guard = self.library.lock().unwrap_or_else(|p| p.into_inner());
        guard.1 = library.clone();
        guard.0 = Instant::now();
    }

    /// Writes the selection out for the game: `horizon-appearance.json` in the
    /// game's folder, then read again, so the local player wears it now.
    fn apply(&self, library: &Library) {
        let Some(game_home) = game_home() else {
            return;
        };
        let key = account_key();
        let cloud = cloud_appearance(&key);
        if let Err(error) = library.prepare_game(&self.root, &key, &game_home, cloud.as_ref()) {
            log::warn!("Nexora: {error}");
        }
        if let Err(error) = crate::skins::appearance::configure(&game_home) {
            log::warn!("Nexora: {error}");
        }
        crate::skins::appearance::set_wavey_capes(library.wavey_capes);
        portrait_dirty();
    }

    fn selection(&self, library: &Library) -> wardrobe::library::Selection {
        library
            .selections
            .get(&account_key())
            .cloned()
            .unwrap_or_default()
    }
}

impl Default for FilePlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform for FilePlatform {
    fn avatar(&self) -> Option<Avatar> {
        portrait()
    }

    fn avatar_orbit(&self, dx: f32, dy: f32) {
        portrait_orbit(dx, dy);
    }

    fn wardrobe_entries(&self, capes: bool) -> Vec<(String, bool)> {
        let library = self.library();
        let selection = self.selection(&library);
        let kind = if capes { Kind::Cape } else { Kind::Skin };
        let chosen = if capes { &selection.cape } else { &selection.skin };
        library
            .entries
            .iter()
            .filter(|e| e.kind == kind)
            .map(|e| (e.title.clone(), chosen.as_deref() == Some(e.id.as_str())))
            .collect()
    }

    fn wardrobe_select(&self, capes: bool, index: usize) {
        let mut library = self.library();
        let kind = if capes { Kind::Cape } else { Kind::Skin };
        let Some(entry) = library.entries.iter().filter(|e| e.kind == kind).nth(index).cloned()
        else {
            return;
        };
        if let Err(error) = library.select(&self.root, &account_key(), &entry.id, kind) {
            log::warn!("Nexora: {error}");
            return;
        }
        self.save(&library);
        self.apply(&library);
    }

    fn wardrobe_import(&self, _capes: bool) -> bool {
        // The launcher's file picker is the launcher's: a PNG dropped on the
        // window, or put into `wardrobe/inbox/`, is imported by the panel.
        false
    }

    fn wardrobe_slim(&self) -> bool {
        self.selection(&self.library()).model == Model::Slim
    }

    fn wardrobe_toggle_slim(&self) {
        let mut library = self.library();
        let selection = library.selections.entry(account_key()).or_default();
        selection.model = if selection.model == Model::Slim {
            Model::Classic
        } else {
            Model::Slim
        };
        self.save(&library);
        self.apply(&library);
    }

    fn wardrobe_cape_hidden(&self) -> bool {
        self.selection(&self.library()).hide_cape
    }

    fn wardrobe_toggle_cape_hidden(&self) {
        let mut library = self.library();
        let selection = library.selections.entry(account_key()).or_default();
        selection.hide_cape = !selection.hide_cape;
        self.save(&library);
        self.apply(&library);
    }

    fn account_name(&self) -> Option<String> {
        crate::auth::current().map(|session| session.name.clone())
    }

    fn account_status(&self) -> String {
        match crate::auth::current() {
            Some(session) => format!(
                "Signed in with Microsoft as {}.",
                session.name
            ),
            None => "Offline: the launcher's skins and capes are kept for the offline name.".to_owned(),
        }
    }

    fn account_sign_in(&self) {
        // In-game Microsoft authentication is not yet implemented.
    }

    fn account_device_code(&self) -> Option<String> {
        None
    }

    fn account_copy_code(&self) {}

    fn account_open_link(&self) {
        // No in-game sign-in link is available yet.
    }

    fn account_sign_out(&self) {
        // The session is the launcher's to end: the game holds it for this run.
    }

    fn offline_name(&self) -> String {
        offline_name()
    }

    fn set_offline_name(&self, name: &str) {
        // `horizon-player.txt` next to options.txt, as the game keeps it.
        if !crate::offline_name::is_valid(name) {
            return;
        }
        if let Some(dir) = std::env::current_dir().ok() {
            let _ = std::fs::write(dir.join(crate::offline_name::FILE), format!("name:{name}\n"));
        }
    }
}

/// Imports a PNG as a skin or a cape (by its shape) and selects it for the
/// account: what the panel does with a file dropped on the window, or found in
/// `wardrobe/inbox/`. Returns which it was.
pub fn import_file(path: &Path, capes: bool) -> Result<&'static str, String> {
    let platform = platform();
    let mut library = platform.library();
    let bytes = wardrobe::read_file(path)?;
    let kind = if capes {
        wardrobe::read_cape_sheet(&bytes)?;
        Kind::Cape
    } else {
        wardrobe::read_skin(&bytes)?;
        Kind::Skin
    };
    let key = account_key();
    let id = library.import_file(&platform.root, path, kind)?;
    library.select(&platform.root, &key, &id, kind)?;
    platform.save(&library);
    platform.apply(&library);
    Ok(match kind {
        Kind::Skin => "skin",
        Kind::Cape => "cape",
    })
}

/// The PNGs waiting in `wardrobe/inbox/`, newest first, then removed.
pub fn take_inbox() -> Vec<PathBuf> {
    let inbox = wardrobe::launcher_home().join("wardrobe/inbox");
    let Ok(entries) = std::fs::read_dir(&inbox) else {
        return Vec::new();
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "png"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    files.into_iter().take(8).map(|(_, path)| path).collect()
}

/// The library's key for the player: the account's (its UUID, as the launcher
/// writes it) when signed in, else `offline:<name>`.
pub fn account_key() -> String {
    match crate::auth::current() {
        Some(session) => horizon_protocol::crypto::uuid_string(session.uuid),
        None => format!("offline:{}", offline_name().to_ascii_lowercase()),
    }
}

fn offline_name() -> String {
    std::env::current_dir()
        .map(|dir| crate::offline_name::load_or_create(&dir))
        .unwrap_or_else(|_| crate::offline_name::generate(0))
}

/// The one built-in platform.
pub fn platform() -> &'static FilePlatform {
    static DEFAULT: OnceLock<FilePlatform> = OnceLock::new();
    DEFAULT.get_or_init(FilePlatform::new)
}

/// The account's cloud appearance as `Library::prepare_game` takes it, from
/// the launcher's cloud cache when it fetched one.
fn cloud_appearance(_key: &str) -> Option<wardrobe::library::CloudAppearance> {
    let cache = wardrobe::launcher_home().join("wardrobe/cloud");
    let skin = cache.join("skin.png");
    let cape = cache.join("cape.png");
    // The two are separate: an account with only a cape has no skin file and
    // must still wear the cape.
    (skin.is_file() || cape.is_file()).then(|| wardrobe::library::CloudAppearance {
        skin: skin.is_file().then_some(skin),
        cape: cape.is_file().then_some(cape),
        slim: cache.join("slim").is_file(),
    })
}

static GAME_HOME: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

/// The game's folder, where `horizon-appearance.json` goes: the one the
/// launcher named, else the current directory (the game runs in its folder).
fn game_home() -> Option<PathBuf> {
    GAME_HOME
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .or_else(|| std::env::current_dir().ok())
}

/// Names the game's folder (the Android launcher, before the handoff).
pub fn set_game_home(dir: &Path) {
    if let Ok(mut guard) = GAME_HOME.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some(dir.to_path_buf());
    }
}

// --- The portrait: the launcher's renderer on a thread ---

struct Portrait {
    rgba: Arc<Vec<u8>>,
    revision: u64,
    rendered: Instant,
}

static CAMERA: Mutex<Option<preview::Camera>> = Mutex::new(None);
static PORTRAIT: Mutex<Option<Portrait>> = Mutex::new(None);
static REVISION: AtomicU64 = AtomicU64::new(0);
static DIRTY: AtomicBool = AtomicBool::new(true);
static BUSY: AtomicBool = AtomicBool::new(false);
/// An animated cape (a sheet of frames) steps every 120 ms; a wavey one sways.
static CAPE_FRAME: AtomicU64 = AtomicU64::new(0);

fn camera() -> preview::Camera {
    CAMERA
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .unwrap_or_default()
}

/// The selection changed: the portrait is rendered again.
pub fn portrait_dirty() {
    DIRTY.store(true, Ordering::Relaxed);
}

fn portrait() -> Option<Avatar> {
    let animate = PORTRAIT
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .is_some_and(|p| p.rendered.elapsed() > Duration::from_millis(250));
    if (DIRTY.load(Ordering::Relaxed) || animate) && !BUSY.swap(true, Ordering::Relaxed) {
        DIRTY.store(false, Ordering::Relaxed);
        CAPE_FRAME.fetch_add(1, Ordering::Relaxed);
        render_async();
    }
    PORTRAIT
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .map(|p| Avatar {
            width: PORTRAIT_SIZE[0],
            height: PORTRAIT_SIZE[1],
            rgba: p.rgba.clone(),
            revision: p.revision,
        })
}

fn portrait_orbit(dx: f32, dy: f32) {
    let mut guard = CAMERA.lock().unwrap_or_else(|p| p.into_inner());
    let camera = guard.get_or_insert_with(preview::Camera::default);
    // GUI pixels to the launcher's dp: a drag turns as it does on its Skins page.
    camera.drag(dx * 0.6, dy * 0.6);
    portrait_dirty();
}

/// Renders the portrait off the game's thread: the selected skin and cape, or
/// the default skin.
fn render_async() {
    let platform = platform();
    let library = platform.library();
    let selection = platform.selection(&library);
    let root = platform.root.clone();
    std::thread::Builder::new()
        .name("Nexora portrait".into())
        .spawn(move || {
            let appearance = crate::skins::appearance::current();
            let skin = appearance.as_ref().and_then(|a| a.skin_png.as_ref())
                .and_then(|bytes| wardrobe::read_skin(bytes).ok())
                .or_else(|| selection
                .skin
                .as_ref()
                .and_then(|id| Library::image(&root, id).ok())
                .and_then(|path| std::fs::read(path).ok())
                .and_then(|bytes| wardrobe::read_skin(&bytes).ok()))
                .unwrap_or_else(wardrobe::default_skin);
            let cape = if appearance.as_ref().is_some_and(|a| a.hide_cape) || selection.hide_cape {
                None
            } else {
                appearance.as_ref().and_then(|a| a.cape_png.as_ref())
                    .and_then(|bytes| wardrobe::read_cape_sheet(bytes).ok())
                    .map(|(sheet, _)| wardrobe::cape_frame_raw(&sheet, CAPE_FRAME.load(Ordering::Relaxed) as usize))
                    .or_else(|| selection
                    .cape
                    .as_ref()
                    .and_then(|id| Library::image(&root, id).ok())
                    .and_then(|path| std::fs::read(path).ok())
                    .and_then(|bytes| wardrobe::read_cape_sheet(&bytes).ok())
                    .map(|(sheet, _)| {
                        wardrobe::cape_frame_raw(&sheet, CAPE_FRAME.load(Ordering::Relaxed) as usize)
                    }))
            };
            let model = appearance.as_ref().and_then(|a| a.skin.as_ref()).map(|(_, slim)| if *slim { Model::Slim } else { Model::Classic }).unwrap_or(selection.model);
            let frame = preview::render_prepared(
                &skin,
                cape.as_ref(),
                model,
                camera(),
                PORTRAIT_SIZE,
                library.wavey_capes,
                CAPE_FRAME.load(Ordering::Relaxed) as f32 * 0.12,
            );
            let revision = REVISION.fetch_add(1, Ordering::Relaxed) + 1;
            if let Ok(mut guard) = PORTRAIT.lock() {
                *guard = Some(Portrait {
                    rgba: Arc::new(frame.into_raw()),
                    revision,
                    rendered: Instant::now(),
                });
            }
            BUSY.store(false, Ordering::Relaxed);
        })
        .map(|_| ())
        .unwrap_or_else(|error| {
            log::warn!("Nexora: cannot start the portrait renderer: {error}");
            BUSY.store(false, Ordering::Relaxed);
        });
}
