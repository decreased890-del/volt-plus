"""Scope and preparation checks for the three-screen Volt UI batch."""
import hashlib
import importlib.util
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('volt_engine_ui', ROOT / 'tools/volt_engine_ui.py')
ui = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ui)


class VoltUiTests(unittest.TestCase):
    def test_patch_changes_only_loading_and_settings_branding(self):
        text = ui.PATCH.read_text()
        paths = {line[6:] for line in text.splitlines() if line.startswith('+++ b/')}
        self.assertEqual(paths, {
            'crates/sunrise-client/src/ui_theme.rs',
            'crates/sunrise-client/src/android_control_theme.rs',
            'crates/sunrise-client-render/src/settings_shell.rs',
            'crates/sunrise-client/assets/sunrise/lang/en_us.json',
        })
        self.assertEqual(text.count('+    if cfg!(target_os = "android") || logs.is_empty() {'), 2)
        self.assertIn('"Volt +", "Minecraft on Android, in Rust"', text)
        self.assertIn('Text::literal(if cfg!(target_os = "android") { "Volt +" }', text)
        self.assertIn('+  "sunrise.pages.open.sunrise_settings": "Volt Settings...",', text)
        self.assertIn('+  "Sunrise Preset": "Volt + Preset",', text)

    def test_original_options_buttons_are_not_removed(self):
        text = ui.PATCH.read_text()
        self.assertNotIn('options_ui/layout.rs', text)
        self.assertNotIn('Page::Video', text)
        self.assertNotIn('Page::Credits', text)
        self.assertNotIn('entries.iter().copied().filter', text)

    def fixture(self, directory, name=None):
        archive = directory / 'starling-source.tar.gz'
        root = f'starling-{ui.SOURCE_COMMIT}'
        with tarfile.open(archive, 'w:gz') as out:
            value = b'old\n'
            member = tarfile.TarInfo(name or f'{root}/test.txt')
            member.size = len(value)
            out.addfile(member, io.BytesIO(value))
        diff = directory / 'test.patch'
        diff.write_text('--- a/test.txt\n+++ b/test.txt\n@@ -1 +1 @@\n-old\n+new\n')
        return archive, diff

    def test_archive_is_verified_patch_is_applied_and_preparation_is_idempotent(self):
        with tempfile.TemporaryDirectory() as temp:
            cache = Path(temp)
            archive, diff = self.fixture(cache)
            with patch.object(ui, 'SOURCE_SHA256', ui.digest(archive)), patch.object(ui, 'PATCH', diff), \
                    patch.object(ui.urllib.request, 'urlopen', side_effect=AssertionError('unexpected network')):
                first = ui.prepare_source(cache)
                self.assertEqual((first / 'test.txt').read_text(), 'new\n')
                self.assertEqual(ui.prepare_source(cache), first)

    def test_archive_path_traversal_is_refused(self):
        with tempfile.TemporaryDirectory() as temp:
            cache = Path(temp)
            archive, diff = self.fixture(cache, '../escape.txt')
            with patch.object(ui, 'SOURCE_SHA256', ui.digest(archive)), patch.object(ui, 'PATCH', diff):
                with self.assertRaisesRegex(ValueError, 'Unsafe source archive path'):
                    ui.prepare_source(cache)

    def test_bad_download_checksum_is_not_accepted(self):
        with tempfile.TemporaryDirectory() as temp, \
                patch.object(ui.urllib.request, 'urlopen', return_value=io.BytesIO(b'bad archive')):
            with self.assertRaisesRegex(ValueError, 'checksum mismatch'):
                ui.prepare_source(temp)
            self.assertFalse((Path(temp) / 'starling-source.tar.gz').exists())

    def test_packaging_installs_patched_library_after_upstream_staging(self):
        source = (ROOT / 'tools/android_build.py').read_text()
        stage = source.index('starling_result = fetch_starling_apk.fetch_and_stage(')
        build = source.index('volt_engine_ui.build(', stage)
        install = source.index("shutil.copyfile(engine_library, staging / 'libsunrise_android.so')", build)
        self.assertLess(stage, build)
        self.assertLess(build, install)
        self.assertLess(install, source.index('run(gradle_cmd', install))
        helper = (ROOT / 'tools/volt_engine_ui.py').read_text()
        self.assertIn("'--locked', '-p', 'sunrise-android'", helper)


if __name__ == '__main__':
    unittest.main()
