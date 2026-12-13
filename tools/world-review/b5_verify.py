"""B5 evidence runner: the pilot's VR layout, the dash glance per cockpit
package and the satellite map on the centre display, on the stand-in.

Usage:
  python b5_verify.py standin --client <exe> --archive <MW2.PRJ> --mech-root <dir> --out <new dir>
      [--layouts pilot helmet horizon cockpit single] [--heads still pose:0,0,20 pose:0,-30,0 glance:0 glance:30 glance:60]
      [--dash hide|keep] [--lean on|off] [--radar 1|4] [--relief off|1] [--renderer gpu|cpu]
      [--shot 630 | <first>,<count>,<every>] [--seconds 9] [--eye 2364x2364] [--distance 10] [--size 55]
  python b5_verify.py glance --trace <vr-trace.csv> [--out <json>]
  python b5_verify.py sheet|gif ...   (as n20_verify.py's)

`standin` is n20_verify.py's runner with B5's levers pinned as asked
(`MERCS_VR_HUD_DASH`, `MERCS_VR_HUD_LEAN`, `MERCS_RADAR_MODE`), and B5's
log lines and trace columns read beside N20's: the gaze's yaw and depth
below level, the dash's edge where it looks and the thresholds there, what
the hide fades, each placed element's lean, and the map on the centre
display. `glance` reads one trace: every frame's gaze against its
thresholds, the frames where the fade began out and in, and the largest
step the hide took in a frame. Nothing here takes a timing.
"""

import argparse
import csv
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import n20_verify  # noqa: E402  (no side effects at import)

B5_COLUMNS = [
    "hud_layout",
    "hud_dash_hide",
    "hud_pitch_down_deg",
    "hud_hide",
    "hud_gaze_yaw_deg",
    "hud_gaze_below_deg",
    "hud_dash_edge_deg",
    "hud_hide_below_deg",
    "hud_show_above_deg",
    "hud_hide_scope",
    "compass_lean_deg",
    "weapons_lean_deg",
    "lance_lean_deg",
    "map_on_display",
]


def trace_rows(path, frames):
    if not path.exists():
        return {}
    wanted = {str(f) for f in frames}
    out = {}
    with path.open(newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle):
            if row.get("frame") in wanted:
                out[row["frame"]] = {c: row.get(c, "") for c in n20_verify.COLUMNS + B5_COLUMNS}
    return out


