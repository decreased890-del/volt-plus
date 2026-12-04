#!/usr/bin/env python3
"""Port Starling's engine code into Volt Plus, one subsystem at a time, with a real
three-way merge instead of a copy.

Volt Plus forked Horizon Android on 2026-11-07 (starling-client/starling@android,
fa548eb7a). Starling kept going on its `starling` branch; this fork did not. So the
merge base is that commit, "mine" is this working tree, and "theirs" is the Starling
commit being ported. Every file lands in one of four buckets:

  keep        Starling never touched it: nothing to do.
  same        both sides ended at the same bytes.
  take        this fork never touched it: Starling's version is the whole change.
  merge       both sides changed it: `git merge-file`, and the file is reported when
              the merge leaves conflicts, so a human decides (with a compiler open).

Usage:
  python3 tools/starling_sync.py --report                 # what would happen, nothing written
  python3 tools/starling_sync.py --apply --only take      # the safe half
  python3 tools/starling_sync.py --apply --only take,merge
  python3 tools/starling_sync.py --path crates/horizon-shaders --apply

The refs are fetched from GitHub on demand and kept as `refs/starling/base` and
`refs/starling/tip`, so nothing depends on a remote being configured by hand.
"""
import argparse
import collections
import os
import shutil
import subprocess
import sys
import tempfile

URL = "https://github.com/starling-client/starling.git"
# The last commit before Starling's licence change: its code is the MIT code the
# Additional Terms carve out (`97dd36553` is README-only, `65af189eb` is the licence).
TIP = "65af189eb16a2de92fb3e416c3fd3a0adf6b2fa7"   # starling, 2026-11-29
BASE = "fa548eb7abe91c194d3780e4580b9746323cd606"  # android (Horizon Android), 2026-11-07
REF_BASE = "refs/starling/base"
REF_TIP = "refs/starling/tip"

# Subsystems in the order they can be ported: a crate's public API moves before the
# crate that consumes it, so each step can be built on its own.
SUBSYSTEMS = {
    "naga": ["third_party/naga/"],
    "shaders": ["crates/horizon-shaders/"],
    "shader-api": ["crates/horizon-shader-api/"],
    "pack": [
        "crates/horizon-client-render/src/gfx/pack_",
        "crates/horizon-client-render/src/pack_",
        "crates/horizon-client-render/src/shader",
    ],
    "game": [
        "crates/horizon-client/src/game/shader_packs.rs",
        "crates/horizon-client/src/game/native_shaders.rs",
    ],
}

# Files whose two sides are both large and structural: they need a person with a
# compiler, and the tool never writes them without --force. (Line counts of each
# side's change from the base, our side first.)
NEEDS_A_HUMAN = {
    "crates/horizon-client-render/src/gfx/pack_post.rs",
    "crates/horizon-shaders/src/translate/mod.rs",
    "crates/horizon-shaders/src/translate/rewrite.rs",
    "crates/horizon-shaders/src/translate/scan.rs",
    "crates/horizon-shaders/src/macros.rs",
    "crates/horizon-shaders/src/preprocess.rs",
    "crates/horizon-shaders/src/translate/geometry.rs",
    "crates/horizon-shaders/src/condition.rs",
    "crates/horizon-shader-api/src/manifest.rs",
    "crates/horizon-shader-api/src/stages.rs",
    "crates/horizon-shader-api/src/inputs.rs",
    # package.rs is this fork's own .hshader packager: ours wins outright.
    "crates/horizon-shader-api/src/package.rs",
}


def git(*args, **kwargs):
    return subprocess.run(["git", *args], capture_output=True, check=False, **kwargs)


def ensure_refs():
    present = {ref: git("rev-parse", "--verify", "--quiet", ref).returncode == 0 for ref in (REF_BASE, REF_TIP)}
    if all(present.values()):
        return
    print(f"fetching {URL} (base {BASE[:9]}, tip {TIP[:9]})…")
    r = git("fetch", "--depth=1", "--no-tags", URL, BASE, TIP)
    if r.returncode != 0:
        sys.exit(f"fetch failed: {r.stderr.decode()[-400:]}")
    git("update-ref", REF_BASE, BASE)
    git("update-ref", REF_TIP, TIP)


