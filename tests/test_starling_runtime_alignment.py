"""Regressions for the bundled Starling v0.9.2 runtime and Android world-entry stability.

The attached logs stop one second after the first movement packet with no Rust panic or
tombstone. Low memory was one lead (890 MiB RSS, 298 MiB free), but the v0.9.2 build still
crashed with 270 MiB free. Upstream issue starling-client/starling#1229 matches the GPU and
failure: a SIGSEGV in the Mali-G57 Vulkan driver's `create_compute_pipeline`. These checks keep
the runtime aligned, preserve Volt+'s low-memory safeguards, and require the bundled game
process to start on the OpenGL ES workaround instead of the crashing Vulkan path.
"""
from pathlib import Path
import importlib.util
import unittest

ROOT = Path(__file__).resolve().parents[1]


def text(path):
    return (ROOT / path).read_text(encoding="utf-8")


def load_tool(name):
    path = ROOT / "tools" / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(module)
    return module


class StarlingRuntimeAlignmentTests(unittest.TestCase):
    def test_runtime_engine_and_java_host_are_all_v092(self):
        fetch = load_tool("fetch_starling_apk")
        self.assertEqual(fetch.RELEASE_TAG, "v0.9.2")

        activity = text("packaging/android/java/io/github/juanluci/starling/StarlingActivity.java")
        self.assertIn('return "0.9.2";', activity)
        self.assertIn("public void preferRefreshRate(final float hz)", activity)

        android = text("starling-engine/crates/sunrise-client/src/android.rs")
        self.assertIn('"preferRefreshRate"', android)
        self.assertIn('"(F)V"', android)

        launcher = text("packaging/android/java/io/github/juanluci/starling/LauncherActivity.java")
        self.assertIn("import android.app.ActivityManager;", launcher)
        self.assertIn("alive(after)", launcher)
        self.assertIn("private boolean alive(int pid)", launcher)

        # v0.9.2's small-GPU atlas fixes must be present in the custom engine source.
        atlas = text("starling-engine/crates/sunrise-client-render/src/hud/atlas/starling.rs")
        self.assertIn("SUNRISE_GPU_TEXTURE_SIDE", atlas)
        atlas_pack = text(
            "starling-engine/crates/sunrise-client-render/src/hud/atlas_pack/starling.rs"
        )
        self.assertIn("fn padded_border(", atlas_pack)

        # Volt+'s earlier Android OOM changes must survive the v0.9.2 sync.
        sprites = text("starling-engine/crates/sunrise-client-render/src/sprites.rs")
        self.assertIn("DEFAULT_TEXTURE_BUDGET: u64 = 4 << 20", sprites)
        perspective = text(
            "starling-engine/crates/sunrise-client-gameplay/src/game/interface/perspective.rs"
        )
        self.assertIn("tick_animated_cape()", perspective)

    def test_low_memory_and_background_release_rebuildable_caches(self):
        game_handler = text(
            "starling-engine/crates/sunrise-client-gameplay/src/game/runtime/window_handler.rs"
        )
        self.assertIn("fn memory_warning(", game_handler)
        self.assertIn("r.release_memory()", game_handler)
        self.assertIn("sunrise_threads::release_free_memory()", game_handler)

        app_handler = text(
            "starling-engine/crates/sunrise-client-gameplay/src/game/runtime/loading_screen.rs"
        )
        self.assertIn("fn memory_warning(", app_handler)
        self.assertIn("loading.release_memory()", app_handler)
        self.assertIn("Step::Ready(game) => {", app_handler)
        self.assertIn("sunrise_threads::release_free_memory()", app_handler)

        loading = text(
            "starling-engine/crates/sunrise-client-gameplay/src/game/runtime/loading_screen/starling.rs"
        )
        self.assertIn("pub(super) fn release_memory(", loading)
        self.assertIn("self.release_memory()", loading)

        renderer = text("starling-engine/crates/sunrise-client-render/src/gfx/memory_pressure.rs")
        self.assertIn("pub fn release_memory(", renderer)
        self.assertIn("drop_spares()", renderer)
        self.assertIn("world_post.release_memory()", renderer)
        self.assertIn("section_uploads.finish(&encoder)", renderer)

        arena = text("starling-engine/crates/sunrise-client-render/src/gfx/arena.rs")
        self.assertIn("pub fn drop_spares(", arena)
        readback = text("starling-engine/crates/sunrise-client-render/src/gfx/readback.rs")
        self.assertIn("pub fn release(", readback)
        world_post = text("starling-engine/crates/sunrise-client-render/src/gfx/world_post.rs")
        self.assertIn("pub fn release_memory(", world_post)
        boot = text("starling-engine/crates/sunrise-client-render/src/gfx/boot.rs")
        self.assertIn("pub fn release_memory(", boot)

        ha_launcher = text("starling-engine/crates/sunrise-client/src/ha_launcher/launcher.rs")
        self.assertIn("fn memory_warning(", ha_launcher)
        self.assertIn("renderer.release_memory()", ha_launcher)
        self.assertIn("sunrise_threads::release_free_memory()", ha_launcher)
        ha_game = text("starling-engine/crates/sunrise-client/src/ha_launcher/game.rs")
        self.assertIn("pub fn release_memory(", ha_game)

    def test_mali_g57_world_crash_uses_opengl_es(self):
        handoff = text("crates/horizon-client/src/android/rust_handoff.rs")
        self.assertIn('lines.push("SUNRISE_GRAPHICS_API=opengl".into());', handoff)
        self.assertIn('lines.push("WGPU_BACKEND=gl".into());', handoff)
        self.assertIn("starling-client/starling#1229", handoff)

        blacklist = text(
            "starling-engine/crates/sunrise-client-render/src/gfx/device/starling.rs"
        )
        self.assertIn("pub(crate) fn mali_g57_vulkan_crashes(", blacklist)
        self.assertIn('gpu.contains("Mali-G57")', blacklist)
        device = text("starling-engine/crates/sunrise-client-render/src/gfx/device.rs")
        self.assertIn("mali_g57_vulkan_crashes(name)", device)
        rust_tests = text(
            "starling-engine/crates/sunrise-client-render/src/gfx/tests/starling.rs"
        )
        self.assertIn("v1.r32p1-01eac0", rust_tests)

    def test_debug_workflow_builds_this_branch_without_touching_releases(self):
        debug = text(".github/workflows/volt-plus-debug.yml")
        release = text(".github/workflows/volt-plus.yml")
        branch = "arena/d8386102-volt-plus"
        self.assertIn(branch, debug.split("  workflow_dispatch:", 1)[0])
        self.assertIn(
            "github.ref == 'refs/heads/" + branch + "'", debug.split("    runs-on:", 1)[0]
        )
        self.assertNotIn(branch, release)
        self.assertIn("'starling-engine/**'", debug)
        self.assertIn("test_starling_runtime_alignment.py", debug)


if __name__ == "__main__":
    unittest.main()
