//! In-app GitHub release update detection and trusted browser update handoff for Android.
use serde_json::Value;
use std::{
    net::ToSocketAddrs,
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub const CURRENT_VERSION: &str = "1.2.4";
pub const REPO: &str = "decreased890-del/volt-plus";
pub const OWNER_GITHUB_URL: &str = "https://github.com/decreased890-del";
pub const WEBSITE_DOWNLOADS_URL: &str = "https://decreased890-del.github.io/volt-plus/#downloads";
pub const WEBSITE_MANIFEST_URL: &str = "https://decreased890-del.github.io/volt-plus/latest-release.json";

#[derive(Clone, Debug, PartialEq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag_name: String,
    pub title: String,
    pub changelog: String,
    pub download_url: Option<String>,
    pub asset_name: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    Available(ReleaseInfo),
    Downloading {
        progress: f32,
        downloaded: u64,
        total: u64,
    },
    Downloaded {
        path: PathBuf,
        version: String,
    },
    Error(String),
    Dismissed,
}

static HOME_DIR: OnceLock<PathBuf> = OnceLock::new();
static CACHED_PACKAGE_NAME: OnceLock<String> = OnceLock::new();
static CACHED_VERSION_NAME: OnceLock<String> = OnceLock::new();
static CACHED_DEVICE_ABIS: OnceLock<Vec<String>> = OnceLock::new();
static LAST_PERSISTED_VERSION: Mutex<String> = Mutex::new(String::new());
static STATUS: Mutex<Option<UpdateStatus>> = Mutex::new(None);
static LAST_INFO: Mutex<Option<ReleaseInfo>> = Mutex::new(None);
static CHECKING: AtomicBool = AtomicBool::new(false);
static AUTO_CHECK_STARTED: AtomicBool = AtomicBool::new(false);
static AUTO_PROMPT_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_CHECK_UP_TO_DATE: AtomicBool = AtomicBool::new(false);
/// Whether this build follows new releases. The frozen old Volt (1.1.4) turns
/// updates off entirely; the current build (1.2.4) keeps them on.
static UPDATES_ENABLED: AtomicBool = AtomicBool::new(true);

/// Enables or disables release updates for the selected Volt version.
pub fn set_updates_enabled(enabled: bool) {
    UPDATES_ENABLED.store(enabled, Ordering::SeqCst);
    if !enabled {
        // A frozen build must not keep a pending update prompt on screen.
        AUTO_PROMPT_ACTIVE.store(false, Ordering::SeqCst);
        // Drop the lock before `set_status` takes it again.
        let pending = {
            let status = STATUS.lock().unwrap_or_else(|e| e.into_inner());
            matches!(status.as_ref(), Some(UpdateStatus::Available(_)))
        };
        if pending {
            set_status(UpdateStatus::Idle);
        }
    }
}

/// Whether release updates are enabled for the selected Volt version.
pub fn updates_enabled() -> bool {
    UPDATES_ENABLED.load(Ordering::SeqCst)
}

struct PreferIpv4Resolver;
impl ureq::Resolver for PreferIpv4Resolver {
    fn resolve(&self, netloc: &str) -> std::io::Result<Vec<std::net::SocketAddr>> {
        let mut addrs: Vec<_> = netloc.to_socket_addrs()?.collect();
        // Many mobile networks hang on IPv6 AAAA records; try IPv4 addresses first.
        addrs.sort_by_key(|a| u8::from(!a.is_ipv4()));
        Ok(addrs)
    }
}

pub fn init_home(home: &Path) {
    let _ = HOME_DIR.set(home.to_path_buf());
    init_android_identity();
}

