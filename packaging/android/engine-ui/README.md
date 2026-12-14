# Volt UI on Starling v0.9.1

`volt-ui.patch` applies to source commit `8eb271b31629aa7941618596b70ca93fc576fcb5`.
It changes only five UI/theme/language files. It does not touch the launcher,
account handoff, controls or rendering implementation. Boot logs are hidden in
the loading UI, not deleted from diagnostic logging. Removed Options buttons do
not delete their underlying screens or upstream attribution material.

The builder verifies the source archive digest and patch applicability. It uses
v0.9.1's `build_apk.py` TLS/build-std/compiler-runtime flags, requiring rust-src,
and validates runtime symbols plus 16 KB ELF LOAD alignment. A self-contained
engine replaces the stock engine; hashed stock Rust dylibs and libemutls are not
mixed with it. Java/GPU helpers and the v0.9.1 assets are kept. Private native
symbols are saved separately. The custom game build ID prevents treating native
mods compiled for the stock engine as compatible.

Python tests and CI packaging cannot establish device runtime stability. Earlier
custom-build crashes have no confirmed diagnosis; device testing is required.
