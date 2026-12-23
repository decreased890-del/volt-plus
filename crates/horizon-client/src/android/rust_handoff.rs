//! Direct-play handoff from the Volt Plus launcher to the bundled prebuilt `rust` engine
//! (`io.github.juanluci.starling.GameActivity` in process `:rust`).
//!
//! Volt Plus owns the launcher UI, profiles, settings, account sign-in (Microsoft, Ely.by, or
//! offline), and wardrobe. Before launching `GameActivity`, this module synchronizes all active
//! configuration, touch layouts, mods, skin/cape appearance, and session credentials into the
//! exact file contracts the bundled `rust` engine reads so tapping **Play** enters `rust`
//! directly without showing a second launcher, onboarding wizard, folder prompt, or update prompt.

use std::path::{Path, PathBuf};

const OPEN_MARKER: &str = "launcher-open";
const PLAY_MARKER: &str = "launcher-play";
const FILES_OFFER_DECLINED: &str = "files-offer-declined";
const SUNRISE_IMPORT_ANSWERED: &str = "sunrise-android-import-answered";
const RUST_ARGS_FILE: &str = "sunrise-args.txt";

#[derive(Clone, Debug)]
pub struct RustHandoff {
    pub private_home: PathBuf,
    pub game_home: PathBuf,
    pub profile: u32,
    pub session_file: Option<PathBuf>,
    pub offline_name: String,
    pub server: String,
    pub world: Option<String>,
    pub extra_arguments: Vec<String>,
    pub open_gl: bool,
    pub gpu_batching: bool,
}

/// Whether the bundled `rust` engine has prepared its Minecraft 26.3 resources on this device.
pub fn resources_ready(private_home: &Path) -> bool {
    private_home
        .join("resources")
        .join("sunrise-resources.json")
        .is_file()
}

/// Converts Volt Plus's account key (`<uuid>` for Microsoft, `ely-<uuid>` for Ely.by) to the
/// profile key `rust` expects (`<uuid>` for Microsoft, `ely<uuid>` for Ely.by).
pub fn rust_account_key(volt_key: &str) -> String {
    match volt_key.strip_prefix("ely-") {
        Some(uuid) => format!("ely{uuid}"),
        None => volt_key.to_owned(),
    }
}