def tree(ref):
    out = git("ls-tree", "-r", "--long", ref).stdout.decode()
    files = {}
    for line in out.splitlines():
        meta, path = line.split("\t", 1)
        mode, kind, sha, size = meta.split()
        if kind == "blob":
            files[path] = (sha, int(size))
    return files


def blob(ref, path):
    r = subprocess.run(["git", "cat-file", "blob", f"{ref}:{path}"], capture_output=True)
    return r.stdout if r.returncode == 0 else b""


def wanted(path, prefixes):
    return any(path.startswith(p) or path == p for p in prefixes)


def classify(paths, base, tip):
    buckets = collections.defaultdict(list)
    for path in sorted(paths):
        b, t = base.get(path), tip.get(path)
        mine = None
        if os.path.isfile(path):
            mine = git("hash-object", path).stdout.decode().strip()
        if b == t:
            kind = "keep"
        elif mine == t:
            kind = "same"
        elif mine == b:
            kind = "take"
        elif mine is None:
            kind = "ours-deleted"
        elif t is None:
            kind = "theirs-deleted"
        else:
            kind = "merge"
        buckets[kind].append(path)
    return buckets


def merge_file(path, base_ref, tip_ref):
    """Three-way merge in place; returns the number of conflict blocks left."""
    fd, base_tmp = tempfile.mkstemp()
    os.close(fd)
    with open(base_tmp, "wb") as f:
        f.write(blob(base_ref, path))
    fd, theirs_tmp = tempfile.mkstemp()
    os.close(fd)
    with open(theirs_tmp, "wb") as f:
        f.write(blob(tip_ref, path))
    fd, out_tmp = tempfile.mkstemp()
    os.close(fd)
    r = subprocess.run(
        ["git", "merge-file", "-p", "--diff3", path, base_tmp, theirs_tmp],
        capture_output=True,
    )
    merged = r.stdout
    conflicts = merged.count(b"<<<<<<<")
    with open(out_tmp, "wb") as f:
        f.write(merged)
    shutil.copyfile(out_tmp, path)
    for p in (base_tmp, theirs_tmp, out_tmp):
        try:
            os.unlink(p)
        except OSError:
            pass
    return conflicts


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--report", action="store_true", help="say what would happen; write nothing")
    ap.add_argument("--apply", action="store_true", help="write the chosen buckets")
    ap.add_argument("--only", default="take", help="buckets to write: take, merge (comma separated)")
    ap.add_argument("--path", action="append", default=[], help="restrict to a subsystem or a prefix")
    ap.add_argument("--force", action="store_true", help="also merge the files marked NEEDS_A_HUMAN")
    args = ap.parse_args()
    if not (args.report or args.apply):
        ap.error("say --report or --apply")

    ensure_refs()
    base, tip = tree(REF_BASE), tree(REF_TIP)
    prefixes = args.path or [p for group in SUBSYSTEMS.values() for p in group]
    paths = {p for p in set(base) | set(tip) if wanted(p, prefixes)}
    buckets = classify(paths, base, tip)

    print(f"{len(paths)} files in scope")
    for kind in ("keep", "same", "take", "merge", "ours-deleted", "theirs-deleted"):
        print(f"  {kind:<14} {len(buckets[kind]):4d}")
    for path in buckets["merge"]:
        flag = "  (needs a human)" if path in NEEDS_A_HUMAN else ""
        print(f"    merge: {path}{flag}")

    if args.report:
        return

    chosen = {b.strip() for b in args.only.split(",") if b.strip()}
    wrote = 0
    for path in buckets["take"]:
        if "take" not in chosen:
            continue
        os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
        with open(path, "wb") as f:
            f.write(blob(REF_TIP, path))
        wrote += 1
    leftover = []
    for path in buckets["merge"]:
        if "merge" not in chosen:
            continue
        if path in NEEDS_A_HUMAN and not args.force:
            leftover.append(path)
            continue
        n = merge_file(path, REF_BASE, REF_TIP)
        wrote += 1
        if n:
            leftover.append(f"{path} ({n} conflict blocks)")
    print(f"wrote {wrote} files")
    if leftover:
        print("left for a human:")
        for item in leftover:
            print(f"  {item}")


if __name__ == "__main__":
    main()
