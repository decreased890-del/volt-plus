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

    def test_patch_is_limited_to_five_ui_files(self):
        patch = ui.PATCH.read_text()
        self.assertEqual(patch.count('--- a/'), 5)
        for expected in ['Volt +', 'Volt Settings...', 'Page::Video | Page::Credits',
                         'logs.is_empty()', 'sunrise.pages.settings']:
            self.assertIn(expected, patch)
        for unwanted in ['LauncherActivity', 'accounts', 'Browse']:
            self.assertNotIn(unwanted, patch)
