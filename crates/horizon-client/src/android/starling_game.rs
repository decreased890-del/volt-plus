//! Play starts **Starling's** game: the newest engine, in Starling's own APK, and never
//! Starling's launcher.
//!
//! Starling Preview installs beside the release (`io.github.juanluci.starling.preview` against
//! `io.github.juanluci.starling`), and its launcher activity does exactly one thing when it is
//! opened plainly: it starts `GameActivity` with no extras at all — `play()` in
//! `packaging/android/java/io/github/juanluci/starling/LauncherActivity.java` is
//! `new Intent(this, GameActivity.class)`, `FLAG_ACTIVITY_NEW_TASK`, `startActivity`. The game
//! therefore needs nothing handed to it, and starting that activity by name from here is the
//! same start without the launcher's see-through task in between.
//!
//! Nothing else about this app changes: the dashboard, the settings pages and the in-game
//! overlay are this app's own, and the engine built into it still plays for a phone that has no
//! Starling at all — [`start`] answers `Ok(false)` there and the caller keeps its old path.

/// The Starling installs to look for, newest first: the Preview the player installs beside the
/// release, the release itself, and a dev build.
const APPS: [&str; 3] = [
    "io.github.juanluci.starling.preview",
    "io.github.juanluci.starling",
    "io.github.juanluci.starling.dev",
];

/// Where the game lives in every one of them: the class is the same whatever the app id is.
const GAME_ACTIVITY: &str = "io.github.juanluci.starling.GameActivity";

/// Starts Starling's game, straight into it.
///
/// * `Ok(true)` — the game is starting (or was already in front; it is `singleTask`, so it comes
///   up either way).
/// * `Ok(false)` — this phone has no Starling: the caller plays this app's own engine instead, so
///   Play is never a dead button.
/// * `Err` — Starling is installed but Android would not start its game; the caller shows why and
///   leaves the old engine alone.
pub(crate) fn start() -> Result<bool, String> {
    let package = APPS
        .iter()
        .copied()
        .find(|package| crate::native_ime::package_installed(package));
    let Some(package) = package else {
        return Ok(false);
    };
    match crate::native_ime::start_activity(package, GAME_ACTIVITY) {
        Ok(()) => {
            log::info!("Play: started Starling's game at {package}/{GAME_ACTIVITY}");
            Ok(true)
        }
        Err(error) => {
            log::warn!("Play: Starling's game did not start: {error}");
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_comes_before_the_release() {
        assert_eq!(APPS[0], "io.github.juanluci.starling.preview");
        assert_eq!(APPS[1], "io.github.juanluci.starling");
    }

    #[test]
    fn the_launcher_is_never_what_play_opens() {
        assert!(!GAME_ACTIVITY.ends_with("LauncherActivity"));
        assert!(!GAME_ACTIVITY.ends_with("StarlingActivity"));
        assert_eq!(GAME_ACTIVITY, "io.github.juanluci.starling.GameActivity");
    }
}
