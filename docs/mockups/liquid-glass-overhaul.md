# Liquid Glass on Black — settings overhaul (concept)

Four screens, one shared material. **Latest Volt 1.2.3** and **Frozen Volt 1.1.4** keep
every option, tab and label they ship today; only the look changes.

| Screen | Mockup | Source of truth for its options |
| --- | --- | --- |
| Latest Volt — Video Settings | [`liquid-glass-latest-video-settings.png`](liquid-glass-latest-video-settings.png) | `crates/horizon-client-render/src/volt_video_ui.rs` (`Page::Video`) |
| Latest Volt — Volt+ Settings | [`liquid-glass-latest-volt-settings.png`](liquid-glass-latest-volt-settings.png) | `crates/horizon-client-render/src/volt_pages_ui.rs` (`Page::Horizon`) |
| Frozen Volt — Video Settings | [`liquid-glass-frozen-video-settings.png`](liquid-glass-frozen-video-settings.png) | `starling-engine/crates/sunrise-client-render/src/options_ui.rs` (`Page::Video`) |
| Frozen Volt — Volt + Settings | [`liquid-glass-frozen-volt-settings.png`](liquid-glass-frozen-volt-settings.png) | `starling-engine/crates/sunrise-client-render/src/sunrise_ui.rs` (`TABS`) + `graphics_ui.rs` |

## The canvas: pitch black

Not a blurred world, not a gradient, not water behind the UI — **flat `#000000`, edge to edge,
fullscreen**. The old `settings_shell::backdrop` (world/panorama + `shade::veil()`) is replaced by a
single black fill; the world is not drawn or captured behind settings at all. That is the whole
trick: with nothing behind it, the glass reads by its rims and highlights instead of by contrast
against scenery, and the screens cost nothing extra to blur.

## The material: liquid glass

Every option, tab, pill, slider track, knob and toggle is its own piece of glass drawn on the black.

| Token | Value | Use |
| --- | --- | --- |
| `glass.fill` | `rgba(255,255,255, 10)` | card / row / pill body |
| `glass.fill_raised` | `rgba(255,255,255, 16)` | hovered, focused, open page |
| `glass.rim_hi` | `rgba(255,255,255, 90)` → 0 | 1 px inner rim, top + left |
| `glass.rim_lo` | `rgba(255,255,255, 24)` | 1 px inner rim, bottom + right |
| `glass.glow` | `rgba(255,255,255, 22)`, 24 px spread | inner glow, clipped inside the shape |
| `glass.sheen` | `rgba(255,255,255, 34)` | 1 px specular sweep, 8 s drift |
| `accent` | `#6FF3D6` | active tab, slider fill, toggle on, `Open`, primary CTA |
| `accent_alt` | `#66D9FF` | frame-time wave, telemetry, secondary highlights |
| `text` | `#FFFFFF` | option names, values |
| `text_muted` | `#8A9095` | descriptions, small-caps group labels |
| `warn` | `#FFB86B` | frozen badge, high-cost chips |

Shape rules: radius 24 px at GUI scale 1 (18 px for compact frozen rows), refraction on the outer
1–2 px only, delicate chromatic fringe on the bright rim, micro-droplet sheen inside the frosted
interior. Nothing gains a halo on the black — all glow stays *inside* the glass silhouette.

Corner radius, rim widths and glow spread scale with `Opt::GuiScale`; the glass is drawn by one
`glass_panel(rect, radius, state)` helper so both versions and every screen share it.

## Motion: water inside the glass

The "water" is motion of the glass, never light on the background.

| Gesture | Behaviour | Hook it joins |
| --- | --- | --- |
| Screen open | panels rise 12 px and fade in, 220 ms, `ease_out_cubic` | existing `opened_at` / `motion` slide-in |
| Tab switch | old list sinks 8 px + fades, new rises, 160 ms; the lit pill glides with a 320 ms ripple ring | `tab_changed_at`, `tab_dir`, `motion.page_changed()` |
| Hover | fill `10 → 16` and rim `90 → 120` over 120 ms | `row_hover`, `tab_hover`, `done_hover` (already eased per frame) |
| Slider drag | knob leads, two ghost knobs at 40 ms / 80 ms behind it at 10 % alpha — a wake | knob fill + ghosts |
| Toggle | knob overshoots 1.06 then settles, 140 ms; the aqua fills by sweeping, not by fading | toggle draw |
| Scroll | eased, with the droplet thumb's wake trailing 60 ms | `visual_scroll`, `Motion::jump_scroll` |
| Idle | the sheen sweep drifts one panel at a time, 8 s period, ~2 % opacity | one time-driven offset |

Everything is frame-rate independent and reads the existing per-frame `Instant` so no new timers are
needed. Reduced-motion (`View Bobbing`-style a11y switch or the OS setting) drops ghosts, ripple and
sheen, keeping only the 120 ms fades.

## Screen anatomy

### 1. Latest Volt — Video Settings (General shown)

Left glass column: droplet‑V monogram, `VOLT+` / `VIDEO SETTINGS`, search field, **five** page pills
(General · Quality · Performance · Advanced · HDR) with the active one aqua‑lit, `Done` at the foot.
Right: header `General` with telemetry chips (FPS, 1 % low, API, resolution) and a frame-time wave;
two-column grid of glass option cards, each with name, one description line, cost chip and control;
sticky footer strip with the hovered option's description and `Power` / `FPS` chips.

