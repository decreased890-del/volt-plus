# Nemesis Android integration

Volt Plus's launcher and game are separate native libraries in one APK. The game source
is the `starling-engine` workspace. Changes there do not affect the launcher library.

`tools/android_build.py` stages the pinned upstream APK for its Java compiler/runtime
libraries and preparation assets, **then builds `sunrise-android` from this checkout**
and replaces `libsunrise_android.so` before Gradle packages the APK. Do not remove that
replacement: doing so restores stock Starling UI even when the source looks correct.
The engine uses an isolated `CARGO_TARGET_DIR/nemesis` directory and the selected ABI,
NDK, profile, and locked dependencies. A source build failure must fail packaging, not
silently fall back to the downloaded engine. Matching crash symbols stay outside the APK.

The game keeps its existing `sunrise-*` data formats and Java/JNI names for compatibility.
Visible branding is Nemesis; the content browser is Browse. Upstream license notices and
credits are retained in the distributed notices even though the Options navigation entry
is removed.

The launcher hands the selected game directory to GameActivity explicitly. The shared
storage fallback for standalone entry is VoltPlus (VoltPlusDev / VoltPlusPreview for those
package variants). Existing profile paths are not renamed or deleted. The launcher owns
account selection and appearance; `rust_handoff.rs` mirrors settings, seals account secrets
using the same Android Keystore identity as the game, and copies local skin/cape choices.
Do not rename these file contracts just to change visible branding.

The hub's visibility is set from `pad_in_menu()`. Both drawing and touch dispatch reject
it outside menus so an invisible button cannot intercept gameplay. Menu-to-gameplay
transitions dismiss the hub and its preset picker. The V+ mark is cropped from the supplied
artwork, not recreated with a font glyph, and rendered with its aspect ratio preserved.

## Validation

- `python3 -m unittest discover -s tests -p 'test_nemesis_packaging.py'`
- `python3 -m unittest discover -s tests -p 'test_android_rust_bundle.py'`
- `python3 -m unittest discover -s tests -p 'test_android_release_audit.py'`
- `python3 tools/check_public_tree.py`

The broad `test_android*.py` suite at base 68adf47b has 14 assertion failures and one
error (75 tests), in launcher-overhaul/wallpaper source-shape tests. The same results were
reproduced before and after this change; they are not a passing device/input test.

Device acceptance still needs title/options/pause/gameplay transitions, Microsoft/Ely.by
and offline sessions, local/cloud skin/cape rendering, imported launcher layouts, multitouch,
controller input, and mouse/keyboard checks. CI compilation alone cannot establish 100%
compatibility with every third-party launcher layout.

The exported source also omitted `android_controls/foreign.rs` and its tests despite declaring
that module. They are restored verbatim from starling-client/starling tag v0.9.2 (MIT),
matching the engine snapshot. This importer supports Zalith, Mojo and Pojav layouts within
the engine's limits; unsupported bindings are counted, not silently claimed compatible.