/// Captures Android `packageName`, `versionName`, and `Build.SUPPORTED_ABIS` while
/// running on the main thread (where thread-local `crate::APP` is bound) so background
/// `UpdateChecker` threads have accurate device identity.
pub fn init_android_identity() {
    #[cfg(target_os = "android")]
    {
        if CACHED_PACKAGE_NAME.get().is_none() {
            let found: Option<String> = crate::platform::with_context(|env, activity| {
                let obj = env
                    .call_method(activity, "getPackageName", "()Ljava/lang/String;", &[])?
                    .l()?;
                if obj.is_null() {
                    return Ok(String::new());
                }
                let s: jni::objects::JString<'_> = obj.into();
                Ok(String::from(env.get_string(&s)?))
            });
            if let Some(pkg) = found
                && !pkg.trim().is_empty()
            {
                let _ = CACHED_PACKAGE_NAME.set(pkg);
            }
        }
        if CACHED_VERSION_NAME.get().is_none() {
            let found: Option<String> = crate::platform::with_context(|env, activity| {
                let obj = env
                    .call_method(activity, "versionName", "()Ljava/lang/String;", &[])?
                    .l()?;
                if obj.is_null() {
                    return Ok(String::new());
                }
                let s: jni::objects::JString<'_> = obj.into();
                Ok(String::from(env.get_string(&s)?))
            });
            if let Some(v) = found
                && !v.trim().is_empty()
            {
                let _ = CACHED_VERSION_NAME.set(v);
            }
        }
        if CACHED_DEVICE_ABIS.get().is_none() {
            let found: Option<Vec<String>> = crate::platform::with_context(|env, _activity| {
                let build_cls = env.find_class("android/os/Build")?;
                let abis_obj = env
                    .get_static_field(&build_cls, "SUPPORTED_ABIS", "[Ljava/lang/String;")?
                    .l()?;
                if abis_obj.is_null() {
                    return Ok(Vec::new());
                }
                let arr: jni::objects::JObjectArray<'_> = abis_obj.into();
                let len = env.get_array_length(&arr)?;
                let mut out = Vec::with_capacity(len.max(0) as usize);
                for i in 0..len {
                    let elem = env.get_object_array_element(&arr, i)?;
                    if !elem.is_null() {
                        let s: jni::objects::JString<'_> = elem.into();
                        if let Ok(java_str) = env.get_string(&s) {
                            out.push(String::from(java_str).to_ascii_lowercase());
                        }
                    }
                }
                Ok(out)
            });
            if let Some(abis) = found
                && !abis.is_empty()
            {
                let _ = CACHED_DEVICE_ABIS.set(abis);
            }
        }
    }
}

fn seen_version_file() -> Option<PathBuf> {
    HOME_DIR
        .get()
        .map(|h| h.join("updater-seen-version.txt"))
}

fn is_version_seen(version: &str) -> bool {
    let clean = version.trim();
    if clean.is_empty() {
        return false;
    }
    let Some(file) = seen_version_file() else {
        return false;
    };
    std::fs::read_to_string(file)
        .map(|s| s.trim() == clean)
        .unwrap_or(false)
}

fn persist_seen_version(version: &str) {
    let clean = version.trim();
    if clean.is_empty() {
        return;
    }
    {
        let mut last = LAST_PERSISTED_VERSION.lock().unwrap_or_else(|e| e.into_inner());
        if *last == clean {
            return;
        }
        *last = clean.to_owned();
    }
    if let Some(file) = seen_version_file() {
        if let Some(parent) = file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(file, clean);
    }
}

pub fn should_auto_prompt() -> bool {
    AUTO_PROMPT_ACTIVE.load(Ordering::Relaxed)
}

pub fn mark_auto_prompt_shown() {
    if let Some(info) = last_release_info() {
        persist_seen_version(&info.version);
    }
}

pub fn last_check_up_to_date() -> bool {
    LAST_CHECK_UP_TO_DATE.load(Ordering::Relaxed)
}

pub fn last_downloaded_path() -> Option<PathBuf> {
    None
}

pub fn get_status() -> UpdateStatus {
    STATUS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or(UpdateStatus::Idle)
}

pub fn last_release_info() -> Option<ReleaseInfo> {
    LAST_INFO
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub fn set_status(new_status: UpdateStatus) {
    if let UpdateStatus::Available(ref info) = new_status {
        *LAST_INFO.lock().unwrap_or_else(|e| e.into_inner()) = Some(info.clone());
    }
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = Some(new_status);
}

pub fn dismiss() {
    AUTO_PROMPT_ACTIVE.store(false, Ordering::Relaxed);
    if let Some(info) = last_release_info() {
        persist_seen_version(&info.version);
    }
    set_status(UpdateStatus::Dismissed);
}

/// Returns the installed Android `packageName` (`vp.net.voltplus` or `vp.net.voltplus.debug`).
pub fn installed_package_name() -> String {
    if let Some(pkg) = CACHED_PACKAGE_NAME.get() {
        return pkg.clone();
    }
    init_android_identity();
    if let Some(pkg) = CACHED_PACKAGE_NAME.get() {
        return pkg.clone();
    }
    "vp.net.voltplus".to_owned()
}

/// Returns the installed APK's `versionName` via Android's PackageManager, falling back to `CURRENT_VERSION`.
pub fn installed_version_name() -> String {
    if let Some(v) = CACHED_VERSION_NAME.get() {
        return v.clone();
    }
    init_android_identity();
    if let Some(v) = CACHED_VERSION_NAME.get() {
        return v.clone();
    }
    CURRENT_VERSION.to_owned()
}

/// Parses version string into numeric tuple (major, minor, patch, prerelease).
pub fn parse_version(raw: &str) -> (u32, u32, u32, u32) {
    let clean = raw.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split(&['.', '-', '+'][..]);
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let build = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch, build)
}

