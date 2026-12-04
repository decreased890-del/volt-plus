#!/usr/bin/env python3
"""Bake Nexora's clips into game assets.

    python3 tools/nexora_assets.py --intro logo.mp4 --background creature.mp4 \
        --loading design/nexora/loading-screen.png --out crates/horizon-client/assets/nexora

What the game reads (`crates/horizon-client/src/nexora`):

    manifest.json           the clips' descriptions (`version`, `loading`, `intro`, `background`)
    loading.png             the loading picture, as given (the bar is drawn live over it)
    intro/NNNNN.jpg         the logo reveal: 1920x1080 JPEG frames at `fps`, ending on the logo
                            at the top middle over the backdrop's first frame
    intro/audio.f32         its sound, mono f32 little-endian at `audio_rate`
    background/NNNNN.jpg    the title backdrop, a loop: the clip with the logo at the top middle
    background/audio.f32    its sound, the loop's

The clips must be original work (the repository's `check_public_tree.py` refuses Mojang's
assets); this tool only re-encodes what it is given.

ffmpeg does the work: frames as JPEG (q=2, 4:2:0), sound decoded to raw f32. It needs an
`ffmpeg` on PATH or `--ffmpeg PATH`. The logo is taken from the reveal's last frame: a
luminance key keeps what is bright of it (the wordmark is red on near-black), so it can be
laid at the top of every backdrop frame, where the reveal leaves it.

    intro:     [reveal] .. full-screen logo .. last 1.5 s: the logo shrinks and rises to the
               top middle while the backdrop fades in under it (the "settle")
    background: the clip, the keyed logo at the top middle (38 % of the width), crossfaded
               from its last frame to its first over 0.6 s so the loop does not jump
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

MANIFEST_VERSION = 1
JPEG_Q = "2"
# Where the logo settles, as a fraction of the frame: its width, and its top edge.
LOGO_WIDTH = 0.38
LOGO_TOP = 0.045
# The reveal's last seconds, during which the logo settles and the backdrop fades in.
SETTLE_SECS = 1.5
LOOP_XFADE_SECS = 0.6


def run(args: list[str], *, quiet: bool = True) -> subprocess.CompletedProcess:
    cmd = [a for a in args]
    if quiet:
        cmd = [cmd[0], "-hide_banner", "-loglevel", "error", *cmd[1:]]
    result = subprocess.run(cmd, capture_output=True, text=True)
    if result.returncode != 0:
        sys.stderr.write(result.stderr)
        raise SystemExit(f"failed: {' '.join(cmd[:3])} ...")
    return result


def ffprobe_at(ffmpeg: Path) -> Path | None:
    """`ffprobe` beside `ffmpeg`, or on PATH; imageio's static build ships none."""
    beside = ffmpeg.parent / "ffprobe"
    if beside.is_file():
        return beside
    found = shutil.which("ffprobe")
    return Path(found) if found else None


def probe(ffmpeg: Path, path: Path) -> dict:
    """The clip's size, rate and length, from `ffprobe` when there is one, else from
    what `ffmpeg -i` prints."""
    import re

    ffprobe = ffprobe_at(ffmpeg)
    if ffprobe is not None:
        result = subprocess.run(
            [
                str(ffprobe), "-v", "error", "-select_streams", "v:0",
                "-show_entries", "stream=width,height,r_frame_rate,nb_frames,duration:format=duration",
                "-of", "json", str(path),
            ],
            capture_output=True, text=True,
        )
        if result.returncode == 0:
            data = json.loads(result.stdout or "{}")
            stream = (data.get("streams") or [{}])[0]
            num, _, den = (stream.get("r_frame_rate") or "30/1").partition("/")
            try:
                fps = float(num) / float(den or 1)
            except ValueError:
                fps = 30.0
            duration = float(stream.get("duration") or data.get("format", {}).get("duration") or 0.0)
            frames = int(stream.get("nb_frames") or 0) or int(round(duration * fps))
            return {
                "width": int(stream.get("width") or 1920),
                "height": int(stream.get("height") or 1080),
                "fps": fps,
                "frames": max(frames, 1),
                "duration": duration or frames / fps,
            }
    text = subprocess.run([str(ffmpeg), "-hide_banner", "-i", str(path)], capture_output=True, text=True).stderr
    size = re.search(r"Video:.*?, (\d{2,5})x(\d{2,5})[, ]", text)
    rate = re.search(r"([\d.]+) fps", text)
    tbr = re.search(r"(\d+) tbr", text)
    dur = re.search(r"Duration: (\d+):(\d+):([\d.]+)", text)
    width, height = (int(size.group(1)), int(size.group(2))) if size else (1920, 1080)
    fps = float(rate.group(1)) if rate else (float(tbr.group(1)) if tbr else 30.0)
    duration = 0.0
    if dur:
        duration = int(dur.group(1)) * 3600 + int(dur.group(2)) * 60 + float(dur.group(3))
    frames = int(round(duration * fps))
    return {"width": width, "height": height, "fps": fps, "frames": max(frames, 1), "duration": duration}


