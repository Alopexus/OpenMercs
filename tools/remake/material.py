"""Paint a zoned Mech with one procedural material and bake it to textures.

    blender -b --factory-startup --python tools/remake/material.py -- \
        <baked-dir> <zones.png> <output-dir> [--markings markings.png] [--lens lens.png]

Reads `bake.py`'s `baked.blend`, occlusion, curvature and normal maps, and
`zones.py`'s `zones.png` (red armour, green machinery, blue cavity, soft
masks), and writes, in the same UV atlas as the bake:

- `albedo.png` (sRGB): the colour. Armour is a neutral grey paint, with the
  weathering over it; camouflage is not baked in.
- `orm.png` (non-colour): glTF's packing, which is the shell shader's: red
  occlusion, green roughness, blue metallic.
With `--markings`, `markings.py`'s stencils, plates, signs and hazard bands
are painted on the armour over the paint and under everything that happens to
it, so they chip, scratch, streak and gather dust with it. With `--lens`,
`markings.py`'s lenses are painted last, over the weather: glass, glossy
red from a bright core (LENS_CORE) to its rim (LENS_RIM), set in a dark grey
ring (LENS_RING, rounded) between two black grooves (LENS_LAYOUT), never
worn, dusted or camouflaged. It is shaded as a dome, darkening toward the
rim (LENS_DOME) with a glint up and to the left (LENS_GLINT), as the
original's lens is drawn: the lens is flat, and a flat disc this small
catches the sun at one angle only.

- `paint_mask.png` (non-colour): how much of each texel's colour is the paint.
  The camouflage goes here and nowhere else: not on machinery, not in the
  holes, not under the markings, not where the paint has worn or scratched
  off, and fading under dust and soot. The shader tints by
  `albedo * mix(1, scheme / PAINT, mask)`, so the paint's own shading (seams, streaks, grime, the plates' tones) carries
  through whatever colour the scheme gives it.
- `camo.png` (non-colour, RGBA): the shapes a camouflage scheme is drawn with,
  the same for every scheme, so the shader needs only the scheme's colours:
  red, each plate's own random value (a patchwork picks its colour by it);
  green, a field of tiger stripes; blue and alpha, two independent fields of
  blotches. All three are made in the Mech's own space at rest and baked, so
  they run on across UV seams and from one part to the next, which a pattern
  drawn in the atlas cannot: the Commando's atlas is 3,000 islands.

The recipe, one for every Mech so the roster reads as one game. Every
distance is a share of the Mech's height, so a bigger Mech gets the same
pattern at its own scale.

- Armour: paint at PAINT, each plate a little lighter or darker than the next
  (PLATE_TINT) and varied over large areas. Panel seams (concave curvature,
  SEAM) take dirt; convex edges (EDGE) are lighter where the paint is thin,
  and on the sharpest (WEAR_EDGE) it wears through to bare metal in chips.
  Fine scratches (SCRATCH) show the metal in scattered patches. The first
  paint, at 0.42, washed the normal map's detail out; a mid grey keeps it.
- Machinery: gunmetal, a little cool, brighter on its edges, with oily dark
  patches (OIL) that are smoother than the rest.
- Cavity: black and rough, over the dust and soot, as a tube's inside is;
  around it the paint is sooted (SOOT), which is what a muzzle or a launch
  tube does to the plate it sits in.
- Weather: rain streaks (STREAK) run down the vertical faces; dust (DUST)
  rises from the feet to DUST_HEIGHT and settles on anything facing up.
- Grime: a share of the occlusion (GRIME) darkens the colour; all of it goes
  to the occlusion channel, which the shader applies to ambient light.

The first recipe (paint, chips, grime) was judged bland by the owner on
2026-09-26: "moving in the right direction but we need a lot more going on".
The seams, edges, plate tones, scratches, streaks, dust, soot and oil are the
answer to that.

Writes `painted.blend`: the Mech wearing a preview material built from the
textures and the normal map, the way the shell's shader will use them.
"""
import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from atlas import plates  # noqa: E402

PAINT = 0.20          # armour paint, linear reflectance: a mid grey
PAINT_VARIATION = 0.10
PLATE_TINT = 0.10     # each plate's paint is up to this much lighter or darker
SEAM = (0.34, 0.47)   # curvature below which a texel is in a panel seam
SEAM_DARK = 0.55
EDGE = (0.58, 0.72)   # curvature over which paint is thin on an edge
EDGE_LIGHT = 0.35
WORN = 0.50           # the bare metal under worn paint
WEAR_EDGE = (0.62, 0.78)   # curvature over which paint wears through
WEAR_BREAKUP = (0.55, 0.62)  # coarse noise over which the wear is allowed: a
                             # narrow band, so chips have hard edges
WEAR_SCALE = 0.035           # the chips' noise scale, per archive unit
SCRATCH = 0.012       # half-width of a scratch, in the scratch noise's units
SCRATCH_PATCHES = (0.60, 0.70)  # where scratches are allowed: scattered patches
STREAK = 0.35         # how much rain streaks darken the paint
DUST = (0.20, 0.165, 0.12)   # dust, linear
DUST_HEIGHT = 0.30    # dust rises this share of the Mech's height
DUST_STRENGTH = 0.75
STEEL = (0.080, 0.086, 0.097)  # machinery gunmetal, linear; a little cool
OIL = 0.45            # how much oil darkens the machinery
CAVITY = 0.005        # black: 0.03, under the dust, read mid grey inside the Catapult's
                      # tubes in the sun (the owner's note, 2026-09-27)
