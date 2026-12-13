"""The GTX 960 frame census: summarise census960.ps1's run folders.

    python -I census960.py <results folder>...   -> a table per run, then per case/variant means

A selftest/probe run: the profile's GPU rows (busy = sum of rows less
`between`), whole frames, the CPU phases (compose less the device's wait).
A window/net run: frames.csv from MERCS_FRAME_LOG, the first 8 s left out
(loading, the fade); interval, compose, GPU busy and passes. **compose is not
the CPU's work**: it holds `acquire_ms`, the wait for the window's image
(where a GPU two frames behind holds the CPU); `work` is compose less it.

    python -I census960.py --split <results folder>...   -> each run's CPU split

`--split` reads the `lit split:` lines (MERCS_LIT_SPLIT, every 900 frames;
the first left out where there are more, for the loading's frames) and
prints the CPU's frame part by part, grouped by its prefix (step, net,
predraw, gather, props, cockpit, hud, sprites, device, sound; the lit
phase's own parts unprefixed; `props casting` and `casters` the shadow map's), largest first (lane cpu960).
"""
import csv
import re
import statistics as st
import sys
from collections import defaultdict
from pathlib import Path

ROW = re.compile(r'^(?:profile|debris cost): gpu row "(?P<label>[^"]+)" mean (?P<mean>[\d.]+) p95 (?P<p95>[\d.]+)')
CPU = re.compile(r"^profile: total steps (?P<steps>[\d.]+) ms/frame, frame hooks (?P<hooks>[\d.]+) ms/frame; (?P<frames>\d+) frames: frame (?P<frame>[\d.]+) ms, (?P<rest>.*)$")
PHASE = re.compile(r"(?P<name>[a-z]+) (?P<mean>[\d.]+) \(worst")
WHOLE = re.compile(r"^profile: whole frames \d+ frames: median (?P<med>[\d.]+) ms, p95 (?P<p95>[\d.]+)")
PROBECPU = re.compile(r"^debris cost: \d+ frames; compose ms mean (?P<c>[\d.]+) median (?P<cm>[\d.]+) p95 [\d.]+ max [\d.]+; device ms mean (?P<d>[\d.]+)")
DEVCPU = re.compile(r"^(?:profile|debris cost): gpu device cpu: uploads (?P<u>[\d.]+), record (?P<r>[\d.]+), submit (?P<s>[\d.]+)")
SHORT = {
    "world: relief ground": "ground", "world: props": "props", "world: fans": "fans",
    "world: plumes and trails": "plumes", "world: shadow map": "shadows", "world: remade sky": "sky",
    "interior: opaque (lights per fragment)": "cockpit", "interior: glass": "glass",
    "interior: shadow tiles": "ck_shadow", "dash: canvas redraws": "dash", "HUD: draws": "hud",
    "remade Mechs": "mechs", "post: fade, flash, vignette": "post", "world: water": "water",
    "between submissions (hold off)": "between", "frame span": "span", "sum of rows": "sum",
}
COLS = {
    "world_terrain": "ground", "world_props": "props", "world": "fans", "world_plumes": "plumes",
    "shadow_map": "shadows", "world_sky": "sky", "interior_opaque": "cockpit", "interior_glass": "glass",
    "interior_shadows": "ck_shadow", "dash_canvas": "dash", "hud": "hud", "remade": "mechs", "post": "post",
    "world_water": "water", "between": "between", "world_uploads": "w_upl", "hud_uploads": "hud_upl",
    "panes": "panes", "window": "window", "dash_uploads": "dash_upl", "dash_feed": "feed", "other": "other",
}


def selftest(path):
    out = {"kind": "selftest"}
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if m := ROW.match(line):
            out[SHORT.get(m["label"], m["label"])] = float(m["mean"])
        elif m := CPU.match(line):
            phases = {p["name"]: float(p["mean"]) for p in PHASE.finditer(m["rest"])}
            out["cpu_frames"] = int(m["frames"])
            out["steps"] = float(m["steps"]) + float(m["hooks"])
            out["compose"] = float(m["frame"]) - phases.get("device", 0.0)
            out["device_wait"] = phases.get("device", 0.0)
        elif m := WHOLE.match(line):
            out["whole_med"] = float(m["med"])
            out["whole_p95"] = float(m["p95"])
        elif m := PROBECPU.match(line):
            out["compose"] = float(m["cm"])
            out["device_wait"] = float(m["d"])
            out["steps"] = 0.0
        elif m := DEVCPU.match(line):
            out["dev_record"] = float(m["u"]) + float(m["r"]) + float(m["s"])
    if "span" in out:
        out["busy"] = out["span"] - out.get("between", 0.0)
        out["cpu"] = out.get("steps", 0.0) + out.get("compose", 0.0)
    return out


