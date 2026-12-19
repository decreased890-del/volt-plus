"""Guard launcher wallpaper policy for memory-constrained Android devices."""
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class WallpaperPlaybackRegression(unittest.TestCase):
    def test_low_memory_does_not_disable_video(self):
        source = (ROOT / 'crates/horizon-client/src/android/launcher.rs').read_text()
        policy = source.split('fn live_wallpaper_disabled(&self)', 1)[1].split('fn launcher_wallpaper_size', 1)[0]
        self.assertIn('self.wallpaper_fallback_disabled', policy)
        self.assertNotIn('total_ram_mib()', policy)
        self.assertNotIn('target_pointer_width', policy)
        self.assertIn('640.0 / size[0]', source)
        self.assertIn('Duration::from_millis(100)', source)

    def test_engine_patch_does_not_automatically_cap_shader_resolution(self):
        patch = (ROOT / 'packaging/android/engine-ui/volt-ui.patch').read_text()
        section = patch.split('--- a/crates/sunrise-client-gameplay/src/game/interface/shader_packs/starling.rs', 1)[1].split('diff --git', 1)[0]
        self.assertIn('-                chosen.min(sunrise_client::graphics::auto_shader_scale())', section)
        self.assertNotIn('+                chosen.min(sunrise_client::graphics::auto_shader_scale())', section)


if __name__ == '__main__':
    unittest.main()
