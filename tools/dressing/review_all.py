"""Render and compose every biome's review sheet.

    python tools/dressing/review_all.py <library folder> <out folder> <worlds folder> [<biome> ...]

<library folder> is what `mercs-dressing build --out` wrote; <out folder>
must be new (a file open in a viewer will not be overwritten, so a re-run
goes to a fresh folder); <worlds folder> holds `--selftest` captures as
`<scene>/client-Chase-hardware.png`. Blender runs headless, one process per
biome, as `review_render.py` describes; its log is kept beside the tiles
and checked for a traceback, since Blender exits 0 when a script raises.

Each biome's floor colour (the plane the props stand on) is the mean colour
of its maps' floor image, as `tests/biome_census.rs` prints it, and the two
screenshots are maps of that biome (`crates/mercs-dressing/src/biome.rs`).
"""

import os
import subprocess
import sys

BLENDER = os.environ.get("BLENDER", r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe")
HERE = os.path.dirname(os.path.abspath(__file__))

BIOMES = {
    "desert": ("159,128,80", ["mcc1scn1", "sig2scn1", "gra1scn1"]),
    "ice": ("233,243,255", ["iva1scn1", "spa1scn1"]),
    "grassland": ("87,106,63", ["out1scn1", "bet1scn1"]),
    "rock": ("106,97,83", ["lut1scn1", "mou1scn1"]),
    "burnt_forest": ("88,64,48", ["lut3scn1", "lut4scn1"]),
}

library, out, worlds = sys.argv[1], sys.argv[2], sys.argv[3]
chosen = sys.argv[4:] or list(BIOMES)
if os.path.exists(out):
    sys.exit(f"{out} exists; render into a new folder")
os.makedirs(out)
for biome in chosen:
    ground, scenes = BIOMES[biome]
    package = os.path.join(library, biome)
    tiles = os.path.join(out, "tiles", biome)
    os.makedirs(tiles)
    log = os.path.join(tiles, "blender.log")
    with open(log, "w", encoding="utf-8") as f:
        subprocess.run([BLENDER, "-b", "--factory-startup", "--python",
                        os.path.join(HERE, "review_render.py"), "--", package, tiles, ground],
                       stdout=f, stderr=subprocess.STDOUT, check=True)
    text = open(log, encoding="utf-8", errors="replace").read()
    if "Traceback" in text or "rendered" not in text:
        sys.exit(f"{biome}: Blender failed, see {log}")
    shots = [os.path.join(worlds, s, "client-Chase-hardware.png") for s in scenes]
    subprocess.run([sys.executable, os.path.join(HERE, "review_sheet.py"), package, tiles,
                    os.path.join(out, f"{biome}.png"), *shots], check=True)
print("done:", out)
