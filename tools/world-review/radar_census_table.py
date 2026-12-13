"""The dash radar's canvas by layer, per frame, from census files (K8).

Reads the files `MERCS_RADAR_CENSUS=<file>` writes (one JSON line a frame
the dash's centre display draws its radar page: each layer's instances, the
pixels their quads cover, which is what the device shades, and whether the
layer's bytes changed from the frame before; the still ground and whether
the device kept it; how far the player moved, turned and twisted since the
frame before) and prints, per run, a table a layer a row:

  instances   the mean instances a frame
  pixels      the mean pixels its quads cover a frame (the fragments the
              device shades for it)
  changed     the share of frames its bytes changed
  still       the share of the frames the player stood still (no step, no
              turn, no twist, no range change) on which it changed anyway

and the frame's totals: every layer's pixels, the still ground's, and the
pixels the device draws (less the still ground on the frames it was kept).

Only the frames of the running page are counted: a frame the start-up or a
mode switch draws over (instances in no layer: the start-up's scan, the
switch's wipe) is left out unless --all is given; the count left out is
printed.

python -I radar_census_table.py <name>=<census.jsonl> ... [--from-frame N] [--all] [--json out]
"""
import json
import sys


def running(f):
    """Whether every instance of the frame lies in a named layer."""
    shown = f["drawn_px"] + (f["still"]["px"] if f["still"]["kept"] else 0)
    return shown == sum(l["px"] for l in f["layers"])


def load(path, lo, every):
    frames, left = [], 0
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            d = json.loads(line)
            if d.get("frame", 0) < lo:
                continue
            if every or running(d):
                frames.append(d)
            else:
                left += 1
    return frames, left


def standing(f):
    p = f["player"]
    return p["moved"] == 0 and p["turned"] == 0 and p["twisted"] == 0 and not p["ranged"]


def summarise(frames):
    n = len(frames)
    out = {"frames": n}
    if not n:
        return out
    still_frames = [f for f in frames if standing(f)]
    out["player_still_share"] = len(still_frames) / n
    out["pulse_share"] = sum(1 for f in frames if f.get("pulse")) / n
    names = []
    for f in frames:
        for layer in f["layers"]:
            if layer["name"] not in names:
                names.append(layer["name"])
    layers = {}
    for name in names:
        rows = [next((l for l in f["layers"] if l["name"] == name), None) for f in frames]
        held = [r for r in rows if r]
        idle = [next((l for l in f["layers"] if l["name"] == name), None) for f in still_frames]
        idle = [r for r in idle if r]
        layers[name] = {
            "instances": sum(r["n"] for r in held) / n,
            "pixels": sum(r["px"] for r in held) / n,
            "changed": sum(1 for r in held if r["changed"]) / n,
            "still": (sum(1 for r in idle if r["changed"]) / len(idle)) if idle else None,
        }
    out["layers"] = layers
    out["pixels"] = sum(sum(l["px"] for l in f["layers"]) for f in frames) / n
    out["instances"] = sum(sum(l["n"] for l in f["layers"]) for f in frames) / n
    out["still_ground_pixels"] = sum(f["still"]["px"] for f in frames) / n
    out["still_kept_share"] = sum(1 for f in frames if f["still"]["kept"]) / n
    out["drawn_pixels"] = sum(f["drawn_px"] for f in frames) / n
    out["copied_bytes"] = sum(f.get("copied_bytes", 0) for f in frames) / n
    return out


def cell(v, share=False):
    if v is None:
        return ""
    if share:
        return f"{100 * v:.1f}%"
    return f"{v:,.0f}"


def main():
    args = sys.argv[1:]
    lo, out, every = 0, None, False
    runs = []
    i = 0
    while i < len(args):
        if args[i] == "--all":
            every = True
            i += 1
            continue
        if args[i] == "--from-frame":
            lo = int(args[i + 1])
            i += 2
            continue
        if args[i] == "--json":
            out = args[i + 1]
            i += 2
            continue
        name, _, path = args[i].partition("=")
        runs.append((name, path))
        i += 1
    table = {}
    for name, path in runs:
        frames, left = load(path, lo, every)
        table[name] = summarise(frames)
        table[name]["left_out"] = left
    for name, s in table.items():
        print(f"## {name}: {s['frames']} frames ({s['left_out']} under the start-up or a switch left out)")
        if not s["frames"]:
            continue
        print(f"player still {cell(s['player_still_share'], True)} of frames; "
              f"pulse out {cell(s['pulse_share'], True)}")
        print("| layer | instances | pixels | changed | changed, player still |")
        print("|---|---:|---:|---:|---:|")
        for layer, v in s["layers"].items():
            print(f"| {layer} | {v['instances']:,.1f} | {cell(v['pixels'])} | "
                  f"{cell(v['changed'], True)} | {cell(v['still'], True)} |")
        print(f"| all layers | {s['instances']:,.1f} | {cell(s['pixels'])} | | |")
        print(f"still ground {cell(s['still_ground_pixels'])} px, kept on "
              f"{cell(s['still_kept_share'], True)} of frames; drawn {cell(s['drawn_pixels'])} px "
              f"a frame; copied {cell(s['copied_bytes'])} bytes a frame")
        print()
    if out:
        with open(out, "w", encoding="utf-8") as f:
            json.dump(table, f, indent=1)


if __name__ == "__main__":
    main()
