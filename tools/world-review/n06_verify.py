"""N06 evidence runner: the status HUD in a headset, on the stand-in.

Usage:
  python n06_verify.py standin --client <exe> --archive <MW2.PRJ> --mech-root <dir> --out <new dir>
      [--relief off|1] [--renderer gpu|cpu] [--anchor head|cockpit] [--heads pose:0,0,0 tour sway ...]
      [--hud on|off] [--shot 300] [--seconds 7] [--eye 2364x2364] [--trace]
  python n06_verify.py eyetest --test-binary <mercs_client-*.exe> --archive <MW2.PRJ> --mech-root <dir> --out <new dir>
  python n06_verify.py gif --frames <dir> --pattern '<glob>' --out <file.gif> [--scale 0.25]

`standin` runs one bounded stand-in flight per head script (`MERCS_VR_HEAD`),
every MERCS lever stripped and pinned, `MERCS_GRAPHICS` pointed at a fresh
file in the run's folder so no player's settings are read, and checks the
log: the remade Catapult drawn from its package, the eyes drawn, V5's and
N06's composition lines, no renderer error. With `--trace` each run writes
`vr-trace.csv` and its report (`vr_trace_report.py`), whose `status_hud`
section gives the HUD's and the aim's spread in each eye.

`eyetest` runs the ignored stand-in GPU test
`n06_the_status_hud_follows_the_head_and_the_aim_stays_in_the_world` once
per ground-detail state (off, 1), every MERCS lever stripped and pinned,
bounded by a timeout, and checks it passed and drew from the package.

`gif` packs PNG frames (sorted by name) into a clip, scaled down, for
motion review; it needs Pillow. Nothing here takes a timing.
"""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def pinned(args, folder, head):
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
        MERCS_VR_HUD=args.hud,
        MERCS_VR_FADE="on",
        MERCS_VR_VIGNETTE="off",
        MERCS_VR_HUD_ANCHOR=args.anchor,
        MERCS_VR_HUD_DISTANCE=args.distance,
        MERCS_VR_HUD_SIZE=args.size,
        MERCS_GPU_DEADLINE="120",
        MERCS_GRAPHICS=str(folder / "graphics.json"),
        MERCS_RENDER_OUT=str(folder),
        MERCS_LOG=str(folder / "client.log"),
    )
    if args.trace:
        env["MERCS_VR_TRACE"] = str(folder / "vr-trace.csv")
    return env