def has_audio(ffmpeg: Path, path: Path) -> bool:
    ffprobe = ffprobe_at(ffmpeg)
    if ffprobe is not None:
        result = subprocess.run(
            [str(ffprobe), "-v", "error", "-select_streams", "a:0", "-show_entries", "stream=codec_type", "-of", "csv=p=0", str(path)],
            capture_output=True, text=True,
        )
        return "audio" in result.stdout
    text = subprocess.run([str(ffmpeg), "-hide_banner", "-i", str(path)], capture_output=True, text=True).stderr
    return "Audio:" in text


def extract_audio(ffmpeg: Path, src: Path, dest: Path, rate: int) -> bool:
    """Decodes the clip's sound to mono f32 little-endian PCM at `rate`."""
    dest.parent.mkdir(parents=True, exist_ok=True)
    if not has_audio(ffmpeg, src):
        return False
    run([
        str(ffmpeg), "-y", "-i", str(src), "-vn", "-ac", "1", "-ar", str(rate),
        "-f", "f32le", str(dest),
    ])
    return True


def last_frame(ffmpeg: Path, src: Path, dest: Path, at: float) -> None:
    run([str(ffmpeg), "-y", "-ss", f"{max(at - 0.05, 0):.3f}", "-i", str(src), "-frames:v", "1", str(dest)])


def still_video(ffmpeg: Path, image: Path, seconds: float, fps: float, out: Path) -> Path:
    """A still held for `seconds` at `fps`, as a lossless video: the image2 demuxer's
    `-loop 1` keeps time exactly, which the `loop` filter does not."""
    out.parent.mkdir(parents=True, exist_ok=True)
    run([
        str(ffmpeg), "-y", "-loop", "1", "-framerate", f"{fps}", "-i", str(image),
        "-t", f"{seconds:.3f}", "-c:v", "ffv1", "-pix_fmt", "bgra", str(out),
    ])
    return out


def frame_at(ffmpeg: Path, src: Path, at: float, out: Path) -> Path:
    """The frame at `at` seconds, as a PNG."""
    out.parent.mkdir(parents=True, exist_ok=True)
    run([str(ffmpeg), "-y", "-ss", f"{at:.3f}", "-i", str(src), "-frames:v", "1", str(out)])
    return out


def scaled_png(ffmpeg: Path, image: Path, width: int, height: int, out: Path) -> Path:
    """The image scaled to `width x height`, as a PNG."""
    out.parent.mkdir(parents=True, exist_ok=True)
    run([str(ffmpeg), "-y", "-i", str(image), "-vf", f"scale={width}:{height}:flags=lanczos", "-frames:v", "1", str(out)])
    return out


def keyed_logo_png(ffmpeg: Path, last: Path, width: int, height: int, out: Path) -> Path:
    """The logo alone from the reveal's last frame (bright pixels: the wordmark is red
    on near-black), scaled to `width x height`, as a PNG with alpha."""
    out.parent.mkdir(parents=True, exist_ok=True)
    run([
        str(ffmpeg), "-y", "-i", str(last), "-vf",
        "format=rgba,lumakey=threshold=0.08:tolerance=0.06:softness=0.10,"
        f"scale={width}:{height}:flags=lanczos",
        "-frames:v", "1", str(out),
    ])
    return out


