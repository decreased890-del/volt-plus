"""Original wallpaper downloads must match the supplied files byte-for-byte."""
import hashlib
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class WallpaperCatalogTest(unittest.TestCase):
    def test_manifest_matches_original_mp4s(self):
        source = (ROOT / "crates/horizon-client/src/android/wallpapers.rs").read_text()
        entries = re.findall(r'filename: "([^"]+)", size: ([\d_]+), sha256: "([0-9a-f]{64})"', source)
        self.assertEqual(len(entries), 5)
        for name, length, expected in entries:
            with self.subTest(name=name):
                data = (ROOT / "wallpapers" / name).read_bytes()
                self.assertEqual(len(data), int(length.replace("_", "")))
                self.assertEqual(hashlib.sha256(data).hexdigest(), expected)
                self.assertEqual(data[4:8], b"ftyp")

    def test_playback_uses_original_sources_display_sized_frames_and_stops_for_game(self):
        source = (ROOT / "crates/horizon-client/src/android/wallpapers.rs").read_text()
        self.assertEqual(source.count('width: 3840, height: 2160'), 3)
        self.assertEqual(source.count('width: 1920, height: 1080'), 2)
        player = (ROOT / "packaging/android/java/dev/horizon/android/WallpaperPlayer.java").read_text()
        self.assertIn('m.setLooping(true)', player)
        self.assertIn('surfaceTexture.setDefaultBufferSize(srcW, srcH)', player)
        self.assertIn('frameIntervalNanos = Math.max(0, r.frameMillis - 8)', player)
        self.assertIn('frame_size([item.width, item.height], viewport)',
                      (ROOT / "crates/horizon-client/src/android/launcher.rs").read_text())
        self.assertIn('GLES20.glReadPixels(0, 0, width, height', player)
        launcher = (ROOT / "crates/horizon-client/src/android/launcher.rs").read_text()
        self.assertIn('crate::native_ime::wallpaper_stop();', launcher)
        renderer = (ROOT / "crates/horizon-client-render/src/hud.rs").read_text()
        self.assertIn('Blend::Video | Blend::Linear => &self.pipeline', renderer)
        self.assertIn('label: Some("Launcher wallpaper video")', renderer)

    def test_the_video_plays_on_every_phone_and_comes_back_after_a_pause(self):
        launcher = (ROOT / "crates/horizon-client/src/android/launcher.rs").read_text()
        start = launcher.split("fn start_wallpaper(", 1)[1].split("fn recycle_wallpaper_buffer(", 1)[0]
        # No phone is left with a still picture for its memory or its 32-bit build.
        for block in ("total_ram_mib", "target_pointer_width", "is_low_ram_android", "disabled"):
            self.assertNotIn(block, start)
        recover = launcher.split("fn recover_renderer(", 1)[1].split("fn handle_redraw_requested(", 1)[0]
        self.assertIn("self.start_wallpaper();", recover)
        java = ROOT / "packaging/android/java/dev/horizon/android"
        activity = (java / "HorizonActivity.java").read_text()
        pause = activity.split("void onPause()", 1)[1].split("}", 1)[0]
        resume = activity.split("void onResume()", 1)[1].split("}", 1)[0]
        self.assertIn("WallpaperPlayer.get().onAppPause();", pause)
        self.assertIn("WallpaperPlayer.get().onAppResume();", resume)

    def test_no_unverified_or_partial_file_is_installed(self):
        source = (ROOT / "crates/horizon-client/src/android/wallpapers.rs").read_text()
        self.assertIn('take(item.size + 1)', source)
        self.assertLess(source.index('digest_file(&tmp, item.size)'), source.index('std::fs::rename(&tmp, &target)'))
        self.assertIn('std::fs::remove_file(&tmp)', source)


if __name__ == "__main__":
    unittest.main()
