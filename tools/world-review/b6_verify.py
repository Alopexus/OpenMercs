"""B6 evidence runner: the side panels leaned for where the headset places
them, what is fixed in the cockpit riding it, and the compass's height, on
the stand-in.

Usage:
  python b6_verify.py standin --client <exe> --archive <MW2.PRJ> --mech-root <dir> --out <new dir>
      [--layouts pilot horizon] [--heads still] [--modes active quiet] [--leans on corner off]
      [--compass 12 18] [--radar 1|4] [--relief off|1] [--renderer gpu|cpu]
      [--shot 630 | <first>,<count>,<every>] [--seconds 9] [--eye 2364x2364]
      [--replay <flight.json>] [--set KEY=VALUE ...] [--local <scratch dir>]
  python b6_verify.py crop --runs <standin out> --out <file.png> [--what weapons|lance|compass|map]
      [--desktop <png> ...] [--scale 0.5]
  python b6_verify.py drift --trace <vr-trace.csv> [--out <json>]

`standin` is n20_verify.py's stand-in flight with every MERCS lever stripped
and pinned (its set, B5's, and B6's: `MERCS_COCKPIT_MODE`,
`MERCS_VR_HUD_LEAN`, `MERCS_VR_COMPASS_PITCH`, `MERCS_RADAR_MODE`), one run
per layout, head script, cockpit mode, lean and compass height. Before each
run it waits (bounded) while another client build runs on the machine, and
each run is bounded by `timeout.exe`. With `--local` the run writes its
frames to a local folder and copies them to `--out` after (PNGs written to
the share slow the stand-in's frames). `--replay` flies a recorded flight
back in the stand-in, for walking, jumps and landings. `crop` lays the same
region of every run's first eye (and of the desktop frames given) side by
side. `drift` reads one trace's B6 columns: how far the cockpit moved and
how far B5's placement would have stood off it, frame by frame. Nothing
here takes a timing.
"""

import argparse
import csv
import json
import math
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import n20_verify  # noqa: E402  (no side effects at import)

TIMEOUT_EXE = r"C:\Program Files\Git\usr\bin\timeout.exe"
B6_COLUMNS = [
    "hud_layout",
    "tick",
    "compass_yaw_deg",
    "compass_pitch_deg",
    "weapons_lean_deg",
    "lance_lean_deg",
    "map_on_display",
    "cockpit_ride_cm",
    "map_drift_px",
    "compass_drift_px",
    "weapons_drift_px",
    "lance_drift_px",
]
WATCHED = [p for p in os.environ.get("MERCS_GPU_WATCH", "").split(os.pathsep) if p]


def other_clients():
    """Client builds running from the lanes' folders (any name)."""
    script = (
        "Get-Process | Where-Object { $_.Path -and ("
        + " -or ".join(f"$_.Path -like '{w}\\*'" for w in WATCHED)
        + ") } | ForEach-Object { $_.Path }"
    )
    out = subprocess.run(["powershell", "-NoProfile", "-Command", script], capture_output=True, text=True, timeout=60)
    return [line.strip() for line in out.stdout.splitlines() if line.strip().lower().endswith(".exe")]


def wait_for_gpu(limit=3600):
    waited = 0
    while True:
        running = other_clients()
        if not running:
            return waited
        if waited >= limit:
            raise SystemExit(f"another client is still running after {limit} s: {running}")
        print(f"waiting for {running}", flush=True)
        time.sleep(30)
        waited += 30


def pinned(args, folder, out_folder, layout, head, mode, lean, compass):
    env = n20_verify.pinned(args, out_folder, layout, head)
    env["MERCS_RENDER_OUT"] = str(folder)
    env["MERCS_COCKPIT_MODE"] = mode
    env["MERCS_VR_HUD_DASH"] = args.dash
    env["MERCS_VR_HUD_LEAN"] = lean
    env["MERCS_RADAR_MODE"] = args.radar
    if compass:
        env["MERCS_VR_COMPASS_PITCH"] = compass
    for pair in args.set:
        key, _, value = pair.partition("=")
        env[key] = value
    return env


def trace_rows(path, frames):
    if not path.exists():
        return {}
    wanted = {str(f) for f in frames}
    out = {}
    with path.open(newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle):
            if row.get("frame") in wanted:
                out[row["frame"]] = {c: row.get(c, "") for c in n20_verify.COLUMNS + B6_COLUMNS}
    return out


