"""Run actual patched input-ownership/action methods in a dependency-free Rust harness.
Geometry is stubbed; this checks event/layer semantics, not Android/device rendering.
"""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
import volt_engine_ui

class ImportedControlRuntime(unittest.TestCase):
    @unittest.skipUnless(shutil.which('rustc'), 'Rust host compiler is installed in native CI')
    def test_real_runtime_layer_and_ownership_methods(self):
        source = volt_engine_ui.prepare_source(ROOT / '.local/android/volt-ui093')
        custom = (source / 'crates/sunrise-client-render/src/android_controls/custom.rs').read_text()
        runtime = custom[custom.index('    fn imported_instant('):custom.index('    pub fn has_pending_key_events(')]
        clear = custom[custom.index('    pub(super) fn clear_custom('):custom.index('    pub(super) fn draw_custom(')]
        template = (ROOT / 'tests/control_runtime/harness.rs').read_text()
        with tempfile.TemporaryDirectory() as folder:
            unit = Path(folder) / 'runtime.rs'
            binary = Path(folder) / 'runtime-tests'
            unit.write_text(template.replace('// ACTUAL_RUNTIME_METHODS', runtime + clear))
            subprocess.run(['rustc', '--edition=2024', '--test', str(unit), '-o', str(binary)], check=True)
            subprocess.run([str(binary), '--nocapture'], check=True)

    def test_runtime_vocabulary_includes_launcher_actions(self):
        patch = volt_engine_ui.PATCH.read_text()
        for token in ['toggle_controls', 'switch_layer:', 'show_layer:', 'hide_layer:', 'toggle_drawer:', 'send_text:', 'mouse.scroll.up.held', 'mouse.scroll.down.held']:
            self.assertIn(token, patch)
        self.assertIn('imported_scroll.clear()', patch)
        self.assertIn('self.open_chat(text)', patch)
        self.assertIn('custom_fingers: BTreeMap<u64, Vec<String>>', patch)
