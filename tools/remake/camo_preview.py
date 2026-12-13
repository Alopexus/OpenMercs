"""Render a painted Mech in camouflage schemes, as the game's shader will draw it.

    blender -b --factory-startup --python tools/remake/camo_preview.py -- \
        <painted-dir> <schemes.json> <output-dir> [--panel 768] [--only name,name]
        [--number 07 --slots number.png --digits digits.png] [--view left]
        [--insignia THHANSON.png --insignia-slots insignia.png]
        [--skies <mercs-remake skies dir> --mission bet1scn1] [--transparent]

Reads `material.py`'s `painted.blend`, `albedo.png`, `paint_mask.png` and
`camo.png`, and draws each scheme on the Mech in a shader built as the runtime
one will be, so what the owner judges here is what the game will show:

    colour = scheme's colour at this texel, from camo.png's fields
    albedo = albedo * mix(1, colour / PAINT, paint_mask)

A scheme names only colours; the shapes are the Mech's own baked fields:

- `base`: one colour, or a patchwork of several, chosen per plate by the plate
  field (camo.png red). The original's schemes 0 to 2 are patchworks of the
  same three colours, in three orders.
- `stripes`: two colours, the outer and the inner of a tiger stripe, cut from
  the stripe field (green) at STRIPE_CUTS.
- `blotches`: two colours laid over the base where each of the two blotch
  fields (blue, alpha) passes BLOTCH_CUTS; `dark`, an optional third, where
  the first field passes BLOTCH_DARK, inside the first blotches.

A scheme may set its own `stripe_cuts`, `blotch_cuts` and `blotch_dark`, to
make its stripes narrower or its blotches larger than the defaults.

With `--number`, the unit number is drawn in `markings.py`'s slots from
`decals.py`'s digit strip, as the shader will draw each actor's own: two
digits across a slot, the fill in NUMBER_FILL and its outline in
NUMBER_EDGE, over the camouflage, and worn and dusted with the paint.

With `--insignia`, the team's insignia is painted on the armour under the
insignia plates, in `markings.py`'s slots (`--insignia-slots insignia.png`),
as the shader will paint each actor's team's: fitted inside the plate's
square by the image's own aspect, never stretched, and only where the
image is opaque. Like the number it sits under the paint mask and takes the
paint's shading, so it chips and dusts with the paint; on top of that it
flakes where the slots' wear passes INSIGNIA_WEAR, and fades INSIGNIA_FADE
toward the paint under it. The plate cards (the `DECL` parts) are never
drawn.

The windscreen is coated glass reflecting a mission's sky, as the shader
will draw it (the owner's choice, 2026-09-26, from six looks and then four
shinier steps of the coated one). Like the archive's canopies, which are the
mission's cloud sheet, it takes the mission's own sky, from `mercs-remake
skies` (`--skies`, `--mission`): R is the view reflected in the glass;

    above the horizon  the cloud sheet as a flat layer overhead, hazing to the
                       sky colour toward the horizon (HAZE)
    below it           the ground's mean colour, half its own hue, in the
                       Mech's shade straight down and sunlit toward the
                       horizon (GROUND), hazing to the sky colour (GROUND_HAZE)
    at the horizon     a thin bright band (HORIZON)
    F                  Schlick, GLASS_F0 head on
    colour             GLASS_BODY (1 - F) + F (sharp + GLASS_COAT blur) tint
                       + the sun along R, all shaded under the brow (BROW)

where the blur is a soft coat's reflection, the sky's mean against the
ground's along R.z (COAT_BLEND). The windscreen faces forward and down, so
from level or above it mostly reflects the ground and reads dark, as the
concept draws it; the sky shows looking up at it. It is unlit, as a
reflection is, and shaded smooth (`atlas.smooth_glass`). Without `--skies`
it reflects the colour most missions author, 64,64,255, over a grey ground.

Colours are sRGB, 0 to 255, as a scheme is written by hand or measured.
`schemes.json` holds a list under "schemes", each with a "name". The original
eight are measured from the archive's plate textures and so live under
`imports/`, never in the repository.

Writes `camo-<name>.png` for each scheme and `camo-sheet.png`, four across.
The view is the three-quarter, or with `--view` one of VIEWS, from the side
the name gives, looking in.
"""
import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Euler, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from atlas import GLASS, smooth_glass  # noqa: E402

