"""Draw the original's hinges and fire origins onto a concept sheet.

    python tools/remake/pivot_overlay.py <concept.png> <parts.json> <out.png>

A generated Mech is driven by the original's walk data, which turns each part
about the original's hinge. So before a concept goes to Meshy, the question is
whether its joints sit where those hinges are. This marks every animated
node's pivot (red circles) and every fire origin (blue squares) on the
concept's front and left views, and writes those two panels side by side.

On the Commando both concepts had every hinge on a joint and both arm muzzles
inside their weapons; the fire origins that float in front of the arms are
where the original puts them, ahead of the barrel.
"""
import json
import sys

from PIL import Image, ImageDraw


def main():
    concept_path, parts_path, out = sys.argv[1:4]
    report = json.load(open(parts_path))
    image = Image.open(concept_path).convert("RGB")
    size = image.width // 3
    lo, hi = report["bounds"]["min"], report["bounds"]["max"]
    centre = [(a + b) / 2 for a, b in zip(lo, hi)]
    units = report["sheet"]["orthographic_units_per_pixel"] * report["sheet"]["panel_pixels"] / size
    draw = ImageDraw.Draw(image)

    def front(x, y):
        # The front view: the Mech's left (+x) is on the viewer's right.
        return size / 2 + (x - centre[0]) / units, size / 2 - (y - centre[1]) / units

    def left(y, z):
        # The left view, seen from +x: the Mech's front (+z) is on the viewer's left.
        return size + size / 2 - (z - centre[2]) / units, size / 2 - (y - centre[1]) / units

    names = {p["node"]: p["name"] for p in report["parts"] if p["node"] is not None}
    for node in report["nodes"]:
        if not node["animated"] or node["pivot"] is None:
            continue
        x, y, z = node["pivot"]
        label = names.get(node["key"], str(node["authored_key"]))
        for px, py in (front(x, y), left(y, z)):
            draw.ellipse([px - 6, py - 6, px + 6, py + 6], outline=(220, 30, 30), width=3)
            draw.text((px + 8, py - 6), label, fill=(220, 30, 30))
    for location, origin in report["fire_origins"].items():
        x, y, z = origin["position"]
        for px, py in (front(x, y), left(y, z)):
            draw.rectangle([px - 4, py - 4, px + 4, py + 4], outline=(30, 90, 220), width=2)
    image.crop((0, 0, 2 * size, size)).save(out)
    print("wrote", out)


main()