def standin(args):
    pinned = n20_verify.pinned

    def b5_pinned(a, folder, layout, head):
        env = pinned(a, folder, layout, head)
        env["MERCS_VR_HUD_DASH"] = a.dash
        env["MERCS_VR_HUD_LEAN"] = a.lean
        env["MERCS_RADAR_MODE"] = a.radar
        return env

    n20_verify.pinned = b5_pinned
    n20_verify.trace_rows = trace_rows
    try:
        code = n20_verify.standin(args)
    finally:
        n20_verify.pinned = pinned
    summary = json.loads((args.out / "summary.json").read_text(encoding="utf-8"))
    for record in summary:
        name = f"{record['layout']}-" + record["head"].replace(":", "-").replace(",", "_")
        folder = args.out / name
        text = (folder / "process.log").read_text(encoding="utf-8", errors="replace")
        if (folder / "client.log").exists():
            text += (folder / "client.log").read_text(encoding="utf-8", errors="replace")
        b5 = {}
        if not args.base:
            b5["dash glance line"] = "the status HUD's dash glance" in text
            b5["lean line"] = "MERCS_VR_HUD_LEAN" in text or record["layout"] == "single"
            if args.radar == "4":
                b5["map line"] = "the satellite map is drawn on the centre display" in text
        record["checks"].update(b5)
        record["ok"] = record["ok"] and all(b5.values())
        record["b5_lines"] = [
            line
            for line in text.splitlines()
            if "dash glance" in line or "side panels" in line or "satellite map" in line
        ]
        if (folder / "vr-trace.csv").exists():
            record["glance"] = glance_of(folder / "vr-trace.csv")
    (args.out / "summary.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
    bad = [r for r in summary if not r["ok"]]
    for r in bad:
        print("FAILED", r["layout"], r["head"], [k for k, v in r["checks"].items() if not v])
    return 1 if bad or code else 0


def number(value):
    try:
        return float(value)
    except (TypeError, ValueError):
        return None


def glance_of(path):
    """Every traced frame's gaze against its thresholds, the fade's starts."""
    rows = []
    with Path(path).open(newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle):
            hide = number(row.get("hud_hide"))
            if hide is None:
                continue
            rows.append(
                {
                    "frame": int(row["frame"]),
                    "hide": hide,
                    "yaw": number(row.get("hud_gaze_yaw_deg")),
                    "below": number(row.get("hud_gaze_below_deg")),
                    "edge": number(row.get("hud_dash_edge_deg")),
                    "hide_below": number(row.get("hud_hide_below_deg")),
                    "show_above": number(row.get("hud_show_above_deg")),
                    "scope": row.get("hud_hide_scope", ""),
                    "map": row.get("map_on_display", ""),
                }
            )
    out = {"frames": len(rows), "hidden": sum(1 for r in rows if r["hide"] >= 1.0)}
    out["fading"] = sum(1 for r in rows if 0.0 < r["hide"] < 1.0)
    began_out, began_in = [], []
    largest = 0.0
    for a, b in zip(rows, rows[1:]):
        largest = max(largest, abs(b["hide"] - a["hide"]))
        if a["hide"] == 0.0 and b["hide"] > 0.0:
            began_out.append({k: b[k] for k in ("frame", "yaw", "below", "edge", "hide_below", "show_above")})
        if a["hide"] == 1.0 and b["hide"] < 1.0:
            began_in.append({k: b[k] for k in ("frame", "yaw", "below", "edge", "hide_below", "show_above")})
    out["began_out"] = began_out
    out["began_in"] = began_in
    out["largest_step"] = largest
    out["scopes"] = sorted({r["scope"] for r in rows})
    out["map_on_display_frames"] = sum(1 for r in rows if r["map"] == "1")
    yaws = [r["yaw"] for r in rows if r["yaw"] is not None]
    belows = [r["below"] for r in rows if r["below"] is not None]
    if yaws:
        out["yaw_range"] = [min(yaws), max(yaws)]
        out["below_range"] = [min(belows), max(belows)]
    return out


def glance(args):
    result = glance_of(args.trace)
    text = json.dumps(result, indent=2)
    if args.out:
        Path(args.out).write_text(text, encoding="utf-8")
    print(text)
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="mode", required=True)
    s = sub.add_parser("standin")
    s.add_argument("--client", type=Path, required=True)
    s.add_argument("--archive", type=Path, required=True)
    s.add_argument("--mech-root", type=Path, required=True)
    s.add_argument("--out", type=Path, required=True)
    s.add_argument("--layouts", nargs="+", default=["pilot"])
    s.add_argument("--heads", nargs="+", default=["still", "pose:0,0,20", "pose:0,-30,0"])
    s.add_argument("--relief", choices=["off", "1"], default="off")
    s.add_argument("--renderer", choices=["gpu", "cpu"], default="gpu")
    s.add_argument("--distance", default="10")
    s.add_argument("--size", default="55")
    s.add_argument("--dash", choices=["hide", "keep"], default="hide")
    s.add_argument("--lean", choices=["on", "off"], default="on")
    s.add_argument("--radar", choices=["1", "4"], default="1")
    s.add_argument("--shot", default="630")
    s.add_argument("--seconds", type=int, default=9)
    s.add_argument("--eye", default="2364x2364")
    s.add_argument("--timeout", type=int, default=600)
    s.add_argument("--frozen", action="store_true", help="a build from before N20: no layout lever or columns")
    s.add_argument("--base", action="store_true", help="a build from before B5: no B5 log lines to require")
    g = sub.add_parser("glance")
    g.add_argument("--trace", type=Path, required=True)
    g.add_argument("--out", type=Path)
    h = sub.add_parser("sheet")
    h.add_argument("--runs", type=Path, required=True)
    h.add_argument("--out", type=Path, required=True)
    h.add_argument("--scale", type=float, default=0.25)
    f = sub.add_parser("gif")
    f.add_argument("--frames", required=True)
    f.add_argument("--pattern", required=True)
    f.add_argument("--out", required=True)
    f.add_argument("--scale", type=float, default=0.25)
    f.add_argument("--ms", type=int, default=120)
    args = parser.parse_args()
    if args.mode == "standin":
        for name in ("client", "archive", "mech_root"):
            setattr(args, name, getattr(args, name).resolve())
        return standin(args)
    if args.mode == "glance":
        return glance(args)
    if args.mode == "sheet":
        return n20_verify.sheet(args)
    return n20_verify.gif(args)


if __name__ == "__main__":
    sys.exit(main())
