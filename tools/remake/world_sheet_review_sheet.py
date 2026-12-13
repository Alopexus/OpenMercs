"""Lay out the terrain sheets' review renders and check them (stream W, W3s).

    python tools/remake/world_sheet_review_sheet.py <review output folder>

`world_sheet_review.py` renders, per sheet, the original and the remake from
the same two cameras over the floor, flat and with the relief, into
`renders/<poly>/<column>-<view>.png` (and in clay, `<column>-clay-<view>`),
and the original over the flat floor a
second time as `anchor-original-flat-close.png`. This writes
`sheets/<poly>.png`, one row per view and one column per render, and
`sheets/checks.json`, comparing in RGB (never RGBA, whose difference box
sees only alpha):

- the anchor must equal the first render of the same view to the pixel;
- the remake must differ from the original over the same floor
  (`remade-cap` against `original-cap`): a pass that changed nothing would
  show up here;
- the relief must show: `original-cap` against `original-flat`.

Exits 1 when any check fails. Needs Pillow and NumPy.
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

COLUMNS = ["original-flat", "original-cap", "remade-cap", "remade-1"]
TITLES = {
    "original-flat": "original, flat floor (the game)",
    "original-cap": "original, relief at the cap",
    "remade-cap": "remade, relief at the cap",
    "remade-1": "remade, relief at strength 1",
}
VIEWS = ["close", "clay-close", "wide", "clay-wide"]
LABEL = 30


def rgb(path):
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.int16)


def differing(a, b):
    return int(np.count_nonzero(np.any(a != b, axis=-1)))


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        sys.exit(2)
    out = Path(sys.argv[1])
    summary = json.loads((out / "summary.json").read_text(encoding="utf-8"))
    sheets = out / "sheets"
    sheets.mkdir(exist_ok=False)
    checks = {"anchor": {}, "remade_differs": {}, "relief_shows": {}}
    failed = []
    for entry in summary["sheets"]:
        poly = entry["poly"]
        folder = out / "renders" / poly.lower()
        first = Image.open(folder / f"{COLUMNS[0]}-{VIEWS[0]}.png")
        w, h = first.size
        sheet = Image.new("RGB", (w * len(COLUMNS), (h + LABEL) * len(VIEWS) + LABEL), "white")
        draw = ImageDraw.Draw(sheet)
        amp = entry.get("relief_amplitude_m") or [0, 0]
        draw.text((8, 8), f"{poly}: the same camera in every column; relief amplitude "
                          f"{amp[0]:.1f} m at strength 1, {amp[1]:.1f} m at the cap", fill="black")
        for r, view in enumerate(VIEWS):
            y = LABEL + r * (h + LABEL)
            for c, column in enumerate(COLUMNS):
                draw.text((c * w + 8, y + 8), f"{view}: {TITLES[column]}", fill="black")
                sheet.paste(Image.open(folder / f"{column}-{view}.png").convert("RGB"),
                            (c * w, y + LABEL))
        sheet.save(sheets / f"{poly.lower()}.png")
        a = differing(rgb(folder / "anchor-original-flat-close.png"),
                      rgb(folder / "original-flat-close.png"))
        checks["anchor"][poly] = a
        if a:
            failed.append(f"{poly}: the anchor differs by {a} pixels")
        for view in ("close", "wide", "clay-close", "clay-wide"):
            d = differing(rgb(folder / f"remade-cap-{view}.png"), rgb(folder / f"original-cap-{view}.png"))
            checks["remade_differs"][f"{poly}-{view}"] = d
            if d == 0:
                failed.append(f"{poly} {view}: the remake draws as the original")
            s = differing(rgb(folder / f"original-cap-{view}.png"), rgb(folder / f"original-flat-{view}.png"))
            checks["relief_shows"][f"{poly}-{view}"] = s
            if s == 0:
                failed.append(f"{poly} {view}: the relief draws as the flat floor")
    checks["failed"] = failed
    (sheets / "checks.json").write_text(json.dumps(checks, indent=2), encoding="utf-8")
    for line in failed:
        print(line)
    print(f"world_sheet_review_sheet: {len(summary['sheets'])} sheets, {len(failed)} failed checks")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
