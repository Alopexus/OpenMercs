"""Contact sheets of `world_ground_review.py`'s clay renders (L8).

    python tools/remake/world_ground_review_sheet.py <review folder>

Writes `<review folder>/<poly>-sheet.png` per sheet (rows the six views,
the whole sheet from three sides then the close view from the same three;
columns the original and the remake) and `contact.png`, every sheet's
remade views from three sides in one image, and `checks.json`: the anchor
(the original's first view rendered twice) must match to the pixel in RGB,
and every remade view must differ from its original (the control).
"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

VIEWS = ["whole-030", "whole-150", "whole-270", "close-030", "close-150", "close-270"]


def differing(a, b):
    diff = ImageChops.difference(a.convert("RGB"), b.convert("RGB")).convert("L")
    return sum(diff.point(lambda v: 255 if v else 0).histogram()[255:])


def main():
    root = Path(sys.argv[1])
    checks = {}
    sheets = []
    for folder in sorted(p for p in root.iterdir() if p.is_dir()):
        poly = folder.name.upper()
        first = Image.open(folder / "original-whole-030.png")
        w, h = first.size
        anchor = differing(first, Image.open(folder / "anchor.png"))
        changed = {v: differing(Image.open(folder / f"original-{v}.png"), Image.open(folder / f"remade-{v}.png"))
                   for v in VIEWS}
        checks[poly] = {"anchor_differing_pixels": anchor, "remade_differing_pixels": changed,
                        "pixels": w * h}
        sheet = Image.new("RGB", (2 * w, len(VIEWS) * h + 40), (255, 255, 255))
        draw = ImageDraw.Draw(sheet)
        draw.text((10, 12), f"{poly}: original (left) and remade (right), clay, raking sun", fill=(0, 0, 0))
        for row, view in enumerate(VIEWS):
            for col, which in enumerate(("original", "remade")):
                sheet.paste(Image.open(folder / f"{which}-{view}.png").convert("RGB"), (col * w, 40 + row * h))
            draw.text((10, 40 + row * h + 8), view, fill=(255, 255, 0))
        sheet.save(root / f"{folder.name}-sheet.png")
        sheets.append((poly, folder))
    # Every remade block from three sides.
    w, h = 640, 360
    contact = Image.new("RGB", (3 * w, len(sheets) * (h + 30)), (255, 255, 255))
    draw = ImageDraw.Draw(contact)
    for row, (poly, folder) in enumerate(sheets):
        draw.text((10, row * (h + 30) + 8), f"{poly} remade, from 30, 150 and 270 degrees", fill=(0, 0, 0))
        for col, view in enumerate(VIEWS[:3]):
            im = Image.open(folder / f"remade-{view}.png").convert("RGB").resize((w, h), Image.LANCZOS)
            contact.paste(im, (col * w, row * (h + 30) + 30))
    contact.save(root / "contact.png")
    ok = all(c["anchor_differing_pixels"] == 0 and all(v > 0 for v in c["remade_differing_pixels"].values())
             for c in checks.values())
    checks["ok"] = ok
    (root / "checks.json").write_text(json.dumps(checks, indent=2), encoding="utf-8")
    print(f"world_ground_review_sheet: {len(sheets)} sheets, checks {'pass' if ok else 'FAIL'}")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
