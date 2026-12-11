# Third-party notices

## Upstream Lineage (Horizon & Starling)

Volt Plus is a fork of **Starling**, which builds on the **Horizon** Rust engine and
Horizon-Android port (copyright 2026 Ludovic Marie and the Horizon contributors, MIT).
Original MIT copyright and permission notices from Horizon and Starling are preserved
in [`LICENSE`](LICENSE).

## wgpu-hal

`third_party/wgpu-hal` is [wgpu-hal](https://github.com/gfx-rs/wgpu) 30.0.1 by the gfx-rs
developers, with upstream fixes applied
([gfx-rs/wgpu#10124](https://github.com/gfx-rs/wgpu/pull/10124),
[gfx-rs/wgpu#10714](https://github.com/gfx-rs/wgpu/pull/10714)). It is licensed under MIT or
Apache-2.0; both licenses are in that folder (`LICENSE.MIT`, `LICENSE.APACHE`).

## naga

`third_party/naga` is [naga](https://github.com/gfx-rs/wgpu) 30.0.1 by the gfx-rs developers, with
fixes to its GLSL frontend that shader packs need, each applied in the commit that needed it. It is licensed under MIT or Apache-2.0; both licenses
are in that folder (`LICENSE.MIT`, `LICENSE.APACHE`).

## Pixelify Sans

`crates/horizon-theme/fonts/PixelifySans-*.ttf` is [Pixelify Sans](https://github.com/eifetx/Pixelify-Sans)
by The Pixelify Sans Project Authors, licensed under the SIL Open Font License 1.1
(`crates/horizon-theme/fonts/OFL-PixelifySans.txt`).

## Pixelarticons

`crates/horizon-theme/icons/pixel/*.svg` are icons from
[Pixelarticons](https://github.com/halfmage/pixelarticons) by Gerrit Halfmann, under the MIT
license (`crates/horizon-theme/icons/pixel/LICENSE-pixelarticons.txt`). `star.svg` is Horizon's own, drawn on
the same grid.

## winit

`third_party/winit` is [winit](https://github.com/rust-windowing/winit) 0.30.13,
licensed under Apache-2.0 (see `third_party/winit/LICENSE`). The Android backend
has local mouse and modifier-event fixes described in `third_party/winit/PATCHES.md`.

## AMD FidelityFX SDK (FSR 3.1 frame generation)

`crates/horizon-client-render/src/gfx/frame_gen/optical_flow.wgsl` and `interpolation.wgsl` are
ports to WGSL of the optical flow and frame interpolation shaders of the
[AMD FidelityFX SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK) 1.1.4
(`sdk/include/FidelityFX/gpu/{opticalflow,frameinterpolation}`, at commit
[c6efa6bf7f20](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/tree/c6efa6bf7f2027b3ec94f28578bb5965eabb9e55)),
and `optical_flow.rs` follows the SDK's `sdk/src/components/opticalflow/ffx_opticalflow.cpp`
(its passes, their order and their dispatch sizes). Copyright (C) 2024 Advanced Micro Devices,
Inc., under the MIT license, whose text heads each file. AMD and FidelityFX are AMD's
trademarks; Horizon is not affiliated with AMD.

## Mod loader logos

The launcher shows the logo of the mod loader an instance plays with.

- `launcher/assets/logos/quilt.png` is the Quilt mini icon (`brand/128png/quilt_mini_icon_transparent.png`)
  from [QuiltMC/art](https://github.com/QuiltMC/art), by the Quilt Project, dedicated to the public
  domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
- `launcher/assets/logos/neoforge.png` is NeoForged's icon (`art/neoforged_icon_16x16.png`) from
  [neoforged/.github](https://github.com/neoforged/.github/tree/main/art), © the NeoForged team,
  created by Ridanisaurus, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). It is
  unmodified (the launcher scales it up by whole pixels).
- Fabric's and Forge's icons are not shipped: neither publishes a license for its logo. The launcher
  fetches them from their own sites when an instance needs them
  ([fabric-loader's icon](https://github.com/FabricMC/fabric-loader/blob/master/src/main/resources/assets/fabricloader/icon.png),
  [files.minecraftforge.net's](https://files.minecraftforge.net/)).

Each logo belongs to its project. Showing it says which loader an instance runs; it does not mean
the project endorses Horizon.

## Sign in with Microsoft

The launcher's sign-in buttons follow Microsoft's published branding guidelines for apps that sign in
with Microsoft accounts
([Sign in with Microsoft branding](https://learn.microsoft.com/en-us/entra/identity-platform/howto-add-branding-in-apps)).
The four-square Microsoft symbol in `launcher/src/microsoft.rs` reproduces the squares, positions and
colours of Microsoft's official `ms-symbollockup_mssymbol_19.svg` from that page, unmodified. Microsoft
and its logo are trademarks of the Microsoft group of companies; Horizon is not endorsed by Microsoft.


## Statically bundled Android mods

Zoom, Minimap and Recipes are adapted from [horizon-rust/horizon-mods](https://github.com/horizon-rust/horizon-mods/tree/e3ee0a7c450b28c3ed58fa59a4881ec78c5ee2e0/native),
copyright 2026 Ludovic Marie and the Horizon contributors, MIT.
SmartF3 is adapted from [d3grando/smartf3](https://github.com/d3grando/smartf3),
copyright 2026 d3grando, MIT. Exact revisions and adaptation notes are recorded in
`crates/horizon-client/src/game/android_bundled/PROVENANCE.json`; each bundled
module retains its full MIT LICENSE. Changes provide static Android hook
adapters, opt-in configuration, profile-state reset and compatibility guards.
These are a fixed compiled set, not support for loading arbitrary native mods.

## PojavLauncher controls (source staging only)

`third_party/pojav-control-engine/src/customcontrols` contains the original
custom-controls source from [PojavLauncher](https://github.com/PojavLauncherTeam/PojavLauncher)
at revision `b12ad048157b3aa255d078c235dd4571e1900309`. Upstream is licensed
under LGPL-3.0; see `third_party/pojav-control-engine/LICENSE.LGPL-3.0` and
`LICENSE.GPL-3.0`. These files are **not compiled into the APK yet** and depend
on upstream Android resources and launcher input bridges not included here.

## PojavLauncher exp4j fork (source staging only)

`third_party/pojav-control-engine/exp4j` contains the PojavLauncherTeam fork of
[exp4j](https://github.com/PojavLauncherTeam/exp4j) at commit
`60eaec6f78a530e655570adf61dc6ee41453176d`, under Apache-2.0; its license is
included there. The standalone Pojav converter probe builds it from source; it
is **not compiled into the APK yet**. The original Pojav controls depend on
this fork's expression API, which is absent from the standard 0.4.8 release.

## Zalith Launcher 2 LayerController (source staging only)

`third_party/zalith-control-engine/LayerController` and `InputMap` contain source
from [ZalithLauncher2](https://github.com/ZalithLauncher/ZalithLauncher2) at
revision `2ab10a57a5593c62eae48c30e98e54d6016072be`, under GPL-3.0-or-later;
see `third_party/zalith-control-engine/LICENSE.GPL-3.0` and source headers.
These files are **not compiled into the APK yet**. They use Kotlin, Jetpack
Compose, Android lifecycle and serialization, and require an input adapter.
Before distributing a build that includes them, review and satisfy applicable
license obligations, including notices and corresponding source availability.