/// Returns true if `remote` is strictly higher than `current`.
pub fn is_newer_version(remote: &str, current: &str) -> bool {
    let current_base = if (current.contains("-debug.") || current.contains("-dev."))
        && !remote.contains("-debug.")
        && !remote.contains("-dev.")
    {
        current.split('-').next().unwrap_or(current)
    } else {
        current
    };
    parse_version(remote) > parse_version(current_base)
}

/// Queries Android's `Build.SUPPORTED_ABIS` via JNI, falling back to compile-time `target_arch`.
fn device_abis() -> Vec<String> {
    if let Some(abis) = CACHED_DEVICE_ABIS.get() {
        return abis.clone();
    }
    init_android_identity();
    if let Some(abis) = CACHED_DEVICE_ABIS.get() {
        return abis.clone();
    }
    if cfg!(target_arch = "aarch64") {
        vec!["arm64-v8a".into(), "armeabi-v7a".into()]
    } else if cfg!(target_arch = "arm") {
        vec!["armeabi-v7a".into()]
    } else if cfg!(target_arch = "x86_64") {
        vec!["x86_64".into(), "x86".into()]
    } else if cfg!(target_arch = "x86") {
        vec!["x86".into()]
    } else {
        vec!["universal".into()]
    }
}

/// Scores a release `.apk` asset filename against the current device's supported ABIs.
/// Returns `0` for any APK targeting an incompatible ABI so wrong-ABI APKs are never offered.
pub fn score_apk_for_abis(asset_name: &str, abis: &[String]) -> u32 {
    score_apk_for_abis_and_pkg(asset_name, abis, false)
}

fn score_apk_for_abis_and_pkg(asset_name: &str, abis: &[String], is_debug_pkg: bool) -> u32 {
    let lower = asset_name.to_ascii_lowercase();
    if !lower.ends_with(".apk") {
        return 0;
    }
    let asset_is_debug = lower.contains("-debug") || lower.contains(".debug") || lower.contains("_debug");
    if is_debug_pkg != asset_is_debug {
        return 0;
    }
    let has_arm64 = lower.contains("arm64-v8a") || lower.contains("arm64") || lower.contains("aarch64");
    let has_armv7 = lower.contains("armeabi-v7a") || lower.contains("armv7") || lower.contains("armeabi");
    let has_x86_64 = lower.contains("x86_64") || lower.contains("amd64");
    let has_x86 = !has_x86_64 && (lower.contains("-x86") || lower.contains("_x86") || lower.contains(".x86"));
    let is_universal = lower.contains("universal");
    let has_any_abi = has_arm64 || has_armv7 || has_x86_64 || has_x86;

    if is_universal {
        // Universal APK merges arm64-v8a + armeabi-v7a; preferred over a secondary ABI fallback,
        // while an exact primary ABI build (`100`) always wins.
        let arm_or_generic = abis.iter().any(|a| a.contains("arm")) || abis.iter().any(|a| a == "universal");
        return if arm_or_generic { 50 } else { 0 };
    }
    if !has_any_abi {
        return 10;
    }
    for (idx, abi) in abis.iter().enumerate() {
        let matched = match abi.as_str() {
            "arm64-v8a" | "aarch64" => has_arm64,
            "armeabi-v7a" | "armeabi" | "armv7" => has_armv7,
            "x86_64" | "amd64" => has_x86_64,
            "x86" | "i686" => has_x86,
            _ => false,
        };
        if matched {
            return if idx == 0 {
                100
            } else {
                30u32.saturating_sub((idx as u32) * 5)
            };
        }
    }
    0
}

