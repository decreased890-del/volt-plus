# Bundled Starling v0.9.1

The game is the **official prebuilt v0.9.1 APK**, not a source rebuild:
https://github.com/starling-client/starling/releases/tag/v0.9.1

`tools/fetch_starling_apk.py` pins the name, size and GitHub release SHA-256 digest
for all four ABIs. It replaces all old staged game libraries and assets while
preserving Volt's launcher library and launcher-owned assets. The game library is then replaced with the matching v0.9.1 source build described below.

The matching upstream Android host comes from release commit
`8eb271b31629aa7941618596b70ca93fc576fcb5` (MIT). All 12 runtime Java classes other
than StarlingActivity match that tag byte for byte. StarlingActivity has only Volt's
launcher-selected game-directory extra and its two uses added. In particular the
0.9.2 refresh-rate method and process-restart helper are not part of this host.
Resources match the tag (two XML files have normalized line endings); generated
`starling-colors.xml` supplies existing Gradle resource references. The manifest
keeps the Gradle placeholders and separate `:rust` process needed by Volt; it does
not advertise the newer JSON-layout import support.

The reviewed UI patch in `../engine-ui/volt-ui.patch` changes startup branding/log
visibility, removes Video Settings and Credits from Android Options navigation,
and changes settings branding. `tools/volt_engine_ui.py` pins and verifies the
v0.9.1 source archive and uses upstream's TLS, build-std, runtime and page-alignment
settings. The replacement engine is statically linked: stock hashed Rust dylibs
and libemutls.so are removed, while Java/GPU helper libraries are retained.
Runtime-symbol and 16 KB LOAD alignment checks run before packaging. Native mods
compiled for the stock engine must not be loaded into this custom engine; it has
a distinct game build ID. Launcher, accounts and player data remain untouched.

The legacy `starling-engine/` source snapshot is not built or bundled. It is not
the game library distributed in the APK.

Follow-up host integration: the launcher passes its bootstrap storage root and
actual player/profile directory separately. An atomically written private
`.volt-player-folder` marker makes the system DocumentsProvider and in-game Open
Folder resolve the same player directory without a cross-process preference
cache or the stock folder-migration heuristic. No worlds are moved or deleted.
Player document roots retain the restricted player-file allowlist, including
controls and skin selections; accounts, sessions and bootstrap resources are
not exposed. GameFolder.java, GameFolderProvider.java and StarlingActivity.java
therefore have these reviewed integration differences from stock v0.9.1.