SOOT = (0.020, 0.018, 0.016)
SOOT_RADIUS = 10      # texels the soot spreads from a hole, twice blurred
SOOT_STRENGTH = 0.85
GRIME = 0.35          # share of occlusion multiplied into the colour
ROUGH_PAINT, ROUGH_WORN, ROUGH_STEEL, ROUGH_CAVITY = 0.55, 0.35, 0.40, 0.90
ROUGH_OIL, ROUGH_DUST, ROUGH_SOOT = 0.22, 0.92, 0.85
METAL_STEEL = 0.85
LENS_CORE = (0.85, 0.06, 0.03)   # linear: the lens's red at its centre
LENS_RIM = (0.18, 0.01, 0.008)   # and at its rim
LENS_RING = (0.10, 0.10, 0.105)   # the dark grey ring it is set in (the owner's, 2026-09-27),
                                  # at the top of its rounding
LENS_GROOVE = (0.012, 0.012, 0.013)  # the black on either side of the ring
LENS_LAYOUT = (0.70, 0.75, 0.93)  # of the lens's radius: the red's edge, the ring's
                                  # inner and outer edges; black between and outside
LENS_DOME = 1.6                  # how the red falls to the rim: the power of the radius
LENS_GLINT = (-0.32, 0.36, 0.2, (1.0, 0.75, 0.7))  # the glint's place across and up
                                 # the lens (-1 to 1), its radius, its colour, linear
ROUGH_LENS, ROUGH_RING, METAL_RING = 0.06, 0.35, 0.3
# The camouflage fields, as shares of the Mech's height: the stripes' period
# (the original's schemes put three or four across a plate), and the blotches'
# size.
STRIPE_PERIOD = 0.07
STRIPE_DIRECTION = (0.35, 0.15, 1.0)  # across the stripes: mostly up, a little
                                      # tilted, so they run near level
STRIPE_WARP = 1.2     # how far the stripes wander, in periods
BLOTCH_SIZE = 0.11

# `--recipe vehicle` and `--recipe dropship` (opt-in; the default `mech` is
# the recipe above, unchanged). A Mech's weathering is sized by its height;
# a vehicle's by the world, so a tank and a 139 m DropShip weather at the
# same real scale as a Mech of WORLD_SCALE units: scratches, oil, smudges and
# the dust's breakup take WORLD_SCALE in place of the height, and the dust
# rises DUST_RISE units, not a share of the height. The camouflage fields stay
# sized by the height, so a big hull takes big patterns.
WORLD_SCALE = 1000.0  # a Mech's height, in archive units (10 m)
DUST_RISE = 300.0     # 3 m of dust off the ground
FADE = 0.22           # vehicle: paint facing the sky is up to this much paler,
FADE_PATCH = 0.004    # in broad patches of this noise scale (per unit)
# A vehicle is not tinted by a camouflage scheme in the game yet, so its paint
# is the concept's weathered hull tone rather than the Mech's mid grey
# reference (v_bdrope's concept: hull luminance 60 to 125 of 255, median 80);
# its plates vary more, as the concept's patchwork does; and its rain streaks
# run long enough to read on a hull 10 to 140 m tall.
VEHICLE_PAINT = 0.12
VEHICLE_PLATE_TINT = 0.20
VEHICLE_STREAK = 0.50
VEHICLE_STREAK_STRETCH = (0.012, 0.012, 0.0008)  # Mech: (0.05, 0.05, 0.004)
# Colour (the owner's references, 2026-12-01: painted DropShip models in olive
# and army green with dark camouflage bands, greys in mixed panel tones, red
# primer showing in the seams, rust-orange or gunmetal landing gear). A
# palette is linear colours: the hull, the variant a plate can lean to (by
# its own random value), the camouflage bands' dark and how strongly they
# show (0 for none), and the machinery. `--palette` picks one; vehicles
# default to olive.
PALETTES = {
    "olive": {"hull": (0.085, 0.100, 0.042), "variant": (0.100, 0.098, 0.062),
              "dark": (0.026, 0.030, 0.018), "bands": 0.80, "machinery": (0.080, 0.084, 0.090)},
    "green": {"hull": (0.055, 0.090, 0.040), "variant": (0.075, 0.105, 0.050),
              "dark": (0.020, 0.032, 0.018), "bands": 0.70, "machinery": (0.085, 0.088, 0.095)},
    "grey": {"hull": (0.125, 0.125, 0.130), "variant": (0.065, 0.066, 0.070),
             "dark": (0.040, 0.040, 0.044), "bands": 0.0, "machinery": (0.070, 0.074, 0.082)},
    "tan": {"hull": (0.150, 0.115, 0.070), "variant": (0.120, 0.100, 0.070),
            "dark": (0.060, 0.045, 0.030), "bands": 0.60, "machinery": (0.090, 0.060, 0.040)},
}
VARIANT_SHARE = 0.35  # of the plates, painted in the palette's variant
BAND_DIRECTION = (0.55, 0.30, 0.78)  # across the bands: diagonal, as on the green Monitor
BAND_PERIOD = 0.30    # of the largest extent: about three bands across a hull
PRIMER = (0.130, 0.036, 0.020)  # red oxide, linear
PRIMER_SEAM = 0.55    # how much of a seam shows the primer
RUST = (0.105, 0.042, 0.016)
RUST_STREAK = 0.70    # how much of a rusty streak is rust
RUST_MACHINERY = 0.55
# `dropship`: it lands on its engines at the base, through the atmosphere
# base first. Thruster soot climbs from the base (SCORCH_RISE of the height,
# densest at the bottom), broken into vertical streaks; machinery near the
# engines is heat-tempered (straw to blue, as steel turns when heated);
# the surface facing down, the heat shield, is burnt and mottled.
SCORCH = (0.018, 0.015, 0.013)
SCORCH_RISE = 0.45
SCORCH_STRENGTH = 0.90
HEAT_RISE = 0.10
HEAT_STRAW = (0.30, 0.20, 0.07)
HEAT_BLUE = (0.05, 0.07, 0.17)
SHIELD = (0.045, 0.040, 0.036)
SHIELD_FACING = (-0.15, -0.65)  # normal z over which a face is heat shield, ramped
SHIELD_STRENGTH = 0.65
RECIPES = ("mech", "vehicle", "dropship")


