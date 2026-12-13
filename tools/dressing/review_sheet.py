"""Compose one biome's review sheet from review_render.py's tiles.

    python tools/dressing/review_sheet.py <package folder> <tiles folder> <out.png> \
        <screenshot> [<screenshot> ...]

The sheet, top to bottom: the game's own world as it draws it (the
screenshots, `--selftest` chase frames of the biome's maps, each labelled
with its folder name), the lineup beside the 11 m pole, then a row per recipe:
variant 0 from three sides, variants 1 and 2, and variant 0 at levels 1 and 2,
each labelled with its triangles and height. Needs Pillow.
"""

import json
import os
import sys

from PIL import Image, ImageDraw

package, tiles, out, shots = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
manifest = json.load(open(os.path.join(package, "dressing.json"), encoding="utf-8"))
by_name = {p["name"]: p for p in manifest["props"]}
recipes = []
for p in manifest["props"]:
    if p["recipe"] not in recipes:
        recipes.append(p["recipe"])

TILE = 320
COLUMNS = [("_0", 0, "front"), ("_0", 0, "back"), ("_0", 0, "above"),
           ("_1", 0, "front"), ("_2", 0, "front"), ("_0", 1, "front"), ("_0", 2, "front")]
LABEL = 18
width = TILE * len(COLUMNS)
shot_w = width // max(len(shots), 1)
shot_h = shot_w * 9 // 16
lineup = Image.open(os.path.join(tiles, "lineup.png")).convert("RGB")
lineup = lineup.resize((width, width * lineup.height // lineup.width), Image.LANCZOS)
height = LABEL + shot_h + LABEL + lineup.height + len(recipes) * (TILE + LABEL)
sheet = Image.new("RGB", (width, height), (22, 22, 26))
d = ImageDraw.Draw(sheet)
d.text((6, 3), f"{manifest['biome']}: the game's world (left to right: "
       + ", ".join(os.path.basename(os.path.dirname(s)) for s in shots)
       + f"), then the generated props; generator {manifest['generator_version']}, "
       f"fingerprint {manifest['fingerprint']}", fill=(255, 255, 255))
y = LABEL
for k, s in enumerate(shots):
    im = Image.open(s).convert("RGB").resize((shot_w, shot_h), Image.LANCZOS)
    sheet.paste(im, (k * shot_w, y))
y += shot_h
d.text((6, y + 3), "variant 0 of each recipe at level 0, beside an 11 m pole (the Catapult's height)", fill=(255, 255, 255))
y += LABEL
sheet.paste(lineup, (0, y))
y += lineup.height
for recipe in recipes:
    for c, (suffix, level, view) in enumerate(COLUMNS):
        name = recipe + suffix
        prop = by_name.get(name)
        x = c * TILE
        if prop is None:
            continue
        path = os.path.join(tiles, f"{name}.lod{level}.{view}.png")
        if os.path.exists(path):
            sheet.paste(Image.open(path).convert("RGB"), (x, y + LABEL))
        tris = prop["levels"][level]["triangles"]
        d.text((x + 4, y + 3), f"{name} lod{level} {view}: {tris} tris, {prop['height_m']:.1f} m",
               fill=(230, 230, 230))
    y += TILE + LABEL
sheet.save(out)
print("wrote", out)
