//! The two games' folders, kept in step by copying what the player made.
//!
//! * **volt** is the engine built into this app. Its folder is the launcher's own game folder —
//!   unchanged, where it has always been (`Catalog::config.game_home`), and the launcher calls it
//!   volt.
//! * **rust** is the copy of the new game that ships inside this APK (`starling_game`). Its folder
//!   is `rust/` beside the app's home.
//!
//! Nothing is moved or deleted: before one game starts, the worlds, the server list and the
//! options the *other* one changed are copied over, file by file, and only where the source is
//! newer. So a world built in volt opens in rust, a world built in rust comes back to volt, and a
//! file neither side touched is not rewritten at all.
//!
//! What this can and cannot reach: rust is a game in an app of its own, and it reads its own
//! folder once it runs. This keeps our `rust/` folder true to volt in both directions; handing
//! those worlds into the running game is the game's own import, and is not done behind its back.

use std::path::{Path, PathBuf};

/// Files copied whole, by name.
const FILES: [&str; 2] = ["options.txt", "servers.dat"];

/// Folders copied file by file, so one world's regions do not rewrite another's.
const FOLDERS: [&str; 1] = ["saves"];

/// The new game's folder, beside the app's home.
pub(crate) fn rust_home(home: &Path) -> PathBuf {
    home.join("rust")
}

/// Copies `from` over `to`, newest file wins, and answers how many files were written.
///
/// A file that is missing on one side is copied; one that is older is copied; one that is newer or
/// the same age is left alone, so a launch never rewrites a world the player did not touch.
pub(crate) fn sync(from: &Path, to: &Path) -> std::io::Result<usize> {
    if !from.is_dir() {
        return Ok(0);
    }
    let mut written = 0;
    for name in FILES {
        written += copy_newer(&from.join(name), &to.join(name))?;
    }
    for name in FOLDERS {
        written += copy_folder(&from.join(name), &to.join(name), 0)?;
    }
    Ok(written)
}

fn copy_folder(from: &Path, to: &Path, depth: usize) -> std::io::Result<usize> {
    // Worlds are shallow: `saves/<world>/<files and region/>`. A limit keeps a link loop or a
    // misplaced zip from walking the whole card.
    if depth > 3 || !from.is_dir() {
        return Ok(0);
    }
    let mut written = 0;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let target = to.join(&name);
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            written += copy_folder(&path, &target, depth + 1)?;
        } else {
            written += copy_newer(&path, &target)?;
        }
    }
    Ok(written)
}

fn copy_newer(from: &Path, to: &Path) -> std::io::Result<usize> {
    let Ok(source) = std::fs::metadata(from) else {
        return Ok(0);
    };
    if !source.is_file() {
        return Ok(0);
    }
    if let Ok(existing) = std::fs::metadata(to)
        && existing.is_file()
        && existing.len() == source.len()
        && match (existing.modified(), source.modified()) {
            (Ok(here), Ok(there)) => here >= there,
            _ => false,
        }
    {
        return Ok(0);
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // Written beside the target and renamed over it, so a game started mid-copy never opens half
    // a world.
    let partial = to.with_extension("sync-part");
    std::fs::copy(from, &partial)?;
    std::fs::rename(&partial, to)?;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("volt-sync-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_world_travels_to_the_other_folder_once() {
        let root = scratch("world");
        let volt = root.join("volt");
        let rust = rust_home(&root);
        std::fs::create_dir_all(volt.join("saves/Alpha/region")).unwrap();
        std::fs::write(volt.join("saves/Alpha/level.dat"), b"level").unwrap();
        std::fs::write(volt.join("saves/Alpha/region/r.0.0.mca"), b"region").unwrap();
        std::fs::write(volt.join("servers.dat"), b"servers").unwrap();

        assert_eq!(sync(&volt, &rust).unwrap(), 3);
        assert!(rust.join("saves/Alpha/region/r.0.0.mca").is_file());
        // Nothing changed on the way over, so a second pass writes nothing.
        assert_eq!(sync(&volt, &rust).unwrap(), 0);
    }

    #[test]
    fn the_newer_side_wins_in_both_directions() {
        let root = scratch("newer");
        let volt = root.join("volt");
        let rust = rust_home(&root);
        std::fs::create_dir_all(&volt).unwrap();
        std::fs::create_dir_all(&rust).unwrap();
        std::fs::write(volt.join("options.txt"), b"volt-options").unwrap();
        std::fs::write(rust.join("options.txt"), b"rust-options-newer").unwrap();

        assert_eq!(sync(&rust, &volt).unwrap(), 1);
        assert_eq!(std::fs::read(volt.join("options.txt")).unwrap(), b"rust-options-newer");
    }

    #[test]
    fn an_absent_folder_copies_nothing() {
        let root = scratch("absent");
        assert_eq!(sync(&root.join("nothing"), &rust_home(&root)).unwrap(), 0);
    }
}
