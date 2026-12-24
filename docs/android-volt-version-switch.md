# The Volt version switch (old Volt 1.1.4 and current Volt 1.2.4)

The dashboard now opens with a **Volt version** switch at the top of the Play screen. It picks which
engine the Play button boots, and it is remembered in `android-launcher.json` as `volt_version`
(`"current"` or `"legacy"`, missing means `"current"`).

| Switch | Engine | Updates | Game directory |
| --- | --- | --- | --- |
| `1.2.4` (Latest) | bundled Starling runtime (`rust_handoff`) | follows GitHub releases through the in-app updater | Starling's shared folder (`Starling`, `StarlingDev`, `StarlingPreview`), or the private `files` home when storage is not granted |
| `1.1.4` (Frozen) | the old in-process Volt engine (`official_install` + `game_launch`) | never checks, never installs, never prompts | `StarlingLegacy` beside Starling's folder on shared storage (`StarlingDevLegacy`/`StarlingPreviewLegacy` for a dev or preview install), `profiles/profile-N` for a non-zero profile, else app-private `files/volt-legacy` |

## Two directories, one memory

Both versions keep their own game directory, so worlds, mods, packs and screenshots of one version
never land in the other:

- **1.2.4** uses the Starling shared folder resolved by `StarlingActivity.sharedFolder()`. That folder
  is the one the bundled runtime itself reads, so mods and packs installed for the current build keep
  working.
- **1.1.4** uses `StarlingLegacy`, a real folder created on demand beside Starling's own folder, so
  it shows up in a file manager instead of hiding inside the app. Without shared storage it is
  `filesLegacy` beside the app-private `files`. Either way Starling never touches it.

Android's Files app lists both as places of their own, "Volt Plus 1.2.4" and "Volt Plus 1.1.4"
(`GameFolderProvider`). On the dashboard everything follows the switch: worlds, servers,
screenshots, replays, mods, packs, the file manager, the settings and the touch layout are read
again from the selected version's folder (`Catalog::follow_game_home`).

The dashboard's **Replays** page is in the bottom bar while 1.1.4 is selected: only its engine records
and plays `.mcpr` replays.

Memory is shared: the launcher is a single process, so the account, the launcher configuration,
the skin cache and the prepared engine inputs under `.local/horizon-client/` are one copy for both
versions, and only one engine is ever resident at a time. Switching versions releases nothing and
restarts nothing; the next Play press boots the selected engine.

Settings carry over once. When the old Volt directory is created, `Config::game_home` copies the
preference files (`options.txt`, `volt.txt`, the graphics, touch, keypad and extras files) from the
current build's directory and writes `.volt-preferences-adopted`. Worlds are never copied, and the
resource packs that are on are left out: a new directory starts vanilla.
The same non-destructive adoption runs in the other direction when a player moves from the private
home to Starling's shared folder, as it did before this switch existed.

## Updates

`updater::set_updates_enabled(false)` is called for the frozen build. It disables the automatic
startup check, the manual check, the full-screen update prompt and the About card's button, which
reads "Frozen" with the note that this version stays exactly as it is. Selecting `1.2.4` turns
updates back on immediately.

## Where the code lives

- `crates/horizon-client/src/android/catalog.rs`: `VoltVersion`, `Config::volt_version`,
  `Config::shared_home`, `Config::game_home`, preference adoption.
- `crates/horizon-client/src/android/launcher_pages.rs`: the switch (`draw_volt_version_switch`),
  `Action::SelectVoltVersion`, the About card's frozen state.
- `crates/horizon-client/src/android/launcher.rs`: `installed_for_display` and the Play flow, which
  boots Starling for `1.2.4` and the in-process engine for `1.1.4` (replays always use the
  in-process engine).
- `crates/horizon-client/src/android/updater.rs`: `set_updates_enabled` and `updates_enabled`.

## Pages of one version only

The dashboard's Mods page (in Discover) and the Mods filter in Installed belong to the old Volt:
their mods are for its engine (`VoltVersion::has_mods_page`). With the current Volt selected both
are hidden, Discover opens on Resource packs, and the tour leaves its Mods step out. Mod files
already in the current folder stay listed under Installed > All, so they can still be removed.
Replays is likewise in the bottom bar only for the old Volt.
