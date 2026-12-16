import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
import volt_engine_ui as ui


class VoltUiTests(unittest.TestCase):
    def test_upstream_tls_environment(self):
        upstream = SimpleNamespace(PAGE_FLAGS='-C link-arg=-Wl,-z,max-page-size=16384',
            BUILD_ID_FLAGS='-C link-arg=-Wl,--build-id=sha1', TLS_FLAGS='-Z has-thread-local=yes',
            emutls_runtime=lambda ndk, abi: '/ndk/runtime.a')
        original = {'CARGO_TARGET_DIR': '/cache', 'RUSTFLAGS': '-C debuginfo=1'}
        env = ui.build_environment(original, upstream, Path('/ndk'), 'arm64-v8a')
        self.assertEqual(env['RUSTC_BOOTSTRAP'], '1')
        self.assertEqual(env['CARGO_INCREMENTAL'], '0')
        self.assertIn('has-thread-local=yes', env['CARGO_ENCODED_RUSTFLAGS'])
        self.assertIn('link-arg=/ndk/runtime.a', env['CARGO_ENCODED_RUSTFLAGS'])
        self.assertNotIn('RUSTFLAGS', env)
        self.assertEqual(original['RUSTFLAGS'], '-C debuginfo=1')
        with self.assertRaises(ValueError):
            ui.build_environment(dict(original, RUSTFLAGS='-C prefer-dynamic'), upstream, Path('/ndk'), 'arm64-v8a')

    def test_removes_only_stock_rust_libraries(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            keep = ['libhorizon_android.so', 'libstarling_java.so', 'libadrenotools.so', 'libsunrise_android.so', 'libc++_shared.so']
            remove = ['libstd-0123456789abcdef.so', 'libsunrise_mod_host-fedcba9876543210.so', 'libemutls.so']
            for name in keep + remove:
                (root / name).touch()
            ui.remove_stock_rust_dylibs(root)
            self.assertEqual(sorted(p.name for p in root.iterdir()), sorted(keep))

    def test_page_alignment(self):
        ui.verify_page_alignment(' LOAD 0x0 0x0 0x0 0x2000 0x2000 R E 0x4000')
        for headers in ['', ' LOAD 0x0 0x0 0x0 0x2000 0x2000 R E 0x1000']:
            with self.assertRaises(ValueError):
                ui.verify_page_alignment(headers)

    def test_patch_is_limited_to_reviewed_ui_files(self):
        patch = ui.PATCH.read_text()
        self.assertEqual(patch.count('--- a/'), 15)
        for expected in ['("Volt",', 'Volt Settings...', 'Page::Video | Page::Credits',
                         'cfg!(target_os = "android") || logs.is_empty()',
                         'sunrise.pages.settings', 'CONTROL STUDIO']:
            self.assertIn(expected, patch)
        for unwanted in ['LauncherActivity', 'access_token', 'refresh_token',
                         '--- a/crates/sunrise-client-render/src/options_ui/layout.rs']:
            self.assertNotIn(unwanted, patch)

    def test_title_cleanup_disables_both_visual_and_input_paths(self):
        patch = ui.PATCH.read_text()
        self.assertIn('!cfg!(target_os = "android") && crate::accounts::in_game()', patch)
        self.assertIn('fn title_main(&self) -> bool', patch)
        self.assertIn('!cfg!(target_os = "android") && self.client', patch)
        self.assertIn('+name = "Controllers"', patch)
        self.assertIn('+  "Catalog": "Browse"', patch)
        self.assertIn('+        "Browse",', patch)
        # The mod's persistent ID must not be renamed: existing enable settings still work.
        self.assertNotIn('-id = "sunrise_controllers"', patch)

    def test_overlay_mark_and_control_studio_and_hotbar_gestures(self):
        patch = ui.PATCH.read_text()
        self.assertEqual(len(ui.MARK.read_bytes()), 128 * 128 * 4)
        self.assertIn('include_bytes!("../assets/volt/volt-mark.rgba")', patch)
        self.assertIn('VOLT_MARK_SIZE: u32 = 128', patch)
        self.assertIn('fn image_raw(', patch)
        self.assertIn('pub fn image_tinted(', patch)
        # Overlay stays visible in both gameplay and menus per settings.show_control_hub.
        self.assertNotIn('+            if self.pad_in_menu() {', patch)
        # Control Studio keeps extra toggles in Advanced tab and preserves save-button contrast.
        self.assertIn('struct RecLayout', patch)
        self.assertIn('"In-Game Animations"', patch)
        self.assertIn('"Pause in the Background"', patch)
        self.assertIn('Pause the game and its sound when Volt leaves the screen', patch)
        # Hotbar gestures: slide, 380ms hold to drop, 320ms double-tap to swap offhand.
        self.assertIn('struct MobileHotbarTouch', patch)
        self.assertIn('from_millis(380)', patch)
        self.assertIn('action:key.drop', patch)
        self.assertIn('from_millis(320)', patch)
        self.assertIn('action:key.swapOffhand', patch)
