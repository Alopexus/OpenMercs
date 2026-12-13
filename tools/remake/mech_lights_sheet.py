"""The lights on the remade Mechs: the sheets he picks from (ADR 0261).

Three commands, each over the frames the client's shading review writes
(`--probe shading-review` with `MERCS_REVIEW_TURNAROUND` and
`MERCS_REVIEW_LIGHT_PASSES`, `MERCS_MECH_LIGHTS=candidates` or a pick file):

  candidates <out.png> <title> <stdout.log> <frames dir>[=<label>] ...
      The candidates' sheet: each frames folder a row (day, dusk), each
      view a tile, each candidate spot a numbered marker where the client
      drew it. A spot's number is read from the frames themselves: the
      `all` frame against `none` finds the spots seen, and the five `bit<k>`
      frames say which bits of its number each spot carries, so a spot
      hidden behind the Mech is never numbered and no camera is re-derived.
      The legend lists each number's part and the rule's words.

  pick <stdout.log> <chassis> <numbers> <r,g,b> <state> <out.json>
      A pick file for `MERCS_MECH_LIGHTS`: the chassis's candidates (the
      client's `mech lights: candidates json` line) whose numbers are
      given (`3,4,9`), in that colour, `always` or `reactor`.

  look <out.png> <title> <frames dir>=<label> ...
      The picked look's sheet: each folder a row (day, dusk, night, far,
      seat), its `flown` frames as tiles.
"""

import json
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

# The views in the order a row shows them.
VIEWS = ["front", "quarter-a", "quarter-b", "side", "back", "far150", "far600", "seat"]
# A pixel differs where a channel moves by more than this (of 255).
THRESHOLD = 40
# A spot smaller than this many pixels is not marked.
LEAST_PIXELS = 10
# The tile: the frame's middle cropped, then scaled; a far view's middle at
# one to one, the seat's frame whole but its edges.
CROP = (360, 30, 1560, 1050)
CROPS = {"far150": (660, 285, 1260, 795), "far600": (660, 285, 1260, 795), "seat": (330, 0, 1590, 1080)}
TILE = (600, 510)


def font(size):
    for name in ("arialbd.ttf", "consolab.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue
    return ImageFont.load_default()


def frames_of(folder):
    """Each view's frames, by pass: {view: {pass: path}}."""
    out = {}
    for path in Path(folder).glob("shading-*.png"):
        stem = path.stem[len("shading-"):]
        for view in VIEWS:
            if stem.startswith(view + "-"):
                out.setdefault(view, {})[stem[len(view) + 1:]] = path
    return out


def load(path):
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.int16)


def differs(a, b):
    return np.abs(a - b).max(axis=2) > THRESHOLD


def components(mask):
    from scipy import ndimage

    labels, count = ndimage.label(mask, structure=np.ones((3, 3)))
    return labels, count


def numbered_spots(passes):
    """Each spot seen in a view: (x, y, number, pixels), from its passes."""
    plain = load(passes["none"])
    lit = differs(load(passes["all"]), plain)
    bits = [differs(load(passes[f"bit{k}"]), plain) for k in range(5) if f"bit{k}" in passes]
    labels, count = components(lit)
    spots = []
    for label in range(1, count + 1):
        ys, xs = np.nonzero(labels == label)
        if len(xs) < LEAST_PIXELS:
            continue
        number = 0
        for k, bit in enumerate(bits):
            if bit[ys, xs].mean() > 0.5:
                number |= 1 << k
        if number == 0:
            continue
        spots.append((float(xs.mean()), float(ys.mean()), number, len(xs)))
    # Keep the biggest blob of a number near another of it (a halo split).
    kept = []
    for spot in sorted(spots, key=lambda s: -s[3]):
        if any(k[2] == spot[2] and abs(k[0] - spot[0]) + abs(k[1] - spot[1]) < 40 for k in kept):
            continue
        kept.append(spot)
    return kept


def tile_of(path, spots, label_font, view=""):
    crop = CROPS.get(view, CROP)
    image = Image.open(path).convert("RGB").crop(crop)
    sx = TILE[0] / (crop[2] - crop[0])
    sy = TILE[1] / (crop[3] - crop[1])
    image = image.resize(TILE, Image.LANCZOS)
    draw = ImageDraw.Draw(image)
    for x, y, number, _ in spots:
        x = (x - crop[0]) * sx
        y = (y - crop[1]) * sy
        if not (0 <= x < TILE[0] and 0 <= y < TILE[1]):
            continue
        draw.ellipse([x - 7, y - 7, x + 7, y + 7], outline=(255, 255, 0), width=2)
        text = str(number)
        tx, ty = x + 8, y - 22
        for dx in (-2, 0, 2):
            for dy in (-2, 0, 2):
                draw.text((tx + dx, ty + dy), text, font=label_font, fill=(0, 0, 0))
        draw.text((tx, ty), text, font=label_font, fill=(255, 255, 0))
    return image


