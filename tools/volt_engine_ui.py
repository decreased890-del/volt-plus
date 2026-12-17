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


def _describe_dylib_mismatch(ndk, upstream, name, built_path, stock_path):
    readelf = str(upstream.ndk_tool(Path(ndk), 'llvm-readelf'))
    nm = str(upstream.ndk_tool(Path(ndk), 'llvm-nm'))
    objcopy = str(upstream.ndk_tool(Path(ndk), 'llvm-objcopy'))
    lines = [
        f'{name}: built {built_path.stat().st_size}B ({digest(built_path)[:16]}) '
        f'!= stock {stock_path.stat().st_size}B ({digest(stock_path)[:16]})'
    ]
    for label, path in (('built', built_path), ('stock', stock_path)):
        notes = subprocess.check_output([readelf, '-n', str(path)], text=True, stderr=subprocess.DEVNULL)
        build_id = next((ln.strip() for ln in notes.splitlines() if 'Build ID:' in ln), 'unknown')
        dyn = subprocess.check_output([readelf, '-d', str(path)], text=True, stderr=subprocess.DEVNULL)
        needed = re.findall(r'\(NEEDED\)\s+Shared library: \[(.+?)\]', dyn)
        lines.append(f'  {label} {build_id} needed={needed}')
    built_syms = set(subprocess.check_output(
        [nm, '-D', '--defined-only', '--format=just-symbols', str(built_path)], text=True
    ).splitlines())
    stock_syms = set(subprocess.check_output(
        [nm, '-D', '--defined-only', '--format=just-symbols', str(stock_path)], text=True
    ).splitlines())
    added = sorted(built_syms - stock_syms)
    removed = sorted(stock_syms - built_syms)
    lines.append(f'  syms: built={len(built_syms)} stock={len(stock_syms)} +{len(added)} -{len(removed)}')
    for sym in added[:10]:
        lines.append(f'    + {sym}')
    for sym in removed[:10]:
        lines.append(f'    - {sym}')
    def section_names(path):
        out = subprocess.check_output([readelf, '-SW', str(path)], text=True, stderr=subprocess.DEVNULL)
        return re.findall(r'\[\s*\d+\]\s+(\S+)', out)
    b_secs = section_names(built_path)
    s_secs = section_names(stock_path)
    diff_secs = []
    with tempfile.TemporaryDirectory() as tmp:
        td = Path(tmp)
        for sec in sorted(set(b_secs) | set(s_secs)):
            if sec == 'NULL':
                continue
            bp, sp = td / 'b.bin', td / 's.bin'
            bp.unlink(missing_ok=True)
            sp.unlink(missing_ok=True)
            r1 = subprocess.run([objcopy, f'--dump-section={sec}={bp}', str(built_path)], capture_output=True)
            r2 = subprocess.run([objcopy, f'--dump-section={sec}={sp}', str(stock_path)], capture_output=True)
            if (r1.returncode == 0) != (r2.returncode == 0):
                diff_secs.append(f'{sec}(present:{r1.returncode==0}/{r2.returncode==0})')
            elif r1.returncode == 0 and bp.read_bytes() != sp.read_bytes():
                diff_secs.append(f'{sec}({bp.stat().st_size}/{sp.stat().st_size})')
    lines.append(f'  diff_sections: {", ".join(diff_secs[:20]) or "none"}')
    return '\n'.join(lines)


def build_dynamic_hybrid(target, environment, sdk, ndk, staging):
    """Build Volt's ABI-compatible dynamic arm64 engine alongside the untouched stock shared dylibs.

    Always uses upstream's `--profile fast` and Rust `1.99.1` (even when `android_build.py` runs
    with `--profile release`), verifies every non-host shared dylib is byte-identical (`cmp -s`)
    to the staged official v0.9.1 APK, renames `libsunrise_mod_host*` to `libsunrise_mod_volt*`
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
    verified_shared = []
    for name in sorted(dylibs):
        if name == stock_host_name:
            continue
        built_path = dylibs[name]
        stock_path = staging / name
        if not stock_path.is_file():
            mismatches.append(f'  - {name}: missing from staged official v0.9.1 APK ({staging})')
            continue
        if not filecmp.cmp(built_path, stock_path, shallow=False):
            mismatches.append(_describe_dylib_mismatch(ndk, upstream, name, built_path, stock_path))
            continue
        dyn = subprocess.check_output([readelf, '-d', str(stock_path)], text=True)
        needed = re.findall(r'\(NEEDED\)\s+Shared library: \[(.+?)\]', dyn)
        if any(dep.startswith(STOCK_MOD_HOST_PREFIX) for dep in needed):
            mismatches.append(f'  - {name}: unexpectedly depends on {STOCK_MOD_HOST_PREFIX}: {needed}')
            continue
        verified_shared.append(name)
    if mismatches:
        if os.environ.get('GITHUB_ACTIONS') == 'true':
            summary = (
                f'dylibs={sorted(dylibs.keys())}\n'
                f'verified={verified_shared}\n'
                f'stock_staging={sorted(p.name for p in staging.glob("*.so"))}'
            )
            esc = lambda s: s.replace('%', '%25').replace('\r', '%0D').replace('\n', '%0A')
            print(f'::error::{esc(summary[:3500])}', flush=True)
            for item in mismatches[:6]:
                print(f'::error::{esc(item[:3500])}', flush=True)
        raise RuntimeError(
            'Non-host shared Rust dylibs do not match the staged official v0.9.1 APK:\n'
            + '\n'.join(mismatches)
        )
    print(
        f'volt_engine_ui: verified {len(verified_shared)} shared dylib(s) byte-identical to official '
        f'v0.9.1: {", ".join(verified_shared)}',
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