Full tab inventory kept as-is:

- **General** — Graphics Preset, Render Distance, Simulation Distance, Resolution Scale, GUI Scale,
  Field of View, Max Framerate, VSync, Present Mode, Frame Pacing, Gamma, Inactivity FPS.
- **Quality** — Smooth Lighting, Biome Blend, Mipmaps, Texture Filtering, Max Anisotropy, Dither
  Cutout Mips, Cutout Leaves, Improved Transparency, Animated Textures, Chunk Fade, Clouds, Cloud
  Range, Sky, Fog, Weather, Weather Radius, Particles, Entity Shadows, Antialiasing, Upscaling,
  Menu Blur, Vignette, View Bobbing, Autosave, Attack Indicator.
- **Performance** — LOD Distance, Far Detail, Cave Culling, Entity Culling, Entity Distance, Chunk
  Updates, Upload Budget, Chunk Builder, Workers, Shadow Cache, Battery Mode.
- **Advanced** — Overlay, Screenshot Quality, vanilla Preset, Fullscreen, Exclusive Fullscreen,
  Exclusive Mode, Graphics API (hidden on Android, as today).
- **HDR** — HDR, HDR Calibrate, Black Level, Peak, Paper White, UI Brightness, HDR key bind.

### 2. Latest Volt — Volt+ Settings (General shown)

Same shell, fire-and-water accent on the pills; body is sectioned `VOLT+ SCREENS` (six glass tiles
with icon wells and chevrons) and `QUICK TOGGLES` (full-width switch rows), footer shows the pointed
option and an aqua `Open` pill.

- **General** — Graphics, Graphics Advanced, Shader Packs, Controller, Extras, Mods, Agent*;
  toggles Discord Rich Presence, Discord Overlay, Agent Control*, No AI. (*hidden while No AI is on)
- **Visuals** — Graphics, Graphics Advanced, HDR, Shader Packs; Fullbright, Dynamic Lights, Own Name Tag.
- **Gameplay** — Controller, Extras; Mouse Tweaks, Scroll Wheel Moves Items, Sort Buttons, Sort Key, Auto-reconnect.
- **System** — Mods, Discord Rich Presence, Discord Overlay, Agent*, Agent Control*, No AI.

### 3. Frozen Volt — Video Settings

Deliberately the old screen: **one** centred glass window, no page rail, vanilla section order and
compact paired rows — `DISPLAY` (Max Framerate, VSync, Inactivity FPS, GUI Scale, Gamma), `QUALITY`
(Graphics Preset wide row, Biome Blend, Render Distance, Chunk Builder, Simulation Distance, Smooth
Lighting, Clouds, Particles, Mipmaps, Entity Shadows, Entity Distance, Menu Blur, Cloud Range, Cutout
Leaves, Improved Transparency, Texture Filtering, Max Anisotropy, Weather Radius), `PREFERENCES`
(Autosave, Vignette, Attack Indicator, Chunk Fade). Header carries the amber `1.1.4 FROZEN` badge and
`Done`; footer keeps the frozen note ("this version stays exactly as it is") and `Updates off`.
Desktop-only rows (Fullscreen, Exclusive Fullscreen, Exclusive Mode, Graphics Backend) stay behind the
same `cfg` they use now.

### 4. Frozen Volt — Volt + Settings

The old build's **eleven** tabs survive as one glass segmented strip — General, Display, Quality,
Performance, Shaders, Resource Pack Options, Advanced, HDR, Gameplay, Tools, Extras — with General
showing `PRESET` (Sunrise Preset), `DISTANCE` (Render Distance, LOD Distance, Far Detail, BlueMap
Radius, Simulation Distance), `DISPLAY` (GUI Scale, Fullscreen, Exclusive Fullscreen, Exclusive Mode,
VSync, Max Framerate, Inactivity FPS, Gamma) and `INTERFACE` (Menu Blur, Attack Indicator, Autosave),
each row keeping its cost chip.

## Implementation, when it happens

- New `liquid_glass` module per render crate (latest: `crates/horizon-client-render/src/`,
  frozen: `starling-engine/crates/sunrise-client-render/src/`) with the tokens above and the shared
  `glass_panel` / `glass_track` / `glass_knob` helpers.
- Latest: `graphics_style.rs` (palette + `Cost` colors) and `settings_shell.rs` (backdrop, plate,
  dock, page tab) swap their fills for glass; `volt_video_ui.rs` and `volt_pages_ui.rs` keep their
  layout maths and only re-skin, so hit-testing is untouched.
- Frozen: `settings_shell.rs` style and `sunrise_ui.rs` tab strip re-skin the same way; `options_ui.rs`
  keeps its vanilla row layout, which is what makes the frozen screen look older than the current one.
- Accessibility: contrast checked on pure black (text 21:1, muted 7.6:1); ripple/sheen honour reduced
  motion; the narrator's screen names and every existing label key stay unchanged.

## Scope of this pass

Mockups and this note only — no Rust changes, no releases, no pre-releases, no pull request.
