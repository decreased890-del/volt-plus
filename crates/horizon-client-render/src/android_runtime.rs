//! Android renderer and platform policy.
#[path = "graphics_startup.rs"]
pub mod graphics_startup;
use crate::android_gamepad::{Devices, InputMode};
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "android")]
static CACHE_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
#[cfg(target_os = "android")]
pub fn configure_cache_dir(path: std::path::PathBuf) {
    let _ = CACHE_DIR.set(path);
}
#[cfg(target_os = "android")]
pub(crate) fn cache_dir() -> Option<&'static std::path::Path> {
    CACHE_DIR.get().map(std::path::PathBuf::as_path)
}
static INPUT_MODE: std::sync::Mutex<(InputMode, InputMode)> =
    std::sync::Mutex::new((InputMode::Auto, InputMode::Touch));
static GAMEPADS: std::sync::LazyLock<std::sync::Mutex<Devices>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(Devices::default()));
pub fn input_mode() -> InputMode {
    INPUT_MODE.lock().unwrap().0
}
pub fn active_input() -> InputMode {
    INPUT_MODE.lock().unwrap().1
}
pub fn configure_input(mode: InputMode) {
    let mut input = INPUT_MODE.lock().unwrap();
    if input.0 != mode {
        *input = (
            mode,
            if mode == InputMode::Auto {
                InputMode::Touch
            } else {
                mode
            },
        );
        clear_gamepads();
        clear_keypad();
    }
}
pub fn note_input(kind: InputMode) -> bool {
    let mut input = INPUT_MODE.lock().unwrap();
    if input.0 != InputMode::Auto && input.0 != kind {
        return false;
    }
    if input.1 == InputMode::Controller && kind != InputMode::Controller {
        clear_gamepads();
    }
    input.1 = kind;
    true
}
pub fn gamepad_event(id: i32, event: &winit::event::DeviceEvent) -> bool {
    use winit::event::{DeviceEvent, ElementState};
    let activity = {
        let mut devices = GAMEPADS.lock().unwrap();
        match *event {
            DeviceEvent::Motion { axis, value } => devices.axis(id, axis, value),
            DeviceEvent::Button { button, state } => {
                devices.key(id, button, state == ElementState::Pressed)
            }
            DeviceEvent::Removed => {
                devices.clear();
                false
            }
            _ => return false,
        }
    };
    if activity {
        note_input(InputMode::Controller);
    }
    true
}
pub fn retain_gamepads(ids: &[i32]) {
    GAMEPADS.lock().unwrap().retain(ids);
}
pub fn clear_gamepads() {
    GAMEPADS.lock().unwrap().clear();
}
pub fn active_gamepad_id() -> Option<i32> {
    (active_input() == InputMode::Controller)
        .then(|| GAMEPADS.lock().unwrap().active_id())
        .flatten()
}
pub fn gamepad_state() -> crate::gamepad::PadState {
    if active_input() == InputMode::Controller {
        GAMEPADS.lock().unwrap().poll()
    } else {
        crate::gamepad::PadState::default()
    }
}
static ATLAS_LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(16384);
/// The launcher opens the adapter before the resource worker builds the game atlas.
pub fn configure_atlas_limit(limit: u32) {
    ATLAS_LIMIT.store(limit, Ordering::Relaxed);
}
pub fn atlas_limit() -> u32 {
    ATLAS_LIMIT.load(Ordering::Relaxed)
}
// Zero preserves the engine's automatic/manual worker selection.
static WORKER_LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn configure_worker_limit(limit: u32) {
    WORKER_LIMIT.store(effective_worker_limit(limit, is_low_ram_android()), Ordering::Relaxed);
}
fn effective_worker_limit(limit: u32, low_memory: bool) -> u32 {
    if low_memory {
        // Keep room for Android's UI, the render thread and the integrated server while
        // generation/meshing jobs allocate temporary chunk data. A user-set larger value
        // must not defeat this process-wide safety ceiling on small-memory phones.
        if limit == 0 {
            2
        } else {
            limit.min(2)
        }
    } else {
        limit.min(64)
    }
}
pub fn limit_workers(requested: usize) -> usize {
    worker_limit(requested, WORKER_LIMIT.load(Ordering::Relaxed))
}
fn worker_limit(requested: usize, limit: u32) -> usize {
    if limit == 0 {
        requested.max(1)
    } else {
        requested.max(1).min(limit as usize)
    }
}
#[cfg(test)]
mod worker_limit_tests {
    #[test]
    fn ceiling_never_increases_the_existing_pool() {
        assert_eq!(super::worker_limit(6, 0), 6);
        assert_eq!(super::worker_limit(6, 2), 2);
        assert_eq!(super::worker_limit(2, 6), 2);
        assert_eq!(super::worker_limit(0, 0), 1);
    }