def bake_intro(ffmpeg: Path, src: Path, info: dict, backdrop: Path, out: Path, fps: float, work: Path) -> int:
    """The reveal, then the settle: its last SETTLE_SECS seconds fade to the backdrop's
    first frame while the logo, keyed out of the reveal's last frame, fades from the
    full frame to the top middle. Returns the frame count written.

    Every layer of the settle is a held still (a short lossless video from the image2
    demuxer, which keeps time exactly) and a `fade`: nothing here follows time by
    expression, so every ffmpeg reads it the same way.
    """
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.jpg"):
        old.unlink()
    (w, h) = (info["width"], info["height"])
    total = info["duration"]
    settle = min(SETTLE_SECS, total / 3)
    reveal = total - settle
    last_at = max(total - 0.05, 0.0)
    logo_w = int(w * LOGO_WIDTH) // 2 * 2
    logo_h = int(logo_w * h / w) // 2 * 2
    logo_y = int(h * LOGO_TOP)
    fade_in = settle * 0.6

    last_png = frame_at(ffmpeg, src, last_at, work / "intro-last.png")
    last_png = scaled_png(ffmpeg, last_png, w, h, work / "intro-last-sized.png")
    logo_png = keyed_logo_png(ffmpeg, last_png, logo_w, logo_h, work / "logo.png")
    # A transparent frame the size of the screen, with the logo at the top middle.
    logo_layer = work / "logo-layer.png"
    run([
        str(ffmpeg), "-y", "-f", "lavfi", "-i", f"color=c=black@0.0:s={w}x{h},format=rgba",
        "-i", str(logo_png), "-filter_complex",
        f"[0:v][1:v]overlay=x='(W-w)/2':y={logo_y}:format=auto,format=rgba[o]", "-map", "[o]",
        "-frames:v", "1", str(logo_layer),
    ])
    last_v = still_video(ffmpeg, last_png, settle, fps, work / "intro-last.mkv")
    logo_v = still_video(ffmpeg, logo_layer, settle, fps, work / "intro-logo.mkv")
    bg_v = still_video(ffmpeg, backdrop, settle, fps, work / "intro-bg.mkv")
    settle_v = work / "intro-settle.mkv"
    graph = ";".join([
        f"[1:v]format=rgba,fade=t=out:st=0:d={settle:.3f}:alpha=1[lastfull]",
        f"[2:v]format=rgba,colorchannelmixer=aa=0.96,fade=t=in:st=0:d={fade_in:.3f}:alpha=1[logosmall]",
        f"[0:v]scale={w}:{h}:flags=lanczos,format=rgba[bg]",
        "[bg][lastfull]overlay=0:0:shortest=1:format=auto[under]",
        "[under][logosmall]overlay=0:0:shortest=1:format=auto,format=yuv420p[o]",
    ])
    run([
        str(ffmpeg), "-y", "-i", str(bg_v), "-i", str(last_v), "-i", str(logo_v),
        "-filter_complex", graph, "-map", "[o]", "-frames:v", str(int(round(settle * fps))),
        "-c:v", "ffv1", "-pix_fmt", "bgra", str(settle_v),
    ])
    # The reveal, re-encoded, then the settle.
    reveal_v = work / "intro-reveal.mkv"
    run([
        str(ffmpeg), "-y", "-i", str(src), "-t", f"{reveal:.3f}", "-vf", f"fps={fps},scale={w}:{h}:flags=lanczos,format=yuv420p",
        "-c:v", "ffv1", "-pix_fmt", "bgra", str(reveal_v),
    ])
    concat_list = work / "intro-concat.txt"
    concat_list.write_text(f"file '{reveal_v.resolve()}'\nfile '{settle_v.resolve()}'\n")
    run([
        str(ffmpeg), "-y", "-f", "concat", "-safe", "0", "-i", str(concat_list),
        "-fps_mode", "cfr", "-r", f"{fps}", "-q:v", JPEG_Q, "-pix_fmt", "yuvj420p", str(out / "%05d.jpg"),
    ])
    return count_frames(out)


def count_frames(out: Path) -> int:
    return sum(1 for p in out.glob("*.jpg"))