def candidates_of(log, chassis=None):
    """The client's candidates: [(chassis, number, part, words)] and the
    JSON blocks by chassis."""
    lines = Path(log).read_text(encoding="utf-8", errors="replace").splitlines()
    listed, blocks = [], {}
    for line in lines:
        m = re.match(r"mech lights: (\S+) candidate (\d+): (\S+) at \(([^)]*)\) (\w+) (\d+): (.*)$", line)
        if m and (chassis is None or m.group(1) == chassis):
            listed.append((m.group(1), int(m.group(2)), m.group(3), m.group(7)))
        m = re.match(r"mech lights: candidates json (\S+) (\{.*\})$", line)
        if m:
            blocks[m.group(1)] = json.loads(m.group(2))
    return listed, blocks


def sheet(rows, title, legend, out):
    """`rows`: [(label, [tile images])]."""
    big, small = font(30), font(20)
    width = max(len(tiles) for _, tiles in rows) * (TILE[0] + 8) + 140
    height = 60 + len(rows) * (TILE[1] + 36) + 26 * len(legend) + 20
    canvas = Image.new("RGB", (width, height), (24, 24, 24))
    draw = ImageDraw.Draw(canvas)
    draw.text((12, 12), title, font=big, fill=(240, 240, 240))
    y = 60
    for label, tiles in rows:
        draw.text((12, y + TILE[1] // 2), label, font=small, fill=(220, 220, 220))
        x = 140
        for name, tile in tiles:
            canvas.paste(tile, (x, y + 26))
            draw.text((x + 4, y + 2), name, font=small, fill=(200, 200, 200))
            x += TILE[0] + 8
        y += TILE[1] + 36
    for line in legend:
        draw.text((12, y), line, font=small, fill=(230, 230, 230))
        y += 26
    canvas.save(out)


def candidates(args):
    out, title, log, *folders = args
    label_font = font(22)
    rows = []
    seen = set()
    for item in folders:
        folder, _, label = item.partition("=")
        frames = frames_of(folder)
        tiles = []
        for view in VIEWS:
            passes = frames.get(view)
            if not passes or "all" not in passes or "none" not in passes:
                continue
            spots = numbered_spots(passes)
            seen.update(s[2] for s in spots)
            tiles.append((view, tile_of(passes["all"], spots, label_font, view)))
        rows.append((label or Path(folder).name, tiles))
    text = Path(log).read_text(encoding="utf-8", errors="replace")
    m = re.search(r"shading review: the turnaround of (\S+) ", text)
    listed, _ = candidates_of(log, m.group(1) if m else None)
    legend = []
    for chassis, number, part, words in listed:
        line = f"{number:>2}  {part:<9} {words}"
        if line not in legend:
            legend.append(line)
    numbers = sorted({n for _, n, _, _ in listed})
    unseen = [n for n in numbers if n not in seen]
    legend.append(f"seen in no view: {unseen or 'none'}")
    sheet(rows, title, legend, out)
    print(f"{out}: {len(numbers)} candidates, seen {sorted(seen)}, unseen {unseen}")


def pick(args):
    log, chassis, numbers, colour, state, out = args
    wanted = {int(n) for n in numbers.split(",") if n.strip()}
    rgb = [int(c) for c in colour.split(",")]
    _, blocks = candidates_of(log)
    block = blocks[chassis]
    lights = []
    for entry in block["lights"]:
        if entry.get("number") in wanted:
            entry = dict(entry, colour=rgb, state=state)
            lights.append(entry)
    path = Path(out)
    file = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    file[chassis] = {"lights": lights}
    path.write_text(json.dumps(file, indent=1) + "\n", encoding="utf-8", newline="\n")
    print(f"{out}: {chassis} {sorted(wanted)}, {len(lights)} spots")


def look(args):
    out, title, *folders = args
    rows = []
    for item in folders:
        folder, _, label = item.partition("=")
        frames = frames_of(folder)
        tiles = []
        for view in VIEWS:
            passes = frames.get(view)
            if passes and "flown" in passes:
                tiles.append((view, tile_of(passes["flown"], [], font(22), view)))
        rows.append((label or Path(folder).name, tiles))
    sheet(rows, title, [], out)
    print(out)


if __name__ == "__main__":
    command, *rest = sys.argv[1:]
    {"candidates": candidates, "pick": pick, "look": look}[command](rest)
