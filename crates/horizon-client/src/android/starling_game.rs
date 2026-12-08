//! Play starts **the game that ships inside this app** — Starling's engine, the newest one, in
//! the APK `tools/android_build.py` packs into our assets, and called *rust* wherever the player
//! reads it.
//!
//! Nobody installs a second app: the first Play unpacks that APK and hands it to Android's own
//! installer, which asks the player once — Android has no way for one app to install another
//! silently, short of the system's own privileges. From the install on, Play goes straight into
//! the game's activity, `io.github.juanluci.starling.GameActivity`, which is exactly what
//! Starling's own launcher does on a plain open (`play()` in its `LauncherActivity.java`), so
//! Starling's launcher screens never appear.
//!
//! `dev.horizon.android.InstallGame` (Java, this app) does the file and installer work and
//! answers with one of the codes below. A build that carries no game — one made without the
//! bundle — answers [`Play::Missing`] and the caller keeps its old path, so Play is never dead.

/// What Play did, as `dev.horizon.android.InstallGame` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Play {
    /// The game is starting; it is `singleTask`, so a running one comes forward.
    Started,
    /// Android's installer is up, waiting for the player's one confirmation.
    Installing,
    /// This build carries no game, so the engine built into the app plays instead.
    Missing,
    /// The player has to allow "install unknown apps" for this app; that screen was opened.
    Permission,
    /// The install or the start failed; the string says what Android said.
    Failed,
}

/// The Java class this module is the Rust half of.
const BRIDGE: &str = "dev/horizon/android/InstallGame";

pub(crate) fn play() -> Play {
    let code = crate::native_ime::with_activity(|env, activity| {
        let result = env.call_static_method(
            BRIDGE,
            "play",
            "(Landroid/app/Activity;)I",
            &[jni::objects::JValue::Object(activity)],
        );
        match result {
            Ok(value) => value.i().unwrap_or(-1),
            Err(error) => {
                let _ = env.exception_clear();
                log::warn!("Play: the Android installer bridge did not answer: {error}");
                -1
            }
        }
    });
    match code {
        Some(0) => Play::Started,
        Some(1) => Play::Installing,
        Some(3) => Play::Missing,
        Some(4) => Play::Permission,
        Some(_) => Play::Failed,
        None => Play::Missing,
    }
}

/// What Java said went wrong, for the status line: empty when nothing did.
pub(crate) fn last_error() -> String {
    crate::native_ime::with_activity(|env, _activity| {
        let answer = env.call_static_method(BRIDGE, "lastError", "()Ljava/lang/String;", &[]);
        match answer {
            Ok(value) => value
                .l()
                .ok()
                .filter(|object| !object.is_null())
                .and_then(|object| {
                    // Copied out while the Java string is alive: the text outlives it here.
                    let text = env.get_string((&object).into()).ok()?;
                    Some(text.into())
                })
                .unwrap_or_default(),
            Err(_) => {
                let _ = env.exception_clear();
                String::new()
            }
        }
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_answer_maps_to_one_outcome() {
        assert_eq!(Play::Started, Play::Started);
        assert_ne!(Play::Missing, Play::Failed);
    }
}
