"""Compare the pinned G4b render pairs in RGB (never alpha-only).

Usage: python compare_slope_review.py DIRECTORY controls --exact
       python compare_slope_review.py DIRECTORY looks --must-differ
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image


def compare(left, right):
    a = {p.relative_to(left): p for p in left.rglob("*.png")}
    b = {p.relative_to(right): p for p in right.rglob("*.png")}
    if not a or a.keys() != b.keys():
        raise ValueError(f"PNG sets differ or empty: {left} / {right}")
    frames = []
    for name in sorted(a):
        x = np.asarray(Image.open(a[name]).convert("RGB"), dtype=np.int16)
        y = np.asarray(Image.open(b[name]).convert("RGB"), dtype=np.int16)
        if x.shape != y.shape:
            raise ValueError(f"Frame dimensions differ: {name}")
        delta = np.abs(x - y)
        frames.append({"frame": str(name), "pixels": int(x.shape[0] * x.shape[1]),
                       "changed": int(np.count_nonzero(np.any(delta != 0, axis=2))),
                       "over_8": int(np.count_nonzero(np.any(delta > 8, axis=2))),
                       "maximum": int(delta.max())})
    return {"left": str(left), "right": str(right), "frames": frames,
            "changed": sum(f["changed"] for f in frames)}


def pairs(root, phase):
    if phase in ("controls", "lod-control"):
        for base in sorted(root.glob("*-base")):
            yield base.name[:-5], base, root / (base.name[:-5] + "-head")
    elif phase == "looks":
        for scene in ("sig2scn1", "lut4scn1", "bet1scn1"):
            for relief in ("off", "1"):
                stem = f"{scene}-{relief}"
                yield stem, root / (stem + "-off"), root / (stem + "-on")
    elif phase == "ground":
        for scene in ("sig2scn1", "lut4scn1", "bet1scn1"):
            yield scene, root / (scene + "-off"), root / (scene + "-on")
    elif phase == "normals":
        for package in ("uv", "lod", "no-mips"):
            yield package, root / (package + "-flat"), root / (package + "-smooth")
        yield "nearest", root / "lod-smooth", root / "nearest"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("phase", choices=("controls", "lod-control", "looks", "ground", "normals"))
    parser.add_argument("--exact", action="store_true")
    parser.add_argument("--must-differ", action="store_true")
    args = parser.parse_args()
    result = {name: compare(a, b) for name, a, b in pairs(args.root, args.phase)}
    if not result:
        raise ValueError("No comparison pairs found")
    (args.root / "rgb-comparison.json").write_text(json.dumps(result, indent=2), encoding="utf-8")
    for name, record in result.items():
        print(f"{name}: {len(record['frames'])} frames, {record['changed']} changed RGB pixels")
    if args.exact and any(r["changed"] for r in result.values()):
        raise SystemExit("Exact control differs; inspect rgb-comparison.json")
    if args.must_differ and any(not r["changed"] for r in result.values()):
        raise SystemExit("A positive control is vacuous; inspect rgb-comparison.json")


if __name__ == "__main__":
    main()