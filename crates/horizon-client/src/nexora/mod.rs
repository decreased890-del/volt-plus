//! Nexora: the client that plays over Horizon when the launcher turns it on
//! ("Launch with Nexora", which starts the game with `--nexora`). Everything
//! it changes is behind [`enabled`]: off, nothing here runs and the game is
//! Horizon as it was, the same loading screen and the same title screen.
//!
//! On, the game starts on Nexora's loading screen ([`loading`]): its picture
//! and a bar that fills to 100 %. Then the logo reveal plays ([`frames`]), a
//! clip that ends on the title screen's backdrop, and the title screen of
//! Nexora's own takes over from [`title`]: the logo at the top (in the clip),
//! the buttons at the lower left, the player's character at the right turning
//! under the finger, and Customize below it ([`customize`]) for the skin, the
//! cape and the account without leaving the game. The backdrop is a clip that
//! loops, where Horizon turns its panorama.
//!
//! The launcher that started the game may describe the player's wardrobe and
//! account to the title through [`platform`]; the Android launcher does, with
//! the wardrobe it draws itself. The assets are `assets/nexora/` beside the
//! sources, baked from the clips by `tools/nexora_assets.py`; [`assets_dir`]
//! says where they are found at run time.
pub mod assets;
pub mod customize;
pub mod frames;
pub mod loading;
pub mod platform;
pub mod title;
pub mod wardrobe;

use std::path::{Path, PathBuf};
use std::sync::{OnceLock, atomic::{AtomicBool, Ordering}};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// `--nexora`: the launcher's "Launch with Nexora" switch was on.
pub fn set_enabled(on: bool) {
    if ENABLED.swap(on, Ordering::Relaxed) != on {
        log::info!("Nexora: {}", if on { "on" } else { "off" });
    }
}

/// Whether this run is Nexora's (`--nexora`).
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Where the launcher unpacked the assets (the Android launcher, from the
/// APK's `nexora.zip`, calls this before the handoff); `None` clears.
pub fn set_assets_dir(dir: Option<PathBuf>) {
    if let Ok(mut guard) = NAMED_DIR.get_or_init(|| std::sync::Mutex::new(None)).lock() {
        *guard = dir;
    }
}

static NAMED_DIR: OnceLock<std::sync::Mutex<Option<PathBuf>>> = OnceLock::new();

/// Where Nexora's assets are, the folder with `manifest.json`: the one the
/// launcher named ([`set_assets_dir`]), then `HORIZON_NEXORA_DIR`, then
/// `nexora/` in the game's working directory, then `nexora/` beside the
/// program, then the sources' `assets/nexora` (a development run). `None` when
/// none exists: the title is Horizon's then.
pub fn assets_dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let mut candidates = Vec::new();
        if let Some(dir) = NAMED_DIR
            .get_or_init(|| std::sync::Mutex::new(None))
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
        {
            candidates.push(dir);
        }
        if let Some(dir) = std::env::var_os("HORIZON_NEXORA_DIR") {
            candidates.push(PathBuf::from(dir));
        }
        candidates.push(PathBuf::from("nexora"));
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            candidates.push(dir.join("nexora"));
        }
        candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/nexora"));
        candidates
            .into_iter()
            .find(|dir| dir.join("manifest.json").is_file())
    })
    .as_deref()
}

/// Nexora's resource pack: the crystal-red buttons the title and the game's menus wear.
///
/// It used to be drawn by code (`ui::nexora_button`, `ui::nexora_edge_line`); it is a pack now,
/// `assets/nexora/pack/` — `gui/sprites/widget/button{,_highlighted,_disabled}.png` and their
/// `nine_slice` metadata — installed into the game folder's `resourcepacks/` and put on the pack
/// stack (as `file/<name>`) by a run whose Nexora switch is on, and only by one.
pub const PACK_ID: &str = "file/rust-nexora";

/// The name of the pack's folder in `resourcepacks/` ([`PACK_ID`]'s file name).
const PACK_DIR: &str = "rust-nexora";

