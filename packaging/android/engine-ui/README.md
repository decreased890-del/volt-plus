# Volt UI and Local Cosmetics on Starling v0.9.1

`volt-ui.patch` applies to pinned Starling source commit
`8eb271b31629aa7941618596b70ca93fc576fcb5` (v0.9.1).

The builder (`tools/volt_engine_ui.py`) verifies the source archive SHA-256 and
patch applicability, copies `assets/volt-mark.rgba` to
`crates/sunrise-client/assets/volt/volt-mark.rgba`, and builds
`libsunrise_android.so` using v0.9.1's `build_apk.py` TLS, `build-std`,
compiler-runtime, and 16 KB page-alignment flags (requiring `rust-src`). The
self-contained static engine replaces the stock `libsunrise_android.so`; hashed
stock Rust dylibs and `libemutls.so` are removed, while the official v0.9.1
APK's assets and Java/GPU helper libraries remain intact. Private native debug
symbols are saved under `.local/android/native-symbols/sunrise/<abi>`. A custom
`SUNRISE_GAME_BUILD_ID` prevents loading native mods compiled against the
unmodified stock engine.

## Reviewed patch summary (112 files)

- **Splash screen (`ui_theme.rs`, `android_control_theme.rs`)**: renames the
  Android loading wordmark from `Starling` to `Volt` and hides the on-screen
  boot log overlay on Android (`draw_boot_log` returns early; diagnostic logs
  themselves are untouched).
- **Title screen (`title/preset_buttons.rs`, `own_skin.rs`,
  `mobile_controls/mod.rs`)**: hides the Android top-left account-switch button
  and the title-only player model + `Customize...` widget, and resets
  `utility_offset_y` to `0.0`. World and inventory skin rendering are untouched.
- **Local cosmetics (`sunrise-client-render/src/cosmetics.rs`,
  `settings.rs`, `sunrise_ui.rs`; `sunrise-client-gameplay` player and armor
  rendering)**: adds a dedicated Volt Settings tab, independent local JSON
  persistence, color palettes, collections, loadouts, clarity toggles, and
  client-only player accessories in third-person world rendering and the
  inventory preview. Wings, headwear, back pieces, pets, ribbons, rings,
  emote flair, swing accents, an arrival gate, and the local armor/held-item
  tint are rendered as geometry on the local avatar; no cosmetic state enters
  packets, player metadata, gameplay, or the server-facing options file.
- **Options, Settings & Mods (`game/interface/options.rs`,
  `game/interface/options/starling.rs`, `options_ui.rs`,
  `options_ui/starling.rs`, `own_skin/wardrobe.rs`, `settings_shell.rs`,
  `touch/mod.rs`, `mod_catalog.rs`, `en_us.json`,
  `extras/mods/controllers/sunrise-mod.toml`)**:
  filters `Page::Video` and `Page::Credits` from the Android Options menu inside
  `with_diagnostics` (using `ON_A_PHONE`, keeping `OptionsUi::layout` free of
  `#[cfg]` for `horizon-mixins`); renames user-facing `Sunrise` labels in the
  Volt Settings page and Options entry to `Volt`; displays the built-in mod
  `sunrise_controllers` as `Controllers` (keeping its persistent ID); renames
  the `Catalog` button and header label to `Browse`. The Android Mods and Skin
  pages use a shared satin-obsidian panel with responsive dp geometry, readable
  mod status rows and cached mod icons, native-build progress, real skin-head
  thumbnails, cape and body-layer controls, and an offline-name editor that
  keeps the existing IME and validation path. Click, drag, wheel and finger
  scrolling share the same layout and hit targets; wardrobe preview rotation,
  pending save/sync actions and failed-sync retry remain connected to the
  existing options events. The renderer intentionally leaves
  `options_ui/layout.rs` untouched.
- **Overlay icon & Volt+ Control Studio (`android_control_theme.rs`,
  `android_control_ui.rs`, `assets/volt-mark.{png,rgba}`)**: embeds the
  cropped transparent `128x128` `V+` mark (`65536` bytes straight RGBA,
  unmasked via `Cache::image_raw` / `Ui::image_tinted`) on both the MCPE
  top-left pill and the GoyControl floating button (keeping both visible across
  gameplay and menus per `settings.show_control_hub`), and styles the Control
  Hub as the dark-and-silver `VOLT+ CONTROL STUDIO` layout with a 5-tab bar,
  two-column `RECOMMENDED` dashboard (`RecLayout`, stacking vertically below
  `480 dp`), and `In-Game Animations` / `Pause in the Background` moved to the
  bottom of `ADVANCED`.
- **In-game hotbar gestures & persistence (`mobile_controls/mod.rs`,
  `saving_client/starling.rs`)**: adds hotbar slide-to-select, `380 ms` hold to
  drop (`action:key.drop` with haptic feedback), and `320 ms` same-slot
  double-tap to swap offhand (`action:key.swapOffhand`); flushes open
  `Screen::Options` / touch settings when backgrounding on Android and saves
  options on `OpenLauncher` / `ForceKill`.
- **Imported 4-key custom controls (`android_controls.rs`,
  `android_controls/{custom,layout}.rs`, `mobile_controls/mod.rs`)**: preserves
  4-slot imported button bindings with per-finger token ownership, layer/drawer
  actions, `toggle_keyboard` / `send_text:` / `open_menu` aliases, and held
  scroll repeat.