/// Keep the active MCPE/GoyControl layout consistent across `volt-touch.json` and any legacy
/// `sunrise-touch.json` / `horizon-touch.json` copies, without clobbering a newer in-game edit
/// with a stale snapshot. Preset directories are already shared.
pub fn sync_control_settings(home: &Path) -> Result<(), String> {
    let volt = home.join("volt-touch.json");
    let legacy_horizon = home.join("horizon-touch.json");
    let game = home.join("sunrise-touch.json");
    let read = |path: &Path| -> Option<(Vec<u8>, std::time::SystemTime)> {
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        if !value.is_object() || value.get("control_style").is_none() {
            return None;
        }
        Some((bytes, meta.modified().ok()?))
    };
    let mut best: Option<(&Path, Vec<u8>, std::time::SystemTime, u8)> = None;
    // Tie-break `volt-touch.json` > `sunrise-touch.json` > `horizon-touch.json` on equal mtime
    // because Android FUSE/sdcardfs filesystems can truncate mtimes to 1-2 second granularity and
    // `volt-touch.json` is the canonical file written by both Controls Studio and the bundled engine.
    for (rank, candidate) in [(0u8, legacy_horizon.as_path()), (1u8, game.as_path()), (2u8, volt.as_path())] {
        if let Some((bytes, mtime)) = read(candidate) {
            let replace = match &best {
                None => true,
                Some((_, _, bt, br)) => mtime > *bt || (mtime == *bt && rank > *br),
            };
            if replace {
                best = Some((candidate, bytes, mtime, rank));
            }
        }
    }
    let Some((winner, source, _, _)) = best else {
        return Ok(());
    };
    let mut targets: Vec<&Path> = Vec::new();
    if winner != volt.as_path() {
        targets.push(volt.as_path());
    }
    if winner != game.as_path() && game.is_file() {
        targets.push(game.as_path());
    }
    for target in targets {
        // Both engines have some private UI preferences. Keep unknown top-level fields
        // on the receiving side instead of erasing them when the other engine saves.
        let mut merged: serde_json::Value =
            serde_json::from_slice(&source).map_err(|e| e.to_string())?;
        let previous_value = read(target)
            .and_then(|(previous, _)| serde_json::from_slice::<serde_json::Value>(&previous).ok());
        if let (Some(incoming), Some(serde_json::Value::Object(previous))) =
            (merged.as_object_mut(), previous_value.as_ref())
        {
            for (key, value) in previous {
                incoming.entry(key.clone()).or_insert_with(|| value.clone());
            }
        }
        if previous_value.as_ref() == Some(&merged) {
            continue;
        }
        let encoded = serde_json::to_vec_pretty(&merged).map_err(|e| e.to_string())?;
        let part = target.with_extension("handoff.partial");
        std::fs::write(&part, encoded).map_err(|e| e.to_string())?;
        std::fs::rename(part, target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Atomically mirrors the freshly saved touch layout into `volt-touch.json` (and removes stale
/// legacy `horizon-touch.json`/`sunrise-touch.json` copies unless stock runtime mirrors them)
/// right after an explicit launcher Control Studio edit so coarse 1–2 second Android filesystem
/// timestamps cannot let `sync_control_settings`'s tie-breaker revert it.
pub fn mirror_launcher_touch(home: &Path) {
    let volt = home.join("volt-touch.json");
    let legacy_horizon = home.join("horizon-touch.json");
    let mtime = |p: &Path| {
        std::fs::metadata(p)
            .ok()
            .filter(|m| m.is_file() && m.len() > 0)
            .and_then(|m| m.modified().ok())
    };
    let source = match (mtime(&volt), mtime(&legacy_horizon)) {
        (Some(vt), Some(ht)) if ht > vt => &legacy_horizon,
        (Some(_), _) => &volt,
        (None, Some(_)) => &legacy_horizon,
        (None, None) => return,
    };
    let Ok(bytes) = std::fs::read(source) else {
        return;
    };
    if bytes.is_empty() {
        return;
    }
    if source != &volt {
        let part = volt.with_extension("handoff.partial");
        if std::fs::write(&part, &bytes).is_ok() {
            let _ = std::fs::rename(part, &volt);
        }
    }
    // Remove superseded legacy touch files so the game folder stays cleanly `volt-*`-named.
    for old in ["horizon-touch.json", "sunrise-touch.json"] {
        let p = home.join(old);
        if p.is_file() && volt.is_file() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Consolidates legacy `horizon-*`, `sunrise-*`, and `starling-servers.json` files inside `dir`
/// into their canonical `volt-*` names (newest mtime wins). When `keep_stock_sunrise` is true
/// (unmodified stock Starling v0.9.3 runtime pending for active Compile v2 native mods), keeps the
/// primary `sunrise-*` mirror synced; otherwise removes superseded legacy duplicates safely.
pub fn consolidate_volt_files(dir: &Path, keep_stock_sunrise: bool) {
    const GROUPS: &[(&str, &[&str])] = &[
        ("volt-touch.json", &["sunrise-touch.json", "horizon-touch.json"]),
        ("volt-graphics.txt", &["sunrise-graphics.txt", "horizon-graphics.txt"]),
        ("volt-extras.txt", &["sunrise-extras.txt", "horizon-extras.txt"]),
        ("volt-controller.txt", &["sunrise-controller.txt", "horizon-controller.txt"]),
        ("volt-keypad.json", &["sunrise-keypad.json", "horizon-keypad.json"]),
        ("volt-mods.txt", &["sunrise-mods.txt", "horizon-mods.txt"]),
        ("volt-player.txt", &["sunrise-player.txt", "horizon-player.txt"]),
        ("volt-skins.json", &["sunrise-skins.json"]),
        ("volt-appearance.json", &["sunrise-appearance.json", "horizon-appearance.json"]),
        ("volt-servers.json", &["starling-servers.json"]),
        ("volt-bluemap.txt", &["sunrise-bluemap.txt"]),
        ("volt.txt", &["sunrise.txt"]),
    ];
    for &(canonical_name, legacies) in GROUPS {
        let canonical = dir.join(canonical_name);
        let mut best: Option<(std::path::PathBuf, std::time::SystemTime)> = None;
        if let Ok(meta) = std::fs::metadata(&canonical)
            && meta.is_file()
            && meta.len() > 0
            && let Ok(mt) = meta.modified()
        {
            best = Some((canonical.clone(), mt));
        }
        for &leg_name in legacies {
            let cand = dir.join(leg_name);
            if let Ok(meta) = std::fs::metadata(&cand)
                && meta.is_file()
                && meta.len() > 0
                && let Ok(mt) = meta.modified()
            {
                let replace = match &best {
                    None => true,
                    Some((_, bt)) => mt > *bt,
                };
                if replace {
                    best = Some((cand, mt));
                }
            }
        }
        let Some((src, _)) = best else {
            continue;
        };
        if src != canonical
            && let Ok(bytes) = std::fs::read(&src)
        {
            let part = canonical.with_extension("handoff.partial");
            if std::fs::write(&part, &bytes).is_err()
                || std::fs::rename(&part, &canonical).is_err()
            {
                continue;
            }
        }
        if !canonical.is_file() {
            continue;
        }
        if keep_stock_sunrise {
            if let Some(&first_leg) = legacies.first()
                && let Ok(bytes) = std::fs::read(&canonical)
            {
                let mirror = dir.join(first_leg);
                let part = mirror.with_extension("handoff.partial");
                if std::fs::write(&part, &bytes).is_ok() {
                    let _ = std::fs::rename(&part, &mirror);
                }
            }
            for &extra_leg in legacies.iter().skip(1) {
                let p = dir.join(extra_leg);
                if p.is_file() {
                    let _ = std::fs::remove_file(p);
                }
            }
        } else {
            for &leg_name in legacies {
                let p = dir.join(leg_name);
                if p.is_file() {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }
    for old_dir in ["horizon-mods", "horizon-native-mods", "sunrise-mods", "sunrise-native-mods"] {
        if keep_stock_sunrise && old_dir.starts_with("sunrise-") {
            continue;
        }
        let d = dir.join(old_dir);
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        let mut only_nomedia = true;
        for entry in rd.flatten() {
            if entry.file_name() != ".nomedia" {
                only_nomedia = false;
                break;
            }
        }
        if only_nomedia {
            let _ = std::fs::remove_file(d.join(".nomedia"));
            let _ = std::fs::remove_dir(&d);
        }
    }
}

/// Pull `sunrise-graphics.txt` (and companion `sunrise-{extras,controller,mods,player}.txt`
/// files) into their `horizon-*` mirrors whenever the bundled game engine wrote a copy with a
/// newer or equal timestamp (or the launcher copy does not exist yet), so launcher reads always
/// reflect the player's latest in-game settings.
pub fn sync_graphics_to_launcher(dir: &Path) {
    for suffix in [
        "graphics.txt",
        "extras.txt",
        "controller.txt",
        "mods.txt",
        "player.txt",
    ] {
        let volt = dir.join(format!("volt-{suffix}"));
        let legacy_engine = dir.join(format!("sunrise-{suffix}"));
        let launcher = dir.join(format!("horizon-{suffix}"));
        let pick_meta = |p: &Path| {
            std::fs::metadata(p)
                .ok()
                .filter(|m| m.is_file() && m.len() > 0)
        };
        let (engine, engine_meta) = match (pick_meta(&volt), pick_meta(&legacy_engine)) {
            (Some(vm), Some(lm)) => {
                if lm.modified().ok() > vm.modified().ok() {
                    (legacy_engine, lm)
                } else {
                    (volt, vm)
                }
            }
            (Some(vm), None) => (volt, vm),
            (None, Some(lm)) => (legacy_engine, lm),
            (None, None) => continue,
        };
        let should_copy = match (
            engine_meta.modified().ok(),
            std::fs::metadata(&launcher).ok().and_then(|m| m.modified().ok()),
        ) {
            (Some(et), Some(lt)) => et >= lt,
            (_, None) => true,
            _ => false,
        };
        if should_copy
            && let Ok(bytes) = std::fs::read(&engine)
            && std::fs::read(&launcher).ok().as_deref() != Some(bytes.as_slice())
        {
            let part = launcher.with_extension("handoff.partial");
            if std::fs::write(&part, &bytes).is_ok() {
                let _ = std::fs::rename(part, &launcher);
            }
        }
    }
}

/// Apply only the `key:value` entries that changed between `before` and `after` (or all
/// entries when `engine_path` does not exist yet) into `engine_path`, preserving every
/// Starling-only key and every untouched in-game line.
pub fn merge_graphics_changes(engine_path: &Path, before: &str, after: &str) {
    let parse_map = |text: &str| -> std::collections::BTreeMap<String, String> {
        let mut map = std::collections::BTreeMap::new();
        for line in text.lines() {
            if let Some((k, v)) = line.split_once(':') {
                map.insert(k.to_owned(), v.to_owned());
            }
        }
        map
    };
    let prev = parse_map(before);
    let next = parse_map(after);
    let existing = std::fs::read_to_string(engine_path).ok();
    let mut changed = std::collections::BTreeMap::new();
    for (k, v) in &next {
        if existing.is_none() || prev.get(k) != Some(v) {
            changed.insert(k.clone(), v.clone());
        }
    }
    if changed.is_empty() && existing.is_some() {
        return;
    }
    let mut lines: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if let Some(base) = existing {
        for line in base.lines() {
            if let Some((k, _)) = line.split_once(':')
                && let Some(new_val) = changed.get(k)
            {
                lines.push(format!("{k}:{new_val}"));
                seen.insert(k.to_owned());
                continue;
            }
            lines.push(line.to_owned());
        }
    }
    for (k, v) in changed {
        if seen.insert(k.clone()) {
            lines.push(format!("{k}:{v}"));
        }
    }
    let mut out = lines.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    let part = engine_path.with_extension("handoff.partial");
    if std::fs::write(&part, out).is_ok() {
        let _ = std::fs::rename(part, engine_path);
    }
}

/// Save launcher-edited `options.txt` and its companion files without touching
/// `horizon-touch.json`. Both `options.txt` and `sunrise-graphics.txt` are updated via
/// atomic diff-only key merges so Starling-only keys, untouched in-game settings, and
/// files containing unfamiliar lines are never reset or overwritten.
pub fn save_launcher_options(path: &Path, settings: &horizon_client::settings::Settings) {
    let dir = path.parent();
    if let Some(dir) = dir {
        sync_graphics_to_launcher(dir);
    }
    let before = dir
        .and_then(|d| {
            std::fs::read_to_string(d.join("volt-graphics.txt"))
                .or_else(|_| std::fs::read_to_string(d.join("sunrise-graphics.txt")))
                .or_else(|_| std::fs::read_to_string(d.join("horizon-graphics.txt")))
                .ok()
        })
        .map(|raw| horizon_client::graphics::Graphics::parse(&raw).serialize())
        .unwrap_or_default();
    let after = settings.horizon.serialize();
    let existing_options = path.is_file()
        && std::fs::metadata(path).is_ok_and(|m| m.len() > 0);
    if existing_options {
        let before_options = horizon_client::settings::Settings::load(path).serialize();
        let after_options = settings.serialize();
        merge_graphics_changes(path, &before_options, &after_options);
    } else {
        let data = settings.serialize();
        let part = path.with_extension("txt.partial");
        if std::fs::write(&part, &data).is_ok() {
            let _ = std::fs::rename(part, path);
        } else {
            let _ = std::fs::write(path, &data);
        }
    }
    if let Some(dir) = dir {
        settings.save_non_graphics_companions(dir);
        let volt_gfx = dir.join("volt-graphics.txt");
        merge_graphics_changes(&volt_gfx, &before, &after);
        let legacy_gfx = dir.join("sunrise-graphics.txt");
        if legacy_gfx.is_file() {
            merge_graphics_changes(&legacy_gfx, &before, &after);
        }
        let horizon_gfx = dir.join("horizon-graphics.txt");
        if horizon_gfx.is_file() {
            merge_graphics_changes(&horizon_gfx, &before, &after);
        }
    }
}

/// Patch only the listed top-level fields in `volt-touch.json` (and `sunrise-touch.json` when
/// already present) while preserving every other in-game and engine-private touch preference.
pub fn patch_touch_fields(home: &Path, patches: &[(&str, serde_json::Value)]) {
    if patches.is_empty() {
        return;
    }
    let _ = sync_control_settings(home);
    let volt = home.join("volt-touch.json");
    let game = home.join("sunrise-touch.json");
    let legacy = home.join("horizon-touch.json");
    let base_bytes = std::fs::read(&volt)
        .or_else(|_| std::fs::read(&game))
        .or_else(|_| std::fs::read(&legacy))
        .ok();
    let Some(bytes) = base_bytes else {
        // No touch file exists yet; let the engine initialize its defaults on first launch
        // unless we can build from the default MCPE schema with a valid `control_style`.
        if let Ok(mut value) = serde_json::to_value(horizon_client::touch::Settings::default_mcpe())
            && let Some(map) = value.as_object_mut()
        {
            for (k, v) in patches {
                map.insert((*k).to_owned(), v.clone());
            }
            if let Ok(out) = serde_json::to_vec_pretty(&value) {
                let part = volt.with_extension("handoff.partial");
                if std::fs::write(&part, &out).is_ok() {
                    let _ = std::fs::rename(part, &volt);
                }
            }
        }
        return;
    };
    let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return;
    };
    let Some(map) = value.as_object_mut() else {
        return;
    };
    let mut dirty = false;
    for (k, v) in patches {
        if map.get(*k) != Some(v) {
            map.insert((*k).to_owned(), v.clone());
            dirty = true;
        }
    }
    if !dirty {
        return;
    }
    if let Ok(out) = serde_json::to_vec_pretty(&value) {
        let part = volt.with_extension("handoff.partial");
        if std::fs::write(&part, &out).is_ok() {
            let _ = std::fs::rename(part, &volt);
        }
        if game.is_file() {
            let gpart = game.with_extension("handoff.partial");
            if std::fs::write(&gpart, &out).is_ok() {
                let _ = std::fs::rename(gpart, &game);
            }
        }
    }
}

fn copy_mods_tree(from: &Path, to: &Path) {
    if std::fs::create_dir_all(to).is_err() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let src = entry.path();
        if ft.is_dir() {
            copy_mods_tree(&src, &to.join(entry.file_name()));
        } else if ft.is_file() {
            let mut target = to.join(entry.file_name());
            if target.extension().is_some_and(|e| e == "hmod") {
                target.set_extension("smod");
            }
            let _ = std::fs::copy(&src, &target);
        }
    }
}

/// Synchronizes Volt Plus's `horizon-*` settings, touch controls, and mod lists in `dir` to
/// the `sunrise-*` filenames read by the bundled `rust` engine so edits in Volt Plus always
/// take effect immediately on the next launch.
fn sync_horizon_files_to_rust(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(rest) = name
            .strip_prefix("horizon")
            .or_else(|| name.strip_prefix("volt").filter(|r| matches!(*r, "-mods" | "-native-mods")))
            .filter(|rest| rest.starts_with(['-', '_']))
        else {
            continue;
        };
        if rest.contains(".before-") || rest.contains(".test-") || matches!(rest, "-launcher.json" | "-touch.json") {
            continue;
        }
        let from = entry.path();
        let to = dir.join(format!("sunrise{rest}"));
        if from.is_file() {
            // Existing engine preferences are authoritative after first launch.
            // Graphics overrides changed in the launcher are explicitly staged by catalog.rs.
            if to.exists() { continue; }
            let _ = std::fs::copy(&from, &to);
        } else if matches!(rest, "-mods" | "-native-mods") {
            copy_mods_tree(&from, &to);
        }
    }
}

/// Synchronizes Volt Plus's prepared `horizon-appearance.json` and local wardrobe into `rust`'s
/// per-profile `sunrise-skins.json`, `skins/`, and `game-wardrobe/` directories so both local
/// skins/capes and cloud appearances render on the title screen and in worlds.
fn sync_appearance_to_rust(private_home: &Path, game_home: &Path, profile_key: &str) -> Result<(), String> {
    let appearance_path = game_home.join("horizon-appearance.json");
    let bytes = match std::fs::read(&appearance_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("Could not read launcher appearance: {error}")),
    };
    let _ = std::fs::copy(&appearance_path, game_home.join("sunrise-appearance.json"));
    let desc: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Could not read launcher appearance: {e}"))?;
    let slim = desc.get("slim").and_then(|v| v.as_bool()).unwrap_or(false);
    let hide_cape = desc
        .get("hide_cape")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let skin_path = desc
        .get("skin")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
        .filter(|p| p.is_file());
    let cape_path = desc
        .get("cape")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
        .filter(|p| p.is_file());

    let skin_file = skin_path.and_then(|src| {
        let skins_dir = game_home.join("skins");
        std::fs::create_dir_all(&skins_dir).ok()?;
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png");
        let name = format!("volt-wardrobe.{ext}");
        std::fs::copy(&src, skins_dir.join(&name)).ok()?;
        Some(name)
    });

    let cape_choice = if hide_cape {
        serde_json::json!("hidden")
    } else if let Some(src) = cape_path {
        // `rust` resolves `CapeChoice::Local(id)` from `<player_dir>/game-wardrobe/images/<id>.png`
        // where `id` is a 64-character lowercase hex SHA-256 digest, and Starling's `skins::read_cape`
        // expects a standard 64x32 PNG. Normalize online/HD/animated cape sheets to 64x32 PNG first,
        // and write to both `game_home` and `private_home`.
        use sha2::{Digest, Sha256};
        if let Ok(raw_bytes) = std::fs::read(&src) {
            let mut extra_frames: Vec<Vec<u8>> = Vec::new();
            let normalized_bytes = crate::skins::read_cape_sheet(&raw_bytes)
                .ok()
                .and_then(|(img, frames)| {
                    let frames = (frames as u32).max(1);
                    let normalize_frame = |frame: image::RgbaImage| -> Option<Vec<u8>> {
                        let out_img = if frame.width() == 64 && frame.height() == 32 {
                            frame
                        } else if frame.width() <= 64 && frame.height() <= 32 {
                            let mut canvas = image::RgbaImage::new(64, 32);
                            image::imageops::overlay(&mut canvas, &frame, 0, 0);
                            canvas
                        } else {
                            image::imageops::resize(
                                &frame,
                                64,
                                32,
                                image::imageops::FilterType::Nearest,
                            )
                        };
                        let mut out = std::io::Cursor::new(Vec::new());
                        image::DynamicImage::ImageRgba8(out_img)
                            .write_to(&mut out, image::ImageFormat::Png)
                            .ok()?;
                        Some(out.into_inner())
                    };
                    if frames > 1 && img.height() >= frames {
                        let frame_h = (img.height() / frames).max(1);
                        let mut first = None;
                        for fi in 0..frames.min(128) {
                            let cropped = image::imageops::crop_imm(
                                &img,
                                0,
                                fi * frame_h,
                                img.width(),
                                frame_h,
                            )
                            .to_image();
                            if let Some(png) = normalize_frame(cropped) {
                                if first.is_none() {
                                    first = Some(png.clone());
                                }
                                extra_frames.push(png);
                            }
                        }
                        first
                    } else {
                        normalize_frame(img)
                    }
                })
                .unwrap_or_else(|| raw_bytes.clone());
            // Hash the full sheet for animated capes so two animated capes sharing frame 0
            // never collide on the same `<id>.png` / `<id>_f*.png` cache key.
            let id = if extra_frames.len() > 1 {
                format!("{:x}", Sha256::digest(&raw_bytes))
            } else {
                format!("{:x}", Sha256::digest(&normalized_bytes))
            };
            let game_images = game_home.join("game-wardrobe").join("images");
            let priv_images = private_home.join("game-wardrobe").join("images");
            let _ = std::fs::create_dir_all(&priv_images);
            let _ = std::fs::write(priv_images.join(format!("{id}.png")), &normalized_bytes);
            if extra_frames.len() > 1 {
                let _ = std::fs::write(
                    priv_images.join(format!("{id}_frames.txt")),
                    extra_frames.len().to_string(),
                );
                for (fi, fbytes) in extra_frames.iter().enumerate() {
                    let _ = std::fs::write(priv_images.join(format!("{id}_f{fi}.png")), fbytes);
                }
            }
            if std::fs::create_dir_all(&game_images).is_ok()
                && std::fs::write(game_images.join(format!("{id}.png")), &normalized_bytes).is_ok()
            {
                if extra_frames.len() > 1 {
                    let _ = std::fs::write(
                        game_images.join(format!("{id}_frames.txt")),
                        extra_frames.len().to_string(),
                    );
                    for (fi, fbytes) in extra_frames.iter().enumerate() {
                        let _ = std::fs::write(game_images.join(format!("{id}_f{fi}.png")), fbytes);
                    }
                }
                serde_json::json!({ "local": id })
            } else {
                serde_json::json!("account")
            }
        } else {
            serde_json::json!("account")
        }
    } else {
        serde_json::json!("account")
    };

    // Also mirror Volt+'s wardrobe gallery into `game-wardrobe` if present so in-game Skin
    // Customization sees the player's imported skins and capes.
    let volt_wardrobe = private_home.join("wardrobe");
    if volt_wardrobe.join("wardrobe.json").is_file() {
        let target_wardrobe = game_home.join("game-wardrobe");
        let _ = std::fs::create_dir_all(target_wardrobe.join("images"));
        let _ = std::fs::copy(
            volt_wardrobe.join("wardrobe.json"),
            target_wardrobe.join("wardrobe.json"),
        );
        if let Ok(entries) = std::fs::read_dir(volt_wardrobe.join("images")) {
            for entry in entries.flatten() {
                if entry.path().is_file() {
                    let dst = target_wardrobe.join("images").join(entry.file_name());
                    if !dst.exists() {
                        let _ = std::fs::copy(entry.path(), dst);
                    }
                }
            }
        }
    }

    let profiles_path = game_home.join("volt-skins.json");
    let mut all = ["volt-skins.json", "sunrise-skins.json"]
        .into_iter()
        .find_map(|name| std::fs::read(game_home.join(name)).ok())
        .and_then(|b| serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&b).ok())
        .unwrap_or_default();
    let model = if slim { "slim" } else { "classic" };
    let entry_obj = serde_json::json!({
        "skin": skin_file,
        "model": model,
        "wardrobe": {
            "skin": skin_file,
            "model": model,
        },
        "cape": cape_choice,
    });
    all.insert(profile_key.to_owned(), entry_obj.clone());
    all.insert(String::new(), entry_obj);
    let text = serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?;
    for target in [profiles_path, private_home.join("volt-skins.json"), private_home.join("sunrise-skins.json")] {
        let part = target.with_extension("appearance.partial");
        std::fs::write(&part, &text).map_err(|e| e.to_string())?;
        std::fs::rename(part, target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Synchronizes Volt Plus's active account / offline selection into `files/accounts/accounts.json`
/// (and seals the active online account's secrets via Android Keystore) so `rust`'s in-game
/// profile metadata, skin/cape cloud state, and background token renewal match Volt Plus.
fn sync_accounts_to_rust(private_home: &Path, offline_name: &str) -> Result<String, String> {
    let accounts = crate::account::Accounts::load();
    let rust_dir = private_home.join("accounts");
    std::fs::create_dir_all(&rust_dir).map_err(|e| e.to_string())?;

    let sanitized_offline = {
        let trimmed = offline_name.trim();
        let valid: String = trimmed
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .take(16)
            .collect();
        if valid.is_empty() {
            "Player".to_owned()
        } else {
            valid
        }
    };

    if let Some(selected) = accounts.selected() {
        let r_key = rust_account_key(&selected.key());
        // Seal the account's current secrets under `rust`'s keystore alias if available so
        // `accounts::resume()` in `:rust` keeps the session renewed instead of clearing it.
        let mut sealed_ok = false;
        if let Ok(Some(raw_secret)) = crate::account::SecretStore::get(
            crate::account::store(),
            &selected.key(),
        ) {
            sealed_ok = crate::platform::sync_rust_account_secret(&r_key, &raw_secret);
        }

        let provider = match selected.provider {
            crate::account::Provider::Microsoft => "microsoft",
            crate::account::Provider::Ely => "ely",
        };
        let rust_accounts = if sealed_ok {
            serde_json::json!({
                "accounts": [{
                    "provider": provider,
                    "uuid": selected.uuid,
                    "name": selected.name,
                    "skin": selected.skin,
                    "cape": selected.cape,
                }],
                "selected": r_key,
                "offline": [sanitized_offline],
                "offline_selected": serde_json::Value::Null,
            })
        } else {
            // Keep `selected: null` if sealing was unavailable so `accounts::resume()` leaves the
            // `--session-file` auth session intact in memory.
            serde_json::json!({
                "accounts": [],
                "selected": serde_json::Value::Null,
                "offline": [sanitized_offline],
                "offline_selected": serde_json::Value::Null,
            })
        };
        write_account_metadata(&rust_dir, &rust_accounts)?;
        return Ok(r_key);
    }

    let rust_accounts = serde_json::json!({
        "accounts": [],
        "selected": serde_json::Value::Null,
        "offline": [sanitized_offline],
        "offline_selected": sanitized_offline,
    });
    write_account_metadata(&rust_dir, &rust_accounts)?;
    Ok(format!("offline:{sanitized_offline}"))
}

fn write_account_metadata(dir: &Path, value: &serde_json::Value) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let part = dir.join("accounts.handoff.partial");
    std::fs::write(&part, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(part, dir.join("accounts.json")).map_err(|e| e.to_string())
}

/// Ensures `android-launcher.json` in `storage_root` has `"onboarding": "complete"` and
/// `"open_directly": true` with Volt Plus's active `profile` so `ha_launcher::start()` enters
/// `Start::Game(instance)` immediately and never triggers Starling's onboarding screen.
fn ensure_direct_launcher_markers(private_home: &Path, storage_root: &Path, profile: u32, name: &str) -> Result<(), String> {
    std::fs::create_dir_all(private_home).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(storage_root).map_err(|e| e.to_string())?;

    let launcher_json = storage_root.join("android-launcher.json");
    let mut obj = std::fs::read(&launcher_json)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&b).ok())
        .unwrap_or_default();
    obj.insert("profile".into(), serde_json::json!(profile));
    obj.insert("onboarding".into(), serde_json::json!("complete"));
    obj.insert("open_directly".into(), serde_json::json!(true));
    if !name.trim().is_empty() {
        obj.insert("name".into(), serde_json::json!(name.trim()));
    }
    // Starling v0.9.3's ha_launcher::catalog::Config::load deserializes with
    // serde_json::from_value(...).unwrap_or_default(), and its BackgroundMode only accepts
    // "solid" and "gradient". Stash Volt-only variants in an unknown sibling field (restored
    // in catalog::Config::load) so Starling never falls back to open_directly = false /
    // onboarding = unseen and opens its own launcher dashboard or onboarding dialog.
    let volt_background_mode = obj
        .get_mut("theme")
        .and_then(|theme| theme.as_object_mut())
        .and_then(|theme| {
            let mode = theme.get("background_mode")?.as_str()?;
            if matches!(mode, "solid" | "gradient") {
                None
            } else {
                let saved = mode.to_owned();
                theme.insert("background_mode".into(), serde_json::json!("solid"));
                Some(saved)
            }
        });
    if let Some(mode) = volt_background_mode {
        obj.insert("volt_background_mode".into(), serde_json::json!(mode));
    }
    let text = serde_json::to_string_pretty(&obj).map_err(|e| e.to_string())?;
    let part = storage_root.join("android-launcher.rust.partial");
    std::fs::write(&part, format!("{text}\n")).map_err(|e| e.to_string())?;
    std::fs::rename(&part, &launcher_json).map_err(|e| e.to_string())?;

    // Clear any stale `launcher-open` marker and set direct-play + suppressed-offer markers.
    let _ = std::fs::remove_file(private_home.join(OPEN_MARKER));
    std::fs::write(private_home.join(PLAY_MARKER), b"").map_err(|e| e.to_string())?;
    let _ = std::fs::write(private_home.join(FILES_OFFER_DECLINED), b"");
    let _ = std::fs::write(private_home.join(SUNRISE_IMPORT_ANSWERED), b"");
    Ok(())
}

/// Writes `files/sunrise-args.txt` for the upcoming `:rust` launch: one CLI argument or
/// `ENV_VAR=value` per line.
fn write_rust_args(handoff: &RustHandoff) -> Result<(), String> {
    let mut lines: Vec<String> = Vec::new();

    if handoff.open_gl {
        lines.push("WGPU_BACKEND=gl".into());
    }
    if !handoff.gpu_batching {
        lines.push("SUNRISE_GPU_CULL=0".into());
    }

    lines.push("--game-dir".into());
    lines.push(handoff.game_home.to_string_lossy().into_owned());

    if let Some(session) = &handoff.session_file {
        lines.push("--session-file".into());
        lines.push(session.to_string_lossy().into_owned());
    } else if !handoff.offline_name.trim().is_empty() {
        lines.push("--name".into());
        lines.push(handoff.offline_name.trim().to_owned());
    }

    if let Some(world) = &handoff.world {
        if !world.trim().is_empty() {
            lines.push("--quickPlaySingleplayer".into());
            lines.push(world.trim().to_owned());
        }
    } else if !handoff.server.trim().is_empty() {
        lines.push("--server".into());
        lines.push(handoff.server.trim().to_owned());
    }

    for arg in &handoff.extra_arguments {
        let trimmed = arg.trim();
        if !trimmed.is_empty() {
            lines.push(trimmed.to_owned());
        }
    }

    let body = if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    };
    std::fs::write(handoff.private_home.join(RUST_ARGS_FILE), body).map_err(|e| e.to_string())
}

/// Prepares all configuration, appearance, and session files and launches `GameActivity`
/// directly into `rust`.
pub fn launch(handoff: &RustHandoff) -> Result<(), String> {
    std::fs::create_dir_all(&handoff.game_home).map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(handoff.game_home.join("screenshots"));

    ensure_direct_launcher_markers(
        &handoff.private_home,
        &handoff.private_home,
        handoff.profile,
        &handoff.offline_name,
    )?;

    let _ = crate::game_launch::ensure_game_home(&handoff.game_home);
    sync_control_settings(&handoff.game_home)?;
    sync_graphics_to_launcher(&handoff.game_home);
    sync_horizon_files_to_rust(&handoff.private_home);
    sync_horizon_files_to_rust(&handoff.game_home);

    let profile_key = sync_accounts_to_rust(&handoff.private_home, &handoff.offline_name)?;
    sync_appearance_to_rust(&handoff.private_home, &handoff.game_home, &profile_key)?;

    // Keep player/game folder cleanly `volt-*`-named; mirror `sunrise-*` only when the
    // unmodified stock Starling v0.9.3 runtime is about to run for active Compile v2 native mods.
    let stock_pending = crate::platform::is_stock_runtime_pending(&handoff.game_home);
    consolidate_volt_files(&handoff.game_home, stock_pending);

    write_rust_args(handoff)?;

    if !crate::platform::launch_rust(&handoff.private_home, &handoff.game_home) {
        return Err("Android could not launch rust. Try tapping Play again.".into());
    }
    Ok(())
}

/// Unpacks `assets/prepare-kit.zip` into `kit`, downloads the pinned Mojang files and Android
/// JRE 25, runs `starling-prepare` with the bundled `libstarling_java.so` / `libstarling_javac.so`,
/// and activates `<private_home>/resources/sunrise-resources.json` — all from Volt Plus's own
/// dashboard progress bar so Starling never shows its own setup screen.
pub fn install_controlled(
    private_home: &Path,
    library_dir: &Path,
    kit_bytes: &[u8],
    on_progress: impl Fn(horizon_client::official_install::InstallProgress) -> bool + Sync,
) -> Result<(), String> {
    use horizon_client::official_install::{InstallProgress, InstallStage};
    use std::sync::atomic::{AtomicBool, Ordering};

    let cancelled = AtomicBool::new(false);
    let report = |stage: InstallStage, done: u64, total: u64| {
        if !on_progress(InstallProgress { stage, done, total }) {
            cancelled.store(true, Ordering::Relaxed);
        }
    };

    report(InstallStage::Metadata, 0, 1);

    // 1. Unpack assets/prepare-kit.zip into <private>/preparer/kit
    let prep_home = private_home.join("preparer");
    let kit = prep_home.join("kit");
    let _ = std::fs::remove_dir_all(&kit);
    std::fs::create_dir_all(&kit).map_err(|e| format!("prepare-kit dir: {e}"))?;
    {
        let cursor = std::io::Cursor::new(kit_bytes);
        let mut archive =
            zip::ZipArchive::new(cursor).map_err(|e| format!("prepare-kit.zip: {e}"))?;
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("prepare-kit.zip entry: {e}"))?;
            let Some(rel) = entry.enclosed_name() else {
                continue;
            };
            let dest = kit.join(rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
            } else {
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("{}: {e}", parent.display()))?;
                }
                let mut out = std::fs::File::create(&dest)
                    .map_err(|e| format!("{}: {e}", dest.display()))?;
                std::io::copy(&mut entry, &mut out)
                    .map_err(|e| format!("{}: {e}", dest.display()))?;
            }
        }
    }
    if !starling_prepare::exporters::available(&kit) {
        return Err("The bundled Rust exporter kit is missing or damaged.".into());
    }

    // 2. Read the pinned Minecraft version from the bundled Starling prepare-kit's research-lock.json
    let lock_text = std::fs::read_to_string(kit.join("research-lock.json"))
        .map_err(|e| format!("research-lock.json: {e}"))?;
    let lock_json: serde_json::Value = serde_json::from_str(&lock_text)
        .map_err(|e| format!("Invalid research-lock.json: {e}"))?;
    let pins = starling_prepare::account_files::Pins::read(&lock_json)
        .ok_or("research-lock.json is missing the pinned Minecraft version.")?;
    report(InstallStage::Metadata, 1, 1);

    // 3. Download official Minecraft jars & assets from Mojang into <private>/minecraft
    let minecraft_dir = private_home.join("minecraft");
    std::fs::create_dir_all(&minecraft_dir).map_err(|e| format!("minecraft dir: {e}"))?;
    let installed = starling_prepare::account_files::download(
        &starling_prepare::account_files::Sources::live(),
        &pins,
        &minecraft_dir,
        starling_prepare::account_files::Wanted {
            server: true,
            libraries: true,
            assets: true,
        },
        &|p| {
            let total = p.bytes_total.max(1);
            report(InstallStage::Download, p.bytes.min(total), total);
        },
        &|| cancelled.load(Ordering::Relaxed),
    )?;
    if cancelled.load(Ordering::Relaxed) {
        return Err("Download cancelled.".into());
    }
    let server_jar = installed
        .server_jar
        .ok_or("The Minecraft server jar was not downloaded.")?;

    // 4. Download & unpack the Android Java 25 runtime
    let runtime = starling_prepare::account_java::android_runtime(std::env::consts::ARCH)
        .ok_or("No Android Java 25 runtime is available for this CPU architecture.")?;
    let jre = prep_home.join("jre25");
    report(InstallStage::Extract, 0, runtime.size.max(1));
    starling_prepare::account_java::install(
        runtime,
        &jre,
        &|done, total| {
            report(InstallStage::Extract, done.min(total.max(1)), total.max(1));
        },
        &|| cancelled.load(Ordering::Relaxed),
    )?;
    if cancelled.load(Ordering::Relaxed) {
        return Err("Download cancelled.".into());
    }

    // 5. Run starling-prepare using the bundled libstarling_java.so / libstarling_javac.so
    let temp = prep_home.join("tmp");
    std::fs::create_dir_all(&temp).map_err(|e| format!("preparer tmp: {e}"))?;
    let env_str = |p: &Path| p.display().to_string();
    starling_prepare::java::supply(starling_prepare::java::Supplied {
        java: library_dir.join("libstarling_java.so"),
        javac: library_dir.join("libstarling_javac.so"),
        env: vec![
            ("STARLING_JAVA_HOME".into(), env_str(&jre)),
            (
                "LD_LIBRARY_PATH".into(),
                format!("{}:{}", env_str(&jre.join("lib")), env_str(library_dir)),
            ),
            ("JAVA_HOME".into(), env_str(&jre)),
            ("TMPDIR".into(), env_str(&temp)),
            (
                "JAVA_TOOL_OPTIONS".into(),
                format!(
                    "-Djava.io.tmpdir={} -XX:ActiveProcessorCount=2 -XX:+UseSerialGC -XX:TieredStopAtLevel=1",
                    env_str(&temp)
                ),
            ),
        ],
    });

    let prep_step = std::sync::atomic::AtomicU64::new(0);
    report(InstallStage::WorldData, 0, 100);
    let made = starling_prepare::prepare(
        &starling_prepare::Options {
            root: kit.clone(),
            import: true,
            minecraft_dir: Some(minecraft_dir.clone()),
            server_jar: Some(server_jar),
            java_home: None,
            inputs: Default::default(),
            output: None,
        },
        &|_line| {
            let n = prep_step.fetch_add(1, Ordering::Relaxed).min(95);
            report(InstallStage::WorldData, n, 100);
        },
    )?;
    report(InstallStage::WorldData, 100, 100);

    // 6. Copy sounds & activate into <private>/resources
    report(InstallStage::Finalize, 0, 3);
    let _ = starling_prepare::sounds::sounds(&kit, Some(&minecraft_dir), &|_| {});
    let _ = starling_prepare::sounds::panorama(&kit, Some(&minecraft_dir), &|_| {});
    let _ = starling_prepare::sounds::fonts(&kit, Some(&minecraft_dir), &|_| {});
    let _ = starling_prepare::sounds::languages(&kit, Some(&minecraft_dir), &|_| {});
    let _ = starling_prepare::sounds::packs(&kit, Some(&minecraft_dir), &|_| {});
    report(InstallStage::Finalize, 1, 3);

    let resources = private_home.join("resources");
    let staging = private_home.join("resources.new");
    let backup = private_home.join("resources.old");
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&backup);
    std::fs::rename(&made, &staging).map_err(|e| format!("stage resources: {e}"))?;
    if resources.exists() {
        std::fs::rename(&resources, &backup).map_err(|e| format!("backup resources: {e}"))?;
    }
    if let Err(e) = std::fs::rename(&staging, &resources) {
        if backup.exists() {
            let _ = std::fs::rename(&backup, &resources);
        }
        return Err(format!("activate resources: {e}"));
    }
    let _ = std::fs::remove_dir_all(&backup);
    report(InstallStage::Finalize, 2, 3);

    // Clean up temporary runtime & work files
    for dir in [&jre, &kit.join(".local"), &temp] {
        let _ = std::fs::remove_dir_all(dir);
    }
    report(InstallStage::Finalize, 3, 3);
    Ok(())
}
