# Screenshot follow-up checklist

Stable baseline: build #229 / ae0bc720, confirmed working by the user.
Menu cleanup: build #230 / b9a82128, native CI passed (device check not reported).
Selected previews: option 1 for both Controls and Browse.

## Implemented
- Mods: `Controllers` display name, preserving mod ID and authors.
- `Browse` localization, title player/Customize/account-button removal.
- Remove right utility opener; supplied V+ artwork opener outside gameplay only.
- Controls: opt-in pixel font, squared slate panels, left navigation, bottom-left Done,
  contextual footer, live original settings and matching close hit geometry.
- Browse: pixel/slate layout, left shelf/search navigation, real project list with
  install/update/remove and automatic update logic retained.
- Directory consistency: separate bootstrap and player paths; Files provider and Open
  Folder point to the selected profile. No automatic world migration/deletion.
  Restricted player-file allowlist prevents exporting accounts/session credentials.
- Account/appearance handoff: preserve selected online/offline profile key contracts;
  atomic account and skin/cape metadata writes, propagate write errors before launching.
- MCPE/GoyControl: synchronize active configuration before launcher load and game launch,
  choose newer in-game edits instead of overwriting them, retain unknown top-level fields.
- Launcher-converted imports: support four GoyControl binding slots through press/release;
  recognize keyboard/menu action aliases. MCPE remains single-binding by design.

## Validation still required
- Native CI build and package checks for the current revision.
- On-device visual comparison against selected previews and touch/scroll/Done checks.
- On-device selected Microsoft/Ely/offline account, local/cloud skin/cape and world reopen.
- Imported layout fixtures and hardware/controller interaction in the actual game.

## Imported-control runtime bridge
Import conversion remains in the existing launcher. The native runtime now shares
its binding vocabulary/schema (including hidden layer IDs), executes grouped
drawer/layer show/hide/toggle actions, visibility toggles and prefilled chat text,
and repeats held wheel actions every 120 ms. Four-token ownership is tracked per
finger; shared modifiers, cancellation, layer hiding and toggle releases are
handled without deriving secondary bindings from a shared primary key.

The CI host harness compiles actual patched ownership/layer methods and exercises
12 behavior cases; geometry is stubbed, so this is not Android gesture/rendering
validation. Full arbitrary Java-launcher emulation and 100% compatibility are not
claimed. Real imported presets, hardware interaction and device sessions still
need validation.

No PR, release or prerelease. Upstream TLS/build-std settings remain unchanged.

## Screenshot / persistence / recording follow-up
- Browse no longer paints the entire viewport blue. It uses an open left rail,
  neutral translucent content panel, plain selected navigation and separate help footer.
- Control Hub uses the same split-panel composition rather than a centered modal shell.
  On-device visual comparison is still required; no pixel-identical claim is made.
- Launcher performance overrides are fingerprinted. Existing settings are adopted on
  upgrade; the same launcher configuration cannot rewrite in-game values every start.
  Generic handoff file seeding no longer overwrites existing engine preferences.
- Android game paths now use stock Starling's shared-folder permission policy:
  shared storage/Starling when permitted, otherwise application-private files. Profiles
  remain isolated. Missing preference files are copied once, never overwritten;
  old worlds are not moved/deleted. Private bootstrap/account data stays private.
- Record adds consent-based silent display capture, quality heights 480/720/1080/1440
  and FPS targets 30/60/90/120/144, rejecting unsupported encoder combinations.
  Output is Movies/Volt Plus on Android 10+, app Movies on Android 8/9. Capture stops
  when the game leaves the foreground; partial/invalid output is removed.
- Recording WITHOUT visible controls is NOT implemented: it requires a separate
  game-only render/capture path. This recorder includes the controls and is not a
  Vulkan render tap. Selected FPS is a target, not a performance guarantee.
