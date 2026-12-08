<p align="center">
  <img src="docs/media/volt-plus/logo.png" width="230" alt="Volt Plus logo" />
</p>

<h1 align="center">Volt Plus</h1>

<p align="center">
  <b>A high-performance native Android port of Minecraft: Java Edition 26.3, rewritten in Rust with <code>wgpu</code> (Vulkan &amp; OpenGL ES).</b><br />
  <sub>An open <a href="LICENSE">MIT-licensed</a> fork of <b>Starling</b> (built on the <b>Horizon</b> Rust engine) — fork it and add whatever you want.</sub>
</p>

<p align="center">
  <a href="https://github.com/decreased890-del/volt-plus/releases"><img src="https://img.shields.io/github/downloads/decreased890-del/volt-plus/total?style=for-the-badge&label=Downloads&logo=github&logoColor=white" alt="Total downloads" /></a>
  <a href="https://github.com/decreased890-del/volt-plus/releases/latest"><img src="https://img.shields.io/github/v/release/decreased890-del/volt-plus?style=for-the-badge&label=Release&logo=github&logoColor=white" alt="Latest release" /></a>
  <a href="https://github.com/decreased890-del/volt-plus/releases"><img src="https://img.shields.io/github/downloads/decreased890-del/volt-plus/latest/total?style=for-the-badge&label=Latest%20APK%20downloads&logo=android&logoColor=white" alt="Downloads of the latest release" /></a>
</p>

<p align="center">
  <a href="https://discord.gg/pSVVJ7PbrJ"><img src="https://img.shields.io/badge/Join%20the%20Discord-pSVVJ7PbrJ-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Join the Volt Plus Discord" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-4527A0?style=for-the-badge&logo=opensourceinitiative&logoColor=white" alt="License: MIT" /></a>
  <a href="https://github.com/decreased890-del/volt-plus"><img src="https://img.shields.io/badge/Minecraft%20Java-26.3-5D9C3F?style=for-the-badge&logo=curseforge&logoColor=white" alt="Minecraft Java 26.3" /></a>
  <a href="https://github.com/decreased890-del/volt-plus"><img src="https://img.shields.io/badge/Android-API%2028--35-3DDC84?style=for-the-badge&logo=android&logoColor=white" alt="Android 9.0+" /></a>
</p>

<p align="center">
  <a href="https://github.com/decreased890-del/volt-plus/releases/latest"><b>⬇ Download the latest APK</b></a>
  &nbsp;·&nbsp;
  <a href="https://discord.gg/pSVVJ7PbrJ"><b>💬 Discord</b></a>
  &nbsp;·&nbsp;
  <a href="docs/android.md">Build guide</a>
  &nbsp;·&nbsp;
  <a href="CONTRIBUTING_ANDROID.md">Contributing</a>
</p>

**Android 9+ (API 28–35) · Vulkan 1.0+ / GLES 3.0 · Full SAF read & write · In-app updater · 260 FPS uncapped · Java multiplayer**

---

## Watch the intro

<p align="center">
  <a href="https://github.com/decreased890-del/volt-plus/blob/Volt-plus/packaging/android/media/intro.mp4?raw=true" title="Play the intro with sound">
    <img src="docs/media/volt-plus/intro.gif" width="720" alt="Volt Plus intro animation — click to play with sound" />
  </a>
  <br />
  <a href="https://github.com/decreased890-del/volt-plus/blob/Volt-plus/packaging/android/media/intro.mp4?raw=true"><b>▶ Play the intro with sound</b></a>
  <br />
  <sub>The same 5-second clip the launcher plays on first start (<code>packaging/android/media/intro.mp4</code>, 1080p60, 4.2 MB).</sub>
</p>

---

## Screenshots

<p align="center">
  <img src="docs/media/volt-plus/launcher.jpg" width="100%" alt="Volt Plus launcher home" />
</p>

| **Mods** | **Resource Packs** |
| :---: | :---: |
| ![Mods tab: 260 curated mods, one-tap install](docs/media/volt-plus/mods.jpg) | ![Resource packs catalog with Modrinth results](docs/media/volt-plus/resource-packs.jpg) |

| **Shader Packs** | **Content Library** |
| :---: | :---: |
| ![Shader packs: Volt and Modrinth catalogs](docs/media/volt-plus/shader-packs.jpg) | ![Installed content: mods, packs and shaders](docs/media/volt-plus/content-library.jpg) |

