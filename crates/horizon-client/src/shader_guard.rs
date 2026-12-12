//! Crash-loop protection for shader packs on Android.
//!
//! A device shader pack can abort the process while its pipelines are built or
//! on its first draws, before any recovery code runs. The launcher and the game
//! write a marker naming the selected pack; it is removed only after a stable
//! window of successfully presented frames (or a clean return to the launcher).
//! A marker still present at the next launcher start means the pack may have
//! taken the game down, so it is turned off instead of being launched again.

use std::path::{Path, PathBuf};

/// Written in the game home directory, next to `options.txt`.
pub const PENDING_FILE: &str = "shader-pack.pending";
/// The packs that closed the game once, one name a line. Turning a pack off at the
/// next launcher start only helps until the player picks it again from the pack
/// screen; this keeps the answer so that picking it again is an explicit choice and
/// every launch in between stays safe.
pub const BLOCKED_FILE: &str = "shader-pack.blocked";
/// The steps of the current launch, one a line, beside the marker. The marker is removed
/// while a run is still going (a pack that drew its first frames, a clean return), but
/// this is not: its last line is `clean` only when the run returned to the launcher
/// normally. What the next start finds instead is where the process died — whether or
/// not a marker, or a pack, was involved.
pub const LAUNCH_LOG: &str = "shader-pack.launch-log";
/// Names kept: a pack file name is short, and the list only grows by crashes.
const BLOCKED_MAX: usize = 32;

pub fn pending_path(game_home: &Path) -> PathBuf {
    game_home.join(PENDING_FILE)
}

pub fn blocked_path(game_home: &Path) -> PathBuf {
    game_home.join(BLOCKED_FILE)
}

pub fn launch_log_path(game_home: &Path) -> PathBuf {
    game_home.join(LAUNCH_LOG)
}

/// Starts the log of a launch with `pack` (empty: none picked).
pub fn begin_launch(game_home: &Path, pack: &str) {
    let _ = std::fs::create_dir_all(game_home);
    let _ = std::fs::write(
        launch_log_path(game_home),
        format!("pack: {}\n", pack.trim()),
    );
}

/// Adds a step to the log of the current launch. A process that dies a moment later
/// leaves this as the last line, which no log written after the fact can say.
pub fn launch_step(game_home: &Path, step: &str) {
    use std::io::Write;
    let step = step.trim();
    if step.is_empty() {
        return;
    }
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(launch_log_path(game_home))
    else {
        return;
    };
    let _ = writeln!(file, "{step}");
}

/// The run returned to the launcher normally: nothing in its log is worth reporting.
pub fn launch_clean(game_home: &Path) {
    launch_step(game_home, "clean");
}

/// The pack the last launch ran and the step it was last in, unless that run ended
/// cleanly (`None`). A launch that died before its first step reads as `start`.
pub fn last_launch(game_home: &Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(launch_log_path(game_home)).ok()?;
    let mut pack = String::new();
    let mut step = String::new();
    for line in text.lines() {
        let line = line.trim();
        match line.strip_prefix("pack: ") {
            Some(name) => pack = name.trim().to_owned(),
            None if !line.is_empty() => step = line.to_owned(),
            None => {}
        }
    }
    if step == "clean" {
        return None;
    }
    Some((
        pack,
        if step.is_empty() {
            "start".to_owned()
        } else {
            step
        },
    ))
}