class Graph:
    """A small builder for a shader graph made mostly of arithmetic."""

    def __init__(self, material):
        self.nodes = material.node_tree.nodes
        self.links = material.node_tree.links

    def value(self, v):
        node = self.nodes.new("ShaderNodeValue")
        node.outputs[0].default_value = v
        return node.outputs[0]

    def math(self, op, a, b=None, clamp=False):
        node = self.nodes.new("ShaderNodeMath")
        node.operation = op
        node.use_clamp = clamp
        for i, x in enumerate((a, b)):
            if x is None:
                continue
            if isinstance(x, (int, float)):
                node.inputs[i].default_value = x
            else:
                self.links.new(x, node.inputs[i])
        return node.outputs[0]

    def lerp(self, a, b, t):
        return self.math("ADD", a, self.math("MULTIPLY", self.math("SUBTRACT", b, a), t))

    def ramp(self, x, lo, hi):
        """0 below lo, 1 above hi, linear between."""
        return self.math("DIVIDE", self.math("SUBTRACT", x, lo), hi - lo, clamp=True)

    def invert(self, x):
        return self.math("SUBTRACT", 1.0, x)

    def grey(self, v):
        return self.rgb(v, v, v)

    def rgb(self, r, g, b):
        node = self.nodes.new("ShaderNodeCombineColor")
        for i, x in enumerate((r, g, b)):
            if isinstance(x, (int, float)):
                node.inputs[i].default_value = x
            else:
                self.links.new(x, node.inputs[i])
        return node.outputs[0]

    def scale(self, vector, factors):
        node = self.nodes.new("ShaderNodeVectorMath")
        node.operation = "MULTIPLY"
        self.links.new(vector, node.inputs[0])
        node.inputs[1].default_value = factors
        return node.outputs["Vector"]

    def dot(self, vector, direction):
        node = self.nodes.new("ShaderNodeVectorMath")
        node.operation = "DOT_PRODUCT"
        self.links.new(vector, node.inputs[0])
        node.inputs[1].default_value = direction
        return node.outputs["Value"]

    def noise(self, vector, scale, detail=2.0, roughness=0.5, w=0.0):
        node = self.nodes.new("ShaderNodeTexNoise")
        node.noise_dimensions = "4D"
        self.links.new(vector, node.inputs["Vector"])
        node.inputs["W"].default_value = w
        node.inputs["Scale"].default_value = scale
        node.inputs["Detail"].default_value = detail
        node.inputs["Roughness"].default_value = roughness
        return node.outputs["Fac"]

    # Colours as three channels, because the arithmetic is per channel.
    def c_lerp(self, a, b, t):
        return tuple(self.lerp(x, y, t) for x, y in zip(a, b))

    def c_mul(self, a, s):
        return tuple(self.math("MULTIPLY", x, s) for x in a)

    def c_sum(self, *terms):
        """Sum of (weight, colour) terms."""
        out = None
        for weight, colour in terms:
            part = self.c_mul(colour, weight)
            out = part if out is None else tuple(self.math("ADD", x, y) for x, y in zip(out, part))
        return out


def image(name, size, colour):
    img = bpy.data.images.new(name, size, size, alpha=False)
    img.colorspace_settings.name = "sRGB" if colour else "Non-Color"
    return img


