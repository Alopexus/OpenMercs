"""The cockpit kit: the pieces every remade Mech's interior is fitted from.

    blender -b --factory-startup --python tools/remake/cockpit_kit.py -- <out dir> [--no-render]
        [--only <piece>,<piece>] [--turnaround <piece>,<piece>]

`--only` renders those pieces' tiles and no sheet, for reviewing a change.
`--turnaround` renders six views of each piece named
(`turnaround-<piece>.png`), and of each part in it named `GRIP_<x>` alone in
clay (`upload-<x>-grip.png`), the image to attach to that part's prompt when
it goes to an image model and Meshy (`docs/PLAN_COCKPIT_INTERIOR.md`, the
owner's answer 2).

Writes `kit.blend` (one collection per piece, each piece's root an empty at
its mounting point), a tile per piece in `tiles/`, framed to the piece and
labelled with its name and size, and `kit-sheet.png`, the tiles together,
for review. The last piece, `sample console`, is a layout made of the
others, to judge how the kit reads assembled. ADR 0044 and
`docs/PLAN_COCKPIT_INTERIOR.md`, step 2.

**Built by script, as the shell's rooms are** (`tools/blender_shell/`):
bevelled and chamfered solids with weighted normals, cylinders, cables as
curves, hex screws, and generated textures. Deterministic: one seed, so a
piece rebuilds the same.

**The look is a working war machine's** (the owner, 2026-09-28, on the first
cut: "more realistic and modern, a bit weathered, less cartoonish"): dark,
low-saturation paint over bare metal, **colour kept for what is lit or what
warns** (backlit legends, annunciator lenses, a red guard), chamfered
machined edges rather than soft rounded ones, glass over the instruments and
screens that show content. **The review materials wear by themselves**, in
Cycles: bare metal where an edge is sharp (the bevel shader's normal against
the true one), grime where the surface is occluded (the ambient occlusion
shader), scratches and mottling from stretched noise. The interior's real
surface still comes from the Mech's own stages later (`bake.py`, a trimmed
`material.py`, placards from `markings.py`); this is the same recipe,
previewed, so a piece is judged as it will look.

**Units are the archive's** (a Mech is about 1,000 tall; a unit is about a
centimetre), so a layout places pieces round the eye from `parts.json`
without a scale. Each piece is built about its own mounting point: the face
it is screwed to lies on `y = 0` and it stands out toward `-y`, the pilot's
side, with `+z` up. **Screens are named `SCREEN_<piece>`**, flat quads with
their own UVs, which the runtime writes its displays into (the generated
content here is a placeholder showing what kind of display it is); **every
emissive part carries an `instrument` channel name** in a custom property,
the lamp or gauge the runtime will drive.

What is in the kit is the reference's vocabulary (the owner's MechWarrior 5
Timber Wolf cockpit, `imports/remake/cockpit-reference/`): canopy struts with
cables and pull handles, a console with a central stack, displays with
bezels and soft keys, digital and bar gauges, an annunciator panel, function
keys, guarded switches, rockers, a keypad, a seat, throttle and stick,
pedals, hose bundles, conduit and placards.

**The throttle's and the stick's grips are sculpted** (`loft`, cross-sections
in a hand's proportions, smoothed by subdivision) with their controls set on
the surface (`on`, `aimed`), on scripted mechanisms (a gated quadrant, a
gimbal under bellows). **The grips are designed parts**, the owner's route
for complex pieces (an image-model prompt, then Meshy): each is its own
`GRIP_<x>` empty, and `--turnaround` renders it alone in clay for the
prompt. **The designed models are read from `imports/remake/cockpit-assets/`**
(`DESIGNED_GRIPS`, `designed_grip`: cut free of what they came with, welded,
scaled to the hand) and **the lofted stand-ins are built where they are not
there**, so the kit builds from a checkout without them. The
moving parts are empties the runtime turns: `THROTTLE_lever` about the
quadrant's pivot, `STICK_grip` about the gimbal.
"""
import math
import random
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

SEED = 44004
CHAMFER = 0.35            # a machined edge, in archive units

# Worn surfaces: (paint, bare metal under it, paint roughness, paint metallic,
# edge wear 0..1, grime 0..1). Low saturation throughout.
SURFACES = {
    "hull": ((0.040, 0.043, 0.046), (0.42, 0.42, 0.43), 0.55, 0.25, 0.9, 0.8),
    "panel": ((0.060, 0.064, 0.056), (0.40, 0.40, 0.40), 0.62, 0.1, 0.7, 0.9),
    "bezel": ((0.016, 0.017, 0.018), (0.30, 0.30, 0.31), 0.42, 0.5, 0.5, 0.5),
    "steel": ((0.30, 0.30, 0.31), (0.55, 0.55, 0.56), 0.32, 1.0, 0.3, 0.6),
    "rubber": ((0.013, 0.013, 0.014), (0.03, 0.03, 0.03), 0.85, 0.0, 0.1, 0.6),
    "guard": ((0.20, 0.025, 0.018), (0.40, 0.40, 0.40), 0.5, 0.1, 1.0, 0.7),
    "hazard": ((0.30, 0.23, 0.035), (0.40, 0.40, 0.40), 0.55, 0.1, 1.0, 0.8),
    "seat": ((0.030, 0.028, 0.026), (0.05, 0.05, 0.05), 0.8, 0.0, 0.2, 0.9),
    "grip": ((0.034, 0.035, 0.036), (0.16, 0.16, 0.16), 0.78, 0.0, 0.35, 0.7),
    "webbing": ((0.050, 0.052, 0.042), (0.07, 0.07, 0.06), 0.9, 0.0, 0.15, 0.6),
    "hose_red": ((0.16, 0.03, 0.02), (0.2, 0.05, 0.04), 0.6, 0.0, 0.2, 0.7),
    "hose_blue": ((0.025, 0.05, 0.12), (0.05, 0.08, 0.14), 0.6, 0.0, 0.2, 0.7),
    "hose_grey": ((0.20, 0.20, 0.19), (0.25, 0.25, 0.24), 0.6, 0.0, 0.2, 0.8),
}
GLOWS = {
    # Emissive colours: backlit legends, lenses, needles. Strengths are the
    # review's; the runtime scales each channel.
    "green": ((0.25, 1.0, 0.35), 3.0),
    "amber": ((1.0, 0.55, 0.12), 3.0),
    "red": ((1.0, 0.12, 0.06), 3.0),
    "white": ((0.85, 0.9, 1.0), 2.0),
    # The Clan family's (the Timber Wolf's glass cockpit, B): its edge light
    # and its gauges' blue, the design board's (its art's blue in linear).
    "edge blue": ((0.12, 0.45, 1.0), 2.5),
    "clan blue": ((0.045, 0.35, 1.0), 2.0),
    # A segment display's colours: the screens' inks (sRGB in their
    # textures), here in linear, so a gauge's segments and its number agree.
    "segment green": ((0.033, 0.89, 0.133), 1.1),
    "segment amber": ((1.0, 0.30, 0.02), 1.1),
    "segment red": ((1.0, 0.035, 0.012), 1.1),
}

MATERIALS = {}
PIECES = []   # (name, builder) in the sheet's order
_group = None
_rng = random.Random(SEED)


# ---------------------------------------------------------------- materials

def _nodes(m):
    m.use_nodes = True
    nt = m.node_tree
    return nt, nt.nodes, nt.links