def standin(args):
    args.out.mkdir(parents=True, exist_ok=False)
    summary = []
    frames = n20_verify.shot_frames(args.shot)
    for layout in args.layouts:
        for head in args.heads:
            for mode in args.modes:
                for lean in args.leans:
                    for compass in args.compass or [""]:
                        name = "-".join(
                            [layout, head.replace(":", "-").replace(",", "_"), mode, f"lean-{lean}"]
                            + ([f"compass-{compass}"] if compass else [])
                        )
                        out_folder = args.out / name
                        out_folder.mkdir()
                        folder = (args.local / name) if args.local else out_folder
                        folder.mkdir(parents=True, exist_ok=True)
                        env = pinned(args, folder, out_folder, layout, head, mode, lean, compass)
                        command = [str(args.client), "sig2scn1", "--mech", "catapult"]
                        if args.replay:
                            command += ["--replay", str(args.replay)]
                        waited = wait_for_gpu()
                        with (out_folder / "process.log").open("w", encoding="utf-8") as log:
                            code = subprocess.run(
                                [TIMEOUT_EXE, str(args.timeout)] + command,
                                cwd=ROOT,
                                env=env,
                                stdout=log,
                                stderr=subprocess.STDOUT,
                            ).returncode
                        if args.local:
                            for item in folder.iterdir():
                                shutil.copy2(item, out_folder / item.name)
                            shutil.rmtree(folder)
                        text = (out_folder / "process.log").read_text(encoding="utf-8", errors="replace")
                        if (out_folder / "client.log").exists():
                            text += (out_folder / "client.log").read_text(encoding="utf-8", errors="replace")
                        pngs = sorted(p.name for p in out_folder.glob("vr-eye-*.png"))
                        checks = {
                            "exit 0": code == 0,
                            "catapult drawn from its package": "catapult drawn from its package" in text,
                            "world in each eye": "first frame reached the runtime: the world in each eye" in text,
                            "no 'reported an error'": "reported an error" not in text,
                            "no panic": "panicked at" not in text,
                            "shots written": bool(pngs) and len(pngs) % 2 == 0,
                            "layout line": f"vr: the status HUD laid out as {layout}" in text,
                            "lean line": "MERCS_VR_HUD_LEAN" in text,
                        }
                        if compass:
                            checks["compass at its height"] = any(
                                f"the compass {lock} at +0.0 yaw +{float(compass):.1f} pitch" in text
                                for lock in ("cockpit", "horizon", "upright")
                            )
                        record = {
                            "name": name,
                            "layout": layout,
                            "head": head,
                            "mode": mode,
                            "lean": lean,
                            "compass": compass,
                            "exit": code,
                            "waited_s": waited,
                            "checks": checks,
                            "ok": all(checks.values()),
                            "command": command,
                            "environment": {k: v for k, v in env.items() if k.startswith("MERCS_")},
                            "b6_lines": [
                                line
                                for line in text.splitlines()
                                if "side panels" in line or "laid out as" in line or "satellite map" in line
                            ],
                            "pngs": pngs,
                            "placement": trace_rows(out_folder / "vr-trace.csv", frames),
                        }
                        summary.append(record)
                        (args.out / "summary.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
                        print(f"{name}: exit={code} ok={record['ok']} {[k for k, v in checks.items() if not v]}", flush=True)
    return 0 if all(r["ok"] for r in summary) else 1


# The stand-in's eye: 100 degrees across, square.
HALF_FIELD = 50.0
REGIONS = {
    # yaw from, yaw to, pitch from (up), pitch to (down), degrees from the eye's middle
    "weapons": (8.0, 36.0, 14.0, -16.0),
    "lance": (-34.0, -8.0, 12.0, -14.0),
    "compass": (-30.0, 30.0, 32.0, 4.0),
    "map": (-22.0, 22.0, -10.0, -44.0),
}


def crop_box(size, region):
    w, h = size
    f = (w / 2) / math.tan(math.radians(HALF_FIELD))
    y0, y1, p0, p1 = region
    x = lambda yaw: w / 2 + f * math.tan(math.radians(yaw))
    y = lambda pitch: h / 2 - f * math.tan(math.radians(pitch))
    return (int(x(y0)), int(y(p0)), int(x(y1)), int(y(p1)))


def crop(args):
    from PIL import Image, ImageDraw

    tiles = []
    for path in args.desktop or []:
        image = Image.open(path).convert("RGB")
        box = {"weapons": (1380, 0, 1920, 1080), "lance": (0, 0, 560, 400), "compass": (480, 0, 1440, 200), "map": (0, 0, 1920, 1080)}[args.what]
        tiles.append((f"desktop {Path(path).parent.name}/{Path(path).name}", image.crop(box)))
    summary = json.loads((args.runs / "summary.json").read_text(encoding="utf-8"))
    for record in summary:
        eyes = [p for p in record["pngs"] if p.startswith("vr-eye-0-")]
        for png in eyes[: args.per_run]:
            image = Image.open(args.runs / record["name"] / png).convert("RGB")
            tiles.append((f"{record['name']} {png}", image.crop(crop_box(image.size, REGIONS[args.what]))))
    scaled = [(label, i.resize((max(1, int(i.width * args.scale)), max(1, int(i.height * args.scale))), Image.LANCZOS)) for label, i in tiles]
    columns = args.columns
    rows = [scaled[k : k + columns] for k in range(0, len(scaled), columns)]
    width = max(sum(i.width for _, i in row) for row in rows)
    height = sum(max(i.height for _, i in row) + 22 for row in rows)
    out = Image.new("RGB", (width, height), (16, 16, 16))
    draw = ImageDraw.Draw(out)
    y = 0
    for row in rows:
        x = 0
        for label, image in row:
            out.paste(image, (x, y + 22))
            draw.text((x + 4, y + 4), label, fill=(230, 230, 230))
            x += image.width
        y += max(i.height for _, i in row) + 22
    out.save(args.out)
    print(f"{len(tiles)} tiles -> {args.out}")
    return 0


def number(value):
    try:
        return float(value)
    except (TypeError, ValueError):
        return None


def drift(args):
    columns = ["cockpit_ride_cm", "map_drift_px", "compass_drift_px", "weapons_drift_px", "lance_drift_px"]
    values = {c: [] for c in columns}
    frames = 0
    with Path(args.trace).open(newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle):
            frames += 1
            for c in columns:
                v = number(row.get(c))
                if v is not None:
                    values[c].append((int(row["frame"]), int(row.get("tick") or 0), v))
    report = {"frames": frames}
    for c, vs in values.items():
        if not vs:
            report[c] = None
            continue
        ordered = sorted(v for _, _, v in vs)
        report[c] = {
            "frames": len(vs),
            "max": ordered[-1],
            "p50": ordered[len(ordered) // 2],
            "p95": ordered[int(len(ordered) * 0.95)],
            "over_2": sum(1 for v in ordered if v > 2.0),
            "largest_at": max(vs, key=lambda t: t[2])[:2],
        }
    text = json.dumps(report, indent=2)
    print(text)
    if args.out:
        Path(args.out).write_text(text, encoding="utf-8")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="mode_", required=True)
    s = sub.add_parser("standin")
    s.add_argument("--client", type=Path, required=True)
    s.add_argument("--archive", type=Path, required=True)
    s.add_argument("--mech-root", type=Path, required=True)
    s.add_argument("--out", type=Path, required=True)
    s.add_argument("--local", type=Path)
    s.add_argument("--layouts", nargs="+", default=["pilot"])
    s.add_argument("--heads", nargs="+", default=["still"])
    s.add_argument("--modes", nargs="+", default=["active"])
    s.add_argument("--leans", nargs="+", default=["on"])
    s.add_argument("--compass", nargs="*", default=[])
    s.add_argument("--dash", default="keep")
    s.add_argument("--radar", default="1")
    s.add_argument("--relief", choices=["off", "1"], default="off")
    s.add_argument("--renderer", choices=["gpu", "cpu"], default="gpu")
    s.add_argument("--distance", default="10")
    s.add_argument("--size", default="55")
    s.add_argument("--shot", default="630")
    s.add_argument("--seconds", type=int, default=9)
    s.add_argument("--eye", default="2364x2364")
    s.add_argument("--timeout", type=int, default=900)
    s.add_argument("--replay", type=Path)
    s.add_argument("--set", nargs="*", default=[])
    s.set_defaults(frozen=False)
    c = sub.add_parser("crop")
    c.add_argument("--runs", type=Path, required=True)
    c.add_argument("--out", type=Path, required=True)
    c.add_argument("--what", choices=sorted(REGIONS), default="weapons")
    c.add_argument("--desktop", nargs="*")
    c.add_argument("--scale", type=float, default=0.5)
    c.add_argument("--columns", type=int, default=4)
    c.add_argument("--per-run", type=int, default=1)
    d = sub.add_parser("drift")
    d.add_argument("--trace", required=True)
    d.add_argument("--out")
    args = parser.parse_args()
    if args.mode_ == "standin":
        for name in ("client", "archive", "mech_root"):
            setattr(args, name, getattr(args, name).resolve())
        return standin(args)
    if args.mode_ == "crop":
        return crop(args)
    return drift(args)


if __name__ == "__main__":
    sys.exit(main())
