"""Draw the markings kit every remade Mech shares: stencils, a data plate,
warning signs and the digits of a unit number.

    python tools/remake/decals.py <output-dir> [--font C:/Windows/Fonts/bahnschrift.ttf]

Writes one PNG per decal and `decals.json`, which `markings.py` places. A decal
is a mask, not a colour: white where it is painted, drawn in the red channel;
a unit number's digits also carry an outline in the green channel. The colour
is the placement's (a light or a dark stencil paint, hazard yellow).

The kit is generic on purpose: nothing in it names a chassis, so one kit
serves the roster and the markings read as one game's. It is drawn from a
system font, so it is output, not source: it goes in `imports/remake/decals/`
beside the Mechs and is never committed. Bahnschrift (Windows' DIN) in its
bold condensed cut is the nearest a stock install has to a stencil face; any
TrueType font will do.

`decals.json` lists each decal's file, kind (`stencil`, `plate`, `sign`,
`digits`) and aspect (width over height); `digits` also records its cell
count, ten, from 0 to 9 left to right, for the shader that draws a unit's own
number.
"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

LINE = 96             # pixels per line of stencil text
PAD = 0.25            # padding around a decal, in lines
STENCILS = [
    ["NO STEP"],
    ["CAUTION"],
    ["DO NOT OPEN"],
    ["AMMO FEED"],
    ["COOLANT"],
    ["HOT EXHAUST"],
    ["HEAT SINK 7"],
    ["MYOMER ACCESS"],
    ["SERVICE 04-A"],
    ["HYD PRESS 3000"],
    ["DANGER", "HIGH VOLTAGE"],
    ["FUSION REACTOR", "AUTHORISED ONLY"],
]
ARROWED = [("LIFT POINT", "down"), ("TOW", "up")]
PLATE_LINES = ["SERIAL 3025-0117", "MFG LOT 44B  INSP 09", "CERT 3021  BATCH C"]


def options():
    args = sys.argv[1:]
    parsed = {"font": "C:/Windows/Fonts/bahnschrift.ttf"}
    positional = []
    it = iter(args)
    for arg in it:
        if arg == "--font":
            parsed["font"] = next(it)
        else:
            positional.append(arg)
    parsed["out"] = Path(positional[0])
    return parsed


def font(path, size):
    f = ImageFont.truetype(path, size)
    try:
        f.set_variation_by_name("Bold Condensed")
    except (OSError, ValueError):
        pass
    return f


def text_block(lines, face, line_px, arrow=None):
    """Lines of text, centred, with an optional arrow beside them."""
    pad = int(line_px * PAD)
    widths = [face.getbbox(t)[2] - face.getbbox(t)[0] for t in lines]
    arrow_w = int(line_px * 0.9) if arrow else 0
    w = max(widths) + 2 * pad + (arrow_w + pad if arrow else 0)
    h = line_px * len(lines) + 2 * pad
    img = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(img)
    x0 = pad + (arrow_w + pad if arrow else 0)
    for i, (t, tw) in enumerate(zip(lines, widths)):
        x = x0 + (max(widths) - tw) // 2 - face.getbbox(t)[0]
        d.text((x, pad + i * line_px), t, font=face, fill=255, anchor="la")
    if arrow:
        cx, top, bottom = pad + arrow_w // 2, pad, h - pad
        head = int(arrow_w * 0.5)
        if arrow == "down":
            d.rectangle([cx - arrow_w // 8, top, cx + arrow_w // 8, bottom - head], fill=255)
            d.polygon([(cx - head, bottom - head), (cx + head, bottom - head), (cx, bottom)], fill=255)
        else:
            d.rectangle([cx - arrow_w // 8, top + head, cx + arrow_w // 8, bottom], fill=255)
            d.polygon([(cx - head, top + head), (cx + head, top + head), (cx, top)], fill=255)
    return img


def data_plate(face, line_px):
    """A framed plate of small print, as a Mech carries by its hatches."""
    inner = text_block(PLATE_LINES, face, line_px)
    border = int(line_px * 0.12)
    w, h = inner.width + 4 * border, inner.height + 4 * border
    img = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(img)
    d.rectangle([border, border, w - border - 1, h - border - 1], outline=255, width=border)
    img.paste(inner, (2 * border, 2 * border))
    return img


def warning_sign(face, line_px):
    """A warning triangle with its exclamation mark."""
    s = int(line_px * 2.2)
    img = Image.new("L", (s, s), 0)
    d = ImageDraw.Draw(img)
    m = int(s * 0.06)
    d.polygon([(s // 2, m), (s - m, s - m), (m, s - m)], fill=255)
    t = int(s * 0.14)
    d.polygon([(s // 2, m + 2.2 * t), (s - m - 1.3 * t, s - m - 0.7 * t), (m + 1.3 * t, s - m - 0.7 * t)], fill=0)
    bang = font(face.path, int(s * 0.5))
    d.text((s // 2, int(s * 0.66)), "!", font=bang, fill=255, anchor="mm")
    return img


def digits(path, cell_h):
    """0 to 9 in equal cells: the fill in red, an outline in green."""
    face = font(path, cell_h)
    cell_w = int(cell_h * 0.62)
    stroke = max(2, cell_h // 18)
    fill = Image.new("L", (cell_w * 10, cell_h), 0)
    edge = Image.new("L", (cell_w * 10, cell_h), 0)
    for n in range(10):
        centre = (n * cell_w + cell_w // 2, cell_h // 2)
        ImageDraw.Draw(edge).text(centre, str(n), font=face, fill=255, anchor="mm",
                                  stroke_width=stroke, stroke_fill=255)
        ImageDraw.Draw(fill).text(centre, str(n), font=face, fill=255, anchor="mm")
    zero = Image.new("L", fill.size, 0)
    return Image.merge("RGB", (fill, edge, zero)), cell_w / cell_h


def main():
    o = options()
    out = o["out"]
    out.mkdir(parents=True, exist_ok=True)
    face = font(o["font"], LINE)
    small = font(o["font"], LINE // 2)
    kit = []

    def save(name, img, kind, **extra):
        img.save(out / f"{name}.png")
        kit.append({"name": name, "file": f"{name}.png", "kind": kind,
                    "aspect": round(img.width / img.height, 4), **extra})

    for lines in STENCILS:
        name = "stencil-" + "-".join(lines).lower().replace(" ", "-")
        save(name, text_block(lines, face, LINE), "stencil", lines=len(lines))
    for text, arrow in ARROWED:
        name = f"stencil-{text.lower().replace(' ', '-')}-arrow"
        save(name, text_block([text], face, LINE, arrow), "stencil", lines=1)
    save("plate-data", data_plate(small, LINE // 2), "plate", lines=len(PLATE_LINES))
    save("sign-warning", warning_sign(face, LINE), "sign", lines=2)
    strip, cell_aspect = digits(o["font"], 256)
    save("digits", strip, "digits", cells=10, cell_aspect=round(cell_aspect, 4))
    (out / "decals.json").write_text(json.dumps({"font": o["font"], "decals": kit}, indent=1))
    print(f"decals: wrote {len(kit)} decals and decals.json to {out}")


main()