def worn(name):
    """A painted surface worn by its own shape: paint, bare metal on its sharp
    edges, grime in its recesses, scratches and mottling. Cycles."""
    key = f"worn::{name}"
    if key in MATERIALS:
        return MATERIALS[key]
    paint, metal, rough, metallic, wear, grime = SURFACES[name]
    m = bpy.data.materials.new(f"kit::{name}")
    nt, n, link = _nodes(m)
    bsdf = n.get("Principled BSDF")
    coords = n.new("ShaderNodeTexCoord")
    # Edges: where a small bevel's normal leaves the true normal.
    bevel = n.new("ShaderNodeBevel")
    bevel.inputs["Radius"].default_value = 0.35
    geo = n.new("ShaderNodeNewGeometry")
    dot = n.new("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    link.new(bevel.outputs["Normal"], dot.inputs[0])
    link.new(geo.outputs["Normal"], dot.inputs[1])
    edge = n.new("ShaderNodeMapRange")
    edge.inputs["From Min"].default_value = 0.995
    edge.inputs["From Max"].default_value = 0.93
    link.new(dot.outputs["Value"], edge.inputs["Value"])
    # Break the edge up so it chips rather than outlines.
    chip = n.new("ShaderNodeTexNoise")
    chip.inputs["Scale"].default_value = 0.9
    chip.inputs["Detail"].default_value = 8
    link.new(coords.outputs["Object"], chip.inputs["Vector"])
    chip_ramp = n.new("ShaderNodeMapRange")
    chip_ramp.inputs["From Min"].default_value = 0.42
    chip_ramp.inputs["From Max"].default_value = 0.6
    link.new(chip.outputs["Fac"], chip_ramp.inputs["Value"])
    edge_mask = n.new("ShaderNodeMath")
    edge_mask.operation = "MULTIPLY"
    link.new(edge.outputs["Result"], edge_mask.inputs[0])
    link.new(chip_ramp.outputs["Result"], edge_mask.inputs[1])
    wear_mask = n.new("ShaderNodeMath")
    wear_mask.operation = "MULTIPLY"
    wear_mask.use_clamp = True
    wear_mask.inputs[1].default_value = wear
    link.new(edge_mask.outputs["Value"], wear_mask.inputs[0])
    # Scratches: noise stretched along one axis, cut thin.
    mapping = n.new("ShaderNodeMapping")
    mapping.inputs["Scale"].default_value = (0.4, 7.0, 0.4)
    mapping.inputs["Rotation"].default_value = (0.3, 0.9, 0.2)
    link.new(coords.outputs["Object"], mapping.inputs["Vector"])
    scratch = n.new("ShaderNodeTexNoise")
    scratch.inputs["Scale"].default_value = 1.6
    scratch.inputs["Detail"].default_value = 2
    link.new(mapping.outputs["Vector"], scratch.inputs["Vector"])
    scratch_cut = n.new("ShaderNodeMapRange")
    scratch_cut.inputs["From Min"].default_value = 0.72
    scratch_cut.inputs["From Max"].default_value = 0.78
    scratch_cut.inputs["To Max"].default_value = 0.35 * wear
    link.new(scratch.outputs["Fac"], scratch_cut.inputs["Value"])
    bare = n.new("ShaderNodeMath")
    bare.operation = "MAXIMUM"
    link.new(wear_mask.outputs["Value"], bare.inputs[0])
    link.new(scratch_cut.outputs["Result"], bare.inputs[1])
    # Grime: occlusion within a few units.
    ao = n.new("ShaderNodeAmbientOcclusion")
    ao.inputs["Distance"].default_value = 3.0
    grime_mask = n.new("ShaderNodeMapRange")
    grime_mask.inputs["From Min"].default_value = 1.0
    grime_mask.inputs["From Max"].default_value = 0.3
    grime_mask.inputs["To Max"].default_value = grime
    link.new(ao.outputs["AO"], grime_mask.inputs["Value"])
    # Mottling in the paint itself.
    mottle = n.new("ShaderNodeTexNoise")
    mottle.inputs["Scale"].default_value = 0.12
    mottle.inputs["Detail"].default_value = 5
    link.new(coords.outputs["Object"], mottle.inputs["Vector"])
    mottled = n.new("ShaderNodeMix")
    mottled.data_type = "RGBA"
    mottled.inputs[0].default_value = 1.0
    link.new(mottle.outputs["Fac"], mottled.inputs[0])
    mottled.inputs[6].default_value = (*(c * 0.78 for c in paint), 1)
    mottled.inputs[7].default_value = (*(min(1.0, c * 1.2) for c in paint), 1)
    base = n.new("ShaderNodeMix")
    base.data_type = "RGBA"
    link.new(bare.outputs["Value"], base.inputs[0])
    link.new(mottled.outputs[2], base.inputs[6])
    base.inputs[7].default_value = (*metal, 1)
    dirty = n.new("ShaderNodeMix")
    dirty.data_type = "RGBA"
    link.new(grime_mask.outputs["Result"], dirty.inputs[0])
    link.new(base.outputs[2], dirty.inputs[6])
    dirty.inputs[7].default_value = (0.012, 0.011, 0.009, 1)
    link.new(dirty.outputs[2], bsdf.inputs["Base Color"])
    metal_mix = n.new("ShaderNodeMapRange")
    metal_mix.inputs["To Min"].default_value = metallic
    metal_mix.inputs["To Max"].default_value = 1.0
    link.new(bare.outputs["Value"], metal_mix.inputs["Value"])
    link.new(metal_mix.outputs["Result"], bsdf.inputs["Metallic"])
    rough_mix = n.new("ShaderNodeMapRange")
    rough_mix.inputs["To Min"].default_value = rough
    rough_mix.inputs["To Max"].default_value = 0.3
    link.new(bare.outputs["Value"], rough_mix.inputs["Value"])
    rough_grime = n.new("ShaderNodeMath")
    rough_grime.operation = "ADD"
    rough_grime.use_clamp = True
    link.new(rough_mix.outputs["Result"], rough_grime.inputs[0])
    link.new(grime_mask.outputs["Result"], rough_grime.inputs[1])
    link.new(rough_grime.outputs["Value"], bsdf.inputs["Roughness"])
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.15
    bump.inputs["Distance"].default_value = 0.05
    link.new(mottle.outputs["Fac"], bump.inputs["Height"])
    link.new(bevel.outputs["Normal"], bump.inputs["Normal"])
    link.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    MATERIALS[key] = m
    return m


def glow(name, strength=None, base=0.3):
    """An emissive surface: a lens, a legend, a segment. `base` is how much
    of its colour it shows lit from outside; a segment under a gauge's glass
    shows almost none, so it keeps its colour."""
    key = f"glow::{name}::{strength}::{base}"
    if key in MATERIALS:
        return MATERIALS[key]
    colour, default = GLOWS[name]
    m = bpy.data.materials.new(f"kit::glow {name}")
    nt, n, link = _nodes(m)
    bsdf = n.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (*(c * base for c in colour), 1)
    bsdf.inputs["Roughness"].default_value = 0.25
    bsdf.inputs["Emission Color"].default_value = (*colour, 1)
    bsdf.inputs["Emission Strength"].default_value = default if strength is None else strength
    MATERIALS[key] = m
    return m


def glass():
    """A thin cover glass: mostly clear, a faint reflection. A single sheet,
    so not refracting as the face of a solid would."""
    if "glass" in MATERIALS:
        return MATERIALS["glass"]
    m = bpy.data.materials.new("kit::glass")
    nt, n, link = _nodes(m)
    out = n.get("Material Output")
    for node in [x for x in n if x.type == "BSDF_PRINCIPLED"]:
        n.remove(node)
    clear = n.new("ShaderNodeBsdfTransparent")
    sheen = n.new("ShaderNodeBsdfGlossy")
    sheen.inputs["Roughness"].default_value = 0.06
    fresnel = n.new("ShaderNodeFresnel")
    fresnel.inputs["IOR"].default_value = 1.5
    mix = n.new("ShaderNodeMixShader")
    link.new(fresnel.outputs["Fac"], mix.inputs[0])
    link.new(clear.outputs[0], mix.inputs[1])
    link.new(sheen.outputs[0], mix.inputs[2])
    link.new(mix.outputs[0], out.inputs["Surface"])
    MATERIALS["glass"] = m
    return m


def image(name, pixels):
    """A generated texture from an (h, w, 4) float array, top row first."""
    h, w = pixels.shape[:2]
    img = bpy.data.images.new(name, w, h, alpha=True)
    img.pixels.foreach_set(np.ascontiguousarray(pixels[::-1]).astype(np.float32).ravel())
    img.pack()
    return img


def textured_glow(name, img, strength, dark=(0.005, 0.006, 0.006), rough=0.12):
    """A dark glassy face lit through an image: a screen, a legend, a lens."""
    key = f"image::{name}"
    if key in MATERIALS:
        return MATERIALS[key]
    m = bpy.data.materials.new(f"kit::{name}")
    nt, n, link = _nodes(m)
    bsdf = n.get("Principled BSDF")
    tex = n.new("ShaderNodeTexImage")
    tex.image = img
    tex.interpolation = "Linear"
    uv = n.new("ShaderNodeUVMap")
    link.new(uv.outputs["UV"], tex.inputs["Vector"])
    bsdf.inputs["Base Color"].default_value = (*dark, 1)
    bsdf.inputs["Roughness"].default_value = rough
    link.new(tex.outputs["Color"], bsdf.inputs["Emission Color"])
    bsdf.inputs["Emission Strength"].default_value = strength
    MATERIALS[key] = m
    return m


def printed(name, img, rough=0.55):
    """A printed or stencilled face: the image is its paint, not a light."""
    key = f"printed::{name}"
    if key in MATERIALS:
        return MATERIALS[key]
    m = bpy.data.materials.new(f"kit::{name}")
    nt, n, link = _nodes(m)
    bsdf = n.get("Principled BSDF")
    tex = n.new("ShaderNodeTexImage")
    tex.image = img
    uv = n.new("ShaderNodeUVMap")
    link.new(uv.outputs["UV"], tex.inputs["Vector"])
    link.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = 0.3
    MATERIALS[key] = m
    return m


# ------------------------------------------------------- generated textures

def _canvas(w, h):
    return np.zeros((h, w, 4), dtype=np.float32) + np.array([0, 0, 0, 1], dtype=np.float32)


def _rect(p, x0, y0, x1, y1, colour):
    h, w = p.shape[:2]
    x0, x1 = max(0, int(x0)), min(w, int(x1))
    y0, y1 = max(0, int(y0)), min(h, int(y1))
    if x1 > x0 and y1 > y0:
        p[y0:y1, x0:x1, :3] = colour


def _text(p, x, y, width, height, colour, rng, lines=1, gap=1.8):
    """Rows of blocky 'glyphs': a stand-in for text, which reads as text."""
    for line in range(lines):
        cx = x
        ly = y + line * height * gap
        while cx < x + width:
            word = rng.randint(2, 7)
            for _ in range(word):
                if cx > x + width:
                    break
                gw = height * rng.uniform(0.45, 0.75)
                _rect(p, cx, ly, cx + gw, ly + height, colour)
                cx += gw + height * 0.25
            cx += height * 0.9


def display_content(kind, w=512, h=384, seed=0):
    """What a display will show, as a placeholder: dim, monochrome, a scan
    grain, one kind per display so the sheet shows the variety."""
    rng = random.Random(SEED + seed)
    p = _canvas(w, h)
    green = np.array([0.20, 0.95, 0.40])
    amber = np.array([1.0, 0.58, 0.14])
    ink = amber if kind in ("status", "keypad") else green
    faint = ink * 0.18
    yy, xx = np.mgrid[0:h, 0:w]
    if kind == "radar":
        cx, cy, r = w / 2, h / 2, min(w, h) * 0.44
        d = np.hypot(xx - cx, yy - cy)
        for k in (0.33, 0.66, 1.0):
            ring = np.abs(d - r * k) < 1.2
            p[ring, :3] = ink * 0.8
        cross = ((np.abs(xx - cx) < 0.8) | (np.abs(yy - cy) < 0.8)) & (d < r)
        p[cross, :3] = faint * 3
        ang = np.arctan2(yy - cy, xx - cx)
        sweep = (d < r) & (((ang + math.pi / 3) % math.tau) < 0.5)
        p[sweep, :3] = np.maximum(p[sweep, :3], ink * 0.25)
        for _ in range(6):
            a, rr = rng.uniform(0, math.tau), rng.uniform(0.2, 0.9) * r
            bx, by = cx + rr * math.cos(a), cy + rr * math.sin(a)
            _rect(p, bx - 4, by - 4, bx + 4, by + 4, np.array([1.0, 0.25, 0.15]))
        _text(p, 12, 12, 120, 10, ink, rng)
        _text(p, w - 120, h - 24, 108, 10, ink, rng)
    elif kind == "damage":
        # A Mech's outline in sections, coloured by state.
        cx = w / 2
        parts = [(-18, 30, 18, 70, 0), (-60, 60, -22, 150, 1), (22, 60, 60, 150, 0),
                 (-20, 72, 20, 170, 0), (-50, 175, -8, 330, 2), (8, 175, 50, 330, 0),
                 (-100, 70, -64, 190, 1), (64, 70, 100, 190, 0)]
        states = [ink * 0.8, amber * 0.9, np.array([1.0, 0.2, 0.1])]
        for x0, y0, x1, y1, s in parts:
            _rect(p, cx + x0, y0, cx + x1, y1, states[s] * 0.35)
            _rect(p, cx + x0, y0, cx + x1, y0 + 2, states[s])
            _rect(p, cx + x0, y1 - 2, cx + x1, y1, states[s])
            _rect(p, cx + x0, y0, cx + x0 + 2, y1, states[s])
            _rect(p, cx + x1 - 2, y0, cx + x1, y1, states[s])
        _text(p, 12, 12, 140, 10, ink, rng)
    elif kind == "status":
        _text(p, 16, 16, w - 32, 12, ink, rng, lines=int((h - 40) / 24), gap=2.0)
    elif kind == "keypad":
        _text(p, 10, h / 2 - 8, w - 20, 16, ink, rng)
    else:  # "map": a grid, a route, a readout
        grid = ((xx % 32) < 1) | ((yy % 32) < 1)
        p[grid, :3] = faint * 2
        pts = [(rng.uniform(40, w - 40), rng.uniform(40, h - 40)) for _ in range(5)]
        for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
            for t in np.linspace(0, 1, 200):
                _rect(p, x0 + (x1 - x0) * t - 1, y0 + (y1 - y0) * t - 1,
                      x0 + (x1 - x0) * t + 1, y0 + (y1 - y0) * t + 1, ink)
        _text(p, 12, h - 30, 200, 10, ink, rng)
    # Scan grain and a frame.
    p[::3, :, :3] *= 0.8
    p[:, :, :3] += faint * 0.25
    _rect(p, 0, 0, w, 3, faint * 3)
    _rect(p, 0, h - 3, w, h, faint * 3)
    return p


def legend(text_colour, back, w=128, h=64, seed=0, lines=2):
    """An annunciator's legend: dark text on a coloured field, or lit text.
    A driven lamp's is its lens's shape (256 across), so the words the
    runtime writes over it (the plan's step 5) are not stretched."""
    rng = random.Random(SEED + 1000 + seed)
    p = _canvas(w, h)
    p[:, :, :3] = back
    _text(p, w * 0.12, h * 0.22, w * 0.76, h * 0.2, text_colour, rng, lines=lines, gap=1.6)
    return p


SEGMENTS = {"0": "abcdef", "1": "bc", "2": "abged", "3": "abgcd", "4": "fgbc", "5": "afgcd",
            "6": "afgedc", "7": "abc", "8": "abcdefg", "9": "abcfgd", " ": ""}


def seven_segment(p, text, x, y, cw, ch, colour, ghost):
    """Digits in seven segments, italic, each unlit segment faintly visible as
    on a real segment display. `ghost` is the unlit segments' colour."""
    t = cw * 0.2
    gap = t * 0.35
    half = ch / 2
    cells = np.zeros(p.shape[:2], dtype=np.int8)  # 0 none, 1 unlit, 2 lit
    for k, char in enumerate(text):
        x0 = x + k * cw * 1.35
        shape = {"a": (x0 + gap, y, x0 + cw - gap, y + t),
                 "g": (x0 + gap, y + half - t / 2, x0 + cw - gap, y + half + t / 2),
                 "d": (x0 + gap, y + ch - t, x0 + cw - gap, y + ch),
                 "f": (x0, y + gap, x0 + t, y + half - gap),
                 "e": (x0, y + half + gap, x0 + t, y + ch - gap),
                 "b": (x0 + cw - t, y + gap, x0 + cw, y + half - gap),
                 "c": (x0 + cw - t, y + half + gap, x0 + cw, y + ch - gap)}
        for name, (a, b, c, d) in shape.items():
            h, w = cells.shape
            ya, yb, xa, xb = max(0, int(b)), min(h, int(d)), max(0, int(a)), min(w, int(c))
            cells[ya:yb, xa:xb] = np.maximum(cells[ya:yb, xa:xb], 2 if name in SEGMENTS[char] else 1)
    # The italic: each row shifted by its height above the digits' base.
    for row in range(cells.shape[0]):
        cells[row] = np.roll(cells[row], int((y + ch - row) * 0.12))
    p[cells == 1, :3] = ghost
    p[cells == 2, :3] = colour


def readout_content(value="072", w=360, h=240, seed=0):
    """What a digital gauge shows, as a placeholder: its value in seven
    segments over its unit."""
    rng = random.Random(SEED + 3000 + seed)
    p = _canvas(w, h)
    ink = np.array([0.20, 0.95, 0.40])
    cw, ch = w * 0.17, h * 0.46
    x = (w - cw * (len(value) * 1.35 - 0.35)) / 2
    seven_segment(p, value, x, h * 0.14, cw, ch, ink, ink * 0.07)
    _text(p, w * 0.38, h * 0.74, w * 0.26, h * 0.075, ink * 0.8, rng)
    p[::3, :, :3] *= 0.85
    return p


def placard_texture(seed=0):
    rng = random.Random(SEED + 2000 + seed)
    p = _canvas(256, 96)
    p[:, :, :3] = np.array([0.30, 0.28, 0.22])
    _text(p, 18, 18, 220, 14, np.array([0.03, 0.03, 0.03]), rng)
    _text(p, 18, 52, 160, 9, np.array([0.05, 0.05, 0.05]), rng)
    _rect(p, 196, 50, 240, 78, np.array([0.28, 0.03, 0.02]))
    return p


# ----------------------------------------------------------------- geometry

def _object(name, data, loc=(0, 0, 0), mat=None):
    o = bpy.data.objects.new(name, data)
    _group.objects.link(o)
    o.location = loc
    if mat is not None and hasattr(data, "materials"):
        if not isinstance(mat, bpy.types.Material):
            mat = finish(mat) if mat in FINISHES else worn(mat)
        data.materials.append(mat)
    return o


def _finish(o, chamfer, segments):
    if chamfer:
        mod = o.modifiers.new("machined", "BEVEL")
        mod.width = chamfer
        mod.segments = segments
        mod.limit_method = "ANGLE"
        mod.harden_normals = True
        o.modifiers.new("weighted", "WEIGHTED_NORMAL")
    return o


def box(name, loc, size, mat="hull", chamfer=CHAMFER, rot=None, segments=1):
    sx, sy, sz = (s / 2 for s in size)
    verts = [(x * sx, y * sy, z * sz) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]
    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    o = _object(name, mesh, loc, mat)
    if rot:
        o.rotation_euler = rot
    return _finish(o, min(chamfer, min(size) * 0.3) if chamfer else 0, segments)


def prism(name, profile, width, mat="hull", chamfer=CHAMFER, segments=1):
    """A solid of `width` along x, from a side profile in (y, z)."""
    n = len(profile)
    verts = [(x, y, z) for x in (-width / 2, width / 2) for (y, z) in profile]
    faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
    faces += [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.validate()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    return _finish(_object(name, mesh, (0, 0, 0), mat), chamfer, segments)


def cyl(name, a, b, r, mat="hull", verts=24, smooth=True, chamfer=0.0):
    a, b = Vector(a), Vector(b)
    d = b - a
    pts = [(r * math.cos(i * math.tau / verts), r * math.sin(i * math.tau / verts), z * d.length / 2)
           for z in (-1, 1) for i in range(verts)]
    faces = [tuple(reversed(range(verts))), tuple(range(verts, 2 * verts))]
    faces += [(i, (i + 1) % verts, (i + 1) % verts + verts, i + verts) for i in range(verts)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(pts, [], faces)
    o = _object(name, mesh, (a + b) / 2, mat)
    o.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
    for poly in o.data.polygons:
        poly.use_smooth = smooth and poly.index > 1
    return _finish(o, chamfer, 1) if chamfer else o


def _closed(name, verts, faces, loc, mat, smooth):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.validate()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    for poly in mesh.polygons:
        poly.use_smooth = smooth
    return _object(name, mesh, loc, mat)


def _rings(rings, count):
    """Faces joining rings of `count` vertices each (a ring of one is a pole)."""
    verts, faces, starts = [], [], []
    for ring in rings:
        starts.append(len(verts))
        verts.extend(ring)
    for k in range(len(rings) - 1):
        a, b = starts[k], starts[k + 1]
        na, nb = len(rings[k]), len(rings[k + 1])
        for i in range(count):
            j = (i + 1) % count
            if na == 1:
                faces.append((a, b + j, b + i))
            elif nb == 1:
                faces.append((a + i, a + j, b))
            else:
                faces.append((a + i, a + j, b + j, b + i))
    return verts, faces


def lathe(name, origin, direction, profile, mat="hull", verts=32, smooth=True):
    """A solid of revolution about the axis from `origin` along `direction`:
    `profile` is (radius, distance along the axis) from the axis out and back
    to it, so the solid is closed."""
    rings = []
    for r, h in profile:
        if r == 0:
            rings.append([(0, 0, h)])
        else:
            rings.append([(r * math.cos(i * math.tau / verts), r * math.sin(i * math.tau / verts), h)
                          for i in range(verts)])
    o = _closed(name, *_rings(rings, verts), Vector(origin), mat, smooth)
    o.rotation_euler = Vector(direction).to_track_quat("Z", "Y").to_euler()
    return o


def _section(section):
    """A loft's section with its x offset, which is optional (0)."""
    return tuple(section) + (0.0,) * (7 - len(section))


def loft(name, sections, mat="grip", count=32, levels=2):
    """A sculpted solid lofted through cross-sections up `z` and smoothed by
    subdivision: a grip, a handle. Each section is (z, half width, half depth
    ahead (+y), half depth behind (-y), y offset, exponent[, x offset]), a
    superellipse (2 an ellipse, higher squarer) whose front and back halves
    may differ."""
    sections = [_section(x) for x in sections]
    rings = [[(sections[0][6], sections[0][4], sections[0][0])]]
    for z, w, front, back, dy, n, dx in sections:
        ring = []
        for i in range(count):
            c, s = math.cos(i * math.tau / count), math.sin(i * math.tau / count)
            x = w * math.copysign(abs(c) ** (2 / n), c)
            y = (front if s > 0 else back) * math.copysign(abs(s) ** (2 / n), s)
            ring.append((dx + x, dy + y, z))
        rings.append(ring)
    rings.append([(sections[-1][6], sections[-1][4], sections[-1][0])])
    o = _closed(name, *_rings(rings, count), (0, 0, 0), mat, True)
    sub = o.modifiers.new("sculpted", "SUBSURF")
    sub.levels = sub.render_levels = levels
    return o


def surface(sections, z):
    """A loft's cross-section at height `z`, interpolated between its
    sections: (half width, ahead, behind, y offset, exponent, x offset)."""
    sections = [_section(x) for x in sections]
    for lo, hi in zip(sections, sections[1:]):
        if lo[0] <= z <= hi[0]:
            t = (z - lo[0]) / (hi[0] - lo[0])
            return tuple(a + (b - a) * t for a, b in zip(lo[1:], hi[1:]))
    raise ValueError(f"z {z} outside the loft")


def on(sections, z, side, inset=0.15, along=0.0):
    """A point on a loft's surface at height `z` on one side (+x, -x, +y or
    -y), `along` it from the side's middle, sunk `inset` into it (the
    smoothing draws the surface in a little). Before the smoothing."""
    w, front, back, dy, n, dx = surface(sections, z)
    sign = 1 if side[0] == "+" else -1
    if side[1] == "x":
        t = min(0.95, abs(along) / (front if along > 0 else back))
        x = w * (1 - t ** n) ** (1 / n)
        return (dx + sign * (x - inset), dy + along, z)
    t = min(0.95, abs(along) / w)
    y = (front if sign > 0 else back) * (1 - t ** n) ** (1 / n)
    return (dx + along, dy + sign * (y - inset), z)


def curve(name, points, r, mat="rubber", smooth=True, resolution=4):
    data = bpy.data.curves.new(name, "CURVE")
    data.dimensions = "3D"
    data.bevel_depth = r
    data.bevel_resolution = resolution
    spline = data.splines.new("BEZIER" if smooth else "POLY")
    if smooth:
        spline.bezier_points.add(len(points) - 1)
        for p, co in zip(spline.bezier_points, points):
            p.co = co
            p.handle_left_type = p.handle_right_type = "AUTO"
    else:
        spline.points.add(len(points) - 1)
        for p, co in zip(spline.points, points):
            p.co = (*co, 1)
    return _object(name, data, (0, 0, 0), mat)


def quad(name, loc, w, h, mat, rot=None):
    """A flat face toward the pilot (`-y`), with its own 0..1 UVs."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([(-w / 2, 0, -h / 2), (w / 2, 0, -h / 2), (w / 2, 0, h / 2), (-w / 2, 0, h / 2)],
                     [], [(0, 1, 2, 3)])
    uv = mesh.uv_layers.new(name="screen")
    for loop, co in zip(uv.data, [(0, 0), (1, 0), (1, 1), (0, 1)]):
        loop.uv = co
    o = _object(name, mesh, loc, mat)
    if rot:
        o.rotation_euler = rot
    return o


def screw(x, y, z, r=0.55, facing=(0, -1, 0)):
    """A hex socket screw head, facing the pilot unless told otherwise."""
    p, f = Vector((x, y, z)), Vector(facing).normalized()
    head = cyl("screw head", p, p + f * 0.45, r, "steel", 6, False)
    cyl("screw socket", p + f * 0.4, p + f * 0.5, r * 0.45, "rubber", 6, False)
    return head


def screws(x, z, w, h, y=-0.2, inset=2.0, r=0.55):
    for sx in (-1, 1):
        for sz in (-1, 1):
            screw(x + sx * (w / 2 - inset), y, z + sz * (h / 2 - inset), r)


def seam(x0, z0, x1, z1, y, width=0.25):
    """A panel seam: a thin dark groove."""
    a, b = Vector((x0, y, z0)), Vector((x1, y, z1))
    d = b - a
    o = box("seam", (a + b) / 2, (width, 0.2, d.length), "rubber", 0)
    o.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
    return o


def channel(o, name):
    o["instrument"] = name
    return o


def placed(builder, loc, rot=(0, 0, 0), name=None, **kwargs):
    """Another piece built inside this one, about its own mounting point,
    moved to `loc` and turned by `rot` (degrees). `name` names the mount, for
    a part the runtime moves."""
    before = set(_group.objects)
    builder(**kwargs)
    mount = bpy.data.objects.new(name or f"mount {builder.__name__}", None)
    _group.objects.link(mount)
    mount.location = loc
    mount.rotation_euler = tuple(math.radians(a) for a in rot)
    for o in set(_group.objects) - before - {mount}:
        if o.parent is None:
            o.parent = mount
    return mount


def aimed(builder, loc, axis, **kwargs):
    """A part built standing up `+z` from its base, set on a surface at `loc`
    with its `+z` along `axis`: a switch on a curved grip."""
    mount = placed(builder, loc, **kwargs)
    mount.rotation_euler = Vector(axis).normalized().to_track_quat("Z", "Y").to_euler()
    return mount


def hat(r=0.8):
    """A four-way hat switch: a collar and a castle cap with four lobes."""
    lathe("hat collar", (0, 0, -0.5), (0, 0, 1), [(0, 0), (r * 1.5, 0), (r * 1.5, 0.8), (r * 1.25, 1.05), (0, 1.05)],
          "bezel", 20)
    lathe("hat cap", (0, 0, 0.5), (0, 0, 1), [(0, 0), (r, 0), (r * 1.05, 0.35), (r * 0.8, 0.6), (0, 0.6)], "steel", 16)
    for k in range(4):
        a = k * math.tau / 4
        box("hat lobe", (r * 0.72 * math.cos(a), r * 0.72 * math.sin(a), 1.12), (r * 0.55, r * 0.55, 0.3),
            "steel", 0.08, (0, 0, a))


def button(r=0.55, mat="guard"):
    """A push button sunk in a guard cup, so a glove cannot press it by
    accident."""
    lathe("button cup", (0, 0, -0.4), (0, 0, 1),
          [(0, 0), (r * 1.6, 0), (r * 1.6, 1.3), (r * 1.2, 1.3), (r * 1.2, 0.8), (0, 0.8)], "bezel", 20)
    lathe("button cap", (0, 0, 0.35), (0, 0, 1), [(0, 0), (r, 0), (r, 0.4), (r * 0.7, 0.55), (0, 0.55)], mat, 16)


def nub(r=0.55):
    """A thumb slew nub: a rubber dome on a short stem in a collar."""
    lathe("nub collar", (0, 0, -0.4), (0, 0, 1), [(0, 0), (r * 1.5, 0), (r * 1.5, 0.8), (0, 0.8)], "bezel", 20)
    lathe("nub", (0, 0, 0.35), (0, 0, 1), [(0, 0), (r * 0.5, 0), (r * 0.5, 0.35), (r, 0.5), (r * 0.9, 0.95),
                                            (r * 0.4, 1.1), (0, 1.12)], "rubber", 16)


def rocker_switch(length=2.4):
    """A three-position boat switch in a well."""
    box("boat well", (0, 0, 0.1), (1.6, length + 0.8, 1.0), "bezel", 0.2)
    boat = box("boat", (0, 0, 0.75), (1.0, length, 0.7), "steel", 0.25, segments=2)
    boat.rotation_euler = (math.radians(8), 0, 0)


def piece(name):
    def register(builder):
        PIECES.append((name, builder))
        return builder
    return register


# ------------------------------------------------------------------ the frame

@piece("canopy strut")
def canopy_strut():
    """A rib of the canopy frame: a box section bent along an arc, lightening
    holes, rivets, a cable loom clipped along its inner face."""
    arc = [(0, 0, 0), (0, -12, 40), (0, -30, 72), (0, -55, 92), (0, -85, 98)]
    for i, (a, b) in enumerate(zip(arc, arc[1:])):
        a, b = Vector(a), Vector(b)
        mid, d = (a + b) / 2, b - a
        rot = d.to_track_quat("Z", "Y").to_euler()
        inward = rot.to_matrix() @ Vector((0, -1, 0))
        box(f"strut section {i}", mid, (8, 5, d.length + 1.2), "hull", 0.5, rot)
        box(f"strut face {i}", mid + inward * 2.6, (6, 0.6, d.length - 2), "panel", 0.2, rot)
        for t in (0.3, 0.7):
            box(f"strut lightening hole {i}", a + d * t + inward * 2.95, (3.2, 0.3, 4.5), "rubber", 0.8, rot)
    curve("strut loom", [(3.2, 1, 4), (3.2, -10, 40), (3.2, -28, 70), (3.2, -53, 89), (3.2, -84, 95)], 0.9, "rubber")
    curve("strut loom 2", [(4.2, 1.5, 6), (4.2, -9, 41), (4.2, -27, 71), (4.2, -52, 90), (4.2, -83, 96)], 0.5, "hose_grey")
    for p in arc[1:4]:
        box("loom clamp", (3.6, p[1] + 2.6, p[2] - 1.5), (3.4, 2.6, 1.4), "steel", 0.2)


@piece("pull handle")
def pull_handle():
    """The ejection-style pull handle on a braided strap, hazard-banded."""
    curve("handle strap", [(0, 0, 0), (0, -1, -8), (0, -1.5, -15)], 0.7, "rubber")
    box("handle ferrule", (0, -1.5, -16), (2.2, 2.2, 2.5), "steel", 0.2)
    curve("handle grip", [(-5.5, -1.5, -17), (-5.5, -1.5, -23), (5.5, -1.5, -23), (5.5, -1.5, -17), (-5.5, -1.5, -17)],
          1.1, "hazard", smooth=False)
    for x in (-3.5, 0, 3.5):
        box("handle band", (x, -1.5, -23), (1.2, 2.6, 2.6), "rubber", 0.1)


@piece("bulkhead panel")
def bulkhead_panel():
    """A wall panel: a riveted skin, stiffeners, a vent and a cable run."""
    box("panel skin", (0, -1, 0), (60, 2, 40), "panel", 0.4)
    for x in (-20, 0, 20):
        seam(x, -19.5, x, 19.5, -2.05)
    for x in (-29, 29):
        box("panel stiffener", (x, -3, 0), (2, 3, 40), "hull", 0.3)
    for z in range(-17, 18, 5):
        for x in (-27.5, 27.5):
            cyl("rivet", (x, -4.4, z), (x, -4.9, z), 0.35, "steel", 8, True)
    box("vent frame", (10, -2.6, -6), (16, 1.4, 14), "hull", 0.3)
    for i in range(6):
        slat = box("vent slat", (10, -3.2, -11.5 + i * 2.2), (14, 0.5, 1.2), "rubber", 0.1)
        slat.rotation_euler = (math.radians(35), 0, 0)
    cyl("cable run", (-26, -3.5, 14), (26, -3.5, 14), 1.1, "rubber", 12)
    for x in (-18, 0, 18):
        box("run clip", (x, -3.5, 14), (1.4, 3, 3), "steel", 0.2)


# --------------------------------------------------------------- the console

@piece("console shell")
def console_shell(w=90):
    """The console's body: a kick panel, a lip, and the instrument face sloped
    toward the pilot, cut to the width `w` a layout chooses (90 on the sheet),
    with panel seams, screws and a loom under the lip."""
    profile = [(0, 0), (-24, 0), (-24, 18), (-29, 21), (-29, 23), (-12, 46), (0, 49)]
    prism("console body", profile, w, "hull", 0.5)
    face = box("console face plate", (0, -21.2, 34.8), (w - 6, 1.0, 27.5), "panel", 0.3)
    face.rotation_euler = (math.radians(-36.5), 0, 0)
    box("console lip rail", (0, -29.5, 22), (w + 1, 2.6, 2.6), "steel", 0.4)
    for x in (-w / 2 + 3, w / 2 - 3):
        box("console cheek rib", (x, -14, 24), (2, 26, 44), "hull", 0.3)
    slats = int((w - 20) // 9)
    for i in range(slats):
        x = -(slats - 1) * 4.5 + i * 9
        box("console kick panel", (x, -24.3, 9), (7.6, 0.6, 14), "panel", 0.2)
        screw(x - 3, -24.6, 15.2, 0.4)
        screw(x + 3, -24.6, 2.8, 0.4)
    curve("console loom", [(-w / 2 + 6, -26, 17), (-w / 4, -27, 16.4), (w / 4, -26.4, 16.8), (w / 2 - 6, -26, 17)],
          0.9, "rubber")


@piece("centre stack")
def centre_stack():
    """The central column: a status display hooded on top, annunciators, a
    row of guarded toggles."""
    box("stack body", (0, -9, 22), (26, 18, 44), "hull", 0.5)
    for z in (6, 30):
        seam(-12.5, z, 12.5, z, -18.05)
    box("stack hood", (0, -17.5, 43), (24, 6, 1.2), "hull", 0.3)
    box("stack bezel", (0, -18.4, 36), (22, 1.2, 12), "bezel", 0.25)
    quad("SCREEN_stack", (0, -19.1, 36), 18, 9, textured_glow("screen status", image("status", display_content("status", 360, 180, 1)), 1.2))
    # Each lamp authored lit, the runtime setting its level and colour (the
    # plan's step 5: the lance's orders).
    for i in range(4):
        x = -7.5 + i * 5
        box(f"stack annunciator housing {i}", (x, -18.5, 26), (4.4, 1, 3.4), "bezel", 0.15)
        lit = True
        lens = quad(f"stack annunciator {i}", (x, -19.05, 26), 3.8, 2.8,
                    textured_glow(f"stack legend {i}",
                                  image(f"stack legend {i}", legend(np.array([0.9, 0.85, 0.7]) if lit else np.array([0.08, 0.08, 0.08]),
                                                                  np.array([0.02, 0.5, 0.12]) if lit and i == 0 else (np.array([0.6, 0.3, 0.05]) if lit else np.array([0.05, 0.05, 0.045])),
                                                                  w=256, h=188, seed=i)), 2.0 if lit else 0.3))
        channel(lens, f"stack_{i}")
    for i in range(5):
        x = -9 + i * 4.5
        box("toggle collar", (x, -18.6, 17), (3, 1, 3), "steel", 0.2)
        cyl("toggle bat", (x, -19, 17), (x, -23.5, 18.8), 0.45, "steel", 10, True)
        box("toggle guard", (x, -20.5, 14.6), (3.6, 4, 0.8), "guard", 0.15)


# ---------------------------------------------------------------- the displays

def display(name, w, h, kind, seed):
    """A multifunction display: a deep housing, a hood, a recessed screen
    behind glass, soft keys with backlit legends, screws, a label strip."""
    # Back to front: the housing (its face at -7), the screen, its glass,
    # then the bezel's frame round them, the soft keys and the screws.
    box(f"{name} housing", (0, -3.5, 0), (w + 11, 7, h + 11), "hull", 0.6)
    box(f"{name} hood", (0, -9.5, h / 2 + 5), (w + 11, 7, 1.2), "hull", 0.3)
    screen = quad(f"SCREEN_{name}", (0, -7.05, 0), w, h,
                  textured_glow(f"screen {name}", image(f"screen {name}", display_content(kind, seed=seed)), 1.4))
    channel(screen, name)
    quad(f"{name} glass", (0, -7.4, 0), w + 1.4, h + 1.4, glass())
    rim = 3.5  # the bezel's width either side of the screen
    for x, z, bw, bh in ((0, (h + rim) / 2, w + 2 * rim, rim), (0, -(h + rim) / 2, w + 2 * rim, rim),
                         ((w + rim) / 2, 0, rim, h), (-(w + rim) / 2, 0, rim, h)):
        box(f"{name} bezel", (x, -7.6, z), (bw, 1.2, bh), "bezel", 0.25)
    rows = max(2, int(h // 6))
    for side in (-1, 1):
        for i in range(rows):
            z = -h / 2 + (i + 0.5) * h / rows
            x = side * (w / 2 + rim / 2)  # on the bezel, not beside it (the owner, 2026-09-28)
            box(f"{name} soft key", (x, -8.6, z), (2.6, 1.2, 3.0), "rubber", 0.2)
            quad(f"{name} key legend", (x, -9.25, z + 0.6), 1.6, 0.35, glow("green", 1.5))
    screws(0, 0, w + 7, h + 7, -8.2, 1.4, 0.5)
    box(f"{name} label strip", (0, -8.3, -h / 2 - 4.4), (w * 0.5, 0.4, 1.4), "hazard", 0.1)


@piece("display small")
def display_small():
    display("display_small", 14, 11, "status", 11)


@piece("display medium")
def display_medium():
    display("display_medium", 22, 17, "radar", 12)


@piece("display large")
def display_large():
    display("display_large", 32, 24, "damage", 13)


def _grown(outline, d):
    """A convex outline in (x, z), counter-clockwise, each edge moved `d`
    outward (one distance, or one an edge, the first the edge from the first
    corner) and the corners where the moved edges meet."""
    n = len(outline)
    each = list(d) if isinstance(d, (list, tuple)) else [d] * n
    lines = []
    for k in range(n):
        (x0, z0), (x1, z1) = outline[k], outline[(k + 1) % n]
        length = math.hypot(x1 - x0, z1 - z0)
        nx, nz = (z1 - z0) / length, -(x1 - x0) / length
        lines.append(((x0 + nx * each[k], z0 + nz * each[k]), (x1 - x0, z1 - z0)))
    out = []
    for k in range(n):
        (px, pz), (dx, dz) = lines[k - 1]
        (qx, qz), (ex, ez) = lines[k]
        t = ((qx - px) * ez - (qz - pz) * ex) / (dx * ez - dz * ex)
        out.append((px + dx * t, pz + dz * t))
    return out


def slab(name, outline, y0, y1, mat="hull", chamfer=CHAMFER):
    """A solid from an outline in (x, z), counter-clockwise seen from the
    pilot, between `y0` (its back) and `y1` (its face, toward the pilot)."""
    n = len(outline)
    verts = [(x, y, z) for y in (y0, y1) for (x, z) in outline]
    faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
    faces += [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.validate()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    return _finish(_object(name, mesh, (0, 0, 0), mat), chamfer, 1)


def shaped_screen(name, y, top, bottom, h, mat, warp="perspective", cells=12):
    """**A screen in an isosceles trapezoid**, `top` and `bottom` wide and
    `h` high, toward the pilot (`-y`), its own 0..1 UVs laid over it so the
    picture's four corners are the screen's four (the owner, 2026-11-23, of
    the Panther's overhead display: "perspective-shaped to the four
    corners"). `perspective` is the picture as a rectangle seen leaning: its
    rows crowd toward the narrow edge as its columns do, straight lines stay
    straight. `even` keeps the rows evenly spaced and narrows each row
    alone. A grid of `cells` each way, since a face's own UVs run evenly
    across it: across one cell the difference is under a texel."""
    def at(u, v):
        if warp == "even":
            return (u - 0.5) * (bottom + (top - bottom) * v), -h / 2 + h * v
        w = 1 / ((1 - v) / bottom + v / top)
        return (u - 0.5) * w, -h / 2 + h * (v / top) * w

    n = cells + 1
    uvs = [(i / cells, j / cells) for j in range(n) for i in range(n)]
    verts = [(x, 0, z) for x, z in (at(u, v) for u, v in uvs)]
    faces = [(j * n + i, j * n + i + 1, (j + 1) * n + i + 1, (j + 1) * n + i) for j in range(cells) for i in range(cells)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    layer = mesh.uv_layers.new(name="screen")
    for loop in mesh.loops:
        layer.data[loop.index].uv = uvs[loop.vertex_index]
    return _object(name, mesh, (0, y, 0), mat)


@piece("display trapezoid")
def display_trapezoid(top=40.0, bottom=24.0, height=22.0, depth=7.0, kind="radar", warp="perspective", seed=14,
                      side_rim=3.5, side_margin=2.0, key=2.6, rim=3.5, margin=5.5, hood=True, name="display_trapezoid",
                      channel_name="display_large"):
    """**A multifunction display in an isosceles trapezoid**, wider at its
    top (the owner, 2026-11-23, for the Panther's overhead display: the brow
    over a chevron visor narrows downward, and a rectangle's lower corners
    stood out of it over the glass). `top`, `bottom` and `height` are its
    screen's; the kit's display otherwise: a housing `depth` deep behind the
    screen (deeper where it hangs off a leaning wall, its back sunk in), a
    hood, the screen behind glass, a bezel with soft keys down its leaning
    sides, screws, a label strip. The screen's picture is laid to its four
    corners (`shaped_screen`, `warp`). **Its sides slimmed** (the owner,
    2026-11-23: "smaller buttons, less other metal beyond the sides of the
    actual screen", for a wider screen in the same brow): `side_rim` the
    bezel's width down each leaning side (3.5 as its head and foot unless
    named), `side_margin` the housing past it there (2.0), `key` the soft
    keys' width (2.6). **Its head and foot too** (`display slim`, below):
    `rim` the bezel's width there (3.5), `margin` the housing past the
    screen there (5.5; the label strip under it only with 5 or more), `hood`
    whether it has one. Its channel is the kit's large display's
    (`channel_name`): the runtime finds a centre display by it
    (`vr_map_mfd::CHANNEL`)."""
    h = height
    face = -depth
    outline = [(-bottom / 2, -h / 2), (bottom / 2, -h / 2), (top / 2, h / 2), (-top / 2, h / 2)]
    # Each edge's own distance: the foot, the right side, the head, the left.
    edges = lambda foot_head, side: [foot_head, side, foot_head, side]
    housing = _grown(outline, edges(margin, side_rim + side_margin))
    slab(f"{name} housing", housing, 0, face, "hull", min(0.6, margin * 0.3))
    if hood:
        box(f"{name} hood", (0, face - 2.5, h / 2 + 5), (housing[2][0] - housing[3][0], 7, 1.2), "hull", 0.3)
    screen = shaped_screen(f"SCREEN_{name}", face - 0.05, top, bottom, h,
                           textured_glow(f"screen {name}", image(f"screen {name}", display_content(kind, seed=seed)), 1.4),
                           warp)
    channel(screen, channel_name)
    glass_outline = _grown(outline, min(0.7, rim * 0.4, side_rim * 0.4))
    pane = bpy.data.meshes.new(f"{name} glass")
    pane.from_pydata([(x, 0, z) for x, z in glass_outline], [], [(0, 1, 2, 3)])
    _object(f"{name} glass", pane, (0, face - 0.4, 0), glass())
    # The bezel's four bars, mitred at the corners, between the screen's
    # outline and the same grown by its width.
    outer = _grown(outline, edges(rim, side_rim))
    for k in range(4):
        j = (k + 1) % 4
        slab(f"{name} bezel", [outer[k], outer[j], outline[j], outline[k]], face, face - 1.2, "bezel",
             min(0.25, rim * 0.15, side_rim * 0.15))
    # The soft keys down the leaning sides, on the bezel, turned to it; their
    # legends level, as a legend reads (and as the game's glow card wants: a
    # card is the rectangle its faces cover along the piece's own level and
    # upright, so a leaning dash's was a fat blob, the first in-game still).
    lean = math.atan2((top - bottom) / 2, h)
    rows = max(2, int(h // 6))
    for side in (-1, 1):
        for i in range(rows):
            z = -h / 2 + (i + 0.5) * h / rows
            half = (bottom + (top - bottom) * (z + h / 2) / h) / 2
            x = side * (half + side_rim / 2 / math.cos(lean))
            box(f"{name} soft key", (x, face - 1.6, z), (key, 1.2, 3.0), "rubber", 0.2, (0, side * lean, 0))
            quad(f"{name} key legend", (x + side * 0.6 * math.sin(lean), face - 2.25, z + 0.6 * math.cos(lean)),
                 1.6 * key / 2.6, 0.35, glow("green", 1.5))
    for x, z in _grown(outline, edges(2.1 * rim / 3.5, 2.1 * side_rim / 3.5)):
        screw(x, face - 1.2, z, min(0.5, rim * 0.2))
    if margin >= 5:
        box(f"{name} label strip", (0, face - 1.3, -h / 2 - 4.4), (bottom * 0.5, 0.4, 1.4), "hazard", 0.1)


@piece("display slim")
def display_slim(width=14.0, height=11.0, depth=7.0, kind="status", seed=15):
    """**A small display with a slim surround and no hood** (the Panther's
    target and own-state displays; the owner, 2026-11-24: "The own-status
    MFD and Target MFDs should be visible" looking level, "without
    obstructing any of the view out of the window"): the wall under its
    chevron's foot shows about 14 degrees of height in the level view, so a
    display there has its screen close under its own head, the frame of the
    window over it standing for a hood. The kit's small display's screen
    (14 by 11) and channel; a bezel 1.2 at its head and foot and 1.6 down
    its sides with small soft keys, 0.4 and 1.0 of housing past them."""
    display_trapezoid(top=width, bottom=width, height=height, depth=depth, kind=kind, seed=seed, side_rim=1.6,
                      side_margin=1.0, key=1.2, rim=1.2, margin=1.6, hood=False, name="display_slim",
                      channel_name="display_small")


# ------------------------------------------------------------------ gauges

@piece("digital gauge")
def digital_gauge():
    """A digital readout in a round window (the owner, 2026-09-28: the needle
    dial was the one piece out of place): an arc of lit segments, the value
    against its range from green to a red band, round a seven-segment number
    and its unit, behind glass, in a square housing screwed to the panel.
    The arc's segments are channels, as the bar gauge's are; the number is a
    screen the runtime writes."""
    box("gauge housing", (0, -2, 0), (17, 4, 17), "hull", 0.5)
    # The bezel: a raised ring round a recessed well, its floor at -4.9.
    lathe("gauge bezel", (0, -4, 0), (0, -1, 0),
          [(0, 0), (7.6, 0), (7.6, 0.8), (7.2, 1.35), (6.4, 1.35), (6.2, 0.9), (0, 0.9)], "bezel", 48)
    # Every segment authored lit, the runtime setting how many are (the
    # plan's step 5).
    segments, lit = 27, 27
    for i in range(segments):
        a = math.radians(-135 + (i + 0.5) * 270 / segments)
        colour = "segment " + ("green" if i < 18 else ("amber" if i < 23 else "red"))
        seg = quad(f"gauge arc {i}", (5.2 * math.sin(a), -5.0, 5.2 * math.cos(a)), 0.6, 1.1,
                   glow(colour, 1.1 if i < lit else 0.05, 0.02), (0, a, 0))
        channel(seg, f"gauge_arc_{i}")
    for i in range(0, segments + 1, 3):
        a = math.radians(-135 + i * 270 / segments)
        quad("gauge tick", (6.0 * math.sin(a), -5.0, 6.0 * math.cos(a)), 0.16, 0.5 if i % 9 else 0.8,
             glow("white", 0.7), (0, a, 0))
    # The well's floor and the number's screen are one dark face, so the
    # screen's edge does not show.
    face = ((0.016, 0.017, 0.018), 0.42)
    cyl("gauge face", (0, -4.9, 0), (0, -4.92, 0), 6.25,
        textured_glow("gauge face", image("gauge face", _canvas(4, 4)), 0, *face), 48, False)
    screen = quad("SCREEN_gauge", (0, -4.95, -0.4), 7.2, 4.8,
                  textured_glow("screen gauge", image("gauge readout", readout_content()), 1.3, *face))
    channel(screen, "gauge")
    cyl("gauge glass", (0, -5.25, 0), (0, -5.3, 0), 6.3, glass(), 48, False)
    screws(0, 0, 17, 17, -4.1, 1.4, 0.45)


@piece("bar gauge")
def bar_gauge():
    """A vertical bar gauge: a slot of segments behind a smoked window, a
    scale beside it."""
    box("bar gauge body", (0, -2, 0), (9, 4, 32), "hull", 0.4)
    box("bar gauge well", (0, -4.1, 0), (4.4, 0.4, 27), "rubber", 0.1)
    for i in range(14):
        colour = "green" if i < 8 else ("amber" if i < 11 else "red")
        seg = quad(f"bar segment {i}", (0, -4.35, -12.4 + i * 1.9), 3.4, 1.4, glow(colour, 2.2 if i < 9 else 0.25))
        channel(seg, f"bar_{i}")
    for i in range(8):
        quad("bar scale", (2.9, -4.1, -12 + i * 3.6), 0.9, 0.2, glow("white", 0.6))
    quad("bar window", (0, -4.6, 0), 4.6, 27.4, glass())
    screws(0, 0, 9, 32, -4.1, 1.3, 0.4)


# ------------------------------------------------------------ lamps and keys

@piece("annunciator panel")
def annunciator_panel():
    """The warning panel: two rows of legend lenses, every one authored lit,
    the runtime setting each one's level and colour (the plan's step 5)."""
    box("annunciator plate", (0, -1, 0), (40, 2, 13), "panel", 0.3)
    amber = ("amber", np.array([0.6, 0.32, 0.04]))
    lit = {i: amber for i in range(8)}
    lit.update({3: ("red", np.array([0.55, 0.05, 0.03])), 5: ("green", np.array([0.05, 0.45, 0.12]))})
    for row in range(2):
        for col in range(4):
            i = row * 4 + col
            x, z = -14.4 + col * 9.6, 3 - row * 6
            box(f"annunciator cell {i}", (x, -2.3, z), (9, 0.8, 5.6), "bezel", 0.15)
            on = lit.get(i)
            back = on[1] if on else np.array([0.035, 0.035, 0.032])
            text = np.array([0.95, 0.9, 0.75]) if on else np.array([0.12, 0.12, 0.11])
            lens = quad(f"annunciator lens {i}", (x, -2.75, z), 8.2, 4.8,
                        textured_glow(f"annunciator {i}", image(f"annunciator {i}", legend(text, back, w=256, h=150, seed=10 + i)),
                                      2.2 if on else 0.15))
            channel(lens, f"annunciator_{i}")
    screws(0, 0, 40, 13, -2.1, 1.2, 0.4)


@piece("function keys")
def function_keys():
    """Square function keys in two rows, dark caps each with a backlit
    legend; the two warning keys under red. **Each legend its own channel**
    (`fkey_<row><key>`), so the runtime can dim, flicker or kill one as the
    Mech is hurt (the owner, 2026-10-02)."""
    box("key plate", (0, -1, 0), (32, 2, 15), "panel", 0.3)
    for row in range(2):
        for i in range(5):
            x, z = -11.6 + i * 5.8, -3.2 + row * 6.4
            warn = (row, i) in ((1, 0), (1, 4))
            box(f"key well {row}{i}", (x, -2.1, z), (5, 0.6, 5), "rubber", 0.1)
            box(f"key cap {row}{i}", (x, -3.0, z), (4.2, 1.8, 4.2), "guard" if warn else "rubber", 0.35, segments=2)
            legend = quad(f"key legend {row}{i}", (x, -3.95, z + 0.6), 2.6, 0.5, glow("red" if warn else "amber", 1.6))
            channel(legend, f"fkey_{row}{i}")
    screws(0, 0, 32, 15, -2.1, 1.2, 0.4)


@piece("guarded switches")
def guarded_switches():
    """Arming switches: steel toggles under hinged red guards, a hazard band
    and a placard strip."""
    box("switch plate", (0, -1, 0), (34, 2, 14), "panel", 0.3)
    box("switch hazard band", (0, -2.05, -5), (34, 0.2, 2.4), "hazard", 0)
    for k in range(9):
        box("hazard stripe", (-15 + k * 3.8, -2.2, -5), (1.2, 0.2, 2.6), "rubber", 0, (0, math.radians(35), 0))
    for i in range(4):
        x = -12 + i * 8
        box(f"switch collar {i}", (x, -2.4, 1), (3, 1, 3), "steel", 0.2)
        cyl(f"switch bat {i}", (x, -2.6, 1), (x, -7, 2.6), 0.5, "steel", 10, True)
        guard = box(f"switch guard {i}", (x, -4.8, 1), (5.2, 5, 7), "guard", 0.3, segments=2)
        guard.rotation_euler = (math.radians(-10), 0, 0)
        cyl(f"guard hinge {i}", (x - 2.6, -2.5, -2.2), (x + 2.6, -2.5, -2.2), 0.5, "steel", 10)
    screws(0, 0, 34, 14, -2.1, 1.3, 0.4)


@piece("rocker bank")
def rocker_bank():
    box("rocker plate", (0, -1, 0), (28, 2, 11), "panel", 0.3)
    for i in range(5):
        x = -10.4 + i * 5.2
        box(f"rocker well {i}", (x, -2.1, 0), (4.2, 0.6, 7.4), "rubber", 0.1)
        r = box(f"rocker {i}", (x, -2.9, 0), (3.4, 1.8, 6.4), "bezel", 0.4, segments=2)
        r.rotation_euler = (math.radians(10 if i % 2 else -10), 0, 0)
        quad(f"rocker legend {i}", (x, -3.9, 2.0 if i % 2 else -2.0), 2.0, 0.4, glow("white", 0.8))


@piece("keypad")
def keypad():
    """The data-entry keypad: a scratchpad display, dark keys with backlit
    legends, two lit function keys."""
    box("keypad body", (0, -2.2, 0), (25, 4.4, 28), "hull", 0.5)
    box("keypad bezel", (0, -4.5, 8.5), (21, 0.6, 7.5), "bezel", 0.2)
    quad("SCREEN_keypad", (0, -4.85, 8.5), 18, 5.5, textured_glow("screen keypad", image("keypad", display_content("keypad", 360, 110, 3)), 1.2))
    quad("keypad glass", (0, -5.1, 8.5), 19, 6.5, glass())
    for row in range(4):
        for col in range(5):
            x, z = -8.8 + col * 4.4, 1.5 - row * 4.1
            lit = (row, col) in ((0, 4), (3, 4))
            box(f"key {row}{col}", (x, -5.0, z), (3.5, 1.4, 3.3), "rubber", 0.3, segments=2)
            leg = quad(f"key legend {row}{col}", (x, -5.75, z), 1.4 if not lit else 2.4, 1.0,
                       glow("green" if lit else "white", 2.5 if lit else 0.6))
            if lit:
                channel(leg, f"key_{row}{col}")
    screws(0, 0, 25, 28, -4.4, 1.3, 0.45)


# -------------------------------------------------------------- the controls

def strap(name, points, facing, width=3.6, thick=0.35, mat="webbing", steps=6):
    """A flat strap of webbing through `points` (smoothed), its face toward
    `facing`: one vector, or one per point, blended along the strap (a strap
    down a seat's back faces forward, across its cushion faces up)."""
    pts = [Vector(p) for p in points]
    faces_to = [Vector(facing)] * len(pts) if len(facing) == 3 and not hasattr(facing[0], "__len__") \
        else [Vector(f) for f in facing]
    ext = [pts[0] * 2 - pts[1]] + pts + [pts[-1] * 2 - pts[-2]]
    samples = []
    for i in range(len(pts) - 1):
        p0, p1, p2, p3 = ext[i:i + 4]
        for k in range(steps):
            t = k / steps
            c = 0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t
                       + (-p0 + 3 * p1 - 3 * p2 + p3) * t ** 3)
            samples.append((c, faces_to[i].lerp(faces_to[i + 1], t)))
    samples.append((pts[-1], faces_to[-1]))
    verts = []
    for i, (c, f) in enumerate(samples):
        t = (samples[min(i + 1, len(samples) - 1)][0] - samples[max(i - 1, 0)][0]).normalized()
        s = t.cross(f.normalized()).normalized()
        n = s.cross(t).normalized()
        for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            verts.append(tuple(c + s * a * width / 2 + n * b * thick / 2))
    faces = [(i * 4 + k, i * 4 + (k + 1) % 4, i * 4 + (k + 1) % 4 + 4, i * 4 + k + 4)
             for i in range(len(samples) - 1) for k in range(4)]
    last = (len(samples) - 1) * 4
    faces += [(3, 2, 1, 0), (last, last + 1, last + 2, last + 3)]
    return _closed(name, verts, faces, (0, 0, 0), mat, False)


def rotary_buckle():
    """A harness's rotary quick-release: a steel disc, the tongues' slots
    round it, a red twist knob."""
    lathe("buckle body", (0, 0, 0), (0, 0, 1), [(0, 0), (3.3, 0), (3.3, 1.0), (2.9, 1.35), (0, 1.35)], "steel", 32)
    for k in range(4):
        a = math.radians(45 + k * 90)
        box("buckle tongue", (3.9 * math.cos(a), 3.9 * math.sin(a), 0.5), (2.4, 2.8, 0.5), "steel", 0.15,
            (0, 0, a + math.pi / 2))
    lathe("buckle knob", (0, 0, 1.2), (0, 0, 1), [(0, 0), (1.9, 0), (1.9, 0.7), (1.5, 1.05), (0, 1.05)], "guard", 24)
    box("buckle knob grip", (0, 0, 2.3), (3.2, 0.7, 0.35), "guard", 0.1)


def lever_knob(length=8.0):
    """A seat lever: a flat steel arm with a rubber knob, pointing along +z."""
    box("lever arm", (0, 0, length / 2), (0.6, 1.4, length), "steel", 0.2)
    lathe("lever knob", (0, 0, length - 0.5), (0, 0, 1),
          [(0, 0), (1.1, 0), (1.3, 0.8), (1.2, 2.2), (0.8, 2.6), (0, 2.7)], "rubber", 16)


def firing_loop(w=10.0, h=4.0):
    """A firing handle: a hazard-banded loop standing up +z."""
    curve("firing loop", [(-w / 2, 0, 0), (-w / 2, 0, h), (w / 2, 0, h), (w / 2, 0, 0)], 0.8, "hazard",
          smooth=False)
    for x in (-w / 4, 0, w / 4):
        box("loop band", (x, 0, h), (0.9, 1.9, 1.9), "rubber", 0.1)
    for x in (-w / 2, w / 2):
        box("loop socket", (x, 0, 0), (2.0, 2.0, 1.4), "steel", 0.2)


SEAT_BACK_TILT = 13          # degrees the back leans back from upright
SEAT_BACK_HINGE = (0, 2, 13)  # where it meets the pan, in the seat's frame


def seat_back():
    """The seat's back, upright about its hinge (tilted when placed): two
    rails, a shell, pleated cushions with side bolsters and a lumbar roll, a
    headbox with a padded headrest and the harness's slots, a firing loop on
    top. The cushions face -y."""
    for side in (-1, 1):
        box("back rail", (side * 21.5, 3.5, 32), (3.4, 4.2, 64), "hull", 0.45)
        for z in (8, 32, 56):
            cyl("rail roller", (side * 23.2, 4.5, z), (side * 24.6, 4.5, z), 1.3, "steel", 16, chamfer=0.15)
        bolster = loft("back bolster", [(0, 3.0, 0.5, 3.0, 0, 3.5), (6, 3.8, 0.5, 4.8, 0, 3.5),
                                        (30, 3.8, 0.5, 5.0, 0, 3.5), (42, 3.2, 0.5, 4.0, 0, 3.5)], "seat")
        bolster.location = (side * 16, 3.6, 3)
        bolster.rotation_euler = (0, 0, math.radians(-side * 12))
    box("back shell", (0, 5.2, 30), (40, 2.4, 58), "hull", 0.5)
    for i in range(4):
        pleat = loft("back pleat", [(0, 2.3, 0.4, 1.8, 0, 4), (3, 2.7, 0.4, 2.5, 0, 4), (38, 2.7, 0.4, 2.5, 0, 4),
                                    (41, 2.3, 0.4, 1.8, 0, 4)], "seat", 24)
        pleat.location = (-8.1 + i * 5.4, 3.6, 4)
    lumbar = loft("lumbar roll", [(-11.5, 2.4, 0.5, 2.0, 0, 3), (-9.5, 3.0, 0.5, 3.2, 0, 3),
                                  (9.5, 3.0, 0.5, 3.2, 0, 3), (11.5, 2.4, 0.5, 2.0, 0, 3)], "seat")
    lumbar.location = (0, 3.2, 13)
    lumbar.rotation_euler = (0, math.radians(90), 0)
    # The headbox: the harness's slots under the headrest.
    box("headbox", (0, 5, 55), (32, 11, 16), "hull", 0.6)
    seam(-15.5, 51, 15.5, 51, -0.55)
    for x in (-6, 6):
        box("harness slot", (x, -0.6, 48.5), (5.0, 0.4, 1.3), "rubber", 0.1)
    pad = loft("headrest", [(0, 8.5, 0.5, 2.0, 0, 4), (2, 9.5, 0.5, 3.0, 0, 4), (8, 9.5, 0.5, 3.0, 0, 4),
                            (10, 8.5, 0.5, 2.0, 0, 4)], "seat")
    pad.location = (0, -0.2, 51.5)
    for side in (-1, 1):
        wing = loft("head wing", [(0, 1.8, 0.5, 3.4, 0, 3), (10, 1.8, 0.5, 4.2, 0, 3)], "seat")
        wing.location = (side * 12.5, -0.2, 51.5)
        wing.rotation_euler = (0, 0, math.radians(-side * 15))
        screws(side * 13.5, 58.5, 4, 5, -0.55, 1.2, 0.45)
    placed(firing_loop, (0, 5, 63))


def to_seat(p):
    """A point of the back's frame in the seat's frame."""
    turn = Matrix.Rotation(math.radians(-SEAT_BACK_TILT), 4, "X")
    return tuple(Matrix.Translation(SEAT_BACK_HINGE) @ turn @ Vector(p))


@piece("seat")
def seat():
    """The command couch, built as an ejection seat is (the owner,
    2026-09-28: the seat wanted more attention): a bucket of side plates
    with lightening holes on a survival-kit pan, pleated cushions between
    thigh bolsters, the back (`seat_back`) leaning back on a recline ram,
    padded armrests on brackets, a five-point harness in flat webbing lying
    on the empty seat to a rotary buckle, a firing handle between the knees,
    levers, an oxygen umbilical, on a carriage and rails. The seat faces -y."""
    for x in (-15, 15):
        box("seat rail", (x, -21, 0.9), (3.2, 58, 1.8), "steel", 0.3)
        for y in (-49, 7):
            box("rail stop", (x, y, 2.2), (4.2, 1.6, 1.4), "hull", 0.2)
        box("seat carriage", (x, -22, 3.0), (5.2, 20, 2.6), "hull", 0.4)
    box("seat pedestal", (0, -22, 5.6), (28, 22, 3.2), "hull", 0.5)
    box("seat pan", (0, -22, 10), (46, 44, 6), "hull", 0.6)
    seam(-22.5, 8.5, 22.5, 8.5, -44.05)
    for x in (-12, 12):
        box("pan latch", (x, -44.4, 10.4), (4, 1.2, 2.2), "steel", 0.25)
        screw(x, -45.0, 10.4, 0.4)
    # The recline ram, from the pedestal to the back.
    cyl("recline ram", (0, 0, 6), (0, 6.5, 22), 1.6, "hull", 16, chamfer=0.2)
    cyl("recline rod", (0, 6.5, 22), to_seat((0, 6.4, 20)), 0.7, "steel", 12)
    for side in (-1, 1):
        plate = prism("seat side plate", [(-44, 7), (-44, 18), (-39, 21), (-20, 22), (-6, 25), (1, 29), (4, 29),
                                          (4, 7)], 2.2, "hull", 0.4)
        plate.location.x = side * 24.1
        for y, z in ((-31, 14.5), (-17, 15.5)):
            box("lightening hole", (side * 25.25, y, z), (0.4, 9, 4.2), "rubber", 1.4, segments=2)
        for y in (-41, -24, -8, 1):
            screw(side * 25.2, y, 9.0, 0.45, (side, 0, 0))
        thigh = loft("thigh bolster", [(0, 4.2, 20, 20, 0, 4), (2.6, 4.8, 20.6, 20.6, 0, 4),
                                       (5.2, 3.8, 19.6, 19.8, 0, 3.5)], "seat")
        thigh.location = (side * 15.5, -22, 13)
        thigh.rotation_euler = (0, math.radians(-side * 6), 0)
        # An armrest on a bracket from the side plate, padded.
        box("armrest bracket", (side * 25.9, -7, 20.5), (1.4, 3.2, 10), "steel", 0.3)
        cyl("armrest hinge", (side * 25.6, -7, 24.2), (side * 27.6, -7, 24.2), 0.9, "steel", 12)
        rest = loft("armrest", [(0, 2.6, 1.2, 1.8, 0, 3.5), (2, 3.0, 1.4, 2.2, 0, 3.5), (22, 3.0, 1.4, 2.2, 0, 3.5),
                                (24, 2.6, 1.2, 1.8, 0, 3.5)], "seat")
        rest.location = (side * 28.0, -28, 26.6)
        rest.rotation_euler = (math.radians(-90), 0, 0)
        box("armrest base", (side * 28.0, -16, 25.0), (4.6, 24, 1.2), "hull", 0.3)
    for i in range(4):
        pleat = loft("seat pleat", [(0, 2.2, 18.6, 18.6, 0, 4), (1.6, 2.6, 19.4, 19.2, 0, 4),
                                    (3.2, 2.1, 18.8, 18.6, 0, 3.5)], "seat", 24)
        pleat.location = (-8.1 + i * 5.4, -22, 13)
    # Levers on the plates: height on the right, recline on the left; the
    # oxygen umbilical coiled from its connector on the left.
    placed(lever_knob, (25.6, -38, 12), (0, 0, 0))
    mount = placed(lever_knob, (-25.6, -6, 13), (0, 0, 0), length=6.0)
    mount.rotation_euler = (math.radians(-35), 0, 0)
    box("umbilical connector", (-25.8, -14, 11), (1.6, 4, 3), "steel", 0.3)
    coil = [(-26.8, -14, 11)] + [(-28.8 - 1.4 * math.cos(a), -14 + 1.4 * math.sin(a) - 0.5 * k, 8.5 - 0.6 * k)
                                 for k, a in enumerate(np.linspace(0, 3 * math.tau, 10))]
    curve("umbilical", coil + [(-28.5, -20, 2.5)], 0.7, "hose_grey")
    placed(firing_loop, (0, -44.6, 13.0), (0, 0, 0), w=9.0, h=3.4)
    quad("seat placard", (25.32, -4, 17.5), 7, 2.2, printed("placard", image("placard", placard_texture())),
         (0, 0, math.radians(90)))
    placed(seat_back, SEAT_BACK_HINGE, (-SEAT_BACK_TILT, 0, 0))
    # The harness, lying on the empty seat: shoulder straps from the slots
    # down the back cushion and onto the seat, lap belts from the plates,
    # the crotch strap from the pan's front, all to the buckle.
    buckle = Vector((0, -18, 16.6))
    placed(rotary_buckle, buckle, (0, 0, 0))
    for side in (-1, 1):
        down = [to_seat((side * 6, -0.2, 48.5)), to_seat((side * 5.6, 0.8, 38)), to_seat((side * 5.2, 0.6, 24)),
                to_seat((side * 4.8, -0.4, 13)), to_seat((side * 4.4, 0.6, 5)), (side * 3.6, -4, 16.9),
                (side * 2.8, -12, 16.8)]
        back_face = tuple(Matrix.Rotation(math.radians(-SEAT_BACK_TILT), 3, "X") @ Vector((0, -1, 0)))
        strap("shoulder strap", down + [tuple(buckle + Vector((side * 2.2, 2.6, 0.4)))],
              [back_face] * 5 + [(0, -0.5, 1), (0, 0, 1), (0, 0, 1)])
        strap("lap belt", [(side * 23.2, -6, 16.5), (side * 19.5, -9.5, 18.4), (side * 15.5, -12.5, 18.9),
                           (side * 11.5, -15, 17.2),
                           tuple(buckle + Vector((side * 3.2, 0.8, 0.4)))], (0, 0, 1))
        box("belt adjuster", (side * 17.5, -11, 19.1), (2.6, 4.4, 0.8), "steel", 0.2, (0, 0, math.radians(side * 30)))
    strap("crotch strap", [(0, -43.5, 13.5), (0, -41.5, 16.3), (0, -30, 16.7), tuple(buckle + Vector((0, -3.2, 0.4)))],
          (0, 0.3, 1))


# The designed grips (the owner's Meshy models, 2026-09-28, the owner's
# route for complex pieces): where each is cut from what it came with, in
# the model's own units once stood up (+z), and how it is scaled and turned
# into the kit's frame (the pilot at -y). The stick is cut mid-shaft, below
# its collar (the shaft is a bare cylinder there, -0.69 to -0.62); the
# throttle just under its grip, through the lever's arm (its base's top is
# at -0.26, the grip starts at -0.044). Scales are a hand's: the stick's grip
# about 17 units above its collar, the throttle's about 10. Without the
# files the lofted stand-ins are built instead.
ASSETS = Path(__file__).resolve().parents[2] / "imports" / "remake" / "cockpit-assets"
DESIGNED_GRIPS = {
    "stick": ("Stick_meshy.glb", -0.655, 12.0, 0),  # its head toward +y (the owner, 2026-09-28)
    "throttle": ("Throttle_meshy.glb", -0.055, 20.0, 90),
}


def designed_grip(key, mat="grip"):
    """The designed grip `key` from `ASSETS`, cut free of its mount and
    standing on its cut (the cut's centre at the origin), welded (a Meshy
    file splits every UV seam), smoothed by angle, in the kit's material.
    None when the file is not there."""
    file, cut, scale, turn = DESIGNED_GRIPS[key]
    path = ASSETS / file
    if not path.exists():
        return None
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    new = set(bpy.data.objects) - before
    o = next(x for x in new if x.type == "MESH")
    bpy.context.view_layer.update()  # the model's y-up is on the object, unevaluated until now
    o.data.transform(o.matrix_world)
    for x in new:
        for coll in list(x.users_collection):
            coll.objects.unlink(x)
        if x is not o:
            bpy.data.objects.remove(x)
    o.matrix_world = Matrix.Identity(4)
    _group.objects.link(o)
    o.name = f"{key} grip (designed)"
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    cut_at = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], dist=1e-6,
                                    plane_co=(0, 0, cut), plane_no=(0, 0, 1), clear_inner=True)
    rim = [e for e in cut_at["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
    bmesh.ops.holes_fill(bm, edges=rim, sides=0)
    ring = [v for v in cut_at["geom_cut"] if isinstance(v, bmesh.types.BMVert)]
    centre = sum((v.co for v in ring), Vector()) / len(ring)
    open_edges = sum(1 for e in bm.edges if len(e.link_faces) != 2)
    bm.to_mesh(o.data)
    bm.free()
    o.data.transform(Matrix.Rotation(math.radians(turn), 4, "Z") @ Matrix.Scale(scale, 4)
                     @ Matrix.Translation(-centre))
    o.data.materials.clear()
    o.data.materials.append(worn(mat))
    for poly in o.data.polygons:
        poly.use_smooth = True
    o.data.set_sharp_from_angle(angle=math.radians(35))
    o.modifiers.new("weighted", "WEIGHTED_NORMAL").keep_sharp = True
    o["designed"] = file
    print(f"kit: {key} grip from {file}, {len(o.data.polygons)} faces, {open_edges} open edges after the cut")
    return o


# The throttle's grip: cross-sections (z, half width, ahead, behind, y
# offset, exponent[, x offset]) up from its base, the palm over the back,
# the fingers round the front, the head overhanging back and inboard.
THROTTLE_GRIP = [
    (0.0, 1.3, 1.3, 1.3, 0.0, 2.0),
    (0.8, 2.0, 2.2, 2.2, 0.0, 2.2),
    (2.0, 2.4, 2.9, 3.1, -0.2, 2.4, 0.1),
    (3.4, 2.5, 2.5, 3.6, -0.5, 2.6, 0.2),    # a finger groove
    (4.8, 2.6, 3.2, 4.0, -0.8, 2.8, 0.3),
    (6.2, 2.6, 2.7, 4.3, -1.1, 2.8, 0.45),   # a finger groove
    (7.6, 2.8, 3.2, 4.6, -1.4, 3.0, 0.6),
    (8.8, 3.1, 3.2, 4.8, -1.7, 3.2, 0.8),    # the head overhangs inboard and back, under the palm
    (9.8, 3.1, 3.0, 4.7, -1.9, 3.2, 0.8),
    (10.5, 2.6, 2.4, 4.0, -1.9, 3.0, 0.7),
    (10.9, 1.5, 1.4, 2.6, -1.9, 2.6, 0.6),
]


# The stick's grip (the owner's reference, 2026-09-28: an F-35 style side
# grip on a square plinth): cross-sections (z, half width, ahead, behind, y
# offset, exponent) up from its base in a hand's proportions (a unit is
# about a centimetre). Two finger rests with notches down the front, a chin
# under the head where the trigger sits, and the head swelling and sweeping
# back into a horn over the web of the hand, its top sloping down forward.
STICK_GRIP = [
    (0.0, 1.9, 2.1, 2.1, 0.0, 2.2),
    (1.2, 2.0, 2.4, 2.3, 0.0, 2.3),
    (2.6, 2.05, 3.25, 2.4, 0.0, 2.3),   # the lower finger rest
    (3.8, 2.05, 2.15, 2.45, 0.0, 2.3),  # a notch
    (5.2, 2.1, 3.35, 2.5, 0.0, 2.3),    # the middle finger rest
    (6.5, 2.1, 2.2, 2.55, 0.0, 2.3),    # a notch
    (7.8, 2.1, 3.1, 2.6, -0.1, 2.3),
    (9.2, 2.0, 2.2, 2.6, -0.3, 2.3),    # the chin, under the trigger
    (10.2, 2.1, 2.0, 2.7, -0.4, 2.3),
    (11.2, 2.4, 2.8, 3.0, -0.4, 2.5),   # the head
    (12.4, 2.7, 3.4, 3.5, -0.5, 2.7),
    (13.6, 2.8, 3.5, 4.1, -0.7, 2.9),
    (14.6, 2.7, 3.2, 4.6, -1.0, 3.0),   # the horn, sweeping back
    (15.4, 2.3, 2.4, 4.8, -1.4, 3.0),
    (16.0, 1.6, 1.4, 4.2, -1.6, 2.8),
    (16.4, 0.7, 0.6, 2.8, -1.6, 2.4),
]


def push_button(r=0.7, mat="guard"):
    """A broad flat push button in a thin rim."""
    lathe("push rim", (0, 0, -0.4), (0, 0, 1), [(0, 0), (r * 1.3, 0), (r * 1.3, 0.8), (r * 1.15, 0.95), (0, 0.95)],
          "bezel", 24)
    lathe("push cap", (0, 0, 0.4), (0, 0, 1), [(0, 0), (r, 0), (r, 0.35), (r * 0.85, 0.5), (0, 0.5)], mat, 24)


def castle_hat(r=0.75):
    """A tall knurled castle switch: a collar, a fluted column, four lobes."""
    lathe("castle collar", (0, 0, -0.4), (0, 0, 1), [(0, 0), (r * 1.45, 0), (r * 1.45, 0.8), (r * 1.2, 1.0), (0, 1.0)],
          "bezel", 20)
    cyl("castle column", (0, 0, 0.5), (0, 0, 1.5), r, "bezel", 14, False, chamfer=0.1)
    for k in range(4):
        a = k * math.tau / 4
        box("castle lobe", (r * 0.62 * math.cos(a), r * 0.62 * math.sin(a), 1.65), (r * 0.6, r * 0.6, 0.4),
            "steel", 0.08, (0, 0, a))


def toggle_switch(length=1.8):
    """A small toggle: a nut, a bat with a ball end."""
    cyl("toggle nut", (0, 0, -0.3), (0, 0, 0.5), 0.7, "steel", 6, False)
    cyl("toggle bat", (0, 0, 0.4), (0, 0.35, length), 0.28, "steel", 10)
    lathe("toggle ball", (0, 0.35, length - 0.1), (0, 0, 1), [(0, 0), (0.4, 0.1), (0.45, 0.4), (0.3, 0.75), (0, 0.8)],
          "steel", 12)


def stick_grip():
    """The stick's grip, standing on its base: one sculpted body; the
    trigger blade in the chin; a hooked lever low on the back; on the top a
    broad red button forward, a tall castle hat and a small button; the big
    four-way hat on the thumb's side (-x, a right hand's); a toggle on the
    back of the head."""
    loft("stick grip", STICK_GRIP, "grip", count=40)
    front = surface(STICK_GRIP, 10.0)
    chin = front[3] + front[1] - 0.2
    prism("trigger", [(chin, 10.7), (chin + 2.0, 11.1), (chin + 2.6, 10.6), (chin + 2.3, 9.7), (chin, 9.4)],
          1.3, "bezel", 0.15)
    for k in range(3):
        box("trigger ridge", (0, chin + 1.3 + k * 0.45, 10.95 - k * 0.12), (1.4, 0.2, 0.25), "steel", 0)
    back = surface(STICK_GRIP, 3.0)
    heel = back[3] - back[2] + 0.2
    prism("hook lever", [(heel, 5.6), (heel - 1.0, 5.3), (heel - 2.1, 4.1), (heel - 2.6, 2.5), (heel - 2.4, 1.7),
                         (heel - 1.9, 2.1), (heel - 1.4, 3.7), (heel, 4.5)], 1.6, "grip", 0.2)
    cyl("hook pin", (-0.9, heel - 0.3, 5.0), (0.9, heel - 0.3, 5.0), 0.3, "steel", 10)
    aimed(push_button, (-0.5, 1.0, 15.05), (0, 0.55, 0.85), r=0.8)
    aimed(castle_hat, (0.1, -1.9, 16.05), (0, -0.15, 1))
    aimed(push_button, (1.2, -4.0, 15.75), (0.2, -0.45, 1), r=0.5, mat="bezel")
    aimed(hat, on(STICK_GRIP, 13.2, "-x", 0.25, -0.4), (-1, -0.15, 0.35), r=1.0)
    aimed(toggle_switch, on(STICK_GRIP, 14.2, "-y", 0.15, 0.6), (0, -1, 0.25))


def throttle_grip():
    """The throttle's grip, under the left hand: the palm over its back, the
    fingers round its front with two buttons under them, the thumb's
    controls on the inboard (+x) face, a guarded button on top."""
    loft("throttle grip", THROTTLE_GRIP, "grip")
    # A painted cap over the upper grip, lapping over the rubber as the
    # stick's head does, carrying the thumb's controls on its inboard face.
    cap = [(5.4,) + tuple(v + (0.12 if k in (0, 1, 2) else 0) for k, v in enumerate(surface(THROTTLE_GRIP, 5.4)))]
    cap += [(z, w + 0.12, front + 0.12, back + 0.12, dy, n, dx)
            for z, w, front, back, dy, n, dx in map(_section, THROTTLE_GRIP) if z > 5.4]
    loft("throttle cap", cap, "hull").modifiers.new("weighted", "WEIGHTED_NORMAL")
    for builder, z, along, kwargs in ((hat, 8.0, -1.9, {}), (nub, 8.0, 0.5, {}),
                                      (rocker_switch, 6.3, -1.7, {"length": 2.0}), (button, 6.3, 0.6, {"r": 0.45})):
        aimed(builder, on(cap, z, "+x", 0.2, along), (1, 0.15 * along, 0.1), **kwargs)
    aimed(button, on(THROTTLE_GRIP, 4.4, "+y", 0.25), (0, 1, 0.1), r=0.45, mat="rubber")
    aimed(button, on(cap, 7.6, "+y", 0.25), (0, 1, 0.1), r=0.45, mat="rubber")
    aimed(button, (0.6, -1.9, 10.6), (0, -0.2, 1), r=0.5)
    # A finger lift at the foot, ahead (the gate's release), on a pin, and a
    # steel collar where the grip meets the lever.
    prism("finger lift", [(1.8, 0.9), (3.4, 1.2), (3.9, 1.9), (3.6, 2.3), (3.2, 1.8), (1.8, 1.6)], 2.0, "steel", 0.15)
    cyl("finger lift pin", (-1.2, 2.0, 1.25), (1.2, 2.0, 1.25), 0.3, "steel", 10)
    lathe("grip collar", (0, 0, -0.8), (0, 0, 1), [(0, 0), (1.55, 0), (1.55, 1.2), (1.3, 1.4), (0, 1.4)], "steel", 20)


@piece("throttle")
def throttle():
    """The throttle quadrant, built as one is: a flanged base, two cheeks
    carrying an arched top plate with the lever's slot and a brush seal in
    it, a lit scale along the slot (reverse behind a red gate at zero), a
    friction knob, and the lever with a sculpted grip for the left hand, its
    thumb's controls inboard. The moving part is `THROTTLE_lever`, an empty
    at the quadrant's pivot below the plate, turned about x; its travel is
    +/-30 degrees."""
    pivot, radius = Vector((0, -8, -14)), 22.0
    span = math.asin(14 / radius)

    def arc(r, a0, a1, n=24):
        return [(pivot.y + r * math.sin(a), pivot.z + r * math.cos(a)) for a in np.linspace(a0, a1, n)]

    box("throttle flange", (0, -8, 0.6), (15, 34, 1.2), "hull", 0.4)
    for sx in (-1, 1):
        for sy in (-1, 1):
            screw(sx * 6.2, -8 + sy * 15.5, 1.2, 0.5, (0, 0, 1))
    for side in (-1, 1):
        cheek = prism("throttle cheek", [(6, 1.2)] + arc(radius, span, -span) + [(-22, 1.2)], 2.4, "hull", 0.4)
        cheek.location.x = side * 4.9
        for y in (-18, 2):
            screw(side * 6.1, y, 3.0, 0.4, (side, 0, 0))
        plate = prism("throttle top plate", arc(radius, span * 0.98, -span * 0.98) + arc(radius - 1, -span * 0.98, span * 0.98),
                      2.9, "panel", 0.25)
        plate.location.x = side * 2.55
        brush = prism("slot brush", arc(radius - 0.35, span * 0.95, -span * 0.95) + arc(radius - 1.3, -span * 0.95, span * 0.95),
                      0.5, "rubber", 0)
        brush.location.x = side * 0.85
    prism("throttle body", [(6, 1.2)] + arc(radius - 2.2, span, -span) + [(-22, 1.2)], 7.6, "panel", 0.3)
    # The scale, on the inboard plate: reverse (amber) behind the gate.
    for i in range(13):
        theta = math.radians(-30 + i * 5)
        p = pivot + radius * Vector((0, math.sin(theta), math.cos(theta))) + Vector((3.1, 0, 0.02))
        zero, reverse = i == 3, i < 3
        quad("scale mark", p, 1.6 if i % 3 == 0 else 0.9, 0.25,
             glow("red" if zero else ("amber" if reverse else "white"), 1.2 if zero else 0.7),
             (-math.radians(90) - theta, 0, 0))
    gate = math.radians(-15)
    stop = box("zero gate", pivot + (radius + 0.4) * Vector((0, math.sin(gate), math.cos(gate))) + Vector((-1.9, 0, 0)),
               (1.6, 1.0, 0.8), "steel", 0.15)
    stop.rotation_euler = (-gate, 0, 0)
    lathe("friction knob", (6.1, -8, 4.2), (1, 0, 0),
          [(0, 0), (1.3, 0), (1.3, 0.4), (1.9, 0.6), (1.9, 1.9), (1.6, 2.2), (0, 2.2)], "rubber", 18, smooth=False)
    quad("throttle placard", (6.12, -15.5, 3.4), 6, 2.2, printed("placard", image("placard", placard_texture())),
         (0, 0, math.radians(90)))

    def lever():
        box("lever arm", (0, 0, radius + 0.5), (1.2, 1.0, 8), "hull", 0.25)
        lathe("lever boot", (0, 0, radius - 0.2), (0, 0, 1),
              [(0, 0), (1.3, 0), (1.3, 0.5), (0.95, 0.9), (1.1, 1.3), (0.8, 1.7), (0, 1.7)], "rubber", 16)
        if ASSETS.joinpath(DESIGNED_GRIPS["throttle"][0]).exists():
            placed(designed_grip, (0, 0, radius + 4.2), name="GRIP_throttle", key="throttle")
        else:
            placed(throttle_grip, (0, 0, radius + 4), (12, 0, 0), name="GRIP_throttle")

    channel(placed(lever, pivot, (-5, 0, 0), name="THROTTLE_lever"), "throttle")


@piece("stick")
def stick():
    """The stick (the owner's reference, 2026-09-28): the sculpted grip
    (`stick_grip`) rising from a rubber boot inside an engraved collar ring,
    on a square plinth with rounded edges, a ready lamp and a placard. The
    moving part is `STICK_grip`, an empty at the gimbal's centre inside the
    plinth, carrying the grip."""
    loft("stick plinth", [(0, 8.0, 8.0, 8.0, 0, 9), (3.8, 7.8, 7.8, 7.8, 0, 9), (4.6, 7.5, 7.5, 7.5, 0, 8),
                          (5.0, 6.9, 6.9, 6.9, 0, 7)], "hull", count=64, levels=1)
    quad("stick placard", (0, -7.95, 2.2), 8, 1.8, printed("placard", image("placard", placard_texture())),
         (math.radians(-3), 0, 0))
    for sx in (-1, 1):
        for sy in (-1, 1):
            screw(sx * 5.6, sy * 5.6, 4.95, 0.45, (0, 0, 1))
    lathe("lamp bezel", (5.4, -3.2, 4.9), (0, 0, 1), [(0, 0), (0.75, 0), (0.75, 0.45), (0, 0.45)], "steel", 16)
    lamp = lathe("ready lamp", (5.4, -3.2, 5.2), (0, 0, 1), [(0, 0), (0.5, 0), (0.45, 0.3), (0, 0.4)],
                 glow("green", 2.0), 16)
    channel(lamp, "stick_ready")
    lathe("stick collar", (0, 0, 4.9), (0, 0, 1),
          [(0, 0), (5.4, 0), (5.4, 0.6), (5.1, 0.9), (4.3, 0.9), (4.3, 0.7), (0, 0.7)], "bezel", 48)
    for k in range(36):
        a = k * math.tau / 36
        quad("collar mark", (-4.75 * math.sin(a), 4.75 * math.cos(a), 5.81), 0.12, 0.5 if k % 3 else 0.8,
             glow("white", 0.3), (math.radians(-90), 0, a))
    lathe("stick boot", (0, 0, 5.5), (0, 0, 1),
          [(0, 0), (4.2, 0), (4.15, 0.5), (3.6, 1.2), (2.6, 1.9), (2.15, 2.6), (2.05, 3.0), (0, 3.0)], "rubber", 40)

    def moving():
        cyl("stick shaft", (0, 0, 1.5), (0, 0, 5.2), 1.0, "steel", 12)
        if ASSETS.joinpath(DESIGNED_GRIPS["stick"][0]).exists():
            placed(designed_grip, (0, 0, 5.1), name="GRIP_stick", key="stick")
        else:
            placed(stick_grip, (0, 0, 4.6), (-4, 0, 0), name="GRIP_stick")

    channel(placed(moving, (0, 0, 3.0), name="STICK_grip"), "stick")


@piece("pedals")
def pedals():
    for x in (-12, 12):
        box("pedal arm", (x, -6, 8), (2.4, 2.4, 16), "steel", 0.3)
        p = box("pedal plate", (x, -9, 2), (9, 1.6, 14), "hull", 0.4)
        p.rotation_euler = (math.radians(-25), 0, 0)
        for k in range(4):
            tread = box("pedal tread", (x, -9.9, -3 + k * 3), (8, 0.6, 1), "rubber", 0)
            tread.rotation_euler = (math.radians(-25), 0, 0)
    box("pedal bar", (0, -5, 15), (28, 3, 3), "hull", 0.4)


# ---------------------------------------------------------------- dressing

@piece("hose bundle")
def hose_bundle():
    """Hydraulic and coolant lines: braided hoses looping down a wall from a
    row of steel fittings into another, each hose's end sunk into its fitting
    (the owner, 2026-09-28: they stopped short), held to the wall by two
    clamps, each a bar over the hoses on feet screwed to the wall."""
    clamps = (30, -12)
    for i, (mat, dx, r) in enumerate((("hose_red", -6, 1.2), ("hose_blue", -3, 1.0), ("hose_grey", 0, 1.3),
                                      ("rubber", 3, 1.0), ("hose_red", 6, 1.1))):
        # Straight out of the fittings, against the wall under the clamps,
        # looping out from it between them.
        curve(f"hose {i}", [(dx, -3, 43.5), (dx, -3, 37), (dx * 1.1, -4.5, clamps[0]), (dx * 1.3, -10, 15),
                            (dx * 0.9, -7, 0), (dx, -4.5, clamps[1]), (dx, -3, -17), (dx, -3, -22.5)], r, mat)
        cyl(f"hose fitting {i}", (dx, -3, 41), (dx, -3, 45), r * 1.35, "steel", 12, True)
        cyl(f"hose fitting {i} base", (dx, -3, -21), (dx, -3, -25), r * 1.35, "steel", 12, True)
    for z in clamps:
        box("hose clamp bar", (0, -6.7, z), (22.2, 1.6, 2.4), "hull", 0.3)
        for x in (-10.3, 10.3):
            box("hose clamp foot", (x, -3.75, z), (1.6, 7.5, 2.4), "hull", 0.2)
            screw(x, -7.5, z, 0.45)


@piece("conduit")
def conduit():
    cyl("conduit run", (-30, -2, 0), (30, -2, 0), 1.8, "hull", 16)
    for x in (-24, -8, 8, 24):
        cyl("conduit collar", (x - 1, -2, 0), (x + 1, -2, 0), 2.3, "steel", 16, chamfer=0.2)
        box("conduit bracket", (x, -0.5, 0), (2, 3, 6), "hull", 0.2)
    box("junction box", (0, -3, 0), (9, 6, 7), "hull", 0.4)
    screws(0, 0, 9, 7, -6.1, 1.1, 0.35)


@piece("placard")
def placard():
    """A stencilled plate; the text is the markings kit's later, a stand-in
    here."""
    box("placard plate", (0, -0.5, 0), (18, 1.0, 6.8), "steel", 0.2)
    quad("placard face", (0, -1.05, 0), 17, 6.2, printed("placard", image("placard", placard_texture())))
    screws(0, 0, 18, 6.8, -1.0, 1.1, 0.4)


LETTERING = Path(__file__).resolve().parents[2] / "crates" / "mercs-client" / "fonts" / "BarlowCondensed-Bold.ttf"


def lettering(name, text, size, depth, loc, fit, mat):
    """`text` as geometry, centred on `loc`, facing the pilot (`-y`), half
    its `depth` standing proud of `y = loc.y`, narrowed to `fit` wide when
    it would be wider; in the shell's Barlow Condensed (the game's own),
    Blender's built-in face where the checkout has none."""
    data = bpy.data.curves.new(name, "FONT")
    data.body = text
    if LETTERING.exists():
        data.font = bpy.data.fonts.load(str(LETTERING), check_existing=True)
    data.size = size
    data.extrude = depth / 2
    data.align_x, data.align_y = "CENTER", "CENTER"
    data.resolution_u = 2
    temp = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(temp)
    bpy.context.view_layer.update()
    depsgraph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(temp.evaluated_get(depsgraph))
    bpy.data.objects.remove(temp)
    bpy.data.curves.remove(data)
    xs = [v.co.x for v in mesh.vertices]
    wide = max(xs) - min(xs) if xs else 0.0
    squeeze = min(1.0, fit / wide) if wide else 1.0
    mesh.transform(Matrix.Diagonal((squeeze, 1, 1, 1)))
    o = _object(name, mesh, loc, mat)
    o.rotation_euler = (math.radians(90), 0, 0)
    return o


@piece("nameplate")
def nameplate(text="NAMEPLATE", maker="MANUFACTURER", width=30.0):
    """A chassis's nameplate (the owner, 2026-10-30): its name in raised
    steel letters on a dark plate, the maker's line under it, a screw at
    each corner. Baked, so it names the chassis, never the variant (the
    cockpit serves every one)."""
    h = 8.0 if maker else 5.5
    box("nameplate plate", (0, -0.6, 0), (width, 1.2, h), "bezel", 0.25)
    lettering("nameplate name", text, 4.2, 0.5, (0, -1.2, 1.1 if maker else 0), width - 6, "steel")
    if maker:
        lettering("nameplate maker", maker, 1.5, 0.2, (0, -1.2, -2.4), width - 6, "steel")
    screws(0, 0, width, h, -1.2, 1.2, 0.4)


# ------------------------------------------------- the overhead's details
#
# The owner's picks for the Commando's ceiling over the visor (2026-10-30):
# light pieces, the interior near its triangle budget.

@piece("master lamps")
def master_lamps():
    """MASTER CAUTION and MASTER WARNING: two square push-lamps on a plate,
    amber and red, each lens its own channel and legend, authored lit; the
    runtime lights them from what the dash's annunciators show."""
    box("master plate", (0, -1, 0), (26, 2, 12), "panel", 0.3)
    for i, (name, back) in enumerate((("master_caution", np.array([0.6, 0.32, 0.04])),
                                      ("master_warning", np.array([0.55, 0.05, 0.03])))):
        x = -6.5 + i * 13
        box(f"master housing {i}", (x, -2.6, 0), (10.5, 1.6, 9), "bezel", 0.3)
        lens = quad(f"master lens {i}", (x, -3.45, 0), 9, 7.5,
                    textured_glow(f"master {i}", image(f"master {i}", legend(np.array([0.95, 0.9, 0.75]), back,
                                                                            w=256, h=213, seed=40 + i)), 2.2))
        channel(lens, name)
    screws(0, 0, 26, 12, -2.1, 1.2, 0.4)


@piece("breaker panel")
def breaker_panel(rows=3, columns=8):
    """Circuit breakers: rows of black pull-breakers, each on a bright collar,
    a placard strip over each row."""
    w, h = columns * 3.2 + 3, rows * 4.6 + 2
    box("breaker plate", (0, -0.8, 0), (w, 1.6, h), "panel", 0.3)
    for r in range(rows):
        z = h / 2 - 3.4 - r * 4.6
        quad("breaker row label", (0, -1.62, z + 1.95), w - 3, 0.9, printed("placard", image("placard", placard_texture())))
        for c in range(columns):
            x = -w / 2 + 3.1 + c * 3.2
            cyl("breaker collar", (x, -1.6, z), (x, -2.2, z), 0.85, "steel", 8, True)
            cyl("breaker", (x, -2.2, z), (x, -3.5, z), 0.6, "rubber", 8, True)
    screws(0, 0, w, h, -1.6, 1.0, 0.35)


@piece("grab bar")
def grab_bar(length=30.0):
    """A grab bar: a rubber-wrapped steel bar on two standoffs, clear of the
    surface for a gloved hand."""
    for x in (-length / 2, length / 2):
        box("grab foot", (x, -0.4, 0), (4, 0.8, 4), "hull", 0.2)
        box("grab standoff", (x, -2.8, 0), (2.2, 4.6, 2.2), "hull", 0.3)
    cyl("grab bar", (-length / 2 - 1.2, -5.2, 0), (length / 2 + 1.2, -5.2, 0), 0.9, "steel", 10, True)
    cyl("grab wrap", (-length / 2 + 2.6, -5.2, 0), (length / 2 - 2.6, -5.2, 0), 1.15, "rubber", 10, True)


@piece("helmet junction")
def helmet_junction(turns=5):
    """The neurohelmet's cable junction: a connector block, the helmet's lead
    out of its socket in a coil and back to its plug, stowed in a clip
    beside it (no pilot plugged in), a placard."""
    box("junction block", (0, -3, 0), (16, 6, 10), "hull", 0.4)
    screws(0, 0, 16, 10, -6.05, 1.1, 0.4)
    lathe("junction socket", (3.5, -6, 0), (0, -1, 0), [(0, 0), (2.4, 0), (2.4, 1.2), (2.0, 1.5), (0, 1.5)],
          "steel", 16)
    quad("junction placard", (-3.5, -6.05, 2.6), 6.5, 2.2, printed("placard", image("placard", placard_texture())))
    box("plug clip", (-3.5, -7.2, -2), (4.2, 2.4, 3.2), "steel", 0.2)
    cyl("plug", (-3.5, -6.6, -2), (-3.5, -11.5, -2), 1.3, "rubber", 12, True)
    # The lead: out of the socket, down in a coil, back up to the plug.
    pts = [(3.5, -7.5, 0), (3.5, -9.5, 0)]
    for k in range(turns * 6 + 1):
        a = k * math.tau / 6
        pts.append((3.5 + 1.8 * math.cos(a) - 1.8, -10.5 - k * 0.45, 1.8 * math.sin(a)))
    end = pts[-1]
    pts += [(end[0] - 3.5, end[1] - 1.5, -1.5), (-3.5, -14.5, -2), (-3.5, -11.5, -2)]
    lead = curve("helmet lead", pts, 0.45, "rubber")
    lead.data.resolution_u, lead.data.bevel_resolution = 3, 1


@piece("stencil")
def stencil(text="KEEP CLEAR", size=1.8, width=30.0, plate=False):
    """A stencilled legend in the hazard paint, on a dark plate or straight
    on the panel."""
    if plate:
        box("stencil plate", (0, -0.3, 0), (width, 0.6, size * 2.4), "bezel", 0.15)
    lettering("stencil", text, size, 0.12, (0, -0.65 if plate else -0.06, 0), width - 2, "hazard")


@piece("comms panel")
def comms_panel(turned=False):
    """The comms panel: the channel in seven segments behind glass, RX and
    TX beside it (a screen, the runtime's), the channel and volume knobs,
    four keys under it, a placard.

    `turned` (the Centurion's, hung overhead; the owner, 2026-12-04: "Rotate
    the radio 180-degrees so that it's display is towards the bottom of it's
    design (and then flip it's display element to match and keep it facing
    the right way up)"): every part at its place turned half round the
    face's normal, the readout low and to the right, the knobs to the left,
    the keys above, while the readout, its glass and the placard keep their
    own way up."""
    s = -1.0 if turned else 1.0
    box("comms plate", (0, -1, 0), (30, 2, 13), "panel", 0.3)
    box("comms bezel", (s * -3.5, -2.3, s * 2), (16, 0.8, 6.2), "bezel", 0.2)
    # The readout a screen the runtime writes (`SCREEN_comms_display`): the
    # mission's channel, RX and TX.
    readout = quad("SCREEN_comms_display", (s * -3.5, -2.75, s * 2), 14, 4.6,
                   textured_glow("screen comms", image("screen comms", readout_content("121", 360, 118, 7)), 1.4))
    channel(readout, "comms_display")
    quad("comms glass", (s * -3.5, -2.95, s * 2), 14.6, 5.1, glass())
    for z in (3.0, -2.6):
        lathe("comms knob", (s * 9.5, -2, s * z), (0, -1, 0),
              [(0, 0), (2.1, 0), (2.1, 1.5), (1.7, 2.1), (0, 2.1)], "rubber", 14)
    for i in range(4):
        placed(push_button, (s * (-11.5 + i * 5.2), -2, s * -3.6), (90, 0, 0), r=0.8)
    quad("comms placard", (s * -3.5, -2.05, s * 5.6), 12, 1.2, printed("placard", image("placard", placard_texture())))
    screws(0, 0, 30, 13, -2.1, 1.2, 0.4)


@piece("heading display")
def heading_display(w=16.0, h=6.0):
    """A small heading display, a strip: a slim housing, its screen behind
    glass (`SCREEN_heading_display`, which the runtime writes the bearing
    into), a thin bezel."""
    box("heading housing", (0, -2, 0), (w + 4, 4, h + 4), "hull", 0.4)
    screen = quad("SCREEN_heading_display", (0, -4.05, 0), w, h,
                  textured_glow("screen heading", image("screen heading", readout_content("298", 360, 135, 9)), 1.4))
    channel(screen, "heading_display")
    quad("heading glass", (0, -4.3, 0), w + 0.8, h + 0.8, glass())
    # The bezel stands proud of the screen, as the kit's displays' do, so
    # the screen's glow card (0.6 in front of it, `interior.rs`'s
    # `GLOW_LIFT`) lies well behind its face: 0.15 behind it, the two fought
    # for the depth (the owner, 2026-10-30).
    for x, z, bw, bh in ((0, (h + 1.4) / 2, w + 2.8, 1.4), (0, -(h + 1.4) / 2, w + 2.8, 1.4),
                         ((w + 1.4) / 2, 0, 1.4, h), (-(w + 1.4) / 2, 0, 1.4, h)):
        box("heading bezel", (x, -4.9, z), (bw, 1.8, bh), "bezel", 0.15)


# ------------------------------------------- the Clan family (B: the glass cockpit)
#
# The Timber Wolf's cockpit (ADR 0044): B,
# "the glass cockpit", as the design board's V3, "seamless glass"
# (`imports/remake/timbrwlf/cockpit-design/board.py`), the owner's picks of
# 2026-10-30. A newer generation beside the Inner Sphere pieces above, in
# the board's look rather than theirs: moulded forms (bevelled, then smoothed
# by subdivision), clean finishes with no wear (FINISHES), hairlines of
# brushed metal, blue edge light, faces lettered in the large MFD's blue
# style (`Face`). The stick and throttle are the Inner Sphere pieces' (the
# owner: "custom made specially for this project and should be used by all
# mechs"). Every piece keeps the channels and screens of the Inner Sphere
# piece it stands for, so the runtime drives it unchanged.
#
# **The band and the blade are built about the eye**: their root is the
# eye, the pilot looking along +y with +x to the right (so the pilot stands
# at -y of them, as of every piece), and a layout places them at the eye
# (`"at": [0, 0, 0], "turn": [0, 0, 180]`). Their elevations are then true
# ones, not ones about a pitched mount: the first pass's band, laid about
# the line through its mount, bowed up toward its ends.

# The finishes: (base colour, roughness, metallic, clear coat, anisotropy,
# sheen), the board's. Surfaces of their own in the bake and the interior's
# shader (`remake_cockpit::SURFACES`, after the lit kinds, read by name; a
# test holds that table to this one): clean, no wear and no grime; gloss
# and the signal colours plastic, fabric and the harness cloth, the rest
# metal (`remake_cockpit::FINISHES`).
FINISHES = {
    "gloss": ((0.008, 0.009, 0.011), 0.12, 0.0, 1.0, 0.0, 0.0),
    "satin": ((0.040, 0.043, 0.050), 0.36, 0.25, 0.0, 0.0, 0.0),
    "brushed": ((0.72, 0.73, 0.75), 0.24, 1.0, 0.0, 0.6, 0.0),
    "fabric": ((0.018, 0.019, 0.022), 0.85, 0.0, 0.0, 0.0, 0.4),
    "signal red": ((0.32, 0.018, 0.012), 0.2, 0.0, 1.0, 0.0, 0.0),
    "harness": ((0.034, 0.037, 0.045), 0.72, 0.0, 0.0, 0.0, 0.25),
    "signal yellow": ((0.75, 0.48, 0.02), 0.3, 0.0, 1.0, 0.0, 0.0),
}
EDGE_LIGHT = 4.0   # the edge light's strength, the review's (the board's 9 was for its own exposure)


def finish(name):
    """A clean finish (FINISHES): no wear and no grime; the gloss under a
    clear coat, the brushed metal anisotropic, the fabric with a sheen."""
    key = f"finish::{name}"
    if key in MATERIALS:
        return MATERIALS[key]
    base, rough, metallic, coat, aniso, sheen = FINISHES[name]
    m = bpy.data.materials.new(f"kit::{name}")
    nt, n, link = _nodes(m)
    bsdf = n.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (*base, 1)
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Coat Weight"].default_value = coat
    bsdf.inputs["Coat Roughness"].default_value = 0.03
    bsdf.inputs["Anisotropic"].default_value = aniso
    bsdf.inputs["Sheen Weight"].default_value = sheen
    MATERIALS[key] = m
    return m


def moulded(name, loc, size, mat, round_=2.0, rot=None, levels=2):
    """A moulded form: a box rounded by a bevel of `round_`, then smoothed by
    subdivision (the board's `rbox`)."""
    o = box(name, loc, size, mat, 0, rot)
    for poly in o.data.polygons:
        poly.use_smooth = True
    bevel = o.modifiers.new("rounded", "BEVEL")
    bevel.width = min(round_, min(size) * 0.45)
    bevel.segments = 3
    bevel.limit_method = "ANGLE"
    sub = o.modifiers.new("moulded", "SUBSURF")
    sub.levels = sub.render_levels = levels
    return o


def toward(a, e):
    """The direction from the eye at azimuth `a` (degrees, + to the right)
    and elevation `e`, in a piece built about the eye."""
    a, e = math.radians(a), math.radians(e)
    return Vector((math.sin(a) * math.cos(e), math.cos(a) * math.cos(e), math.sin(e)))


def about_eye(name, r, columns, lo, hi, mat, up=12, v_span=None):
    """A sheet `r` from the eye over the azimuths `columns` (in order, left
    to right), each column from elevation `lo(a)` to `hi(a)`: its faces
    toward the eye, its UVs u across from the left and v up. With `v_span`
    (`(e0, e1)`, elevations) v is each vertex's elevation's share of it, so
    a sheet whose columns differ in height keeps its image even in
    elevation (a wing reaching up into its shoulder, `clan_band`)."""
    n = up + 1
    verts = [tuple(r * toward(a, lo(a) + (hi(a) - lo(a)) * j / up)) for a in columns for j in range(n)]
    faces = [(i * n + j, (i + 1) * n + j, (i + 1) * n + j + 1, i * n + j + 1)
             for i in range(len(columns) - 1) for j in range(up)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    uv = mesh.uv_layers.new(name="screen")
    a0, a1 = columns[0], columns[-1]
    for poly in mesh.polygons:
        poly.use_smooth = True
        for li in poly.loop_indices:
            i, j = divmod(mesh.loops[li].vertex_index, n)
            if v_span is None:
                v = j / up
            else:
                a = columns[i]
                v = (lo(a) + (hi(a) - lo(a)) * j / up - v_span[0]) / (v_span[1] - v_span[0])
            uv.data[li].uv = ((columns[i] - a0) / (a1 - a0), v)
    return _object(name, mesh, (0, 0, 0), mat)


def wrap(name, profile, a0, a1, mat, steps=48, round_=1.5, levels=2):
    """A closed profile (distance out from the eye, height) turned about the
    eye's upright from azimuth `a0` to `a1`, capped: a form round the pilot
    (the board's `revolve`)."""
    n = len(profile)
    verts = [(d * math.sin(a), d * math.cos(a), z)
             for a in np.radians(np.linspace(a0, a1, steps + 1)) for d, z in profile]
    faces = [(k * n + j, k * n + (j + 1) % n, (k + 1) * n + (j + 1) % n, (k + 1) * n + j)
             for k in range(steps) for j in range(n)]
    faces += [tuple(range(n)), tuple(reversed(range(steps * n, steps * n + n)))]
    o = _closed(name, verts, faces, (0, 0, 0), mat, True)
    bevel = o.modifiers.new("rounded", "BEVEL")
    bevel.width, bevel.segments, bevel.limit_method = round_, 3, "ANGLE"
    sub = o.modifiers.new("moulded", "SUBSURF")
    sub.levels = sub.render_levels = levels
    return o


# ------------------------------------------------------- the Clan faces

# The faces' palette, sRGB 0..255 (the board's art, `board_art.py`, and the
# large MFD's mock, `mfd_mock.py`, in `imports/remake/timbrwlf/cockpit-design/`).
FACE_INK = {"none": (0, 0, 0), "back": (3, 9, 18), "dim": (16, 46, 88), "faint": (8, 24, 44), "line": (40, 120, 230),
            "ink": (150, 210, 255), "white": (225, 240, 255), "blue": (60, 160, 255), "amber": (255, 170, 50),
            "red": (255, 70, 55), "green": (70, 220, 120)}
SEMIBOLD = LETTERING.parent / "BarlowCondensed-SemiBold.ttf"
_LETTERS = {}


def face_ink(name, k=1.0):
    return np.array(FACE_INK[name], dtype=np.float32) / 255 * k


def _letters(text, font=LETTERING):
    """`text`'s glyphs as filled triangles (n, 3, 2) in the font's own units,
    the baseline at 0: Blender's outline of the font, filled."""
    key = (text, str(font))
    if key not in _LETTERS:
        data = bpy.data.curves.new("face lettering", "FONT")
        data.body = text
        data.font = bpy.data.fonts.load(str(font), check_existing=True)
        data.resolution_u = 5
        o = bpy.data.objects.new("face lettering", data)
        bpy.context.scene.collection.objects.link(o)
        ev = o.evaluated_get(bpy.context.evaluated_depsgraph_get())
        mesh = ev.to_mesh()
        mesh.calc_loop_triangles()
        co = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
        mesh.vertices.foreach_get("co", co)
        tris = np.empty(len(mesh.loop_triangles) * 3, dtype=np.int64)
        mesh.loop_triangles.foreach_get("vertices", tris)
        _LETTERS[key] = co.reshape(-1, 3)[:, :2][tris.reshape(-1, 3)]
        ev.to_mesh_clear()
        bpy.data.objects.remove(o)
        bpy.data.curves.remove(data)
    return _LETTERS[key]


def _cap(font=LETTERING):
    """The font's capitals' height in its own units."""
    tris = _letters("H", font)
    return float(tris[..., 1].max() - tris[..., 1].min())


def _width(text, font=LETTERING):
    """A line's width in its font's capitals' heights."""
    tris = _letters(text, font)
    return float(tris[..., 0].max() - tris[..., 0].min()) / _cap(font) if len(tris) else 0.0


def _blur(a, r):
    """A Gaussian's likeness: three box blurs of `r` pixels each way."""
    r = max(1, int(r))
    for axis in (0, 1):
        n = a.shape[axis]
        pad = [(0, 0)] * a.ndim
        pad[axis] = (r + 1, r)
        for _ in range(3):
            c = np.cumsum(np.pad(a, pad), axis=axis)
            a = (np.take(c, np.arange(2 * r + 1, 2 * r + 1 + n), axis=axis)
                 - np.take(c, np.arange(n), axis=axis)) / (2 * r + 1)
    return a


class Face:
    """A lit face in the board's style: dark glass, shapes and Barlow
    lettering with soft edges, and a bloom (what `bloom` marks, added
    blurred at the end). Pixels top row first, sRGB, as `image` takes them;
    x across, y down."""

    def __init__(self, w, h, back="back"):
        self.w, self.h = int(w), int(h)
        self.p = np.zeros((self.h, self.w, 3), dtype=np.float32) + face_ink(back)
        self.glow = np.zeros_like(self.p)

    def _grid(self, x0, y0, x1, y1):
        """The pixels' centres in a box, clipped to the face."""
        xa, ya = max(0, int(math.floor(x0)) - 1), max(0, int(math.floor(y0)) - 1)
        xb, yb = min(self.w, int(math.ceil(x1)) + 1), min(self.h, int(math.ceil(y1)) + 1)
        if xb <= xa or yb <= ya:
            return None
        yy, xx = np.mgrid[ya:yb, xa:xb].astype(np.float32) + 0.5
        return (slice(ya, yb), slice(xa, xb)), xx, yy

    def _paint(self, where, cover, colour, bloom):
        c = cover[..., None]
        self.p[where] = self.p[where] * (1 - c) + colour * c
        if bloom:
            self.glow[where] = np.maximum(self.glow[where], colour * c * bloom)

    def rrect(self, box, radius, fill=None, line=None, width=2.0, bloom=0.0):
        """A rounded rectangle (x0, y0, x1, y1), filled and/or outlined (the
        line inside its edge)."""
        x0, y0, x1, y1 = box
        g = self._grid(x0, y0, x1, y1)
        if g is None:
            return
        where, xx, yy = g
        r = min(radius, (x1 - x0) / 2, (y1 - y0) / 2)
        qx = np.abs(xx - (x0 + x1) / 2) - ((x1 - x0) / 2 - r)
        qy = np.abs(yy - (y0 + y1) / 2) - ((y1 - y0) / 2 - r)
        d = np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r
        if fill is not None:
            self._paint(where, np.clip(0.5 - d, 0, 1), fill, 0.0 if line is not None else bloom)
        if line is not None:
            self._paint(where, np.clip(width / 2 + 0.5 - np.abs(d + width / 2), 0, 1), line, bloom)

    def line(self, points, width, colour, bloom=0.0):
        """A polyline `width` wide."""
        for (ax, ay), (bx, by) in zip(points, points[1:]):
            g = self._grid(min(ax, bx) - width, min(ay, by) - width, max(ax, bx) + width, max(ay, by) + width)
            if g is None:
                continue
            where, xx, yy = g
            dx, dy = bx - ax, by - ay
            t = np.clip(((xx - ax) * dx + (yy - ay) * dy) / max(dx * dx + dy * dy, 1e-9), 0, 1)
            d = np.hypot(xx - ax - t * dx, yy - ay - t * dy) - width / 2
            self._paint(where, np.clip(0.5 - d, 0, 1), colour, bloom)

    def sector(self, cx, cy, r, width, a0, a1, colour, bloom=0.0):
        """A ring's sector, its middle `r` from (cx, cy), from `a0` to `a1`
        degrees clockwise from straight up."""
        o = r + width
        g = self._grid(cx - o, cy - o, cx + o, cy + o)
        if g is None:
            return
        where, xx, yy = g
        dist = np.hypot(xx - cx, yy - cy)
        off = (np.degrees(np.arctan2(xx - cx, cy - yy)) - (a0 + a1) / 2 + 180) % 360 - 180
        d = np.maximum(np.abs(dist - r) - width / 2, (np.abs(off) - (a1 - a0) / 2) * math.pi / 180 * dist)
        self._paint(where, np.clip(0.5 - d, 0, 1), colour, bloom)

    def polygon(self, points, colour, bloom=0.0):
        """A filled convex polygon."""
        xs, ys = zip(*points)
        g = self._grid(min(xs), min(ys), max(xs), max(ys))
        if g is None:
            return
        where, xx, yy = g
        n = len(points)
        area = sum(points[i][0] * points[(i + 1) % n][1] - points[(i + 1) % n][0] * points[i][1] for i in range(n))
        d = np.full(xx.shape, -np.inf, dtype=np.float32)
        for i in range(n):
            (ax, ay), (bx, by) = points[i], points[(i + 1) % n]
            ex, ey = bx - ax, by - ay
            d = np.maximum(d, math.copysign(1, area) * ((xx - ax) * ey - (yy - ay) * ex) / math.hypot(ex, ey))
        self._paint(where, np.clip(0.5 - d, 0, 1), colour, bloom)

    def text(self, x, y, words, size, colour, anchor="left", font=LETTERING, bloom=0.0, spacing=1.3):
        """Lettering, `size` its capitals' height in pixels, (x, y) the first
        line's baseline at its start (`left`), middle (`centre`) or end
        (`right`); further lines `spacing` sizes down."""
        scale = size / _cap(font)
        for k, words_line in enumerate(words.split("\n")):
            tris = _letters(words_line, font)
            if not len(tris):
                continue
            lo, hi = tris[..., 0].min(), tris[..., 0].max()
            start = {"left": x, "centre": x - (hi - lo) * scale / 2, "right": x - (hi - lo) * scale}[anchor]
            self._triangles(start + (tris[..., 0] - lo) * scale, y + k * size * spacing - tris[..., 1] * scale,
                            colour, bloom)

    def centred(self, box, words, size, colour, font=LETTERING, bloom=0.0, spacing=1.3):
        """Lettering centred in a box, its lines together."""
        x0, y0, x1, y1 = box
        lines = words.count("\n") + 1
        top = (y0 + y1) / 2 - (size + (lines - 1) * size * spacing) / 2
        self.text((x0 + x1) / 2, top + size, words, size, colour, "centre", font, bloom, spacing)

    def _triangles(self, px, py, colour, bloom, ss=4):
        """Fill triangles (rows of px, py), `ss` by `ss` samples a pixel."""
        g = self._grid(px.min(), py.min(), px.max(), py.max())
        if g is None:
            return
        where, xx, yy = g
        h, w = xx.shape
        x0, y0 = where[1].start, where[0].start
        mask = np.zeros((h * ss, w * ss), dtype=bool)
        for (ax, bx, cx), (ay, by, cy) in zip(px, py):
            if abs((bx - ax) * (cy - ay) - (by - ay) * (cx - ax)) < 1e-6:
                continue
            i0 = max(0, int((min(ay, by, cy) - y0) * ss))
            i1 = min(h * ss, int(math.ceil((max(ay, by, cy) - y0) * ss)) + 1)
            j0 = max(0, int((min(ax, bx, cx) - x0) * ss))
            j1 = min(w * ss, int(math.ceil((max(ax, bx, cx) - x0) * ss)) + 1)
            if i1 <= i0 or j1 <= j0:
                continue
            sx, sy = np.meshgrid(x0 + (np.arange(j0, j1) + 0.5) / ss, y0 + (np.arange(i0, i1) + 0.5) / ss)
            e0 = (bx - ax) * (sy - ay) - (by - ay) * (sx - ax)
            e1 = (cx - bx) * (sy - by) - (cy - by) * (sx - bx)
            e2 = (ax - cx) * (sy - cy) - (ay - cy) * (sx - cx)
            mask[i0:i1, j0:j1] |= ((e0 >= 0) & (e1 >= 0) & (e2 >= 0)) | ((e0 <= 0) & (e1 <= 0) & (e2 <= 0))
        self._paint(where, mask.reshape(h, ss, w, ss).mean(axis=(1, 3)).astype(np.float32), colour, bloom)

    def done(self, blur=6):
        """The face with its bloom, as `image` takes it."""
        rgba = np.ones((self.h, self.w, 4), dtype=np.float32)
        rgba[..., :3] = np.clip(self.p + _blur(self.glow, blur), 0, 1)
        return rgba


def fitted(words, size, width, font=LETTERING):
    """`size`, or smaller so the widest of the lines fits `width`."""
    return min(size, width / max(_width(line, font) for line in words.split("\n")))


def clan_lamp(words, colour, lit, w=256, h=256):
    """A lamp's lens (the board's strip and master lamps): lit, a rounded
    field in its colour, edged bright, white words; dark, its edge and words
    faint."""
    f = Face(w, h)
    box = (w * 0.04, h * 0.06, w * 0.96, h * 0.94)
    c = face_ink(colour)
    if lit:
        f.rrect(box, h * 0.09, fill=c * 0.28, line=c, width=h * 0.03, bloom=1.0)
    else:
        f.rrect(box, h * 0.09, fill=c * 0.06, line=c * 0.3, width=h * 0.022)
    lines = words.count("\n") + 1
    size = fitted(words, h * (0.3 if lines == 1 else 0.22), w * 0.8)
    f.centred(box, words, size, face_ink("white") if lit else c * 0.45)
    return f.done(5)


def clan_key(word, w=192, h=192, lit=False, colour=None):
    """A touch key's face: a rounded outline, its word lit blue, a warning
    key's red (the board's), or in `colour`; `lit`, the key of what is
    shown, filled and edged bright, its word white."""
    f = Face(w, h)
    marked = colour or word in WARNING_KEYS
    c = face_ink(colour or ("red" if word in WARNING_KEYS else "blue"))
    box = (w * 0.05, h * 0.05, w * 0.95, h * 0.95)
    if lit:
        f.rrect(box, h * 0.12, fill=c * 0.3, line=c, width=h * 0.03, bloom=1.0)
    else:
        f.rrect(box, h * 0.12, fill=face_ink("back", 1.7), line=c * 0.55, width=h * 0.022, bloom=0.35)
    ink = face_ink("white") if lit else (c * 0.9 if marked else face_ink("ink"))
    lines = word.count("\n") + 1
    f.centred(box, word, fitted(word, h * (0.3 if lines == 1 else 0.22), w * 0.8), ink)
    return f.done(4)


def clan_standby_face(w=900, h=312):
    """The standby display's page as a placeholder (the owner, 2026-10-30:
    the radio's use and the status feed, the Inner Sphere dash's LOG page):
    the channel, RX and TX and who is heard over the combat log, newest
    first. Not the runtime's page (the handover's step 4)."""
    f = Face(w, h)
    f.text(w * 0.03, h * 0.2, "CH", h * 0.09, face_ink("ink"), font=SEMIBOLD)
    f.text(w * 0.09, h * 0.2, "144", h * 0.12, face_ink("white"))
    for k, (word, colour, lit) in enumerate((("RX", "green", True), ("TX", "amber", False))):
        box = (w * (0.22 + k * 0.08), h * 0.05, w * (0.285 + k * 0.08), h * 0.24)
        c = face_ink(colour)
        f.rrect(box, h * 0.03, fill=c * (0.3 if lit else 0.08), line=c, width=h * 0.012, bloom=1.0 if lit else 0.0)
        f.centred(box, word, h * 0.08, face_ink("white") if lit else c * 0.5)
    f.text(w * 0.97, h * 0.2, "LM3  KIT FOX", h * 0.09, face_ink("green"), "right", SEMIBOLD)
    f.line([(w * 0.03, h * 0.31), (w * 0.97, h * 0.31)], 2, face_ink("dim"))
    for k, (time, words, colour) in enumerate((("02:14", "LM3  ENGAGING T1", "ink"), ("02:09", "T2 DESTROYED", "green"),
                                              ("01:58", "LEFT TORSO ARMOUR 40%", "amber"),
                                              ("01:41", "NAV ALPHA REACHED", "ink"))):
        y = h * (0.47 + k * 0.155)
        f.text(w * 0.03, y, time, h * 0.085, face_ink("dim", 1.8), font=SEMIBOLD)
        f.text(w * 0.15, y, words, h * 0.085, face_ink(colour, 1.0 if k == 0 else 0.75), font=SEMIBOLD)
    return f.done(4)


def clan_scratchpad(w=440, h=104):
    """The keypad's scratchpad (the runtime's, `Show::Scan`)."""
    f = Face(w, h)
    f.rrect((w * 0.02, h * 0.08, w * 0.98, h * 0.92), h * 0.12, fill=face_ink("back", 1.6), line=face_ink("dim"),
            width=h * 0.03)
    f.text(w * 0.07, h * 0.68, "WPT 3  >", h * 0.38, face_ink("white"))
    return f.done(3)


def clan_stack_face(w=800, h=400):
    """The lance's page (the runtime's, `Show::Lance`)."""
    f = Face(w, h)
    f.text(w * 0.04, h * 0.17, "LANCE", h * 0.1, face_ink("ink"))
    for k, (who, order, colour) in enumerate((("LM2  NOVA", "FORM ON ME", "green"),
                                              ("LM3  KIT FOX", "ATTACK T1", "amber"), ("LM4  ADDER", "HOLD", "blue"))):
        y = h * (0.42 + k * 0.22)
        f.text(w * 0.04, y, who, h * 0.1, face_ink("white"))
        f.text(w * 0.55, y, order, h * 0.095, face_ink(colour), font=SEMIBOLD)
    return f.done(4)


def clan_mech(f, x0, y0, s, sections):
    """A Mech's front schematic, each section filled by its armour (the
    MFD mock's)."""
    boxes = {"HD": (-0.12, 0, 0.12, 0.13), "CT": (-0.18, 0.15, 0.18, 0.55), "LT": (0.2, 0.17, 0.42, 0.5),
             "RT": (-0.42, 0.17, -0.2, 0.5), "LA": (0.44, 0.15, 0.6, 0.7), "RA": (-0.6, 0.15, -0.44, 0.7),
             "LL": (0.04, 0.58, 0.26, 1.0), "RL": (-0.26, 0.58, -0.04, 1.0)}
    for k, (a, b, c, e) in boxes.items():
        v = sections[k]
        colour = face_ink("blue" if v > 0.6 else "amber" if v > 0.25 else "red")
        f.rrect((x0 + a * s, y0 + b * s, x0 + c * s, y0 + e * s), s * 0.006, fill=colour * (0.25 + 0.45 * v),
                line=colour, width=s * 0.008, bloom=1.0 if v <= 0.25 else 0.0)


def clan_mfd(w=2048, h=880):
    """The large MFD's page as a placeholder (the owner's brief, the MFD
    mock): your own Mech on the left, the map in the middle, the target on
    the right, the moment's item called out in amber. Not the runtime's page
    (the handover's step 4)."""
    f = Face(w, h)
    u = h / 768
    left, right = w * 0.2734, w * (1 - 0.2734)
    for x in (left, right):
        f.line([(x, 40 * u), (x, h - 40 * u)], 2 * u, face_ink("dim"))
    for x0, x1 in ((0, left), (left, right), (right, w)):
        for cx, cy, sx, sy in ((x0 + 16 * u, 16 * u, 1, 1), (x1 - 16 * u, 16 * u, -1, 1),
                               (x0 + 16 * u, h - 16 * u, 1, -1), (x1 - 16 * u, h - 16 * u, -1, -1)):
            f.line([(cx + 28 * u * sx, cy), (cx, cy), (cx, cy + 28 * u * sy)], 3 * u, face_ink("line"))
    # The map: contours, a grid, range rings, the view cone, contacts.
    mx, my = w / 2, h - 150 * u
    for i in range(10):
        pts = []
        for a in range(0, 361, 8):
            t = math.radians(a)
            r = (120 + i * 55) * u + 18 * u * math.sin(3 * t + i) + 10 * u * math.sin(7 * t + 2 * i)
            pts.append((mx + 260 * u + r * math.cos(t) * 1.3, 180 * u + r * math.sin(t) * 0.8))
        run = []
        for x, y in pts + [(-1.0, 0.0)]:   # each run of the loop inside the map
            if left < x < right:
                run.append((x, y))
            elif run:
                f.line(run, 2 * u, face_ink("faint", 1.3))
                run = []
    for x in np.arange(left, right, 64 * u):
        f.line([(x, 0), (x, h)], u, face_ink("faint"))
    for y in np.arange(0, h, 64 * u):
        f.line([(left, y), (right, y)], u, face_ink("faint"))
    for r, label in ((200, "300"), (400, "600"), (600, "900")):
        f.sector(mx, my, r * u, 2 * u, -70, 70, face_ink("dim"))
        f.text(mx + r * u * math.cos(math.radians(-62)) + 6 * u, my + r * u * math.sin(math.radians(-62)) + 20 * u,
               label, 20 * u, face_ink("dim"), font=SEMIBOLD)
    cone = (mx, my), (mx - 330 * u, my - 560 * u), (mx + 330 * u, my - 560 * u)
    f.line([cone[0], cone[1], cone[2], cone[0]], 2.5 * u, face_ink("line", 0.6), 0.5)
    for tri in (((mx, my - 30 * u), (mx - 22 * u, my + 22 * u), (mx, my + 10 * u)),
                ((mx, my - 30 * u), (mx, my + 10 * u), (mx + 22 * u, my + 22 * u))):
        f.polygon(list(tri), face_ink("white"), 0.6)
    for x, y, hostile, name in ((mx + 150, my - 420, True, "T1"), (mx - 260, my - 300, True, ""),
                                (mx + 380, my - 210, True, ""), (mx - 120, my - 80, False, "LM2"),
                                (mx + 90, my - 60, False, "LM3")):
        x, y = mx + (x - mx) * u, my + (y - my) * u
        c = face_ink("red" if hostile else "blue")
        f.line([(x, y - 16 * u), (x - 14 * u, y + 12 * u), (x + 14 * u, y + 12 * u), (x, y - 16 * u)], 4 * u, c, 1.0)
        if name:
            f.text(x + 22 * u, y + 6 * u, name, 22 * u, c)
    tx, ty = mx + 150 * u, my - 420 * u
    for sx in (-1, 1):
        for sy in (-1, 1):
            f.line([(tx + 18 * u * sx, ty + 34 * u * sy), (tx + 34 * u * sx, ty + 34 * u * sy),
                    (tx + 34 * u * sx, ty + 18 * u * sy)], 4 * u, face_ink("amber"), 1.0)
    nav = (mx - 186 * u, 120 * u)
    f.line([(nav[0], nav[1] - 14 * u), (nav[0] + 14 * u, nav[1]), (nav[0], nav[1] + 14 * u), (nav[0] - 14 * u, nav[1]),
            (nav[0], nav[1] - 14 * u)], 3 * u, face_ink("ink"))
    f.text(mx - 162 * u, 130 * u, "NAV ALPHA  1.2 KM", 22 * u, face_ink("ink"), font=SEMIBOLD)
    f.text(left + 24 * u, 50 * u, "TACTICAL", 26 * u, face_ink("ink"))
    f.text(right - 24 * u, 50 * u, "HDG 298", 26 * u, face_ink("ink"), "right")
    # Your own Mech, its heat, armour and speed.
    f.text(28 * u, 60 * u, "TIMBER WOLF  PRIME", 34 * u, face_ink("white"))
    clan_mech(f, left / 2, 110 * u, 380 * u, {"HD": 1, "CT": 0.82, "LT": 0.9, "RT": 0.55, "LA": 1, "RA": 0.7, "LL": 0.95,
                                              "RL": 0.9})
    for i, (label, value, frac, colour) in enumerate((("HEAT", "42%", 0.42, "amber"), ("ARMOUR", "81%", 0.81, "blue"),
                                                      ("SPEED", "64", 0.71, "blue"))):
        y = 560 * u + i * 62 * u
        f.text(30 * u, y + 32 * u, label, 24 * u, face_ink("ink"), font=SEMIBOLD)
        f.rrect((160 * u, y + 10 * u, left - 100 * u, y + 34 * u), 2 * u, line=face_ink("dim"), width=2 * u)
        f.rrect((163 * u, y + 13 * u, 163 * u + (left - 266 * u) * frac, y + 31 * u), 2 * u, fill=face_ink(colour),
                bloom=0.6)
        f.text(left - 30 * u, y + 32 * u, value, 26 * u, face_ink("white"), "right")
    # The target, and the moment's call-out: its left arm nearly through.
    f.text(right + 28 * u, 60 * u, "T1  MAD DOG", 34 * u, face_ink("white"))
    f.text(right + 30 * u, 100 * u, "RNG 412 M   CLOSING", 24 * u, face_ink("ink"), font=SEMIBOLD)
    clan_mech(f, (right + w) / 2, 130 * u, 370 * u, {"HD": 0.9, "CT": 0.6, "LT": 0.45, "RT": 0.8, "LA": 0.08, "RA": 0.9,
                                                     "LL": 0.7, "RL": 0.85})
    call = (right + 40 * u, 560 * u, w - 30 * u, 710 * u)
    f.rrect(call, 4 * u, fill=face_ink("amber", 0.16), line=face_ink("amber"), width=5 * u, bloom=1.0)
    f.text(call[0] + 22 * u, call[1] + 60 * u, "LEFT ARM  8%", 44 * u, face_ink("amber"))
    f.text(call[0] + 22 * u, call[1] + 116 * u, "AIM: ER LARGE LASER READY", 26 * u, face_ink("white"), font=SEMIBOLD)
    f.line([(call[0] + 300 * u, call[1]), ((right + w) / 2 + 0.52 * 370 * u, 130 * u + 0.7 * 370 * u)], 4 * u,
           face_ink("amber"), 1.0)
    # The weapon groups along the map's foot.
    for i, (weapon, ready) in enumerate((("ER LL", True), ("ER LL", True), ("SRM 6", True), ("LRM 20", False),
                                        ("MG", True))):
        x = left + 40 * u + i * (right - left - 80 * u) / 5
        box = (x, h - 64 * u, x + (right - left - 80 * u) / 5 - 18 * u, h - 22 * u)
        f.rrect(box, 3 * u, line=face_ink("blue" if ready else "dim"), width=3 * u, bloom=0.4 if ready else 0.0)
        f.centred(box, weapon, 22 * u, face_ink("white" if ready else "dim"))
    return f.done(int(8 * u))


WING_PAGES = {
    "left": [("REACTOR", 0.92, "blue"), ("COOLANT", 0.64, "blue"), ("JUMP JETS", 1.0, "blue"), ("MASC", 0.0, "dim")],
    "right": [("LRM 20", 0.55, "blue"), ("SRM 6", 0.8, "blue"), ("MG", 0.35, "amber"), ("ECM", 1.0, "blue")],
}


def clan_wing(side, w=1024, h=760, heat=0.42):
    """A wing's page as a placeholder (the board's): four rows, a label and
    its bar; along its top the heat (the owner, 2026-10-30: "a pair of thin
    bars along the tops of each of the stepped wings ... blue at low
    temperatures, shifting to yellow at 50% heat and to red at 75%"),
    filling inward from the band's outer ends toward the large MFD (the
    owner, 2026-10-31)."""
    f = Face(w, h)
    y0, y1 = h * 0.03, h * 0.05
    f.rrect((w * 0.05, y0, w * 0.95, y1), 2, line=face_ink("dim"), width=2)
    span = w * 0.9 * heat
    colour = face_ink("blue" if heat < 0.5 else "amber" if heat < 0.75 else "red")
    f.rrect((w * 0.05, y0, w * 0.05 + span, y1) if side == "left" else (w * 0.95 - span, y0, w * 0.95, y1), 2,
            fill=colour, bloom=0.9)
    rows = WING_PAGES[side]
    pitch = h * 0.8 / len(rows)
    for i, (label, frac, colour) in enumerate(rows):
        y = h * 0.12 + i * pitch
        f.text(w * 0.05, y + pitch * 0.55, label, pitch * 0.3, face_ink("ink"), font=SEMIBOLD)
        f.rrect((w * 0.36, y + pitch * 0.25, w * 0.95, y + pitch * 0.65), 3, line=face_ink("dim"), width=3)
        if frac:
            f.rrect((w * 0.365, y + pitch * 0.29, w * (0.365 + 0.58 * frac), y + pitch * 0.61), 2,
                    fill=face_ink(colour), bloom=0.5)
    for x0, x1 in ((0, w),):
        for cx, cy, sx, sy in ((x0 + 14, 14, 1, 1), (x1 - 14, 14, -1, 1), (x0 + 14, h - 14, 1, -1), (x1 - 14, h - 14, -1, -1)):
            f.line([(cx + 24 * sx, cy), (cx, cy), (cx, cy + 24 * sy)], 3, face_ink("line"))
    return f.done(6)


# ------------------------------------------------------- the Clan pieces

def _plate(name, w, h, frame=0.5, depth=1.2):
    """A lit panel's mount (the board's `panel`): a moulded gloss plate
    `depth` deep, a brushed frame inlaid round its face 0.1 proud. Returns
    where the lit faces stand, 0.2 proud of the plate: the frame stays
    behind them and far behind their glow card's plane (0.6 in front,
    `GLOW_LIFT`)."""
    moulded(f"{name} plate", (0, -depth / 2, 0), (w + 2 * frame + 1.4, depth, h + 2 * frame + 1.4), "gloss", 0.4,
            levels=1)
    for x, z, bw, bh in ((0, (h + frame) / 2, w + 2 * frame, frame), (0, -(h + frame) / 2, w + 2 * frame, frame),
                         ((w + frame) / 2, 0, frame, h), (-(w + frame) / 2, 0, frame, h)):
        box(f"{name} frame", (x, -depth, z), (bw, 0.2, bh), "brushed", 0.05)
    return -depth - 0.2


def _lit(name, loc, w, h, face, strength=1.6, mat_name=None):
    """A lit face on a plate: a quad lit through its own image."""
    key = mat_name or name
    return quad(name, loc, w, h, textured_glow(key, image(key, face), strength))


# The band (the board's V3): its radius from the eye, the large MFD's half
# width, the wings' outer edge (azimuths), the foot and the middle's top
# (elevations), all in degrees but the radius.
BAND = {"radius": 66.0, "centre": 26.0, "wings": 50.0, "foot": -36.0, "top": -16.0}
BAND_STEP = 1.2   # the step's half width, degrees: its corners rounded


def _stepped(centre, wing, start):
    """An edge's elevation along the band: `centre` over the middle, easing
    to `wing` from `start` degrees out over 2 BAND_STEP."""
    def at(a):
        t = min(1.0, max(0.0, (abs(a) - start) / (2 * BAND_STEP)))
        return centre + (wing - centre) * t * t * (3 - 2 * t)
    return at


def _band_columns(half, start):
    """Azimuths across the band, every 2 degrees, every quarter through the
    steps (which start `start` out)."""
    cols = set(np.round(np.linspace(-half, half, int(round(half)) + 1), 4))
    step = np.round(np.arange(start, start + 2 * BAND_STEP + 0.01, 0.25), 4)
    cols.update(step)
    cols.update(-step)
    return sorted(float(a) for a in cols if abs(a) <= half)


@piece("clan band")
def clan_band(part="all", step=4.0, rise=0.0):
    """B's band, the design board's V3 ("seamless glass") with the owner's
    change of 2026-10-30, "the left and right side parts ... should be a
    little shorter than the main section": the large MFD in the middle (52
    degrees across and 20 high, 66 from the eye, its top 16 under level:
    `dash_centre`) and a wing either side of it out to 50 degrees
    (`dash_left`, `dash_right`), their top `step` degrees under the middle's
    and their foot `rise` over it; one glass over all three, stepping with
    them; a gloss housing behind them, its foot level on the blade; a
    brushed rail along that foot and edge light along the top. Built about
    the eye. A layout builds it in parts, each screen under its own name:
    `centre` (its screen, the glass, the housing, the rail and the light),
    `left` and `right` (that wing's screen alone); `all` is the whole, for
    review."""
    r, ac, aw, foot, top = (BAND[k] for k in ("radius", "centre", "wings", "foot", "top"))
    whole = part in ("all", "centre")
    wings = {"left": (-aw, -ac), "right": (ac, aw)}
    if whole:
        screen = about_eye("SCREEN_band", r, list(np.linspace(-ac, ac, 53)), lambda a: foot, lambda a: top,
                           textured_glow("screen clan band", image("clan band", clan_mfd(1024, 438)), 2.0), up=20)
        channel(screen, "band")
    for side, (a0, a1) in wings.items():
        if part in ("all", side):
            # **The wing reaches up into its shoulder** (the owner,
            # 2026-11-01: the band's map "on these corners too, with that
            # angled cut to the side panels"): its top follows the glass's
            # step from the MFD's top corner down to its own top (the
            # glass's edge less its margin), and its image grows by the
            # shoulder's rows over the page's, even in elevation, so the
            # page keeps its pixels below them.
            height = (top - step) - (foot + rise)
            px = int(512 * height / (a1 - a0) / math.cos(math.radians(foot + height / 2)))
            rows = int(px * step / height)
            face = np.concatenate([Face(512, rows).done(), clan_wing(side, 512, px)])
            steps = np.round(np.arange(ac, ac + 2 * BAND_STEP + 0.01, 0.25), 4).tolist() + [ac + 2 * BAND_STEP]
            cols = sorted(set(np.round(np.linspace(a0, a1, 25), 4).tolist())
                          | {a if side == "right" else -a for a in steps})
            screen = about_eye("SCREEN_band", r, cols, lambda a: foot + rise, _stepped(top, top - step, ac),
                               textured_glow(f"screen clan wing {side}",
                                             image(f"clan wing {side}", face), 1.6), up=16,
                               v_span=(foot + rise, top))
            channel(screen, "band")
    if not whole:
        return
    edge = 0.6   # the glass past the screens
    cols = _band_columns(aw + edge, ac + edge / 2)
    about_eye("band glass", r - 0.35, cols, _stepped(foot - edge, foot + rise - edge, ac + edge / 2),
              _stepped(top + edge, top - step + edge, ac + edge / 2), glass(), up=8)
    rim = 1.4    # the housing past the screens
    housing = about_eye("band housing", r + 0.7, _band_columns(aw + rim, ac + rim / 2), lambda a: foot - rim,
                        _stepped(top + rim, top - step + rim, ac + rim / 2), "gloss", up=8)
    deep = housing.modifiers.new("deep", "SOLIDIFY")
    deep.thickness, deep.offset = 2.0, -1.0
    curve("band rail", [tuple((r + 0.2) * toward(a, foot - rim - 0.2)) for a in np.linspace(-aw - 1, aw + 1, 51)],
          0.45, "brushed", smooth=False)
    light = _stepped(top + 0.9, top - step + 0.9, ac + 0.5)
    # **The bar is the master warning** (the owner, 2026-11-01): a channel of
    # its own, so the game turns it red, amber or yellow over the band and
    # fades it with the pilot's power-down (`clan_pages::bar`).
    channel(curve("band light", [tuple((r + 0.9) * toward(a, light(a))) for a in _band_columns(aw, ac + 0.5)],
                  0.28, glow("edge blue", EDGE_LIGHT), smooth=False), "band_light")


# ----------------------------------------------------- the brow display
#
# The Kit Fox's (the owner, 2026-12-01: the display belongs over the window,
# but "adapting the Timberwolf's rounded display as-is might not be the
# correct option ... a smaller curved top-mounted display that is better
# suited and sized to that specific role"; then, of the first strip, wrapped
# round the eye as the band is: "we can probably reduce the curve and make
# it a bit wider as well"). A slim strip over the window's brow, one glass
# over three panes: the scope in the middle, the own Mech on the left, the
# target on the right.
#
# **Its curve is its own, not the eye's.** A sheet wrapped round the eye
# keeps one elevation, and a level view draws that as a bow, its ends 19%
# higher than its middle at 33 degrees out. This one is a piece of an
# upright cylinder of `radius`, far larger than its distance from the eye,
# leant toward the pilot: `middle` from the eye at its middle, `tilt` up (the
# elevation of its middle), `half` its half width along the curve and `seam`
# the scope's, `high` its height, all archive units but the tilt. Its foot
# clears the HUD's speed and heat boxes (9.9 to 11.7 degrees up at the
# frame's top corners) and its top, with the housing's rim and rail, the
# HUD's heading box (25.2 up) and compass strip (27.5 up, out to 24.8
# degrees each side); `clan_brow` measures both and says so.
BROW = {"middle": 60.0, "tilt": 18.25, "radius": 170.0, "half": 43.0, "seam": 17.0, "high": 10.0}
BROW_CUT = (8.0, 0.45)    # each pane's outer end: its top falls over this many units, by this share of its height
BROW_PX = 40              # the mock faces' pixels a unit


def _brow_at(s, t, back=0.0):
    """A point of the brow's sheet: `s` along its curve from its middle (+
    to the right), `t` up from its middle line, `back` behind it (away from
    the eye)."""
    d, r, tilt = BROW["middle"], BROW["radius"], math.radians(BROW["tilt"])
    a = s / r
    x = (r + back) * math.sin(a)
    y = d - r + (r + back) * math.cos(a)
    return Vector((x, y * math.cos(tilt) - t * math.sin(tilt), y * math.sin(tilt) + t * math.cos(tilt)))


def _brow_sheet(name, columns, lo, hi, mat, back=0.0, up=10, v_span=None):
    """A sheet of the brow over `columns` (places along its curve, left to
    right), each from height `lo(s)` to `hi(s)`, `back` behind the screens:
    its faces toward the eye, u across from the left, v up (with `v_span`,
    each vertex's height's share of it: a pane whose end is cut keeps its
    picture even in height)."""
    n = up + 1
    verts = [tuple(_brow_at(s, lo(s) + (hi(s) - lo(s)) * j / up, back)) for s in columns for j in range(n)]
    faces = [(i * n + j, (i + 1) * n + j, (i + 1) * n + j + 1, i * n + j + 1)
             for i in range(len(columns) - 1) for j in range(up)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    uv = mesh.uv_layers.new(name="screen")
    s0, s1 = columns[0], columns[-1]
    for poly in mesh.polygons:
        poly.use_smooth = True
        for li in poly.loop_indices:
            i, j = divmod(mesh.loops[li].vertex_index, n)
            s = columns[i]
            t = lo(s) + (hi(s) - lo(s)) * j / up
            v = j / up if v_span is None else (t - v_span[0]) / (v_span[1] - v_span[0])
            uv.data[li].uv = ((s - s0) / (s1 - s0), v)
    return _object(name, mesh, (0, 0, 0), mat)


def _brow_grid(f, u, step=64):
    for x in np.arange(0, f.w, step * u):
        f.line([(x, 0), (x, f.h)], u, face_ink("faint"))
    for y in np.arange(0, f.h, step * u):
        f.line([(0, y), (f.w, y)], u, face_ink("faint"))


def _brow_corners(f, u, x0, y0, x1, y1):
    for cx, cy, sx, sy in ((x0 + 12 * u, y0 + 12 * u, 1, 1), (x1 - 12 * u, y0 + 12 * u, -1, 1),
                           (x0 + 12 * u, y1 - 12 * u, 1, -1), (x1 - 12 * u, y1 - 12 * u, -1, -1)):
        f.line([(cx + 22 * u * sx, cy), (cx, cy), (cx, cy + 22 * u * sy)], 3 * u, face_ink("line"))


def brow_scope(w=1360, h=400, heading=298):
    """The brow's scope as a placeholder: the ground ahead from above, the
    own Mech at its foot's middle, range arcs, the view's cone, contacts,
    the target bracketed, the next nav point."""
    f = Face(w, h)
    u = h / 400
    _brow_grid(f, u)
    mx, my = w / 2, h - 46 * u
    for i in range(8):   # contours
        pts = []
        for a in range(0, 361, 8):
            t = math.radians(a)
            r = (70 + i * 46) * u + 14 * u * math.sin(3 * t + i) + 8 * u * math.sin(7 * t + 2 * i)
            pts.append((mx + 280 * u + r * math.cos(t) * 1.5, 120 * u + r * math.sin(t) * 0.7))
        run = []
        for x, y in pts + [(-1.0, -1.0)]:
            if 0 < x < w and 0 < y < h:
                run.append((x, y))
            elif run:
                f.line(run, 2 * u, face_ink("faint", 1.4))
                run = []
    for r, label in ((110, "300"), (220, "600"), (330, "900")):
        f.sector(mx, my, r * u, 2 * u, -90, 90, face_ink("dim"))
        f.text(mx + r * u + 8 * u, my - 6 * u, label, 17 * u, face_ink("dim", 1.5), font=SEMIBOLD)
    reach = 330 * u
    for s in (-1, 1):
        f.line([(mx, my), (mx + s * reach * math.sin(math.radians(46)), my - reach * math.cos(math.radians(46)))], 2.5 * u,
               face_ink("line", 0.6), 0.5)
    for tri in (((mx, my - 24 * u), (mx - 17 * u, my + 16 * u), (mx, my + 7 * u)),
                ((mx, my - 24 * u), (mx, my + 7 * u), (mx + 17 * u, my + 16 * u))):
        f.polygon(list(tri), face_ink("white"), 0.6)
    for dx, dy, hostile, name in ((120, -250, True, "T1"), (-360, -170, True, ""), (470, -120, True, ""),
                                  (-110, -60, False, "LM2"), (95, -38, False, "LM3")):
        x, y = mx + dx * u, my + dy * u
        c = face_ink("red" if hostile else "blue")
        f.line([(x, y - 14 * u), (x - 12 * u, y + 10 * u), (x + 12 * u, y + 10 * u), (x, y - 14 * u)], 4 * u, c, 1.0)
        if name:
            f.text(x + 20 * u, y + 7 * u, name, 20 * u, c)
    tx, ty = mx + 120 * u, my - 250 * u
    for sx in (-1, 1):
        for sy in (-1, 1):
            f.line([(tx + 16 * u * sx, ty + 30 * u * sy), (tx + 30 * u * sx, ty + 30 * u * sy),
                    (tx + 30 * u * sx, ty + 16 * u * sy)], 4 * u, face_ink("amber"), 1.0)
    nav = (mx - 280 * u, 96 * u)
    f.line([(nav[0], nav[1] - 12 * u), (nav[0] + 12 * u, nav[1]), (nav[0], nav[1] + 12 * u), (nav[0] - 12 * u, nav[1]),
            (nav[0], nav[1] - 12 * u)], 3 * u, face_ink("ink"))
    f.text(nav[0] + 22 * u, nav[1] + 8 * u, "NAV ALPHA  1.2 KM", 20 * u, face_ink("ink"), font=SEMIBOLD)
    f.text(26 * u, 44 * u, "TAC", 24 * u, face_ink("ink"))
    f.text(w - 26 * u, 44 * u, f"HDG {heading:03d}", 24 * u, face_ink("ink"), "right")
    _brow_corners(f, u, 0, 0, w, h)
    return f.done(int(6 * u))


def _brow_bar(f, u, x0, x1, y, label, value, frac, colour):
    f.text(x0, y + 22 * u, label, 21 * u, face_ink("ink"), font=SEMIBOLD)
    f.rrect((x0 + 96 * u, y, x1 - 64 * u, y + 24 * u), 2 * u, line=face_ink("dim"), width=2 * u)
    f.rrect((x0 + 99 * u, y + 3 * u, x0 + 99 * u + (x1 - x0 - 166 * u) * frac, y + 21 * u), 2 * u, fill=face_ink(colour),
            bloom=0.6)
    f.text(x1, y + 22 * u, value, 23 * u, face_ink("white"), "right")


def brow_own(w=1040, h=400):
    """The brow's left pane as a placeholder: the own Mech's schematic by
    the scope, its name over its heat and armour and two states outward of
    it, clear of the pane's cut corner (its top left)."""
    f = Face(w, h)
    u = h / 400
    _brow_grid(f, u)
    clan_mech(f, w - 180 * u, 40 * u, 320 * u, {"HD": 1, "CT": 0.82, "LT": 0.9, "RT": 0.55, "LA": 1, "RA": 0.7, "LL": 0.95,
                                                "RL": 0.9})
    x0, x1 = 44 * u, w - 410 * u
    f.text(x1, 58 * u, "KIT FOX", 30 * u, face_ink("white"), "right")
    f.text(x1, 92 * u, "PRIME  30 T", 19 * u, face_ink("ink"), "right", SEMIBOLD)
    _brow_bar(f, u, x0, x1, 196 * u, "HEAT", "42%", 0.42, "amber")
    _brow_bar(f, u, x0, x1, 256 * u, "ARMOUR", "81%", 0.81, "blue")
    for k, (word, colour) in enumerate((("PWR  ON", "blue"), ("COOL  OK", "blue"))):
        box = (x0 + k * 170 * u, 322 * u, x0 + 150 * u + k * 170 * u, 366 * u)
        f.rrect(box, 4 * u, line=face_ink(colour), width=3 * u, bloom=0.4)
        f.centred(box, word, 20 * u, face_ink("white"))
    _brow_corners(f, u, 0, 0, w, h)
    return f.done(int(6 * u))


def brow_target(w=1040, h=400):
    """The brow's right pane as a placeholder: the target's schematic by the
    scope, its name, range and closing, the moment's call-out and its armour
    outward of it, clear of the pane's cut corner (its top right)."""
    f = Face(w, h)
    u = h / 400
    _brow_grid(f, u)
    clan_mech(f, 180 * u, 40 * u, 320 * u, {"HD": 0.9, "CT": 0.6, "LT": 0.45, "RT": 0.8, "LA": 0.08, "RA": 0.9, "LL": 0.7,
                                            "RL": 0.85})
    x, x1 = 410 * u, w - 44 * u
    f.text(x, 58 * u, "T1  MAD DOG", 30 * u, face_ink("white"))
    f.text(x, 126 * u, "412 M", 42 * u, face_ink("white"))
    f.text(x + 150 * u, 124 * u, "CLOSING", 19 * u, face_ink("ink"), font=SEMIBOLD)
    call = (x, 170 * u, x1, 244 * u)
    f.rrect(call, 4 * u, fill=face_ink("amber", 0.16), line=face_ink("amber"), width=4 * u, bloom=1.0)
    f.text(call[0] + 16 * u, call[1] + 50 * u, "LEFT ARM  8%", 34 * u, face_ink("amber"))
    f.line([(call[0], call[1] + 38 * u), (180 * u + 0.52 * 320 * u, 40 * u + 0.5 * 320 * u)], 4 * u, face_ink("amber"), 1.0)
    _brow_bar(f, u, x, x1, 272 * u, "ARMOUR", "61%", 0.61, "amber")
    box = (x, 322 * u, x + 150 * u, 366 * u)
    f.rrect(box, 4 * u, line=face_ink("red"), width=3 * u, bloom=0.4)
    f.centred(box, "HOSTILE", 20 * u, face_ink("white"))
    _brow_corners(f, u, 0, 0, w, h)
    return f.done(int(6 * u))


@piece("clan brow")
def clan_brow(part="all", radius=None):
    """**The Kit Fox's brow display**: a slim strip over the window, 86 along
    its gentle curve and 10 high (`BROW`): the scope in the middle
    (`dash_centre`, 34 across) and a pane either side of it (`dash_left`,
    the own Mech; `dash_right`, the target), each pane's outer end cut down
    from its top (`BROW_CUT`) as the visor's own ends narrow; one glass over
    the three, a gloss housing behind, a brushed rail along the top, and the
    master warning's line of light along the foot, over the window, where it
    is seen without a glance. Built about the eye, in parts as the band is:
    `centre` (its screen, the glass, the housing, the rail and the light),
    `left` and `right` (that pane's screen alone); `all` for review.
    `radius` sets the curve's for a look at another (every part given the
    same)."""
    if radius:
        BROW["radius"] = float(radius)
    half, seam, high = (BROW[k] for k in ("half", "seam", "high"))
    over, share = BROW_CUT
    foot, top = -high / 2, high / 2

    def cut(edge=0.0):
        """The strip's top along it: level, then down over each outer end."""
        return lambda s: top + edge - high * share * min(1.0, max(0.0, (abs(s) - (half - over)) / over))

    def columns(s0, s1):
        cols = set(np.round(np.linspace(s0, s1, int(round((s1 - s0) / 1.5)) + 1), 4))
        cols.update(c for c in (-half + over, half - over, -seam, seam) if s0 <= c <= s1)
        return sorted(float(c) for c in cols)

    whole = part in ("all", "centre")
    if whole:
        face = brow_scope(int(2 * seam * BROW_PX), int(high * BROW_PX))
        screen = _brow_sheet("SCREEN_band", columns(-seam, seam), lambda s: foot, lambda s: top,
                             textured_glow("screen clan brow", image("clan brow scope", face), 2.0))
        channel(screen, "band")
    for side, (s0, s1) in {"left": (-half, -seam), "right": (seam, half)}.items():
        if part in ("all", side):
            face = (brow_own if side == "left" else brow_target)(int((half - seam) * BROW_PX), int(high * BROW_PX))
            screen = _brow_sheet("SCREEN_band", columns(s0, s1), lambda s: foot, cut(),
                                 textured_glow(f"screen clan brow {side}", image(f"clan brow {side}", face), 1.6),
                                 v_span=(foot, top))
            channel(screen, "band")
    if not whole:
        return
    edge, rim = 0.5, 1.2    # the glass and the housing past the screens
    _brow_sheet("brow glass", columns(-half - edge, half + edge), lambda s: foot - edge, cut(edge), glass(), back=-0.35, up=8)
    housing = _brow_sheet("brow housing", columns(-half - rim, half + rim), lambda s: foot - rim, cut(rim), "gloss", back=0.7,
                          up=8)
    deep = housing.modifiers.new("deep", "SOLIDIFY")
    deep.thickness, deep.offset = 2.4, -1.0
    crest = cut(rim + 0.2)
    curve("brow rail", [tuple(_brow_at(s, crest(s), 0.2)) for s in columns(-half - 1, half + 1)], 0.4, "brushed", smooth=False)
    # The master warning's bar, as the band's (`clan_pages::bar`): along the
    # foot here, the edge the pilot looks out under.
    channel(curve("band light", [tuple(_brow_at(s, foot - 0.8, 0.9)) for s in np.linspace(-half, half, 67)], 0.28,
                  glow("edge blue", EDGE_LIGHT), smooth=False), "band_light")
    # Where it stands in the pilot's level view, against the HUD: a point's
    # height up the view is tan(elevation) / cos(azimuth), the HUD's the
    # same at its own places.
    def seen(p):
        return math.degrees(math.atan2(p.x, p.y)), p.z / p.y
    up_view = lambda degrees: math.tan(math.radians(degrees))
    outer = [seen(_brow_at(s, cut(rim + 0.4)(s), 0.2)) for s in np.linspace(-half - rim, half + rim, 201)]
    under = [seen(_brow_at(s, foot - rim, 0.7)) for s in np.linspace(-half - rim, half + rim, 201)]
    box = max(h for a, h in outer if abs(a) < 3.0)
    strip = max(h for a, h in outer if abs(a) < 24.8)
    low = min(h for a, h in under if 12.5 < abs(a) < 17.5)
    print(f"kit: the brow in the level view: its ends {max(abs(a) for a, _ in outer):.1f} degrees out; under the HUD's "
          f"heading box by {math.degrees(math.atan(up_view(25.2))) - math.degrees(math.atan(box)):.1f} degrees and its "
          f"compass strip by {27.5 - math.degrees(math.atan(strip)):.1f}; over its speed and heat boxes by "
          f"{math.degrees(math.atan(low)) - 11.7:.1f}; its highest point {math.degrees(math.atan(max(h for _, h in outer))):.1f} "
          f"up the view (the view's top is 30)")


# ----------------------------------------------- the overhead displays
#
# The Warhawk's (the owner, 2026-12-22, of its option C, the band below the
# window: "I would like to have a few displays present in the section above
# where the slim strip was previously placed. You're welcome to design and
# add a few new clan display elements"). They stand between the window's top
# and the HUD's heading box and compass strip, where the Mech's own roof hides
# the world, and show what no page of the band does: the heat the next salvo
# brings, what stands all round the Mech, each arm's barrels charging, the
# way to the next nav point. Drawn on a sheet as the brow is (`_brow_at`), each
# design with its own curve; every shape an outline of knots along it.

FACE_INK["yellow"] = (255, 222, 70)   # the runtime's heat from half (`clan_pages::YELLOW`)
OVER_PX = 40   # the mock faces' pixels a unit

# **They end 31 degrees out.** With the band below the window, Active draws the
# HUD's weapons table at the view's top right, from 31.4 degrees out and 15 to
# 28 up (measured on a still of the Timber Wolf's, 2026-12-22): the table
# stands beside them on the dark roof.
OVERHEAD = {
    # Three hoods, each its own glass and housing, turned in to the pilot.
    "hoods": {"middle": 60.0, "tilt": 18.0, "radius": 105.0,
              "glasses": [{"at": (-30.0, -14.6), "foot": [(0, -4.4)], "top": [(-30.0, 1.6), (-27.0, 4.6)]},
                          {"at": (-11.6, 11.6), "foot": [(0, -4.4)], "top": [(-11.6, 2.8), (-9.8, 4.6), (9.8, 4.6), (11.6, 2.8)]},
                          {"at": (14.6, 30.0), "foot": [(0, -4.4)], "top": [(27.0, 4.6), (30.0, 1.6)]}],
              "screens": {"left": (-30.0, -14.6), "centre": (-11.6, 11.6), "right": (14.6, 30.0)}},
    # One ribbon, half as high as the Kit Fox's strip.
    "ribbon": {"middle": 60.0, "tilt": 16.4, "radius": 150.0,
               "glasses": [{"at": (-30.0, 30.0), "foot": [(0, -2.7)], "top": [(-30.0, -0.6), (-26.7, 2.7), (26.7, 2.7), (30.0, -0.6)]}],
               "screens": {"left": (-30.0, -13.2), "centre": (-13.2, 13.2), "right": (13.2, 30.0)}},
    # The band's step turned over: shallow wings, the middle a keystone down
    # between the HUD's speed and heat boxes.
    "keystone": {"middle": 60.0, "tilt": 18.25, "radius": 125.0,
                 "glasses": [{"at": (-30.0, 30.0), "foot": [(-12.4, -1.7), (-9.6, -7.6), (9.6, -7.6), (12.4, -1.7)],
                              "top": [(-30.0, 1.4), (-26.7, 4.7), (26.7, 4.7), (30.0, 1.4)]}],
                 "screens": {"left": (-30.0, -12.4), "centre": (-12.4, 12.4), "right": (12.4, 30.0)}},
}


def _over_at(spec, s, t, back=0.0):
    """A point of an overhead's sheet, as `_brow_at`."""
    d, r, tilt = spec["middle"], spec["radius"], math.radians(spec["tilt"])
    a = s / r
    x, y = (r + back) * math.sin(a), d - r + (r + back) * math.cos(a)
    return Vector((x, y * math.cos(tilt) - t * math.sin(tilt), y * math.sin(tilt) + t * math.cos(tilt)))


def _knots(knots, off=0.0):
    xs, ys = zip(*knots)
    return lambda s: float(np.interp(s, xs, ys)) + off


def _over_columns(s0, s1, *edges):
    cols = set(np.round(np.linspace(s0, s1, int(round((s1 - s0) / 1.5)) + 1), 4))
    cols.update(round(x, 4) for knots in edges for x, _ in knots if s0 < x < s1)
    return sorted(float(c) for c in cols)


def _over_sheet(spec, name, columns, lo, hi, mat, back=0.0, up=8, v_span=None):
    """A sheet over `columns`, as `_brow_sheet`."""
    n = up + 1
    verts = [tuple(_over_at(spec, s, lo(s) + (hi(s) - lo(s)) * j / up, back)) for s in columns for j in range(n)]
    faces = [(i * n + j, (i + 1) * n + j, (i + 1) * n + j + 1, i * n + j + 1)
             for i in range(len(columns) - 1) for j in range(up)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    uv = mesh.uv_layers.new(name="screen")
    for poly in mesh.polygons:
        poly.use_smooth = True
        for li in poly.loop_indices:
            i, j = divmod(mesh.loops[li].vertex_index, n)
            s = columns[i]
            t = lo(s) + (hi(s) - lo(s)) * j / up
            v = j / up if v_span is None else (t - v_span[0]) / (v_span[1] - v_span[0])
            uv.data[li].uv = ((s - columns[0]) / (columns[-1] - columns[0]), v)
    return _object(name, mesh, (0, 0, 0), mat)


# The readouts, each drawn in a box of a face, in units of the sheet (`u`
# pixels to one). Placeholders, of the Prime's own numbers: four ER PPCs at
# 7.5 heat each, 690 m and 2.6 s, two LRM 10s, an ER small laser and a small
# pulse; the sinks shed 4.7 a second; the heat's lines are the simulation's
# (40, 65, 80, 100).

def _over_bar(f, u, x0, y0, x1, y1, frac, colour, ghost=None, ghost_colour="yellow"):
    f.rrect((x0, y0, x1, y1), 0.12 * u, fill=face_ink("faint"), line=face_ink("dim"), width=0.07 * u)
    span = x1 - x0
    if ghost:
        c = face_ink(ghost_colour)
        f.rrect((x0 + span * frac, y0, x0 + span * ghost, y1), 0.08 * u, fill=c * 0.22, line=c, width=0.09 * u, bloom=0.5)
    if frac > 0:
        f.rrect((x0 + 0.1 * u, y0 + 0.1 * u, x0 + span * frac, y1 - 0.1 * u), 0.08 * u, fill=face_ink(colour), bloom=0.6)


def over_heat(f, u, box, heat=34, salvo=30, cut=2.2):
    """HEAT MARGIN: the heat now, and in outline what the selected group's
    next salvo adds, against the lines where the game reacts. Its title stands
    `cut` in from the left, clear of the glass's cut corner."""
    x0, y0, x1, y1 = box
    h = (y1 - y0) / u
    tall = h > 7
    a, b = x0 + 0.8 * u, x1 - 0.8 * u
    top = y0 + (2.0 if tall else 1.45) * u
    f.text(a + cut * u, top, "HEAT", 0.95 * u, face_ink("ink"))
    f.text(a + (cut + 2.7) * u, top, f"{heat}", (1.5 if tall else 1.15) * u, face_ink("white"))
    after = heat + salvo
    f.text(b, top, f"SALVO  {after}", (1.15 if tall else 0.95) * u, face_ink("yellow"), "right")
    by0 = y0 + (3.1 if tall else 2.0) * u
    by1 = by0 + (1.9 if tall else 1.15) * u
    _over_bar(f, u, a, by0, b, by1, heat / 100, "blue", after / 100)
    for line, colour in ((40, "line"), (65, "amber"), (80, "red")):
        x = a + (b - a) * line / 100
        f.line([(x, by0 - 0.25 * u), (x, by1 + 0.25 * u)], 0.12 * u, face_ink(colour), 0.5 if line == 80 else 0.0)
        f.text(x, by1 + 1.05 * u, f"{line}", 0.68 * u, face_ink(colour), "centre", SEMIBOLD)
    if tall:
        f.text(a, by1 + 2.65 * u, "MARGIN  16", 0.9 * u, face_ink("white"))
        f.text(b, by1 + 2.65 * u, "COLD IN  7 S", 0.85 * u, face_ink("ink"), "right", SEMIBOLD)


def _over_contact(f, u, x, y, colour, name="", size=0.62):
    c = face_ink(colour)
    s = size * u
    f.line([(x, y - s), (x - s * 0.9, y + s * 0.75), (x + s * 0.9, y + s * 0.75), (x, y - s)], 0.16 * u, c, 1.0)
    if name:
        f.text(x + 1.0 * u, y + 0.35 * u, name, 0.75 * u, c)


def over_threat(f, u, box):
    """THREAT: everything round the Mech on one line, by its bearing from the
    torso (ahead in the middle, behind at both ends), nearer standing lower;
    the target bracketed, missiles on their way and who holds a lock."""
    x0, y0, x1, y1 = box
    w, h = (x1 - x0) / u, (y1 - y0) / u
    tall = h > 7
    a, b = x0 + 0.8 * u, x1 - 0.8 * u
    at = lambda bearing: (a + b) / 2 + (b - a) / 2 * bearing / 180
    foot = y1 - 1.45 * u
    head = y0 + (2.2 if tall else 0.6) * u
    # What the window shows, and what it does not.
    f.rrect((at(-45), head, at(45), foot), 0.1 * u, fill=face_ink("dim", 0.75))
    for bearing in range(-180, 181, 15):
        long = bearing % 90 == 0
        f.line([(at(bearing), foot), (at(bearing), foot - (0.8 if long else 0.4) * u)], 0.08 * u, face_ink("line", 1.0 if long else 0.5))
    f.line([(a, foot), (b, foot)], 0.1 * u, face_ink("line"))
    for k in (1, 2):
        y = foot - (foot - head) * k / 3
        f.line([(a, y), (b, y)], 0.04 * u, face_ink("dim"))
    for bearing, word, anchor in ((-180, "REAR", "left"), (-90, "L 90", "centre"), (0, "AHEAD", "centre"), (90, "R 90", "centre"), (180, "REAR", "right")):
        f.text(at(bearing), foot + 1.05 * u, word, 0.72 * u, face_ink("ink"), anchor, SEMIBOLD)
    deep = foot - head
    _over_contact(f, u, at(12), head + deep * 0.42, "red")
    f.text(at(12) + 1.45 * u, head + deep * 0.42 + 0.35 * u, "T1", 0.75 * u, face_ink("red"))
    tx, ty, s = at(12), head + deep * 0.42, 1.05 * u
    for sx in (-1, 1):
        for sy in (-1, 1):
            f.line([(tx + s * sx, ty + 0.45 * s * sy), (tx + s * sx, ty + s * sy), (tx + 0.45 * s * sx, ty + s * sy)], 0.14 * u, face_ink("amber"), 1.0)
    _over_contact(f, u, at(-38), head + deep * 0.22, "red")
    _over_contact(f, u, at(-104), head + deep * 0.5, "blue", "LM2")
    _over_contact(f, u, at(138), head + deep * (0.66 if tall else 0.62), "red")
    for k in range(2 if tall else 1):   # missiles, closing from there
        y = head + deep * (0.12 + 0.2 * k)
        x = at(138)
        f.line([(x - 0.7 * u, y), (x, y + 0.5 * u), (x + 0.7 * u, y)], 0.2 * u, face_ink("red"), 1.0)
    if tall:
        f.text(a + 1.2 * u, y0 + 1.75 * u, "THREAT", 0.95 * u, face_ink("ink"))
        chip = (b - 10.6 * u, y0 + 0.6 * u, b - 1.1 * u, y0 + 2.05 * u)
        f.rrect(chip, 0.15 * u, fill=face_ink("red", 0.22), line=face_ink("red"), width=0.1 * u, bloom=0.8)
        f.centred(chip, "2 MISSILES  R 138", 0.8 * u, face_ink("white"))
        f.text(a + 5.2 * u, y0 + 1.75 * u, "3 HOSTILE", 0.8 * u, face_ink("white"), font=SEMIBOLD)
    else:
        f.text(at(138) - 1.2 * u, head + 0.85 * u, "2 MISSILES", 0.72 * u, face_ink("white"), "right")


def _over_barrel(f, u, box, charge, word=None):
    """One barrel charging: full and ready, or filling with its seconds."""
    x0, y0, x1, y1 = box
    ready = charge >= 1.0
    c = face_ink("blue" if ready else "amber")
    f.rrect(box, 0.18 * u, fill=face_ink("faint"), line=c * (1.0 if ready else 0.7), width=0.1 * u, bloom=0.5 if ready else 0.0)
    f.rrect((x0 + 0.16 * u, y0 + 0.16 * u, x0 + 0.16 * u + (x1 - x0 - 0.32 * u) * charge, y1 - 0.16 * u), 0.1 * u,
            fill=c * (0.55 if ready else 0.45))
    f.centred(box, word or ("READY" if ready else f"{2.6 * (1 - charge):.1f} S"), min(0.8 * u, (y1 - y0) * 0.6), face_ink("white"))


def over_arm(f, u, box, side):
    """An arm's two barrels charging, in the arm's own place (upper outer,
    lower inner, as they stand on the Mech), over how far they reach and how
    far the target stands."""
    x0, y0, x1, y1 = box
    a, b = x0 + 0.8 * u, x1 - 0.8 * u
    left = side == "left"
    outer = 2.8 * u   # the glass's cut corner
    f.text(b if left else a, y0 + 1.45 * u, "LEFT ARM" if left else "RIGHT ARM", 0.9 * u, face_ink("ink"), "right" if left else "left")
    f.text(a + outer if left else b - outer, y0 + 1.45 * u, "ER PPC", 0.85 * u, face_ink("white"), "left" if left else "right", SEMIBOLD)
    hi, lean, wide = 1.3 * u, 1.5 * u, b - a - 1.5 * u
    for k, charge in enumerate((1.0, 0.45) if left else (1.0, 1.0)):
        y = y0 + 1.85 * u + k * (hi + 0.2 * u)
        x = a + lean * k if left else a + lean * (1 - k)
        _over_barrel(f, u, (x, y, x + wide, y + hi), charge)
    f.text(b if left else a, y1 - 0.45 * u, "T1  412 / 690 M", 0.78 * u, face_ink("green"), "right" if left else "left", SEMIBOLD)


def over_guns(f, u, box):
    """GUNS: both arms' barrels each in its own place, the body's weapons
    between, and whether the target stands in their reach."""
    x0, y0, x1, y1 = box
    a, b = x0 + 0.8 * u, x1 - 0.8 * u
    f.text(a, y0 + 1.9 * u, "GUNS", 0.95 * u, face_ink("ink"))
    f.text(b - 2.0 * u, y0 + 1.9 * u, "T1  412 / 690 M", 0.85 * u, face_ink("green"), "right", SEMIBOLD)
    wide = 4.3 * u
    y = y0 + 2.8 * u
    for k, (l, r) in enumerate(((1.0, 1.0), (0.45, 1.0))):
        row = (y + k * 1.95 * u, y + k * 1.95 * u + 1.6 * u)
        _over_barrel(f, u, (a, row[0], a + wide, row[1]), l)
        _over_barrel(f, u, (b - wide, row[0], b, row[1]), r)
    f.text(a, y1 - 0.7 * u, "L ARM", 0.72 * u, face_ink("ink"), font=SEMIBOLD)
    f.text(b, y1 - 0.7 * u, "R ARM", 0.72 * u, face_ink("ink"), "right", SEMIBOLD)
    mx = (a + b) / 2
    for k, (name, value, colour) in enumerate((("LRM", "240", "blue"), ("LRM", "240", "blue"), ("ER S", "FAR", "dim"), ("S PLS", "FAR", "dim"))):
        yy = y + 0.75 * u + k * 1.18 * u
        ink = face_ink("ink" if colour == "blue" else "dim", 1.0 if colour == "blue" else 2.2)
        f.text(mx - 2.1 * u, yy, name, 0.74 * u, ink, font=SEMIBOLD)
        f.text(mx + 2.1 * u, yy, value, 0.74 * u, ink, "right", SEMIBOLD)


def over_route(f, u, box):
    """ROUTE: the next nav point, how far, which way to turn and how long at
    this speed, and the mission's clock."""
    x0, y0, x1, y1 = box
    a, b = x0 + 0.8 * u, x1 - 0.8 * u
    dx, dy, s = a + 0.7 * u, y0 + 1.1 * u, 0.6 * u
    f.line([(dx, dy - s), (dx + s, dy), (dx, dy + s), (dx - s, dy), (dx, dy - s)], 0.14 * u, face_ink("ink"))
    f.text(a + 1.9 * u, y0 + 1.5 * u, "NAV BETA", 0.95 * u, face_ink("white"))
    f.text(b, y0 + 1.5 * u, "02:14", 0.8 * u, face_ink("ink"), "right", SEMIBOLD)
    # The turn to it: a short scale, the pointer 12 to the right.
    y = y0 + (y1 - y0) * 0.5
    mid, reach = (a + b) / 2, (b - a) / 2
    f.line([(a, y), (b, y)], 0.08 * u, face_ink("line", 0.7))
    for k in range(-4, 5):
        f.line([(mid + reach * k / 4.2, y - (0.45 if k == 0 else 0.25) * u), (mid + reach * k / 4.2, y)], 0.08 * u, face_ink("line"))
    px = mid + reach * 0.28
    f.polygon([(px, y + 0.1 * u), (px + 0.5 * u, y + 0.95 * u), (px - 0.5 * u, y + 0.95 * u)], face_ink("white"), 0.6)
    f.text(a, y1 - 0.6 * u, "1.2 KM", 0.95 * u, face_ink("white"))
    f.text(b, y1 - 0.6 * u, "0:57", 0.95 * u, face_ink("white"), "right")
    f.text(px + 0.8 * u, y + 0.95 * u, "R 12", 0.72 * u, face_ink("ink"), font=SEMIBOLD)


def over_scope(f, u, box, twist=24, heat=34, salvo=30):
    """ALL ROUND: the Mech from above, its torso up the page and its legs
    where they point under it; round it what stands on every side by bearing
    and range, missiles on the rim, and the torso's turn off the legs. Up its
    left the heat, and in outline what the next salvo adds."""
    x0, y0, x1, y1 = box
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2 + 0.15 * u
    r = (y1 - y0) / 2 - 0.75 * u
    for k, v in ((1.0, 1.0), (0.62, 0.6)):
        f.sector(cx, cy, r * k, 0.08 * u, -180, 180, face_ink("line", v))
    for a in range(0, 360, 30):
        t = math.radians(a)
        f.line([(cx + (r - 0.45 * u) * math.sin(t), cy - (r - 0.45 * u) * math.cos(t)), (cx + r * math.sin(t), cy - r * math.cos(t))], 0.08 * u, face_ink("line"))
    for s in (-1, 1):   # what the window shows
        t = math.radians(45 * s)
        f.line([(cx, cy), (cx + r * math.sin(t), cy - r * math.cos(t))], 0.09 * u, face_ink("line", 0.7))
    place = lambda bearing, share: (cx + r * share * math.sin(math.radians(bearing)), cy - r * share * math.cos(math.radians(bearing)))
    # The legs, 24 to the right of a torso turned 24 left; the torso over them.
    t = math.radians(twist)
    turn = lambda x, y: (cx + (x * math.cos(t) + y * math.sin(t)) * u, cy + (x * math.sin(t) - y * math.cos(t)) * u)
    f.line([turn(-0.75, -1.2), turn(-0.75, 1.2)], 0.42 * u, face_ink("line"))
    f.line([turn(0.75, -1.2), turn(0.75, 1.2)], 0.42 * u, face_ink("line"))
    f.line([turn(0, 1.2), turn(0, 2.6)], 0.12 * u, face_ink("ink"))
    f.polygon([turn(-0.4, 2.4), turn(0.4, 2.4), turn(0, 3.1)], face_ink("ink"))
    f.rrect((cx - 1.15 * u, cy - 0.6 * u, cx + 1.15 * u, cy + 0.6 * u), 0.25 * u, fill=face_ink("white"), bloom=0.4)
    for s in (-1, 1):
        f.line([(cx + 1.45 * u * s, cy + 0.4 * u), (cx + 1.45 * u * s, cy - 1.5 * u)], 0.32 * u, face_ink("white"))
    for bearing, share, colour, name in ((12, 0.8, "red", "T1"), (-38, 0.86, "red", ""), (-104, 0.76, "blue", "LM2"), (138, 0.7, "red", "")):
        x, y = place(bearing, share)
        _over_contact(f, u, x, y, colour, size=0.5)
        f.text(x, y + 1.25 * u if bearing < 0 else y - 0.8 * u, name, 0.68 * u, face_ink(colour), "centre")
    f.sector(cx, cy, r + 0.02 * u, 0.42 * u, 124, 152, face_ink("red"), 1.0)
    up = lambda v: -148 + 116 * v / 100   # the heat's arc, from its foot to its top
    f.sector(cx, cy, r + 1.0 * u, 0.75 * u, up(0), up(100), face_ink("dim", 0.8))
    f.sector(cx, cy, r + 1.0 * u, 0.55 * u, up(0), up(heat), face_ink("blue"), 0.6)
    f.sector(cx, cy, r + 1.0 * u, 0.55 * u, up(heat) + 1, up(heat + salvo), face_ink("yellow", 0.45), 0.3)
    for line, colour in ((40, "ink"), (65, "amber"), (80, "red")):
        f.sector(cx, cy, r + 1.0 * u, 1.1 * u, up(line) - 0.8, up(line) + 0.8, face_ink(colour), 0.4)
    f.text(x0 + 0.8 * u, y0 + 1.5 * u, "HEAT", 0.8 * u, face_ink("ink"), font=SEMIBOLD)
    f.text(x0 + 0.8 * u, y0 + 2.9 * u, f"{heat}", 1.1 * u, face_ink("white"))
    f.text(x0 + 0.8 * u, y0 + 4.3 * u, f"+{salvo}", 1.0 * u, face_ink("yellow"))
    f.text(x1 - 0.8 * u, y0 + 1.5 * u, "TORSO", 0.8 * u, face_ink("ink"), "right", SEMIBOLD)
    f.text(x1 - 0.8 * u, y0 + 2.9 * u, f"L {twist}", 1.1 * u, face_ink("white"), "right")


def over_face(design, side, w, h, px=OVER_PX):
    """A screen's face, `w` by `h` units."""
    f = Face(int(w * px), int(h * px))
    u = px
    _brow_grid(f, u / 40, 60)
    whole = (0, 0, f.w, f.h)
    if design == "hoods":
        {"left": over_heat, "centre": over_threat, "right": over_guns}[side](f, u, whole)
    elif design == "ribbon":
        {"left": lambda *a: over_heat(f, u, (0.6 * u, 0, f.w, f.h)), "centre": over_threat,
         "right": lambda *a: over_route(f, u, (0, 0, f.w - 2.4 * u, f.h))}[side](f, u, whole)
    elif side == "centre":
        over_scope(f, u, whole)
    else:
        over_arm(f, u, whole, side)
    m, n = 0.3 * u, 0.7 * u
    for cx, cy, sx, sy in ((m, m, 1, 1), (f.w - m, m, -1, 1), (m, f.h - m, 1, -1), (f.w - m, f.h - m, -1, -1)):
        f.line([(cx + n * sx, cy), (cx, cy), (cx, cy + n * sy)], 0.09 * u, face_ink("line"))
    return f.done(int(0.15 * u))


@piece("clan overhead")
def clan_overhead(design="hoods", part="all"):
    """**The Warhawk's displays over its window**, one of three designs
    (`OVERHEAD`): `hoods` (three, each its own glass), `ribbon` (one slim
    glass over three screens) and `keystone` (the band's step turned over).
    As the brow: dark glass over the screens, a gloss housing behind, a
    brushed rail along the top, a line of edge light along the foot, and a
    satin mount from each housing back into the wall. Built about the eye, in
    parts: `centre` (its screen, every glass, housing, rail, light and
    mount), `left` and `right` (that screen alone); `all` for review."""
    spec = OVERHEAD[design]
    whole = part in ("all", "centre")
    for side, (s0, s1) in spec["screens"].items():
        if part not in ("all", side):
            continue
        g = next(g for g in spec["glasses"] if g["at"][0] <= s0 and s1 <= g["at"][1])
        cols = _over_columns(s0, s1, g["foot"], g["top"])
        lo, hi = _knots(g["foot"]), _knots(g["top"])
        span = (min(lo(s) for s in cols), max(hi(s) for s in cols))
        face = over_face(design, side, s1 - s0, span[1] - span[0])
        screen = _over_sheet(spec, "SCREEN_overhead", cols, lo, hi,
                             textured_glow(f"screen clan overhead {design} {side}",
                                           image(f"clan overhead {design} {side}", face), 1.8), v_span=span)
        channel(screen, "overhead")
    if not whole:
        return
    edge, rim = 0.45, 1.0
    for g in spec["glasses"]:
        s0, s1 = g["at"]
        def sheet(name, off, mat, back, up=6, inset=0.0):
            return _over_sheet(spec, name, _over_columns(s0 - off + inset, s1 + off - inset, g["foot"], g["top"]),
                               _knots(g["foot"], -off + inset), _knots(g["top"], off - inset), mat, back, up)
        sheet("overhead glass", edge, glass(), -0.35)
        housing = sheet("overhead housing", rim, "gloss", 0.7)
        deep = housing.modifiers.new("deep", "SOLIDIFY")
        deep.thickness, deep.offset = 2.2, -1.0
        # The mount: back from the housing into the wall, clear of the window's top.
        inner = [s for s in _over_columns(s0 + 2.5, s1 - 2.5, g["foot"], g["top"])]
        low = lambda s: max(_knots(g["foot"])(s) + 1.6, -2.0)
        mount = _over_sheet(spec, "overhead mount", inner, low, lambda s: max(_knots(g["top"])(s) - 0.8, low(s) + 0.6), "satin", 2.6, 4)
        deep = mount.modifiers.new("deep", "SOLIDIFY")
        deep.thickness, deep.offset = 15.0, -1.0
        crest, sole = _knots(g["top"], rim + 0.15), _knots(g["foot"], -0.75)
        cols = _over_columns(s0 - 0.8, s1 + 0.8, g["foot"], g["top"])
        curve("overhead rail", [tuple(_over_at(spec, s, crest(s), 0.2)) for s in cols], 0.35, "brushed", smooth=False)
        curve("overhead light", [tuple(_over_at(spec, s, sole(s), 0.9)) for s in _over_columns(s0, s1, g["foot"], g["top"])],
              0.24, glow("edge blue", EDGE_LIGHT), smooth=False)


@piece("clan blade")
def clan_blade(span=35.0):
    """The blade under the band's middle: a slim satin form round the pilot,
    +-`span` degrees, just past the outer guarded switches, its top under
    the band's foot, the key rail along its lip, the standby display and the
    switches on its face. Built about the eye. Slimmer than the board's V3
    (out to 78 from the eye, not 97): with the instruments gone from under
    the band (the owner, 2026-10-30) it carries less, and the board's stood
    in the stick's and throttle's way (the sight check, their sweeps); and
    no longer under the wings (the owner, 2026-10-31: "remove the geometry
    under the region ... since we no longer need it"), which stand on the
    key rail. Its lip notched back for the key rail, whose face it would
    otherwise stand in front of."""
    wrap("blade", [(52.6, -41.1), (60, -39.8), (74, -40.8), (78, -45), (78, -58), (56, -60), (47.0, -56),
                   (46.5, -50), (48.6, -45.4)], -span, span, "satin", 52)


# The key rail's face, (distance out from the eye, height) from its foot to
# its top: a chamfer along the blade's lip turned up to the eye.
RAIL_FACE = ((48.3, -44.8), (51.2, -40.9))


def _on_rail(a, along=0.5, lift=0.12):
    """A point on the key rail's face at azimuth `a`, `along` it from its
    foot and `lift` proud, and the turn (Euler) facing a piece's -y out of
    the face, its z up the face."""
    (d0, z0), (d1, z1) = RAIL_FACE
    up = Vector((d1 - d0, z1 - z0)).normalized()
    out = Vector((-up.y, up.x))                       # toward the eye, in (distance, height)
    d, z = d0 + (d1 - d0) * along + out.x * lift, z0 + (z1 - z0) * along + out.y * lift
    radial, vertical = Vector((math.sin(math.radians(a)), math.cos(math.radians(a)), 0)), Vector((0, 0, 1))
    y = -(out.x * radial + out.y * vertical)
    zz = up.x * radial + up.y * vertical
    return tuple(d * radial + z * vertical), Matrix((y.cross(zz), y, zz)).transposed().to_euler()


# The band's page keys (the owner's pick, 2026-10-30): under each part of
# the band, left to right, each one of the game's commands, and the page
# shown lit.
PAGE_KEYS = {
    "left": (["SYS", "HEAT", "DMG", "LOG", "MSN"], "SYS"),
    "centre": (["TAC", "MAP", "RNG-", "RNG+", "NAV", "LAMP", "ENH", "AUTO"], "TAC"),
    "right": (["TGT", "NEXT", "PREV", "ALLY", "INSP"], "TGT"),
}


@piece("clan key rail")
def clan_key_rail(part="all", span=50.0):
    """The band's page keys (the owner's pick of 2026-10-30): a slim gloss
    rail along the blade's lip under the band, its face turned up to the
    eye, and under each part of the band the touch keys for what that part
    shows (`fkey_0<k>`, each its own channel as the touch keys' are; a
    layout names the groups `keys_left`, `keys_console`, `keys_right`), the
    page shown lit. The own Mech's pages under the left wing (systems, heat,
    damage, the log, the mission), the map's under the middle (its modes and
    range, the next nav point, light amplification, image enhancement, the
    autopilot), the target's under the right (nearest, next, previous,
    friendly, inspect). Out past the blade (+-35) it is the shelf the
    band's wings stand on, its back run under their housing's foot. Built
    about the eye, in parts as the band is: `centre` (the rail and the
    middle's keys), `left`, `right`."""
    if part in ("all", "centre"):
        wrap("key rail", [RAIL_FACE[0], RAIL_FACE[1], (55.6, -40.9), (55.6, -42.8), (49.4, -45.6)], -span, span,
             "gloss", 64, 0.3, 1)
    ac, aw = BAND["centre"], BAND["wings"]
    spans = {"left": (-aw + 1, -ac - 1), "centre": (-ac + 2, ac - 2), "right": (ac + 1, aw - 1)}
    d = (RAIL_FACE[0][0] + RAIL_FACE[1][0]) / 2
    for group, (words, shown) in PAGE_KEYS.items():
        if part not in ("all", group):
            continue
        a0, a1 = spans[group]
        pitch = (a1 - a0) / len(words)
        w = min(4.2, d * math.radians(pitch) - 0.5)
        for k, word in enumerate(words):
            loc, rot = _on_rail(a0 + pitch * (k + 0.5))
            lit = word == shown
            key = quad(f"page key {group} {k}", loc, w, 3.0,
                       textured_glow(f"clan page key {word} {lit}",
                                     image(f"clan page key {word} {lit}", clan_key(word, 96, int(96 * 3.0 / w), lit)),
                                     1.8 if lit else 1.2), rot)
            channel(key, f"fkey_0{k}")


# The guarded switches (the owner's pick, 2026-10-30): the game's commands
# that must work by feel or with the band dark, and their inks.
GUARDED = [("POWER", "blue"), ("OVERRIDE", "amber"), ("JETT\nAMMO", "amber"), ("EJECT", "red")]


@piece("clan guarded switch")
def clan_guarded_switch(word="POWER", colour="blue"):
    """A hard switch (the owner's pick of 2026-10-30) for one of the game's
    commands that must work by feel or with the band dark (POWER, OVERRIDE,
    JETT AMMO, EJECT): a brushed toggle on a satin pad under a slim flip
    guard hinged over it, EJECT's red, the word lit under it (`guard`, a
    panel lamp: it flickers as the Mech is hurt); a gloss plinth deep enough
    to meet the face it stands out from. Its face -y, as a panel's."""
    w, h = 5.0, 6.2
    moulded("switch plinth", (0, 1.2, 0), (w + 1.2, 5.6, h + 0.6), "gloss", 0.5, levels=1)
    box("switch pad", (0, -1.7, 1.0), (3.6, 0.3, 3.2), "satin", 0.1)
    cyl("switch bat", (0, -1.8, 1.0), (0, -2.6, 1.4), 0.3, "brushed", 12)
    # The guard hangs from its hinge 35 degrees off upright, over the bat,
    # its foot clear above the word, the word's glow card (reaching 3.5 past
    # it) ending where the guard nears its plane.
    cyl("switch hinge", (-2.1, -2.0, 2.9), (2.1, -2.0, 2.9), 0.32, "brushed", 12)
    moulded("switch guard", (0, -3.09, 1.34), (4.0, 0.3, 3.8), "signal red" if word == "EJECT" else "satin", 0.15,
            (math.radians(-35), 0, 0), levels=1)
    legend = quad("switch legend", (0, -1.8, -2.1), 4.6, 1.6,
                  textured_glow(f"clan switch {word}", image(f"clan switch {word}",
                                                             clan_key(word, 140, 50, colour=colour)), 1.6))
    channel(legend, "guard")


@piece("clan standby")
def clan_standby(r=63.8, half=12.5, mid=-47.0, high=5.9):
    """The standby display (the owner's pick of 2026-10-30): small, curved
    about the eye as the band is (a piece of a sphere `r` about it, +-`half`
    degrees across, `high` high about the elevation `mid`; the owner,
    2026-10-31, "a bit more curved to match the curve radius of the larger
    display": bent about its own upright, turned up to the eye, it curved
    about an axis near the line of sight and its edges read straight), the
    radio's use over the status feed (`SCREEN_standby`, a page the runtime
    does not draw yet), behind glass in a gloss housing edged with brushed
    hairlines (behind the screen's plane, clear of its glow card); a gloss
    plinth behind it back to the blade's face. Built about the eye."""
    e0, e1 = mid - high / 2, mid + high / 2
    rim = 0.8    # degrees of housing past the screen
    housing = about_eye("standby housing", r + 0.6, list(np.linspace(-half - rim, half + rim, 33)),
                        lambda a: e0 - rim, lambda a: e1 + rim, "gloss", up=6)
    deep = housing.modifiers.new("deep", "SOLIDIFY")
    deep.thickness, deep.offset = 1.4, -1.0
    screen = about_eye("SCREEN_standby", r, list(np.linspace(-half, half, 33)), lambda a: e0, lambda a: e1,
                       textured_glow("screen clan standby", image("clan standby", clan_standby_face(576, 200)), 1.6), up=6)
    channel(screen, "standby")
    about_eye("standby glass", r - 0.3, list(np.linspace(-half - 0.2, half + 0.2, 33)), lambda a: e0 - 0.2,
              lambda a: e1 + 0.2, glass(), up=4)
    for e in (e1 + rim / 2, e0 - rim / 2):
        curve("standby hairline", [tuple((r + 0.3) * toward(a, e)) for a in np.linspace(-half - rim / 2, half + rim / 2, 17)],
              0.12, "brushed", smooth=False)
    back = r + 2.0
    top, bottom = math.radians(e1 + rim - 0.3), math.radians(e0 - rim + 0.3)
    wrap("standby plinth", [(back * math.cos(top) - 0.4, back * math.sin(top)), (49.0, -45.6), (47.2, -52.0),
                            (back * math.cos(bottom) - 0.4, back * math.sin(bottom))], -half * 0.8, half * 0.8,
         "gloss", 16, 0.5, 1)


CONSOLE_KEYS = ["GRP1", "GRP2", "GRP3", "CHAIN", "ALPHA", "OVR", "VENT", "MASC", "JUMP", "SHUT"]
WARNING_KEYS = {"EJECT", "PURGE", "CUT", "SHUT"}


@piece("clan touch keys")
def clan_touch_keys(words=None):
    """Two rows of five touch keys (`fkey_<row><key>`, each its own channel
    as the function keys' are) on a gloss plate in a brushed frame, their
    words lit blue, a warning key's red; the board's."""
    words = words or CONSOLE_KEYS
    key, gap = 3.2, 0.3
    w, h = 5 * key + 4 * gap, 2 * key + gap
    y = _plate("keys", w, h)
    for k, word in enumerate(words):
        row, col = divmod(k, 5)
        leg = _lit(f"touch key {k}", (-w / 2 + key / 2 + col * (key + gap), y, h / 2 - key / 2 - row * (key + gap)),
                   key, key, clan_key(word, 96, 96), 1.6, f"clan key {word}")
        channel(leg, f"fkey_{row}{col}")


KEYPAD = "1 2 3 CLR 4 5 6 ENT 7 8 9 . NAV 0 TGT +/-".split()


@piece("clan keypad")
def clan_keypad():
    """The data-entry keypad as touch glass (the board's): its scratchpad
    (`SCREEN_keypad`, the runtime's) over sixteen keys, CLR and ENT lit
    green (`key_04`, `key_34`, the keypad's lit keys' channels)."""
    w, h, pad, gap = 11.0, 13.0, 2.6, 0.25
    y = _plate("keypad", w, h)
    _lit("SCREEN_keypad", (0, y, h / 2 - pad / 2), w, pad, clan_scratchpad(360, 86), 1.4, "screen clan keypad")
    kw, kh = (w - 3 * gap) / 4, (h - pad - 0.4 - 3 * gap) / 4
    for k, word in enumerate(KEYPAD):
        row, col = divmod(k, 4)
        lit = word in ("CLR", "ENT")
        f = Face(80, int(80 * kh / kw))
        c = face_ink("green" if lit else "dim")
        f.rrect((3, 3, f.w - 3, f.h - 3), 8, fill=face_ink("back", 1.7), line=c, width=2, bloom=0.8 if lit else 0.0)
        f.centred((3, 3, f.w - 3, f.h - 3), word, fitted(word, f.h * 0.38, f.w * 0.75),
                  face_ink("green" if lit else "ink"))
        leg = _lit(f"keypad key {k}", (-w / 2 + kw / 2 + col * (kw + gap), y,
                                       h / 2 - pad - 0.4 - kh / 2 - row * (kh + gap)), kw, kh, f.done(4),
                   2.0 if lit else 1.2, f"clan keypad {word}")
        if lit:
            channel(leg, "key_04" if word == "CLR" else "key_34")


STACK_LAMPS = [("FORM", "green"), ("ATTACK", "amber"), ("HOLD", "blue"), ("RTB", "blue")]


@piece("clan stack")
def clan_stack():
    """The lance's page (`SCREEN_stack`, the runtime's) over its four order
    lamps (`stack_<i>`, their words the runtime's), on a gloss plate in a
    brushed frame; the board's."""
    w, h, gap = 14.0, 10.5, 0.3
    y = _plate("stack", w, h)
    _lit("SCREEN_stack", (0, y, h / 2 - 3.5), w, 7.0, clan_stack_face(512, 256), 1.4, "screen clan stack")
    cw = (w - 3 * gap) / 4
    for i, (word, colour) in enumerate(STACK_LAMPS):
        lens = _lit(f"stack lamp {i}", (-w / 2 + cw / 2 + i * (cw + gap), y, -h / 2 + 1.5), cw, 3.0,
                    clan_lamp(word, colour, True, 128, 115), 2.0, f"clan stack {word}")
        channel(lens, f"stack_{i}")


@piece("clan console")
def clan_console(w=52.0, d=72.0, h=41.0, inner=-1):
    """A side console (the board's): a satin form `w` across, `d` long and
    `h` high, its root on the floor at its middle, a gloss top inlaid, edge
    light along its top's inner edge (`inner`, the side toward the pilot: +1
    the console's +x, -1 its -x). Placed without a turn, as the seat is."""
    moulded("console", (0, 0, h / 2), (w, d, h), "satin", 2.5)
    moulded("console top", (0, 0, h + 0.2), (w - 8, d - 6, 0.6), "gloss", 0.25, levels=1)
    x = inner * (w / 2 - 0.6)
    curve("console light", [(x, y, h - 0.4) for y in np.linspace(-d / 2 + 4, d / 2 - 4, 2)], 0.25,
          glow("edge blue", EDGE_LIGHT), smooth=False)


@piece("clan seat")
def clan_seat():
    """A moulded seat on a pedestal (the board's): its root on the floor
    under the cushion, its front -y (placed without a turn); a satin shell,
    fabric cushions, blue piping up the back's edges; a five-point harness
    in dark webbing lying on the empty seat to a brushed buckle (the owner's
    pick, 2026-10-31), as the Inner Sphere seat's lies."""
    back = (math.radians(-12), 0, 0)
    moulded("seat pedestal", (0, 8, 7), (26, 26, 14), "satin")
    moulded("seat pan", (0, 2, 18), (46, 46, 8), "satin", 3.0)
    moulded("seat cushion", (0, 0, 23), (38, 40, 4.5), "fabric", 1.6)
    moulded("seat shell", (0, 13, 59), (50, 10, 78), "satin", 3.5, back)
    moulded("seat back pad", (0, 7.6, 58), (38, 3.2, 62), "fabric", 1.2, back)
    moulded("seat headrest", (0, 16.5, 106), (30, 9, 18), "satin", 3.0, back)
    for s in (1, -1):
        moulded("seat side wing", (s * 22.5, 8, 52), (6, 14, 56), "satin", 2.4, back)
        moulded("seat bolster", (s * 21, 0, 25), (7, 40, 8), "satin", 2.2)
        curve("seat piping", [(s * 19.4, 3.0, 26), (s * 19.4, 5.6, 48), (s * 19.4, 9.4, 76), (s * 19.4, 11.6, 92)],
              0.28, glow("edge blue", EDGE_LIGHT))
    # The harness: the shoulder straps down the back pad's face and onto
    # the cushion, the lap belts from the bolsters, the crotch strap from
    # the cushion's front, all to the buckle on the cushion.
    tilt = Matrix.Rotation(math.radians(-12), 3, "X")
    pad = Vector((0, 7.6, 58))

    def on_back(x, z, lift=0.3):
        """A point on the back pad's face, `z` up it from its middle."""
        return tuple(pad + tilt @ Vector((x, -1.6 - lift, z)))

    face = tuple(tilt @ Vector((0, -1, 0)))
    buckle = Vector((0, -6, 25.5))
    placed(clan_buckle, buckle)
    for s in (1, -1):
        strap("shoulder strap", [on_back(s * 6.0, 27), on_back(s * 5.6, 10), on_back(s * 5.2, -10), on_back(s * 4.8, -27),
                                 (s * 4.4, -2.6, 25.75), tuple(buckle + Vector((s * 2.4, 2.4, 0.3)))],
              [face] * 4 + [(0, -0.3, 1), (0, 0, 1)], 3.4, 0.3, "harness")
        strap("lap belt", [(s * 17.6, 6.0, 27.6), (s * 13.5, 1.5, 26.4), (s * 8.5, -3.0, 25.8),
                           tuple(buckle + Vector((s * 3.0, 0.6, 0.3)))], (0, 0, 1), 3.4, 0.3, "harness")
        box("belt adjuster", (s * 13.0, 1.0, 26.7), (2.4, 4.0, 0.6), "brushed", 0.2, (0, 0, math.radians(s * 35)))
    strap("crotch strap", [(0, -19.6, 24.6), (0, -17.5, 25.6), (0, -11, 25.75), tuple(buckle + Vector((0, -2.9, 0.3)))],
          (0, 0.3, 1), 3.4, 0.3, "harness")


def clan_buckle():
    """The harness's quick-release: a brushed disc, a gloss twist knob."""
    lathe("buckle body", (0, 0, 0), (0, 0, 1), [(0, 0), (3.0, 0), (3.0, 0.9), (2.6, 1.2), (0, 1.2)], "brushed", 32)
    lathe("buckle knob", (0, 0, 1.1), (0, 0, 1), [(0, 0), (1.7, 0), (1.7, 0.6), (1.3, 0.9), (0, 0.9)], "gloss", 24)


@piece("clan armrest")
def clan_armrest(length=20.0):
    """A forearm rest behind a console's control (the owner's pick of
    2026-10-31: the stick and throttle stand almost beside the pilot): a
    moulded fabric pad `length` long along y on a satin pedestal, a line of
    edge light along each side under the pad; its root on the console's top
    under the pad's middle, its top 8.6 over it."""
    moulded("armrest pedestal", (0, 0, 3.0), (6.0, length - 6, 6.0), "satin", 1.5)
    moulded("armrest pad", (0, 0, 7.2), (9.0, length, 2.8), "fabric", 1.2)
    for s in (1, -1):
        curve("armrest light", [(s * 3.4, y, 5.7) for y in (-length / 2 + 3, length / 2 - 3)], 0.2,
              glow("edge blue", EDGE_LIGHT), smooth=False)


@piece("clan pedals")
def clan_pedals():
    """The pedals: two moulded gloss plates leaning back on satin arms from
    a cross beam, a line of edge light along each plate's foot; their root
    on the floor."""
    moulded("pedal beam", (0, 4, 13), (30, 3.0, 3.0), "satin", 1.2, levels=1)
    lean = (math.radians(-25), 0, 0)
    for x in (-12, 12):
        moulded("pedal arm", (x, 2, 7.5), (2.6, 2.6, 13), "satin", 0.9, levels=1)
        moulded("pedal plate", (x, -1.5, 7.0), (9, 1.6, 13), "gloss", 0.7, lean, levels=1)
        quad("pedal light", (x, -4.45, 2.85), 6.0, 0.35, glow("edge blue", EDGE_LIGHT), lean)


@piece("clan wall panel")
def clan_wall_panel(w=40.0, h=24.0):
    """Dressing for the walls: a satin panel moulded proud of the wall, a
    gloss inlay, edge light along its foot."""
    moulded("wall panel", (0, -1.2, 0), (w, 2.4, h), "satin", 1.2, levels=1)
    moulded("wall inlay", (0, -2.5, 1.0), (w - 6, 0.5, h - 8), "gloss", 0.3, levels=1)
    curve("wall panel light", [(x, -2.5, -h / 2 + 2.2) for x in (-w / 2 + 3, w / 2 - 3)], 0.25,
          glow("edge blue", EDGE_LIGHT), smooth=False)


@piece("clan light line")
def clan_light_line(length=60.0):
    """A line of edge light in a slim gloss channel, along x, its face
    toward -y: the walls' and the floor's light lines."""
    moulded("light channel", (0, -0.5, 0), (length, 1.0, 1.6), "gloss", 0.4, levels=1)
    curve("light line", [(x, -1.0, 0) for x in (-length / 2 + 0.8, length / 2 - 0.8)], 0.3,
          glow("edge blue", EDGE_LIGHT), smooth=False)


@piece("clan band fin")
def clan_band_fin(side=1, a=48.0, width=4.0):
    """What holds the band up at its ends (the owner's pick of 2026-10-31):
    a satin fin rising from a console's front under the wing's end to the
    key rail's foot, `width` degrees thick about the azimuth `a` on the
    `side` (+1 the pilot's right), a line of edge light up its leading edge
    toward the band's rail. Built about the eye, as the band is; the middle
    stands on the blade."""
    a0, a1 = sorted((side * (a - width / 2), side * (a + width / 2)))
    wrap("band fin", [(51.0, -63.0), (63.0, -63.0), (61.5, -55.0), (57.0, -45.5), (55.6, -42.8), (49.4, -45.6),
                      (50.2, -54.0)], a0, a1, "satin", 6, 1.2, 2)
    s, c = math.sin(math.radians(side * a)), math.cos(math.radians(side * a))
    curve("band fin light", [(d * s, d * c, z) for d, z in ((50.6, -62.0), (49.8, -54.0), (49.0, -46.6))], 0.25,
          glow("edge blue", EDGE_LIGHT))


FACE_INK["label"] = (22, 23, 26)        # gloss black's ground, sRGB
FACE_INK["hazard"] = (255, 196, 28)


def clan_label(words, w=512, h=128, stripes=False, ink="white"):
    """A stencilled label plate: its words on gloss black, or, `stripes`,
    inside a yellow and black hazard border. Printed, not lit."""
    f = Face(w, h, "label")
    if stripes:
        f.p[:] = face_ink("hazard")
        pitch = h * 0.5
        for x in np.arange(-h, w + h, pitch):
            f.polygon([(x, 0), (x + pitch / 2, 0), (x + pitch / 2 - h, h), (x - h, h)], face_ink("none") + 0.04)
        m = h * 0.16
        f.rrect((m, m, w - m, h - m), h * 0.04, fill=face_ink("label"))
    if words:
        lines = words.count("\n") + 1
        size = fitted(words, h * (0.42 if lines == 1 else 0.28) * (0.8 if stripes else 1.0),
                      w * (0.78 if stripes else 0.9))
        f.centred((0, 0, w, h), words, size, face_ink(ink))
    return f.done(1)


def _label(name, loc, w, h, words, stripes=False, ink="white"):
    """A label plate on a face toward -y, its image as wide as it is."""
    px = 256
    return quad(name, loc, w, h, printed(f"clan label {words} {stripes} {ink}",
                                         image(f"clan label {words} {stripes} {ink}",
                                               clan_label(words, px, max(48, int(px * h / w)), stripes, ink)), 0.25))


@piece("clan wall plate")
def clan_wall_plate(w=32.0, h=32.0):
    """A backing plate for a group of a wall's pieces (the owner, 2026-10-31:
    the walls' pieces "seem a little bit disorganized"; now on plates, one
    datum on every wall, the side walls mirrored): a moulded gloss plate 1.2
    deep, a brushed hairline round its face 1.2 in from its edge. Its face
    -y; what stands on it is placed 1.2 further out from the wall."""
    moulded("wall plate", (0, -0.6, 0), (w, 1.2, h), "gloss", 0.6, levels=1)
    inset = 1.2
    for x, z, bw, bh in ((0, h / 2 - inset, w - 2 * inset, 0.3), (0, -h / 2 + inset, w - 2 * inset, 0.3),
                         (w / 2 - inset, 0, 0.3, h - 2 * inset), (-w / 2 + inset, 0, 0.3, h - 2 * inset)):
        box("wall plate hairline", (x, -1.25, z), (bw, 0.2, bh), "brushed", 0.05)


@piece("clan vent")
def clan_vent(w=24.0, h=10.0):
    """A ventilation grille: a moulded satin frame, a dark gloss recess, satin
    louvres tilted down across it. Its face -y."""
    moulded("vent frame", (0, -0.7, 0), (w, 1.4, h), "satin", 0.8, levels=1)
    box("vent recess", (0, -1.35, 0), (w - 3.0, 0.3, h - 3.0), "gloss", 0.05)
    n = max(2, int((h - 3.0) / 1.3))
    for i in range(n):
        z = -(h - 3.0) / 2 + (i + 0.5) * (h - 3.0) / n
        box("vent louvre", (0, -1.75, z), (w - 3.4, 0.45, 0.32), "satin", 0.06, (math.radians(35), 0, 0))


@piece("clan ladder")
def clan_ladder(length=72.0):
    """The canopy ladder, stowed (the owner's suggestion, 2026-10-31): two
    brushed rails and rungs folded flat in a gloss recess, satin clips at
    their ends, a label over it. Its face -y."""
    frame = length + 10
    moulded("ladder recess", (0, -0.5, 0), (16, 1.0, frame), "gloss", 0.6, levels=1)
    for x in (-5.5, 5.5):
        box("ladder rail", (x, -1.6, -2.0), (1.4, 1.2, length), "brushed", 0.25)
        for z in (-length / 2 + 2.0, length / 2 - 6.0):
            moulded("ladder clip", (x, -2.0, z), (3.2, 1.6, 2.2), "satin", 0.4, levels=1)
    for k in range(int(length // 9)):
        z = -length / 2 + 4.5 + k * 9 - 2.0
        cyl("ladder rung", (-5.0, -1.9, z), (5.0, -1.9, z), 0.55, "brushed", 12)
    _label("ladder label", (0, -1.05, frame / 2 - 3.0), 12, 2.6, "EGRESS LADDER")


@piece("clan canopy release")
def clan_canopy_release():
    """The canopy's emergency release: a signal yellow T-handle on brushed
    stems in a dark well, a gloss cup round it, its label in a hazard
    border. Its face -y."""
    moulded("release cup", (0, -0.6, 0), (10, 1.2, 13), "gloss", 0.5, levels=1)
    box("release well", (0, -1.3, 1.5), (7.0, 0.4, 6.0), "satin", 0.1)
    for x in (-2.4, 2.4):
        cyl("release stem", (x, -1.4, 1.5), (x, -3.0, 1.5), 0.4, "brushed", 10)
    moulded("release handle", (0, -3.4, 1.5), (6.4, 1.2, 1.5), "signal yellow", 0.4, levels=1)
    _label("release label", (0, -1.25, -3.6), 8.6, 3.8, "CANOPY\nRELEASE", stripes=True)


@piece("clan cabinet")
def clan_cabinet(label="SURVIVAL KIT", w=22.0, h=30.0, sealed=False):
    """A storage cabinet (the owner's suggestion, 2026-10-31): a moulded
    satin door with a gloss inset, a brushed handle, its stencilled label;
    `sealed`, a locked one (the emergency sidearm's): a lit SEALED lamp
    (`locker`, a panel lamp) and a hazard band across its foot. Its face
    -y."""
    moulded("cabinet door", (0, -0.8, 0), (w, 1.6, h), "satin", 1.0, levels=1)
    moulded("cabinet inset", (0, -1.75, -0.5), (w - 3.0, 0.4, h - 4.0), "gloss", 0.3, levels=1)
    box("cabinet handle", (w / 2 - 3.0, -2.45, 0), (1.0, 0.9, h * 0.35), "brushed", 0.3)
    _label("cabinet label", (-1.0, -2.0, h / 2 - 4.5), w - 8.0, 3.4, label)
    if sealed:
        lamp = quad("cabinet lamp", (-1.0, -2.0, h / 2 - 8.5), 5.0, 2.0,
                    textured_glow("clan locker sealed", image("clan locker sealed",
                                                              clan_key("SEALED", 125, 50, True, "green")), 1.6))
        channel(lamp, "locker")
        _label("cabinet hazard", (-1.0, -2.0, -h / 2 + 4.0), w - 6.0, 2.4, "", stripes=True)


@piece("clan umbilical port")
def clan_umbilical_port():
    """The pilot's umbilicals' junction (BattleTech's neurohelmet and cooling
    vest): a moulded satin housing with two brushed sockets, each plugged,
    its lead looping down into a grommet in the wall, a lit status lamp
    (`umbilical_<i>`, panel lamps) and its label over it. Its face -y."""
    moulded("umbilical housing", (0, -1.2, 0), (15, 2.4, 17), "satin", 1.2, levels=1)
    for i, (x, words) in enumerate(((-3.6, "NEUROHELMET"), (3.6, "COOLING VEST"))):
        lathe("umbilical socket", (x, -2.4, 1.0), (0, -1, 0), [(0, 0), (2.3, 0), (2.3, 0.5), (1.6, 0.6), (0, 0.6)],
              "brushed", 24)
        cyl("umbilical plug", (x, -2.9, 1.0), (x, -5.0, 1.0), 1.3, "satin", 16)
        curve("umbilical lead", [(x, -5.0, 1.0), (x, -6.6, -4.0), (x * 1.1, -5.8, -11.0), (x * 1.1, -3.2, -14.0),
                                 (x * 1.1, -1.0, -14.8)], 0.55, "fabric")
        lathe("umbilical grommet", (x * 1.1, -0.2, -14.8), (0, -1, 0), [(0, 0), (1.3, 0), (1.3, 0.6), (0, 0.6)],
              "brushed", 16)
        lamp = quad("umbilical lamp", (x, -2.45, 4.6), 2.2, 1.0, glow("green", 1.6))
        channel(lamp, f"umbilical_{i}")
        _label("umbilical label", (x, -2.45, 6.6), 6.6, 1.5, words)


def _facing(c):
    """The turn taking a piece's face (-y) to the eye at the origin, z kept
    up (the layout's `face_eye`)."""
    y = Vector(c).normalized()
    x = y.cross(Vector((0, 0, 1))).normalized()
    return Matrix((x, y, x.cross(y))).transposed().to_euler()


# Where the Clan cockpit's pieces stand about the eye (in a piece built
# about the eye: x to the right, y ahead). Under the band (the owner,
# 2026-10-30) only the standby display at the middle of the blade's face
# (`clan_standby`, built about the eye) and the guarded switches either
# side of it, by bearing, elevation and distance from the eye: 43.5 out,
# their plinths reaching back to the face; as high as they go with their
# tops just under the key rail's foot as the eye sees it (the owner,
# 2026-10-31: "a bit too low", from 48 under level).
CLAN_DASH = {"POWER": (-28.0, -46.0, 62.6), "OVERRIDE": (-19.0, -46.0, 62.6), "JETT\nAMMO": (19.0, -46.0, 62.6),
             "EJECT": (28.0, -46.0, 62.6)}
# The stick's and throttle's roots (on the consoles' tops), right and left:
# back from the Inner Sphere cockpits' (about 50 out and 27 ahead), which
# here met the blade and the band leaning in and pushed forward (the owner,
# 2026-10-30, "sufficient clearance to be able to move freely and be within
# easy reach"; their sweeps), and in from 54 to 44 with the forearm rests
# (2026-10-31), so the elbows rest nearer the pilot's sides. Each rest in
# line behind its control, its front short of the control's travel: the
# stick's under the forearm to 6 ahead of the eye, the throttle's behind
# the lever's rearmost reach (the lever travels fore and aft).
CLAN_CONTROLS = {"stick": (47, 12, -63), "throttle": (-47, 11, -63)}
CLAN_RESTS = {"stick": ((47, -8, -62.5), 20.0), "throttle": ((-47, -30, -62.5), 18.0)}


@piece("clan sample cockpit")
def clan_sample_cockpit(step=4.0, rise=0.0):
    """The Clan pieces assembled about the eye, to judge how they read
    together (and, from its root, from the eye): the blade, the band and
    the key rail on it, the fins holding its ends up from the consoles, the
    standby display and the guarded switches on the blade's face, the
    consoles, the seat, the Inner Sphere stick and
    throttle with their forearm rests, and the pedals. Not the layout."""
    clan_blade()
    clan_band("all", step, rise)
    clan_key_rail()
    clan_standby()
    for side in (1, -1):
        clan_band_fin(side)
    for name, (a, e, d) in CLAN_DASH.items():
        c = d * toward(a, e)
        colour = next(colour for word, colour in GUARDED if word == name)
        mount = placed(clan_guarded_switch, c, name=f"mount {name.split()[0].lower()}", word=name, colour=colour)
        mount.rotation_euler = _facing(c)
    for x, inner in ((-60, 1), (60, -1)):
        placed(clan_console, (x, 14, -104), inner=inner)
    placed(clan_seat, (0, -10, -104), (0, 0, 180))
    placed(throttle, CLAN_CONTROLS["throttle"], name="mount throttle")
    placed(stick, CLAN_CONTROLS["stick"], name="mount stick")
    for side, (at, length) in CLAN_RESTS.items():
        placed(clan_armrest, at, name=f"mount {side} rest", length=length)
    placed(clan_pedals, (0, 90, -104))


# ------------------------------------------------------- a layout, to judge

@piece("sample console")
def sample_console():
    """A console assembled from the kit, as a layout will: the shell, a large
    display flanked by two medium ones on the sloped face, the annunciators
    above, gauges, switches and keys on the lip, the keypad and a bar gauge on
    the wings, the throttle and stick before it. Not a chassis's layout: a
    first look at how the pieces read together."""
    console_shell(w=126)
    for x, builder in ((-40, display_medium), (0, display_large), (40, display_medium)):
        placed(builder, (x, -21.8, 35.3), (-36.5, 0, 0))
    placed(annunciator_panel, (0, -5, 48.6), (-78, 0, 0))
    placed(digital_gauge, (-52, -29.5, 11))
    placed(digital_gauge, (52, -29.5, 11))
    placed(guarded_switches, (-22, -29.5, 11))
    placed(function_keys, (22, -29.5, 11))
    placed(keypad, (-76, -12, 30), (-25, 0, 25))
    placed(bar_gauge, (74, -12, 30), (-25, 0, -25))
    placed(throttle, (-40, -48, 0))
    placed(stick, (0, -64, 0))


# ------------------------------------------------------------------ building

def build():
    global _group
    for coll in list(bpy.data.collections):
        bpy.data.collections.remove(coll)
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    for name, builder in PIECES:
        _group = bpy.data.collections.new(f"kit::{name}")
        bpy.context.scene.collection.children.link(_group)
        before = set(_group.objects)
        builder()
        root = bpy.data.objects.new(f"PIECE_{name.replace(' ', '_')}", None)
        root.empty_display_type = "ARROWS"
        root.empty_display_size = 6
        _group.objects.link(root)
        for o in set(_group.objects) - before - {root}:
            if o.parent is None:
                o.parent = root


def bounds(collection):
    """The piece's evaluated world bounds."""
    bpy.context.view_layer.update()
    depsgraph = bpy.context.evaluated_depsgraph_get()
    lo, hi = Vector((math.inf,) * 3), Vector((-math.inf,) * 3)
    for o in collection.objects:
        if o.type not in {"MESH", "CURVE"}:
            continue
        ev = o.evaluated_get(depsgraph)
        for corner in ev.bound_box:
            w = ev.matrix_world @ Vector(corner)
            lo = Vector(map(min, lo, w))
            hi = Vector(map(max, hi, w))
    return lo, hi


def cycles(scene, samples):
    """Cycles on the GPU where there is one."""
    scene.render.engine = "CYCLES"
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        for kind in ("OPTIX", "CUDA", "HIP", "METAL", "ONEAPI"):
            try:
                prefs.compute_device_type = kind
            except TypeError:
                continue
            prefs.get_devices()
            if any(d.type == kind for d in prefs.devices):
                for d in prefs.devices:
                    d.use = d.type == kind
                scene.cycles.device = "GPU"
                break
    except Exception as error:  # a machine without a GPU renders on the CPU
        print("kit: rendering on the CPU:", error)
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True


def render(out, only=None, tile=640, columns=6, samples=96):
    scene = bpy.context.scene
    cycles(scene, samples)
    transforms = [v.identifier for v in type(scene.view_settings).bl_rna.properties["view_transform"].enum_items]
    scene.view_settings.view_transform = "AgX" if "AgX" in transforms else "Filmic"
    scene.render.resolution_x = scene.render.resolution_y = tile
    world = bpy.data.worlds.new("kit sheet")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.05, 0.055, 0.065, 1)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 1.0
    scene.world = world
    # A cool key from above and ahead, as sky through a canopy; a low
    # neutral fill; a rim.
    for name, energy, colour, rot in (("key", 2.2, (0.85, 0.9, 1.0), (40, -15, -25)),
                                      ("fill", 0.25, (0.9, 0.88, 0.85), (100, 0, 160)),
                                      ("rim", 1.2, (0.8, 0.85, 1.0), (60, 0, 200))):
        light = bpy.data.objects.new(name, bpy.data.lights.new(name, "SUN"))
        light.data.energy = energy
        light.data.color = colour
        light.data.angle = math.radians(8)
        light.rotation_euler = tuple(math.radians(a) for a in rot)
        scene.collection.objects.link(light)
    cam = bpy.data.objects.new("tile camera", bpy.data.cameras.new("tile camera"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    cam.data.clip_end = 10000
    direction = Vector((0.35, -1.0, 0.3)).normalized()
    label_data = bpy.data.curves.new("tile label", "FONT")
    label_data.align_x = "CENTER"
    label = bpy.data.objects.new("tile label", label_data)
    scene.collection.objects.link(label)
    label_data.materials.append(glow("white", 1.0))
    label.visible_glossy = False   # not mirrored in a gloss piece
    tiles = out / "tiles"
    tiles.mkdir(exist_ok=True)
    groups = [bpy.data.collections[f"kit::{name}"] for name, _ in PIECES]
    files = []
    for (name, _), group in zip(PIECES, groups):
        if only and name not in only:
            continue
        for other in groups:
            other.hide_render = other is not group
        lo, hi = bounds(group)
        size = hi - lo
        centre = (lo + hi) / 2
        extent = max(size) * 1.3
        cam.data.ortho_scale = extent
        cam.location = centre + direction * extent * 4
        cam.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
        bpy.context.view_layer.update()
        label_data.body = f"{name}   {size.x:.0f} x {size.z:.0f} x {size.y:.0f}"
        label_data.size = extent * 0.04
        label.rotation_euler = cam.rotation_euler
        up = cam.matrix_world.to_3x3() @ Vector((0, 1, 0))
        label.location = centre - up * extent * 0.45 + direction * extent * 0.5
        file = tiles / f"{name.replace(' ', '-')}.png"
        scene.render.filepath = str(file)
        bpy.ops.render.render(write_still=True)
        files.append(file)
    if only:
        return
    rows = math.ceil(len(files) / columns)
    sheet = bpy.data.images.new("sheet", tile * columns, tile * rows)
    pixels = np.zeros((tile * rows, tile * columns, 4), dtype=np.float32)
    pixels[..., 3] = 1
    for index, file in enumerate(files):
        img = bpy.data.images.load(str(file))
        src = np.array(img.pixels[:], dtype=np.float32).reshape(tile, tile, 4)
        col, row = index % columns, index // columns
        base = (rows - 1 - row) * tile
        pixels[base:base + tile, col * tile:(col + 1) * tile] = src
    sheet.pixels.foreach_set(pixels.ravel())
    sheet.filepath_raw = str(out / "kit-sheet.png")
    sheet.file_format = "PNG"
    sheet.save()


VIEWS = [  # (name, direction to the camera, the panel's up), the Mechs' turnaround layout
    ("front", (0, 1, 0), (0, 0, 1)), ("left", (-1, 0, 0), (0, 0, 1)), ("back", (0, -1, 0), (0, 0, 1)),
    ("right", (1, 0, 0), (0, 0, 1)), ("top", (0, 0, 1), (0, -1, 0)), ("three-quarter", (0.8, 0.9, 0.6), (0, 0, 1)),
]


def turnaround(out, name, objects, file, clay, panel=512):
    """Six orthographic views of `objects` on one sheet, three by two, in the
    Mechs' turnaround layout: front (from ahead, +y), the piece's own left,
    back (the pilot's view), right; top, the front toward the panel's
    foot; a three-quarter view. `clay` renders them one light grey on light
    grey, the shape alone, for an image model to redesign (the grips'
    prompts); otherwise in the kit's materials, for review."""
    scene = bpy.context.scene
    cycles(scene, 64)
    for o in [o for o in scene.objects if o.type == "LIGHT" or o.name.startswith("tile ")]:
        bpy.data.objects.remove(o)
    scene.render.resolution_x = scene.render.resolution_y = panel
    world = bpy.data.worlds.new("turnaround")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = \
        (0.55, 0.55, 0.55, 1) if clay else (0.05, 0.055, 0.065, 1)
    scene.world = world
    for key, energy, rot in (("key", 2.5 if clay else 2.2, (40, -15, -25)), ("fill", 0.6, (70, 0, 150))):
        light = bpy.data.objects.new(f"turnaround {key}", bpy.data.lights.new(key, "SUN"))
        light.data.energy = energy
        light.data.angle = math.radians(20)
        light.rotation_euler = tuple(math.radians(a) for a in rot)
        scene.collection.objects.link(light)
    layer = bpy.context.view_layer
    if clay:
        material = bpy.data.materials.new("clay")
        material.use_nodes = True
        bsdf = material.node_tree.nodes["Principled BSDF"]
        bsdf.inputs["Base Color"].default_value = (0.42, 0.42, 0.42, 1)
        bsdf.inputs["Roughness"].default_value = 0.6
        layer.material_override = material
    shown = {o.name for o in objects}
    hidden = {}
    for collection in bpy.data.collections:
        collection.hide_render = False
    for o in scene.objects:
        if o.type in {"MESH", "CURVE", "FONT"}:
            hidden[o.name] = o.hide_render
            o.hide_render = o.name not in shown
    layer.update()
    depsgraph = bpy.context.evaluated_depsgraph_get()
    lo, hi = Vector((math.inf,) * 3), Vector((-math.inf,) * 3)
    for o in objects:
        if o.type in {"MESH", "CURVE"}:
            ev = o.evaluated_get(depsgraph)
            for corner in ev.bound_box:
                w = ev.matrix_world @ Vector(corner)
                lo, hi = Vector(map(min, lo, w)), Vector(map(max, hi, w))
    centre, extent = (lo + hi) / 2, max(hi - lo) * 1.2
    cam = bpy.data.objects.new("turnaround camera", bpy.data.cameras.new("turnaround camera"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = extent
    cam.data.clip_end = 10000
    sheet = np.zeros((panel * 2, panel * 3, 4), dtype=np.float32)
    for index, (view, direction, up) in enumerate(VIEWS):
        back = Vector(direction).normalized()
        right = Vector(up).cross(back).normalized()
        cam.matrix_world = Matrix((right, back.cross(right), back)).transposed().to_4x4()
        cam.location = centre + back * extent * 4
        scene.render.filepath = str(out / f"{file}-{view}.png")
        bpy.ops.render.render(write_still=True)
        img = bpy.data.images.load(scene.render.filepath)
        src = np.array(img.pixels[:], dtype=np.float32).reshape(panel, panel, 4)
        col, row = index % 3, index // 3
        sheet[(1 - row) * panel:(2 - row) * panel, col * panel:(col + 1) * panel] = src
        Path(scene.render.filepath).unlink()
    image_out = bpy.data.images.new(file, panel * 3, panel * 2)
    image_out.pixels.foreach_set(sheet.ravel())
    image_out.filepath_raw = str(out / f"{file}.png")
    image_out.file_format = "PNG"
    image_out.save()
    layer.material_override = None
    for o_name, was in hidden.items():
        scene.objects[o_name].hide_render = was
    bpy.data.objects.remove(cam)
    print(f"kit: turnaround of {name} to {file}.png")


def turnarounds(out, names):
    """A review sheet of each piece named, and a clay sheet of each part in
    it marked `GRIP_`, to go with its prompt."""
    for name in names:
        group = bpy.data.collections[f"kit::{name}"]
        slug = name.replace(" ", "-")
        turnaround(out, name, list(group.objects), f"turnaround-{slug}", False)
        for grip in [o for o in group.objects if o.name.startswith("GRIP_")]:
            # In the grip's own frame, upright, as the model will be made.
            mounted = grip.matrix_world.copy()
            grip.matrix_world = Matrix.Translation(mounted.translation)
            turnaround(out, grip.name, [grip] + list(grip.children_recursive),
                       f"upload-{grip.name[5:]}-grip", True)
            grip.matrix_world = mounted


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    out = Path(args[0]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    build()
    bpy.ops.wm.save_as_mainfile(filepath=str(out / "kit.blend"))
    only = None
    if "--only" in args:
        only = set(args[args.index("--only") + 1].split(","))
        unknown = only - {name for name, _ in PIECES}
        if unknown:
            raise SystemExit(f"kit: no piece named {sorted(unknown)}")
    if "--no-render" not in args:
        render(out, only)
    if "--turnaround" in args:
        turnarounds(out, args[args.index("--turnaround") + 1].split(","))
    print(f"kit: {len(PIECES)} pieces to {out}")


if __name__ == "__main__":  # Blender runs a --python script as __main__; the layout imports it
    main()