/// Applies [`PACK_ID`] to `settings` for this run: Nexora's run installs the pack into
/// `game_home/resourcepacks/` and puts it on the stack; any other run takes it off the stack and
/// removes the copy, so nothing of Nexora's survives a launch that did not ask for it — even if
/// the last Nexora run saved it in `options.txt`.
pub fn apply_resource_pack(settings: &mut crate::settings::Settings, game_home: &Path) {
    let dir = game_home.join("resourcepacks").join(PACK_DIR);
    if !enabled() {
        settings.resource_packs.retain(|id| id != PACK_ID);
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let Some(source) = assets_dir().map(|root| root.join("pack")) else {
        log::warn!("Nexora: no assets, so no resource pack to apply");
        settings.resource_packs.retain(|id| id != PACK_ID);
        return;
    };
    if !source.join("pack.mcmeta").is_file() {
        log::warn!("Nexora: {} holds no pack", source.display());
        settings.resource_packs.retain(|id| id != PACK_ID);
        return;
    }
    // A fresh copy each run: the pack ships in the APK and the game folder may hold an older one.
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = copy_tree(&source, &dir) {
        log::warn!("Nexora: the resource pack was not installed: {e}");
        settings.resource_packs.retain(|id| id != PACK_ID);
        return;
    }
    if !settings.resource_packs.iter().any(|id| id == PACK_ID) {
        settings.resource_packs.push(PACK_ID.to_owned());
    }
    log::info!("Nexora: resource pack {PACK_ID} applied from {}", dir.display());
}

/// Copies the files of `from` into `to`, making the folders they need.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type()?.is_dir() {
            copy_tree(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod pack_tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("volt-nexora-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Nexora off: the pack is off the stack and its copy is gone, and a player's own packs stay.
    #[test]
    fn a_plain_run_takes_the_pack_off_the_stack() {
        let home = scratch("off");
        let dir = home.join("resourcepacks").join(PACK_DIR);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pack.mcmeta"), b"{}").unwrap();
        let mut settings = crate::settings::Settings::default();
        settings.resource_packs = vec!["vanilla".into(), "file/pixels.zip".into(), PACK_ID.into()];

        apply_resource_pack(&mut settings, &home);

        assert_eq!(settings.resource_packs, ["vanilla", "file/pixels.zip"]);
        assert!(!dir.exists());
    }

    /// The pack copies out with the folders and files it is made of.
    #[test]
    fn the_pack_copies_out_whole() {
        let home = scratch("copy");
        let source = home.join("pack");
        let sprites = source.join("assets/minecraft/textures/gui/sprites/widget");
        std::fs::create_dir_all(&sprites).unwrap();
        std::fs::write(source.join("pack.mcmeta"), b"{\"pack\":{}}").unwrap();
        for name in ["button", "button_highlighted", "button_disabled"] {
            std::fs::write(sprites.join(format!("{name}.png")), b"png").unwrap();
        }
        let to = home.join("resourcepacks").join(PACK_DIR);

        copy_tree(&source, &to).unwrap();

        assert_eq!(
            std::fs::read(to.join("pack.mcmeta")).unwrap(),
            b"{\"pack\":{}}".to_vec()
        );
        assert_eq!(
            std::fs::read(
                to.join("assets/minecraft/textures/gui/sprites/widget/button_highlighted.png")
            )
            .unwrap(),
            b"png".to_vec()
        );
    }
}

/// The manifest's clip descriptions, as [`frames::Clip`]s.
///
/// `None` unless this run is Nexora's ([`enabled`]): nothing of Nexora's may reach a run whose
/// launcher switch is off, whether the assets are unpacked in app storage or not. Every screen
/// that asks here — the loading picture, the reveal and the looping backdrop of the title, the
/// tints and the crystal buttons over a title's menus — falls back to Horizon's own.
pub fn clips() -> Option<&'static Manifest> {
    if !enabled() {
        return None;
    }
    static MANIFEST: OnceLock<Option<Manifest>> = OnceLock::new();
    MANIFEST
        .get_or_init(|| {
            let dir = assets_dir()?;
            let text = std::fs::read_to_string(dir.join("manifest.json")).ok()?;
            let manifest: Manifest = serde_json::from_str(&text).ok()?;
            if manifest.version != MANIFEST_VERSION {
                log::warn!(
                    "Nexora: assets are manifest version {} ({} expected)",
                    manifest.version,
                    MANIFEST_VERSION
                );
                return None;
            }
            Some(manifest)
        })
        .as_ref()
}

/// The manifest version this game reads (`tools/nexora_assets.py` writes it).
pub const MANIFEST_VERSION: u32 = 1;

#[derive(serde::Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub loading: LoadingSpec,
    pub intro: ClipSpec,
    pub background: ClipSpec,
}

/// The loading screen's picture and where its bar and percentage sit on it,
/// as fractions of the picture (`u0, v0, u1, v1`).
#[derive(serde::Deserialize)]
pub struct LoadingSpec {
    pub image: String,
    pub bar: [f32; 4],
    pub label: [f32; 4],
}

/// A clip: `frames` JPEG frames `NNNNN.jpg` in `dir`, `fps` a second, each
/// `width x height`; `audio` the clip's sound as mono `f32` samples at
/// `audio_rate` hertz; `loop` starts over at the end.
#[derive(serde::Deserialize, Clone)]
pub struct ClipSpec {
    pub dir: String,
    pub fps: f32,
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub audio: Option<String>,
    #[serde(default)]
    pub audio_rate: u32,
    #[serde(default, rename = "loop")]
    pub loop_: bool,
}

impl Manifest {
    /// The loading picture's path.
    pub fn loading_image(&self) -> PathBuf {
        assets_dir().expect("the manifest was read").join(&self.loading.image)
    }

    /// The intro clip, which plays once from the loading screen to the title.
    pub fn intro(&self) -> frames::Clip {
        self.clip(&self.intro)
    }

    /// The title backdrop, which loops.
    pub fn background(&self) -> frames::Clip {
        let mut clip = self.clip(&self.background);
        clip.loop_ = true;
        clip
    }

    fn clip(&self, spec: &ClipSpec) -> frames::Clip {
        let root = assets_dir().expect("the manifest was read");
        frames::Clip {
            dir: root.join(&spec.dir),
            fps: spec.fps,
            width: spec.width,
            height: spec.height,
            frames: spec.frames,
            loop_: spec.loop_,
            audio: spec
                .audio
                .as_ref()
                .filter(|_| spec.audio_rate > 0)
                .map(|name| root.join(name)),
            audio_rate: spec.audio_rate,
        }
    }
}
