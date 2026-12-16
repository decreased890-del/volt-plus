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

    def test_prepare_staging_for_engine_dual_engine_and_fallback(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            stock_entry = b'stock-v091-entry'
            for name in ['libhorizon_android.so', 'libemutls.so', 'libsunrise_mod_host.so',
                         'libstd-0123456789abcdef.so', 'libc++_shared.so']:
                (root / name).write_bytes(b'x')
            (root / 'libsunrise_android.so').write_bytes(stock_entry)
            self.assertTrue(ui.has_stock_store_dylibs(root))
            self.assertTrue(ui.prepare_staging_for_engine(root, 'arm64-v8a'))
            self.assertEqual((root / ui.STOCK_LIBRARY).read_bytes(), stock_entry)
            self.assertFalse((root / 'libsunrise_android.so').exists())
            self.assertTrue((root / 'libemutls.so').is_file())
            self.assertTrue((root / 'libsunrise_mod_host.so').is_file())
            self.assertTrue((root / 'libstd-0123456789abcdef.so').is_file())

        # Non-arm64 ABIs strip stale stock runtime and Rust dylibs.
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in ['libhorizon_android.so', 'libemutls.so', 'libstd-0123456789abcdef.so',
                         'libsunrise_android.so', ui.STOCK_LIBRARY]:
                (root / name).touch()
            self.assertFalse(ui.prepare_staging_for_engine(root, 'armeabi-v7a'))
            self.assertEqual(
                sorted(p.name for p in root.iterdir()),
                ['libhorizon_android.so', 'libsunrise_android.so'],
            )

        # arm64-v8a without dynamic store dylibs strips Rust dylibs and returns False.
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in ['libsunrise_android.so', 'libstd-0123456789abcdef.so']:
                (root / name).touch()
            self.assertFalse(ui.has_stock_store_dylibs(root))
            self.assertFalse(ui.prepare_staging_for_engine(root, 'arm64-v8a'))
            self.assertEqual(sorted(p.name for p in root.iterdir()), ['libsunrise_android.so'])

    def test_patch_is_limited_to_reviewed_ui_files(self):
        patch = ui.PATCH.read_text()
        self.assertEqual(patch.count('--- a/'), 79)
        self.assertEqual(patch.count('--- /dev/null'), 3)
        for expected in ['("Volt",', 'Volt Settings...', 'Page::Video | Page::Credits',
                         'cfg!(target_os = "android") || logs.is_empty()',
                         'sunrise.pages.settings', 'CONTROL STUDIO',
                         'VOLT_STOCK_RUNTIME', 'VOLT_STOCK_RUNTIME_ACTIVE',
                         '8eb271b31629aa7941618596b70ca93fc576fcb5',
                         'TRUST CHECK', 'Compile failed', 'draw_satin_bar', 'draw_step_row',
                         'draw_wavey_cape', 'cape_anim_frames', 'controls_range',
                         'pub struct RecordTarget', 'set_record_window', 'catalog_fetch_visible_icons',
                         'START RECORDING', 'Without Controls (Clean)', 'Select All ON',
                         'In game audio', 'Mic + audio', 'MUSIC\'S', '"MODS"',
                         'pub const MOD_COUNT: usize = 50;', 'volt-client-mods.json',
                         'volt-mod-logos.rgba', 'init_volt_music', 'volt-touch.json',
                         'pub const MOD_SOURCES: [ModSource; MOD_COUNT]',
                         'api.modrinth.com/v2/projects?ids=',
                         '.volt-mod-icons', 'pub fn get_mod_icon(',
                         'pub fn fullbright_night_vision(', 'pub fn no_distance_fog(',
                         'pub fn zoom_sensitivity_scale(', 'pub fn auto_sprint_active(',
                         'pub fn set_fire_overlay_style(', 'OpenModsHudEditor',
                         'fn draw_compass_strip(', 'pub fn handle_hud_editor_touch(',
                         'pub fn handle_zoom_pill_touch(',
                         'self.client.settings.touch = self.client.mobile.controls.settings.clone();',
                         'Now: Volt %s from the APK, without native mods.',
                         'Now: Volt %s from the APK, with native mods: %s.',
                         'Now: Volt %s with %s, compiled %s.',
                         'earlier install of Volt',
                         'apply_slider_drag_settings',
                         'prefer_slider_track',
                         'active_menu_blur',
                         'kept_menu_blur_radius',
                         'prime_from_cache_and_refresh',
                         'pub fn pick_music_files(']:
            self.assertIn(expected, patch)
        for unwanted in ['LauncherActivity', 'access_token', 'refresh_token',
                         '--- a/crates/sunrise-client-render/src/options_ui/layout.rs',
                         '+    fishing:', '+    mining:', '+    Switch,',
                         'src("better-clouds"', 'src("subtle-effects"', 'src("real-life-time"']:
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
        self.assertEqual(len(ui.MOD_LOGOS.read_bytes()), 320 * 160 * 4)
        self.assertIn('include_bytes!("../assets/volt/volt-mark.rgba")', patch)
        self.assertIn('include_bytes!("../assets/volt/volt-mod-logos.rgba")', patch)
        self.assertIn('VOLT_MARK_SIZE: u32 = 128', patch)
        self.assertIn('fn image_raw(', patch)
        self.assertIn('pub fn image_tinted(', patch)
        self.assertIn('pub fn image_subrect_tinted(', patch)
        # Overlay button stays hidden during active gameplay and visible in menus/pause.
        self.assertIn('let non_gameplay = self.pad_in_menu() || self.player.is_none() || self.pause;', patch)
        # Launcher button removed from Control Studio header (done/mode remain).
        self.assertNotIn('+fn hub_launcher_button(', patch)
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

    def test_stock_runtime_gate_and_return_to_volt_ui(self):
        java_dir = ROOT / 'packaging/android/starling-runtime/java/io/github/juanluci/starling'
        native_mods = (java_dir / 'NativeMods.java').read_text()
        starling_activity = (java_dir / 'StarlingActivity.java').read_text()
        horizon_activity = (ROOT / 'packaging/android/java/dev/horizon/android/HorizonActivity.java').read_text()
        platform_rs = (ROOT / 'crates/horizon-client/src/android/platform.rs').read_text()
        launcher_rs = (ROOT / 'crates/horizon-client/src/android/launcher.rs').read_text()
        launcher_pages = (ROOT / 'crates/horizon-client/src/android/launcher_pages.rs').read_text()
        patch = (ROOT / 'packaging/android/engine-ui/volt-ui.patch').read_text()

        for token in (
            'STOCK_APK = "stock-apk"',
            'sunrise-native-mods',
            'sunrise-mods.txt',
            'hasInstalledNativeModFiles',
            'readDisabledMods',
            'static void clearStock(Context context)',
            'Volt updated, so native mods were paused',
        ):
            self.assertIn(token, native_mods)

        self.assertIn('Os.unsetenv(GAME_LIBRARY);', starling_activity)
        self.assertIn('public static boolean isStockRuntimePending(Context context, String playerDir)', starling_activity)
        self.assertIn('public static void clearStockRuntime(Context context)', starling_activity)
        self.assertIn('Running base Rust v0.9.1 for active native mods', starling_activity)

        self.assertIn('public boolean isStockRuntimePending(final String playerFolder)', horizon_activity)
        self.assertIn('public void clearStockRuntime()', horizon_activity)
        self.assertIn('pub fn is_stock_runtime_pending(', platform_rs)
        self.assertIn('pub fn clear_stock_runtime()', platform_rs)
        self.assertIn('fn stock_runtime_pending_for_display(', launcher_rs)
        self.assertIn('Action::ClearStockRuntime', launcher_pages)
        self.assertIn('Return to Volt UI', launcher_pages)
        self.assertIn('"stock-apk"', patch)
