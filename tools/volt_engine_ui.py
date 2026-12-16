"""The reviewed Volt UI patch on pinned Starling v0.9.1, with upstream TLS/std setup."""
import hashlib
import importlib.util
import os
import re
import shlex
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import tarfile
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
SOURCE_COMMIT = '8eb271b31629aa7941618596b70ca93fc576fcb5'
SOURCE_SHA256 = '96f42d43c63d5d5e510a781536aeac2cfd5a1517e24b7867c73ce05415d1130a'
SOURCE_URL = f'https://codeload.github.com/starling-client/starling/tar.gz/{SOURCE_COMMIT}'
PATCH = ROOT / 'packaging/android/engine-ui/volt-ui.patch'
MARK = PATCH.parent / 'assets/volt-mark.rgba'
MOD_LOGOS = PATCH.parent / 'assets/volt-mod-logos.rgba'
MUSIC_ENGINE = ROOT / 'crates/horizon-client/src/internet_music.rs'
STOCK_LIBRARY = 'libsunrise_stock.so'

_MUSIC_SHIM = """
struct PreferIpv4Resolver;
impl ureq::Resolver for PreferIpv4Resolver {
    fn resolve(&self, netloc: &str) -> std::io::Result<Vec<std::net::SocketAddr>> {
        use std::net::ToSocketAddrs;
        let mut addrs: Vec<std::net::SocketAddr> = netloc.to_socket_addrs()?.collect();
        addrs.sort_by_key(|a| !a.is_ipv4());
        Ok(addrs)
    }
}

trait RespJsonExt {
    fn into_json<T: serde::de::DeserializeOwned>(self) -> std::io::Result<T>;
}

impl RespJsonExt for ureq::Response {
    fn into_json<T: serde::de::DeserializeOwned>(self) -> std::io::Result<T> {
        let mut buf = Vec::new();
        self.into_reader().take(4 * 1024 * 1024).read_to_end(&mut buf)?;
        serde_json::from_slice(&buf).map_err(std::io::Error::other)
    }
}
"""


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
    patch_hash = hashlib.sha256(
        (digest(PATCH) + digest(MARK) + digest(MOD_LOGOS) + digest(MUSIC_ENGINE)).encode()
    ).hexdigest()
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
        # Isolate `git apply` from the surrounding Volt Plus repository: when run inside
        # an ignored subdirectory without a `.git`, `git apply` treats `diff --git` paths
        # as relative to the parent repo root and silently skips every file outside `cwd`.
        apply_env = {k: v for k, v in os.environ.items() if k not in ('GIT_DIR', 'GIT_WORK_TREE')}
        apply_env['GIT_CEILING_DIRECTORIES'] = str(extracted.resolve().parent)
        apply_env['LC_ALL'] = 'C'
        patch_path = str(PATCH.resolve())
        subprocess.run(['git', 'apply', '--check', patch_path], cwd=extracted, env=apply_env, check=True)
        applied = subprocess.run(
            ['git', 'apply', '--verbose', patch_path],
            cwd=extracted,
            env=apply_env,
            capture_output=True,
            text=True,
            check=True,
        )
        patch_text = PATCH.read_text(encoding='utf-8')
        expected_files = sum(
            1 for line in patch_text.splitlines() if line.startswith('--- a/') or line == '--- /dev/null'
        )
        applied_files = sum(
            1 for line in applied.stderr.splitlines() if line.startswith('Applied patch ')
        )
        if expected_files == 0 or applied_files != expected_files:
            raise RuntimeError(
                f'Expected git apply to patch {expected_files} files, applied {applied_files}'
            )
        mark = extracted / 'crates/sunrise-client/assets/volt/volt-mark.rgba'
        mark.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(MARK, mark)
        shutil.copyfile(MOD_LOGOS, mark.parent / 'volt-mod-logos.rgba')
        music_src = MUSIC_ENGINE.read_text(encoding='utf-8').replace(
            'horizon_port_pack::net::PreferIpv4Resolver', 'PreferIpv4Resolver'
        )
        music_dst = extracted / 'crates/sunrise-client/src/internet_music.rs'
        music_dst.write_text(music_src + '\n' + _MUSIC_SHIM, encoding='utf-8')
        (extracted / stamp.name).write_text(patch_hash)
        if source.exists():
            shutil.rmtree(source)
        extracted.replace(source)
    return source


