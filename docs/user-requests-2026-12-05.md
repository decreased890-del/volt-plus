# Community requests — triage & status (2026-12-05)

Batch of player feedback from Discord/Play Store (Volt Launcher Plus 1.1.4). This
document tracks what changed in this pass and what still needs work.

Legend: **FIXED** — in this change set · **PARTIAL** — improved, follow-up needed ·
**PLANNED** — accepted, not yet implemented · **NEEDS INFO** — requires logs/repro.

## Launcher home screen (UI)

| # | Request | Status | Notes |
|---|---------|--------|-------|
| 1 | Move the Discord button to the bottom-right, make it the Discord logo, add a GitHub/website button to update the game | **FIXED** | The "Join our Discord" top button is gone. The bottom-right corner strip now has two icon buttons: a Discord logo (server invite) and a globe (opens the in-app updater, which checks GitHub releases). New vector icons `Icon::Discord` / `Icon::Globe` in `ui_theme.rs`. |
| 2 | Switch the positions of Shaders and Studio in the navigation | **FIXED** | Nav order is now Play, Worlds, Mods, Packs, **Shaders, Studio**, Install, Replays, Skins, Settings. |
| 3 | Skin Online button should be a dark box like Profile, beside Profile | **FIXED** | "Skin Online" now sits beside "Profile N" in the bottom-left row, same dark style (it shrinks on very narrow screens). |

## Touch controls (the biggest complaint group)

| # | Request | Status | Notes |
|---|---------|--------|-------|
| 4 | Holding a control (attack/place) blocks camera movement (mobile) | **FIXED** | "Attack button look" now covers the **place/use button** too: hold attack or place and drag to turn, without releasing the button. |
| 5 | Swipe is disabled but still works; dragging one button onto another activates it | **FIXED** | The per-button **Swipe: ON/OFF** toggle is now honoured everywhere (built-in and custom buttons). Swipe OFF = the press is committed to that button: dragging never releases it and never activates another button. Swipe ON = classic swipe-through (release on slide-off, activate on slide-in). |
| 6 | Better controls in general; primary button/screen trouble in PvP | **PARTIAL** | Covered by #4/#5 which were the root causes. Layout style polish continues. |
| 7 | Mojo/other-launcher control layouts glitch when imported | **PARTIAL** | The committed-button fix already stabilises imported layouts (no ghost activations from drags). Full per-launcher import fidelity (Pojav/Zalith/Mojo quirks) is ongoing work in `touch/java_import.rs`. |

## Gameplay / engine

| # | Request | Status | Notes |
|---|---------|--------|-------|
| 8 | Spear attribute swap / Mace breach swap not working (works in MJ/Mojo) | **NEEDS INFO** | The vanilla mechanic is implemented: damage/speed modifiers come from the last player tick's item (`attack_item`, `game/hand.rs::tick_hand`) while enchantments (Breach = `minecraft:armor_effectiveness`, smash, damage enchants) are read from the item held at hit time (`game/enchant_effects.rs`, `game/mace.rs::hurt_by_player`). We could not reproduce the failure blind — please state the exact swap sequence (which items, singleplayer or server). |
| 9 | Bow: arrow fires late after release | **PLANNED** | Bow release → projectile spawn timing on touch input; queued with input-pipeline work. |
| 10 | Fire not visible on flaming arrows | **PLANNED** | The engine currently has no entity-fire overlay renderer (and the particle layer is intentionally off). The fire *logic* (fire ticks, flame arrows igniting blocks/campfires) works; the visual overlay is a renderer feature to add. |
| 11 | Offline account: custom skin from gallery doesn't show in game (Alex instead) | **NEEDS INFO** | The wardrobe applies gallery skins to the launcher avatar; the in-game player skin pipeline for offline accounts needs tracing. Please confirm: does the skin show on the launcher home avatar but not in game? |
| 12 | Add Connected Glass | **PLANNED** | Resource-pack-style connected textures; fits the existing pack/`horizon-optifine` work. |
| 13 | PvP mods: custom sky, sky texture packs, overlays; can't install OptiFine/Fabric | **PLANNED** | Volt+ runs native `.hmod` mods — JVM mods (OptiFine/Fabric JARs) cannot run in the native engine. OptiFine-like features (custom skies, connected textures) ship as native features/packs instead; sky/overlay support is on the roadmap. |
| 14 | "Dump all items" button (economy servers / throw away) | **PLANNED** | Small feature for the Inventory page. |
| 15 | Armor HUD should be placeable anywhere (x, y) | **PLANNED** | HUD editor positioning work. |
| 16 | Replay mod: terrain not rendered in recordings; export freezes entities/camera-only | **PLANNED** | `replay_mode.rs` + `ReplayVideoEncoder` — the export path replays camera transforms but not world/entity state; needs a real replay re-simulation pass. |
| 17 | Keyboard/mouse: mouse should be at 0,0 when inventory opens (like Zalith 2) | **PLANNED** | Pointer recentering on GUI open in the input capture path. |

## Devices / performance

| # | Request | Status | Notes |
|---|---------|--------|-------|
| 18 | Crashes every ~2 minutes / freezes anywhere (6 GB RAM, Infinix Hot 8) | **NEEDS INFO** | Please send the crash report from **Settings → Diagnostics** (or `exit_reports`) and the device GPU (Mali-G52 etc.). Low-RAM memory trims are being profiled. |
| 19 | FPS same as Horizon; Volt not using the GPU | **NEEDS INFO** | Check **Settings → Renderer**: "Vulkan" uses the GPU; "compatibility" falls back to GL. If Vulkan is selected and the GPU is idle, send the diagnostics report — some devices silently fall back. |
| 20 | Android 8.1 "Rush Edition" build | **PLANNED** | Volt+ targets Android 9+ (API 28) because of the graphics/SAF stack. A minSdk-27 legacy build is possible as a separate flavour but needs testing on 8.1 GL drivers; not in this pass. |

## This change set (files)

- `crates/horizon-client-render/src/touch.rs` — swipe-through respects the per-button
  Swipe toggle (committed-button model); attack **and** place buttons turn the camera
  while held ("attack button look").
- `crates/horizon-client-render/src/touch/custom.rs` — same committed-button model for
  custom (GoyControl/imported) buttons; slide-in activation requires the target's own
  Swipe toggle.
- `crates/horizon-client/src/android/launcher_pages.rs` — home layout: Discord logo +
  update globe icon buttons in the bottom-right corner strip, Shaders/Studio swapped in
  the nav, dark "Skin Online" box beside Profile.
- `crates/horizon-client/src/ui_theme.rs` — new `Icon::Discord` and `Icon::Globe`
  vector icons.
