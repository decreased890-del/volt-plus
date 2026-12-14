# Screenshot follow-up checklist

Baseline: build #229 / ae0bc720, confirmed working by the user.
Selected previews: option 1 for both Controls and Browse (generated before code).

## Implemented in source, awaiting native CI/device check
- Mods: display `Controllers` without `Sunrise`; preserve persistent mod ID and authors.
- Catalog button localization: `Browse`.
- Android title: hide player model and Customize together with their hit testing.
- Android title: remove Playing-as account button, not launcher account data.
- Remove right utility/ellipsis opener and hit target.
- Replace Control Hub mark with cropped supplied V+ artwork, not generated art.
- Gate hub opener drawing AND touches to menus/title/pause/other screens, not gameplay.

## Not yet implemented / not yet verified
- Adapt real Controls page to selected Minecraft settings-style preview, retaining every functional setting.
- Adapt real Browse page to selected preview with real catalog data, no illustrative listings.
- Resolve directory request: trace actual launcher-selected game directory, Files provider,
  and in-game Open Folder to one canonical path; preserve existing worlds and avoid destructive moves.
- Verify/fix selected launcher account to in-game session, local/cloud skin and cape handoff.
  Existing bridge code is present, but is not proof that all requested behavior works on device.
- Validate MCPE and GoyControl settings/layout interoperability with the launcher and each
  specifically supported imported layout format. No untested universal compatibility promise.

No PR, release or prerelease requested. Do not alter the working upstream TLS/build-std setup.