def upstream_builder(source):
    path = source / 'packaging/android/build_apk.py'
    spec = importlib.util.spec_from_file_location('starling_v091_builder', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build_environment(environment, upstream, ndk, abi):
    env = dict(environment)
    flags = (env.get('CARGO_ENCODED_RUSTFLAGS', '').split('\x1f')
             if env.get('CARGO_ENCODED_RUSTFLAGS') else shlex.split(env.get('RUSTFLAGS', '')))
    if any('prefer-dynamic' in flag for flag in flags):
        raise ValueError('The UI engine uses the upstream static build, not stock Rust dylibs')
    flags += shlex.split(' '.join((upstream.PAGE_FLAGS, upstream.BUILD_ID_FLAGS, upstream.TLS_FLAGS)))
    flags += ['-C', f'link-arg={upstream.emutls_runtime(ndk, abi)}']
    env.pop('RUSTFLAGS', None)
    env['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(flags)
    env['RUSTC_BOOTSTRAP'] = '1'
    env['CARGO_INCREMENTAL'] = '0'
    env['CARGO_TARGET_DIR'] = str(Path(env['CARGO_TARGET_DIR']) / 'volt-ui091-tls')
    env['SUNRISE_ANDROID_BUILD_COMMIT'] = environment.get('HORIZON_ANDROID_BUILD_COMMIT', SOURCE_COMMIT)
    # Do not load native mods built against the unmodified stock engine into this custom build.
    env['SUNRISE_GAME_BUILD_ID'] = 'volt-ui091-' + digest(PATCH)[:16]
    env['SUNRISE_ANDROID_BUILD_DIRTY'] = 'true'
    return env


def verify_page_alignment(headers):
    loads = [line.split() for line in headers.splitlines() if line.strip().startswith('LOAD ')]
    if not loads or any(int(fields[-1], 16) < 16384 for fields in loads):
        raise ValueError('Engine LOAD segments are not aligned for 16 KB Android pages')


def build(target, profile, environment, ndk, abi):
    source = prepare_source(ROOT / '.local/android/volt-ui091')
    upstream = upstream_builder(source)
    env = build_environment(environment, upstream, ndk, abi)
    sysroot = subprocess.check_output(['rustc', '--print', 'sysroot'], cwd=source, env=env, text=True).strip()
    if not (Path(sysroot) / 'lib/rustlib/src/rust/library').is_dir():
        raise RuntimeError('Starling TLS/std build requires: rustup component add rust-src')
    subprocess.run(['cargo', 'build', '--locked', upstream.BUILD_STD, '-p', 'sunrise-android',
                    '--target', target, '--profile', profile], cwd=source, env=env, check=True)
    library = Path(env['CARGO_TARGET_DIR']) / target / ('debug' if profile == 'dev' else profile) / 'libsunrise_android.so'
    # Same runtime-symbol check as upstream, applied to the self-contained static engine.
    upstream.compiler_runtime_resolves(ndk, [library])
    headers = subprocess.check_output([str(upstream.ndk_tool(ndk, 'llvm-readelf')), '-lW', str(library)], text=True)
    verify_page_alignment(headers)
    needed = subprocess.check_output([str(upstream.ndk_tool(ndk, 'llvm-readelf')), '-d', str(library)], text=True)
    if re.search(r'\(NEEDED\).*\[(libstd-|libsunrise_)', needed):
        raise ValueError('Static UI engine unexpectedly depends on separate Rust game libraries')
    return library


def remove_stock_rust_dylibs(staging):
    """Do not mix stock Rust ABI libraries with the rebuilt static engine. Keep Java/GPU helpers."""
    for path in Path(staging).glob('*.so'):
        if re.fullmatch(r'lib.+-[0-9a-f]{16}\.so', path.name) or path.name == 'libemutls.so':
            path.unlink()


def has_stock_store_dylibs(staging):
    """Whether `staging` contains the stock dynamic Rust runtime required by Compile v2 mods."""
    staging = Path(staging)
    return (staging / 'libemutls.so').is_file() and any(
        path.name.startswith('libsunrise_mod_host') and path.name.endswith('.so')
        for path in staging.iterdir()
    )


def prepare_staging_for_engine(staging, abi):
    """Prepare staged Starling `.so` files before installing the static patched Volt engine.

    On `arm64-v8a`, Starling's Compile v2 mod store serves prebuilt native mods built against the
    exact unmodified `v0.9.1` dynamic runtime. Preserve that entry library as `libsunrise_stock.so`
    alongside its untouched Rust dylibs so `StarlingActivity` can boot it only while Compile v2
    native mods are active, while the static Volt UI `libsunrise_android.so` (which has zero
    `NEEDED` entries on those dylibs) runs by default. On other ABIs, strip the stock Rust dylibs.
    """
    staging = Path(staging)
    stock_out = staging / STOCK_LIBRARY
    stock_out.unlink(missing_ok=True)
    stock_in = staging / 'libsunrise_android.so'
    if abi == 'arm64-v8a' and stock_in.is_file() and has_stock_store_dylibs(staging):
        stock_in.replace(stock_out)
        return True
    remove_stock_rust_dylibs(staging)
    return False