    #[test]
    fn low_memory_phones_always_use_at_most_two_chunk_workers() {
        assert_eq!(super::effective_worker_limit(0, true), 2);
        assert_eq!(super::effective_worker_limit(1, true), 1);
        assert_eq!(super::effective_worker_limit(4, true), 2);
        assert_eq!(super::effective_worker_limit(0, false), 0);
        assert_eq!(super::effective_worker_limit(80, false), 64);
    }
}
static GPU_BATCHING: AtomicBool = AtomicBool::new(false);
static KEYPAD_ENABLED: AtomicBool = AtomicBool::new(false);
static KEYPAD: std::sync::LazyLock<std::sync::Mutex<crate::keypad::Keypad>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(crate::keypad::Keypad::default()));
pub fn configure_keypad_settings(settings: &crate::keypad::Settings) {
    KEYPAD.lock().unwrap().configure(settings);
    KEYPAD_ENABLED.store(settings.enabled, Ordering::Relaxed);
}
pub fn configure_keypad(enabled: bool) {
    KEYPAD_ENABLED.store(enabled, Ordering::Relaxed);
    clear_keypad();
}
pub fn keypad_enabled() -> bool {
    KEYPAD_ENABLED.load(Ordering::Relaxed)
}
pub fn keypad_key(key: winit::keyboard::KeyCode, down: bool) -> bool {
    keypad_enabled()
        && KEYPAD
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .key(key, down)
}
pub fn clear_keypad() {
    KEYPAD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}
pub fn keypad_state() -> crate::gamepad::PadState {
    KEYPAD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .poll()
}
static OPEN_GL: AtomicBool = AtomicBool::new(false);
static PREFER_VULKAN: AtomicBool = AtomicBool::new(false);
pub fn configure_graphics(open_gl: bool) {
    OPEN_GL.store(open_gl, Ordering::Relaxed);
    PREFER_VULKAN.store(!open_gl, Ordering::Relaxed);
}
pub fn set_prefer_vulkan(prefer: bool) {
    PREFER_VULKAN.store(prefer, Ordering::Relaxed);
    if prefer {
        OPEN_GL.store(false, Ordering::Relaxed);
    }
}
pub fn graphics_api() -> crate::graphics::GraphicsApi {
    if OPEN_GL.load(Ordering::Relaxed) {
        crate::graphics::GraphicsApi::OpenGl
    } else if PREFER_VULKAN.load(Ordering::Relaxed) {
        crate::graphics::GraphicsApi::Vulkan
    } else {
        // Prefer Vulkan, but preserve the same GLES fallback as the launcher
        // when the device has no Vulkan adapter (notably older ARMv7 GPUs).
        crate::graphics::GraphicsApi::Auto
    }
}
static SHADER_COMPAT: AtomicBool = AtomicBool::new(true);
/// Mobile Shader Compatibility: render shader packs through the safe built-in
/// fallback on Android instead of installing an untested pipeline. A pack that
/// cannot compile on the device must never take the game down with it.
pub fn configure_shader_compat(enabled: bool) {
    SHADER_COMPAT.store(enabled, Ordering::Relaxed);
}
pub fn shader_compat() -> bool {
    SHADER_COMPAT.load(Ordering::Relaxed)
}
pub fn configure_gpu(batching: bool) {
    GPU_BATCHING.store(batching, Ordering::Relaxed);
}
pub fn gpu_batching() -> bool {
    GPU_BATCHING.load(Ordering::Relaxed)
}
pub fn compatibility() -> bool {
    cfg!(target_os = "android") && !GPU_BATCHING.load(Ordering::Relaxed)
}

pub use crate::clipboard::{ClipboardHooks, clipboard_get, clipboard_set, install_clipboard};

static RETURN_TO_LAUNCHER: AtomicBool = AtomicBool::new(false);
pub fn return_to_launcher() {
    RETURN_TO_LAUNCHER.store(true, Ordering::Release);
}
pub fn take_launcher_return() -> bool {
    RETURN_TO_LAUNCHER.swap(false, Ordering::AcqRel)
}

/// The game ended with an error (or a panic the launcher caught), not with the player
/// leaving: its run did not return normally, so the launcher keeps a shader-launch marker
/// instead of clearing it, and a pack still inside its first frames is blamed as it is for
/// a process the driver killed.
static GAME_ENDED_BADLY: AtomicBool = AtomicBool::new(false);
pub fn note_game_ended_badly() {
    GAME_ENDED_BADLY.store(true, Ordering::Release);
}
pub fn game_ended_badly() -> bool {
    GAME_ENDED_BADLY.load(Ordering::Acquire)
}
pub fn take_game_ended_badly() -> bool {
    GAME_ENDED_BADLY.swap(false, Ordering::AcqRel)
}