PAINT = 0.20          # material.py's paint: what the albedo's paint is a multiple of
STRIPE_CUTS = (0.60, 0.74)
BLOTCH_CUTS = (0.52, 0.53)
BLOTCH_DARK = 0.60
EDGE = 0.015          # the soft width of every cut, so edges are not stair-stepped
MARGIN = 1.12
VIEWS = {"three-quarter": (0.62, -0.69, 0.38), "front": (0, -1, 0.15), "back": (0, 1, 0.15),
         "left": (1, 0, 0.15), "right": (-1, 0, 0.15), "left-rear": (0.62, 0.69, 0.3)}
NUMBER_FILL = (222, 218, 204)
NUMBER_EDGE = (24, 24, 24)
# The insignia's wear, chosen by the owner on 2026-09-26 from four levels
# (clean, the paint's alone, light, heavy): light, 5% flaked and a little faded.
INSIGNIA_WEAR = 0.95  # the slots' wear rank over which the insignia has flaked off
INSIGNIA_FADE = 0.08  # how far what is left fades toward the paint under it
SUN = (50, -35)       # the preview sun's rotation about x and z, degrees
# The windscreen: coated glass (look "B" of the owner's steps).
GLASS_BODY = (0.008, 0.010, 0.014)  # linear: what shows through, head on
GLASS_F0 = 0.14       # the coating's reflectance head on
GLASS_TINT = (0.85, 0.95, 1.0)      # the coating's cast on what it reflects
GLASS_COAT = 0.35     # the blurred coat, against the sharp reflection's F0
SKY_RADIANCE = 0.9    # the reflected sky against the preview's world (0.44)
SHEET_SCALE = 0.35    # sheet repeats per unit of R.xy / R.z: the layer's height
HAZE = 0.30           # R.z over which the sheet hazes into the sky colour
GROUND = (0.45, 2.6, (-0.95, -0.25), 0.5)  # the reflected ground: its shade, how
                      # much brighter sunlit, the R.z it turns sunlit over, and
                      # how much of its own hue it keeps (the rest grey)
GROUND_HAZE = 0.35    # -R.z over which the reflected ground hazes into the sky
HORIZON = (0.8, 0.05)  # the horizon band's strength, and its half-width in R.z
COAT_BLEND = (-0.7, 0.5)  # R.z over which the coat's blur turns from ground to sky
BROW = (0.30, 0.043)  # the reflection's least under the brow, and over what share
                      # of the Mech's height below the glass's top edge it recovers
GLINT = (200.0, 6.0)  # the sun's sharpness along R, and its brightness
DEFAULT_SKY = ((64, 64, 255), (128, 128, 128))  # sky and ground without --skies


def options():
    args = sys.argv[sys.argv.index("--") + 1:]
    parsed = {"panel": 768, "only": "", "number": "", "slots": "", "digits": "", "view": "three-quarter",
              "insignia": "", "insignia-slots": "", "skies": "", "mission": "bet1scn1", "transparent": False}
    positional = []
    it = iter(args)
    for arg in it:
        if arg in ("--panel", "--only", "--number", "--slots", "--digits", "--view", "--insignia",
                   "--insignia-slots", "--skies", "--mission"):
            parsed[arg[2:]] = next(it)
        elif arg == "--transparent":
            # The backdrop left out (alpha 0), the world's light kept: for a sheet on another
            # backdrop (the owner's black, 2026-12-01). The world colour lights the Mech, so it stays.
            parsed["transparent"] = True
        else:
            positional.append(arg)
    parsed["panel"] = int(parsed["panel"])
    parsed["painted"], parsed["schemes"], parsed["out"] = (Path(p).resolve() for p in positional)
    return parsed


def linear(c):
    c = c / 255.0
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


