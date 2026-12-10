#!/usr/bin/env python3
"""Fetch and unpack the pinned prebuilt Starling v0.9.1 APK into Volt+'s Android staging directories.

Downloads the ABI-matching prebuilt APK from starling-client/starling, verifies its SHA-256
digest against the pinned release table, and extracts its native libraries and runtime assets
for single-APK bundling alongside Volt+'s launcher (`libhorizon_android.so`).
"""
import argparse
import hashlib
from pathlib import Path
import shutil
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
RELEASE_TAG = 'v0.9.1'
RELEASE_BASE_URL = f'https://github.com/starling-client/starling/releases/download/{RELEASE_TAG}'

# Verified SHA-256 digests and sizes from starling-client/starling release v0.9.1.
PINNED_APKS = {
    'arm64-v8a': {
        'filename': 'starling-0.9.1-arm64-v8a.apk',
        'size': 95136497,
        'sha256': '80e89b49419097390dc481e032faaaed467a53fb681b8de5a5c721dd263aaf2f',
    },
    'armeabi-v7a': {
        'filename': 'starling-0.9.1-armeabi-v7a.apk',
        'size': 55809964,
        'sha256': 'cc5b39b720dcdafe17878493faa447988c81194c4948ebd539c19445e7bf2996',
    },
    'x86': {
        'filename': 'starling-0.9.1-x86.apk',
        'size': 72161164,
        'sha256': '4d3bc1ffe347bf4c8fb0c7df6a6fe5d1c2ab8bf1cead1b90903869dfb5582c08',
    },
    'x86_64': {
        'filename': 'starling-0.9.1-x86_64.apk',
        'size': 66709400,
        'sha256': 'ae6ffee36b5d452a078f2a3e7671161c7166b104cb6a25d6d82323f01f4472b4',
    },
}

REQUIRED_LIBS = frozenset({
    'libsunrise_android.so',
    'libstarling_java.so',
    'libstarling_javac.so',
    'libc++_shared.so',
})

OPTIONAL_ABI_LIBS = {
    'arm64-v8a': frozenset({
        'libadrenotools.so',
        'libhook_impl.so',
        'libmain_hook.so',
        'libfile_redirect_hook.so',
    }),
}

BUNDLED_ASSETS = (
    'assets/prepare-kit.zip',
    'assets/lowbudget.zip',
    'assets/StarlingVisuals.zip',
    'assets/diagnostic-fonts/Geist-Regular.ttf',
    'assets/diagnostic-fonts/Geist-SemiBold.ttf',
)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open('rb') as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def verify_pinned_apk(apk_path: Path, abi: str) -> None:
    meta = PINNED_APKS[abi]
    actual_size = apk_path.stat().st_size
    if actual_size != meta['size']:
        raise ValueError(
            f"{apk_path.name}: expected {meta['size']} bytes for {abi}, got {actual_size}"
        )
    actual_sha = sha256_file(apk_path)
    if actual_sha != meta['sha256']:
        raise ValueError(
            f"{apk_path.name}: SHA-256 mismatch for {abi}: expected {meta['sha256']}, got {actual_sha}"
        )


def download_apk(abi: str, cache_dir: Path | None = None) -> Path:
    if abi not in PINNED_APKS:
        raise ValueError(f'Unsupported ABI: {abi}')
    meta = PINNED_APKS[abi]
    target_dir = cache_dir or (ROOT / '.local/android/starling-cache' / RELEASE_TAG)
    target_dir.mkdir(parents=True, exist_ok=True)
    destination = target_dir / meta['filename']
    if destination.is_file():
        try:
            verify_pinned_apk(destination, abi)
            return destination
        except ValueError:
            destination.unlink(missing_ok=True)
    url = f"{RELEASE_BASE_URL}/{meta['filename']}"
    partial = destination.with_suffix('.apk.part')
    request = urllib.request.Request(url, headers={'User-Agent': 'volt-plus-build/1.0'})
    with urllib.request.urlopen(request, timeout=180) as response, partial.open('wb') as out:
        shutil.copyfileobj(response, out, length=1024 * 1024)
    try:
        verify_pinned_apk(partial, abi)
    except Exception:
        partial.unlink(missing_ok=True)
        raise
    partial.replace(destination)
    return destination