def bake_background(ffmpeg: Path, src: Path, info: dict, logo_src: Path, logo_info: dict, out: Path, fps: float, work: Path) -> int:
    """The clip with the keyed logo at the top middle, its end crossfaded into its start
    so the loop does not jump. The logo is `logo_src`'s last frame (`logo_info`, the
    reveal's probe). Returns the frame count written."""
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.jpg"):
        old.unlink()
    (w, h) = (info["width"], info["height"])
    logo_at = max(logo_info["duration"] - 0.05, 0.0)
    logo_w = int(w * LOGO_WIDTH) // 2 * 2
    logo_h = int(logo_w * h / w) // 2 * 2
    logo_y = int(h * LOGO_TOP)
    duration = info["duration"]
    xfade = min(LOOP_XFADE_SECS, duration / 4)
    last_png = frame_at(ffmpeg, logo_src, logo_at, work / "bg-last.png")
    last_png = scaled_png(ffmpeg, last_png, w, h, work / "bg-last-sized.png")
    logo_png = keyed_logo_png(ffmpeg, last_png, logo_w, logo_h, work / "bg-logo.png")
    logo_layer = work / "bg-logo-layer.png"
    run([
        str(ffmpeg), "-y", "-f", "lavfi", "-i", f"color=c=black@0.0:s={w}x{h},format=rgba",
        "-i", str(logo_png), "-filter_complex",
        f"[0:v][1:v]overlay=x='(W-w)/2':y={logo_y}:format=auto,format=rgba[o]", "-map", "[o]",
        "-frames:v", "1", str(logo_layer),
    ])
    logo_v = still_video(ffmpeg, logo_layer, duration + 1.0, fps, work / "bg-logo.mkv")
    # The loop: [tail + head] crossfaded, then the rest, so the end joins the start.
    graph = ";".join([
        # scaled first, then split: the crossfade and the concat need one size
        f"[0:v]fps={fps},scale={w}:{h}:flags=lanczos,format=rgba,split=3[a][b][c]",
        f"[a]trim=start={duration - xfade:.3f},setpts=PTS-STARTPTS[tail]",
        f"[b]trim=end={xfade:.3f},setpts=PTS-STARTPTS[head]",
        f"[tail][head]xfade=transition=fade:duration={xfade:.3f}:offset=0[join]",
        f"[c]trim=start={xfade:.3f},setpts=PTS-STARTPTS[rest]",
        f"[join][rest]concat=n=2:v=1:a=0[looped]",
        f"[looped][1:v]overlay=0:0:shortest=1:format=auto,format=yuv420p[out]",
    ])
    run([
        str(ffmpeg), "-y", "-i", str(src), "-i", str(logo_v),
        "-filter_complex", graph, "-map", "[out]",
        "-frames:v", str(int(round(duration * fps))),
        "-q:v", JPEG_Q, "-pix_fmt", "yuvj420p", str(out / "%05d.jpg"),
    ])
    return count_frames(out)


def copy_loading(src: Path, out: Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src, out / "loading.png")