class Graph:
    def __init__(self, tree):
        self.nodes, self.links = tree.nodes, tree.links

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

    def cut(self, x, at):
        """0 below `at`, 1 above, over a soft EDGE."""
        return self.math("DIVIDE", self.math("SUBTRACT", x, at - EDGE / 2), EDGE, clamp=True)

    def c_lerp(self, a, b, t):
        return tuple(self.lerp(x, y, t) for x, y in zip(a, b))


def draw_number(g, tree, tinted, mask, albedo_g, textures, number):
    """The unit number over the tinted colour: slot coordinates from
    `number.png`, the digits from the strip, as the shader will."""
    slots = tree.nodes.new("ShaderNodeTexImage")
    slots.image = textures["slots"]
    split = tree.nodes.new("ShaderNodeSeparateColor")
    g.links.new(slots.outputs["Color"], split.inputs["Color"])
    x, y, inside = split.outputs["Red"], split.outputs["Green"], split.outputs["Blue"]
    x2 = g.math("MULTIPLY", g.math("MINIMUM", x, 0.9999), 2.0)
    second = g.math("FLOOR", x2)
    # Each digit is sampled with a coordinate that runs on smoothly across the
    # middle, and the right one chosen after: one coordinate jumping from the
    # first digit's cell to the second's made the renderer pick a coarse mip
    # level there, a hairline between the digits. The engine must do the same.
    glyphs = []
    for digit, start in ((number[0], 0.0), (number[1], 1.0)):
        u = g.math("DIVIDE", g.math("ADD", float(digit), g.math("SUBTRACT", x2, start)), 10.0)
        uv = tree.nodes.new("ShaderNodeCombineXYZ")
        g.links.new(u, uv.inputs[0])
        g.links.new(g.math("SUBTRACT", 1.0, y), uv.inputs[1])
        strip = tree.nodes.new("ShaderNodeTexImage")
        strip.image = textures["digits"]
        strip.extension = "CLIP"
        g.links.new(uv.outputs["Vector"], strip.inputs["Vector"])
        split_glyph = tree.nodes.new("ShaderNodeSeparateColor")
        g.links.new(strip.outputs["Color"], split_glyph.inputs["Color"])
        glyphs.append(split_glyph.outputs)
    glyph_fill = g.lerp(glyphs[0]["Red"], glyphs[1]["Red"], second)
    glyph_edge = g.lerp(glyphs[0]["Green"], glyphs[1]["Green"], second)
    on = g.math("MULTIPLY", g.math("GREATER_THAN", inside, 0.5), mask)
    shade = g.math("MINIMUM", g.math("DIVIDE", albedo_g, PAINT), 1.3)
    fill = g.math("MULTIPLY", glyph_fill, on)
    edge = g.math("MULTIPLY", glyph_edge, on)
    out = []
    for c, f, e in zip(tinted, NUMBER_FILL, NUMBER_EDGE):
        c = g.lerp(c, g.math("MULTIPLY", linear(e), shade), edge)
        out.append(g.lerp(c, g.math("MULTIPLY", linear(f), shade), fill))
    return out


