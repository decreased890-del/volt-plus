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

    def test_patch_is_limited_to_reviewed_runtime_files(self):
        patch = ui.PATCH.read_text()
        self.assertEqual(patch.count('--- a/'), 108)
        self.assertEqual(patch.count('--- /dev/null'), 4)
        self.assertIn('--- a/crates/sunrise-client-gameplay/src/game/interface/options/starling.rs', patch)
        for expected in ['("Volt",', 'Volt Settings...', 'Page::Video | Page::Credits',
                         'cfg!(target_os = "android") || logs.is_empty()',
                         'sunrise.pages.settings', 'CONTROL STUDIO',
                         'VOLT_STOCK_RUNTIME', 'VOLT_STOCK_RUNTIME_ACTIVE',
                         '8eb271b31629aa7941618596b70ca93fc576fcb5',
                         'TRUST CHECK', 'Compile failed', 'draw_satin_bar', 'draw_step_row',
                         'android_satin_layout', 'draw_android_satin_screen',
                         'native_compile_progress', 'draw_satin_head', 'Retry sync',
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
                         'pub fn pick_music_files(',
                         'static VOLT_SETTINGS: SettingsColours = SettingsColours {',
                         'pub fn group_card(', 'pub(crate) enum GroupStyle',
                         'GroupStyle::Featured',
                         'let modern = cfg!(target_os = "android");']:
            self.assertIn(expected, patch)
        for unwanted in ['LauncherActivity', 'access_token', 'refresh_token',
                         '--- a/crates/sunrise-client-render/src/options_ui/layout.rs',
                         '+    fishing:', '+    mining:', '+    Switch,',
                         'src("better-clouds"', 'src("subtle-effects"', 'src("real-life-time"']:
            self.assertNotIn(unwanted, patch)

    def test_general_settings_redesign_keeps_cosmetics_local(self):
        patch = ui.PATCH.read_text()
        self.assertIn('fn group_style(&self, page: Tab, group: &str)', patch)
        self.assertIn('Tab::Graphics(graphics_ui::Page::General)', patch)
        self.assertIn('"Preset" => shell::GroupStyle::Featured', patch)
        self.assertIn('GroupStyle::Card', patch)

        settings = (ROOT / 'crates/horizon-client-render/src/settings.rs').read_text()
        self.assertIn('path.with_file_name("volt-cosmetics.json")', settings)
        self.assertIn('self.cosmetics.save(&dir.join("volt-cosmetics.json"))', settings)
        self.assertIn('assert!(!loaded.serialize().contains("cosmetic"));', settings)

    def test_local_cosmetics_are_persisted_and_rendered(self):
        patch = ui.PATCH.read_text()
        for expected in (
            'pub mod cosmetics;',
            'volt-cosmetics.json',
            'pub enum CosmeticCategory',
            'CosmeticSounds => &["Off"]',
            'Tab::Cosmetics',
            'CosmeticApplyCollection',
            'CosmeticApplyLoadout',
            'CosmeticSaveLoadout',
            'fn player_cosmetics_geometry(',
            'player_cosmetics_geometry(m, camera, alpha as f32, packed, out, false);',
            'self.player_cosmetics_geometry(&m, camera, 1.0, light, &mut verts, true);',
            'BlockInteractionEffects',
            'JoinRespawnTeleportEffects',
            'tint_player_vertices',
            'settings_file_round_trips_local_choices_and_loadouts',
            'cosmetics_rows_change_local_look_and_loadout',
            'Nothing here changes gameplay or is sent to a server.',
            'not part of packets, player metadata, or the server-facing options file.',
        ):
            self.assertIn(expected, patch)
        self.assertIn('self.cosmetics.save(&dir.join("volt-cosmetics.json"))', patch)
        self.assertIn('layer.2 = tint_cosmetic_color(layer.2, tint);', patch)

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
        self.assertIn('Action::ConfirmCompatRuntime', launcher_pages)
        self.assertIn('Return to Volt UI', launcher_pages)
        self.assertIn('"stock-apk"', patch)
        self.assertIn('COMPAT_OPT_IN = "compat-opt-in"', native_mods)
        self.assertIn('VOLT_LIBRARY = "libsunrise_volt.so"', native_mods)
        self.assertIn('readElf64Needed', native_mods)
        self.assertIn('activeMixinMods', native_mods)
        self.assertIn('isCompatOptedIn', native_mods)
        self.assertIn('clearCompatOptIn', native_mods)
        self.assertIn('NativeMods.voltLibrary(DiagnosticsActivity.this)', (java_dir / 'DiagnosticsActivity.java').read_text())
        self.assertIn('VOLT_ENTRY_LIBRARY', starling_activity)
        self.assertIn('pendingMixinMods', starling_activity)
        self.assertIn('enableCompatRuntime', starling_activity)
        self.assertIn('confirmCompatRuntime', horizon_activity)
        self.assertIn('pub fn pending_mixin_mods(', platform_rs)
        self.assertIn('pub fn confirm_compat_runtime(', platform_rs)
        self.assertIn('fn pending_mixins_for_display(', launcher_rs)
        for token in (
            'COMPAT_OPT_IN',
            'is_volt_dynamic_host',
            'elf64_needs_stock_host',
            'staged_mixin_mods',
            'EnableCompatAndRestart',
            'DisableCompatAndRestart',
            'needs_stock_mod_host',
            'running_volt_host',
            'MAX_SMASH_DUST_PARTICLES',
            'block_provider_options',
            'strip_prefix("minecraft:")',
            'predicted_equipment_modifiers',
        ):
            self.assertIn(token, patch)
        for forbidden in (
            '--- a/Cargo.toml',
            '--- a/Cargo.lock',
            '--- a/crates/sunrise-core/',
            '--- a/crates/sunrise-mod-api/',
            '--- a/crates/sunrise-mod-vocab/',
            '--- a/crates/sunrise-mod-runtime/',
            '--- a/crates/sunrise-mod-wasm/',
        ):
            self.assertNotIn(forbidden, patch)

    def test_volt_host_name_and_elf64_dyn_string_patching(self):
        import struct

        self.assertEqual(ui.volt_host_name('libsunrise_mod_host.so'), 'libsunrise_mod_volt.so')
        self.assertEqual(
            ui.volt_host_name('libsunrise_mod_host-0123456789abcdef.so'),
            'libsunrise_mod_volt-0123456789abcdef.so',
        )
        with self.assertRaises(ValueError):
            ui.volt_host_name('libsunrise_core.so')

        def make_elf(dynstr, dyn_entries, rodata=b'', dynsym_names=()):
            phoff = 64
            phnum = 2
            dyn_off = phoff + phnum * 56
            full_entries = [(5, 0), (10, len(dynstr)), *dyn_entries]
            str_off = dyn_off + (len(full_entries) + 1) * 16
            full_entries[0] = (5, str_off)
            dyn_bytes = b''.join(struct.pack('<qQ', t, v) for t, v in full_entries) + struct.pack('<qQ', 0, 0)
            ro_off = str_off + len(dynstr)
            sym_off = ro_off + len(rodata)
            sym_bytes = b''.join(struct.pack('<IBBHQQ', n, 0, 0, 0, 0, 0) for n in dynsym_names)
            sh_off = sym_off + len(sym_bytes) if dynsym_names else 0
            shnum = 1 if dynsym_names else 0
            sh_bytes = (
                struct.pack('<IIQQQQIIQQ', 0, 11, 0, 0, sym_off, len(sym_bytes), 0, 0, 8, 24)
                if dynsym_names else b''
            )
            total_load = ro_off + len(rodata)
            ehdr = bytearray(64)
            ehdr[0:4] = b'\x7fELF'
            ehdr[4] = 2
            ehdr[5] = 1
            struct.pack_into('<QQ', ehdr, 32, phoff, sh_off)
            struct.pack_into('<HHHH', ehdr, 54, 56, phnum, 64, shnum)
            ph_load = struct.pack('<IIQQQQQQ', 1, 5, 0, 0, 0, total_load, total_load, 0x4000)
            ph_dyn = struct.pack('<IIQQQQQQ', 2, 6, dyn_off, dyn_off, dyn_off, len(dyn_bytes), len(dyn_bytes), 8)
            return bytes(ehdr) + ph_load + ph_dyn + dyn_bytes + dynstr + rodata + sym_bytes + sh_bytes

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            # Same-length DT_SONAME + DT_NEEDED rewrite must leave identical .rodata literal intact.
            dynstr = b'\x00libsunrise_mod_host.so\x00libsunrise_android.so\x00liblog.so\x00'
            rodata = b'keep-literal:libsunrise_mod_host.so!'
            host_off = dynstr.index(b'libsunrise_mod_host.so')
            and_off = dynstr.index(b'libsunrise_android.so')
            log_off = dynstr.index(b'liblog.so')
            p = root / 'libsunrise_mod_volt.so'
            p.write_bytes(make_elf(dynstr, [(14, host_off), (1, log_off)], rodata=rodata))
            changes = ui.patch_elf64_dyn_strings(
                p, {'libsunrise_mod_host.so': 'libsunrise_mod_volt.so'}
            )
            self.assertEqual(changes, [(14, 'libsunrise_mod_host.so', 'libsunrise_mod_volt.so')])
            updated = p.read_bytes()
            self.assertIn(b'libsunrise_mod_volt.so\x00', updated)
            self.assertIn(rodata, updated)

            # Shrinking DT_SONAME works when unshared, and refuses when a suffix is referenced.
            p2 = root / 'libsunrise_volt.so'
            p2.write_bytes(make_elf(dynstr, [(14, and_off), (1, host_off)]))
            with self.assertRaises(ValueError):
                ui.patch_elf64_dyn_strings(p2, {'libsunrise_android.so': 'libsunrise_volt.so'})
            ui.patch_elf64_dyn_strings(
                p2, {'libsunrise_android.so': 'libsunrise_volt.so'}, tags=(14,), allow_shrink=True
            )
            self.assertIn(b'libsunrise_volt.so\x00\x00\x00\x00', p2.read_bytes())

            # Suffix reference in SHT_DYNSYM rejects shrink.
            p3 = root / 'shared.so'
            p3.write_bytes(make_elf(dynstr, [(14, and_off)], dynsym_names=(and_off + 11,)))
            with self.assertRaises(ValueError):
                ui.patch_elf64_dyn_strings(
                    p3, {'libsunrise_android.so': 'libsunrise_volt.so'}, tags=(14,), allow_shrink=True
                )

            # prepare_staging_for_engine removes stale libsunrise_volt.so / libsunrise_mod_volt*.so.
            stage = root / 'stage'
            stage.mkdir()
            for name in ('libsunrise_android.so', 'libemutls.so', 'libsunrise_mod_host.so',
                         'libsunrise_volt.so', 'libsunrise_mod_volt.so'):
                (stage / name).touch()
            self.assertTrue(ui.prepare_staging_for_engine(stage, 'arm64-v8a'))
            self.assertEqual(
                sorted(f.name for f in stage.iterdir()),
                ['libemutls.so', 'libsunrise_mod_host.so', 'libsunrise_stock.so'],
            )

    def test_dynamic_build_environment_is_isolated(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            base = {
                'HOME': str(root),
                'CARGO_ENCODED_RUSTFLAGS': '-C\x1ftarget-cpu=native',
                'CARGO_TARGET_DIR': '/tmp/should-not-leak',
                'CC_aarch64_linux_android': '/tmp/fake-clang',
                'STARLING_ONLINE': '1',
                'GIT_DIR': '/tmp/parent.git',
                'CARGO_BUILD_JOBS': '2',
            }
            staged = root / 'staged' / 'stage'
            env = ui.dynamic_build_environment(base, root / 'sdk', root / 'ndk', staged, prefer_dynamic=True)
            self.assertEqual(env['RUSTUP_TOOLCHAIN'], '1.99.1')
            self.assertEqual(env['RUSTFLAGS'], '-C prefer-dynamic')
            self.assertEqual(env['SUNRISE_GAME_BUILD_ID'], ui.SOURCE_COMMIT)
            self.assertEqual(env['SUNRISE_ANDROID_BUILD_COMMIT'], ui.SOURCE_COMMIT)
            self.assertEqual(env['SUNRISE_ANDROID_BUILD_DIRTY'], 'true')
            self.assertEqual(env['LANG'], 'C.UTF-8')
            self.assertEqual(env['GIT_CEILING_DIRECTORIES'], str(staged.resolve().parent))
            self.assertEqual(env['CARGO_BUILD_JOBS'], '2')
            for leaked in ('CARGO_ENCODED_RUSTFLAGS', 'CARGO_TARGET_DIR', 'CC_aarch64_linux_android',
                           'STARLING_ONLINE', 'GIT_DIR', 'GIT_WORK_TREE'):
                self.assertNotIn(leaked, env)

    def test_parse_readelf_dyn_syms(self):
        sample = """
Symbol table '.dynsym' contains 6 entries:
   Num:    Value          Size Type    Bind   Vis      Ndx Name
     0: 0000000000000000     0 NOTYPE  LOCAL  DEFAULT  UND
     1: 0000000000000000     0 FUNC    GLOBAL DEFAULT  UND __cxa_atexit@LIBC (2)
     2: 0000000000001000    64 FUNC    GLOBAL DEFAULT   12 _ZN4demo3foo17h0123456789abcdefE
     3: 0000000000002000  0x20 OBJECT  WEAK   DEFAULT [VARIANT_PCS] 14 shared_data@@LIBC (3)
     4: 0000000000003000    16 FUNC    GLOBAL HIDDEN    12 internal_fn
     5: 0000000000000000     0 NOTYPE  WEAK   DEFAULT  UND __weak_opt
"""
        defined, undefined = ui._parse_readelf_dyn_syms(sample)
        self.assertEqual(defined, {
            '_ZN4demo3foo17h0123456789abcdefE': ('FUNC', 'GLOBAL', 'DEFAULT', 64),
            'shared_data@@LIBC': ('OBJECT', 'WEAK', 'DEFAULT', 32),
        })
        self.assertEqual(undefined, {
            '__cxa_atexit@LIBC': ('FUNC', 'GLOBAL', 'DEFAULT'),
            '__weak_opt': ('NOTYPE', 'WEAK', 'DEFAULT'),
        })
        self.assertEqual(ui._normalize_ver_symbol('shared_data@@LIBC', is_def=True), 'shared_data@LIBC')
        self.assertEqual(ui._normalize_ver_symbol('__cxa_atexit@LIBC', is_def=False), '__cxa_atexit@LIBC')
        self.assertTrue(ui._is_rust_metadata_symbol('rust_metadata_mod_vocab_39da6efa3408004d'))
        self.assertFalse(ui._is_rust_metadata_symbol('rust_metadata_mod_vocab'))
        self.assertFalse(ui._is_rust_metadata_symbol('_ZN4demo3foo17h0123456789abcdefE'))

        import struct
        desc = struct.pack('<I', 26) + b'28.2.13676358'.ljust(64, b'\x00') + b'13624864'.ljust(64, b'\x00')
        note = struct.pack('<III', 8, len(desc), 1) + b'Android\x00' + desc
        self.assertEqual(ui._parse_android_ident_api_level(note), (26, '28.2.13676358'))
        self.assertEqual(ui._parse_android_ident_api_level(b''), (None, None))
