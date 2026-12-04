//! What the launcher that started the game tells Nexora about the player:
//! the character its wardrobe renders, the skins and capes to choose from,
//! and the account. The Android launcher installs one as it hands the window
//! to the game (`android/launcher.rs`), over the wardrobe and the sign-in it
//! draws on its own pages. Without one (the desktop launcher), the title shows
//! the head from the skin file and Customize lists nothing.
use std::sync::{Arc, OnceLock};

/// One rendered portrait of the player's character: `width x height` RGBA,
/// and a `revision` that changes whenever the picture does (the camera
/// turned, the skin changed), so the title uploads it only then.
pub struct Avatar {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub revision: u64,
}

pub trait Platform: Send + Sync {
    /// The portrait as the wardrobe last rendered it, `None` until the first one.
    fn avatar(&self) -> Option<Avatar>;
    /// Turn the portrait's camera as the finger moves `(dx, dy)` screen pixels.
    fn avatar_orbit(&self, dx: f32, dy: f32);
    /// The wardrobe's skins (`capes` false) or capes: a name and whether it is
    /// the one applied.
    fn wardrobe_entries(&self, capes: bool) -> Vec<(String, bool)>;
    /// Applies entry `index` of [`Platform::wardrobe_entries`].
    fn wardrobe_select(&self, capes: bool, index: usize);
    /// Opens the launcher's file picker for a skin or a cape PNG; whether it could.
    fn wardrobe_import(&self, capes: bool) -> bool;
    /// Whether the skin uses the slim model.
    fn wardrobe_slim(&self) -> bool;
    /// Switches between the wide and the slim model.
    fn wardrobe_toggle_slim(&self);
    /// Whether the cape is hidden.
    fn wardrobe_cape_hidden(&self) -> bool;
    /// Shows or hides the cape.
    fn wardrobe_toggle_cape_hidden(&self);
    /// The signed-in account's name, `None` offline.
    fn account_name(&self) -> Option<String>;
    /// The sign-in's state in a sentence (waiting for a code, signing in, done).
    fn account_status(&self) -> String;
    /// Starts the Microsoft device-code sign-in.
    fn account_sign_in(&self);
    /// The code the player enters at the verification page, while it is asked.
    fn account_device_code(&self) -> Option<String>;
    /// Copies the code to the clipboard.
    fn account_copy_code(&self);
    /// Opens the verification page.
    fn account_open_link(&self);
    /// Signs out, back to the offline name.
    fn account_sign_out(&self);
    /// The name played with offline.
    fn offline_name(&self) -> String;
    /// Renames the offline player.
    fn set_offline_name(&self, name: &str);
}

static PLATFORM: OnceLock<&'static dyn Platform> = OnceLock::new();

/// Installs the launcher's description of the player; the first one wins.
pub fn install(platform: &'static dyn Platform) -> bool {
    PLATFORM.set(platform).is_ok()
}

/// The platform the game describes the player with: one a launcher installed,
/// else the built-in one over the launcher's wardrobe files ([`files`]).
pub fn platform() -> Option<&'static dyn Platform> {
    if let Some(installed) = PLATFORM.get() {
        return Some(*installed);
    }
    // A fresh installation has no wardrobe directory yet; the built-in
    // platform still provides the default character and accepts imports.
    Some(files::platform() as &'static dyn Platform)
}

/// The launcher's data directory, where `wardrobe/` is (the Android launcher,
/// which runs the game in its process, calls this before the handoff).
pub fn set_launcher_home(dir: &std::path::Path) {
    crate::nexora::wardrobe::set_launcher_home(Some(dir.to_path_buf()));
}

/// The game's folder, where `horizon-appearance.json` is written (the same).
pub fn set_game_home(dir: &std::path::Path) {
    files::set_game_home(dir);
}

pub mod files;
