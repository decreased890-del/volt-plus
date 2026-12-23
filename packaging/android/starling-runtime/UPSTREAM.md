# Bundled Starling v0.9.3

The game base is the **official v0.9.3 APK** (with `libsunrise_android.so` rebuilt from pinned v0.9.3 source):
https://github.com/starling-client/starling/releases/tag/v0.9.3

`tools/fetch_starling_apk.py` pins the filename, byte size and GitHub release
SHA-256 digest for all four ABIs (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`).
It replaces all previously staged game libraries and assets while preserving
Volt Plus's `libhorizon_android.so` and launcher-owned assets. The official
release APK's assets and Java/GPU helper libraries (`libstarling_java*.so`,
`libc++_shared.so`, `libadrenotools*.so` on `arm64-v8a`) are kept, while
`libsunrise_android.so` is replaced with the matching pinned v0.9.3 source build
from `tools/volt_engine_ui.py` (`packaging/android/engine-ui/volt-ui.patch`).
Because the replacement engine is statically linked with upstream's emulated-TLS
and `build-std` flags, hashed stock Rust dylibs and `libemutls.so` are removed,
runtime symbols and 16 KB `LOAD` alignment are checked before packaging, private
debug symbols are stored under `.local/android/native-symbols/sunrise/<abi>`,
and a distinct `SUNRISE_GAME_BUILD_ID` prevents loading stock native mods.

The matching upstream Android host comes from release commit
`e8f7d1528fd3384287110e52b62f770e0bae0df6` (MIT). Resources match the tag (two
XML files have normalized line endings), and generated `starling-colors.xml`
supplies existing Gradle resource references. The manifest keeps the Gradle
placeholders and separate `:rust` process needed by Volt Plus. It carries
v0.9.3's own host changes: JSON touch-layout import in the open and share
filters, `StarlingActivity.preferRefreshRate` (the engine calls it over JNI),
the rotation sensor made only when it is used, and `LauncherActivity`'s
`ActivityManager` check that the old game process has ended.

Reviewed Volt Plus host integration differences from stock v0.9.3:

- **Direct-game launch routing** (`StarlingActivity.java`, `LauncherActivity.java`,
  `DiagnosticsActivity.java`): `EXTRA_GAME_FOLDER` anchors Starling's startup
  bootstrap root to `getFilesDir()` (never falling back to shared storage on
  restarts, retries, file-open intents or task restoration). `StarlingActivity`
  clears `launcher-open` and ensures `launcher-play` exists before native startup
  so `ha_launcher::start()` enters `Start::Game` directly instead of Starling's
  built-in launcher dashboard. When Starling's in-game "Launcher" button writes
  `launcher-open` and restarts via `LauncherActivity`, `LauncherActivity` routes
  back to `dev.horizon.android.HorizonActivity` once the old `:rust` process exits.
- **Player/profile directory alignment** (`GameFolder.java`,
  `GameFolderProvider.java`, `StarlingActivity.java`): the launcher passes its
  private bootstrap storage root and actual player/profile directory separately.
  An atomically written private `.volt-player-folder` marker keeps the system
  `DocumentsProvider` and in-game Open Folder on the same player directory
  without migrating or deleting worlds, while retaining the restricted
  player-file allowlist (including controls and skin selections; accounts,
  sessions and bootstrap resources stay private).
- **Consent-based screen recording** (`GameRecording.java`,
  `GameRecordingService.java`, `StarlingActivity.java`, `AndroidManifest.xml`):
  Volt Plus's existing original `MediaProjection` capture overlay and foreground
  service.
- **Dual-engine Compile v2 native-mod runtime** (`StarlingActivity.java`,
  `NativeMods.java`): on `arm64-v8a`, `tools/android_build.py` preserves the
  pinned stock v0.9.3 dynamic entry library as `libsunrise_stock.so` alongside
  its unmodified Rust dylibs (`libemutls.so`, `libsunrise_mod_host*.so`,
  `lib*-<hash>.so`). By default `StarlingActivity` runs Volt Plus's static
  patched `libsunrise_android.so` (setting `VOLT_STOCK_RUNTIME=1` so the store
  compiler targets v0.9.3 commit `e8f7d1528fd3384287110e52b62f770e0bae0df6`).
  When `files/native-libs/native-mods.json` lists active libraries for that
  commit (guarded by the existing 2-try `files/native/starts` crash-loop
  counter), `StarlingActivity` loads `libsunrise_stock.so` with
  `STARLING_GAME_LIBRARY` and `VOLT_STOCK_RUNTIME_ACTIVE=1` (keeping
  `modBuild = null`), and the patched `android.rs::on_create` clears both
  environment variables before handing over to `ANativeActivity_onCreate`.
  Turning native mods off returns the next launch to Volt Plus's patched UI.

The legacy `starling-engine/` source snapshot is not built or bundled (and is no
longer a workflow trigger for Android debug builds).
