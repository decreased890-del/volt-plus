# Volt UI on Starling v0.9.1

`volt-ui.patch` applies to source commit `8eb271b31629aa7941618596b70ca93fc576fcb5`.
It changes only the reviewed UI/theme/language files and the Controllers display name. It does not touch the launcher,
account handoff, control input routing or rendering implementation. Boot logs are hidden in
the loading UI, not deleted from diagnostic logging. Removed Options buttons do
not delete their underlying screens or upstream attribution material.

The builder verifies the source archive digest and patch applicability. It uses
v0.9.1's `build_apk.py` TLS/build-std/compiler-runtime flags, requiring rust-src,
and validates runtime symbols plus 16 KB ELF LOAD alignment. A self-contained
engine replaces the stock engine; hashed stock Rust dylibs and libemutls are not
mixed with it. Java/GPU helpers and the v0.9.1 assets are kept. Private native
symbols are saved separately. The custom game build ID prevents treating native
mods compiled for the stock engine as compatible.

Python tests and CI packaging cannot establish device runtime stability. Earlier
custom-build crashes have no confirmed diagnosis; device testing is required.

Android title cleanup hides the account-switch button and the title-only player/
Customize widget together with its hit regions. Skin rendering in worlds and
inventories is untouched. The built-in mod keeps ID `sunrise_controllers` while
its display name becomes `Controllers`; Catalog buttons use the `Browse` locale
label. These changes are the first checked batch of the remaining screenshot list.

The next overlay batch removes the utility (`...`) opener and its hit target.
The Control Hub opener is gated with `pad_in_menu()` in both draw and touch
handling, so it is absent during gameplay but available on title, pause and
other screens. Opening gameplay closes any retained hub/drag state. The V+ mark
is cropped and downsampled directly from the supplied artwork to a 96x96 RGBA
atlas image; it is not an AI-redrawn approximation. `assets/volt-mark.png` is its
human-viewable equivalent. Raw RGBA avoids adding a decode path at runtime.

Controls and Browse page layout adaptation, directory changes and verified
account/control interoperability are separate unfinished work; changing the
hub title/icon alone does not implement those layouts.

## Follow-up implementation

Controls now opts into resource-pack pixel fonts, squared slate panels and
On/Off buttons, with a left navigation rail, bottom-left Done, scrollable live
settings and a contextual help footer. Browse uses the same pixel typography
and slate geometry, left shelf/search navigation, a real project list and
existing install/update/remove/status actions. No mock catalog listings ship.
Only these page instances opt into the added `minecraft` UI flag; gameplay HUD
and layout-editor rendering retain the upstream defaults.

Four key slots from launcher-converted imported presets survive load, press/swipe
and release with per-finger token ownership. The runtime shares the launcher's
binding vocabulary, layer/hidden schema, drawer/show/hide/visibility actions,
prefilled chat text and held-scroll repeat behavior. Keyboard/menu aliases remain
supported. MCPE retains its single-binding rule. The dependency-free Rust host
harness tests actual patched action/ownership methods in CI, with geometry stubbed.

Import conversion remains in Volt's existing launcher; this patch does not add
another importer or a Java overlay. Arbitrary foreign features and on-device
compatibility are not established by these tests; do not claim 100% compatibility.
