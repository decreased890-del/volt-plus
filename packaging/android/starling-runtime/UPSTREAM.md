# Bundled Starling v0.9.1

The game is the **official prebuilt v0.9.1 APK**, not a source rebuild:
https://github.com/starling-client/starling/releases/tag/v0.9.1

`tools/fetch_starling_apk.py` pins the name, size and GitHub release SHA-256 digest
for all four ABIs. It replaces all old staged game libraries and assets while
preserving Volt's launcher library and launcher-owned assets. The downloaded game
library must not be overwritten or recompiled after extraction.

The matching upstream Android host comes from release commit
`8eb271b31629aa7941618596b70ca93fc576fcb5` (MIT). All 12 runtime Java classes other
than StarlingActivity match that tag byte for byte. StarlingActivity has only Volt's
launcher-selected game-directory extra and its two uses added. In particular the
0.9.2 refresh-rate method and process-restart helper are not part of this host.
Resources match the tag (two XML files have normalized line endings); generated
`starling-colors.xml` supplies existing Gradle resource references. The manifest
keeps the Gradle placeholders and separate `:rust` process needed by Volt; it does
not advertise the newer JSON-layout import support.

The old custom engine builder and its UI patch are removed. Startup/settings
branding, loading logs and game menu entries are the stock v0.9.1 behaviour.
Volt's own launcher and account/profile handoff are retained. No installed worlds,
accounts, skins, capes, settings or other player data are deleted by this change.

The legacy `starling-engine/` source snapshot is not built or bundled. It is not
the game library distributed in the APK.