def draw_insignia(g, tree, tinted, mask, albedo_g, textures):
    """The team's insignia over the tinted colour, in its slots from
    `insignia.png`: under the paint mask, shaded by the paint, flaked by the
    slots' wear and faded toward the paint, as the shader will."""
    slots = tree.nodes.new("ShaderNodeTexImage")
    slots.image = textures["insignia_slots"]
    split = tree.nodes.new("ShaderNodeSeparateColor")
    g.links.new(slots.outputs["Color"], split.inputs["Color"])
    x, y, inside = split.outputs["Red"], split.outputs["Green"], split.outputs["Blue"]
    image = textures["insignia"]
    width, height = image.size
    scale = (height / width, 1.0) if width < height else (1.0, width / height)
    uv = tree.nodes.new("ShaderNodeCombineXYZ")
    for i, c in enumerate((x, y)):
        g.links.new(g.math("ADD", g.math("MULTIPLY", g.math("SUBTRACT", c, 0.5), scale[i]), 0.5), uv.inputs[i])
    tex = tree.nodes.new("ShaderNodeTexImage")
    tex.image = image
    tex.extension = "CLIP"
    g.links.new(uv.outputs["Vector"], tex.inputs["Vector"])
    ink = tree.nodes.new("ShaderNodeSeparateColor")
    g.links.new(tex.outputs["Color"], ink.inputs["Color"])
    flaked = g.cut(slots.outputs["Alpha"], INSIGNIA_WEAR)
    on = g.math("MULTIPLY", g.math("MULTIPLY", g.math("GREATER_THAN", inside, 0.5), mask), tex.outputs["Alpha"])
    on = g.math("MULTIPLY", on, g.math("SUBTRACT", 1.0, flaked))
    shade = g.math("MINIMUM", g.math("DIVIDE", albedo_g, PAINT), 1.3)
    return [g.lerp(c, g.lerp(g.math("MULTIPLY", ink.outputs[ch], shade), c, INSIGNIA_FADE), on)
            for c, ch in zip(tinted, ("Red", "Green", "Blue"))]


