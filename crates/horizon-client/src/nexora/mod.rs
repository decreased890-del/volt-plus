//! Nexora: the crystal-red look of the game's buttons, as a resource pack.
//!
//! It used to be a client: a `--nexora` run drew its own loading screen, logo reveal, title
//! screen and Customize panel over Horizon. None of that is here any more. What is left is the
//! pack — `assets/nexora/pack/`: `gui/sprites/widget/button{,_highlighted,_disabled}.png` with
//! their `nine_slice` metadata and a `pack.png` icon — installed into the game folder's
//! `resourcepacks/` on every launch, so **Options → Resource Packs always lists it**. It is off
//! until the player turns it on there: the game looks like vanilla out of the box. Earlier builds
//! put it on the stack at the first launch, so a game folder one of them marked has it taken off
//! once ([`PACK_SEEN`]); after that the selection in `options.txt` is never overridden.
pub mod assets;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Where the launcher unpacked the pack (the Android launcher, from the APK's `nexora.zip`, calls
/// this before the handoff); `None` clears.
pub fn set_assets_dir(dir: Option<PathBuf>) {
    if let Ok(mut guard) = NAMED_DIR.get_or_init(|| std::sync::Mutex::new(None)).lock() {
        *guard = dir;
    }
}

static NAMED_DIR: OnceLock<std::sync::Mutex<Option<PathBuf>>> = OnceLock::new();

/// Where Nexora's assets are, the folder with `pack/pack.mcmeta`: the one the launcher named
/// ([`set_assets_dir`]), then `HORIZON_NEXORA_DIR`, then `nexora/` in the game's working
/// directory, then `nexora/` beside the program, then the sources' `assets/nexora` (a development
/// run). `None` when none exists: no pack is installed then.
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
        candidates.into_iter().find(|dir| dir.join("pack/pack.mcmeta").is_file())
    })
    .as_deref()
}

/// Nexora's pack, by the id the game knows it under.
pub const PACK_ID: &str = "file/Nexora";

/// The pack's name in `resourcepacks/`: the screen shows this, and [`PACK_ID`] names it.
const PACK_DIR: &str = "Nexora";

/// Where 133's build put the pack, before it was named after Nexora itself.
const OLD_DIR: &str = "rust-nexora";

/// The note an earlier build left in the game folder when it switched the pack on by itself
/// (`on`), and what this one leaves once it has undone that.
const PACK_SEEN: &str = ".nexora-pack-seen";

/// Installs [`PACK_ID`] into `game_home/resourcepacks/`, and takes it off the stack once where an
/// earlier build had switched it on by itself.
pub fn apply_resource_pack(settings: &mut crate::settings::Settings, game_home: &Path) {
    let packs = game_home.join("resourcepacks");
    // 133's older copy, under its former name: the player's list would show both.
    let _ = std::fs::remove_dir_all(packs.join(OLD_DIR));
    if !install(&packs.join(PACK_DIR)) {
        return;
    }
    let note = game_home.join(PACK_SEEN);
    if !std::fs::read_to_string(&note).is_ok_and(|note| note.trim() == "on") {
        return;
    }
    if settings.resource_packs.iter().any(|id| id == PACK_ID) {
        settings.resource_packs.retain(|id| id != PACK_ID);
        // Kept now: a session that changes no option would not write the file.
        settings.save(&game_home.join("options.txt"));
        log::info!("Nexora: resource pack {PACK_ID} is off (an earlier build had put it on)");
    }
    let _ = std::fs::write(note, b"off\n");
}

/// Copies the pack out of the assets into `dir`, replacing an older copy, and answers whether the
/// folder holds a pack afterwards. A build whose assets hold no pack keeps whatever the player
/// has there, rather than emptying the folder.
fn install(dir: &Path) -> bool {
    let Some(source) = assets_dir().map(|root| root.join("pack")) else {
        log::warn!("Nexora: no assets, so no resource pack to install");
        return false;
    };
    if !source.join("pack.mcmeta").is_file() {
        log::warn!("Nexora: {} holds no pack", source.display());
        return false;
    }
    let staging = dir.with_extension("installing");
    let _ = std::fs::remove_dir_all(&staging);
    if let Err(e) = copy_tree(&source, &staging) {
        log::warn!("Nexora: the resource pack was not installed: {e}");
        let _ = std::fs::remove_dir_all(&staging);
        return false;
    }
    let _ = std::fs::remove_dir_all(dir);
    if let Err(e) = std::fs::rename(&staging, dir) {
        log::warn!("Nexora: the resource pack was not put in place: {e}");
        return false;
    }
    true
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

    /// The pack is listed but not on; one an earlier build switched on comes off once, and the
    /// player's own choice after that stays.
    #[test]
    fn the_pack_is_off_until_the_player_turns_it_on() {
        let home = scratch("once");
        let mut settings = crate::settings::Settings::default();
        settings.resource_packs = vec!["vanilla".into(), "file/pixels.zip".into()];

        apply_resource_pack(&mut settings, &home);

        assert_eq!(settings.resource_packs, ["vanilla", "file/pixels.zip"]);
        let pack = home.join("resourcepacks").join(PACK_DIR);
        assert!(pack.join("pack.mcmeta").is_file());
        assert!(pack.join("assets/minecraft/textures/gui/sprites/widget/button.png").is_file());

        // An earlier build's note, with the pack on.
        std::fs::write(home.join(PACK_SEEN), b"on\n").unwrap();
        settings.resource_packs.push(PACK_ID.to_owned());
        apply_resource_pack(&mut settings, &home);
        assert_eq!(settings.resource_packs, ["vanilla", "file/pixels.zip"]);

        // Turned on in the screen since: it stays.
        settings.resource_packs.push(PACK_ID.to_owned());
        apply_resource_pack(&mut settings, &home);
        assert_eq!(settings.resource_packs, ["vanilla", "file/pixels.zip", PACK_ID]);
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
