"""A window surface the driver refuses (`ERROR_NATIVE_WINDOW_IN_USE_KHR`) must
never end the process: the source has to keep the recovery paths that turned
that panic into an error, a retry and a report."""

import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def _read(rel: str) -> str:
    return (ROOT / rel).read_text(encoding="utf-8")


class AndroidSurfaceRecoveryTests(unittest.TestCase):
    def test_wgpu_hal_reports_a_refused_android_surface_as_an_error(self) -> None:
        source = _read("third_party/wgpu-hal/src/vulkan/instance.rs")
        start = source.index("fn create_surface_android(")
        end = source.index("fn create_surface_from_hwnd(", start)
        body = source[start:end]
        self.assertNotIn('.expect("AndroidSurface failed")', body)
        self.assertIn("create_android_surface(&info, None)", body)
        self.assertIn("crate::InstanceError::new(format!(", body)

    def test_every_surface_creation_goes_through_the_contained_helper(self) -> None:
        gfx = _read("crates/horizon-client-render/src/gfx.rs")
        compositor = _read("crates/horizon-client-render/src/gfx/compositor.rs")
        self.assertIn(
            "match crate::crash::contain(|| instance.create_surface(window.clone()))", gfx
        )
        # `create_surface` is the only place left that asks wgpu for a surface.
        self.assertEqual(gfx.count("instance.create_surface("), 1)
        self.assertNotIn("instance.create_surface(", compositor)

    def test_a_refused_surface_is_retried_and_then_reported(self) -> None:
        gfx = _read("crates/horizon-client-render/src/gfx.rs")
        self.assertIn("const SURFACE_RETRY_DELAY", gfx)
        self.assertIn("const SURFACE_RETRY_LIMIT", gfx)
        self.assertIn("self.surface_retry_at = Some(Instant::now() + SURFACE_RETRY_DELAY)", gfx)
        self.assertIn("if self.surface_retry_failures >= SURFACE_RETRY_LIMIT", gfx)
        # A surface that is still being asked for is not a suspended window.
        self.assertIn("if self.suspended && !surface_pending {", gfx)
        self.assertIn("if due {\n                    self.recreate_surface()?;", gfx)
        # Acquiring from a surface wgpu has no working configuration for panics
        # on its own error path.
        self.assertIn(
            "match crate::crash::contain(|| s.get_current_texture())", gfx
        )

    def test_the_launcher_drops_a_stopped_game_before_it_reopens_its_window(self) -> None:
        launcher = _read("crates/horizon-client/src/android/launcher.rs")
        drop_game = launcher.index("AssertUnwindSafe(|| drop(game))")
        restore = launcher.index("self.restore_launcher(events);", drop_game)
        self.assertLess(drop_game, restore)
        self.assertIn("fn open_guarded(", launcher)
        self.assertEqual(launcher.count("self.open_guarded(events)"), 2)
        self.assertNotIn("if let Err(error) = self.open(events)", launcher)

    def test_a_contained_panic_is_not_recorded_as_the_end_of_a_run(self) -> None:
        reports = _read("crates/horizon-client/src/android/exit_reports.rs")
        self.assertIn("horizon_client_render::crash::is_contained()", reports)
        self.assertIn("previous-rust-panic.txt", reports)
        crash = _read("crates/horizon-client-render/src/crash.rs")
        self.assertIn("pub fn is_contained() -> bool", crash)
        self.assertIn("pub fn trace_always(mark: &str)", crash)
        guard = _read("crates/horizon-client/src/shader_guard.rs")
        self.assertIn("performance/previous-rust-panic.txt", guard)
        for stage in ("surface:lost", "surface:recreate", "surface:deferred"):
            self.assertIn(f'"{stage}" =>', guard)

    def test_a_stopped_run_says_what_it_stopped_on(self) -> None:
        launcher = _read("crates/horizon-client/src/android/launcher.rs")
        guard = _read("crates/horizon-client/src/shader_guard.rs")
        self.assertIn("pub fn last_panic(home: &Path) -> Option<String>", guard)
        self.assertIn("pub fn stopped_run_report(", guard)
        self.assertIn("horizon_client::shader_guard::last_panic(&self.home)", launcher)
        self.assertIn("crate::diagnostics::tail(path, 1024 * 1024)", launcher)
        self.assertIn("self.last_run_open = true;", launcher)


if __name__ == "__main__":
    unittest.main()
