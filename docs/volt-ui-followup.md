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

## Explicit remaining limitation
Full arbitrary foreign-launcher compatibility is NOT implemented. Starling's
native touch engine does not execute every drawer/layer script, text macro or
foreign editor feature. Existing launcher conversion plus four key slots covers
supported native mappings; a full upstream Java overlay integration is a separate
larger implementation. Do not describe this as 100% compatible or claim device
validation from Python source-contract checks.

No PR, release or prerelease. Upstream TLS/build-std settings remain unchanged.
