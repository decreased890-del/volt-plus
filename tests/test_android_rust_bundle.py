"""Tests for bundling prebuilt Starling v0.9.2 into Volt Plus as `rust` and direct-play handoff."""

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
                nested.writestr("manifest.json", '{"version": "0.9.2"}')
            zf.write(buf_path, inner_zip)
            buf_path.unlink()
        zf.writestr("assets/diagnostic-fonts/Geist-Regular.ttf", b"\x00\x01\x00\x00font")
        zf.writestr("assets/diagnostic-fonts/Geist-SemiBold.ttf", b"\x00\x01\x00\x00font")


class AndroidRustBundleTests(unittest.TestCase):
    def test_pinned_starling_v092_digests_are_complete(self) -> None:
        self.assertEqual(fetch_starling_apk.RELEASE_TAG, "v0.9.2")
        for abi in ("arm64-v8a", "armeabi-v7a", "x86", "x86_64"):
            spec = fetch_starling_apk.PINNED_APKS[abi]
            self.assertEqual(len(spec["sha256"]), 64)
            self.assertTrue(all(c in "0123456789abcdef" for c in spec["sha256"]))
            self.assertGreater(spec["size"], 50_000_000)

    def test_fixture_apk_unpacks_all_native_libs_including_dylibs_and_passes_release_audit(self) -> None:
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            fixture_apk = tmp / "starling-0.9.2-arm64-v8a.apk"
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
        manifest = (ROOT / "packaging/android/AndroidManifest.xml").read_text(encoding="utf-8")
        self.assertNotIn("REQUEST_INSTALL_PACKAGES", manifest)
        self.assertNotIn("MANAGE_EXTERNAL_STORAGE", manifest)
        self.assertIn('android:name="io.github.juanluci.starling.GameActivity"', manifest)
        self.assertIn('android:label="rust"', manifest)
        self.assertIn('android:process=":rust"', manifest)
        self.assertIn('android:value="sunrise_android"', manifest)
        self.assertIn('android:value="starling_on_create"', manifest)
        self.assertIn('android:theme="@style/Starling.Game"', manifest)
        self.assertIn('android:name="io.github.juanluci.starling.LauncherActivity"', manifest)
        self.assertIn('android:mimeType="application/json"', manifest)
        self.assertIn('android:exported="true"', manifest)
        self.assertIn('android:name="io.github.juanluci.starling.DiagnosticsActivity"', manifest)
        self.assertIn('android:name="io.github.juanluci.starling.WorkService"', manifest)
        self.assertIn('android:name="io.github.juanluci.starling.UpdateProvider"', manifest)

        # Ensure Starling's exact JNI-bound host classes exist in the Java source tree.
        starling_pkg = ROOT / "packaging/android/java/io/github/juanluci/starling"
        for required_java in (
            "GameActivity.java",
            "StarlingActivity.java",
            "LauncherActivity.java",
            "DiagnosticsActivity.java",
            "WorkService.java",
            "TextMirror.java",
            "DisplayPreferences.java",
            "NativeMods.java",
            "StartupRecovery.java",
            "SunriseImport.java",
            "UpdateProvider.java",
            "GameFolder.java",
            "GameFolderMigration.java",
            "GameFolderProvider.java",
        ):
            java_file = starling_pkg / required_java
            self.assertTrue(java_file.is_file(), f"Missing {required_java}")
            rel_path = java_file.relative_to(ROOT).as_posix()
            self.assertFalse(check_public_tree.prohibited(rel_path), f"Prohibited {rel_path}")

        starling_activity = (starling_pkg / "StarlingActivity.java").read_text(encoding="utf-8")
        self.assertIn('return "0.9.2";', starling_activity)
        self.assertIn("void preferRefreshRate(final float hz)", starling_activity)
        launcher_activity = (starling_pkg / "LauncherActivity.java").read_text(encoding="utf-8")
        self.assertIn("private boolean alive(int pid)", launcher_activity)
        self.assertIn("getRunningAppProcesses()", launcher_activity)
        controls_source = (ROOT / "starling-engine/crates/sunrise-client/src/android_control_ui.rs").read_text(encoding="utf-8")
        self.assertIn("pub const VOLT_CUSTOM_OVERLAYS_ENABLED: bool = false;", controls_source)

        self.assertTrue(
            check_public_tree.prohibited("packaging/android/java/dev/horizon/android/OtherActivity.java")
        )

        # Verify Starling.Game style and diagnostic/folder resources are present.
        styles_xml = (ROOT / "packaging/android/res/values/styles.xml").read_text(encoding="utf-8")
        styles_v31_xml = (ROOT / "packaging/android/res/values-v31/styles.xml").read_text(encoding="utf-8")
        starling_res_xml = (ROOT / "packaging/android/res/values/starling.xml").read_text(encoding="utf-8")
        self.assertIn('style name="Starling.Game"', styles_xml)
        self.assertIn('style name="Starling.Game"', styles_v31_xml)
        self.assertIn('string name="open_folder_failed"', starling_res_xml)
        self.assertIn('color name="starling_page"', starling_res_xml)

        pages = (ROOT / "crates/horizon-client/src/android/launcher_pages.rs").read_text(encoding="utf-8")
        self.assertIn('"Play rust"', pages)

        launcher = (ROOT / "crates/horizon-client/src/android/launcher.rs").read_text(encoding="utf-8")
        self.assertIn("crate::rust_handoff::launch(&handoff)?;", launcher)

    def test_volt_plus_uses_a_dedicated_rust_root_and_offers_safe_migration(self) -> None:
        migration = (ROOT / "packaging/android/java/io/github/juanluci/starling/GameFolderMigration.java").read_text(encoding="utf-8")
        provider = (ROOT / "packaging/android/java/io/github/juanluci/starling/GameFolderProvider.java").read_text(encoding="utf-8")
        catalog = (ROOT / "crates/horizon-client/src/android/catalog.rs").read_text(encoding="utf-8")
        intro = (ROOT / "packaging/android/java/dev/horizon/android/IntroActivity.java").read_text(encoding="utf-8")
        self.assertIn('new File(context.getFilesDir(), FOLDER)', migration)
        self.assertIn('"Migrate game files"', migration)
        self.assertIn('"Start fresh"', migration)
        self.assertIn(".setCancelable(false)", migration)
        self.assertIn("deleteGameData(activity.getFilesDir())", migration)
        self.assertIn("new GameFolder(GameFolderMigration.root(getContext()), false)", provider)
        self.assertIn('let rust = home.join("Rust")', catalog)
        self.assertIn("GameFolderMigration.offer(this, this::launchLauncher)", intro)


if __name__ == "__main__":
    unittest.main()