def scheme_material(scheme, textures, number=""):
    mat = bpy.data.materials.new(f"camo-{scheme['name']}")
    mat.use_nodes = True
    tree = mat.node_tree
    g = Graph(tree)
    bsdf = tree.nodes["Principled BSDF"]

    def sample(img):
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = img
        return node

    def channels(node):
        split = tree.nodes.new("ShaderNodeSeparateColor")
        g.links.new(node.outputs["Color"], split.inputs["Color"])
        return split.outputs["Red"], split.outputs["Green"], split.outputs["Blue"]

    albedo = channels(sample(textures["albedo"]))
    mask = channels(sample(textures["paint_mask"]))[0]
    camo_node = sample(textures["camo"])
    plate, stripe, blotch_a = channels(camo_node)
    blotch_b = camo_node.outputs["Alpha"]

    lin = lambda c: tuple(linear(x) for x in c)
    base = [lin(c) for c in scheme["base"]]
    colour = base[0]
    for i, c in enumerate(base[1:], start=1):
        colour = g.c_lerp(colour, c, g.cut(plate, i / len(base)))
    if "stripes" in scheme:
        outer, inner = (lin(c) for c in scheme["stripes"])
        cuts = scheme.get("stripe_cuts", STRIPE_CUTS)
        colour = g.c_lerp(colour, outer, g.cut(stripe, cuts[0]))
        colour = g.c_lerp(colour, inner, g.cut(stripe, cuts[1]))
    if "blotches" in scheme:
        first, second = (lin(c) for c in scheme["blotches"])
        cuts = scheme.get("blotch_cuts", BLOTCH_CUTS)
        colour = g.c_lerp(colour, first, g.cut(blotch_a, cuts[0]))
        colour = g.c_lerp(colour, second, g.cut(blotch_b, cuts[1]))
        if "dark" in scheme:
            colour = g.c_lerp(colour, lin(scheme["dark"]), g.cut(blotch_a, scheme.get("blotch_dark", BLOTCH_DARK)))

    tinted = [g.math("MULTIPLY", a, g.lerp(1.0, g.math("DIVIDE", c, PAINT), mask))
              for a, c in zip(albedo, colour)]
    if number:
        tinted = draw_number(g, tree, tinted, mask, albedo[1], textures, number)
    if "insignia" in textures:
        tinted = draw_insignia(g, tree, tinted, mask, albedo[1], textures)
    combine = tree.nodes.new("ShaderNodeCombineColor")
    for i, x in enumerate(tinted):
        g.links.new(x, combine.inputs[i])

    orm = channels(sample(textures["orm"]))
    normal_map = tree.nodes.new("ShaderNodeNormalMap")
    g.links.new(sample(textures["normal"]).outputs["Color"], normal_map.inputs["Color"])
    g.links.new(combine.outputs[0], bsdf.inputs["Base Color"])
    g.links.new(orm[1], bsdf.inputs["Roughness"])
    g.links.new(orm[2], bsdf.inputs["Metallic"])
    g.links.new(normal_map.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def glass_material(glass, height, sky):
    """The windscreen's material: coated glass reflecting `sky` (a sheet
    image or None, the sky's and the ground's sRGB colours), as the shader will
    draw it. See the module's head."""
    sheet_image, sky_rgb, ground_rgb = sky
    mat = bpy.data.materials.new("remake-glass")
    mat.use_nodes = True
    tree = mat.node_tree
    g = Graph(tree)
    nodes, links = tree.nodes, tree.links
    nodes.clear()

    def vmath(op, a, b):
        node = nodes.new("ShaderNodeVectorMath")
        node.operation = op
        links.new(a, node.inputs[0])
        if isinstance(b, tuple):
            node.inputs[1].default_value = b
        else:
            links.new(b, node.inputs[1])
        return node.outputs["Value"] if op == "DOT_PRODUCT" else node.outputs["Vector"]

    def ramp(x, lo, hi):
        return g.math("DIVIDE", g.math("SUBTRACT", x, lo), hi - lo, clamp=True)

    geo = nodes.new("ShaderNodeNewGeometry")
    incoming, normal = geo.outputs["Incoming"], geo.outputs["Normal"]
    toward = nodes.new("ShaderNodeVectorMath")
    toward.operation = "SCALE"
    links.new(incoming, toward.inputs[0])
    toward.inputs["Scale"].default_value = -1.0
    reflected = vmath("REFLECT", toward.outputs["Vector"], normal)
    split = nodes.new("ShaderNodeSeparateXYZ")
    links.new(reflected, split.inputs[0])
    rx, ry, rz = split.outputs

    sky_bg = tuple(linear(c) for c in sky_rgb)
    shade = [linear(c) * GROUND[0] for c in ground_rgb]
    grey = sum(shade) / 3
    ground = tuple(grey + GROUND[3] * (c - grey) for c in shade)
    if sheet_image is not None:
        texture = nodes.new("ShaderNodeTexImage")
        texture.image = sheet_image
        texture.extension = "REPEAT"
        up = g.math("MAXIMUM", rz, 0.05)
        uv = nodes.new("ShaderNodeCombineXYZ")
        for i, r in enumerate((rx, ry)):
            links.new(g.math("ADD", g.math("MULTIPLY", g.math("DIVIDE", r, up), SHEET_SCALE), 0.5), uv.inputs[i])
        links.new(uv.outputs["Vector"], texture.inputs["Vector"])
        sheet_split = nodes.new("ShaderNodeSeparateColor")
        links.new(texture.outputs["Color"], sheet_split.inputs["Color"])
        sheet = [sheet_split.outputs[ch] for ch in ("Red", "Green", "Blue")]
        pixels = list(sheet_image.pixels)
        sheet_mean = [sum(linear(pixels[k] * 255) for k in range(i, len(pixels), 4)) / (len(pixels) // 4)
                      for i in range(3)]
    else:
        sheet, sheet_mean = list(sky_bg), list(sky_bg)

    haze = ramp(rz, 0.0, HAZE)
    below = ramp(g.math("MULTIPLY", rz, -1.0), 0.0, 0.02)
    far = g.math("SUBTRACT", 1.0, ramp(g.math("MULTIPLY", rz, -1.0), 0.0, GROUND_HAZE))
    sunlit = g.lerp(1.0, GROUND[1], ramp(rz, *GROUND[2]))
    near_horizon = g.math("SUBTRACT", 1.0, ramp(g.math("ABSOLUTE", rz), 0.0, HORIZON[1]))
    horizon_band = g.math("MULTIPLY", g.math("MULTIPLY", near_horizon, near_horizon), HORIZON[0])
    horizon_colour = [min(1.0, 0.6 * c + 0.4 * max(sky_bg)) for c in sky_bg]
    up_share = ramp(rz, *COAT_BLEND)

    # The brow keeps the sky off the top of the glass.
    corners = [glass.matrix_world @ v.co for v in glass.data.vertices]
    z_top = max(c.z for c in corners)
    position = nodes.new("ShaderNodeSeparateXYZ")
    links.new(geo.outputs["Position"], position.inputs[0])
    brow = g.lerp(1.0, BROW[0], g.math("SUBTRACT", 1.0,
                  ramp(g.math("SUBTRACT", z_top, position.outputs["Z"]), 0.0, BROW[1] * height)))

    cos = g.math("MAXIMUM", vmath("DOT_PRODUCT", normal, incoming), 0.0)
    fresnel = g.math("ADD", GLASS_F0, g.math("MULTIPLY", 1.0 - GLASS_F0,
                                             g.math("POWER", g.math("SUBTRACT", 1.0, cos), 5.0)))
    sun = Euler((math.radians(SUN[0]), 0, math.radians(SUN[1]))).to_matrix() @ Vector((0, 0, 1))
    glint = g.math("MULTIPLY", g.math("POWER", g.math("MAXIMUM", vmath("DOT_PRODUCT", reflected, tuple(sun)), 0.0),
                                      GLINT[0]), g.math("MULTIPLY", fresnel, GLINT[1]))
    out = []
    for c in range(3):
        sky_c = g.lerp(sky_bg[c], sheet[c], haze)
        floor = g.lerp(g.math("MULTIPLY", sunlit, ground[c]), sky_bg[c], g.math("MULTIPLY", far, far))
        sharp = g.math("MULTIPLY", g.lerp(sky_c, floor, below), SKY_RADIANCE)
        sharp = g.math("ADD", sharp, g.math("MULTIPLY", horizon_band, horizon_colour[c] * SKY_RADIANCE))
        sky_mean = (0.5 * sky_bg[c] + 0.5 * sheet_mean[c]) * SKY_RADIANCE
        blur = g.lerp(ground[c] * SKY_RADIANCE, sky_mean, up_share)
        reflection = g.math("ADD", sharp, g.math("MULTIPLY", blur, GLASS_COAT / GLASS_F0))
        reflection = g.math("MULTIPLY", g.math("MULTIPLY", reflection, GLASS_TINT[c]), brow)
        colour = g.math("ADD", GLASS_BODY[c] * 1.0, g.math("MULTIPLY", g.math("SUBTRACT", reflection,
                                                                             GLASS_BODY[c]), fresnel))
        out.append(g.math("ADD", colour, g.math("MULTIPLY", glint, brow)))
    combine = nodes.new("ShaderNodeCombineColor")
    for i, x in enumerate(out):
        links.new(x, combine.inputs[i])
    emission = nodes.new("ShaderNodeEmission")
    links.new(combine.outputs[0], emission.inputs["Color"])
    output = nodes.new("ShaderNodeOutputMaterial")
    links.new(emission.outputs[0], output.inputs["Surface"])
    return mat


def load_sky(o):
    """The mission's sky for the glass: its sheet, sky and ground colours."""
    if not o["skies"]:
        print("camo: no --skies; the glass reflects the most common authored sky")
        return None, *DEFAULT_SKY
    skies = Path(o["skies"]).resolve()
    scene = json.loads((skies / "skies.json").read_text())["scenes"][o["mission"]]
    image = bpy.data.images.load(str(skies / scene["sheet"]))
    return image, tuple(scene["sky"]), tuple(scene["ground"] or DEFAULT_SKY[1])


def main():
    o = options()
    painted, out, panel = o["painted"], o["out"], o["panel"]
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.open_mainfile(filepath=str(painted / "painted.blend"))
    bpy.data.collections["high"].hide_render = True
    low = list(bpy.data.collections["low"].objects)
    parts = [ob for ob in low if ob.type == "MESH" and ob.data.uv_layers
             and not ob.name.endswith("WINSH") and "DECL" not in ob.name]

    textures = {}
    for name in ("albedo", "paint_mask", "camo", "orm"):
        img = bpy.data.images.load(str(painted / f"{name}.png"))
        img.colorspace_settings.name = "sRGB" if name == "albedo" else "Non-Color"
        textures[name] = img
    textures["normal"] = next(img for img in bpy.data.images if img.filepath.endswith("normal.png"))
    textures["normal"].colorspace_settings.name = "Non-Color"
    if o["number"]:
        for key in ("slots", "digits"):
            textures[key] = bpy.data.images.load(str(Path(o[key]).resolve()))
            textures[key].colorspace_settings.name = "Non-Color"

    if o["insignia"]:
        textures["insignia"] = bpy.data.images.load(str(Path(o["insignia"]).resolve()))
        # Channel-packed: the wear in alpha must not premultiply the places.
        textures["insignia_slots"] = bpy.data.images.load(str(Path(o["insignia-slots"]).resolve()))
        textures["insignia_slots"].colorspace_settings.name = "Non-Color"
        textures["insignia_slots"].alpha_mode = "CHANNEL_PACKED"
    for ob in low:
        if "DECL" in ob.name:
            ob.hide_render = True
    height = max((ob.matrix_world @ v.co).z for ob in parts for v in ob.data.vertices)
    sky = load_sky(o)
    for ob in low:
        if ob.type == "MESH" and ob.name.endswith(GLASS):
            smooth_glass(ob)
            ob.data.materials.clear()
            ob.data.materials.append(glass_material(ob, height, sky))

    schemes = json.loads(o["schemes"].read_text())["schemes"]
    only = [s for s in o["only"].split(",") if s]
    schemes = [s for s in schemes if not only or s["name"] in only]

    lo = Vector((math.inf,) * 3)
    hi = Vector((-math.inf,) * 3)
    for ob in low:
        for v in ob.data.vertices:
            w = ob.matrix_world @ v.co
            lo = Vector(map(min, lo, w))
            hi = Vector(map(max, hi, w))
    centre, extent = (lo + hi) / 2, max(hi - lo)

    scene = bpy.context.scene
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x = scene.render.resolution_y = panel
    engines = [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items]
    scene.render.engine = "BLENDER_EEVEE_NEXT" if "BLENDER_EEVEE_NEXT" in engines else "BLENDER_EEVEE"
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.55, 0.57, 0.6, 1)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.8
    scene.world = world
    scene.render.film_transparent = o["transparent"]
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.0
    sun.rotation_euler = (math.radians(SUN[0]), 0, math.radians(SUN[1]))
    scene.collection.objects.link(sun)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    far = extent * 2.4
    camera.data.sensor_fit = "VERTICAL"
    camera.data.angle = 2 * math.atan((extent * MARGIN * 0.5) / far)
    direction = Vector(VIEWS[o["view"]]).normalized()
    camera.location = centre + direction * far
    camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
    camera.data.clip_start, camera.data.clip_end = extent * 0.01, extent * 10

    suffix = "" if o["view"] == "three-quarter" else f"-{o['view']}"
    files = []
    for scheme in schemes:
        mat = scheme_material(scheme, textures, o["number"])
        for ob in parts:
            ob.data.materials.clear()
            ob.data.materials.append(mat)
        file = out / f"camo-{scheme['name'].replace(' ', '-')}{suffix}.png"
        scene.render.filepath = str(file)
        bpy.ops.render.render(write_still=True)
        files.append(file)
        print("camo:", file.name)

    across = min(4, len(files))
    down = (len(files) + across - 1) // across
    sheet = bpy.data.images.new("sheet", panel * across, panel * down)
    pixels = [0.5] * (panel * across * panel * down * 4)
    for index, file in enumerate(files):
        source = list(bpy.data.images.load(str(file)).pixels)
        column, row = index % across, index // across
        base = (down - 1 - row) * panel
        for y in range(panel):
            start = y * panel * 4
            target = ((base + y) * panel * across + column * panel) * 4
            pixels[target:target + panel * 4] = source[start:start + panel * 4]
    sheet.pixels = pixels
    sheet.filepath_raw = str(out / f"camo-sheet{suffix}.png")
    sheet.file_format = "PNG"
    sheet.save()
    print("camo: wrote", sheet.filepath_raw)


if __name__ == "__main__":
    main()
