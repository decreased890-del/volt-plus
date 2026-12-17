"""The reviewed Volt UI patch on pinned Starling v0.9.1, with upstream TLS/std setup."""
import filecmp
import hashlib
import importlib.util
import os
import re
import shlex
import struct
import sys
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
UPSTREAM_RUST_TOOLCHAIN = '1.99.1'
PATCH = ROOT / 'packaging/android/engine-ui/volt-ui.patch'
MARK = PATCH.parent / 'assets/volt-mark.rgba'
MOD_LOGOS = PATCH.parent / 'assets/volt-mod-logos.rgba'
MUSIC_ENGINE = ROOT / 'crates/horizon-client/src/internet_music.rs'
STOCK_LIBRARY = 'libsunrise_stock.so'
VOLT_LIBRARY = 'libsunrise_volt.so'
STOCK_MOD_HOST_PREFIX = 'libsunrise_mod_host'
VOLT_MOD_HOST_PREFIX = 'libsunrise_mod_volt'

_TRAMPOLINE_SOURCE = r"""
#define _GNU_SOURCE
#include <android/log.h>
#include <dlfcn.h>
#include <limits.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef void (*on_create_fn)(void *, void *, size_t);

static on_create_fn resolve_entry(const char *path) {
    if (!path || path[0] == '\0') {
        return NULL;
    }
    void *handle = dlopen(path, RTLD_NOW);
    if (!handle) {
        const char *err = dlerror();
        __android_log_print(
            ANDROID_LOG_ERROR, "VoltEntry", "dlopen(%s) failed: %s",
            path, err ? err : "unknown");
        return NULL;
    }
    void *sym = dlsym(handle, "ANativeActivity_onCreate");
    if (!sym) {
        __android_log_print(
            ANDROID_LOG_ERROR, "VoltEntry",
            "dlsym(ANativeActivity_onCreate) in %s failed", path);
        return NULL;
    }
    return (on_create_fn)sym;
}

__attribute__((visibility("default")))
void starling_on_create(void *activity, void *saved, size_t saved_size) {
    const char *override_path = getenv("STARLING_GAME_LIBRARY");
    if (override_path && override_path[0] != '\0') {
        on_create_fn entry = resolve_entry(override_path);
        if (entry) {
            const char *stock = getenv("VOLT_STOCK_RUNTIME_ACTIVE");
            if (stock && strcmp(stock, "1") == 0) {
                unsetenv("STARLING_GAME_LIBRARY");
                unsetenv("VOLT_STOCK_RUNTIME_ACTIVE");
            }
            entry(activity, saved, saved_size);
            return;
        }
        __android_log_print(
            ANDROID_LOG_ERROR, "VoltEntry",
            "override library unavailable; falling back to Volt runtime");
    }

    const char *volt_path = getenv("VOLT_ENTRY_LIBRARY");
    if (volt_path && volt_path[0] != '\0') {
        on_create_fn entry = resolve_entry(volt_path);
        if (entry) {
            entry(activity, saved, saved_size);
            return;
        }
    }

    Dl_info info;
    if (dladdr((void *)&starling_on_create, &info) && info.dli_fname) {
        const char *slash = strrchr(info.dli_fname, '/');
        if (slash) {
            size_t dir_len = (size_t)(slash - info.dli_fname);
            char fallback[PATH_MAX];
            if (dir_len + 1 + sizeof("libsunrise_volt.so") <= sizeof(fallback)) {
                memcpy(fallback, info.dli_fname, dir_len);
                snprintf(fallback + dir_len, sizeof(fallback) - dir_len, "/libsunrise_volt.so");
                on_create_fn entry = resolve_entry(fallback);
                if (entry) {
                    entry(activity, saved, saved_size);
                    return;
                }
            }
        }
    }

    on_create_fn entry = resolve_entry("libsunrise_volt.so");
    if (entry) {
        entry(activity, saved, saved_size);
        return;
    }

    __android_log_print(ANDROID_LOG_FATAL, "VoltEntry", "no native game runtime could be loaded");
}
"""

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


def volt_host_name(stock_host_name):
    """Map `libsunrise_mod_host[.so|-<hash>.so]` to the exact-same-length `libsunrise_mod_volt...`."""
    if not (stock_host_name.startswith(STOCK_MOD_HOST_PREFIX) and stock_host_name.endswith('.so')):
        raise ValueError(f'Unexpected mod-host library name: {stock_host_name}')
    renamed = VOLT_MOD_HOST_PREFIX + stock_host_name[len(STOCK_MOD_HOST_PREFIX):]
    if len(renamed.encode('ascii')) != len(stock_host_name.encode('ascii')):
        raise ValueError(f'Renamed host library length mismatch: {stock_host_name} -> {renamed}')
    return renamed