| **Skins & Capes Studio** | **Settings** |
| :---: | :---: |
| ![Skins and capes studio with the 3D character preview](docs/media/volt-plus/skins.jpg) | ![Settings: video, launcher, controls, diagnostics, account](docs/media/volt-plus/settings.jpg) |

---

## What's inside

- 🚀 **Full read/write storage**: import, export, move, rename and delete across external storage through the Storage Access Framework.
- 📁 **Content library**: mods (`.hmod`), resource packs and shaders in one place, with a built-in file manager for the folders behind them.
- 🔄 **In-app updater**: checks GitHub releases on start, downloads in the background, shows the changelog and installs the APK.
- ⚡ **Performance**: uncapped frame rate up to 260 FPS, battery-saver VSync mode, resolution scaling 25–100 %, fast chunk uploads, cave and entity culling.
- 🎮 **Touch controls**: four control styles including MCPE Bedrock, dynamic floating joystick, the Volt+ Control Hub and a full on-screen layout editor with opacity and sizing.
- 🎬 **Screen recorder**: 240p–1440p × 30–165 FPS, microphone / in-game / no audio, raw gameplay (HUD hidden) or with controls, straight into `Movies/VoltPlus`.
- 🌐 **Java multiplayer**: direct connections to Java Edition servers and LAN worlds, online or offline mode.
- 🩸 **Netherite, built in**: netherite armour and tools are blood red with their texture kept, the enchantment glint is crimson instead of purple, the netherite sword and axe burn with deep red fire on the blade, and every worn netherite piece carries a pair of flame wings behind it — for everyone, no pack to install.
- 🍎 **Built-in item art**: the apple, golden apple, enchanted golden apple (its own crystal sprite, where vanilla reuses the golden apple's) and golden carrot, and the mace as a 3D red hammer with its own overhead swing.
- 🔇 **No particles**: the particle engine is off, so nothing spawns or draws anywhere.

---

## Building from source

### Prerequisites
- **Android SDK** (API 35, Build-Tools 35.0.0+)
- **Android NDK** (28.2.13676358 / r28+)
- **Rust toolchain** (1.90+ with the `aarch64-linux-android` and `armv7-linux-androideabi` targets)
- **JDK** 17 or 21
- **Python** 3.10+

### Build the APK
```sh
# Signed ARM64 build
python3 tools/android_build.py --abi arm64-v8a --public --profile release

# 32-bit ARM build
python3 tools/android_build.py --abi armeabi-v7a --public --profile release
```

The output lands under `.local/android/apk/`. Full developer documentation is in [docs/android.md](docs/android.md).

---

## Contributing

Contributions, bug reports and optimisations are welcome.
- Read [CONTRIBUTING_ANDROID.md](CONTRIBUTING_ANDROID.md) before opening a pull request.
- Run the self-checks first:
  ```sh
  python3 -m unittest discover -s tests -p 'test_android*.py'
  python3 tools/check_public_tree.py
  ```

---

## About this fork

**Volt Plus** is an open fork of **Starling**, which itself builds on the **Horizon** Rust engine and Android port. It is maintained in the open so you can fork it, customize it, and add whatever features, mods, themes, or improvements you want under the terms of the [MIT License](LICENSE).

---

## License & legal

- **Real MIT License:** Volt Plus is genuinely licensed under the standard, verbatim OSI-approved **[MIT License](LICENSE)**. It is not a custom or fake license — anyone is free to use, copy, modify, merge, publish, distribute, fork, and add what they want, provided the original copyright and permission notices are kept intact.
- **Upstream attribution:** Volt Plus is a fork of **Starling**, built on the **Horizon** Rust engine (`Copyright (c) 2026 Ludovic Marie and the Horizon contributors`). Both upstream copyright notices are preserved in [`LICENSE`](LICENSE), and full third-party component licenses and provenance are documented in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
- **Trademarks & assets:** Minecraft is a trademark of Mojang Synergies AB. This project is not affiliated with, endorsed by, or associated with Mojang or Microsoft.
- **Clean source tree:** No proprietary game assets, jars, or binary resources are stored in this repository.

---

<p align="center">
  <img src="docs/media/volt-plus/owner.jpg" width="220" alt="Volt Plus owner" />
</p>

<h3 align="center">Owner</h3>

<p align="center">
  <b>Volt Plus</b> is built and maintained by its owner.<br />
  Questions, bug reports and builds: <a href="https://discord.gg/pSVVJ7PbrJ">Discord</a> · <a href="https://github.com/decreased890-del/volt-plus">GitHub</a>
</p>

### Play, and rust

**Play** starts the game that ships *inside* this APK, which is the only Starling there is:
`tools/android_build.py` downloads the pinned Starling release (`preview-2026.12.05`, SHA-256
checked) and packs the right APK for the build's architecture into the assets as `assets/rust.apk`.
The first Play hands that copy to Android's own installer, which asks **once**; from then on Play
goes straight into the game's activity, `io.github.juanluci.starling.GameActivity`, which is what
Starling's own launcher does on a plain open — **Starling's launcher screens never appear**, and
there is no second copy of the game to find anywhere.

Starling is called **rust** wherever the player reads it.

**Launch with Nexora** is the one switch that decides otherwise: on, Play starts this app's own
engine with Nexora's loading screen, logo and title on top of it (`--nexora`); off, Play starts
rust. A build made without the bundle (`HORIZON_SKIP_GAME_BUNDLE=1`, an unreachable network, or an
architecture with no pinned APK) carries no game: Play falls back to the engine built into the app,
so it is never dead.

### The two folders: volt and rust

* **volt** — this app's own engine, which the Nexora switch starts. Its game folder stays exactly
  where it was.
* **rust** — the bundled game Play starts. Its folder is `rust/` beside the app's home.

Before either one starts, the other's worlds (`saves/`), `servers.dat` and `options.txt` are copied
over, file by file and only where the source is newer, so a world built in one opens in the other.
Nothing is moved or deleted, and a file neither side touched is not rewritten. The copy is
`crates/horizon-client/src/android/worlds_sync.rs`.

The dashboard, the settings pages and the in-game overlay are this app's own. The code is
`crates/horizon-client/src/android/starling_game.rs` (Rust),
`packaging/android/java/dev/horizon/android/InstallGame.java` (the installer and the start) and the
`assets/rust.apk` staging in `tools/android_build.py`.

### Nexora assets

The launcher’s Nexora toggle starts the game with `--nexora`; leaving it off
keeps the normal Volt+ experience. The baked clips and loading image are in
`crates/horizon-client/assets/nexora`. For desktop distribution, copy that
folder to `nexora` beside the game version, or to the launcher's data directory
as `nexora`. The Android build packages this folder as `nexora.zip` and unpacks
it into app storage.

With Nexora on, the title's own screens (Options, world select, multiplayer)
keep the title's video behind them. The crystal-red buttons are not drawn by
code any more: they are **Nexora's resource pack**, `assets/nexora/pack/`
(`gui/sprites/widget/button{,_highlighted,_disabled}.png` with their nine-slice
metadata and a `pack.png` icon, drawn by `tools/nexora_pack.py`).

The pack is installed into the game folder's `resourcepacks/Nexora/` in **every**
launch, so **Options → Resource Packs always lists it** and the player can turn
it on or off like any other pack. What changes by itself is whether it is on: a
run started with `--nexora` puts it on the stack (`file/Nexora`) before the
packs are read; every other run takes it off the stack, so nothing of Nexora's
paints in a launch that did not ask for it, even when the last Nexora run saved
it in `options.txt`. Turning it off in the Resource Packs screen is remembered
(`.nexora-pack-off` in the game folder) and the next Nexora run honours it
instead of switching it back on; turning it on there again clears the note. A
pack the player turns on by hand in a plain launch applies like any pack, and is
off again at the next launch, since Nexora's look is its client's.

The loading picture carries a small **Nexora: ON** switch in its top-right
corner: tapping it turns Nexora off for that run, and the game carries on with
the normal loading screen and title.

While a world is joining — from the moment it is picked until the player is in
it — the loading picture covers the window in place of the title screen and the
level loading screens, and it is presented before the work that opens the world
blocks the loop, so the title never stays on screen mid-join.

To redraw the pack's buttons, run `python3 tools/nexora_pack.py`.

To regenerate the assets from the original videos, install Python 3 and ffmpeg,
then run:

```sh
python3 tools/nexora_assets.py --intro intro.mp4 --background creature.mp4 \
  --loading design/nexora/loading-screen.png \
  --out crates/horizon-client/assets/nexora --intro-fps 30 --width 854
```
