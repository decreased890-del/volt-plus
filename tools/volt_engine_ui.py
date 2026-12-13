"""Build the pinned stock engine with only Volt's loading/options text patch.

Do not use starling-engine/ here: that legacy export includes unrelated, unshipped UI
and control changes. The official v0.9.2 source matches our pinned runtime dependencies.
"""
import hashlib
import os
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import tarfile
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
SOURCE_COMMIT = '4dd63858a1eba1ab8d52d0f5d8912eeff2ea14ef'
SOURCE_SHA256 = 'def7ed6a2f95caf8ec78eea2ec715879061590bbe910853f2c00f459cb1e1002'
SOURCE_URL = f'https://codeload.github.com/starling-client/starling/tar.gz/{SOURCE_COMMIT}'
PATCH = ROOT / 'packaging/android/engine-ui/volt-ui.patch'


def digest(path):
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def prepare_source(cache):
    cache = Path(cache)
    cache.mkdir(parents=True, exist_ok=True)
    archive = cache / 'starling-source.tar.gz'
    if not archive.is_file() or digest(archive) != SOURCE_SHA256:
        part = archive.with_suffix('.part')
        try:
            with urllib.request.urlopen(SOURCE_URL, timeout=120) as response, part.open('wb') as out:
                shutil.copyfileobj(response, out)
            if digest(part) != SOURCE_SHA256:
                raise ValueError('Pinned Starling source archive checksum mismatch')
            part.replace(archive)
        finally:
            part.unlink(missing_ok=True)
    source = cache / f'starling-{SOURCE_COMMIT}'
    stamp = source / '.volt-ui-patch-sha256'
    patch_hash = digest(PATCH)
    if stamp.is_file() and stamp.read_text() == patch_hash:
        return source
    with tempfile.TemporaryDirectory(dir=cache) as scratch:
        with tarfile.open(archive) as bundle:
            # Only ordinary source files/directories; never follow archive symlinks.
            for member in bundle:
                path = PurePosixPath(member.name)
                if path.is_absolute() or '..' in path.parts:
                    raise ValueError('Unsafe source archive path')
                if not (member.isdir() or member.isfile()):
                    continue
                bundle.extract(member, scratch)
        extracted = Path(scratch) / source.name
        subprocess.run(['git', 'apply', '--check', str(PATCH)], cwd=extracted, check=True)
        subprocess.run(['git', 'apply', str(PATCH)], cwd=extracted, check=True)
        (extracted / stamp.name).write_text(patch_hash)
        if source.exists():
            shutil.rmtree(source)
        extracted.replace(source)
    return source


def build(target, profile, environment):
    source = prepare_source(ROOT / '.local/android/volt-ui')
    env = dict(environment)
    # Keep identical source paths and cached build units between CI builds.
    env['CARGO_TARGET_DIR'] = str(Path(env['CARGO_TARGET_DIR']) / 'volt-ui')
    subprocess.run(['cargo', 'build', '--locked', '-p', 'sunrise-android',
                    '--target', target, '--profile', profile], cwd=source, env=env, check=True)
    return Path(env['CARGO_TARGET_DIR']) / target / ('debug' if profile == 'dev' else profile) / 'libsunrise_android.so'
