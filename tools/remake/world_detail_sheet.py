"""Lay out the detail pass's review renders and check them (stream W, W3).

    python tools/remake/world_detail_sheet.py <detail output folder>

`world_structure_detail.py` renders, per structure, the original and the
remake, intact and destroyed, from the same cameras, into
`renders/<structure>/<state>-<hand>-<view>.png`, and renders the original
intact a second time as `anchor-intact-original-<view>.png`. This writes
`sheets/<structure>.png`: one row per view, the columns original intact,
remade intact, original destroyed, remade destroyed, at full size. And
`sheets/checks.json`, comparing in RGB (never RGBA, whose difference box sees
only alpha):

- the anchor must equal the first render of the same view to the pixel (the
  renderer is deterministic, so a difference means the comparison is wrong);
- each remade panel must differ from the original's (a control: a pass that
  changed nothing would show up here).

Exits 1 when either check fails. Needs Pillow and NumPy.
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

COLUMNS = ["intact-original", "intact-remade", "destroyed-original", "destroyed-remade"]
LABEL = 36


def rgb(path):
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.int16)


def differing(a, b):
    return int(np.count_nonzero(np.any(a != b, axis=-1)))


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        sys.exit(2)
    root = Path(sys.argv[1])
    summary = json.loads((root / "summary.json").read_text(encoding="utf-8"))
    out = root / "sheets"
    out.mkdir(exist_ok=False)
    checks = {}
    failed = 0
    for s in summary["structures"]:
        name = s["structure"].lower()
        folder = root / "renders" / name
        views = s["views"]
        columns = [c for c in COLUMNS if (folder / f"{c}-{views[0]}.png").exists()]
        w, h = Image.open(folder / f"{columns[0]}-{views[0]}.png").size
        sheet = Image.new("RGB", (w * len(columns), LABEL + h * len(views)), (250, 250, 250))
        draw = ImageDraw.Draw(sheet)
        assets = {a["poly"]: a for a in s["assets"]}
        title = (f"{s['structure']} / {s.get('destroyed') or '-'}   columns: "
                 + "  |  ".join(columns) + f"   rows: {', '.join(views)}   triangles: "
                 + ", ".join(f"{p} {a['archive_triangles']} -> {a['triangles']}" for p, a in assets.items()))
        draw.text((8, 10), title, fill=(0, 0, 0))
        result = {"anchor": {}, "remade_differs": {}}
        for r, view in enumerate(views):
            for c, col in enumerate(columns):
                sheet.paste(Image.open(folder / f"{col}-{view}.png").convert("RGB"), (c * w, LABEL + r * h))
            anchor = folder / f"anchor-intact-original-{view}.png"
            if anchor.exists():
                n = differing(rgb(anchor), rgb(folder / f"intact-original-{view}.png"))
                result["anchor"][view] = n
                if n != 0:
                    failed += 1
            for state in ("intact", "destroyed"):
                a, b = folder / f"{state}-original-{view}.png", folder / f"{state}-remade-{view}.png"
                if a.exists() and b.exists():
                    n = differing(rgb(a), rgb(b))
                    result["remade_differs"][f"{state}-{view}"] = n
                    if n == 0:
                        failed += 1
        sheet.save(out / f"{name}.png")
        checks[name] = result
        print(name, json.dumps(result))
    (out / "checks.json").write_text(json.dumps(checks, indent=2), encoding="utf-8")
    if failed:
        print(f"world_detail_sheet: {failed} checks FAILED")
        sys.exit(1)
    print(f"world_detail_sheet: {len(checks)} sheets; every anchor matches and every remake differs")


main()