static RECORD_FRAME_HOOK: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();
pub fn install_record_frame_hook(hook: fn()) {
    let _ = RECORD_FRAME_HOOK.set(hook);
}
pub fn note_record_frame() {
    if let Some(hook) = RECORD_FRAME_HOOK.get() {
        hook();
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;
    #[test]
    fn explicit_modes_reject_other_devices_and_auto_follows_activity() {
        configure_input(InputMode::Touch);
        assert!(!note_input(InputMode::Controller));
        assert_eq!(active_input(), InputMode::Touch);
        gamepad_event(
            2,
            &winit::event::DeviceEvent::Button {
                button: 96,
                state: winit::event::ElementState::Pressed,
            },
        );
        assert_eq!(gamepad_state(), crate::gamepad::PadState::default());
        configure_input(InputMode::Controller);
        assert!(!note_input(InputMode::Touch));
        configure_input(InputMode::Auto);
        assert!(note_input(InputMode::KeyboardMouse));
        assert_eq!(active_input(), InputMode::KeyboardMouse);
        gamepad_event(
            2,
            &winit::event::DeviceEvent::Motion {
                axis: 0,
                value: 0.05,
            },
        );
        assert_eq!(active_input(), InputMode::KeyboardMouse);
        gamepad_event(
            2,
            &winit::event::DeviceEvent::Motion {
                axis: 0,
                value: 1.0,
            },
        );
        assert_eq!(active_input(), InputMode::Controller);
        assert!(note_input(InputMode::Touch));
        assert_eq!(gamepad_state(), crate::gamepad::PadState::default());
        clear_gamepads();
        configure_input(InputMode::Auto);
    }
}

// Disposable decoded-audio and empty mesh buffers only, not total RAM/VRAM.
static CACHE_BUDGET_MIB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn configure_cache_budget(mib: u32) {
    CACHE_BUDGET_MIB.store(mib.min(1024), Ordering::Relaxed);
}
pub fn cache_budget_overridden() -> bool {
    CACHE_BUDGET_MIB.load(Ordering::Relaxed) != 0
}
pub fn mesh_cache_budget() -> usize {
    cache_budgets(CACHE_BUDGET_MIB.load(Ordering::Relaxed)).0
}
pub fn sound_cache_budget() -> usize {
    cache_budgets(CACHE_BUDGET_MIB.load(Ordering::Relaxed)).1
}
/// Total physical RAM reported by `/proc/meminfo` in MiB (`0` when unknown on desktop/non-Android).
pub fn total_ram_mib() -> u64 {
    #[cfg(target_os = "android")]
    {
        static TOTAL_MIB: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        *TOTAL_MIB.get_or_init(|| {
            std::fs::read_to_string("/proc/meminfo")
                .ok()
                .and_then(|info| {
                    info.lines().find_map(|line| {
                        line.strip_prefix("MemTotal:")?
                            .split_whitespace()
                            .next()?
                            .parse::<u64>()
                            .ok()
                    })
                })
                .map_or(2048, |kib| kib / 1024)
        })
    }
    #[cfg(not(target_os = "android"))]
    {
        0
    }
}
/// Check if the device is an ultra-low-memory Android device (2 GB class phones, `<= 2600 MiB`).
pub fn is_ultra_low_ram_android() -> bool {
    let mib = total_ram_mib();
    mib > 0 && mib <= 2_600
}
/// Check if the device is a low-memory Android device (<= 6 GiB total RAM, e.g. 6 GB phones
/// reporting ~5.4–5.8 GiB in `/proc/meminfo`), where keeping swapchain, texture, and disposable
/// cache footprints lean avoids Android LMKD / unified-VRAM driver kills.
pub fn is_low_ram_android() -> bool {
    let mib = total_ram_mib();
    mib > 0 && mib <= 6_350
}

fn cache_budgets(mib: u32) -> (usize, usize) {
    let default_mib = if is_low_ram_android() { 48 } else { 80 };
    let bytes = if mib == 0 { default_mib } else { mib.min(1024) } as usize * (1 << 20);
    (bytes / 5, bytes - bytes / 5)
}
#[cfg(test)]
mod cache_budget_tests {
    #[test]
    fn default_preserves_existing_sizes_and_custom_total_is_bounded() {
        assert_eq!(super::cache_budgets(0), (16 << 20, 64 << 20));
        for mib in [1, 16, 32, 64, 128, 1024] {
            let (mesh, sound) = super::cache_budgets(mib);
            assert_eq!(mesh + sound, mib as usize * (1 << 20));
        }
    }
}