def standin(args):
    args.out.mkdir(parents=True, exist_ok=False)
    summary = []
    for head in args.heads:
        name = head.replace(":", "-").replace(",", "_")
        folder = args.out / name
        folder.mkdir()
        env = pinned(args, folder, head)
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
        checks = {
            "exit 0": code == 0,
            "catapult drawn from its package": "catapult drawn from its package" in text,
            "world in each eye": "first frame reached the runtime: the world in each eye" in text,
            "V5 composition": "vr5: canopy HUD" in text or args.hud == "off",
            "no 'reported an error'": "reported an error" not in text,
            "no panic": "panicked at" not in text,
            "shot written": len(list(folder.glob("vr-eye-*.png"))) == 2,
            "relief as asked": ("relief: sig2scn1 is " in text) == (args.relief == "1"),
        }
        if args.expect_n06:
            checks["N06 placement line"] = "vr: the status HUD " in text
        record = {
            "head": head,
            "exit": code,
            "checks": checks,
            "ok": all(checks.values()),
            "command": command,
            "environment": {k: v for k, v in env.items() if k.startswith("MERCS_")},
            "n06_lines": [line for line in text.splitlines() if "status HUD" in line or line.startswith("vr5:")],
            "shot_lines": [line for line in text.splitlines() if line.startswith("vr: eye ")],
        }
        trace = folder / "vr-trace.csv"
        if args.trace and trace.exists():
            report = folder / "vr-trace-report.json"
            subprocess.run(
                [sys.executable, str(HERE / "vr_trace_report.py"), str(trace), "--json", str(report), "--skip", "120"],
                capture_output=True,
                timeout=600,
            )
            if report.exists():
                record["status_hud"] = json.loads(report.read_text(encoding="utf-8")).get("status_hud")
        summary.append(record)
        (args.out / "summary.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
        print(f"{head}: exit={code} ok={record['ok']} {[k for k, v in checks.items() if not v]}", flush=True)
    return 0 if all(r["ok"] for r in summary) else 1


def eyetest(args):
    args.out.mkdir(parents=True, exist_ok=False)
    summary = []
    test = "vr_frames::eye_tests::n06_the_status_hud_follows_the_head_and_the_aim_stays_in_the_world"
    for relief in ["off", "1"]:
        folder = args.out / ("relief-" + relief)
        folder.mkdir()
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
            MERCS_RELIEF=relief,
            MERCS_RELIEF_GROUND="on",
            MERCS_RELIEF_STEEP="5,12",
            MERCS_SHEET_STEEP="5,12",
            MERCS_WORLD_RENDERER="gpu",
            MERCS_TEXTURE_MIPS="off",
            MERCS_TEXTURE_FILTER="linear",
            MERCS_LIGHT_SPACE="srgb",
            MERCS_LIGHT_EXPOSURE="1",
            MERCS_EMISSION="on",
            MERCS_EMISSION_FOG="fogged",
            MERCS_VR="stand-in",
            MERCS_VR_HEAD="still",
            MERCS_VR_GLANCE="replace",
            MERCS_VR_BOB="cockpit",
            MERCS_VR_JOLT="cockpit",
            MERCS_VR_LEAN="clamp",
            MERCS_VR_HUD="on",
            MERCS_VR_EYE=args.eye,
            MERCS_VIEWS_OUT=str(folder),
            MERCS_GPU_DEADLINE="120",
            MERCS_COCKPIT_MODE="active",
        )
        command = [str(args.test_binary), test, "--ignored", "--exact", "--nocapture", "--test-threads=1"]
        with (folder / "test.log").open("w", encoding="utf-8") as log:
            process = subprocess.Popen(command, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT)
            try:
                code = process.wait(timeout=args.timeout)
            except subprocess.TimeoutExpired:
                subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], capture_output=True, timeout=30)
                process.wait(timeout=30)
                code = 124
        text = (folder / "test.log").read_text(encoding="utf-8", errors="replace")
        on = str(relief == "1").lower()
        checks = {
            "exit 0": code == 0,
            "1 passed": "1 passed; 0 failed" in text,
            "catapult drawn from its package": "catapult drawn from its package" in text,
            "relief as asked": f"n06: enhanced relief installed={on}, drawn={on}" in text,
            "no 'reported an error'": "reported an error" not in text,
        }
        record = {
            "relief": relief,
            "exit": code,
            "checks": checks,
            "ok": all(checks.values()),
            "pngs": len(list(folder.glob("*.png"))),
            "command": command,
            "environment": {k: v for k, v in env.items() if k.startswith("MERCS_")},
        }
        summary.append(record)
        (args.out / "summary.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
        print(f"relief={relief}: exit={code} ok={record['ok']} pngs={record['pngs']} {[k for k, v in checks.items() if not v]}", flush=True)
        if not record["ok"]:
            return 1
    return 0


def gif(args):
    from PIL import Image

    frames = sorted(Path(args.frames).glob(args.pattern))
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
    s.add_argument("--relief", choices=["off", "1"], default="off")
    s.add_argument("--renderer", choices=["gpu", "cpu"], default="gpu")
    s.add_argument("--anchor", choices=["head", "cockpit"], default="head")
    s.add_argument("--distance", default="2")
    s.add_argument("--size", default="80")
    s.add_argument("--hud", choices=["on", "off"], default="on")
    s.add_argument("--heads", nargs="+", default=["still"])
    s.add_argument("--shot", type=int, default=300)
    s.add_argument("--seconds", type=int, default=7)
    s.add_argument("--eye", default="2364x2364")
    s.add_argument("--timeout", type=int, default=300)
    s.add_argument("--trace", action="store_true")
    s.add_argument("--expect-n06", action="store_true", help="require N06's placement line (not for the frozen build)")
    e = sub.add_parser("eyetest")
    e.add_argument("--test-binary", type=Path, required=True)
    e.add_argument("--archive", type=Path, required=True)
    e.add_argument("--mech-root", type=Path, required=True)
    e.add_argument("--out", type=Path, required=True)
    e.add_argument("--eye", default="2364x2364")
    e.add_argument("--timeout", type=int, default=900)
    g = sub.add_parser("gif")
    g.add_argument("--frames", required=True)
    g.add_argument("--pattern", required=True)
    g.add_argument("--out", required=True)
    g.add_argument("--scale", type=float, default=0.25)
    g.add_argument("--ms", type=int, default=150)
    args = parser.parse_args()
    if args.mode == "standin":
        for name in ("client", "archive", "mech_root"):
            setattr(args, name, getattr(args, name).resolve())
        return standin(args)
    if args.mode == "eyetest":
        for name in ("test_binary", "archive", "mech_root"):
            setattr(args, name, getattr(args, name).resolve())
        return eyetest(args)
    return gif(args)


if __name__ == "__main__":
    sys.exit(main())
