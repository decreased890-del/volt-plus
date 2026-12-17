#!/usr/bin/env python3
"""Build an optimized Rust APK with Android's stock NativeActivity and Rust system-IME adapter.

Requires Android SDK, NDK, Rust Android target, and a JDK (for APK signing).
Generated APKs and the throwaway signing key stay in .local/android.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import zipfile
import json
import hashlib
import re

ROOT = Path(__file__).resolve().parents[1]
TARGETS = {'x86_64': 'x86_64-linux-android', 'arm64-v8a': 'aarch64-linux-android',
           'armeabi-v7a': 'armv7-linux-androideabi', 'x86': 'i686-linux-android'}

def latest(directory):
    return max(directory.iterdir(), key=lambda p: tuple(int(v) for v in p.name.split('.')))


def run(command, **kwargs):
    print(' '.join(map(str, command)), flush=True)
    subprocess.run(list(map(str, command)), check=True, **kwargs)


def save_crash_symbols(library, stripped, abi, objcopy, revision):
    """Keep matching symbols locally; never enlarge or attach them to the APK."""
    digest = hashlib.sha256(stripped.read_bytes()).hexdigest()
    notes = subprocess.check_output([str(objcopy.with_name('llvm-readelf' + objcopy.suffix)), '--notes', str(stripped)], text=True)
    build_id = notes.split('Build ID:', 1)[1].split()[0] if 'Build ID:' in notes else None
    key = build_id or digest
    output = ROOT / '.local/android/native-symbols' / abi
    output.mkdir(parents=True, exist_ok=True)
    symbols = output / (key + '.debug')
    if not symbols.is_file():
        run([objcopy, '--only-keep-debug', library, symbols])
    (output / (key + '.json')).write_text(json.dumps({
        'schema': 1, 'abi': abi, 'source_commit': revision, 'build_id': build_id,
        'packaged_library_sha256': digest, 'symbols': symbols.name,
    }, indent=2) + '\n', encoding='utf-8')
    print(f'Private crash symbols: {symbols}', flush=True)


def save_sunrise_crash_symbols(library, packaged, abi, objcopy, revision):
    """Keep the debug symbols for the bundled game engine outside the APK."""
    digest = hashlib.sha256(packaged.read_bytes()).hexdigest()
    readelf = objcopy.with_name('llvm-readelf' + objcopy.suffix)
    notes = subprocess.check_output([str(readelf), '--notes', str(packaged)], text=True)
    build_id = notes.split('Build ID:', 1)[1].split()[0] if 'Build ID:' in notes else None
    key = build_id or digest
    output = ROOT / '.local/android/native-symbols/sunrise' / abi
    output.mkdir(parents=True, exist_ok=True)
    symbols = output / (key + '.debug')
    run([objcopy, '--only-keep-debug', library, symbols])
    (output / (key + '.json')).write_text(json.dumps({
        'schema': 1,
        'library': 'libsunrise_android.so',
        'abi': abi,
        'source_commit': revision,
        'build_id': build_id,
        'packaged_library_sha256': digest,
        'symbols': symbols.name,
    }, indent=2) + '\n', encoding='utf-8')
    print(f'Private Sunrise crash symbols: {symbols}', flush=True)


def generated_engine_file(name):
    path = Path(name)
    if len(path.parts) == 1:
        return name in {
            'attributes.json', 'block-behaviours.json', 'cached-collision.nbt',
            'command-registries.json', 'commands.json', 'creative-inventory.json',
            'damage-catalog.json', 'entity-models.json', 'entity-types.json',
            'facts.json', 'gameplay-facts.json', 'horizon-resources.json', 'items.json',
            'landing-definitions.json', 'mob-data.json', 'model-states.json',
            'movement-properties.nbt', 'occlusion.nbt', 'player-float-ids.json',
            'registries.json', 'render-definitions.json'}
    return (name in {'biome-parameters/nether.json', 'biome-parameters/overworld.json',
                    'worldgen/biome_parameters/nether.json', 'worldgen/biome_parameters/overworld.json'}
            or (path.parts[:2] == ('worldgen', 'blocks') and path.name in {
                'block-properties.nbt', 'cached-collision.nbt', 'cached-support.nbt',
                'survival-rules.json', 'survival-extra-definitions.json', 'placement-definitions.json',
                'structure-blocks.json'}
                and len(path.parts) == 3)
            or name == 'worldgen/block_flags.json')


def engine_data(public=False):
    version = json.loads((ROOT / 'research-lock.json').read_text())['minecraft']['version']
    resources = ROOT / '.local/horizon-client' / version
    if not (resources / 'horizon-resources.json').is_file():
        raise FileNotFoundError('Developer build needs prepared engine tables; run tools/android_prepare.py once')
    if public and not (resources / 'worldgen/blocks/structure-blocks.json').is_file():
        raise FileNotFoundError('Public build needs generated structure transforms; run tools/android_prepare.py again')
    files = [p for p in resources.iterdir() if p.is_file() and p.suffix in ('.json', '.nbt') and p.name != 'asset-index.json']
    for name in ['worldgen', 'biome-parameters']:
        files.extend(p for p in (resources / name).rglob('*') if p.is_file())
    files.sort()
    if public:
        files = [p for p in files if generated_engine_file(p.relative_to(resources).as_posix())]
    fingerprint = hashlib.sha256(''.join(f'{p.relative_to(resources)}:{p.stat().st_size}:{p.stat().st_mtime_ns}\n' for p in files).encode()).hexdigest()
    output = ROOT / '.local/android' / ('engine-data-generated.zip' if public else 'engine-data.zip')
    stamp = output.with_suffix('.fingerprint')
    if not output.exists() or not stamp.exists() or stamp.read_text() != fingerprint:
        output.parent.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(output.with_suffix('.partial'), 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=1) as archive:
            for file in files:
                archive.write(file, file.relative_to(resources).as_posix())
        output.with_suffix('.partial').replace(output)
        stamp.write_text(fingerprint)
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--abi', choices=TARGETS, default='arm64-v8a')
    parser.add_argument('--sdk', type=Path, default=os.environ.get('ANDROID_HOME') or Path(os.environ.get('LOCALAPPDATA', str(Path.home()))) / 'Android/Sdk')
    parser.add_argument('--java-home', type=Path, default=os.environ.get('JAVA_HOME') or 'C:/Program Files/Android/Android Studio/jbr')
    parser.add_argument('--ndk-version', help='Select an installed NDK version explicitly (CI reproducibility)')
    parser.add_argument('--build-tools-version', help='Select an installed Android build-tools version explicitly')
    parser.add_argument('--skip-rust', action='store_true')
    parser.add_argument('--rust-only', action='store_true', help='Build the Rust host without touching shared APK staging')
    parser.add_argument('--release-candidate', action='store_true', help='Build a non-debuggable candidate and audit privacy; this does not authorize redistribution of bundled game resources')
    parser.add_argument('--public', action='store_true', help='Distribution APK: generated tables only; original resources download from Mojang')
    parser.add_argument('--debug-apk', action='store_true', help='Debuggable side-by-side testing copy of the Volt Plus APK (vp.net.voltplus.debug / Volt Plus Debug)')
    parser.add_argument('--release-version-code', type=int, help='Version code for the standard package (must exceed the installed version)')
    parser.add_argument('--dev-build', help='Public, non-debuggable dev channel label (separate .dev package)')
    parser.add_argument('--dev-version-code', type=int, help='Monotonically increasing dev channel version code')
    parser.add_argument('--profile', choices=['release', 'fast', 'dev'], help='Public/candidate builds default to release (ThinLTO); local and debug builds default to optimized fast')
    parser.add_argument('--gradle', type=Path, help='Gradle 8.14 executable (otherwise discover the cached distribution)')
    parser.add_argument('--check', action='store_true', help='Only type-check the Android target')
    parser.add_argument('--clippy', action='store_true', help='Run Android Clippy with warnings denied')
    parser.add_argument('--starling-apk', type=Path, help='Local prebuilt Starling v0.9.1 APK override for offline packaging')
    parser.add_argument('--bootstrap', type=Path, help=argparse.SUPPRESS)  # Old scripts: no longer used.
    args = parser.parse_args()
    if args.debug_apk and (args.public or args.release_candidate or args.release_version_code is not None):
        parser.error('--debug-apk cannot be combined with --public, --release-candidate, or --release-version-code')
    if args.release_version_code is not None and (args.dev_build is not None or not args.public or not 1 <= args.release_version_code <= 2100000000):
        parser.error('--release-version-code requires --public, cannot be combined with --dev-build, and must be in 1..2100000000')
    if args.dev_build is not None:
        if not (args.public or args.debug_apk) or not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9.-]{0,63}', args.dev_build):
            parser.error('--dev-build requires --public or --debug-apk and a short alphanumeric/dot/dash label')
        if args.dev_version_code is None or not 1 <= args.dev_version_code <= 2100000000:
            parser.error('--dev-build requires --dev-version-code in 1..2100000000')
    elif args.dev_version_code is not None:
        parser.error('--dev-version-code requires --dev-build')
    if args.profile is None:
        args.profile = 'release' if args.public or args.release_candidate else 'fast'
    if args.public:
        args.release_candidate = True
        if args.skip_rust:
            parser.error('--public cannot reuse a native library from a different build mode')
    if args.release_candidate and args.profile == 'dev':
        parser.error('--release-candidate requires an optimized release or fast profile')
    public_tables = args.public or args.debug_apk
    suffix = '.exe' if os.name == 'nt' else ''
    for name, value in [('ndk-version', args.ndk_version), ('build-tools-version', args.build_tools_version)]:
        if value is not None and not re.fullmatch(r'\d+(?:\.\d+)+', value):
            parser.error(f'--{name} must be a numeric SDK version')
    tools = args.sdk / 'build-tools' / args.build_tools_version if args.build_tools_version else latest(args.sdk / 'build-tools')
    ndk_root = args.sdk / 'ndk' / args.ndk_version if args.ndk_version else latest(args.sdk / 'ndk')
    if not tools.is_dir() or not ndk_root.is_dir():
        raise FileNotFoundError('Requested Android build-tools or NDK version is not installed')
    ndk = ndk_root / 'toolchains/llvm/prebuilt' / ('windows-x86_64' if os.name == 'nt' else 'linux-x86_64')
    target = TARGETS[args.abi]
    # NDK spells the ARMv7 compiler triple differently from Rust. Android 8.0
    # (API 26) is the floor for AAudio (`cpal`) and pointer capture guards.
    compiler_target = 'armv7a-linux-androideabi' if args.abi == 'armeabi-v7a' else target
    legacy = args.abi in ('armeabi-v7a', 'x86')
    min_sdk = 26
    features = ['--no-default-features', '--features', 'audio'] if legacy else []
    manifests = [(['-p', 'horizon-android'], features)]
    environment = dict(os.environ)
    environment['PATH'] = os.pathsep.join([str(ndk / 'bin'), str(args.java_home / 'bin'), environment['PATH']])
    environment['JAVA_HOME'] = str(args.java_home)
    target_dir = Path(environment.get('CARGO_TARGET_DIR', ROOT / 'target')).resolve()
    environment['CARGO_TARGET_DIR'] = str(target_dir)
    triple = target.replace('-', '_')
    clang = ndk / 'bin' / (compiler_target + str(min_sdk) + '-clang' + ('.cmd' if os.name == 'nt' else ''))
    environment[f'CC_{triple}'] = str(clang)
    environment[f'CXX_{triple}'] = str(ndk / 'bin' / (compiler_target + str(min_sdk) + '-clang++' + ('.cmd' if os.name == 'nt' else '')))
    environment[f'AR_{triple}'] = str(ndk / 'bin' / ('llvm-ar' + suffix))
    environment[f'CARGO_TARGET_{triple.upper()}_LINKER'] = str(clang)
    environment['CARGO_PROFILE_DEV_DEBUG'] = '0'
    environment['HORIZON_ANDROID_PUBLIC'] = '1' if public_tables else '0'
    try:
        environment['HORIZON_ANDROID_BUILD_COMMIT'] = subprocess.check_output(
            ['git', 'rev-parse', '--short=12', 'HEAD'], cwd=ROOT,
            stderr=subprocess.DEVNULL, text=True).strip()
        environment['HORIZON_ANDROID_BUILD_DIRTY'] = str(bool(subprocess.check_output(
            ['git', 'status', '--porcelain', '--untracked-files=no'], cwd=ROOT,
            stderr=subprocess.DEVNULL, text=True).strip())).lower()
    except (OSError, subprocess.CalledProcessError):
        environment['HORIZON_ANDROID_BUILD_COMMIT'] = 'source-export'
        environment['HORIZON_ANDROID_BUILD_DIRTY'] = 'unknown'
    if args.release_candidate:
        flags = environment.get('CARGO_ENCODED_RUSTFLAGS', '').split('\x1f') if environment.get('CARGO_ENCODED_RUSTFLAGS') else environment.get('RUSTFLAGS', '').split()
        for original, replacement in [(Path.home(), '/build'), (ROOT, '/horizon')]:
            for prefix in dict.fromkeys([str(original), original.as_posix()]):
                flags.append(f'--remap-path-prefix={prefix}={replacement}')
        environment['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(flags)
    if args.check or args.clippy:
        for selection, host_features in manifests:
            command = ['cargo', 'clippy' if args.clippy else 'check', *selection, '--target', target, *host_features]
            if args.clippy:
                command += ['--no-deps', '--', '-D', 'warnings']
            run(command, cwd=ROOT, env=environment)
        return
    if not args.skip_rust:
        for selection, host_features in manifests:
            run(['cargo', 'build', *selection, '--target', target, '--profile', args.profile, *host_features], cwd=ROOT, env=environment)
    if args.rust_only:
        return
    output = ROOT / '.local/android/apk' / args.abi
    output.mkdir(parents=True, exist_ok=True)
    staging = ROOT / '.local/android/gradle-jni' / args.abi
    staging.mkdir(parents=True, exist_ok=True)
    (staging / 'libhorizon_android_native.so').unlink(missing_ok=True)
    for name in ('libhorizon_android.so',):
        library = target_dir / target / ('debug' if args.profile == 'dev' else args.profile) / name
        if not library.is_file():
            raise FileNotFoundError(library)
        shutil.copyfile(library, staging / name)
        if args.profile != 'dev':
            run([ndk / 'bin' / ('llvm-strip' + suffix), '--strip-unneeded', staging / name])
        if args.profile == 'release':
            save_crash_symbols(library, staging / name, args.abi,
                               ndk / 'bin' / ('llvm-objcopy' + suffix),
                               environment.get('HORIZON_ANDROID_BUILD_COMMIT', 'unknown'))
    assets = ROOT / '.local/android/gradle-assets'
    assets.mkdir(parents=True, exist_ok=True)
    # Fetch and unpack the prebuilt Starling APK (`lib/<abi>/*.so` including `libsunrise_android.so`,
    # `libstarling_java*.so`, `libc++_shared.so`, `libemutls.so` / Rust dylibs, adrenotools on
    # arm64-v8a, and runtime assets) into Volt+'s single-APK Gradle staging directory.
    import sys
    sys.path.insert(0, str(ROOT / 'tools'))
    import fetch_starling_apk
    starling_result = fetch_starling_apk.fetch_and_stage(
        args.abi,
        jni_dir=staging,
        assets_dir=assets,
        apk_override=args.starling_apk,
    )
    print(
        f"Bundled Starling ({args.abi}): {len(starling_result['libraries'])} native libraries, "
        f"{len(starling_result['assets'])} assets",
        flush=True,
    )
    # Retain v0.9.1's Java/compiler/GPU helpers and assets. On arm64-v8a with stock dynamic
    # dylibs, preserve `libsunrise_stock.so` + shared dylibs untouched and build Volt's dynamic
    # hybrid engine (`libsunrise_volt.so`, `libsunrise_mod_volt*.so`, and the thin trampoline
    # `libsunrise_android.so`) so API-only native mods load directly in Volt UI. On other ABIs
    # (or custom static APKs), keep the self-contained static engine.
    import volt_engine_ui
    kept_stock = volt_engine_ui.prepare_staging_for_engine(staging, args.abi)
    custom_starling = bool(
        args.starling_apk
        or os.environ.get('VOLT_STARLING_APK')
        or os.environ.get('VOLT_STARLING_APK_ARM64_V8A')
        or os.environ.get('VOLT_STARLING_APK_URL')
        or os.environ.get('VOLT_STARLING_APK_URL_ARM64_V8A')
    )
    if args.abi == 'arm64-v8a' and not kept_stock and not custom_starling:
        raise RuntimeError(
            'Expected official Starling v0.9.1 arm64-v8a dynamic runtime libraries '
            '(libemutls.so and libsunrise_mod_host*.so) alongside libsunrise_android.so'
        )
    if args.abi == 'arm64-v8a' and kept_stock:
        print(
            f"Preserved stock Starling v0.9.1 dynamic runtime ({volt_engine_ui.STOCK_LIBRARY}) "
            f"for {args.abi}; building dynamic hybrid Volt engine",
            flush=True,
        )
        hybrid = volt_engine_ui.build_dynamic_hybrid(target, environment, args.sdk, ndk_root, staging)
        shutil.copyfile(hybrid['trampoline'], staging / 'libsunrise_android.so')
        shutil.copyfile(hybrid['volt_entry_stripped'], staging / volt_engine_ui.VOLT_LIBRARY)
        shutil.copyfile(hybrid['volt_host_stripped'], staging / hybrid['volt_host_name'])
        save_sunrise_crash_symbols(
            hybrid['volt_entry_unstripped'],
            staging / volt_engine_ui.VOLT_LIBRARY,
            args.abi,
            ndk / 'bin' / ('llvm-objcopy' + suffix),
            environment.get('HORIZON_ANDROID_BUILD_COMMIT', 'unknown'),
        )
    else:
        engine_library = volt_engine_ui.build(target, args.profile, environment, ndk_root, args.abi)
        shutil.copyfile(engine_library, staging / 'libsunrise_android.so')
        if args.profile != 'dev':
            run([ndk / 'bin' / ('llvm-strip' + suffix), '--strip-unneeded', staging / 'libsunrise_android.so'])
        save_sunrise_crash_symbols(
            engine_library,
            staging / 'libsunrise_android.so',
            args.abi,
            ndk / 'bin' / ('llvm-objcopy' + suffix),
            environment.get('HORIZON_ANDROID_BUILD_COMMIT', 'unknown'),
        )
    shutil.copyfile(ROOT / 'LICENSE', assets / 'LICENSE.txt')
    shutil.copyfile(ROOT / 'THIRD_PARTY_NOTICES.md', assets / 'THIRD_PARTY_NOTICES.md')
    shutil.copyfile(engine_data(public_tables), assets / 'engine-data.zip')
    controls = ROOT / '.local/android/bedrock-controls.zip'
    if not public_tables and not controls.is_file():
        import sys
        run([sys.executable, ROOT / 'tools/android_bedrock_controls.py'], cwd=ROOT)
    if public_tables:
        (assets / 'bedrock-controls.zip').unlink(missing_ok=True)
    else:
        shutil.copyfile(controls, assets / 'bedrock-controls.zip')
    # Nexora's resource pack: the APK's `nexora.zip`, unpacked to `files/nexora/` at start
    # (android_main.rs) and installed into `resourcepacks/Nexora/` by the game. Without it the
    # game simply has no Nexora pack to install.
    nexora = ROOT / 'crates/horizon-client/assets/nexora'
    (assets / 'nexora.zip').unlink(missing_ok=True)
    if (nexora / 'pack' / 'pack.mcmeta').is_file():
        with zipfile.ZipFile(assets / 'nexora.zip', 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=1) as archive:
            for path in sorted(nexora.rglob('*')):
                if path.is_file() and not path.name.startswith('.'):
                    archive.write(path, path.relative_to(nexora).as_posix())
    else:
        print('nexora: no pack in crates/horizon-client/assets/nexora; the APK ships without it')
    key = ROOT / '.local/android/debug.keystore'
    if not key.exists():
        run([args.java_home / 'bin' / ('keytool' + suffix), '-genkeypair', '-keystore', key, '-storepass', 'android', '-keypass', 'android', '-alias', 'androiddebugkey', '-keyalg', 'RSA', '-validity', '3650', '-dname', 'CN=Horizon Android Development'])
    gradle = args.gradle
    if gradle is None:
        candidates = list((Path.home() / '.gradle/wrapper/dists/gradle-8.14-all').glob('*/gradle-8.14/bin/gradle' + ('.bat' if os.name == 'nt' else '')))
        if not candidates:
            raise FileNotFoundError('Install Gradle 8.14 or pass --gradle PATH')
        gradle = candidates[0]
    environment['ANDROID_HOME'] = str(args.sdk)
    variant = 'release' if args.release_candidate else 'debug'
    if args.debug_apk:
        dev_properties = ['-PappId=vp.net.voltplus.debug', '-PappLabel=Volt Plus Debug']
        if args.dev_build:
            dev_properties += ['-PdevBuild=' + args.dev_build, '-PdevVersionCode=' + str(args.dev_version_code)]
    else:
        dev_properties = (['-PappId=dev.horizon.android.dev', '-PdevBuild=' + args.dev_build,
                           '-PdevVersionCode=' + str(args.dev_version_code)] if args.dev_build else [])
    release_properties = (['-PreleaseVersionCode=' + str(args.release_version_code)]
                          if args.release_version_code is not None else [])
    gradle_cmd = [gradle, '--no-daemon', '-p', ROOT / 'packaging/android', '-Pabi=' + args.abi, '-PminSdk=' + str(min_sdk), *dev_properties, *release_properties, 'assemble' + variant.title()]
    for attempt in range(3):
        try:
            run(gradle_cmd, cwd=ROOT, env=environment)
            break
        except subprocess.CalledProcessError:
            if attempt == 2:
                raise
            import time
            time.sleep(15 * (attempt + 1))
    apk = output / ('horizon-android-public.apk' if args.public else 'volt-plus-debug.apk' if args.debug_apk else 'horizon-android-release.apk' if args.release_candidate else 'horizon-android.apk')
    shutil.copyfile(ROOT / f'.local/android/gradle-build/outputs/apk/{variant}/HorizonAndroid-{variant}.apk', apk)
    # Invoke the signing JAR directly so Windows does not need a batch-file shell.
    signer = [args.java_home / 'bin' / ('java' + suffix), '-jar', tools / 'lib/apksigner.jar']
    run([*signer, 'verify', '--verbose', apk])
    if args.release_candidate:
        import sys
        run([sys.executable, ROOT / 'tools/check_android_release.py', apk, '--aapt2', tools / ('aapt2' + suffix), *(['--public'] if args.public else []), *(['--app-id', 'dev.horizon.android.dev'] if args.dev_build else [])], cwd=ROOT)
    elif args.debug_apk:
        import sys
        sys.path.insert(0, str(ROOT / 'tools'))
        import check_android_release as audit_mod
        report = audit_mod.audit(apk, tools / ('aapt2' + suffix), public=True, app_id='vp.net.voltplus.debug')
        non_debug_findings = [f for f in report['findings'] if f.get('kind') != 'debuggable']
        if not report['debuggable'] or non_debug_findings:
            raise SystemExit(f'Debug APK failed payload/debuggable verification: {report}')
    print(f'APK: {apk}', flush=True)


if __name__ == '__main__':
    main()
