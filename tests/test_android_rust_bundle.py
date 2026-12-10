"""Tests for bundling prebuilt Starling v0.9.1 into Volt Plus as `rust` and direct-play handoff."""

from __future__ import annotations

import importlib.util
import shutil
import subprocess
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

    def test_fixture_apk_unpacks_all_native_libs_and_assets_and_passes_release_audit(self) -> None:
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            fixture_apk = tmp / "starling-0.9.1-arm64-v8a.apk"
            _make_fixture_starling_apk(fixture_apk, "arm64-v8a")

            jni_dir = tmp / "jni" / "arm64-v8a"
            assets_dir = tmp / "assets"
            result = fetch_starling_apk.stage_from_apk(
                fixture_apk, "arm64-v8a", jni_dir, assets_dir, verify_hash=False
            )

            self.assertIn("libsunrise_android.so", result["libraries"])
            self.assertIn("libstarling_java.so", result["libraries"])
            self.assertIn("libadrenotools.so", result["libraries"])
            self.assertTrue((jni_dir / "libsunrise_android.so").is_file())
            self.assertTrue((assets_dir / "prepare-kit.zip").is_file())
            self.assertTrue((assets_dir / "StarlingVisuals.zip").is_file())

            # Simulate the final Volt Plus APK containing both Volt+ and bundled `rust` assets/libs.
            merged_apk = tmp / "volt-plus-bundled.apk"
            with zipfile.ZipFile(merged_apk, "w") as out_apk:
                out_apk.writestr("AndroidManifest.xml", b"binary-manifest")
                out_apk.writestr("classes.dex", b"dex")
                out_apk.writestr("lib/arm64-v8a/libhorizon_android.so", b"\x7fELFvolt")
                out_apk.writestr("lib/arm64-v8a/librust_bridge.so", b"\x7fELFbridge")
                for so in sorted(jni_dir.glob("*.so")):
                    out_apk.write(so, f"lib/arm64-v8a/{so.name}")
                for asset in sorted(assets_dir.rglob("*")):
                    if asset.is_file():
                        rel = asset.relative_to(assets_dir).as_posix()
                        out_apk.write(asset, f"assets/{rel}")
                engine_zip = tmp / "engine-data.zip"
                with zipfile.ZipFile(engine_zip, "w") as eng:
                    eng.writestr("registries.json", "{}")
                out_apk.write(engine_zip, "assets/engine-data.zip")
                out_apk.writestr("assets/LICENSE.txt", (ROOT / "LICENSE").read_bytes())

            sys.path.insert(0, str(ROOT / "tools"))
            report = check_android_release.inspect_payload(merged_apk, public=True)
            self.assertEqual(report["findings"], [])

    def test_rust_bridge_c_compiles_cleanly_and_exports_all_jni_symbols(self) -> None:
        gcc = shutil.which("gcc") or shutil.which("cc")
        if not gcc:
            self.skipTest("No host C compiler available")
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            # Minimal standalone jni.h stub to verify C syntax, types, and exported symbol names
            # when an Android NDK sysroot is not present on the host runner.
            (tmp / "jni.h").write_text(
                """
                #ifndef JNI_H_STUB
                #define JNI_H_STUB
                typedef void* jobject;
                typedef jobject jclass;
                typedef jobject jstring;
                typedef int jint;
                typedef unsigned char jboolean;
                typedef struct JNINativeInterface_* JNIEnv;
                #define JNIEXPORT __attribute__((visibility("default")))
                #define JNICALL
                #endif
                """,
                encoding="utf-8",
            )
            stub_sunrise = tmp / "sunrise_stub.c"
            stub_sunrise.write_text(
                """
                #include <stddef.h>
                #include "jni.h"
                void starling_on_create(void *a, void *s, size_t n) { (void)a; (void)s; (void)n; }
                JNIEXPORT void JNICALL Java_io_github_juanluci_starling_StarlingActivity_onStorage(JNIEnv *e, jclass c, jstring f) { (void)e; (void)c; (void)f; }
                JNIEXPORT void JNICALL Java_io_github_juanluci_starling_StarlingActivity_nativeDocumentResult(JNIEnv *e, jobject a, jint r, jint res, jstring u) { (void)e; (void)a; (void)r; (void)res; (void)u; }
                JNIEXPORT void JNICALL Java_io_github_juanluci_starling_StarlingActivity_onImeHeight(JNIEnv *e, jclass c, jint p) { (void)e; (void)c; (void)p; }
                JNIEXPORT void JNICALL Java_io_github_juanluci_starling_StarlingActivity_onSafeInsets(JNIEnv *e, jclass c, jint l, jint t, jint r, jint b) { (void)e; (void)c; (void)l; (void)t; (void)r; (void)b; }
                JNIEXPORT void JNICALL Java_io_github_juanluci_starling_StarlingActivity_onPointerCaptureLost(JNIEnv *e, jclass c) { (void)e; (void)c; }
                JNIEXPORT void JNICALL Java_io_github_juanluci_starling_TextMirror_onMirrorEdit(JNIEnv *e, jclass c, jstring t, jint cur, jint anc, jint gen) { (void)e; (void)c; (void)t; (void)cur; (void)anc; (void)gen; }
                JNIEXPORT void JNICALL Java_io_github_juanluci_starling_TextMirror_onMirrorAction(JNIEnv *e, jclass c) { (void)e; (void)c; }
                JNIEXPORT void JNICALL Java_io_github_juanluci_starling_TextMirror_onMirrorKey(JNIEnv *e, jclass c, jint code) { (void)e; (void)c; (void)code; }
                JNIEXPORT jstring JNICALL Java_io_github_juanluci_starling_DiagnosticsActivity_makeReport(JNIEnv *e, jobject a, jstring pf, jstring gf, jboolean ex) { (void)e; (void)a; (void)pf; (void)gf; (void)ex; return 0; }
                """,
                encoding="utf-8",
            )
            so_out = tmp / "librust_bridge.so"
            subprocess.run(
                [
                    gcc,
                    "-O2",
                    "-shared",
                    "-fPIC",
                    "-Wall",
                    "-Wextra",
                    "-Werror",
                    f"-I{tmp}",
                    str(ROOT / "packaging/android/native/rust_bridge.c"),
                    str(stub_sunrise),
                    "-o",
                    str(so_out),
                ],
                check=True,
            )
            nm = shutil.which("nm")
            if nm:
                symbols = subprocess.check_output([nm, "-D", str(so_out)], text=True)
                for expected in (
                    "rust_on_create",
                    "Java_dev_horizon_android_RustActivity_onStorage",
                    "Java_dev_horizon_android_RustActivity_nativeDocumentResult",
                    "Java_dev_horizon_android_RustActivity_onImeHeight",
                    "Java_dev_horizon_android_RustActivity_onSafeInsets",
                    "Java_dev_horizon_android_RustActivity_onPointerCaptureLost",
                    "Java_dev_horizon_android_RustActivity_00024TextMirror_onMirrorEdit",
                    "Java_dev_horizon_android_RustActivity_00024TextMirror_onMirrorAction",
                    "Java_dev_horizon_android_RustActivity_00024TextMirror_onMirrorKey",
                    "Java_dev_horizon_android_RustActivity_makeReport",
                ):
                    self.assertIn(expected, symbols)

    def test_manifest_and_direct_play_wiring(self) -> None:
        manifest = (ROOT / "packaging/android/AndroidManifest.xml").read_text(encoding="utf-8")
        self.assertNotIn("starling", manifest.lower())
        self.assertNotIn("REQUEST_INSTALL_PACKAGES", manifest)
        self.assertIn('android:name="dev.horizon.android.RustActivity"', manifest)
        self.assertIn('android:label="rust"', manifest)
        self.assertIn('android:process=":rust"', manifest)
        self.assertIn('android:value="rust_bridge"', manifest)
        self.assertIn('android:value="rust_on_create"', manifest)

        pages = (ROOT / "crates/horizon-client/src/android/launcher_pages.rs").read_text(encoding="utf-8")
        self.assertIn('"Play rust"', pages)

        launcher = (ROOT / "crates/horizon-client/src/android/launcher.rs").read_text(encoding="utf-8")
        self.assertIn("crate::rust_handoff::launch(&handoff)?;", launcher)

        # Ensure public-tree check allows RustActivity.java while continuing to reject unknown Java files.
        self.assertFalse(check_public_tree.prohibited("packaging/android/java/dev/horizon/android/RustActivity.java"))
        self.assertTrue(check_public_tree.prohibited("packaging/android/java/dev/horizon/android/OtherActivity.java"))


if __name__ == "__main__":
    unittest.main()