fn parse_github_release_json(
    val: &Value,
    installed_ver: &str,
    abis: &[String],
    is_debug_pkg: bool,
) -> Option<ReleaseInfo> {
    if val["draft"].as_bool() == Some(true) || val["prerelease"].as_bool() == Some(true) {
        return None;
    }

    let tag = val["tag_name"].as_str().unwrap_or("").trim().to_owned();
    let name = val["name"].as_str().unwrap_or(&tag).trim().to_owned();
    let changelog = val["body"]
        .as_str()
        .unwrap_or("New release with improvements and fixes.")
        .trim()
        .to_owned();

    let remote_ver = tag.trim_start_matches('v').trim_start_matches('V');
    if remote_ver.is_empty() || !is_newer_version(remote_ver, installed_ver) {
        return None;
    }

    let mut download_url = None;
    let mut asset_name = String::new();
    let mut size_bytes = 0u64;

    if let Some(assets) = val["assets"].as_array() {
        let mut best_score = 0u32;
        for asset in assets {
            let a_name = asset["name"].as_str().unwrap_or("");
            let Some(a_url) = asset["browser_download_url"].as_str() else {
                continue;
            };
            if !a_url.starts_with(&format!("https://github.com/{REPO}/")) {
                continue;
            }
            let score = score_apk_for_abis_and_pkg(a_name, abis, is_debug_pkg);
            if score > best_score {
                best_score = score;
                asset_name = a_name.to_owned();
                download_url = Some(a_url.to_owned());
                size_bytes = asset["size"].as_u64().unwrap_or(0);
            }
        }
    }

    download_url.as_ref()?;
    Some(ReleaseInfo {
        version: remote_ver.to_owned(),
        tag_name: tag,
        title: name,
        changelog,
        download_url,
        asset_name,
        size_bytes,
    })
}

fn parse_pages_manifest_json(
    val: &Value,
    installed_ver: &str,
    abis: &[String],
    is_debug_pkg: bool,
) -> Option<ReleaseInfo> {
    if is_debug_pkg {
        return None;
    }
    if val["status"].as_str() != Some("ready") {
        return None;
    }
    let tag = val["tag_name"].as_str().unwrap_or("").trim().to_owned();
    let version = val["version"]
        .as_str()
        .unwrap_or(&tag)
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_owned();
    if tag.is_empty() || version.is_empty() || !is_newer_version(&version, installed_ver) {
        return None;
    }
    let title = val["name"].as_str().unwrap_or(&tag).trim().to_owned();
    let changelog = val["notes"]
        .as_str()
        .unwrap_or("New release available.")
        .trim()
        .to_owned();
    let assets_obj = val["assets"].as_object()?;
    let mut best_score = 0u32;
    let mut best_name = String::new();
    let mut best_size = 0u64;
    for (_key, entry) in assets_obj {
        let Some(filename) = entry["filename"].as_str() else {
            continue;
        };
        let score = score_apk_for_abis_and_pkg(filename, abis, is_debug_pkg);
        if score > best_score {
            best_score = score;
            best_name = filename.to_owned();
            best_size = entry["size_bytes"].as_u64().unwrap_or(0);
        }
    }
    if best_score == 0 || best_name.is_empty() {
        return None;
    }
    let download_url = format!("https://github.com/{REPO}/releases/download/{tag}/{best_name}");
    Some(ReleaseInfo {
        version,
        tag_name: tag,
        title,
        changelog,
        download_url: Some(download_url),
        asset_name: best_name,
        size_bytes: best_size,
    })
}

