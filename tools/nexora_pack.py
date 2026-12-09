#!/usr/bin/env python3
"""Draw Nexora's buttons as textures: the resource pack, and only that.

Nexora's crystal-red buttons used to be painted by code (`ui::nexora_button`). They are three
ordinary GUI sprites now — `widget/button`, `_highlighted`, `_disabled` — at the vanilla sprite's
size (200 × 20, three-pixel border), so the resource pack loader draws them like any other pack's
buttons: `crates/horizon-client/assets/nexora/pack/`, zipped into the APK's `nexora.zip` by
`tools/android_build.py` and installed into the game's `resourcepacks/`, where the Resource Packs
screen turns it on and off.

    python3 tools/nexora_pack.py                    # the pack's folder
    python3 tools/nexora_pack.py --zip Nexora.zip   # and a zip anyone can drop in resourcepacks/

Writes the three PNGs and `pack.mcmeta`. Standard library only (no Pillow): the PNG encoder is
twenty lines at the bottom.
"""
import struct
import sys
import zipfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PACK = ROOT / "crates/horizon-client/assets/nexora/pack"
SPRITES = PACK / "assets/minecraft/textures/gui/sprites/widget"

WIDTH, HEIGHT = 200, 20
BORDER = 3

# The palette `ui::nexora_button` used: a bright crystal rim over a ruby body that darkens
# towards the bottom, with a white-hot edge under the pointer.
RIM = (196, 24, 44)
RIM_HIGHLIGHT = (255, 170, 175)
BODY_TOP = (118, 18, 34)
BODY_BOTTOM = (48, 3, 13)
SHADE = (20, 0, 6)
DISABLED = 0.42
HOVER = 0.85


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def rounded(x, y, w, h):
    """A one-pixel round on each corner, as a GUI sprite's corners read."""
    corners = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]
    return (x, y) not in corners


def button(hover: bool, disabled: bool) -> list[list[tuple[int, int, int, int]]]:
    lift = HOVER if hover else 0.0
    body_top = mix(BODY_TOP, (167, 34, 52), lift)
    body_bottom = mix(BODY_BOTTOM, (70, 8, 20), lift)
    rim = mix(RIM, (255, 70, 90), lift)
    rim_glow = mix(RIM_HIGHLIGHT, (255, 235, 235), lift)
    rows = []
    for y in range(HEIGHT):
        row = []
        for x in range(WIDTH):
            if x == 0 or y == 0 or x == WIDTH - 1 or y == HEIGHT - 1:
                # The rim, and its lit facets: brighter along the top, shaded along the bottom.
                if y == 0:
                    color = rim_glow
                elif y == HEIGHT - 1 or x == WIDTH - 1:
                    color = SHADE
                else:
                    color = rim
            else:
                t = (y - 1) / (HEIGHT - 3)
                color = mix(body_top, body_bottom, t)
                if y == 1:
                    color = mix(color, rim_glow, 0.35 + 0.4 * lift)
            if disabled:
                gray = round(sum(color) / 3)
                color = mix(color, (gray, gray // 2, gray // 2), DISABLED)
            alpha = 255 if rounded(x, y, WIDTH, HEIGHT) else 0
            row.append((*color, alpha))
        rows.append(row)
    if hover:
        # The pointer's bar: white-hot down the left edge.
        for y in range(1, HEIGHT - 1):
            rows[y][1] = (255, 235, 235, 235)
    return rows


def icon():
    """The pack's own picture in the Resource Packs screen: a crystal button on the dark."""
    size = 64
    rows = []
    for y in range(size):
        row = []
        for x in range(size):
            if 10 <= x < 54 and 18 <= y < 46:
                if y == 18:
                    color = RIM_HIGHLIGHT
                elif y == 45 or x == 53:
                    color = SHADE
                elif x == 10 or y == 19:
                    color = RIM
                else:
                    t = (y - 19) / 26
                    color = mix(BODY_TOP, BODY_BOTTOM, t)
            else:
                color = mix((14, 0, 8), (34, 4, 14), y / size)
            row.append((*color, 255))
        rows.append(row)
    return rows


def png(rows) -> bytes:
    raw = b"".join(
        b"\x00" + b"".join(struct.pack("4B", *pixel) for pixel in row) for row in rows
    )

    def chunk(kind: bytes, data: bytes) -> bytes:
        body = kind + data
        return (
            struct.pack(">I", len(data))
            + body
            + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)
        )

    header = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def zip_pack(into: Path) -> None:
    """The pack as a zip with `pack.mcmeta` at its root, as a game folder's `resourcepacks/` takes."""
    into.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(into, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for path in sorted(PACK.rglob("*")):
            if path.is_file():
                archive.write(path, path.relative_to(PACK).as_posix())
    print(f"wrote {into}")


def main() -> int:
    SPRITES.mkdir(parents=True, exist_ok=True)
    for name, hover, disabled in (
        ("button", False, False),
        ("button_highlighted", True, False),
        ("button_disabled", False, True),
    ):
        (SPRITES / f"{name}.png").write_bytes(png(button(hover, disabled)))
        print(f"wrote {SPRITES / (name + '.png')}")
    # The sprite's own scaling, as vanilla's widget/button gives it: 200 × 20, a 3-pixel border,
    # the middle stretched.
    (SPRITES / "button.png.mcmeta").write_text(
        '{\n  "gui": {\n    "scaling": {\n      "type": "nine_slice",\n'
        '      "width": 200,\n      "height": 20,\n'
        '      "border": 3\n    }\n  }\n}\n',
        encoding="utf-8",
    )
    # Format 97 is the game's resource format (`horizon_core::version::RESOURCE_PACK_FORMAT`);
    # a lone `pack_format` is not enough from 65 up, the range has to be declared.
    (PACK / "pack.mcmeta").write_text(
        '{\n  "pack": {\n'
        '    "min_format": 97,\n'
        '    "max_format": 97,\n'
        '    "description": "Nexora: crystal-red buttons."\n  }\n}\n',
        encoding="utf-8",
    )
    print(f"wrote {PACK / 'pack.mcmeta'}")
    (PACK / "pack.png").write_bytes(png(icon()))
    print(f"wrote {PACK / 'pack.png'}")
    if "--zip" in sys.argv:
        at = sys.argv.index("--zip")
        zip_pack(Path(sys.argv[at + 1]) if len(sys.argv) > at + 1 else Path("Nexora.zip"))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
