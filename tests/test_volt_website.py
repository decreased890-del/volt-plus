import hashlib
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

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