def bar_geometry(loading: Path) -> dict:
    """The bar and the percentage's place on the picture, as fractions. The design
    (`design/nexora/loading-screen.png`, 1672x941) has its bar at x 270..1275, y 520..545
    and its label to the right of it; the picture is drawn "contain"-fitted, so the
    fractions map onto any window."""
    from struct import unpack

    with open(loading, "rb") as f:
        head = f.read(24)
    if head[:8] != b"\x89PNG\r\n\x1a\n":
        raise SystemExit(f"{loading} is not a PNG")
    width, height = unpack(">II", head[16:24])
    x0, x1, y0, y1 = 270.0, 1275.0, 520.0, 545.0
    # The design's own geometry, when the picture is the design's size; else the same
    # proportions.
    kx, ky = width / 1672.0, height / 941.0
    return {
        "bar": [x0 * kx / width, y0 * ky / height, x1 * kx / width, y1 * ky / height],
        "label": [x1 * kx / width + 12.0 / width, y0 * ky / height, (x1 + 110.0) * kx / width, y1 * ky / height],
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--intro", required=True, type=Path, help="the logo reveal (mp4)")
    parser.add_argument("--background", required=True, type=Path, help="the creature loop (mp4)")
    parser.add_argument("--loading", required=True, type=Path, help="the loading picture (png)")
    parser.add_argument("--out", type=Path, default=Path("crates/horizon-client/assets/nexora"))
    parser.add_argument("--ffmpeg", default=os.environ.get("FFMPEG") or shutil.which("ffmpeg") or "ffmpeg")
    parser.add_argument("--intro-fps", type=float, default=30.0, help="frames a second kept for the reveal (default 30)")
    parser.add_argument("--background-fps", type=float, default=None, help="frames a second kept for the loop (default: the clip's)")
    parser.add_argument("--audio-rate", type=int, default=24000, help="hertz of the sound's PCM (default 24000)")
    parser.add_argument("--width", type=int, default=854,
                        help="frames are scaled to this width (even), keeping the clip's shape (default 854, optimized for mobile)")
    parser.add_argument("--bar", type=float, nargs=4, metavar=("X0", "Y0", "X1", "Y1"),
                        help="the loading bar on the picture, in pixels (default: the design's 270 520 1275 545)")
    args = parser.parse_args()

    ffmpeg = Path(args.ffmpeg).expanduser().resolve()
    if not ffmpeg.is_file():
        raise SystemExit(f"ffmpeg not found at {ffmpeg}")
    for p in (args.intro, args.background, args.loading):
        if not p.is_file():
            raise SystemExit(f"missing: {p}")

    out = args.out
    out.mkdir(parents=True, exist_ok=True)
    intro_info = probe(ffmpeg, args.intro)
    back_info = probe(ffmpeg, args.background)
    intro_fps = args.intro_fps
    back_fps = args.background_fps or min(back_info["fps"], 30.0)

    print(f"intro: {intro_info['width']}x{intro_info['height']} @ {intro_info['fps']:.3f} fps, {intro_info['duration']:.2f} s")
    print(f"background: {back_info['width']}x{back_info['height']} @ {back_info['fps']:.3f} fps, {back_info['duration']:.2f} s")
    # Both clips are baked at one size: the reveal's shape, `--width` wide.
    out_w = max(args.width // 2 * 2, 256)
    out_h = out_w * intro_info["height"] // intro_info["width"] // 2 * 2
    for info in (intro_info, back_info):
        info["width"], info["height"] = out_w, out_h

    with tempfile.TemporaryDirectory(prefix="nexora-") as tmp:
        tmp = Path(tmp)
        # The backdrop first: the intro's settle fades in under its first frame with the logo.
        back_frames = bake_background(ffmpeg, args.background, back_info, args.intro, intro_info, out / "background", back_fps, tmp)
        # The intro settles onto the backdrop's first frame (the raw clip's, without the
        # logo: the settle lays the moving logo itself).
        first = tmp / "first.png"
        run([str(ffmpeg), "-y", "-i", str(args.background), "-frames:v", "1", str(first)])
        intro_frames = bake_intro(ffmpeg, args.intro, intro_info, first, out / "intro", intro_fps, tmp)
        copy_loading(args.loading, out)

    intro_audio = extract_audio(ffmpeg, args.intro, out / "intro" / "audio.f32", args.audio_rate)
    back_audio = extract_audio(ffmpeg, args.background, out / "background" / "audio.f32", args.audio_rate)

    (w, h) = (intro_info["width"], intro_info["height"])
    loading_w, loading_h = png_size(args.loading)
    bar = bar_geometry(args.loading) if args.bar is None else {
        "bar": [args.bar[0] / loading_w, args.bar[1] / loading_h, args.bar[2] / loading_w, args.bar[3] / loading_h],
        "label": [(args.bar[2] + 12.0) / loading_w, args.bar[1] / loading_h, (args.bar[2] + 110.0) / loading_w, args.bar[3] / loading_h],
    }
    manifest = {
        "version": MANIFEST_VERSION,
        "loading": {"image": "loading.png", **bar},
        "intro": {
            "dir": "intro", "fps": intro_fps, "width": w, "height": h, "frames": intro_frames,
            "audio": "intro/audio.f32" if intro_audio else None, "audio_rate": args.audio_rate if intro_audio else 0,
            "loop": False,
        },
        "background": {
            "dir": "background", "fps": back_fps, "width": w, "height": h, "frames": back_frames,
            "audio": "background/audio.f32" if back_audio else None, "audio_rate": args.audio_rate if back_audio else 0,
            "loop": True,
        },
    }
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    size = sum(p.stat().st_size for p in out.rglob("*") if p.is_file())
    print(f"wrote {out}: intro {intro_frames} frames, background {back_frames} frames, {size / 1e6:.1f} MB")


def png_size(path: Path) -> tuple[int, int]:
    from struct import unpack

    with open(path, "rb") as f:
        head = f.read(24)
    return unpack(">II", head[16:24])


if __name__ == "__main__":
    main()
