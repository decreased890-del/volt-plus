# Volt UI on Starling v0.9.3

`volt-ui.patch` applies to pinned Starling source commit
`e8f7d1528fd3384287110e52b62f770e0bae0df6` (v0.9.3).

The builder (`tools/volt_engine_ui.py`) verifies the source archive SHA-256 and
patch applicability, copies `assets/volt-mark.rgba` to
`crates/sunrise-client/assets/volt/volt-mark.rgba`, and builds
`libsunrise_android.so` using v0.9.3's `build_apk.py` TLS, `build-std`,
compiler-runtime, and 16 KB page-alignment flags (requiring `rust-src`). The
self-contained static engine replaces the stock `libsunrise_android.so`; hashed
stock Rust dylibs and `libemutls.so` are removed, while the official v0.9.3
APK's assets and Java/GPU helper libraries remain intact. Private native debug
symbols are saved under `.local/android/native-symbols/sunrise/<abi>`. A custom
`SUNRISE_GAME_BUILD_ID` prevents loading native mods compiled against the
unmodified stock engine.

## Reviewed patch summary (107 files)

- **Volt settings look, Liquid Glass on Black (`sunrise_look.rs`, `graphics_style.rs`,
  `settings_shell.rs`, `options_ui/draw.rs`)**: every settings screen sits on a flat `#000000`
  canvas — the world is not drawn behind it — and each surface is a sheet of glass: a `white 5.5%`
  tint, a `white 38%` rim along the top and left, a `white 9%` one along the bottom and right, and
  aqua `#6ff3d6` liquid for the open tab, the focused well, sliders and the scrollbar thumb. Ink is
  `#f4fbff`, descriptions `#8f9ba1`, cost badges aqua/amber/coral. Vanilla's tiled list background
  and sprite scroller are replaced by the glass fills, so the rows read as stacked cards floating in
  the void (mockups: `docs/mockups/liquid-glass-*.png`, spec: `docs/mockups/liquid-glass-overhaul.md`).
- **Settings shell layout (`settings_shell.rs`)**: a split-pane inspector. A rail down the left holds
  the `V+` tile, the screen's name, the page tabs one under another (the open one on a tinted chip
  with the accent's bar on the rail's edge) and Undo/Done at its foot; the plate beside it holds the
  open page's name in its head, the search field under that name, three quick switches at the head's
  right and the rows on one ruled sheet — a hairline under each `20 dp` row instead of a card a row —
  with the description strip at its foot. The switches are `GUI`, `MOUSE` and `PRI`: `GUI` takes
  every on-screen control off the display and back (`android_controls::Settings::gui_hidden`),
  `MOUSE` toggles the virtual pointer and `PRI` animation-free priority mode.
- **Options root (`options_ui/layout.rs`, `options_ui.rs`)**: the Credits & Attribution button is
  gone from the options list, and the settings page is reachable as `Volt Settings...` (the two
  slots vanilla gives Telemetry and Credits hold Volt Settings and Mods).
- **Wording (`assets/sunrise/lang/en_us.json`)**: every place the settings screens said `Sunrise`
  now says `Volt` — the page title, the button, the preset name, the Shaders and Mods tooltips,
  the key category and the unavailable-feature lines (launcher, Realms and online-mode messages,
  which name the desktop product, keep `Sunrise`).
- **Splash screen (`ui_theme.rs`, `android_control_theme.rs`)**: renames the
  Android loading wordmark from `Starling` to `Volt` and hides the on-screen
  boot log overlay on Android (`draw_boot_log` returns early; diagnostic logs
  themselves are untouched).
- **Title screen (`title/preset_buttons.rs`, `own_skin.rs`,
  `mobile_controls/mod.rs`)**: hides the Android top-left account-switch button
  and the title-only player model + `Customize...` widget, and resets
  `utility_offset_y` to `0.0`. World and inventory skin rendering are untouched.
- **Settings, Mods & Skin (`game/interface/options.rs`,
  `game/interface/options/starling.rs`, `options_ui.rs`,
  `options_ui/starling.rs`, `own_skin/wardrobe.rs`, `settings_shell.rs`,
  `touch/mod.rs`, `mod_catalog.rs`, `en_us.json`,
  `extras/mods/controllers/sunrise-mod.toml`)**:
  preserves Starling's original Settings landing page, labels, and menu entries;
  displays the built-in mod `sunrise_controllers` as `Controllers` (keeping its
  persistent ID) and renames the `Catalog` button and header label to `Browse`.
  The Android Mods and Skin
  pages use a shared satin-obsidian panel with responsive dp geometry, readable
  mod status rows and cached mod icons, native-build progress, real skin-head
  thumbnails, cape and body-layer controls, and an offline-name editor that
  keeps the existing IME and validation path. Click, drag, wheel and finger
  scrolling share the same layout and hit targets; wardrobe preview rotation,
  pending save/sync actions and failed-sync retry remain connected to the
  existing options events.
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
  scroll repeat. Layouts v0.9.3 imports from Zalith, Mojo and Pojav
  (`android_controls/foreign.rs`) use the same buttons, so Toggle Controls hides
  them too, and up to 256 buttons are kept (upstream keeps 64).
