import hashlib
import json
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
import build_pages_site

class WebsiteTests(unittest.TestCase):
    def test_release_apk_validation(self):
        with tempfile.TemporaryDirectory() as tmp:
            apk = Path(tmp) / 'file.apk'
            with zipfile.ZipFile(apk, 'w') as archive:
                archive.writestr('AndroidManifest.xml', 'manifest')
            data = apk.read_bytes()
            metadata = {'size': len(data), 'digest': 'sha256:' + hashlib.sha256(data).hexdigest()}
            self.assertEqual(build_pages_site.verify_apk(apk, metadata), hashlib.sha256(data).hexdigest())
            with self.assertRaises(ValueError):
                build_pages_site.verify_apk(apk, {**metadata, 'digest': 'sha256:' + '0' * 64})
            with self.assertRaises(ValueError):
                build_pages_site.verify_apk(apk, {**metadata, 'size': 1})
            apk.write_text('Not an APK')
            with self.assertRaises(ValueError):
                build_pages_site.verify_apk(apk, {'size': apk.stat().st_size})

    def test_run_manifest_uses_artifact_version_and_rejects_mixed_builds(self):
        def run_with_versions(versions):
            def download(command, **kwargs):
                run_dir = Path(command[command.index('--dir') + 1])
                for abi, version in zip(('arm64-v8a', 'armeabi-v7a', 'universal'), versions):
                    folder = run_dir / abi
                    folder.mkdir(parents=True)
                    (folder / f'Volt-Plus-{abi}.apk').write_bytes(b'apk')
                    (folder / 'BUILD.json').write_text(json.dumps({
                        'profile': 'release', 'version': version, 'commit': 'abc123',
                    }))
                return SimpleNamespace(returncode=0)

            with tempfile.TemporaryDirectory() as tmp, patch.object(build_pages_site.subprocess, 'run', side_effect=download):
                manifest = {'assets': {}}
                result = build_pages_site.populate_from_run('42', 'owner/repo', Path(tmp), manifest, {'headSha': 'abc123'})
                return result, manifest

        result, manifest = run_with_versions(['1.2'] * 3)
        self.assertTrue(result)
        self.assertEqual(manifest['tag_name'], 'v1.2')
        self.assertEqual(manifest['version'], '1.2')
        result3, manifest3 = run_with_versions(['1.2.3'] * 3)
        self.assertTrue(result3)
        self.assertEqual(manifest3['tag_name'], 'v1.2.3')
        self.assertFalse(run_with_versions(['1.2', '1.1.4', '1.2'])[0])
        self.assertFalse(run_with_versions(['1.2-dev.1'] * 3)[0])

    def test_website_downloads_stay_on_site(self):
        html = (ROOT / 'website/index.html').read_text()
        js = (ROOT / 'website/app.js').read_text()
        for name in build_pages_site.TARGET_NAMES.values():
            self.assertIn('downloads/' + name, html)
        self.assertNotIn('github.com/', js)
        self.assertIn('https://discord.gg/cNhGmbjBzX', html)
        self.assertNotIn('pSVVJ7PbrJ', html)

if __name__ == '__main__':
    unittest.main()