def stage_from_apk(
    apk_path: Path,
    abi: str,
    jni_dir: Path,
    assets_dir: Path,
    verify_hash: bool = True,
) -> dict:
    if abi not in PINNED_APKS:
        raise ValueError(f'Unsupported ABI: {abi}')
    if verify_hash:
        verify_pinned_apk(apk_path, abi)

    allowed_libs = set(REQUIRED_LIBS) | set(OPTIONAL_ABI_LIBS.get(abi, ()))
    expected_prefix = f'lib/{abi}/'
    staged_libs = []
    staged_assets = []

    jni_dir.mkdir(parents=True, exist_ok=True)
    assets_dir.mkdir(parents=True, exist_ok=True)

    with zipfile.ZipFile(apk_path, 'r') as archive:
        names = set(archive.namelist())
        missing_libs = {
            lib for lib in REQUIRED_LIBS if f'{expected_prefix}{lib}' not in names
        }
        if missing_libs:
            raise ValueError(
                f"APK {apk_path.name} is missing required {abi} libraries: {sorted(missing_libs)}"
            )
        missing_assets = [asset for asset in BUNDLED_ASSETS if asset not in names]
        if missing_assets:
            raise ValueError(
                f"APK {apk_path.name} is missing required assets: {missing_assets}"
            )

        for member in sorted(names):
            if member.startswith(expected_prefix):
                lib_name = member[len(expected_prefix):]
                if '/' in lib_name or lib_name not in allowed_libs:
                    continue
                target = jni_dir / lib_name
                with archive.open(member) as src, target.open('wb') as dst:
                    shutil.copyfileobj(src, dst)
                staged_libs.append(lib_name)

        for asset in BUNDLED_ASSETS:
            rel_asset = asset[len('assets/'):]
            target = assets_dir / rel_asset
            target.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(asset) as src, target.open('wb') as dst:
                shutil.copyfileobj(src, dst)
            staged_assets.append(rel_asset)

    return {
        'abi': abi,
        'apk': str(apk_path),
        'libraries': sorted(staged_libs),
        'assets': staged_assets,
    }


def fetch_and_stage(
    abi: str,
    jni_dir: Path | None = None,
    assets_dir: Path | None = None,
    apk_override: Path | None = None,
    cache_dir: Path | None = None,
) -> dict:
    target_jni = jni_dir or (ROOT / '.local/android/gradle-jni' / abi)
    target_assets = assets_dir or (ROOT / '.local/android/gradle-assets')
    if apk_override is not None:
        return stage_from_apk(
            apk_override,
            abi,
            target_jni,
            target_assets,
            verify_hash=False,
        )
    apk_path = download_apk(abi, cache_dir=cache_dir)
    return stage_from_apk(apk_path, abi, target_jni, target_assets, verify_hash=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--abi', choices=sorted(PINNED_APKS), default='arm64-v8a')
    parser.add_argument('--apk', type=Path, help='Local prebuilt APK override (skips network download)')
    parser.add_argument('--jni-dir', type=Path, help='Destination ABI jniLibs directory')
    parser.add_argument('--assets-dir', type=Path, help='Destination assets directory')
    parser.add_argument('--cache-dir', type=Path, help='Download cache directory')
    args = parser.parse_args()
    result = fetch_and_stage(
        args.abi,
        jni_dir=args.jni_dir,
        assets_dir=args.assets_dir,
        apk_override=args.apk,
        cache_dir=args.cache_dir,
    )
    print(
        f"Staged rust ({RELEASE_TAG}, {result['abi']}): "
        f"{len(result['libraries'])} libraries, {len(result['assets'])} assets",
        flush=True,
    )


if __name__ == '__main__':
    main()
