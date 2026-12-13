"""Guard the source-to-APK boundary that previously discarded the Nemesis UI."""
import json
import tomllib
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
ENGINE = ROOT / 'starling-engine/crates'


class NemesisPackagingTests(unittest.TestCase):
    def test_source_engine_replaces_downloaded_engine_before_gradle_packaging(self):
        source = (ROOT / 'tools/android_build.py').read_text()
        fetch = source.index('starling_result = fetch_starling_apk.fetch_and_stage(')
        compile_engine = source.index("'-p', 'sunrise-android'")
        install = source.index("shutil.copyfile(engine_library, staging / 'libsunrise_android.so')", fetch)
        gradle = source.index("run(gradle_cmd", install)
        self.assertLess(compile_engine, fetch)
        self.assertLess(compile_engine, install)
        self.assertLess(install, gradle)
        self.assertIn("engine_target = target_dir / 'nemesis'", source)

    def test_engine_workspace_members_exist_in_export(self):
        workspace = ROOT / 'starling-engine'
        data = tomllib.loads((workspace / 'Cargo.toml').read_text())
        for member in data['workspace']['members']:
            if '*' not in member:
                self.assertTrue((workspace / member / 'Cargo.toml').is_file(), member)

    def test_menu_only_hub_guards_both_drawing_and_touch(self):
        source = (ENGINE / 'sunrise-client/src/android_control_ui.rs').read_text()
        self.assertEqual(source.count('if !settings.show_control_hub || !self.control_button_visible {'), 2)
        game = (ENGINE / 'sunrise-client-gameplay/src/game/starling/mobile_controls/mod.rs').read_text()
        self.assertIn('control_button_visible = in_menu', game)
        self.assertIn('self.client.mobile.ui.floating_menu = false', game)

    def test_options_have_no_video_or_credits_navigation(self):
        source = (ENGINE / 'sunrise-client-render/src/options_ui/layout.rs').read_text()
        main = source.split('Page::Main => {', 1)[1].split('Page::Credits => {', 1)[0]
        self.assertNotIn('Page::Video', main)
        self.assertNotIn('Page::Credits', main)
        self.assertIn('sunrise.pages.open.sunrise_settings', main)

    def test_browse_has_category_rail_and_no_gameplay_scroll_target(self):
        source = (ENGINE / 'sunrise-client-gameplay/src/game/starling/mod_catalog.rs').read_text()
        self.assertIn('fn sidebar_width(w: f32)', source)
        self.assertIn('let left = sidebar_width(ui.w) + MARGIN', source)
        self.assertIn('at[0] > sidebar_width(w as f32 / d)', source)
        self.assertIn('Act::Shelf(shelf)', source)

    def test_visible_names_and_browse_translation(self):
        lang = json.loads((ENGINE / 'sunrise-client/assets/sunrise/lang/en_us.json').read_text())
        self.assertEqual(lang['Catalog'], 'Browse')
        self.assertEqual(lang['sunrise.pages.open.sunrise_settings'], 'Nemesis Settings...')
        manifest = (ROOT / 'starling-engine/extras/mods/controllers/sunrise-mod.toml').read_text()
        self.assertIn('name = "Nemesis Controllers"', manifest)


if __name__ == '__main__':
    unittest.main()
