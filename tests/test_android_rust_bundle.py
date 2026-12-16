"""Tests for bundling prebuilt Starling v0.9.1 into Volt Plus as `rust` and direct-play handoff."""

from __future__ import annotations

import importlib.util
import json
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def _load_tool(name: str):
    path = ROOT / "tools" / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(module)
    return module


fetch_starling_apk = _load_tool("fetch_starling_apk")
check_android_release = _load_tool("check_android_release")
check_public_tree = _load_tool("check_public_tree")


def _make_fixture_starling_apk(apk_path: Path, abi: str) -> None:
    libs = [
        f"lib/{abi}/libsunrise_android.so",
        f"lib/{abi}/libstarling_java.so",
        f"lib/{abi}/libstarling_javac.so",
        f"lib/{abi}/libc++_shared.so",
    ]
    if abi == "arm64-v8a":
        libs.extend([
            f"lib/{abi}/libadrenotools.so",
            f"lib/{abi}/libhook_impl.so",
            f"lib/{abi}/libfile_redirect_hook.so",
            f"lib/{abi}/libmain_hook.so",
            # Starling arm64-v8a release builds use `-C prefer-dynamic` + `libemutls.so`:
            # every dynamic Rust crate and emulated-TLS runtime in `lib/arm64-v8a/` MUST be staged!
            f"lib/{abi}/libemutls.so",
            f"lib/{abi}/libstd-0123456789abcdef.so",
            f"lib/{abi}/libsunrise_mod_host-fedcba9876543210.so",
        ])
    with zipfile.ZipFile(apk_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for lib in libs:
            zf.writestr(lib, b"\x7fELFfixture-native-library")
        for inner_zip in ("assets/prepare-kit.zip", "assets/lowbudget.zip", "assets/StarlingVisuals.zip"):
            buf_path = apk_path.parent / Path(inner_zip).name
            with zipfile.ZipFile(buf_path, "w") as nested:
                nested.writestr("manifest.json", '{"version": "0.9.1"}')
            zf.write(buf_path, inner_zip)
            buf_path.unlink()
        zf.writestr("assets/diagnostic-fonts/Geist-Regular.ttf", b"\x00\x01\x00\x00font")
        zf.writestr("assets/diagnostic-fonts/Geist-SemiBold.ttf", b"\x00\x01\x00\x00font")


class AndroidRustBundleTests(unittest.TestCase):
    def test_pinned_starling_v091_digests_are_complete(self) -> None:
        self.assertEqual(fetch_starling_apk.RELEASE_TAG, "v0.9.1")
        for abi in ("arm64-v8a", "armeabi-v7a", "x86", "x86_64"):
            spec = fetch_starling_apk.PINNED_APKS[abi]
            self.assertEqual(len(spec["sha256"]), 64)
            self.assertTrue(all(c in "0123456789abcdef" for c in spec["sha256"]))
            self.assertGreater(spec["size"], 50_000_000)

    def test_build_bundles_official_v091_apk_without_custom_engine_rebuild(self) -> None:
        build = (ROOT / "tools/android_build.py").read_text(encoding="utf-8")
        self.assertIn("fetch_starling_apk.fetch_and_stage(", build)
        self.assertNotIn("volt_engine_ui", build)
        self.assertNotIn("remove_stock_rust_dylibs", build)
        self.assertNotIn("save_sunrise_crash_symbols", build)
        self.assertIn("'.local/android/native-symbols/sunrise'", build)
        self.assertFalse((ROOT / "tools/volt_engine_ui.py").exists())
        self.assertFalse((ROOT / "packaging/android/engine-ui").exists())
        self.assertEqual(
            fetch_starling_apk.RELEASE_BASE_URL,
            "https://github.com/starling-client/starling/releases/download/v0.9.1",
        )
        self.assertEqual(
            fetch_starling_apk.PINNED_APKS,
            {
                "arm64-v8a": {
                    "filename": "starling-0.9.1-arm64-v8a.apk",
                    "size": 95136497,
                    "sha256": "80e89b49419097390dc481e032faaaed467a53fb681b8de5a5c721dd263aaf2f",
                },
                "armeabi-v7a": {
                    "filename": "starling-0.9.1-armeabi-v7a.apk",
                    "size": 55809964,
                    "sha256": "cc5b39b720dcdafe17878493faa447988c81194c4948ebd539c19445e7bf2996",
                },
                "x86": {
                    "filename": "starling-0.9.1-x86.apk",
                    "size": 72161164,
                    "sha256": "4d3bc1ffe347bf4c8fb0c7df6a6fe5d1c2ab8bf1cead1b90903869dfb5582c08",
                },
                "x86_64": {
                    "filename": "starling-0.9.1-x86_64.apk",
                    "size": 66709400,
                    "sha256": "ae6ffee36b5d452a078f2a3e7671161c7166b104cb6a25d6d82323f01f4472b4",
                },
            },
        )

    def test_fixture_apk_unpacks_all_native_libs_including_dylibs_and_passes_release_audit(self) -> None:
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            fixture_apk = tmp / "starling-0.9.1-arm64-v8a.apk"
            _make_fixture_starling_apk(fixture_apk, "arm64-v8a")

            jni_dir = tmp / "jni" / "arm64-v8a"
            jni_dir.mkdir(parents=True, exist_ok=True)
            # Volt+'s own launcher library must be preserved when staging/replacing Starling APKs.
            (jni_dir / "libhorizon_android.so").write_bytes(b"\x7fELFvolt")
            # Stale third-party .so from an older Starling APK must be cleaned up automatically.
            (jni_dir / "libold_stale_crate.so").write_bytes(b"\x7fELFstale")

            assets_dir = tmp / "assets"
            assets_dir.mkdir(parents=True)
            # Replacing the bundle clears tracked Starling files, preserving unrelated/Volt assets.
            (assets_dir / "old-starling-bundle.zip").write_bytes(b"stale payload")
            (assets_dir / "keep-custom-runtime.txt").write_bytes(b"custom staged content")
            (assets_dir / "engine-data.zip").write_bytes(b"Volt Plus resource data")
            manifest = assets_dir.parent / f'.{assets_dir.name}.starling-assets.json'
            manifest.write_text(json.dumps({"schema": 1, "assets": ["old-starling-bundle.zip"]}))
            result = fetch_starling_apk.stage_from_apk(
                fixture_apk, "arm64-v8a", jni_dir, assets_dir, verify_hash=False
            )

            for expected_lib in (
                "libsunrise_android.so",
                "libstarling_java.so",
                "libadrenotools.so",
                "libemutls.so",
                "libstd-0123456789abcdef.so",
                "libsunrise_mod_host-fedcba9876543210.so",
            ):
                self.assertIn(expected_lib, result["libraries"])
                self.assertTrue((jni_dir / expected_lib).is_file())

            with zipfile.ZipFile(fixture_apk) as source:
                for library in result['libraries']:
                    self.assertEqual((jni_dir / library).read_bytes(),
                                     source.read(f'lib/arm64-v8a/{library}'))
            self.assertTrue((jni_dir / "libhorizon_android.so").is_file())
            self.assertFalse((jni_dir / "libold_stale_crate.so").exists())
            self.assertTrue((assets_dir / "prepare-kit.zip").is_file())
            self.assertTrue((assets_dir / "StarlingVisuals.zip").is_file())
            self.assertFalse((assets_dir / "old-starling-bundle.zip").exists())
            self.assertEqual((assets_dir / "keep-custom-runtime.txt").read_bytes(), b"custom staged content")
            self.assertEqual((assets_dir / "engine-data.zip").read_bytes(), b"Volt Plus resource data")
            self.assertTrue(manifest.is_file())

            # Simulate the final Volt Plus APK containing both Volt+ and bundled `rust` assets/libs.
            merged_apk = tmp / "volt-plus-bundled.apk"
            with zipfile.ZipFile(merged_apk, "w") as out_apk:
                out_apk.writestr("AndroidManifest.xml", b"binary-manifest")
                out_apk.writestr("classes.dex", b"dex")
                for so in sorted(jni_dir.glob("*.so")):
                    out_apk.write(so, f"lib/arm64-v8a/{so.name}")
                for asset in sorted(assets_dir.rglob("*")):
                    if asset.is_file():
                        rel = asset.relative_to(assets_dir).as_posix()
                        if rel not in {"engine-data.zip", "keep-custom-runtime.txt"}:
                            out_apk.write(asset, f"assets/{rel}")
                engine_zip = tmp / "engine-data.zip"
                with zipfile.ZipFile(engine_zip, "w") as eng:
                    eng.writestr("registries.json", "{}")
                out_apk.write(engine_zip, "assets/engine-data.zip")
                out_apk.writestr("assets/LICENSE.txt", (ROOT / "LICENSE").read_bytes())

            sys.path.insert(0, str(ROOT / "tools"))
            report = check_android_release.inspect_payload(merged_apk, public=True)
            self.assertEqual(report["findings"], [])

    def test_rejected_apk_does_not_clear_existing_staged_assets(self) -> None:
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            valid_apk = tmp / "valid.apk"
            _make_fixture_starling_apk(valid_apk, "arm64-v8a")
            invalid_apk = tmp / "invalid.apk"
            with zipfile.ZipFile(valid_apk) as source, zipfile.ZipFile(invalid_apk, "w") as target:
                for info in source.infolist():
                    if info.filename != "assets/prepare-kit.zip":
                        target.writestr(info, source.read(info.filename))

            jni_dir = tmp / "jni"
            jni_dir.mkdir()
            existing_starling_lib = jni_dir / "libstarling_java.so"
            existing_starling_lib.write_bytes(b"known-good native library")
            volt_lib = jni_dir / "libhorizon_android.so"
            volt_lib.write_bytes(b"Volt Plus native library")

            assets_dir = tmp / "assets"
            assets_dir.mkdir()
            existing = assets_dir / "prepare-kit.zip"
            existing.write_bytes(b"known-good staged asset")
            with self.assertRaisesRegex(ValueError, "missing required assets"):
                fetch_starling_apk.stage_from_apk(
                    invalid_apk, "arm64-v8a", jni_dir, assets_dir, verify_hash=False
                )
            self.assertEqual(existing.read_bytes(), b"known-good staged asset")
            self.assertEqual(existing_starling_lib.read_bytes(), b"known-good native library")
            self.assertEqual(volt_lib.read_bytes(), b"Volt Plus native library")

    def test_default_staging_cleanup_preserves_reserved_and_dexopt_assets(self) -> None:
        with tempfile.TemporaryDirectory() as tmp_str:
            original_root = fetch_starling_apk.ROOT
            try:
                fetch_starling_apk.ROOT = Path(tmp_str)
                assets_dir = Path(tmp_str) / ".local/android/gradle-assets"
                assets_dir.mkdir(parents=True)
                (assets_dir / "stale-starling.bin").write_bytes(b"stale")
                (assets_dir / "engine-data.zip").write_bytes(b"Volt Plus")
                (assets_dir / "dexopt").mkdir()
                (assets_dir / "dexopt/baseline.prof").write_bytes(b"profile")

                fetch_starling_apk.clean_staged_starling_assets(assets_dir)

                self.assertFalse((assets_dir / "stale-starling.bin").exists())
                self.assertEqual((assets_dir / "engine-data.zip").read_bytes(), b"Volt Plus")
                self.assertEqual((assets_dir / "dexopt/baseline.prof").read_bytes(), b"profile")
            finally:
                fetch_starling_apk.ROOT = original_root

    def test_replaceable_dropin_override_discovery(self) -> None:
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            override_apk = tmp / "starling-custom.apk"
            _make_fixture_starling_apk(override_apk, "armeabi-v7a")
            jni_dir = tmp / "jni"
            assets_dir = tmp / "assets"
            res = fetch_starling_apk.fetch_and_stage(
                "armeabi-v7a",
                jni_dir=jni_dir,
                assets_dir=assets_dir,
                apk_override=override_apk,
            )
            self.assertEqual(res["apk"], str(override_apk))
            self.assertIn("libsunrise_android.so", res["libraries"])

    def test_starling_runtime_classes_and_manifest_wiring(self) -> None:
        app_manifest = (ROOT / "packaging/android/AndroidManifest.xml").read_text(encoding="utf-8")
        runtime_manifest = (ROOT / "packaging/android/starling-runtime/AndroidManifest.xml").read_text(encoding="utf-8")
        self.assertIn('android:name="io.github.juanluci.starling.GameActivity"', runtime_manifest)
        self.assertIn('android:name="io.github.juanluci.starling.LauncherActivity"', runtime_manifest)
        self.assertIn('android:name="io.github.juanluci.starling.DiagnosticsActivity"', runtime_manifest)
        self.assertIn('android:name="io.github.juanluci.starling.WorkService"', runtime_manifest)
        self.assertIn('android:name="io.github.juanluci.starling.UpdateProvider"', runtime_manifest)
        self.assertIn('android:value="sunrise_android"', runtime_manifest)
        self.assertIn('android:value="starling_on_create"', runtime_manifest)
        self.assertIn('android:theme="@style/Starling.Game"', runtime_manifest)
        self.assertNotIn('android:mimeType="application/json"', runtime_manifest)
        self.assertIn('android:process=":rust"', runtime_manifest)
        self.assertIn('android:name="dev.horizon.android.HorizonActivity"', app_manifest)

        # The Android runtime is the official 0.9.1 Java host, staged as a dedicated library
        # module; Volt Plus owns only the launcher and native-library staging glue.
        starling_pkg = ROOT / "packaging/android/starling-runtime/java/io/github/juanluci/starling"
        required_java = (
            "GameActivity.java", "StarlingActivity.java", "LauncherActivity.java",
            "DiagnosticsActivity.java", "WorkService.java", "TextMirror.java",
            "DisplayPreferences.java", "NativeMods.java", "StartupRecovery.java",
            "SunriseImport.java", "UpdateProvider.java", "GameFolder.java",
            "GameFolderProvider.java",
        )
        for filename in required_java:
            java_file = starling_pkg / filename
            self.assertTrue(java_file.is_file(), f"Missing upstream runtime class {filename}")
            rel_path = java_file.relative_to(ROOT).as_posix()
            self.assertFalse(check_public_tree.prohibited(rel_path), f"Prohibited {rel_path}")

        starling_activity = (starling_pkg / "StarlingActivity.java").read_text(encoding="utf-8")
        self.assertIn("public String versionName()", starling_activity)
        self.assertIn("getPackageInfo(getPackageName(), 0).versionName", starling_activity)
        self.assertNotIn("void preferRefreshRate(final float hz)", starling_activity)
        self.assertNotIn("writeSealedAccountSecret", starling_activity)
        # Direct-game launch anchors Starling's bootstrap root to getFilesDir(), prepares
        # launcher-play before native startup, preserves EXTRA_GAME_FOLDER on restart, and
        # returns in-game "Launcher" restarts back to Volt Plus instead of Starling's dashboard.
        self.assertIn("context.getFilesDir().getAbsolutePath()", starling_activity)
        self.assertNotIn("selected : sharedFolder(this)", starling_activity)
        self.assertLess(
            starling_activity.index("prepareDirectGameLaunch(this);"),
            starling_activity.index("onStorage(gameFolder());"),
        )
        self.assertIn("again.putExtra(EXTRA_GAME_FOLDER, gameFolder());", starling_activity)
        self.assertIn('"dev.horizon.android.HorizonActivity"', starling_activity)
        self.assertIn("protected void onNewIntent(Intent intent)", starling_activity)

        launcher_activity = (starling_pkg / "LauncherActivity.java").read_text(encoding="utf-8")
        self.assertNotIn("private boolean alive(int pid)", launcher_activity)
        self.assertIn('new File("/proc/" + after).exists()', launcher_activity)
        self.assertIn("StarlingActivity.consumeLauncherOpen(this)", launcher_activity)
        self.assertIn("StarlingActivity.openHostLauncher(this)", launcher_activity)
        self.assertIn("StarlingActivity.directGameIntent(this, requested)", launcher_activity)
        self.assertNotIn("new Intent(this, GameActivity.class)", launcher_activity)

        diagnostics_activity = (starling_pkg / "DiagnosticsActivity.java").read_text(encoding="utf-8")
        self.assertIn("StarlingActivity.directGameIntent(DiagnosticsActivity.this, null)", diagnostics_activity)
        self.assertNotIn("new Intent(DiagnosticsActivity.this, GameActivity.class)", diagnostics_activity)

        runtime_gradle = (ROOT / "packaging/android/starling-runtime/build.gradle").read_text(encoding="utf-8")
        app_gradle = (ROOT / "packaging/android/build.gradle").read_text(encoding="utf-8")
        settings = (ROOT / "packaging/android/settings.gradle").read_text(encoding="utf-8")
        self.assertIn("com.android.library", runtime_gradle)
        self.assertIn("implementation project(':starling-runtime')", app_gradle)
        self.assertIn("include ':starling-runtime'", settings)
        generated_colors = (ROOT / "packaging/android/starling-runtime/res/values/starling-colors.xml").read_text(encoding="utf-8")
        for color in ("starling_page", "starling_rule", "starling_ink", "starling_ink_soft", "starling_accent", "starling_on_accent"):
            self.assertIn(f'name="{color}"', generated_colors)
        self.assertTrue(check_public_tree.prohibited("packaging/android/java/dev/horizon/android/OtherActivity.java"))

        pages = (ROOT / "crates/horizon-client/src/android/launcher_pages.rs").read_text(encoding="utf-8")
        self.assertIn('"Play rust"', pages)
        launcher = (ROOT / "crates/horizon-client/src/android/launcher.rs").read_text(encoding="utf-8")
        self.assertIn("crate::rust_handoff::launch(&handoff)?;", launcher)

    def test_android_rust_game_uses_the_launcher_game_directory(self) -> None:
        catalog = (ROOT / "crates/horizon-client/src/android/catalog.rs").read_text(encoding="utf-8")
        handoff = (ROOT / "crates/horizon-client/src/android/rust_handoff.rs").read_text(encoding="utf-8")
        launcher = (ROOT / "crates/horizon-client/src/android/launcher.rs").read_text(encoding="utf-8")
        self.assertNotIn('home.join("Rust")', catalog)
        self.assertIn('lines.push("--game-dir".into());', handoff)
        self.assertIn("lines.push(handoff.game_home.to_string_lossy().into_owned());", handoff)
        # Volt-only BackgroundMode values are normalized for Starling v0.9.1's Config::load
        # (so it does not unwrap_or_default to open_directly = false) and restored on reload.
        self.assertIn('"volt_background_mode"', handoff)
        self.assertIn('matches!(mode, "solid" | "gradient")', handoff)
        self.assertIn('"volt_background_mode"', catalog)
        # Tapping Play while background session pre-warm is running queues launch on completion.
        action = launcher[launcher.index("fn action(&mut self, events: &ActiveEventLoop)"):]
        self.assertIn("if self.session_worker.is_some()", action[:800])
        self.assertIn("self.launching = true;", action[:800])


if __name__ == "__main__":
    unittest.main()
