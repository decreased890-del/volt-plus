//! Unpacking the pack the Android app ships: the APK's `nexora.zip` (made by
//! `tools/android_build.py` from `crates/horizon-client/assets/nexora/pack`) is
//! extracted once into the launcher's `files/nexora/`, which
//! [`crate::nexora::set_assets_dir`] then names for the game, so the pack reaches
//! `resourcepacks/Nexora/` (`crate::nexora::apply_resource_pack`).
//!
//! The folder holds a stamp with the archive's size and modification time so an
//! unchanged archive is not extracted again at every start.
use std::fs;
use std::path::{Path, PathBuf};

const STAMP: &str = ".unpack-stamp";

/// Extracts `archive` into `into_dir` when it differs from what is there (its
/// size or modification time, which change with every APK that ships another).
/// Returns whether anything was written.
pub fn unpack_if_changed(archive: &Path, into_dir: &Path) -> std::io::Result<bool> {
    let meta = fs::metadata(archive)?;
    let stamp = format!(
        "{}-{:?}\n",
        meta.len(),
        meta.modified().ok().map(|t| t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))
    );
    if fs::read_to_string(into_dir.join(STAMP)).is_ok_and(|found| found == stamp)
        && into_dir.join("pack/pack.mcmeta").is_file()
    {
        return Ok(false);
    }
    unpack(archive, into_dir)?;
    fs::write(into_dir.join(STAMP), stamp)?;
    Ok(true)
}

/// Extracts `archive` into `into_dir`, replacing what is there.
pub fn unpack(archive: &Path, into_dir: &Path) -> std::io::Result<()> {
    let stage = into_dir.with_extension("nexora-unpack");
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage)?;
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
    let mut count = 0u32;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        if entry.is_symlink() {
            return Err(std::io::Error::other("symlink in the Nexora pack"));
        }
        let path = stage.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = fs::File::create(&path)?;
        std::io::copy(&mut entry, &mut out)?;
        count += 1;
    }
    if count == 0 || !stage.join("pack/pack.mcmeta").is_file() {
        let _ = fs::remove_dir_all(&stage);
        return Err(std::io::Error::other("Nexora: no pack in the archive"));
    }
    let _ = fs::remove_dir_all(into_dir);
    fs::rename(&stage, into_dir)?;
    Ok(())
}

/// Where the launcher unpacked the pack, for [`crate::nexora::set_assets_dir`].
pub fn unpacked_dir(home: &Path) -> PathBuf {
    home.join("nexora")
}