def patch_elf64_dyn_strings(path, replacements, *, tags=(1, 14), allow_shrink=False):
    """Rewrite specific ELF64 little-endian `.dynstr` strings referenced by `tags` in place.

    Only `.dynstr` entries pointed to by the matching dynamic tags (by default `DT_NEEDED=1` and
    `DT_SONAME=14`) are touched, leaving `.rodata` string literals intact.
    """
    path = Path(path)
    data = bytearray(path.read_bytes())
    if len(data) < 64 or data[0:4] != b'\x7fELF' or data[4] != 2 or data[5] != 1:
        raise ValueError(f'{path}: not a little-endian ELF64 binary')
    phoff = struct.unpack_from('<Q', data, 32)[0]
    shoff = struct.unpack_from('<Q', data, 40)[0]
    phentsize, phnum, shentsize, shnum = struct.unpack_from('<HHHH', data, 54)
    if phentsize < 56 or phoff + phentsize * phnum > len(data):
        raise ValueError(f'{path}: invalid ELF64 program header table')
    loads = []
    dynamic = None
    for i in range(phnum):
        base = phoff + i * phentsize
        p_type = struct.unpack_from('<I', data, base)[0]
        p_offset, p_vaddr, _, p_filesz = struct.unpack_from('<QQQQ', data, base + 8)
        if p_type == 1:
            loads.append((p_offset, p_vaddr, p_filesz))
        elif p_type == 2:
            dynamic = (p_offset, p_filesz)
    if dynamic is None:
        raise ValueError(f'{path}: missing PT_DYNAMIC segment')
    dyn_off, dyn_sz = dynamic
    if dyn_off + dyn_sz > len(data):
        raise ValueError(f'{path}: PT_DYNAMIC extends past EOF')
    entries = []
    strtab_va = None
    strtab_sz = None
    for pos in range(dyn_off, dyn_off + (dyn_sz // 16) * 16, 16):
        tag, val = struct.unpack_from('<qQ', data, pos)
        if tag == 0:
            break
        entries.append((tag, val))
        if tag == 5:
            strtab_va = val
        elif tag == 10:
            strtab_sz = val
    if strtab_va is None:
        raise ValueError(f'{path}: missing DT_STRTAB')
    str_off = None
    max_len = 0
    for p_offset, p_vaddr, p_filesz in loads:
        if p_vaddr <= strtab_va < p_vaddr + p_filesz:
            delta = strtab_va - p_vaddr
            str_off = p_offset + delta
            max_len = min(p_filesz - delta, len(data) - str_off)
            break
    if str_off is None or max_len <= 0:
        raise ValueError(f'{path}: DT_STRTAB not mapped by any PT_LOAD segment')
    if strtab_sz is not None:
        max_len = min(max_len, strtab_sz)

    dynstr_refs = None
    if allow_shrink:
        dynstr_refs = {val for tag, val in entries if tag in (1, 14, 15, 29)}
        if shoff and shentsize >= 64 and shnum and shoff + shentsize * shnum <= len(data):
            for i in range(shnum):
                base = shoff + i * shentsize
                sh_type = struct.unpack_from('<I', data, base + 4)[0]
                if sh_type == 11:  # SHT_DYNSYM
                    sym_off, sym_sz = struct.unpack_from('<QQ', data, base + 24)
                    entsize = struct.unpack_from('<Q', data, base + 56)[0] or 24
                    if sym_off + sym_sz <= len(data):
                        for spos in range(sym_off, sym_off + (sym_sz // entsize) * entsize, entsize):
                            dynstr_refs.add(struct.unpack_from('<I', data, spos)[0])

    encoded = {}
    for old, new in replacements.items():
        old_b = old.encode('ascii')
        new_b = new.encode('ascii')
        if len(new_b) > len(old_b) or (not allow_shrink and len(new_b) != len(old_b)):
            raise ValueError(f'Unsupported ELF string rewrite length: {old!r} -> {new!r}')
        encoded[old] = (old_b, new_b)

    changed = []
    seen_offsets = {}
    for tag, val in entries:
        if tag not in tags or val >= max_len:
            continue
        if val in seen_offsets:
            changed.append((tag, *seen_offsets[val]))
            continue
        abs_off = str_off + val
        end = data.find(b'\x00', abs_off, str_off + max_len)
        if end < 0:
            continue
        current = data[abs_off:end].decode('ascii', errors='replace')
        if current not in encoded:
            continue
        old_b, new_b = encoded[current]
        if len(new_b) < len(old_b):
            assert dynstr_refs is not None
            if any(val < ref < val + len(old_b) for ref in dynstr_refs):
                raise ValueError(
                    f'{path}: cannot shrink shared .dynstr entry {current!r} at offset {val}'
                )
        data[abs_off:abs_off + len(old_b)] = new_b + b'\x00' * (len(old_b) - len(new_b))
        new_str = replacements[current]
        seen_offsets[val] = (current, new_str)
        changed.append((tag, current, new_str))
    if changed:
        path.write_bytes(data)
    return changed


def _load_python_module(name, path, extra_sys_path=None):
    added = False
    if extra_sys_path is not None and str(extra_sys_path) not in sys.path:
        sys.path.insert(0, str(extra_sys_path))
        added = True
    try:
        spec = importlib.util.spec_from_file_location(name, path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module
    finally:
        if added:
            try:
                sys.path.remove(str(extra_sys_path))
            except ValueError:
                pass


def dynamic_build_environment(environment, sdk, ndk, staged_root, *, prefer_dynamic=False):
    """Clean environment matching upstream Starling v0.9.1's dynamic arm64 store-base build."""
    home = environment.get('HOME') or os.path.expanduser('~')
    cargo_home = str(Path(environment.get('CARGO_HOME') or Path(home) / '.cargo').resolve())
    rustup_home = str(Path(environment.get('RUSTUP_HOME') or Path(home) / '.rustup').resolve())
    path_parts = [str(Path(cargo_home) / 'bin'), str(Path(sys.executable).parent)]
    for fallback in ('/usr/local/bin', '/usr/bin', '/bin'):
        if fallback not in path_parts:
            path_parts.append(fallback)
    env = {
        'PATH': os.pathsep.join(path_parts),
        'HOME': home,
        'CARGO_HOME': cargo_home,
        'RUSTUP_HOME': rustup_home,
        'RUSTUP_TOOLCHAIN': UPSTREAM_RUST_TOOLCHAIN,
        'ANDROID_HOME': str(Path(sdk).resolve()),
        'ANDROID_NDK_HOME': str(Path(ndk).resolve()),
        'GIT_CEILING_DIRECTORIES': str(Path(staged_root).resolve().parent),
        'LANG': 'C.UTF-8',
        'SUNRISE_ANDROID_BUILD_COMMIT': SOURCE_COMMIT,
        'SUNRISE_GAME_BUILD_ID': SOURCE_COMMIT,
        'HORIZON_GAME_BUILD_ID': SOURCE_COMMIT,
        'SUNRISE_ANDROID_BUILD_DIRTY': 'true',
    }
    for key in ('USER', 'LOGNAME', 'TMPDIR', 'TEMP', 'TMP', 'CARGO_BUILD_JOBS',
                'SSL_CERT_FILE', 'SSL_CERT_DIR', 'HTTPS_PROXY', 'HTTP_PROXY', 'NO_PROXY'):
        if environment.get(key):
            env[key] = environment[key]
    if prefer_dynamic:
        env['RUSTFLAGS'] = '-C prefer-dynamic'
    return env


def _link_target_dir(staged, dyn_target):
    dyn_target = Path(dyn_target).resolve()
    dyn_target.mkdir(parents=True, exist_ok=True)
    link = Path(staged) / 'target'
    if link.is_symlink():
        if link.resolve() == dyn_target:
            return
        link.unlink()
    elif link.exists():
        shutil.rmtree(link)
    link.symlink_to(dyn_target)


def prepare_staged_dynamic_source(source, target_dir, environment, sdk, ndk):
    """Run upstream `--widen` staging + `android_native_sdk.py prepare` on the patched v0.9.1 tree."""
    source = Path(source)
    target_dir = Path(target_dir).resolve()
    patch_stamp = (source / '.volt-ui-patch-sha256').read_text(encoding='utf-8').strip()
    stage_key = hashlib.sha256(
        f'{patch_stamp}:{UPSTREAM_RUST_TOOLCHAIN}:{SOURCE_COMMIT}:v2'.encode('utf-8')
    ).hexdigest()
    staged_base = ROOT / '.local/android/volt-ui091-staged'
    staged_base.mkdir(parents=True, exist_ok=True)
    staged = staged_base / 'stage'
    dyn_target = target_dir / 'volt-ui091-dyn'
    key_file = staged / '.volt-ui-stage-sha256'
    if (key_file.is_file() and key_file.read_text(encoding='utf-8').strip() == stage_key
            and all((staged / name).is_file() for name in ('functions.json', 'internals.json', 'loops.json'))):
        _link_target_dir(staged, dyn_target)
        return staged

    prebuilt = _load_python_module(
        'starling_v091_prebuilt_game', source / 'tools/prebuilt_game.py', source / 'tools'
    )
    stage_in = staged_base / 'stage-in'
    ignore = shutil.ignore_patterns('.volt-ui-patch-sha256', 'target', '.git', '__pycache__')
    with tempfile.TemporaryDirectory(prefix='next-', dir=staged_base) as tmp:
        scratch = Path(tmp) / 'tree'
        shutil.copytree(source, scratch, symlinks=False, ignore=ignore)
        widen = _load_python_module(
            'starling_v091_android_widen', scratch / 'tools/android_widen.py', scratch / 'tools'
        )
        widened = widen.widen_tree(scratch)
        print(f'volt_engine_ui: widened {widened} files for arm64 dynamic staging', flush=True)
        prebuilt.sync_stage(scratch, stage_in)

        stage_env = dynamic_build_environment(environment, sdk, ndk, stage_in, prefer_dynamic=False)
        stage_tools_dir = (target_dir / 'volt-ui091-stage-tools').resolve()
        stage_env['CARGO_TARGET_DIR'] = str(stage_tools_dir)
        subprocess.run(
            ['cargo', 'build', '--locked', '--release', '-p', 'sunrise-stage', '--bin', 'sunrise-stage'],
            cwd=stage_in, env=stage_env, check=True,
        )
        stage_bin = stage_tools_dir / 'release' / ('sunrise-stage.exe' if os.name == 'nt' else 'sunrise-stage')
        subprocess.run(
            [str(stage_bin), str(scratch), str(scratch / 'internals.json'), SOURCE_COMMIT],
            cwd=stage_in, env=stage_env, check=True,
        )
        # Match upstream store_base.sh: run android_widen once more after sunrise-stage.
        subprocess.run(
            [sys.executable, 'tools/android_widen.py', '.'],
            cwd=scratch, env=stage_env, check=True,
        )
        prep_env = dynamic_build_environment(environment, sdk, ndk, scratch, prefer_dynamic=False)
        subprocess.run(
            [sys.executable, 'tools/android_native_sdk.py', 'prepare'],
            cwd=scratch, env=prep_env, check=True,
        )
        for name in ('functions.json', 'internals.json', 'loops.json'):
            if not (scratch / name).is_file():
                raise RuntimeError(f'volt_engine_ui: staging did not emit {name}')
        (scratch / '.volt-ui-stage-sha256').write_text(stage_key, encoding='utf-8')
        staged_target = staged / 'target'
        if staged_target.is_symlink():
            staged_target.unlink()
        prebuilt.sync_stage(scratch, staged)
    _link_target_dir(staged, dyn_target)
    return staged


def compile_trampoline(ndk, upstream, output_path):
    """Compile the tiny C `libsunrise_android.so` trampoline dispatching `starling_on_create`."""
    output_path = Path(output_path)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    clang = upstream.ndk_tool(Path(ndk), 'aarch64-linux-android26-clang')
    src = output_path.parent / 'volt_entry_trampoline.c'
    src.write_text(_TRAMPOLINE_SOURCE.lstrip(), encoding='utf-8')
    subprocess.run([
        str(clang), '-O2', '-shared', '-fPIC', '-fvisibility=hidden', '-Wall', '-Werror',
        '-Wl,-soname,libsunrise_android.so', '-Wl,-z,max-page-size=16384', '-Wl,--build-id=sha1',
        '-o', str(output_path), str(src), '-ldl', '-llog',
    ], check=True)
    nm = str(upstream.ndk_tool(Path(ndk), 'llvm-nm'))
    defined = set(subprocess.check_output(
        [nm, '-D', '--defined-only', '--format=just-symbols', str(output_path)], text=True
    ).splitlines())
    if 'starling_on_create' not in defined:
        raise RuntimeError('Volt entry trampoline does not export starling_on_create')
    if 'ANativeActivity_onCreate' in defined:
        raise RuntimeError('Volt entry trampoline must not export ANativeActivity_onCreate')
    headers = subprocess.check_output(
        [str(upstream.ndk_tool(Path(ndk), 'llvm-readelf')), '-lW', str(output_path)], text=True
    )
    verify_page_alignment(headers)
    return output_path


def _parse_readelf_dyn_syms(output):
    """Parse `llvm-readelf --dyn-syms -W` output into `(defined, undefined)` dicts.

    `defined[name]` maps exported (`GLOBAL`/`WEAK`, `DEFAULT` visibility, `Ndx != UND`) symbols
    to `(sym_type, bind, vis, size)`. `undefined[name]` maps `UND` `GLOBAL`/`WEAK` symbols to
    `(sym_type, bind, vis)`.
    """
    defined = {}
    undefined = {}
    for line in output.splitlines():
        parts = line.split()
        if len(parts) < 8 or not parts[0].endswith(':') or not parts[0][:-1].isdigit():
            continue
        size = int(parts[2], 0)
        sym_type, bind, vis = parts[3], parts[4], parts[5]
        idx = 6
        while idx < len(parts) and parts[idx].startswith('['):
            idx += 1
        if idx + 1 >= len(parts):
            continue
        ndx, name = parts[idx], parts[idx + 1]
        if bind not in ('GLOBAL', 'WEAK'):
            continue
        if ndx == 'UND':
            undefined[name] = (sym_type, bind, vis)
        elif vis == 'DEFAULT':
            defined[name] = (sym_type, bind, vis, size)
    return defined, undefined


def _readelf_text(readelf, *args):
    proc = subprocess.run([readelf, *args], capture_output=True, text=True)
    return proc.stdout if proc.returncode == 0 else ''


def _readelf_dyn_info(readelf, path):
    dyn = _readelf_text(readelf, '-d', str(path))
    needed = re.findall(r'\(NEEDED\)\s+Shared library: \[(.+?)\]', dyn)
    soname_match = re.search(r'\(SONAME\)\s+Library soname: \[(.+?)\]', dyn)
    soname = soname_match.group(1) if soname_match else None
    notes_out = _readelf_text(readelf, '-n', str(path))
    api_match = re.search(r'API level:\s*(\d+)', notes_out)
    api_level = api_match.group(1) if api_match else None
    ndk_lines = [ln.strip() for ln in notes_out.splitlines()
                 if any(k in ln for k in ('Build ID:', 'API level', 'NDK'))]
    comment_out = _readelf_text(readelf, '-p', '.comment', str(path))
    comments = [ln.split(']', 1)[1].strip() for ln in comment_out.splitlines()
                if ']' in ln and 'String dump' not in ln]
    rustc_comments = sorted(c for c in comments if c.startswith('rustc '))
    ver_out = _readelf_text(readelf, '-V', str(path))
    verneed = {}
    cur_file = None
    in_needs = False
    for ln in ver_out.splitlines():
        if "'.gnu.version_r'" in ln or 'Version needs section' in ln:
            in_needs = True
            continue
        if in_needs and ln.startswith('Version '):
            in_needs = False
        if not in_needs:
            continue
        fm = re.search(r'File:\s*(\S+)', ln)
        if fm:
            cur_file = fm.group(1)
            verneed.setdefault(cur_file, set())
            continue
        nm_match = re.search(r'Name:\s*(\S+)\s+Flags:', ln)
        if nm_match and cur_file is not None:
            verneed[cur_file].add(nm_match.group(1))
    verneed_norm = {k: sorted(v) for k, v in sorted(verneed.items())}
    defined, undefined = _parse_readelf_dyn_syms(_readelf_text(readelf, '--dyn-syms', '-W', str(path)))
    return {
        'needed': needed,
        'soname': soname,
        'api_level': api_level,
        'notes': ' | '.join(ndk_lines) or 'none',
        'comments': ' // '.join(comments) or 'none',
        'rustc_comments': rustc_comments,
        'verneed': verneed_norm,
        'defined': defined,
        'undefined': undefined,
    }


def _inspect_dylib_diff(ndk, upstream, name, built_path, stock_path):
    """Compare a rebuilt non-host dylib against the untouched stock v0.9.1 copy.

    Returns `(abi_errors, report_text)`. Upstream's v0.9.1 APK and its Compile v2 mod store are
    not byte-identical (different checkout paths embed `OUT_DIR` in `.rodata`/`.rustc`, and
    upstream's release workflow linked with the runner's default NDK while pinning NDK 28 in
    `store_base.sh`), so when bytes differ we enforce strict ELF/Rust ABI equivalence instead of
    accepting arbitrary mismatches.
    """
    readelf = str(upstream.ndk_tool(Path(ndk), 'llvm-readelf'))
    objcopy = str(upstream.ndk_tool(Path(ndk), 'llvm-objcopy'))
    b = _readelf_dyn_info(readelf, built_path)
    s = _readelf_dyn_info(readelf, stock_path)
    errors = []
    if b['needed'] != s['needed']:
        errors.append(f"DT_NEEDED differs: built={b['needed']} stock={s['needed']}")
    if b['soname'] != s['soname']:
        errors.append(f"DT_SONAME differs: built={b['soname']} stock={s['soname']}")
    if b['api_level'] != s['api_level']:
        errors.append(f"Android API level differs: built={b['api_level']} stock={s['api_level']}")
    if name != 'libemutls.so':
        if not b['rustc_comments'] or b['rustc_comments'] != s['rustc_comments']:
            errors.append(f"rustc .comment differs: built={b['rustc_comments']} stock={s['rustc_comments']}")
    if b['verneed'] != s['verneed']:
        errors.append(f".gnu.version_r differs: built={b['verneed']} stock={s['verneed']}")
    b_def, s_def = b['defined'], s['defined']
    added = sorted(set(b_def) - set(s_def))
    removed = sorted(set(s_def) - set(b_def))
    if added or removed:
        errors.append(f"exported symbols differ: +{len(added)} ({added[:6]}) -{len(removed)} ({removed[:6]})")
    if not s_def:
        errors.append('stock library exposes zero exported symbols (readelf parse failure?)')
    kind_diffs = []
    obj_size_diffs = []
    func_size_diffs = []
    for sym in sorted(set(b_def) & set(s_def)):
        bt, bb, bv, bsz = b_def[sym]
        st, sb, sv, ssz = s_def[sym]
        if (bt, bb, bv) != (st, sb, sv):
            kind_diffs.append((sym, (bt, bb, bv), (st, sb, sv)))
        elif bsz != ssz:
            if bt == 'FUNC':
                func_size_diffs.append((sym, bsz, ssz))
            else:
                obj_size_diffs.append((sym, bt, bsz, ssz))
    if kind_diffs:
        errors.append(f"exported symbol type/bind/vis differs ({len(kind_diffs)}): {kind_diffs[:6]}")
    if obj_size_diffs:
        errors.append(f"exported data/TLS symbol size differs ({len(obj_size_diffs)}): {obj_size_diffs[:6]}")
    if name != 'libemutls.so' and func_size_diffs:
        errors.append(f"exported Rust FUNC symbol size differs ({len(func_size_diffs)}): {func_size_diffs[:6]}")

    b_und, s_und = set(b['undefined']), set(s['undefined'])
    lines = [
        f'{name}: built {built_path.stat().st_size}B ({digest(built_path)[:12]}) '
        f'!= stock {stock_path.stat().st_size}B ({digest(stock_path)[:12]}) '
        f'abi={"OK" if not errors else "FAIL"}',
        f"  built notes=[{b['notes']}]",
        f"  stock notes=[{s['notes']}]",
        f"  built comment=[{b['comments']}]",
        f"  stock comment=[{s['comments']}]",
        f"  def={len(b_def)}/{len(s_def)} +{len(added)} -{len(removed)} "
        f"kind_diff={len(kind_diffs)} obj_sz_diff={len(obj_size_diffs)} func_sz_diff={len(func_size_diffs)}",
        f"  und +{sorted(b_und - s_und)[:10]} -{sorted(s_und - b_und)[:10]}",
    ]
    if errors:
        for err in errors:
            lines.append(f'  ERROR: {err}')
    try:
        with tempfile.TemporaryDirectory() as tmp:
            td = Path(tmp)
            def _dump(path, sec, out_name):
                p = td / out_name
                r = subprocess.run([objcopy, f'--dump-section={sec}={p}', str(path)], capture_output=True)
                return p.read_bytes() if r.returncode == 0 else None
            bd, sd = _dump(built_path, '.dynstr', 'bd'), _dump(stock_path, '.dynstr', 'sd')
            if bd is not None and sd is not None and bd != sd:
                bs = {x.decode('utf-8', 'replace') for x in bd.split(b'\x00') if x}
                ss = {x.decode('utf-8', 'replace') for x in sd.split(b'\x00') if x}
                lines.append(f'  dynstr({len(bd)}/{len(sd)}): +{sorted(bs - ss)[:10]} -{sorted(ss - bs)[:10]}')
            br, sr = _dump(built_path, '.rodata', 'br'), _dump(stock_path, '.rodata', 'sr')
            if br is not None and sr is not None and br != sr:
                pat = re.compile(rb'[\x20-\x7e]{10,160}')
                bs = {m.group(0).decode('ascii') for m in pat.finditer(br)}
                ss = {m.group(0).decode('ascii') for m in pat.finditer(sr)}
                lines.append(f'  rodata({len(br)}/{len(sr)}): +cnt={len(bs - ss)} -cnt={len(ss - bs)}')
                for txt in sorted(bs - ss)[:4]:
                    lines.append(f'    ro+ {txt!r}')
                for txt in sorted(ss - bs)[:4]:
                    lines.append(f'    ro- {txt!r}')
    except Exception as exc:
        lines.append(f'  section_probe_err: {exc}')
    return errors, '\n'.join(lines)


def _normalize_ver_symbol(name, *, is_def):
    """Strip GNU ELF default-version `@@` marker to match undefined `@` references."""
    if is_def:
        return name.replace('@@', '@', 1)
    return name


def _verify_unresolved_against_stock(readelf, ndk, upstream, staging, volt_entry, volt_host, shared_names):
    """Ensure every GLOBAL undefined symbol of `volt_entry` and `volt_host` resolves at API 26."""
    sys_lib = upstream.ndk_tool(Path(ndk), 'clang').parent.parent / 'sysroot/usr/lib/aarch64-linux-android/26'
    if not sys_lib.is_dir():
        raise RuntimeError(f'Missing Android API 26 sysroot libraries at {sys_lib}')
    provided_shared = set()
    for name in shared_names:
        info = _readelf_dyn_info(readelf, Path(staging) / name)
        for sym in info['defined']:
            provided_shared.add(_normalize_ver_symbol(sym, is_def=True))
            if '@' in sym:
                provided_shared.add(sym.split('@', 1)[0])
    for folder in (Path(staging), sys_lib):
        if not folder.is_dir():
            continue
        for so in folder.glob('*.so'):
            if (so.name in (STOCK_LIBRARY, VOLT_LIBRARY, 'libsunrise_android.so')
                    or so.name.startswith((STOCK_MOD_HOST_PREFIX, VOLT_MOD_HOST_PREFIX))
                    or so.name in shared_names):
                continue
            info = _readelf_dyn_info(readelf, so)
            for sym in info['defined']:
                provided_shared.add(_normalize_ver_symbol(sym, is_def=True))
                if '@@' in sym:
                    provided_shared.add(sym.split('@@', 1)[0])
    host_info = _readelf_dyn_info(readelf, volt_host)
    provided_for_entry = set(provided_shared)
    for sym in host_info['defined']:
        provided_for_entry.add(_normalize_ver_symbol(sym, is_def=True))
    unresolved = {}
    for label, so, pool in (
        (Path(volt_host).name, volt_host, provided_shared),
        (Path(volt_entry).name, volt_entry, provided_for_entry),
    ):
        info = _readelf_dyn_info(readelf, so)
        missing = sorted(
            sym for sym, (_t, bind, _v) in info['undefined'].items()
            if bind == 'GLOBAL' and _normalize_ver_symbol(sym, is_def=False) not in pool
        )
        if missing:
            unresolved[label] = missing
    return unresolved


def _probe_installed_ndk_emutls(sdk, upstream, stock_emutls):
    ndk_dir = Path(sdk) / 'ndk'
    installed = sorted(p.name for p in ndk_dir.iterdir() if p.is_dir()) if ndk_dir.is_dir() else []
    probe = {}
    if Path(stock_emutls).is_file():
        for ver in installed:
            cand = ndk_dir / ver
            try:
                with tempfile.TemporaryDirectory() as tmp:
                    td = Path(tmp)
                    archive = upstream.emutls_runtime(cand, 'arm64-v8a')
                    ar = upstream.ndk_tool(cand, 'llvm-ar')
                    members = [m for m in subprocess.check_output([str(ar), 't', str(archive)], text=True).split() if 'emutls' in m]
                    subprocess.run([str(ar), 'x', str(archive), members[0]], cwd=td, check=True)
                    raw_so = td / 'libemutls.raw.so'
                    stripped_so = td / 'libemutls.so'
                    subprocess.run([
                        str(upstream.ndk_tool(cand, 'aarch64-linux-android26-clang')),
                        '-shared', '-o', str(raw_so), str(td / members[0]),
                        '-Wl,-soname,libemutls.so', '-Wl,-z,max-page-size=16384', '-Wl,--build-id=sha1',
                    ], check=True, capture_output=True)
                    subprocess.run([
                        str(upstream.ndk_tool(cand, 'llvm-strip')),
                        '--strip-unneeded', '-o', str(stripped_so), str(raw_so),
                    ], check=True, capture_output=True)
                    probe[ver] = (
                        'MATCH' if filecmp.cmp(stripped_so, stock_emutls, shallow=False)
                        else f'{stripped_so.stat().st_size}B:{digest(stripped_so)[:12]}'
                    )
            except Exception as exc:
                probe[ver] = f'err:{exc}'
    return installed, probe


def build_dynamic_hybrid(target, environment, sdk, ndk, staging):
    """Build Volt's ABI-compatible dynamic arm64 engine alongside the untouched stock shared dylibs.

    Always uses upstream's `--profile fast` and Rust `1.99.1` (even when `android_build.py` runs
    with `--profile release`), verifies every non-host shared dylib matches the staged official
    v0.9.1 APK (byte-identical when identical, otherwise strict ELF/Rust ABI equivalence plus full
    GLOBAL undefined-symbol resolution against the untouched stock libraries and API 26 stubs),
    renames `libsunrise_mod_host*` to `libsunrise_mod_volt*`
    in `.dynstr` only, names the patched entry `libsunrise_volt.so`, and compiles the thin C
    `libsunrise_android.so` trampoline so `libsunrise_mod_volt*` and `libsunrise_mod_host*` never
    load in the same process.
    """
    ndk = Path(ndk).resolve()
    sdk = Path(sdk).resolve()
    staging = Path(staging).resolve()
    source = prepare_source(ROOT / '.local/android/volt-ui091')
    target_dir = Path(environment['CARGO_TARGET_DIR']).resolve()
    staged = prepare_staged_dynamic_source(source, target_dir, environment, sdk, ndk)
    upstream = _load_python_module(
        'starling_v091_staged_builder', staged / 'packaging/android/build_apk.py', staged / 'packaging/android'
    )
    env = dynamic_build_environment(environment, sdk, ndk, staged, prefer_dynamic=True)
    subprocess.run(
        [sys.executable, 'packaging/android/build_apk.py', '--abi', 'arm64-v8a', '--profile', 'fast', '--library-only'],
        cwd=staged, env=env, check=True,
    )
    built_unstripped = staged / 'target' / target / 'fast' / 'libsunrise_android.so'
    built_stripped = staged / 'target' / 'android' / 'libsunrise_android.so'
    for artifact in (built_unstripped, built_stripped):
        if not artifact.is_file():
            raise RuntimeError(f'volt_engine_ui: expected built artifact missing: {artifact}')

    hybrid_out = staged / 'target' / 'volt-hybrid'
    if hybrid_out.exists():
        shutil.rmtree(hybrid_out)
    hybrid_out.mkdir(parents=True, exist_ok=True)

    prev_rustflags = os.environ.get('RUSTFLAGS')
    os.environ['RUSTFLAGS'] = '-C prefer-dynamic'
    try:
        dylibs = upstream.rust_dylibs(ndk, built_unstripped, hybrid_out)
    finally:
        if prev_rustflags is None:
            os.environ.pop('RUSTFLAGS', None)
        else:
            os.environ['RUSTFLAGS'] = prev_rustflags

    host_names = sorted(name for name in dylibs if name.startswith(STOCK_MOD_HOST_PREFIX))
    if len(host_names) != 1:
        raise RuntimeError(f'Expected exactly one {STOCK_MOD_HOST_PREFIX}* dylib, found {host_names}')
    stock_host_name = host_names[0]
    renamed_host = volt_host_name(stock_host_name)

    readelf = str(upstream.ndk_tool(ndk, 'llvm-readelf'))
    mismatches = []
    abi_reports = []
    verified_shared = []
    abi_verified = []
    for name in sorted(dylibs):
        if name == stock_host_name:
            continue
        built_path = dylibs[name]
        stock_path = staging / name
        if not stock_path.is_file():
            mismatches.append(f'{name}: missing from staged official v0.9.1 APK ({staging})')
            continue
        dyn = subprocess.check_output([readelf, '-d', str(stock_path)], text=True)
        needed = re.findall(r'\(NEEDED\)\s+Shared library: \[(.+?)\]', dyn)
        if any(dep.startswith(STOCK_MOD_HOST_PREFIX) for dep in needed):
            mismatches.append(f'{name}: unexpectedly depends on {STOCK_MOD_HOST_PREFIX}: {needed}')
            continue
        if filecmp.cmp(built_path, stock_path, shallow=False):
            verified_shared.append(name)
            continue
        abi_errors, report = _inspect_dylib_diff(ndk, upstream, name, built_path, stock_path)
        abi_reports.append(report)
        if abi_errors:
            mismatches.append(report)
        else:
            abi_verified.append(name)
            verified_shared.append(name)

    def _emit_annotations(level, summary_text, items):
        if os.environ.get('GITHUB_ACTIONS') != 'true':
            return
        esc = lambda s: s.replace('%', '%25').replace('\r', '%0D').replace('\n', '%0A')
        print(f'::{level}::{esc(summary_text[:3500])}', flush=True)
        priority = ('libemutls.so', 'libsunrise_mod_runtime.so', 'libsunrise_core.so', 'libmod_api.so', 'libmod_vocab.so')
        ordered = sorted(items, key=lambda m: next((i for i, p in enumerate(priority) if m.startswith(p)), 99))
        for item in ordered[:6]:
            print(f'::{level}::{esc(item[:3500])}', flush=True)

    if abi_reports:
        installed_ndks, emutls_probe = _probe_installed_ndk_emutls(sdk, upstream, staging / 'libemutls.so')
        summary = (
            f'orig_ndk={os.environ.get("ANDROID_NDK_HOME")} passed_ndk={ndk}\n'
            f'installed_ndks={installed_ndks}\n'
            f'emutls_probe={emutls_probe}\n'
            f'dylibs={sorted(dylibs.keys())} exact={sorted(set(verified_shared) - set(abi_verified))} '
            f'abi_ok={abi_verified} failed={len(mismatches)}'
        )
        print(summary, flush=True)
        for rep in abi_reports:
            print(rep, flush=True)
        if mismatches:
            _emit_annotations('error', summary, mismatches)
        else:
            _emit_annotations('warning', summary, abi_reports)
    elif mismatches:
        _emit_annotations('error', f'dylibs={sorted(dylibs.keys())} failed={len(mismatches)}', mismatches)

    if mismatches:
        raise RuntimeError(
            'Non-host shared Rust dylibs are not ABI-compatible with the staged official v0.9.1 APK:\n'
            + '\n'.join(mismatches)
        )
    print(
        f'volt_engine_ui: verified {len(verified_shared)} shared dylib(s) against official v0.9.1 '
        f'(exact={len(verified_shared) - len(abi_verified)}, abi={len(abi_verified)}): '
        f'{", ".join(verified_shared)}',
        flush=True,
    )

    volt_host = hybrid_out / renamed_host
    dylibs[stock_host_name].replace(volt_host)
    host_dyn_before = subprocess.check_output([readelf, '-d', str(volt_host)], text=True)
    host_has_soname = '(SONAME)' in host_dyn_before
    host_changes = patch_elf64_dyn_strings(
        volt_host, {stock_host_name: renamed_host}, tags=(1, 14), allow_shrink=False
    )
    if host_has_soname and not any(tag == 14 for tag, _, _ in host_changes):
        raise RuntimeError(f'Failed to rewrite DT_SONAME on {volt_host}')

    volt_entry = hybrid_out / VOLT_LIBRARY
    shutil.copyfile(built_stripped, volt_entry)
    entry_changes = patch_elf64_dyn_strings(
        volt_entry, {stock_host_name: renamed_host}, tags=(1,), allow_shrink=False
    )
    if not entry_changes:
        raise RuntimeError(f'{volt_entry} did not list {stock_host_name} in DT_NEEDED')
    entry_dyn_mid = subprocess.check_output([readelf, '-d', str(volt_entry)], text=True)
    needed_before_soname = re.findall(r'\(NEEDED\)\s+Shared library: \[(.+?)\]', entry_dyn_mid)
    if '(SONAME)       Library soname: [libsunrise_android.so]' in entry_dyn_mid or re.search(
        r'\(SONAME\)\s+Library soname: \[libsunrise_android\.so\]', entry_dyn_mid
    ):
        patch_elf64_dyn_strings(
            volt_entry, {'libsunrise_android.so': VOLT_LIBRARY}, tags=(14,), allow_shrink=True
        )
    entry_dyn_after = subprocess.check_output([readelf, '-d', str(volt_entry)], text=True)
    needed_after = re.findall(r'\(NEEDED\)\s+Shared library: \[(.+?)\]', entry_dyn_after)
    if needed_after != needed_before_soname:
        raise RuntimeError('DT_NEEDED changed unexpectedly while rewriting libsunrise_volt.so DT_SONAME')
    if renamed_host not in needed_after or any(d.startswith(STOCK_MOD_HOST_PREFIX) for d in needed_after):
        raise RuntimeError(f'Unexpected DT_NEEDED on {volt_entry}: {needed_after}')

    host_dyn_after = subprocess.check_output([readelf, '-d', str(volt_host)], text=True)
    if host_has_soname and not re.search(
        rf'\(SONAME\)\s+Library soname: \[{re.escape(renamed_host)}\]', host_dyn_after
    ):
        raise RuntimeError(f'Unexpected DT_SONAME on {volt_host}:\n{host_dyn_after}')
    if re.search(rf'\(NEEDED\)\s+Shared library: \[{STOCK_MOD_HOST_PREFIX}', host_dyn_after):
        raise RuntimeError(f'{volt_host} still references {STOCK_MOD_HOST_PREFIX}')

    nm = str(upstream.ndk_tool(ndk, 'llvm-nm'))
    exported = set()
    for lib in (volt_entry, volt_host):
        exported.update(subprocess.check_output(
            [nm, '-D', '--defined-only', '--format=just-symbols', str(lib)], text=True
        ).splitlines())
    if 'ANativeActivity_onCreate' not in exported:
        raise RuntimeError('Neither libsunrise_volt.so nor its host exports ANativeActivity_onCreate')

    trampoline = compile_trampoline(ndk, upstream, hybrid_out / 'libsunrise_android.so')
    for lib in (trampoline, volt_entry, volt_host):
        headers = subprocess.check_output([readelf, '-lW', str(lib)], text=True)
        verify_page_alignment(headers)
    upstream.compiler_runtime_resolves(
        ndk, [trampoline, volt_entry, volt_host, *(staging / name for name in verified_shared)]
    )
    unresolved = _verify_unresolved_against_stock(
        readelf, ndk, upstream, staging, volt_entry, volt_host, verified_shared
    )
    if unresolved:
        detail = '; '.join(f'{lib}: {len(syms)} missing ({syms[:8]})' for lib, syms in unresolved.items())
        if os.environ.get('GITHUB_ACTIONS') == 'true':
            print(f'::error::Unresolved GLOBAL symbols against stock v0.9.1: {detail[:3500]}', flush=True)
        raise RuntimeError(f'Unresolved GLOBAL dynamic symbols against stock v0.9.1: {detail}')
    return {
        'trampoline': trampoline,
        'volt_entry_unstripped': built_unstripped,
        'volt_entry_stripped': volt_entry,
        'volt_host_name': renamed_host,
        'volt_host_stripped': volt_host,
        'stock_host_name': stock_host_name,
        'verified_shared': verified_shared,
    }


def prepare_staging_for_engine(staging, abi):
    """Prepare staged Starling `.so` files before installing the patched Volt engine.

    On `arm64-v8a`, preserve the official unmodified `v0.9.1` entry library as `libsunrise_stock.so`
    alongside its untouched shared Rust dylibs so API-only native mods load directly inside Volt's
    hybrid runtime (`libsunrise_volt.so` + `libsunrise_mod_volt*.so`) while mixin mods can still run
    on `libsunrise_stock.so` when the user explicitly opts in. On other ABIs, strip the stock Rust
    dylibs and build the self-contained static engine.
    """
    staging = Path(staging)
    stock_out = staging / STOCK_LIBRARY
    stock_out.unlink(missing_ok=True)
    (staging / VOLT_LIBRARY).unlink(missing_ok=True)
    for stale in staging.glob(f'{VOLT_MOD_HOST_PREFIX}*.so'):
        stale.unlink(missing_ok=True)
    stock_in = staging / 'libsunrise_android.so'
    if abi == 'arm64-v8a' and stock_in.is_file() and has_stock_store_dylibs(staging):
        stock_in.replace(stock_out)
        return True
    remove_stock_rust_dylibs(staging)
    return False