def window(path, skip=8.0):
    rows = list(csv.DictReader(path.open(encoding="utf-8", errors="replace")))
    rows = [r for r in rows if float(r["seconds"] or 0) >= skip]
    timed = [r for r in rows if r.get("gpu_busy_ms")]
    f = lambda rs, k: [float(r[k]) for r in rs if r.get(k) not in (None, "")]
    out = {"kind": "window", "frames": len(rows)}
    if not rows:
        return out
    iv = f(rows, "interval_ms")
    out["interval_med"] = st.median(iv)
    out["interval_p95"] = sorted(iv)[int(0.95 * (len(iv) - 1))]
    out["fps"] = 1000.0 / st.mean(iv)
    out["cpu"] = st.median(f(rows, "compose_ms"))
    out["work"] = st.median([float(r["compose_ms"]) - float(r["acquire_ms"] or 0) for r in rows])
    out["present"] = st.median(f(rows, "present_ms"))
    out["acquire"] = st.median(f(rows, "acquire_ms"))
    out["steps"] = st.median(f(rows, "steps_ms"))
    out["draw"] = st.median(f(rows, "draw_ms"))
    if timed:
        out["busy"] = st.mean(f(timed, "gpu_busy_ms"))
        out["busy_p95"] = sorted(f(timed, "gpu_busy_ms"))[int(0.95 * (len(timed) - 1))]
        out["span"] = st.mean(f(timed, "gpu_span_ms"))
        for col, name in COLS.items():
            v = f(timed, col)
            if v:
                out[name] = st.mean(v)
    return out


def run(folder):
    frames = folder / "frames.csv"
    if frames.exists():
        return window(frames)
    log = folder / "stdout.log"
    return selftest(log) if log.exists() else {}


SPLIT = re.compile(r"^lit split: (?P<frames>\d+) frames, a frame's mean: (?P<rest>.*)$")
PART = re.compile(r"(?P<name>[^,]+?) (?P<mean>[\d.]+) \(worst (?P<worst>[\d.]+)\)(?:, |$)")
GROUPS = ("step", "net", "predraw", "gather", "props", "props casting", "casters", "cockpit", "hud", "sprites", "device", "sound", "shadow", "rec")


def split(folder):
    """Each part's mean a frame over the run's split lines (the first left
    out where there are more), counts (`n: `) apart."""
    log = folder / "stdout.log"
    if not log.exists():
        return {}, 0
    lines = [SPLIT.match(l) for l in log.read_text(encoding="utf-8", errors="replace").splitlines()]
    lines = [m for m in lines if m]
    if len(lines) > 1:
        lines = lines[1:]
    sums = defaultdict(float)
    for m in lines:
        for p in PART.finditer(m["rest"]):
            sums[p["name"].strip()] += float(p["mean"])
    return {k: v / len(lines) for k, v in sums.items()}, len(lines)


def show_split(folders):
    for top in folders:
        for d in sorted(Path(top).iterdir()):
            if not d.is_dir():
                continue
            parts, n = split(d)
            if not parts:
                continue
            times = {k: v for k, v in parts.items() if not k.startswith("n: ")}
            groups = defaultdict(float)
            for k, v in times.items():
                head = k.split(":", 1)[0] if ":" in k else ""
                groups[head if head in GROUPS else "lit"] += v
            print(f"{d.name}: {n} split lines, parts sum {sum(times.values()):.2f} ms a frame")
            print("  " + ", ".join(f"{g or 'lit'} {v:.2f}" for g, v in sorted(groups.items(), key=lambda kv: -kv[1])))
            top_parts = sorted(times.items(), key=lambda kv: -kv[1])[:24]
            print("  " + ", ".join(f"{k} {v:.3f}" for k, v in top_parts))
            counts = {k: v for k, v in parts.items() if k.startswith("n: props")}
            if counts:
                print("  " + ", ".join(f"{k} {v:.2f}" for k, v in counts.items()))


SHOW = ["busy", "cpu", "work", "interval_med", "interval_p95", "fps", "whole_med", "ground", "props", "fans",
        "cockpit", "glass", "shadows", "plumes", "sky", "dash", "hud", "mechs", "between", "steps", "compose",
        "device_wait", "present", "acquire"]


def main(folders):
    groups = defaultdict(list)
    for top in folders:
        for d in sorted(Path(top).iterdir()):
            if not d.is_dir():
                continue
            m = re.match(r"\d+-(?P<case>.+)-(?P<var>[^-]+)-r(?P<rep>\d+)$", d.name)
            if not m:
                continue
            r = run(d)
            if not r:
                print(f"{d.name}: nothing")
                continue
            groups[(m["case"], m["var"])].append(r)
            print(f"{d.name}: " + ", ".join(f"{k} {r[k]:.2f}" for k in SHOW if k in r))
    print()
    print("mean of repeats (spread of busy):")
    for (case, var), rs in groups.items():
        keys = [k for k in SHOW if all(k in r for r in rs)]
        busy = [r["busy"] for r in rs if "busy" in r]
        spread = f" busy {min(busy):.2f}-{max(busy):.2f}" if len(busy) > 1 else ""
        print(f"{case} [{var}] x{len(rs)}{spread}: " + ", ".join(f"{k} {st.mean(r[k] for r in rs):.2f}" for k in keys))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--split"]:
        show_split(sys.argv[2:])
    else:
        main(sys.argv[1:])