/// Fetches the latest published GitHub Release (never drafts or prereleases) and selects
/// the best ABI-compatible APK asset for the currently installed package identity.
/// Falls back to the Volt Plus Pages release manifest if GitHub API is rate-limited.
pub fn check_for_update() -> Result<Option<ReleaseInfo>, String> {
    let installed_ver = installed_version_name();
    let is_debug_pkg = installed_package_name().ends_with(".debug");
    let abis = device_abis();
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let agent = ureq::AgentBuilder::new()
        .resolver(PreferIpv4Resolver)
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(12))
        .build();
    match agent
        .get(&url)
        .set("User-Agent", &format!("VoltPlus-Android/{installed_ver}"))
        .set("Accept", "application/vnd.github.v3+json")
        .call()
    {
        Ok(resp) => {
            let val: Value = resp
                .into_json()
                .map_err(|e| format!("Invalid release JSON response: {e}"))?;
            Ok(parse_github_release_json(&val, &installed_ver, &abis, is_debug_pkg))
        }
        Err(api_err) => {
            if let Ok(pages_resp) = agent
                .get(WEBSITE_MANIFEST_URL)
                .set("User-Agent", &format!("VoltPlus-Android/{installed_ver}"))
                .call()
                && let Ok(val) = pages_resp.into_json::<Value>()
            {
                return Ok(parse_pages_manifest_json(
                    &val,
                    &installed_ver,
                    &abis,
                    is_debug_pkg,
                ));
            }
            match api_err {
                ureq::Error::Status(404, _) => Err("No published releases found yet.".to_owned()),
                other => Err(format!("Could not reach GitHub Releases: {other}")),
            }
        }
    }
}

/// Automatic startup/in-game check: runs at most once per process and only raises
/// the auto-popup once per remote release version.
pub fn check_in_background() {
    if !updates_enabled() {
        return;
    }
    init_android_identity();
    if AUTO_CHECK_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    run_check(true);
}

/// Manual check from Settings -> About: always queries GitHub and surfaces the
/// result inline without triggering an unexpected popup.
pub fn check_manual_in_background() {
    if !updates_enabled() {
        set_status(UpdateStatus::Idle);
        return;
    }
    init_android_identity();
    run_check(false);
}

fn run_check(auto_prompt: bool) {
    if CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    if !auto_prompt {
        LAST_CHECK_UP_TO_DATE.store(false, Ordering::Relaxed);
        set_status(UpdateStatus::Checking);
    }
    std::thread::Builder::new()
        .name("UpdateChecker".into())
        .spawn(move || {
            match check_for_update() {
                Ok(Some(info)) => {
                    log::info!("New update available: {}", info.version);
                    LAST_CHECK_UP_TO_DATE.store(false, Ordering::Relaxed);
                    let already_seen = is_version_seen(&info.version);
                    if auto_prompt && !already_seen {
                        AUTO_PROMPT_ACTIVE.store(true, Ordering::Relaxed);
                    }
                    set_status(UpdateStatus::Available(info));
                }
                Ok(None) => {
                    log::info!("Volt Plus is up to date ({})", installed_version_name());
                    *LAST_INFO.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    AUTO_PROMPT_ACTIVE.store(false, Ordering::Relaxed);
                    if !auto_prompt {
                        LAST_CHECK_UP_TO_DATE.store(true, Ordering::Relaxed);
                    }
                    set_status(UpdateStatus::Idle);
                }
                Err(err) => {
                    log::warn!("Update check failed: {err}");
                    if !auto_prompt {
                        set_status(UpdateStatus::Error(err));
                    }
                }
            }
            CHECKING.store(false, Ordering::SeqCst);
        })
        .ok();
}

fn open_trusted_update_url(url: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        let opened: Option<bool> = crate::platform::with_context(|env, activity| {
            let j_url = env.new_string(url)?;
            let cls = env.get_object_class(activity)?;
            let val = env.call_static_method(
                &cls,
                "openUpdateUrl",
                "(Landroid/content/Context;Ljava/lang/String;)Z",
                &[
                    jni::objects::JValue::Object(activity),
                    jni::objects::JValue::Object(&j_url.into()),
                ],
            )?;
            Ok(val.z().unwrap_or(false))
        });
        opened.unwrap_or(false)
    }
    #[cfg(not(target_os = "android"))]
    {
        log::info!("Would open trusted update URL: {url}");
        true
    }
}

/// Hands off the update to the user's browser on the official GitHub Release or
/// Volt Plus website so the app itself never requests `REQUEST_INSTALL_PACKAGES`.
pub fn download_and_install_in_background(info: ReleaseInfo, home: PathBuf) {
    init_home(&home);
    persist_seen_version(&info.version);

    let url = info
        .download_url
        .clone()
        .filter(|u| {
            u.starts_with(&format!("https://github.com/{REPO}/"))
                || u.starts_with("https://decreased890-del.github.io/volt-plus/")
        })
        .unwrap_or_else(|| WEBSITE_DOWNLOADS_URL.to_owned());

    if open_trusted_update_url(&url) {
        AUTO_PROMPT_ACTIVE.store(false, Ordering::Relaxed);
        *LAST_INFO.lock().unwrap_or_else(|e| e.into_inner()) = Some(info);
        set_status(UpdateStatus::Dismissed);
    } else {
        set_status(UpdateStatus::Error(
            "Could not open browser for update. Visit decreased890-del.github.io/volt-plus".into(),
        ));
    }
}

