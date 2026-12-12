"""Regressions for launcher startup, display preferences and debug-only builds."""
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
def text(path):
    return (ROOT / path).read_text(encoding='utf-8')

class AndroidStabilityTests(unittest.TestCase):
    def test_screen_flag_is_applied_through_activity_and_reapplied_on_resume(self):
        rust = text('crates/horizon-client/src/android/native_ime.rs')
        method = rust.split('    fn apply_screen(', 1)[1].split('    fn apply(', 1)[0]
        self.assertIn('"updateKeepScreenOn"', method)
        self.assertNotIn('call_static_method', method)
        activity = text('packaging/android/java/dev/horizon/android/HorizonActivity.java')
        self.assertIn('setKeepScreenOnFlag(this, enable)', activity)
        resume = activity.split('@Override protected void onResume()', 1)[1].split('@Override protected void onDestroy()', 1)[0]
        self.assertIn('applyKeepScreenOn(getWindow())', resume)

    def test_ready_status_is_cached_but_invalidated_on_install_completion(self):
        launcher = text('crates/horizon-client/src/android/launcher.rs')
        self.assertIn('checked.elapsed() < Duration::from_secs(2)', launcher)
        self.assertIn('self.worker = None;\n            self.installed_cache = None;', launcher)
        self.assertIn('if !suspended && self.focused {', launcher)
        pages = text('crates/horizon-client/src/android/launcher_pages.rs')
        self.assertIn('let installed = self.installed_for_display();', pages)

    def test_android_respects_fps_cap_with_vsync_off(self):
        options = text('crates/horizon-client/src/game/options.rs')
        fps = options.split('pub(super) fn framerate_limit(&self)', 1)[1]
        self.assertIn('framerate_limit(self.settings.max_fps as i32, context)', fps)
        self.assertNotIn('self.settings.max_fps.max(260)', fps)
        limiter = fps.split('pub(super) fn limit_frame(&mut self)', 1)[1]
        self.assertNotIn('!self.settings.vsync', limiter)
        self.assertIn('end_frame(&mut self.limiter, limit', limiter)

    def test_debug_only_branch_does_not_trigger_release(self):
        debug = text('.github/workflows/volt-plus-debug.yml')
        release = text('.github/workflows/volt-plus.yml')
        branch = 'arena/d8a7f449-volt-plus'
        self.assertIn(branch, debug.split('  workflow_dispatch:', 1)[0])
        self.assertNotIn(branch, release.split('  workflow_dispatch:', 1)[0])
        self.assertNotIn("github.ref == 'refs/heads/" + branch + "'", release.split('    runs-on:', 1)[0])

if __name__ == '__main__':
    unittest.main()
