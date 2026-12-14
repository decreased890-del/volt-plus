"""Source-contract checks for the pinned engine patch and Android handoff boundaries.
Native CI compiles these paths; device input/network behavior requires device tests.
"""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
PATCH = (ROOT / 'packaging/android/engine-ui/volt-ui.patch').read_text()
HANDOFF = (ROOT / 'crates/horizon-client/src/android/rust_handoff.rs').read_text()


class FollowupContracts(unittest.TestCase):
    def test_browse_preserves_real_catalog_actions(self):
        self.assertIn('const LIST_X: f32 = SIDE_W + 24.0', PATCH)
        self.assertIn('at[0] >= LIST_X && at[1] >= HEAD_H', PATCH)
        self.assertIn('Act::Shelf(shelf)', PATCH)
        for fake in ['Performance Tools', 'World Utilities', 'Controller Support']:
            self.assertNotIn(fake, PATCH)
        # Presentation patch must not delete installation/removal/update logic.
        for line in PATCH.splitlines():
            if line.startswith('-') and not line.startswith('---'):
                self.assertNotIn('catalog_install(', line)
                self.assertNotIn('catalog_remove(', line)
                self.assertNotIn('auto_updates_on(', line)

    def test_controls_preserve_original_settings_routing(self):
        self.assertIn('pub minecraft: bool', PATCH)
        self.assertIn('self.atlas.font.glyph(ch)', PATCH)
        self.assertIn('dy + dh - 38.0, side_w - 20.0, 28.0', PATCH)
        self.assertIn('"Choose MCPE or GoyControl, then edit its layout."', PATCH)
        self.assertIn('self.atlas.font.take_patches()', PATCH)
        # Styling must be opt-in, not a global replacement of gameplay rendering.
        self.assertIn('minecraft: false', PATCH)

    def test_four_binding_imports_survive_runtime_press_and_release(self):
        self.assertIn('+    pub fourth_key: String', PATCH)
        self.assertIn('+        for t in [&self.key, &self.second_key, &self.third_key, &self.fourth_key]', PATCH)
        self.assertIn('self.custom_fingers.insert(id, owned)', PATCH)
        self.assertIn('for token in tokens.into_iter().rev()', PATCH)
        self.assertIn('action:horizon.toggle_keyboard', PATCH)
        self.assertIn('action:horizon.open_menu', PATCH)

    def test_controls_sync_before_launcher_load_and_before_game_launch(self):
        launcher = (ROOT / 'crates/horizon-client/src/android/launcher.rs').read_text()
        self.assertLess(launcher.index('rust_handoff::sync_control_settings(&game_home)'),
                        launcher.index('let touch_file = game_home.join("horizon-touch.json")'))
        self.assertIn('if rt > lt', HANDOFF)
        self.assertIn('"-launcher.json" | "-touch.json"', HANDOFF)
        self.assertIn('sync_control_settings(&handoff.game_home)?;', HANDOFF)
        self.assertIn('target.with_extension("handoff.partial")', HANDOFF)

    def test_directory_provider_and_open_folder_share_player_path(self):
        host = (ROOT / 'packaging/android/java/dev/horizon/android/HorizonActivity.java').read_text()
        runtime = (ROOT / 'packaging/android/starling-runtime/java/io/github/juanluci/starling/StarlingActivity.java').read_text()
        provider = (ROOT / 'packaging/android/starling-runtime/java/io/github/juanluci/starling/GameFolderProvider.java').read_text()
        self.assertIn('final String storageFolder, final String playerFolder', host)
        self.assertIn('StandardCopyOption.ATOMIC_MOVE', host)
        for text in [host, runtime]: self.assertIn('".volt-player-folder"', text)
        self.assertIn('playerDocuments(this).idOf(target)', runtime)
        self.assertIn('new GameFolder(new File(selected), true)', runtime)
        self.assertIn('StarlingActivity.playerDocuments(context)', provider)
        self.assertIn('launch_rust(&handoff.private_home, &handoff.game_home)', HANDOFF)
        # Changing which path is advertised must not migrate/delete worlds.
        self.assertNotIn('deleteRecursively', host)

    def test_accounts_and_appearance_are_profile_keyed_atomic_and_fail_closed(self):
        self.assertIn('fn sync_accounts_to_rust(private_home: &Path, offline_name: &str) -> Result<String, String>', HANDOFF)
        self.assertIn('write_account_metadata(&rust_dir, &rust_accounts)?;', HANDOFF)
        self.assertIn('accounts.handoff.partial', HANDOFF)
        self.assertIn('all.insert(profile_key.to_owned()', HANDOFF)
        self.assertIn('"wardrobe": {', HANDOFF)
        self.assertIn('"cape": cape_choice', HANDOFF)
        self.assertIn('sync_appearance_to_rust(&handoff.private_home, &handoff.game_home, &profile_key)?;', HANDOFF)
        self.assertIn('"ely{uuid}"', HANDOFF)
        self.assertIn('"offline:{sanitized_offline}"', HANDOFF)

    def test_startup_does_not_reapply_or_overwrite_game_preferences(self):
        catalog = (ROOT / 'crates/horizon-client/src/android/catalog.rs').read_text()
        self.assertIn('.volt-applied-overrides.json', catalog)
        early = catalog[catalog.index('pub fn apply_experimental_to_game'):]
        self.assertLess(early.index('Some(overrides.as_str())'), early.index('Settings::load(&options_path)'))
        self.assertIn('if options_path.is_file() && !marker.exists()', early)
        self.assertIn('if to.exists() { continue; }', HANDOFF)
        self.assertIn('starling_game_directory()', catalog)
        self.assertIn('if !destination.exists()', catalog)

    def test_browse_uses_reference_composition_not_full_blue_fill(self):
        self.assertNotIn('+        ui.fill(0.0, 0.0, w, h, color::hex(0x38_47_62', PATCH)
        self.assertIn('Find, install and manage content for your game.', PATCH)
        self.assertIn('r[0]+18.0', PATCH)

    def test_recording_requires_consent_and_cleans_partial_outputs(self):
        java = ROOT / 'packaging/android/starling-runtime/java/io/github/juanluci/starling'
        ui = (java / 'GameRecording.java').read_text()
        service = (java / 'GameRecordingService.java').read_text()
        manifest = (ROOT / 'packaging/android/starling-runtime/AndroidManifest.xml').read_text()
        for choices in ['"480", "720", "1080", "1440"', '"30", "60", "90", "120", "144"']:
            self.assertIn(choices, ui)
        self.assertIn('createScreenCaptureIntent()', ui)
        self.assertIn('areSizeAndRateSupported', service)
        self.assertIn('IS_PENDING, 0', service)
        self.assertIn('else if (!valid) getContentResolver().delete', service)
        self.assertIn('Control-free capture is not supported', ui)
        self.assertIn('FOREGROUND_SERVICE_MEDIA_PROJECTION', manifest)
        self.assertIn('GameRecordingService.finishNow()', (java / 'StarlingActivity.java').read_text())
