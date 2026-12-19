//! Recovery for a process interrupted before its first Vulkan frame completes.
use std::{
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};
static HOME: OnceLock<PathBuf> = OnceLock::new();
static FILE: Mutex<()> = Mutex::new(());
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
const MARKER: &str = "vulkan-startup.pending";
const STRIKES: &str = "vulkan-startup.strikes";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryAction {
    None,
    VulkanCompatibility,
    OpenGlFallback,
}

pub fn configure(home: PathBuf) {
    let _ = HOME.set(home);
}
pub fn recover(home: &Path) -> bool {
    recover_action(home) != RecoveryAction::None
}
pub fn recover_action(home: &Path) -> RecoveryAction {
    let _lock = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let path = home.join(MARKER);
    let pending = path.is_file();
    if pending {
        let _ = std::fs::remove_file(path);
        let strikes_path = home.join(STRIKES);
        let strikes = std::fs::read_to_string(&strikes_path)
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0)
            .saturating_add(1);
        let _ = std::fs::write(&strikes_path, strikes.to_string());
        if strikes >= 2 {
            RecoveryAction::OpenGlFallback
        } else {
            RecoveryAction::VulkanCompatibility
        }
    } else {
        RecoveryAction::None
    }
}
pub struct Startup {
    path: PathBuf,
    strikes_path: PathBuf,
    token: String,
}
impl Startup {
    fn at(home: &Path) -> Option<Self> {
        let _lock = FILE.lock().unwrap_or_else(|e| e.into_inner());
        let path = home.join(MARKER);
        let strikes_path = home.join(STRIKES);
        let token = format!(
            "{}:{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        );
        std::fs::write(&path, &token).ok()?;
        Some(Self {
            path,
            strikes_path,
            token,
        })
    }
    pub fn complete(self) {
        let _lock = FILE.lock().unwrap_or_else(|e| e.into_inner());
        // A late completion from the loading renderer cannot clear a newer renderer's marker.
        if std::fs::read_to_string(&self.path).ok().as_deref() == Some(self.token.as_str()) {
            let _ = std::fs::remove_file(self.path);
            let _ = std::fs::remove_file(self.strikes_path);
        }
    }
}
pub fn begin() -> Option<Startup> {
    Startup::at(HOME.get()?)
}
pub fn clear(home: &Path) {
    let _lock = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let _ = std::fs::remove_file(home.join(MARKER));
    let _ = std::fs::remove_file(home.join(STRIKES));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_latest_completed_renderer_clears_recovery() {
        let home = std::env::temp_dir().join(format!("horizon-gpu-startup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let old = Startup::at(&home).unwrap();
        let new = Startup::at(&home).unwrap();
        old.complete();
        assert!(home.join(MARKER).is_file());
        new.complete();
        assert_eq!(recover_action(&home), RecoveryAction::None);

        // 1st interrupted Vulkan startup -> compatibility; 2nd consecutive -> OpenGL fallback.
        let _first = Startup::at(&home).unwrap();
        assert_eq!(recover_action(&home), RecoveryAction::VulkanCompatibility);
        assert_eq!(recover_action(&home), RecoveryAction::None);
        let _second = Startup::at(&home).unwrap();
        assert_eq!(recover_action(&home), RecoveryAction::OpenGlFallback);

        // Successful startup clears both marker and consecutive strike counter.
        let ok = Startup::at(&home).unwrap();
        ok.complete();
        assert!(!home.join(STRIKES).is_file());
        assert_eq!(recover_action(&home), RecoveryAction::None);
        std::fs::remove_dir_all(home).unwrap();
    }
}
