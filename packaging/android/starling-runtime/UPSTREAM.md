# Bundled Starling v0.9.1

The game base is the **official v0.9.1 APK** (with `libsunrise_android.so` rebuilt from pinned v0.9.1 source):
https://github.com/starling-client/starling/releases/tag/v0.9.1

`tools/fetch_starling_apk.py` pins the filename, byte size and GitHub release
SHA-256 digest for all four ABIs (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`).
It replaces all previously staged game libraries and assets while preserving
Volt Plus's `libhorizon_android.so` and launcher-owned assets. The official
release APK's assets and Java/GPU helper libraries (`libstarling_java*.so`,
`libc++_shared.so`, `libadrenotools*.so` on `arm64-v8a`) are kept, while
`libsunrise_android.so` is replaced with the matching pinned v0.9.1 source build
from `tools/volt_engine_ui.py` (`packaging/android/engine-ui/volt-ui.patch`).
Because the replacement engine is statically linked with upstream's emulated-TLS
and `build-std` flags, hashed stock Rust dylibs and `libemutls.so` are removed,
runtime symbols and 16 KB `LOAD` alignment are checked before packaging, private
debug symbols are stored under `.local/android/native-symbols/sunrise/<abi>`,
and a distinct `SUNRISE_GAME_BUILD_ID` prevents loading stock native mods.

The matching upstream Android host comes from release commit
`8eb271b31629aa7941618596b70ca93fc576fcb5` (MIT). Resources match the tag (two
XML files have normalized line endings), and generated `starling-colors.xml`
supplies existing Gradle resource references. The manifest keeps the Gradle
placeholders and separate `:rust` process needed by Volt Plus; it does not
advertise the newer 0.9.2 JSON-layout import support, and `StarlingActivity`
does not carry 0.9.2's `preferRefreshRate` method or `writeSealedAccountSecret`.

Reviewed Volt Plus host integration differences from stock v0.9.1:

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

The legacy `starling-engine/` source snapshot is not built or bundled (and is no
longer a workflow trigger for Android debug builds).
