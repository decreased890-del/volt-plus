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
        self.assertIn('+                    for extra in [second_key, third_key, fourth_key]', PATCH)
        self.assertIn('+                for extra in [&btn.second_key, &btn.third_key, &btn.fourth_key]', PATCH)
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