def box_blur(a, radius):
    padded = np.pad(a, radius, mode="edge")
    c = np.pad(padded.cumsum(axis=0).cumsum(axis=1), ((1, 0), (1, 0)))
    k = 2 * radius + 1
    return (c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]) / (k * k)


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    markings_path = lens_path = None
    if "--markings" in args:
        at = args.index("--markings")
        markings_path = Path(args[at + 1]).resolve()
        del args[at:at + 2]
    if "--lens" in args:
        at = args.index("--lens")
        lens_path = Path(args[at + 1]).resolve()
        del args[at:at + 2]
    recipe = "mech"
    if "--recipe" in args:
        at = args.index("--recipe")
        recipe = args[at + 1]
        del args[at:at + 2]
        assert recipe in RECIPES, f"--recipe is one of {RECIPES}"
    palette = "olive"
    if "--palette" in args:
        at = args.index("--palette")
        palette = args[at + 1]
        del args[at:at + 2]
        assert palette in PALETTES, f"--palette is one of {sorted(PALETTES)}"
    baked, zones_path, out = args
    baked, out = Path(baked).resolve(), Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.open_mainfile(filepath=str(baked / "baked.blend"))
    for lc in bpy.context.view_layer.layer_collection.children:
        lc.exclude = lc.name == "high"
    bpy.context.view_layer.update()
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 1
    scene.render.bake.use_selected_to_active = False
    scene.render.bake.use_clear = True
    scene.render.bake.margin = 2

    parts = [ob for ob in bpy.data.collections["low"].objects
             if ob.type == "MESH" and ob.data.uv_layers and not ob.name.endswith("WINSH")
             and "DECL" not in ob.name]
    height = max((ob.matrix_world @ v.co).z for ob in parts for v in ob.data.vertices)
    # The largest extent, for what a vehicle sizes by its whole hull (the bands):
    # a flat hull's height made the 23 m tall, 87 m long shuttle's bands small and busy.
    span = max(height, *(max((ob.matrix_world @ v.co)[i] for ob in parts for v in ob.data.vertices)
                         - min((ob.matrix_world @ v.co)[i] for ob in parts for v in ob.data.vertices)
                         for i in (0, 1)))
    print(f"material: {len(plates(parts)[1])} plates on a Mech {height:.0f} units tall")

    ao_img = bpy.data.images.load(str(baked / "ao.png"))
    curve_img = bpy.data.images.load(str(baked / "curvature.png"))
    normal_img = bpy.data.images.load(str(baked / "normal.png"))
    zones_img = bpy.data.images.load(str(Path(zones_path).resolve()))
    for img in (ao_img, curve_img, normal_img, zones_img):
        img.colorspace_settings.name = "Non-Color"
    size = ao_img.size[0]

    # Soot: the holes' mask spread across the atlas, which keeps it to the
    # hole's own island and its immediate neighbours.
    zones = np.array(zones_img.pixels[:], dtype=np.float32).reshape(size, size, 4)
    cavity_mask = zones[..., 2]
    soot = np.clip(box_blur(box_blur(cavity_mask, SOOT_RADIUS), SOOT_RADIUS) * 3.0, 0, 1)
    soot_img = image("soot", size, colour=False)
    soot_img.pixels.foreach_set(np.dstack([soot, soot, soot, np.ones_like(soot)]).ravel())

    mat = bpy.data.materials.new("remake-paint")
    mat.use_nodes = True
    g = Graph(mat)
    g.nodes.clear()

    def sample(img):
        node = g.nodes.new("ShaderNodeTexImage")
        node.image = img
        return node.outputs["Color"]

    zone_split = g.nodes.new("ShaderNodeSeparateColor")
    g.links.new(sample(zones_img), zone_split.inputs["Color"])
    armour = g.math("ADD", zone_split.outputs["Red"], 0.0)
    machinery = g.math("ADD", zone_split.outputs["Green"], 0.0)
    cavity = g.math("ADD", zone_split.outputs["Blue"], 0.0)
    ao = g.math("ADD", sample(ao_img), 0.0)
    curv = g.math("ADD", sample(curve_img), 0.0)
    soot_t = g.math("MULTIPLY", g.math("ADD", sample(soot_img), 0.0), g.invert(cavity))

    plate_node = g.nodes.new("ShaderNodeAttribute")
    plate_node.attribute_type = "GEOMETRY"
    plate_node.attribute_name = "plate"
    plate = plate_node.outputs["Fac"]

    geometry = g.nodes.new("ShaderNodeNewGeometry")
    world = geometry.outputs["Position"]
    split_n = g.nodes.new("ShaderNodeSeparateXYZ")
    g.links.new(geometry.outputs["Normal"], split_n.inputs[0])
    nz = split_n.outputs["Z"]
    split_p = g.nodes.new("ShaderNodeSeparateXYZ")
    g.links.new(world, split_p.inputs[0])
    z = split_p.outputs["Z"]
    local = g.nodes.new("ShaderNodeTexCoord").outputs["Object"]
    per_height = 1.0 / height
    vehicle = recipe != "mech"
    # The weathering's scale: the Mech's height, or the world's for a vehicle.
    per_scale = 1.0 / WORLD_SCALE if vehicle else per_height
    print(f"material: recipe {recipe}" + (f", palette {palette}" if vehicle else ""))

    # Paint, and what happens to it.
    large = g.noise(local, 0.01, 3)
    fine = g.noise(local, 0.08, 8)
    chips = g.nodes.new("ShaderNodeTexNoise")
    chips.inputs["Scale"].default_value = WEAR_SCALE
    chips.inputs["Detail"].default_value = 6
    chips.inputs["Roughness"].default_value = 0.65
    g.links.new(local, chips.inputs["Vector"])

    seam = g.invert(g.ramp(curv, *SEAM))
    edge = g.ramp(curv, *EDGE)
    wear = g.math("MULTIPLY", g.math("MULTIPLY", g.ramp(curv, *WEAR_EDGE),
                                     g.ramp(chips.outputs["Fac"], *WEAR_BREAKUP)), armour)
    # Scratches: the thin contour of a noise stretched along the vertical, so
    # they run near level, in scattered patches.
    lines = g.noise(g.scale(world, (0.02, 0.02, 0.5)), 1.0, 0.0)
    scratch_line = g.invert(g.ramp(g.math("ABSOLUTE", g.math("SUBTRACT", lines, 0.5)), SCRATCH * 0.35, SCRATCH))
    scratch_patch = g.ramp(g.noise(world, 3.0 * per_scale, 2, w=7.0), *SCRATCH_PATCHES)
    scratch = g.math("MULTIPLY", g.math("MULTIPLY", scratch_line, scratch_patch),
                     g.math("MULTIPLY", armour, g.invert(wear)))
    # Rain streaks: noise stretched along the vertical, on vertical faces.
    stretch = VEHICLE_STREAK_STRETCH if vehicle else (0.05, 0.05, 0.004)
    streaks = g.ramp(g.noise(g.scale(world, stretch), 1.0, 3, w=3.0), 0.52, 0.72)
    streak = g.math("MULTIPLY", streaks, g.invert(g.math("ABSOLUTE", nz)))
    # Dust: from the ground up, broken up, and on what faces the sky.
    dust_low = g.invert(g.ramp(z, 0.0, DUST_RISE if vehicle else DUST_HEIGHT * height))
    dust_breakup = g.ramp(g.noise(world, 12.0 * per_scale, 4, w=11.0), 0.35, 0.65)
    dust_up = g.math("MULTIPLY", g.ramp(nz, 0.5, 0.95), 0.35)
    dust = g.math("MULTIPLY", g.math("MULTIPLY", g.math("ADD", dust_low, dust_up), dust_breakup),
                  DUST_STRENGTH, clamp=True)
    dust = g.math("MULTIPLY", dust, g.invert(cavity))
    oil = g.ramp(g.noise(world, 25.0 * per_scale, 3, w=5.0), 0.55, 0.72)

    paint_ref = VEHICLE_PAINT if vehicle else PAINT
    tint = g.math("ADD", 1.0, g.math("MULTIPLY", (VEHICLE_PLATE_TINT if vehicle else PLATE_TINT) * 2,
                                     g.math("SUBTRACT", plate, 0.5)))
    variation = g.math("ADD", 1.0, g.math("MULTIPLY", PAINT_VARIATION * 2, g.math("SUBTRACT", large, 0.5)))
    paint_l = g.math("MULTIPLY", g.math("MULTIPLY", paint_ref, tint), variation)
    paint_l = g.math("MULTIPLY", paint_l, g.invert(g.math("MULTIPLY", seam, SEAM_DARK)))
    paint_l = g.math("MULTIPLY", paint_l, g.math("ADD", 1.0, g.math("MULTIPLY", edge, EDGE_LIGHT)))
    paint_l = g.math("MULTIPLY", paint_l, g.invert(g.math("MULTIPLY", streak, VEHICLE_STREAK if vehicle else STREAK)))
    if vehicle:
        # Sun fade: paint facing the sky paler, in broad patches.
        fade = g.math("MULTIPLY", g.ramp(nz, 0.2, 0.9),
                      g.ramp(g.noise(world, FADE_PATCH, 3, w=29.0), 0.40, 0.62))
        paint_l = g.math("MULTIPLY", paint_l, g.math("ADD", 1.0, g.math("MULTIPLY", fade, FADE)))
    armour_c = (paint_l,) * 3
    if vehicle:
        # Colour, in the palette's hues, over the paint's own light and shade.
        pal = PALETTES[palette]
        shade = g.math("DIVIDE", paint_l, paint_ref)
        # A share of the plates (VARIANT_SHARE) repainted in the variant outright,
        # as the references' panels are: a patchwork, not a blend.
        hull = g.c_lerp(pal["hull"], pal["variant"], g.ramp(plate, 1.0 - VARIANT_SHARE, 1.0 - VARIANT_SHARE + 0.02))
        if pal["bands"] > 0:
            along = g.math("DIVIDE", g.dot(world, BAND_DIRECTION), BAND_PERIOD * span)
            drift = g.math("MULTIPLY", g.math("SUBTRACT", g.noise(world, 3.0 / span, 2, w=47.0), 0.5), 1.6)
            wave = g.math("SINE", g.math("MULTIPLY", g.math("ADD", along, drift), 2 * np.pi))
            band = g.math("MULTIPLY", g.ramp(wave, 0.25, 0.45), pal["bands"])
            hull = g.c_lerp(hull, pal["dark"], band)
        armour_c = tuple(g.math("MULTIPLY", c, shade) for c in hull)
        # Red-oxide primer in the seams, and rust running down in some streaks.
        armour_c = g.c_lerp(armour_c, PRIMER, g.math("MULTIPLY", seam, PRIMER_SEAM))
        rusty = g.ramp(g.noise(world, 4.0 * per_scale, 3, w=43.0), 0.50, 0.68)
        armour_c = g.c_lerp(armour_c, RUST, g.math("MULTIPLY", g.math("MULTIPLY", streak, rusty), RUST_STREAK))
    marked = g.value(0.0)
    if markings_path is not None:
        # Markings take the paint's own shading (seams, streaks, the plate's
        # tone), then wear with it.
        marks_img = bpy.data.images.load(str(markings_path))
        marks_img.alpha_mode = "STRAIGHT"
        marks_node = g.nodes.new("ShaderNodeTexImage")
        marks_node.image = marks_img
        marks_split = g.nodes.new("ShaderNodeSeparateColor")
        g.links.new(marks_node.outputs["Color"], marks_split.inputs["Color"])
        marked = g.math("ADD", marks_node.outputs["Alpha"], 0.0)
        shade = g.math("DIVIDE", paint_l, paint_ref)
        ink = tuple(g.math("MULTIPLY", marks_split.outputs[c], shade) for c in ("Red", "Green", "Blue"))
        armour_c = g.c_lerp(armour_c, ink, marked)
    if vehicle:
        # A chip shows the primer; its sharpest edge, the metal.
        armour_c = g.c_lerp(armour_c, PRIMER, wear)
        armour_c = g.c_lerp(armour_c, (WORN,) * 3, g.math("MULTIPLY", wear, g.ramp(curv, 0.72, 0.85)))
        # Scratches show the primer: bright metal specks read as noise at a
        # vehicle's scale (v_bdrope's first colour pass).
        armour_c = g.c_lerp(armour_c, PRIMER, g.math("MULTIPLY", scratch, 0.7))
    else:
        armour_c = g.c_lerp(g.c_lerp(armour_c, (WORN,) * 3, wear), (WORN * 0.9,) * 3, scratch)

    steel_shade = g.math("ADD", 0.9, g.math("MULTIPLY", 0.2, fine))
    steel_shade = g.math("MULTIPLY", steel_shade, g.invert(g.math("MULTIPLY", oil, OIL)))
    steel_shade = g.math("MULTIPLY", steel_shade, g.invert(g.math("MULTIPLY", seam, 0.4)))
    steel_shade = g.math("ADD", steel_shade, g.math("MULTIPLY", 1.2, edge))
    steel = tuple(g.math("MULTIPLY", c, steel_shade) for c in STEEL)
    if vehicle:
        # The palette's machinery colour, and rust in patches on it.
        steel = tuple(g.math("MULTIPLY", c, steel_shade) for c in PALETTES[palette]["machinery"])
        corroded = g.ramp(g.noise(world, 8.0 * per_scale, 4, w=53.0), 0.55, 0.75)
        steel = g.c_lerp(steel, tuple(g.math("MULTIPLY", c, steel_shade) for c in RUST),
                         g.math("MULTIPLY", corroded, RUST_MACHINERY))

    scorch = shield = g.value(0.0)
    if recipe == "dropship":
        # Heat tempering on the machinery near the engines: straw to blue.
        heat = g.invert(g.ramp(z, 0.0, HEAT_RISE * height))
        temper = g.c_lerp(HEAT_STRAW, HEAT_BLUE, g.ramp(g.noise(world, 6.0 * per_scale, 3, w=31.0), 0.35, 0.65))
        tempered = tuple(g.math("MULTIPLY", c, steel_shade) for c in temper)
        steel = g.c_lerp(steel, tempered, g.math("MULTIPLY", heat, 0.8))

    colour = g.c_sum((armour, armour_c), (machinery, steel), (cavity, (CAVITY,) * 3))
    colour = g.c_lerp(colour, SOOT, g.math("MULTIPLY", soot_t, SOOT_STRENGTH))
    if recipe == "dropship":
        # The heat shield: what faces down is burnt, mottled.
        facing_down = g.ramp(g.math("MULTIPLY", nz, -1.0), -SHIELD_FACING[0], -SHIELD_FACING[1])
        mottle = g.math("ADD", 0.55, g.math("MULTIPLY", 0.45, g.noise(world, 20.0 * per_scale, 5, 0.6, w=37.0)))
        shield = g.math("MULTIPLY", facing_down, mottle)
        shield = g.math("MULTIPLY", shield, SHIELD_STRENGTH, clamp=True)
        colour = g.c_lerp(colour, SHIELD, shield)
        # Thruster soot from the base, in vertical streaks.
        rise = g.invert(g.ramp(z, 0.0, SCORCH_RISE * height))
        rise = g.math("POWER", rise, 1.6)
        tongues = g.noise(g.scale(world, (0.0015, 0.0015, 0.00012)), 1.0, 4, 0.55, w=41.0)
        reach_up = g.ramp(g.math("ADD", rise, g.math("MULTIPLY", g.math("SUBTRACT", tongues, 0.5), 0.9)), 0.15, 0.75)
        scorch = g.math("MULTIPLY", reach_up, SCORCH_STRENGTH, clamp=True)
        scorch = g.math("MULTIPLY", scorch, g.invert(cavity))
        colour = g.c_lerp(colour, SCORCH, scorch)
    colour = g.c_lerp(colour, DUST, dust)
    # A hole is black whatever settles round its mouth.
    colour = g.c_lerp(colour, (CAVITY,) * 3, cavity)
    colour = g.c_mul(colour, g.lerp(1.0, ao, GRIME))

    smudge = g.math("MULTIPLY", 0.25, g.math("SUBTRACT", g.noise(world, 30.0 * per_scale, 3, w=2.0), 0.5))
    rough_paint = g.math("ADD", g.math("ADD", ROUGH_PAINT, smudge),
                         g.math("ADD", g.math("MULTIPLY", 0.2, seam), g.math("MULTIPLY", 0.1, streak)))
    rough_armour = g.lerp(g.lerp(rough_paint, ROUGH_WORN, wear), ROUGH_WORN, scratch)
    rough_steel = g.lerp(ROUGH_STEEL, ROUGH_OIL, oil)
    rough = g.math("ADD", g.math("ADD", g.math("MULTIPLY", armour, rough_armour),
                                 g.math("MULTIPLY", machinery, rough_steel)),
                   g.math("MULTIPLY", cavity, ROUGH_CAVITY))
    rough = g.lerp(g.lerp(rough, ROUGH_SOOT, g.math("MULTIPLY", soot_t, SOOT_STRENGTH)), ROUGH_DUST, dust)
    metal = g.math("ADD", g.math("ADD", wear, scratch), g.math("MULTIPLY", machinery, METAL_STEEL))
    metal = g.math("MULTIPLY", metal, g.invert(dust))
    mask = g.math("MULTIPLY", armour, g.invert(g.math("ADD", wear, scratch, clamp=True)))
    mask = g.math("MULTIPLY", mask, g.invert(dust))
    mask = g.math("MULTIPLY", mask, g.invert(g.math("MULTIPLY", soot_t, SOOT_STRENGTH)))
    mask = g.math("MULTIPLY", mask, g.invert(marked))
    if recipe == "dropship":
        # Soot and the burnt shield are rough and dull, and take no camouflage.
        burnt = g.math("ADD", scorch, shield, clamp=True)
        rough = g.lerp(rough, ROUGH_SOOT, burnt)
        metal = g.math("MULTIPLY", metal, g.invert(burnt))
        mask = g.math("MULTIPLY", mask, g.invert(burnt))
    if lens_path is not None:
        # The lens, over everything: glass in its ring, only the occlusion's
        # grime on it.
        lens_img = bpy.data.images.load(str(lens_path))
        lens_img.colorspace_settings.name = "Non-Color"
        lens_split = g.nodes.new("ShaderNodeSeparateColor")
        g.links.new(sample(lens_img), lens_split.inputs["Color"])
        on = lens_split.outputs["Red"]
        lx = g.math("SUBTRACT", g.math("MULTIPLY", lens_split.outputs["Green"], 2.0), 1.0)
        ly = g.math("SUBTRACT", g.math("MULTIPLY", lens_split.outputs["Blue"], 2.0), 1.0)
        r = g.math("SQRT", g.math("ADD", g.math("MULTIPLY", lx, lx), g.math("MULTIPLY", ly, ly)))
        red_edge, ring_in, ring_out = LENS_LAYOUT
        soft = 0.02
        # How far out of the glass, into the ring, and out of the ring again.
        past_glass = g.ramp(r, red_edge - soft, red_edge)
        in_ring = g.math("MULTIPLY", g.ramp(r, ring_in - soft, ring_in),
                         g.invert(g.ramp(r, ring_out, ring_out + soft)))
        across_ring = g.math("DIVIDE", g.math("SUBTRACT", r, ring_in), ring_out - ring_in, clamp=True)
        rounding = g.math("ADD", 0.45, g.math("MULTIPLY", 0.55, g.math("SINE", g.math("MULTIPLY", across_ring, np.pi))))
        ring_c = g.c_lerp(LENS_GROOVE, g.c_mul(LENS_RING, rounding), in_ring)
        dome = g.math("POWER", g.math("DIVIDE", r, red_edge, clamp=True), LENS_DOME)
        glass = g.c_lerp(LENS_CORE, LENS_RIM, dome)
        gx = g.math("SUBTRACT", lx, LENS_GLINT[0])
        gy = g.math("SUBTRACT", ly, LENS_GLINT[1])
        gr = g.math("SQRT", g.math("ADD", g.math("MULTIPLY", gx, gx), g.math("MULTIPLY", gy, gy)))
        glint = g.invert(g.ramp(gr, LENS_GLINT[2] * 0.4, LENS_GLINT[2]))
        glass = g.c_lerp(glass, LENS_GLINT[3], glint)
        lens_c = g.c_mul(g.c_lerp(glass, ring_c, past_glass), g.lerp(1.0, ao, GRIME))
        colour = g.c_lerp(colour, lens_c, on)
        rough = g.lerp(rough, g.lerp(ROUGH_LENS, ROUGH_RING, past_glass), on)
        metal = g.lerp(metal, g.math("MULTIPLY", in_ring, METAL_RING), on)
        mask = g.math("MULTIPLY", mask, g.invert(on))

    # The camouflage fields.
    along = g.math("DIVIDE", g.dot(world, STRIPE_DIRECTION), STRIPE_PERIOD * height)
    wander = g.math("MULTIPLY", g.math("SUBTRACT", g.noise(world, 5.0 * per_height, 2, w=13.0), 0.5),
                    STRIPE_WARP * 2)
    wave = g.math("SINE", g.math("MULTIPLY", g.math("ADD", along, wander), 2 * np.pi))
    ends = g.ramp(g.noise(world, 9.0 * per_height, 2, w=17.0), 0.22, 0.45)
    stripe = g.math("MULTIPLY", g.math("ADD", 0.5, g.math("MULTIPLY", 0.5, wave)), ends)
    blotch_a = g.noise(world, 1.0 / (BLOTCH_SIZE * height), 3, 0.55, w=19.0)
    blotch_b = g.noise(world, 1.0 / (BLOTCH_SIZE * height), 3, 0.55, w=23.0)

    channels = {
        "albedo": g.rgb(*colour),
        "orm": g.rgb(ao, rough, metal),
        "paint_mask": g.grey(mask),
        "camo_plate": g.grey(plate),
        "camo_stripe": g.grey(stripe),
        "camo_blotch_a": g.grey(blotch_a),
        "camo_blotch_b": g.grey(blotch_b),
    }
    emission = g.nodes.new("ShaderNodeEmission")
    output = g.nodes.new("ShaderNodeOutputMaterial")
    g.links.new(emission.outputs["Emission"], output.inputs["Surface"])
    target = g.nodes.new("ShaderNodeTexImage")

    for ob in parts:
        ob.data.materials.clear()
        ob.data.materials.append(mat)
    bpy.ops.object.select_all(action="DESELECT")
    for ob in parts:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]

    fields = {}
    for name, socket in channels.items():
        img = image(name, size, colour=name == "albedo")
        target.image = img
        g.nodes.active = target
        g.links.new(socket, emission.inputs["Color"])
        bpy.ops.object.bake(type="EMIT")
        if name.startswith("camo_"):
            fields[name] = np.array(img.pixels[:], dtype=np.float32).reshape(size, size, 4)[..., 0]
            continue
        img.filepath_raw = str(out / f"{name}.png")
        img.file_format = "PNG"
        img.save()
        print(f"material: baked {name}.png")

    camo = bpy.data.images.new("camo", size, size, alpha=True)
    camo.colorspace_settings.name = "Non-Color"
    camo.alpha_mode = "STRAIGHT"
    camo.pixels.foreach_set(np.dstack([fields["camo_plate"], fields["camo_stripe"],
                                       fields["camo_blotch_a"], fields["camo_blotch_b"]]).ravel())
    camo.filepath_raw = str(out / "camo.png")
    camo.file_format = "PNG"
    bpy.context.scene.render.image_settings.color_mode = "RGBA"
    camo.save()
    print("material: baked camo.png (plate, stripe, blotch, blotch)")

    # The preview: the textures wired as the shell's shader uses them.
    preview = bpy.data.materials.new("remake-preview")
    preview.use_nodes = True
    nodes, links = preview.node_tree.nodes, preview.node_tree.links
    bsdf = nodes["Principled BSDF"]
    albedo = nodes.new("ShaderNodeTexImage")
    albedo.name = "albedo"
    albedo.image = bpy.data.images.load(str(out / "albedo.png"))
    orm = nodes.new("ShaderNodeTexImage")
    orm.image = bpy.data.images.load(str(out / "orm.png"))
    orm.image.colorspace_settings.name = "Non-Color"
    split = nodes.new("ShaderNodeSeparateColor")
    normal = nodes.new("ShaderNodeTexImage")
    normal.image = normal_img
    normal_map = nodes.new("ShaderNodeNormalMap")
    links.new(albedo.outputs["Color"], bsdf.inputs["Base Color"])
    links.new(orm.outputs["Color"], split.inputs["Color"])
    links.new(split.outputs["Green"], bsdf.inputs["Roughness"])
    links.new(split.outputs["Blue"], bsdf.inputs["Metallic"])
    links.new(normal.outputs["Color"], normal_map.inputs["Color"])
    links.new(normal_map.outputs["Normal"], bsdf.inputs["Normal"])
    for ob in parts:
        ob.data.materials.clear()
        ob.data.materials.append(preview)
    glass = bpy.data.materials.new("remake-glass-preview")
    glass.use_nodes = True
    gb = glass.node_tree.nodes["Principled BSDF"]
    gb.inputs["Base Color"].default_value = (0.02, 0.03, 0.04, 1)
    gb.inputs["Roughness"].default_value = 0.08
    gb.inputs["Metallic"].default_value = 0.0
    for ob in bpy.data.collections["low"].objects:
        if ob.name.endswith("WINSH"):
            ob.data.materials.clear()
            ob.data.materials.append(glass)
    bpy.ops.wm.save_as_mainfile(filepath=str(out / "painted.blend"), copy=True)
    print("material: wrote albedo.png, orm.png, paint_mask.png, camo.png and painted.blend")


main()