/// Re-opens the official update URL when an already-seen release action is triggered.
pub fn trigger_install(_apk_path: &Path) {
    let url = last_release_info()
        .and_then(|info| info.download_url)
        .filter(|u| {
            u.starts_with(&format!("https://github.com/{REPO}/"))
                || u.starts_with("https://decreased890-del.github.io/volt-plus/")
        })
        .unwrap_or_else(|| WEBSITE_DOWNLOADS_URL.to_owned());

    if open_trusted_update_url(&url) {
        AUTO_PROMPT_ACTIVE.store(false, Ordering::Relaxed);
        set_status(UpdateStatus::Dismissed);
    } else {
        set_status(UpdateStatus::Error(
            "Could not open browser for update. Visit decreased890-del.github.io/volt-plus".into(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parsing_and_comparison() {
        assert_eq!(parse_version("1.0"), (1, 0, 0, 0));
        assert_eq!(parse_version("1.0.0"), (1, 0, 0, 0));
        assert_eq!(parse_version("v1.0.1"), (1, 0, 1, 0));
        assert_eq!(parse_version("1.2.3-dev.4"), (1, 2, 3, 4));

        assert!(is_newer_version("1.0.1", "1.0"));
        assert!(is_newer_version("v1.1.0", "1.0.0"));
        assert!(is_newer_version("2.0.0", "1.9.9"));
        assert!(is_newer_version("1.0.1", "1.0-debug.66.734d3d5"));
        assert!(!is_newer_version("1.0", "1.0-debug.66.734d3d5"));
        assert!(!is_newer_version("1.0.0", "1.0.0"));
        assert!(!is_newer_version("0.9.9", "1.0.0"));
    }

    #[test]
    fn abi_and_package_matching_rejects_mismatched_builds() {
        let abis = vec!["arm64-v8a".to_owned(), "armeabi-v7a".to_owned()];
        assert_eq!(score_apk_for_abis_and_pkg("Volt-Plus.245.abc-arm64-v8a.apk", &abis, false), 100);
        assert_eq!(score_apk_for_abis_and_pkg("Volt-Plus-Debug.66.abc-arm64-v8a.apk", &abis, false), 0);
        assert_eq!(score_apk_for_abis_and_pkg("Volt-Plus-Debug.66.abc-arm64-v8a.apk", &abis, true), 100);
        assert_eq!(score_apk_for_abis_and_pkg("Volt-Plus.245.abc-arm64-v8a.apk", &abis, true), 0);
    }

    #[test]
    fn pages_manifest_fallback_selects_matching_release_apk() {
        let abis = vec!["arm64-v8a".to_owned(), "armeabi-v7a".to_owned()];
        let val = serde_json::json!({
            "status": "ready",
            "tag_name": "v1.2",
            "version": "1.2",
            "name": "Volt Launcher Plus 1.2",
            "notes": "Bug fixes",
            "assets": {
                "arm64": { "filename": "Volt-Plus-arm64-v8a.apk", "size_bytes": 59_000_000 },
                "armv7": { "filename": "Volt-Plus-armeabi-v7a.apk", "size_bytes": 54_000_000 },
                "universal": { "filename": "Volt-Plus-universal.apk", "size_bytes": 99_000_000 }
            }
        });
        let info = parse_pages_manifest_json(&val, "1.0", &abis, false).expect("release parsed");
        assert_eq!(info.version, "1.2");
        assert_eq!(info.asset_name, "Volt-Plus-arm64-v8a.apk");
        assert_eq!(
            info.download_url.as_deref(),
            Some("https://github.com/decreased890-del/volt-plus/releases/download/v1.2/Volt-Plus-arm64-v8a.apk")
        );
        assert!(parse_pages_manifest_json(&val, "1.2", &abis, false).is_none());
        assert!(parse_pages_manifest_json(&val, "1.0", &abis, true).is_none());
    }
}
