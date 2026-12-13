#!/usr/bin/env python3
"""Fetch and unpack the prebuilt Starling APK into Volt+'s Android staging directories.

By default downloads the ABI-matching prebuilt APK from starling-client/starling (`v0.9.2`),
verifies its SHA-256 digest against the pinned release table, and extracts ALL native libraries
(`lib/<abi>/*.so`, including `libsunrise_android.so`, `libstarling_java*.so`, `libc++_shared.so`,
`libadrenotools*.so`, and any `libemutls.so` / Rust dylibs) plus runtime assets into Volt+'s
Gradle staging folders for single-APK bundling alongside `libhorizon_android.so`.

Replacing the bundled Starling APK in the future requires NO engine or bridge rewrites:
  1. Drop a replacement APK into `packaging/android/starling/starling-<abi>.apk` (git-ignored)
     or pass `--starling-apk /path/to/starling.apk` (or `VOLT_STARLING_APK=...` / `VOLT_STARLING_APK_URL=...`), OR
  2. Update `RELEASE_TAG` and `PINNED_APKS` below for a new upstream Starling release.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
RELEASE_TAG = 'v0.9.2'
RELEASE_BASE_URL = f'https://github.com/starling-client/starling/releases/download/{RELEASE_TAG}'
DROPIN_DIR = ROOT / '.local/android/starling-override'

# Verified SHA-256 digests and sizes from starling-client/starling release v0.9.2.
PINNED_APKS = {
    'arm64-v8a': {
        'filename': 'starling-0.9.2-arm64-v8a.apk',
        'size': 95202033,
        'sha256': '00918539a2bbf4965812dcd2e72240cc08e6b42d4921a2a558215b0e0219fa01',
    },
    'armeabi-v7a': {
        'filename': 'starling-0.9.2-armeabi-v7a.apk',
        'size': 55863212,
        'sha256': '883dfbea7a22fd0c44db03f137f0752531fcc1ad7cce8991b347efec82774e65',
    },
    'x86': {
        'filename': 'starling-0.9.2-x86.apk',
        'size': 72136588,
        'sha256': 'b76896b03c676472f4cc3f19b513de05b4ccc75a3f7a8bcfbc84c97b2c3fdc13',
    },
    'x86_64': {
        'filename': 'starling-0.9.2-x86_64.apk',
        'size': 66746264,
        'sha256': 'a4ef9472557749aa0ce900e41d6c128ef2970494e2129fb78a220a85bb09996f',
    },
}

REQUIRED_LIBS = frozenset({
    'libsunrise_android.so',
    'libstarling_java.so',
    'libstarling_javac.so',
    'libc++_shared.so',
})

# Never let a replacement Starling APK overwrite Volt Plus's own launcher library.
RESERVED_VOLT_LIBS = frozenset({
    'libhorizon_android.so',
})

REQUIRED_ASSETS = (
    'assets/prepare-kit.zip',
    'assets/lowbudget.zip',
    'assets/StarlingVisuals.zip',
    'assets/diagnostic-fonts/Geist-Regular.ttf',
    'assets/diagnostic-fonts/Geist-SemiBold.ttf',
)

# Volt Plus's own assets that must not be clobbered when extracting a Starling APK.
RESERVED_VOLT_ASSETS = frozenset({
    'assets/engine-data.zip',
    'assets/bedrock-controls.zip',
    'assets/nexora.zip',
    'assets/intro.mp4',
    'assets/LICENSE.txt',
    'assets/THIRD_PARTY_NOTICES.md',
    'assets/dexopt/baseline.prof',
    'assets/dexopt/baseline.profm',
})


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


def download_from_url(url: str, destination: Path, expected_sha256: str | None = None) -> Path:
    destination.parent.mkdir(parents=True, exist_ok=True)
    partial = destination.with_suffix('.apk.part')
    request = urllib.request.Request(url, headers={'User-Agent': 'volt-plus-build/1.0'})
    with urllib.request.urlopen(request, timeout=180) as response, partial.open('wb') as out:
        shutil.copyfileobj(response, out, length=1024 * 1024)
    if expected_sha256:
        actual = sha256_file(partial)
        if actual != expected_sha256.lower():
            partial.unlink(missing_ok=True)
            raise ValueError(
                f"Downloaded APK SHA-256 mismatch from {url}: expected {expected_sha256}, got {actual}"
            )
    partial.replace(destination)
    return destination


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


def discover_local_override(abi: str) -> Path | None:
    """Discover an optional drop-in replacement APK for `abi` before falling back to pinned release."""
    env_abi = os.environ.get(f"VOLT_STARLING_APK_{abi.upper().replace('-', '_')}")
    if env_abi:
        path = Path(env_abi)
        if not path.is_file():
            raise FileNotFoundError(f'Override APK from environment does not exist: {path}')
        return path
    env_any = os.environ.get('VOLT_STARLING_APK')
    if env_any:
        path = Path(env_any)
        if not path.is_file():
            raise FileNotFoundError(f'VOLT_STARLING_APK does not exist: {path}')
        return path
    for candidate in (
        DROPIN_DIR / f'starling-{abi}.apk',
        DROPIN_DIR / 'starling.apk',
    ):
        if candidate.is_file():
            return candidate
    return None


def clean_staged_starling_assets(assets_dir: Path) -> Path:
    """Remove the previous Starling payload from generated packaging output only.

    The repository's `.local/android/gradle-assets` directory is build output, so it is reset
    completely except for the Volt-owned files explicitly reserved below. For a caller-supplied
    assets directory, only files recorded by this stager (and known legacy Starling files) are
    removed. The user's installed game folder, worlds, settings, and Rust data are never touched.
    """
    assets_dir.mkdir(parents=True, exist_ok=True)
    manifest = assets_dir.parent / f'.{assets_dir.name}.starling-assets.json'
    reserved = RESERVED_VOLT_ASSETS

    if assets_dir.resolve() == (ROOT / '.local/android/gradle-assets').resolve():
        for path in sorted(assets_dir.rglob('*'), reverse=True):
            if path.is_file():
                relative = 'assets/' + path.relative_to(assets_dir).as_posix()
                if relative not in reserved and not relative.startswith('assets/dexopt/'):
                    path.unlink(missing_ok=True)
            elif path.is_dir():
                try:
                    path.rmdir()
                except OSError:
                    pass
    else:
        tracked: list[str] = []
        try:
            payload = json.loads(manifest.read_text(encoding='utf-8'))
            if payload.get('schema') == 1 and isinstance(payload.get('assets'), list):
                tracked = [name for name in payload['assets'] if isinstance(name, str)]
        except (OSError, ValueError, AttributeError):
            pass
        # Clean the known Starling files left by pre-manifest builds, without touching unrelated
        # files in a caller-owned staging directory.
        tracked.extend(asset.removeprefix('assets/') for asset in REQUIRED_ASSETS)
        tracked.extend((
            'diagnostic-fonts/Geist-Regular.ttf',
            'diagnostic-fonts/Geist-SemiBold.ttf',
        ))
        for relative in set(tracked):
            path = Path(relative)
            if path.is_absolute() or '..' in path.parts:
                continue
            if 'assets/' + path.as_posix() in reserved or path.as_posix().startswith('dexopt/'):
                continue
            target = assets_dir / path
            if target.is_file():
                target.unlink(missing_ok=True)
        for directory in sorted((p for p in assets_dir.rglob('*') if p.is_dir()), reverse=True):
            try:
                directory.rmdir()
            except OSError:
                pass
    return manifest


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
        missing_assets = [asset for asset in REQUIRED_ASSETS if asset not in names]
        if missing_assets:
            raise ValueError(
                f"APK {apk_path.name} is missing required assets: {missing_assets}"
            )

        # Do not discard a previously working staged bundle until the candidate APK passes the
        # required-content checks above.
        stage_manifest = clean_staged_starling_assets(assets_dir)
        # Likewise, retain the prior native payload if the candidate APK is incomplete.
        # `libhorizon_android.so` is Volt Plus's own launcher and is always preserved.
        for existing in jni_dir.glob('*.so'):
            if existing.name not in RESERVED_VOLT_LIBS:
                existing.unlink(missing_ok=True)

        # Extract EVERY `.so` library under `lib/<abi>/` from the Starling APK, including
        # `libemutls.so` and all dynamic Rust crates (`libstd-*.so`, `libsunrise_*.so`, etc.).
        for member in sorted(names):
            if member.startswith(expected_prefix):
                lib_name = member[len(expected_prefix):]
                if (
                    '/' in lib_name
                    or not lib_name.endswith('.so')
                    or lib_name in RESERVED_VOLT_LIBS
                ):
                    continue
                target = jni_dir / lib_name
                with archive.open(member) as src, target.open('wb') as dst:
                    shutil.copyfileobj(src, dst, length=1024 * 1024)
                staged_libs.append(lib_name)

        # Extract all runtime assets shipped in the Starling APK (`prepare-kit.zip`,
        # `lowbudget.zip`, `StarlingVisuals.zip`, `diagnostic-fonts/*`, etc.).
        for member in sorted(names):
            if (
                not member.startswith('assets/')
                or member.endswith('/')
                or member in RESERVED_VOLT_ASSETS
                or member.startswith('assets/dexopt/')
            ):
                continue
            rel_asset = member[len('assets/'):]
            if not rel_asset or '..' in Path(rel_asset).parts:
                continue
            target = assets_dir / rel_asset
            target.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(member) as src, target.open('wb') as dst:
                shutil.copyfileobj(src, dst, length=1024 * 1024)
            staged_assets.append(rel_asset)

    temporary_manifest = stage_manifest.with_suffix(stage_manifest.suffix + '.tmp')
    temporary_manifest.write_text(
        json.dumps({'schema': 1, 'assets': sorted(staged_assets)}, indent=2) + '\n',
        encoding='utf-8',
    )
    temporary_manifest.replace(stage_manifest)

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
    apk_url: str | None = None,
    apk_sha256: str | None = None,
    cache_dir: Path | None = None,
) -> dict:
    target_jni = jni_dir or (ROOT / '.local/android/gradle-jni' / abi)
    target_assets = assets_dir or (ROOT / '.local/android/gradle-assets')
    override_path = apk_override or discover_local_override(abi)
    if override_path is not None:
        return stage_from_apk(
            override_path,
            abi,
            target_jni,
            target_assets,
            verify_hash=False,
        )
    custom_url = apk_url or os.environ.get(f"VOLT_STARLING_APK_URL_{abi.upper().replace('-', '_')}") or os.environ.get('VOLT_STARLING_APK_URL')
    if custom_url:
        custom_sha = apk_sha256 or os.environ.get('VOLT_STARLING_APK_SHA256')
        cache_root = cache_dir or (ROOT / '.local/android/starling-cache/custom')
        downloaded = download_from_url(
            custom_url,
            cache_root / f'starling-custom-{abi}.apk',
            expected_sha256=custom_sha,
        )
        return stage_from_apk(
            downloaded,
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
    parser.add_argument('--apk-url', help='Custom Starling APK URL override (replaces pinned release URL)')
    parser.add_argument('--apk-sha256', help='Optional expected SHA-256 digest when using --apk-url')
    parser.add_argument('--jni-dir', type=Path, help='Destination ABI jniLibs directory')
    parser.add_argument('--assets-dir', type=Path, help='Destination assets directory')
    parser.add_argument('--cache-dir', type=Path, help='Download cache directory')
    args = parser.parse_args()
    result = fetch_and_stage(
        args.abi,
        jni_dir=args.jni_dir,
        assets_dir=args.assets_dir,
        apk_override=args.apk,
        apk_url=args.apk_url,
        apk_sha256=args.apk_sha256,
        cache_dir=args.cache_dir,
    )
    print(
        f"Staged rust ({result['apk']}, {result['abi']}): "
        f"{len(result['libraries'])} libraries ({', '.join(result['libraries'])}), "
        f"{len(result['assets'])} assets",
        flush=True,
    )


if __name__ == '__main__':
    main()
