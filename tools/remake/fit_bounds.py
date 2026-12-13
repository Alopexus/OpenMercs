"""Give parts.json the archive box a generated model is aligned on, with a thin form the remake replaces left out.

    python tools/remake/fit_bounds.py <parts.json> <original.obj> --leave-out-at <x,y,z> [--leave-out-at ..] --why "<text>"

The fit (`fit_parts.py`, step 1), the gates that place Meshy's pieces (`gates.py`'s
`boxes` and `surface`) and the regroup's glass scale a generated model to the
archive's height and centre it on the archive's box. A thin form at the box's edge
that the concept replaced sets that box alone: the Centurion's whip antenna, three
triangles whose tip (1, 1152, -339) is the archive's highest and rearmost point,
where its concept draws a short mast. Aligned on the whole box, every Meshy piece
stood about 85 units too far back and the scale was 1.5% large; the `boxes` gate
failed both upper legs (113 and 114 behind). Without the whip the gates passed, and
`compare_models.py`'s least-squares refit against the archive had asked for the
same scale (0.986 against the 0.985 the box gives).

Each `--leave-out-at` names a vertex of the archive model (`original.obj`, archive
units and axes); every face that uses a vertex at that point is left out of the box.
The script writes `fit_bounds` (`min`, `max`, `left_out`: the points, the faces
left out, the why) into parts.json beside `bounds`, which stays as the turnaround
wrote it: the sheet's own camera (the pivot overlay, the visor mask, the zones, the
fit's glass pane) is centred on `bounds` and must keep it. With no `fit_bounds`
every tool aligns on `bounds`, as before.

Refuses a point no vertex sits at, a parts.json that already has `fit_bounds`
(take it out by hand to redo it), and a box that comes out the same as `bounds`.
"""
import json
import sys
from pathlib import Path


def main():
    args = sys.argv[1:]
    points, why, rest = [], None, []
    while args:
        a = args.pop(0)
        if a == "--leave-out-at":
            points.append(tuple(float(v) for v in args.pop(0).split(",")))
        elif a == "--why":
            why = args.pop(0)
        else:
            rest.append(a)
    if len(rest) != 2 or not points or not why:
        raise SystemExit(__doc__)
    parts_path, obj_path = Path(rest[0]), Path(rest[1])
    report = json.loads(parts_path.read_text())
    if "fit_bounds" in report:
        raise SystemExit(f"{parts_path} already has fit_bounds: {report['fit_bounds']}")

    vertices, faces = [], []
    for line in obj_path.read_text().splitlines():
        t = line.split()
        if not t:
            continue
        if t[0] == "v":
            vertices.append(tuple(float(v) for v in t[1:4]))
        elif t[0] == "f":
            faces.append([int(a.split("/")[0]) - 1 for a in t[1:]])

    def near(v, p):
        return max(abs(a - b) for a, b in zip(v, p)) < 0.5

    tips = set()
    for p in points:
        hits = {i for i, v in enumerate(vertices) if near(v, p)}
        if not hits:
            raise SystemExit(f"no vertex of {obj_path} at {p}")
        tips |= hits
    dropped = [f for f in faces if any(i in tips for i in f)]
    kept = [vertices[i] for f in faces if not any(i in tips for i in f) for i in f]
    lo = [min(v[k] for v in kept) for k in range(3)]
    hi = [max(v[k] for v in kept) for k in range(3)]
    if lo == list(report["bounds"]["min"]) and hi == list(report["bounds"]["max"]):
        raise SystemExit("the box without those faces is the whole box: nothing to leave out")

    report["fit_bounds"] = {
        "min": lo,
        "max": hi,
        "left_out": {"at": [list(p) for p in points], "faces": len(dropped), "why": why},
    }
    parts_path.write_text(json.dumps(report, indent=2) + "\n")
    print(f"bounds     {report['bounds']['min']} .. {report['bounds']['max']}")
    print(f"fit_bounds {lo} .. {hi}  ({len(dropped)} faces left out)")
    print(f"height {report['bounds']['max'][1] - report['bounds']['min'][1]:.1f} -> {hi[1] - lo[1]:.1f}; "
          f"centre z {(report['bounds']['min'][2] + report['bounds']['max'][2]) / 2:.1f} -> {(lo[2] + hi[2]) / 2:.1f}")


if __name__ == "__main__":
    main()
