"""N20 evidence runner: the status HUD's VR layouts on the stand-in.

Usage:
  python n20_verify.py standin --client <exe> --archive <MW2.PRJ> --mech-root <dir> --out <new dir>
      [--layouts helmet horizon cockpit single] [--heads still pose:0,0,20 pose:0,-30,0 pose:45,0,0]
      [--relief off|1] [--renderer gpu|cpu] [--shot 630] [--seconds 9] [--eye 2364x2364] [--frozen]
  python n20_verify.py sheet --runs <standin out> --out <file.png> [--scale 0.25]
  python n20_verify.py gif --frames <dir> --pattern '<glob>' --out <file.gif> [--scale 0.25] [--ms 120]

`standin` runs one bounded stand-in flight per layout and head script
(`MERCS_VR_HUD_LAYOUT`, `MERCS_VR_HEAD`), every MERCS lever stripped and
pinned, `MERCS_GRAPHICS` pointed at a fresh file in the run's folder so no
player's settings are read, the trace on. `--shot` is a frame, or
`<first>,<count>,<every>` for a sequence (writing them slows the frames,
so a bounded run may end before the last). It checks the log (the remade
Catapult drawn from its package, both eyes drawn, V5's and N06's
composition lines, N20's layout line unless `--frozen`, no renderer error,
no panic, the eye PNGs written) and reads each shot frame's row of the
trace: the compass's, the weapons table's and the lance list's pins seen
from the head (yaw right, pitch up) and their planes' lean from level, in
degrees. `--frozen` runs a build from before N20 (no layout lever, no
layout columns): the reproduction.

`sheet` lays every run's eye PNGs out as one contact sheet, a row a run.
`gif` packs PNG frames (sorted by name) into a clip. Both need Pillow.
Nothing here takes a timing.
"""

import argparse
import csv
import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COLUMNS = [
    f"{element}_{what}"
    for element in ("compass", "weapons", "lance")
    for what in ("yaw_deg", "pitch_deg", "tilt_deg")
]


def pinned(args, folder, layout, head):
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("MERCS_")}
    env.update(
        MERCS_PRJ=str(args.archive),
        MERCS_REMAKE=str(args.mech_root),
        MERCS_MECHS="remade",
        MERCS_TEXTURES="original",
        MERCS_TEXTURES_ACTORS="off",
        MERCS_WORLD_ASSETS="original",
        MERCS_SKY="original",
        MERCS_DRESSING="off",
        MERCS_RELIEF=args.relief,
        MERCS_RELIEF_GROUND="on",
        MERCS_RELIEF_STEEP="5,12",
        MERCS_SHEET_STEEP="5,12",
        MERCS_WORLD_RENDERER=args.renderer,
        MERCS_RENDERER="hardware",
        MERCS_TEXTURE_MIPS="off",
        MERCS_TEXTURE_FILTER="linear",
        MERCS_LIGHT_SPACE="srgb",
        MERCS_LIGHT_EXPOSURE="1",
        MERCS_EMISSION="on",
        MERCS_EMISSION_FOG="fogged",
        MERCS_RESOLUTION="1920x1080",
        MERCS_ENHANCED_HUD="1",
        MERCS_VIEW_PITCH="centred",
        MERCS_COCKPIT_MODE="active",
        MERCS_EIGHT_BIT="off",
        MERCS_WORLD_FAN="faces",
        MERCS_SELFTEST_EXPLOSION="0,0,-100000",
        MERCS_SELFTEST_LOCK="scanned",
        MERCS_SELFTEST_DAMAGE="1",
        MERCS_OPENING_FADE="on",
        MERCS_VR="stand-in",
        MERCS_VR_HEAD=head,
        MERCS_VR_EYE=args.eye,
        MERCS_VR_RATE="90",
        MERCS_VR_SHOT=str(args.shot),
        MERCS_VR_SECONDS=str(args.seconds),
        MERCS_VR_GLANCE="replace",
        MERCS_VR_BOB="cockpit",
        MERCS_VR_JOLT="cockpit",
        MERCS_VR_LEAN="clamp",
        MERCS_VR_HUD="on",
        MERCS_VR_HUD_ONCE="on",
        MERCS_VR_FADE="on",
        MERCS_VR_VIGNETTE="off",
        MERCS_VR_HUD_ANCHOR="head",
        MERCS_VR_HUD_DISTANCE=args.distance,
        MERCS_VR_HUD_SIZE=args.size,
        MERCS_VR_HUD_DASH="keep",
        MERCS_GPU_DEADLINE="120",
        MERCS_GRAPHICS=str(folder / "graphics.json"),
        MERCS_RENDER_OUT=str(folder),
        MERCS_LOG=str(folder / "client.log"),
        MERCS_VR_TRACE=str(folder / "vr-trace.csv"),
    )
    if not args.frozen:
        env["MERCS_VR_HUD_LAYOUT"] = layout
    return env