/// The pack names known to have closed the game in this game folder.
pub fn blocked(game_home: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(blocked_path(game_home)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    for line in text.lines() {
        let name = line.trim();
        if name.is_empty() || names.iter().any(|n| n == name) {
            continue;
        }
        names.push(name.to_owned());
        if names.len() == BLOCKED_MAX {
            break;
        }
    }
    names
}

/// Whether `pack` closed the game before and has not been picked again since.
pub fn is_blocked(game_home: &Path, pack: &str) -> bool {
    let pack = pack.trim();
    !pack.is_empty() && blocked(game_home).iter().any(|name| name == pack)
}

/// Remembers that `pack` closed the game. A name with a line break in it would split
/// the file, so such a name is not kept (the pending marker still turns it off once).
pub fn block(game_home: &Path, pack: &str) {
    let pack = pack.trim();
    if pack.is_empty() || pack.contains(['\n', '\r']) {
        return;
    }
    let mut names = blocked(game_home);
    if names.iter().any(|name| name == pack) {
        return;
    }
    names.push(pack.to_owned());
    if names.len() > BLOCKED_MAX {
        let excess = names.len() - BLOCKED_MAX;
        names.drain(..excess);
    }
    let _ = std::fs::create_dir_all(game_home);
    let _ = std::fs::write(blocked_path(game_home), names.join("\n"));
}

/// The player picked `pack` again: it may be tried once more.
pub fn unblock(game_home: &Path, pack: &str) {
    let pack = pack.trim();
    if pack.is_empty() {
        return;
    }
    let names = blocked(game_home);
    if !names.iter().any(|name| name == pack) {
        return;
    }
    let kept: Vec<String> = names.into_iter().filter(|name| name != pack).collect();
    let path = blocked_path(game_home);
    if kept.is_empty() {
        let _ = std::fs::remove_file(path);
    } else {
        let _ = std::fs::write(path, kept.join("\n"));
    }
}

/// Notes that `pack` is being launched. The name is stored so the recovery
/// message can say which pack was involved. A launch's log starts here.
pub fn mark_pending(game_home: &Path, pack: &str) {
    begin_launch(game_home, pack);
    mark_pending_again(game_home, pack);
}

/// Notes that `pack` is being launched, keeping the steps the launch's log already
/// holds (the game names the pick again once its first frame asks for the pack).
pub fn mark_pending_again(game_home: &Path, pack: &str) {
    let pack = pack.trim();
    if pack.is_empty() {
        clear_pending(game_home);
        return;
    }
    let _ = std::fs::write(pending_path(game_home), pack.as_bytes());
}

/// Records how far the launch of the pending pack has got (`compile`, `pipelines`,
/// `install`, ...). A process that dies later leaves that stage behind, so the next
/// launcher run can tell the player *where* the pack took the game down. The step goes
/// into the launch's log as well, which stays when no marker is there to hold it.
pub fn stage(game_home: &Path, stage: &str) {
    let stage = stage.trim();
    if stage.is_empty() {
        return;
    }
    launch_step(game_home, stage);
    let Some((pack, _)) = pending(game_home) else {
        return;
    };
    let _ = std::fs::write(pending_path(game_home), format!("{pack}\u{1f}{stage}"));
}

/// The game folder the frame breadcrumb is written into.
static TRACE_HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Names the folder the launch marker lives in, so the render crate's breadcrumb can reach it.
pub fn configure_trace(game_home: &Path) {
    let _ = TRACE_HOME.set(game_home.to_path_buf());
}

/// The sink the render crate calls before each part of a pack's first frames: the pass lands in
/// the launch marker, which survives a GPU that never finishes the frame and is read by the next
/// launcher start. A hang leaves *where* it hung, which no log after the fact ever can.
pub fn trace_stage(mark: &str) {
    if let Some(home) = TRACE_HOME.get() {
        stage(home, mark);
    }
}

/// The pack finished loading (or fell back): a later crash is not its fault.
pub fn clear_pending(game_home: &Path) {
    let path = pending_path(game_home);
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
}

/// Pending pack name and the last stage it reported (`start` when none was written).
pub fn pending(game_home: &Path) -> Option<(String, String)> {
    let raw = std::fs::read_to_string(pending_path(game_home)).ok()?;
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let (pack, stage) = raw.split_once('\u{1f}').unwrap_or((raw, "start"));
    let pack = pack.trim();
    (!pack.is_empty()).then(|| (pack.to_owned(), stage.trim().to_owned()))
}

/// Reads and removes the marker of a launch that never finished loading.
pub fn take_pending(game_home: &Path) -> Option<(String, String)> {
    let pending = pending(game_home)?;
    clear_pending(game_home);
    Some(pending)
}

/// What Android says killed the previous run, one line: `native_crash: SIGSEGV (signal 11)`.
/// Read from the exit history the launcher collects at every start, so a pack that closes the
/// game can be reported as *what* closed it and not only as *when* — a native crash in the
/// driver and an ANR the system got tired of are different bugs.
pub fn last_exit(home: &Path) -> Option<String> {
    let text = std::fs::read_to_string(home.join("performance/android-exits.json")).ok()?;
    let report: serde_json::Value = serde_json::from_str(&text).ok()?;
    let exit = report.get("exits")?.as_array()?.first()?;
    let reason = exit
        .get("reason_name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("unknown");
    let description = exit
        .get("description")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let description = description.lines().next().unwrap_or_default().trim();
    let description: String = description.chars().take(160).collect();
    // How much memory the process held when it died: a pack that asks for more video memory
    // than the phone has is killed by the system, and the number says so.
    let mib = |key: &str| {
        exit.get(key)
            .and_then(serde_json::Value::as_u64)
            .map(|kib| kib / 1024)
    };
    let memory = match (mib("pss_kib"), mib("rss_kib")) {
        (Some(pss), Some(rss)) => format!(" ({pss} MiB pss, {rss} MiB rss)"),
        (Some(pss), None) => format!(" ({pss} MiB pss)"),
        (None, Some(rss)) => format!(" ({rss} MiB rss)"),
        (None, None) => String::new(),
    };
    Some(match (description.is_empty(), memory.is_empty()) {
        (true, true) => reason.to_owned(),
        (false, true) => format!("{reason}: {description}"),
        (true, false) => format!("{reason}{memory}"),
        (false, false) => format!("{reason}: {description}{memory}"),
    })
}

/// The panic that ended a run, as one short line for a message on the screen:
/// `AndroidSurface failed: ERROR_NATIVE_WINDOW_IN_USE_KHR (instance.rs:480)`.
/// None when the run recorded no panic of its own.
pub fn last_panic(home: &Path) -> Option<String> {
    let text = std::fs::read_to_string(home.join("performance/last-rust-panic.txt")).ok()?;
    let mut lines = text
        .lines()
        .skip_while(|line| !line.starts_with("panicked at "));
    let at = lines
        .next()?
        .trim_start_matches("panicked at ")
        .trim()
        .trim_end_matches(':');
    let message: String = lines
        .find(|line| !line.trim().is_empty())?
        .trim()
        .chars()
        .take(160)
        .collect();
    // `third_party/wgpu-hal/src/vulkan/instance.rs:480:69` -> `instance.rs:480`.
    let file = at.rsplit('/').next().unwrap_or(at);
    let mut parts = file.rsplitn(3, ':');
    Some(match (parts.next(), parts.next(), parts.next()) {
        (Some(_column), Some(line), Some(name)) => format!("{message} ({name}:{line})"),
        _ => format!("{message} ({file})"),
    })
}

/// The lines of the previous run's log that say something about a pack: the engine's own
/// errors, wgpu validation, and the pack footprint line. Everything else in a log is the
/// world loading, and a report full of that is a report nobody reads.
pub fn crash_report(home: &Path, pack: &str, stage: &str) -> String {
    let log = std::fs::read_to_string(home.join("performance/previous-run.log")).ok();
    report(home, pack, stage, last_exit(home), log)
}

/// The report for a run that has just stopped in this session, with `log` the end of
/// that run's own log. Android's account of the last death belongs to the process
/// before this one, which is still running, so it is left out.
pub fn stopped_run_report(home: &Path, pack: &str, stage: &str, log: Option<String>) -> String {
    report(home, pack, stage, None, log)
}

fn report(
    home: &Path,
    pack: &str,
    stage: &str,
    exit: Option<String>,
    log: Option<String>,
) -> String {
    let pack = pack.trim();
    let mut out = if pack.is_empty() {
        format!("volt-plus: game run ended without a clean exit\nstage: {stage}\n")
    } else {
        format!("volt-plus: shader pack crash\npack: {pack}\nstage: {stage}\n")
    };
    if let Some(exit) = exit {
        out.push_str(&format!("android: {exit}\n"));
    }
    if let Ok(text) = std::fs::read_to_string(home.join("performance/last-rust-panic.txt")) {
        let first: Vec<&str> = text.lines().take(6).collect();
        out.push_str("rust panic:\n");
        out.push_str(&first.join("\n"));
        out.push('\n');
    }
    // The panic before the last one, when there were two: the last is often
    // only what happened on the way out (the launcher reopening its window),
    // and the first is why the run ended.
    if let Ok(text) = std::fs::read_to_string(home.join("performance/previous-rust-panic.txt")) {
        let first: Vec<&str> = text.lines().take(6).collect();
        out.push_str("rust panic before that one:\n");
        out.push_str(&first.join("\n"));
        out.push('\n');
    }
    if let Some(text) = log {
        let interesting: Vec<&str> = text
            .lines()
            .rev()
            .take(2000)
            .filter(|line| {
                let lower = line.to_ascii_lowercase();
                lower.contains("shader pack")
                    || lower.contains("wgpu")
                    || lower.contains("panic")
                    || lower.contains("error")
                    || lower.contains("validation")
                    || lower.contains("pipeline")
            })
            .take(14)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if !interesting.is_empty() {
            out.push_str("--- pack lines from the log ---\n");
            for line in interesting {
                out.push_str(&line.chars().take(220).collect::<String>());
                out.push('\n');
            }
        }
    }
    out.chars().take(4000).collect()
}

/// Human-readable description of a stage for the launcher's recovery message.
pub fn stage_label(stage: &str) -> &'static str {
    match stage {
        "compile" => "while reading the pack's shaders",
        "pipelines" => "while building the pack's GPU pipelines",
        "install" => "while installing the pack's pipelines",
        "compat" => "while applying shader compatibility",
        "native" => "while loading Horizon's own pack",
        "native:read" => "while reading the pack's shaders",
        mark if mark.starts_with("native:build") => "while building the pack's GPU pipelines",
        mark if mark.starts_with("native:") => "while drawing the pack's world",
        mark if mark.starts_with("pack:") => "while drawing the pack's world",
        "volt" => "while loading Volt Shaders",
        "volt:runtime" => "while building Volt Shaders",
        mark if mark.starts_with("volt:") => "while drawing Volt Shaders",
        "loading:renderer" => "while creating the renderer",
        "loading:resources" => "while loading the game's resources",
        "loading:world" => "while starting the world",
        "first-frame" => "after its first frame reached the screen",
        "guard:passed" => "after the pack had drawn its first frames",
        "surface:lost" => "when the graphics driver reported its window surface lost",
        "surface:recreate" => "while reattaching its window surface",
        "surface:deferred" => {
            "while reattaching its window surface (the driver still had the window)"
        }
        "ended:error" | "ended:badly" => "on an error",
        _ => "while starting the game",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "horizon-shader-guard-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_last_exit_says_what_killed_the_process() {
        let home = tmp();
        assert_eq!(last_exit(&home), None, "nothing collected yet");
        std::fs::create_dir_all(home.join("performance")).unwrap();
        std::fs::write(
            home.join("performance/android-exits.json"),
            r#"{"schema":2,"collection_status":"ok","exits":[
                {"reason_name":"native_crash","description":"SIGSEGV (signal 11) at 0x0
                 in libGLES_mali.so","pss_kib":2097152,"rss_kib":1048576},
                {"reason_name":"user_requested","description":""}]}"#,
        )
        .unwrap();
        assert_eq!(
            last_exit(&home).as_deref(),
            Some("native_crash: SIGSEGV (signal 11) at 0x0 (2048 MiB pss, 1024 MiB rss)"),
            "the newest exit, its first line, and the memory it held"
        );
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn the_last_panic_is_one_line_for_a_message() {
        let home = tmp();
        assert_eq!(last_panic(&home), None, "no panic recorded");
        std::fs::create_dir_all(home.join("performance")).unwrap();
        std::fs::write(
            home.join("performance/last-rust-panic.txt"),
            "panic_timestamp_ms: 1796347405178\n\npanicked at third_party/wgpu-hal/src/vulkan/instance.rs:480:69:\n\nAndroidSurface failed: ERROR_NATIVE_WINDOW_IN_USE_KHR\n\n   0: <unknown>\n",
        )
        .unwrap();
        assert_eq!(
            last_panic(&home).as_deref(),
            Some("AndroidSurface failed: ERROR_NATIVE_WINDOW_IN_USE_KHR (instance.rs:480)")
        );
        // A location without a column keeps its file name and line.
        std::fs::write(
            home.join("performance/last-rust-panic.txt"),
            "panicked at src/game.rs:12:\nboom\n",
        )
        .unwrap();
        assert_eq!(last_panic(&home).as_deref(), Some("boom (game.rs:12)"));
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_report_for_a_run_that_just_stopped_leaves_out_the_previous_death() {
        let home = tmp();
        std::fs::create_dir_all(home.join("performance")).unwrap();
        std::fs::write(
            home.join("performance/android-exits.json"),
            r#"{"schema":2,"collection_status":"ok","exits":[{"reason_name":"native_crash","description":"SIGSEGV"}]}"#,
        )
        .unwrap();
        let log = Some("shader pack BSL: wgpu error\nworld loaded\n".to_owned());
        let report = stopped_run_report(&home, "BSL", "pack:final", log);
        assert!(report.contains("pack: BSL\nstage: pack:final\n"));
        assert!(!report.contains("android:"), "{report}");
        assert!(
            report.contains("--- pack lines from the log ---\nshader pack BSL: wgpu error\n"),
            "{report}"
        );
        // The report for a process that died names what Android said.
        assert!(crash_report(&home, "BSL", "pack:final").contains("android: native_crash: SIGSEGV"));
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_pack_marker_is_read_once_and_removed() {
        let home = tmp();
        assert_eq!(pending(&home), None);
        mark_pending(&home, "Complementary");
        assert_eq!(
            pending(&home),
            Some(("Complementary".to_owned(), "start".to_owned()))
        );
        stage(&home, "pipelines");
        assert_eq!(
            take_pending(&home),
            Some(("Complementary".to_owned(), "pipelines".to_owned()))
        );
        assert_eq!(take_pending(&home), None);
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_pack_that_closed_the_game_stays_blocked_until_it_is_picked_again() {
        let home = tmp();
        assert!(!is_blocked(&home, "BSL"));
        block(&home, "BSL");
        block(&home, "BSL");
        assert!(is_blocked(&home, "BSL"));
        assert_eq!(blocked(&home), vec!["BSL".to_owned()]);
        // Another pack is not affected.
        assert!(!is_blocked(&home, "Complementary"));
        unblock(&home, "BSL");
        assert!(!is_blocked(&home, "BSL"));
        assert_eq!(blocked(&home), Vec::<String>::new());
        assert!(!blocked_path(&home).exists());
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn blocked_names_keep_one_per_line_and_drop_line_breaks() {
        let home = tmp();
        block(&home, "  ");
        block(&home, "two\nlines");
        block(&home, " Sildur's Vibrant ");
        assert_eq!(blocked(&home), vec!["Sildur's Vibrant".to_owned()]);
        // A half-written file (no trailing newline) is still read.
        std::fs::write(blocked_path(&home), "BSL\nComplementary").unwrap();
        assert_eq!(
            blocked(&home),
            vec!["BSL".to_owned(), "Complementary".to_owned()]
        );
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn clearing_and_blank_names_leave_no_marker() {
        let home = tmp();
        mark_pending(&home, "   ");
        assert_eq!(pending(&home), None);
        mark_pending(&home, "BSL");
        clear_pending(&home);
        assert_eq!(pending(&home), None);
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_launch_log_keeps_its_last_step_until_the_run_ends_cleanly() {
        let home = tmp();
        assert_eq!(last_launch(&home), None, "no launch yet");
        mark_pending(&home, "BSL");
        assert_eq!(
            last_launch(&home),
            Some(("BSL".to_owned(), "start".to_owned())),
            "a launch that died before its first step"
        );
        stage(&home, "loading:resources");
        stage(&home, "native:build");
        assert_eq!(
            last_launch(&home),
            Some(("BSL".to_owned(), "native:build".to_owned())),
            "the step it died in"
        );
        // The marker goes when the pack has drawn its first frames; the log does not.
        clear_pending(&home);
        assert_eq!(
            last_launch(&home),
            Some(("BSL".to_owned(), "native:build".to_owned()))
        );
        launch_clean(&home);
        assert_eq!(last_launch(&home), None, "a run that returned normally");
        // The game naming its pick again keeps the steps so far.
        mark_pending(&home, "BSL");
        stage(&home, "compat");
        mark_pending_again(&home, "BSL");
        assert_eq!(
            last_launch(&home),
            Some(("BSL".to_owned(), "compat".to_owned()))
        );
        // Another launch starts over, with or without a pack.
        mark_pending(&home, "");
        assert_eq!(
            last_launch(&home),
            Some((String::new(), "start".to_owned()))
        );
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_step_is_kept_when_no_marker_holds_it() {
        let home = tmp();
        mark_pending(&home, "BSL");
        clear_pending(&home);
        stage(&home, "loading:renderer");
        assert_eq!(pending(&home), None);
        assert_eq!(
            last_launch(&home),
            Some(("BSL".to_owned(), "loading:renderer".to_owned()))
        );
        assert_eq!(stage_label("loading:renderer"), "while creating the renderer");
        let _ = std::fs::remove_dir_all(home);
    }
}
