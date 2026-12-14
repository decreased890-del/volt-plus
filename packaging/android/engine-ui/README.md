# Loading / Options branding batch

The pinned Starling v0.9.2 APK supplies runtime libraries and preparation assets.
`tools/volt_engine_ui.py` verifies and extracts the source for the exact release commit
`4dd63858a1eba1ab8d52d0f5d8912eeff2ea14ef`, applies `volt-ui.patch`, and compiles
`sunrise-android` with the build's ABI, NDK environment, and Cargo profile. Packaging
replaces the downloaded game library **after** staging and fails if compilation fails.

The patch changes only four files:

- Both loading-screen renderers: Volt + wordmark, no Android on-screen boot log.
  Log files and diagnostics remain enabled; desktop log rendering is unchanged.
- Settings header: replace the hard-coded Sunrise wordmark with Volt + on Android.
- English settings labels: Volt Settings button; Volt + settings title, preset and text.
  Internal translation keys, configuration filenames and directories stay unchanged.

This deliberately does **not** build the repository's legacy `starling-engine/` export,
which contains unrelated unshipped UI/control/account changes. Building clean pinned
upstream source plus this patch keeps those changes out of this small batch.
The Options layout is now completely unpatched: Video Settings and Credits & Attribution
are restored exactly as upstream provides them. The removal was reverted at the user's
request after a reported crash; no claim is made that it caused or fixes that crash.
No changes to controls, overlays, account/skin/cape handoff, Browse or storage paths.

Source remains under upstream's MIT license. Existing distributed notices are retained.
Run `python3 -m unittest discover -s tests -p 'test_volt_engine_ui.py'` for scope,
verified extraction, safe archive paths, idempotent patch application and packaging checks.