def shot_frames(shot):
    numbers = [int(n) for n in str(shot).split(",")]
    if len(numbers) == 1:
        return numbers
    first, count, every = numbers
    return [first + k * every for k in range(count)]


def trace_rows(path, frames):
    """The trace's rows for the shot frames: each placed element's columns."""
    if not path.exists():
        return {}
    wanted = {str(f) for f in frames}
    out = {}
    with path.open(newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle):
            if row.get("frame") in wanted:
                out[row["frame"]] = {
                    "hud_layout": row.get("hud_layout", ""),
                    "hud_size_deg": row.get("hud_size_deg", ""),
                    **{c: row.get(c, "") for c in COLUMNS},
                }
    return out


def standin(args):
    args.out.mkdir(parents=True, exist_ok=False)
    summary = []
    frames = shot_frames(args.shot)
    for layout in args.layouts:
        for head in args.heads:
            name = f"{layout}-" + head.replace(":", "-").replace(",", "_")
            folder = args.out / name
            folder.mkdir()
            env = pinned(args, folder, layout, head)
            command = [str(args.client), "sig2scn1", "--mech", "catapult"]
            with (folder / "process.log").open("w", encoding="utf-8") as log:
                process = subprocess.Popen(command, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT)
                try:
                    code = process.wait(timeout=args.timeout)
                except subprocess.TimeoutExpired:
                    subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], capture_output=True, timeout=30)
                    process.wait(timeout=30)
                    code = 124
            text = (folder / "process.log").read_text(encoding="utf-8", errors="replace")
            if (folder / "client.log").exists():
                text += (folder / "client.log").read_text(encoding="utf-8", errors="replace")
            pngs = sorted(p.name for p in folder.glob("vr-eye-*.png"))
            checks = {
                "exit 0": code == 0,
                "catapult drawn from its package": "catapult drawn from its package" in text,
                "world in each eye": "first frame reached the runtime: the world in each eye" in text,
                "V5 composition": "vr5: canopy HUD" in text,
                "N06 placement line": "vr: the status HUD follows the head" in text,
                "no 'reported an error'": "reported an error" not in text,
                "no panic": "panicked at" not in text,
                # A sequence's shots slow the stand-in's frames, so its bounded
                # run may end before the last: every shot taken has both eyes.
                "shots written": bool(pngs) and len(pngs) % 2 == 0 and len(pngs) <= 2 * len(frames),
                "relief as asked": ("relief: sig2scn1 is " in text) == (args.relief == "1"),
            }
            if not args.frozen:
                checks["N20 layout line"] = f"vr: the status HUD laid out as {layout}" in text
            rows = trace_rows(folder / "vr-trace.csv", frames)
            record = {
                "layout": layout,
                "head": head,
                "exit": code,
                "checks": checks,
                "ok": all(checks.values()),
                "command": command,
                "environment": {k: v for k, v in env.items() if k.startswith("MERCS_")},
                "hud_lines": [line for line in text.splitlines() if "status HUD" in line or line.startswith("vr5:")],
                "shot_lines": [line for line in text.splitlines() if line.startswith("vr: eye ")],
                "pngs": pngs,
                "placement": rows,
            }
            summary.append(record)
            (args.out / "summary.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
            first = rows.get(str(frames[0]), {})
            placed = " ".join(f"{c}={first.get(c, '')}" for c in COLUMNS)
            print(f"{name}: exit={code} ok={record['ok']} {[k for k, v in checks.items() if not v]} {placed}", flush=True)
    return 0 if all(r["ok"] for r in summary) else 1


def sheet(args):
    from PIL import Image, ImageDraw

    summary = json.loads((args.runs / "summary.json").read_text(encoding="utf-8"))
    tiles = []
    for record in summary:
        name = f"{record['layout']}-" + record["head"].replace(":", "-").replace(",", "_")
        row = []
        for png in record["pngs"]:
            image = Image.open(args.runs / name / png).convert("RGB")
            image = image.resize((int(image.width * args.scale), int(image.height * args.scale)), Image.LANCZOS)
            row.append((f"{name} {png}", image))
        tiles.append(row)
    width = max(sum(i.width for _, i in row) for row in tiles)
    height = sum(max(i.height for _, i in row) + 22 for row in tiles)
    out = Image.new("RGB", (width, height), (16, 16, 16))
    draw = ImageDraw.Draw(out)
    y = 0
    for row in tiles:
        x = 0
        for label, image in row:
            out.paste(image, (x, y + 22))
            draw.text((x + 4, y + 4), label, fill=(230, 230, 230))
            x += image.width
        y += max(i.height for _, i in row) + 22
    out.save(args.out)
    print(f"{len(tiles)} rows -> {args.out}")
    return 0


def gif(args):
    from PIL import Image

    frames = sorted(Path(args.frames).glob(args.pattern), key=lambda p: (len(p.name), p.name))
    if not frames:
        print("no frames")
        return 1
    images = []
    for path in frames:
        image = Image.open(path).convert("RGB")
        if args.scale != 1.0:
            image = image.resize((int(image.width * args.scale), int(image.height * args.scale)), Image.LANCZOS)
        images.append(image)
    images[0].save(args.out, save_all=True, append_images=images[1:], duration=args.ms, loop=0)
    print(f"{len(images)} frames -> {args.out}")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="mode", required=True)
    s = sub.add_parser("standin")
    s.add_argument("--client", type=Path, required=True)
    s.add_argument("--archive", type=Path, required=True)
    s.add_argument("--mech-root", type=Path, required=True)
    s.add_argument("--out", type=Path, required=True)
    s.add_argument("--layouts", nargs="+", default=["helmet", "horizon", "cockpit", "single"])
    # A held pose becomes the session's reference for yaw (V4's recentre), so a
    # turn is shot from the tour (MERCS_VR_HEAD=tour, its second pose).
    s.add_argument("--heads", nargs="+", default=["still", "pose:0,0,20", "pose:0,-30,0"])
    s.add_argument("--relief", choices=["off", "1"], default="off")
    s.add_argument("--renderer", choices=["gpu", "cpu"], default="gpu")
    s.add_argument("--distance", default="2")
    s.add_argument("--size", default="55")
    s.add_argument("--shot", default="630")
    s.add_argument("--seconds", type=int, default=9)
    s.add_argument("--eye", default="2364x2364")
    s.add_argument("--timeout", type=int, default=600)
    s.add_argument("--frozen", action="store_true", help="a build from before N20: no layout lever or columns")
    h = sub.add_parser("sheet")
    h.add_argument("--runs", type=Path, required=True)
    h.add_argument("--out", type=Path, required=True)
    h.add_argument("--scale", type=float, default=0.25)
    g = sub.add_parser("gif")
    g.add_argument("--frames", required=True)
    g.add_argument("--pattern", required=True)
    g.add_argument("--out", required=True)
    g.add_argument("--scale", type=float, default=0.25)
    g.add_argument("--ms", type=int, default=120)
    args = parser.parse_args()
    if args.mode == "standin":
        for name in ("client", "archive", "mech_root"):
            setattr(args, name, getattr(args, name).resolve())
        return standin(args)
    if args.mode == "sheet":
        return sheet(args)
    return gif(args)


if __name__ == "__main__":
    sys.exit(main())
