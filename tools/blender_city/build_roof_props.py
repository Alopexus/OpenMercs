"""The city's roof props, modelled in Blender (docs/PLAN_CITY_UPLIFT.md,
layer 3).

Run headless:

    blender -b --factory-startup -P tools/blender_city/build_roof_props.py -- <new-output-dir> [prop ...]

As `build_props.py` does for the street: builds each prop from primitives,
renders each (and each crushable one's wreck) beside a 1.8 m figure, and
writes `<prop>.png`, `props.json` and `props.blend` into the output folder,
which must not exist yet. Real-world metres, +Z up, each prop's front along
+X, standing on Z = 0. Each prop's footprint is `mercs_dressing::roofs`'
`RoofKind::size` (`FOOTPRINT` below, depth along X by width along Y), the
room the placement leaves it.

The props (the owner, 2026-10-28): AC units (two sizes), a vent stack, a
turbine cowl, a water tank on legs, an access hut, a skylight, an antenna
cluster, a small dish, a duct piece (runs are chains of it along +X), a
solar panel row, a billboard frame (its face blank of any brand), and the
landmarks, a large dish and a lattice mast in aviation bands with a red
beacon at its top (blinking at night is the client's).

The tiers (the owner, 2026-10-28, on the roofs in the client: raised
blocks with clutter on them too): three plant plinths, three machine rooms
and two setback storeys, each its footprint and its flat top at exactly
its height (`TIER_HEIGHT`, `RoofKind::tier`), where the placement stands
what it puts on it. A plinth's ladder and a storey's cornice may reach
`TIER_SPILL` past the footprint.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bmesh  # noqa: E402
import bpy  # noqa: E402
from mathutils import Matrix, Vector  # noqa: E402

import build_props as B  # noqa: E402

# Depth along X by width along Y, metres: `RoofKind::size`.
FOOTPRINT = {
    "ac-small": (0.9, 1.2),
    "ac-large": (1.6, 2.6),
    "vent": (0.7, 0.7),
    "cowl": (0.9, 0.9),
    "water-tank": (3.4, 3.4),
    "hut": (2.6, 3.2),
    "skylight": (1.4, 2.2),
    "antenna": (1.4, 1.4),
    "dish": (1.2, 1.2),
    "duct": (2.0, 0.6),
    "solar": (1.8, 4.0),
    "billboard": (0.6, 7.0),
    "big-dish": (8.0, 8.0),
    "mast": (3.0, 3.0),
    "plinth-6x4": (4.0, 6.0),
    "plinth-10x6": (6.0, 10.0),
    "plinth-14x9": (9.0, 14.0),
    "room-5x4": (4.0, 5.0),
    "room-7x5": (5.0, 7.0),
    "room-10x6": (6.0, 10.0),
    "setback-16x12": (12.0, 16.0),
    "setback-24x16": (16.0, 24.0),
}

# Each tier's height, metres: its flat top (`RoofKind::tier`).
TIER_HEIGHT = {
    "plinth-6x4": 1.2,
    "plinth-10x6": 1.2,
    "plinth-14x9": 1.5,
    "room-5x4": 3.5,
    "room-7x5": 3.5,
    "room-10x6": 4.0,
    "setback-16x12": 6.0,
    "setback-24x16": 7.0,
}
TIER_SPILL = 0.4

# The crushable ones' wrecks (`build_props.wreck`): how much of the height a
# crush takes, how hard the panels buckle. The others topple (vent,
# antenna, dish, billboard, mast) or shatter (cowl, skylight, hut), as the
# street's do. A solar row's wreck loses its glass to the bare frame.
B.WRECK.update({
    "ac-small": (0.50, 0.06),
    "ac-large": (0.50, 0.08),
    "water-tank": (0.55, 0.15),
    "duct": (0.60, 0.06),
    "solar": (0.50, 0.05),
    "big-dish": (0.45, 0.20),
})


def roof_materials():
    m = B.material
    return {
        "housing": m("housing", (0.55, 0.55, 0.52), rough=0.5, metal=0.4, grime=0.3),
        "louvre": m("louvre", (0.10, 0.10, 0.10), rough=0.6, metal=0.5, grime=0.2),
        "glass solar": m("glass solar", (0.02, 0.035, 0.08), rough=0.1, metal=0.3, grime=0.05),
        "glass skylight": m("glass skylight", (0.12, 0.16, 0.18), rough=0.08, metal=0.2, grime=0.1),
        "dish white": m("dish white", (0.68, 0.68, 0.66), rough=0.55, metal=0.1, grime=0.3),
        "mast red": m("mast red", (0.45, 0.06, 0.04), rough=0.6, metal=0.3, grime=0.3),
        "mast white": m("mast white", (0.70, 0.70, 0.68), rough=0.6, metal=0.3, grime=0.3),
        "beacon": m("beacon", (0.6, 0.02, 0.02), rough=0.3, emit=((1.0, 0.05, 0.02), 4.0), grime=0),
        "board": m("board", (0.62, 0.60, 0.55), rough=0.7, grime=0.4),
        "board stripe": m("board stripe", (0.50, 0.22, 0.07), rough=0.7, grime=0.4),
        "board dark": m("board dark", (0.08, 0.12, 0.16), rough=0.7, grime=0.4),
        "roof deck": m("roof deck", (0.42, 0.40, 0.34), rough=0.95, grime=0.4),
        "tier wall": m("tier wall", (0.50, 0.49, 0.45), rough=0.85, grime=0.35),
        "glass window": m("glass window", (0.04, 0.05, 0.06), rough=0.1, metal=0.3, grime=0.1),
    }


# ---------------------------------------------------------------- helpers


def strut(name, a, b, thickness, mat):
    """A square bar of `thickness` from point `a` to point `b`."""
    a, b = Vector(a), Vector(b)
    d = b - a
    obj = B.box(name, (d.length, thickness, thickness), (0, 0, 0), mat)
    turn = Vector((1, 0, 0)).rotation_difference(d.normalized()).to_matrix().to_4x4()
    obj.data.transform(Matrix.Translation((a + b) / 2) @ turn)
    return obj


def turned(obj, degrees, axis, at):
    """Turn `obj`'s mesh `degrees` about `axis` through the origin, then
    move it to `at`."""
    obj.data.transform(Matrix.Translation(Vector(at)) @ Matrix.Rotation(math.radians(degrees), 4, axis))
    return obj


def paraboloid(name, radius, depth, mat, elevation, at, rings=7, segments=24):
    """A dish of `radius`, `depth` deep at its centre, opening toward +X
    raised `elevation` degrees, its vertex at `at`; a shell with both
    sides."""
    bm = B.new_bm()
    centre = bm.verts.new((0, 0, 0))
    previous = None
    for k in range(1, rings + 1):
        r = radius * k / rings
        z = depth * (r / radius) ** 2
        ring = [bm.verts.new((r * math.cos(2 * math.pi * s / segments), r * math.sin(2 * math.pi * s / segments), z))
                for s in range(segments)]
        for s in range(segments):
            t = (s + 1) % segments
            if previous is None:
                bm.faces.new((centre, ring[s], ring[t]))
            else:
                bm.faces.new((previous[s], ring[s], ring[t], previous[t]))
        previous = ring
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    obj = B.mesh_object(name, bm, [mat])
    shell = obj.modifiers.new("shell", "SOLIDIFY")
    shell.thickness = max(0.012, radius * 0.012)
    return turned(obj, 90 - elevation, "Y", at)


def dish_axis(elevation):
    e = math.radians(elevation)
    return Vector((math.cos(e), 0, math.sin(e)))


def fan(name, radius, at, mats, more_rm):
    """A condenser fan seen from above: a dark disc, a rim and a guard."""
    x, y, z = at
    parts = [
        B.cylinder(name + " well", radius, 0.04, (x, y, z), mats["plastic"], segments=20),
        B.cylinder(name + " rim", radius + 0.04, 0.05, (x, y, z + 0.005), more_rm["housing"], segments=20,
                   cap=False),
        B.cylinder(name + " hub", radius * 0.18, 0.06, (x, y, z + 0.01), mats["gunmetal"], segments=10),
    ]
    for deg in (0, 45, 90, 135):
        guard = B.box(name + " guard", (radius * 2.05, 0.02, 0.02), (0, 0, 0), mats["galvanised"])
        parts.append(turned(guard, deg, "Z", (x, y, z + 0.035)))
    return parts


# ---------------------------------------------------------------- the props


def ac_small(mats, more, rm):
    """A condensing unit, 1.0 m: a louvred steel housing on two rails, a fan
    on top, refrigerant pipes from its back. 0.9 by 1.2 m."""
    parts = [
        B.box("rail", (0.9, 0.08, 0.08), (0, y, 0.04), mats["gunmetal"]) for y in (-0.48, 0.48)
    ]
    parts.append(B.box("housing", (0.84, 1.14, 0.82), (0, 0, 0.49), rm["housing"], bevel=0.02, segments=1))
    for x in (0.425, -0.425):
        parts.append(B.box("louvres", (0.01, 0.98, 0.56), (x, 0, 0.47), rm["louvre"]))
    for y in (-0.575, 0.575):
        parts.append(B.box("louvres", (0.68, 0.01, 0.56), (0, y, 0.47), rm["louvre"]))
    for k in range(6):
        z = 0.24 + k * 0.095
        parts.append(B.box("slat", (0.012, 0.98, 0.025), (0.435, 0, z), rm["housing"]))
        for y in (-0.585, 0.585):
            parts.append(B.box("slat", (0.68, 0.012, 0.025), (0, y, z), rm["housing"]))
    parts += fan("fan", 0.36, (0, 0, 0.91), mats, rm)
    for y in (0.22, 0.36):
        parts.append(B.cylinder("pipe", 0.025, 0.03, (-0.435, y, 0.3), mats["galvanised"], axis="X", segments=8))
        parts.append(B.cylinder("pipe", 0.025, 0.3, (-0.43, y, 0.15), mats["galvanised"], segments=8))
    return B.join(parts, "ac-small")


def ac_large(mats, more, rm):
    """A packaged rooftop unit, 1.4 m: a steel housing on a base frame, two
    fans on top, louvred sides, a service door on its front. 1.6 by 2.6 m."""
    parts = [B.box("base", (1.6, 2.6, 0.12), (0, 0, 0.06), mats["gunmetal"])]
    parts.append(B.box("housing", (1.52, 2.52, 1.12), (0, 0, 0.68), rm["housing"], bevel=0.025, segments=1))
    for y in (-1.265, 1.265):
        parts.append(B.box("louvres", (1.3, 0.01, 0.8), (0, y, 0.66), rm["louvre"]))
    parts.append(B.box("louvres", (0.01, 2.2, 0.5), (-0.765, 0, 0.8), rm["louvre"]))
    for k in range(8):
        parts.append(B.box("slat", (1.32, 0.012, 0.025), (0, 1.275, 0.3 + k * 0.1), rm["housing"]))
        parts.append(B.box("slat", (1.32, 0.012, 0.025), (0, -1.275, 0.3 + k * 0.1), rm["housing"]))
    parts.append(B.box("door", (0.02, 0.8, 0.9), (0.765, -0.5, 0.68), rm["housing"], bevel=0.008))
    parts.append(B.box("handle", (0.03, 0.04, 0.16), (0.78, -0.18, 0.7), mats["gunmetal"]))
    parts.append(B.box("plate", (0.012, 0.3, 0.16), (0.765, 0.55, 0.95), more["sign white"]))
    for y in (-0.62, 0.62):
        parts += fan("fan", 0.5, (0, y, 1.25), mats, rm)
    return B.join(parts, "ac-large")


def vent(mats, more, rm):
    """A vent stack, 1.25 m: a steel pipe out of a flashed curb under a rain
    cap on three struts. 0.7 m square."""
    parts = [
        B.box("curb", (0.62, 0.62, 0.22), (0, 0, 0.11), mats["concrete"], bevel=0.02),
        B.cylinder("flashing", 0.24, 0.1, (0, 0, 0.27), mats["gunmetal"], segments=12, radius2=0.17),
        B.cylinder("pipe", 0.16, 0.8, (0, 0, 0.65), mats["galvanised"], segments=12),
        B.cylinder("cap", 0.32, 0.16, (0, 0, 1.17), mats["galvanised"], segments=12, radius2=0.05),
    ]
    for k in range(3):
        a = 2 * math.pi * k / 3
        parts.append(B.box("strut", (0.02, 0.02, 0.13), (0.15 * math.cos(a), 0.15 * math.sin(a), 1.07),
                           mats["galvanised"]))
    return B.join(parts, "vent")


def cowl(mats, more, rm):
    """A turbine ventilator, 1.3 m: a ribbed turbine head and its dome over
    a throat on a curb. 0.9 m square."""
    parts = [
        B.box("curb", (0.86, 0.86, 0.3), (0, 0, 0.15), rm["housing"], bevel=0.02),
        B.cylinder("throat", 0.3, 0.3, (0, 0, 0.45), mats["galvanised"], segments=16),
        B.cylinder("turbine", 0.38, 0.42, (0, 0, 0.81), mats["galvanised"], segments=24),
        B.cylinder("dome", 0.39, 0.22, (0, 0, 1.13), mats["galvanised"], segments=24, radius2=0.1),
        B.cylinder("bearing", 0.05, 0.06, (0, 0, 1.26), mats["gunmetal"], segments=8),
    ]
    for k in range(16):
        rib = B.box("rib", (0.05, 0.015, 0.44), (0, 0, 0), mats["gunmetal"])
        rib.data.transform(Matrix.Rotation(math.radians(20), 4, "X"))
        parts.append(turned(rib, 360 * k / 16, "Z", (0, 0, 0.81)))
        rib.data.transform(Matrix.Translation(
            (0.385 * math.cos(2 * math.pi * k / 16), 0.385 * math.sin(2 * math.pi * k / 16), 0)))
    return B.join(parts, "cowl")


def water_tank(mats, more, rm):
    """A water tank on legs, 5.7 m: a banded steel tank with a cone roof on
    a grated platform, four braced legs on pads, a caged ladder on its
    front. 3.4 m square."""
    parts = []
    for x in (-1.3, 1.3):
        for y in (-1.3, 1.3):
            parts.append(B.box("pad", (0.5, 0.5, 0.15), (x, y, 0.075), mats["concrete"], bevel=0.01))
            parts.append(B.box("leg", (0.18, 0.18, 2.2), (x, y, 1.25), mats["gunmetal"]))
    for s in (-1.3, 1.3):
        for a, b in (((s, -1.3, 0.3), (s, 1.3, 2.1)), ((s, 1.3, 0.3), (s, -1.3, 2.1)),
                     ((-1.3, s, 0.3), (1.3, s, 2.1)), ((1.3, s, 0.3), (-1.3, s, 2.1))):
            parts.append(strut("brace", a, b, 0.06, mats["gunmetal"]))
    parts.append(B.box("platform", (3.2, 3.2, 0.12), (0, 0, 2.41), mats["galvanised"]))
    parts.append(B.cylinder("tank", 1.5, 2.8, (0, 0, 3.87), more["tank white"], segments=20))
    parts.append(B.cylinder("roof", 1.56, 0.5, (0, 0, 5.52), more["tank white"], segments=20, radius2=0.18))
    for z in (2.9, 3.85, 4.8):
        parts.append(B.cylinder("band", 1.515, 0.1, (0, 0, z), mats["gunmetal"], segments=20))
    for y in (-0.22, 0.22):
        parts.append(B.box("ladder rail", (0.05, 0.05, 5.4), (1.56, y, 2.85), mats["galvanised"]))
    for k in range(17):
        parts.append(B.box("rung", (0.03, 0.44, 0.03), (1.56, 0, 0.45 + k * 0.3), mats["galvanised"]))
    for k in range(5):
        parts.append(B.box("cage", (0.03, 0.03, 2.4), (1.62 + 0.03 * (k % 2), -0.26 + k * 0.13, 4.1),
                           mats["galvanised"]))
    return B.join(parts, "water-tank")


def hut(mats, more, rm):
    """A rooftop access hut, 2.9 m: a concrete stair head under an
    overhanging slab, a steel door on its front, a vent pipe, a lamp over
    the door. 2.6 by 3.2 m."""
    parts = [
        B.box("walls", (2.4, 3.0, 2.6), (-0.05, 0, 1.3), mats["concrete"], bevel=0.02, segments=1),
        B.box("slab", (2.6, 3.2, 0.16), (0, 0, 2.68), mats["dark concrete"], bevel=0.01),
        B.box("frame", (0.06, 1.1, 2.2), (1.17, -0.55, 1.1), mats["gunmetal"]),
        B.box("door", (0.04, 0.95, 2.05), (1.19, -0.55, 1.05), more["municipal green"], bevel=0.006),
        B.box("handle", (0.04, 0.04, 0.14), (1.22, -0.18, 1.05), mats["galvanised"]),
        B.box("step", (0.2, 1.2, 0.12), (1.19, -0.55, 0.06), mats["concrete"]),
        B.box("lamp", (0.14, 0.24, 0.1), (1.2, -0.55, 2.38), mats["gunmetal"]),
        B.box("lamp lens", (0.02, 0.2, 0.05), (1.27, -0.55, 2.35), mats["lamp glow"]),
        B.box("louvre", (0.02, 0.6, 0.4), (1.16, 0.75, 1.9), rm["louvre"]),
        B.cylinder("vent", 0.1, 0.7, (-0.7, 0.9, 3.1), mats["galvanised"], segments=10),
        B.cylinder("vent cap", 0.18, 0.1, (-0.7, 0.9, 3.48), mats["galvanised"], segments=10, radius2=0.04),
    ]
    return B.join(parts, "hut")


def skylight(mats, more, rm):
    """A ridge skylight, 0.65 m: a curb under a pitched glass lid on a
    steel frame. 1.4 by 2.2 m."""
    glass = rm["glass skylight"]
    parts = [
        B.box("curb", (1.4, 2.2, 0.3), (0, 0, 0.15), rm["housing"], bevel=0.015),
        B.prism("lid", [(-0.66, 0.3), (0.66, 0.3), (0.0, 0.65)], 2.1, [glass]),
        B.box("ridge", (0.06, 2.14, 0.05), (0, 0, 0.655), mats["gunmetal"]),
    ]
    for y in (-1.04, -0.35, 0.35, 1.04):
        for side in (-1, 1):
            rafter = B.box("rafter", (0.75, 0.04, 0.035), (side * 0.33, y, 0.48), mats["gunmetal"])
            parts.append(B.tilted(rafter, side * 27.9))
    return B.join(parts, "skylight")


def antenna(mats, more, rm):
    """An antenna cluster, 6.8 m: a mast on a ballasted cross, crossbars of
    whips, two panel antennas facing front and back. 1.4 m square."""
    parts = [
        B.box("ballast", (1.4, 0.24, 0.14), (0, 0, 0.07), mats["concrete"], bevel=0.01),
        B.box("ballast", (0.24, 1.4, 0.14), (0, 0, 0.07), mats["concrete"], bevel=0.01),
        B.cylinder("mast", 0.05, 6.0, (0, 0, 3.14), mats["galvanised"], segments=8),
    ]
    for k in range(3):
        a = 2 * math.pi * k / 3 + 0.3
        parts.append(strut("stay", (0.6 * math.cos(a), 0.6 * math.sin(a), 0.14), (0, 0, 1.4), 0.035,
                           mats["galvanised"]))
    for z, half in ((3.6, 0.55), (5.2, 0.4)):
        parts.append(B.box("crossbar", (0.04, 2 * half, 0.04), (0, 0, z), mats["galvanised"]))
        for y in (-half, half):
            parts.append(B.cylinder("whip", 0.012, 1.4, (0, y, z + 0.7), mats["gunmetal"], segments=6))
    for x in (-0.12, 0.12):
        parts.append(B.box("panel", (0.08, 0.3, 1.1), (x, 0, 4.4), more["sign white"], bevel=0.01))
    parts.append(B.cylinder("whip", 0.015, 0.7, (0, 0, 6.49), mats["gunmetal"], segments=6))
    return B.join(parts, "antenna")


def dish(mats, more, rm):
    """A small satellite dish, 1.55 m: a 0.9 m dish raised 30 degrees to its
    front on a pole, a feed arm, a ballast frame. 1.2 m square."""
    parts = [
        B.box("frame", (1.2, 0.1, 0.08), (0, y, 0.04), mats["gunmetal"]) for y in (-0.45, 0.45)
    ]
    parts += [B.box("frame", (0.1, 1.0, 0.08), (x, 0, 0.04), mats["gunmetal"]) for x in (-0.45, 0.45)]
    parts += [B.box("block", (0.24, 0.24, 0.14), (x, y, 0.15), mats["concrete"], bevel=0.01)
              for x in (-0.45, 0.45) for y in (-0.45, 0.45)]
    parts.append(B.cylinder("pole", 0.04, 1.0, (0, 0, 0.58), mats["galvanised"], segments=8))
    for x0 in (-0.45, 0.45):
        parts.append(strut("stay", (x0, 0, 0.08), (0, 0, 0.7), 0.03, mats["galvanised"]))
    vertex = Vector((-0.02, 0, 1.12))
    parts.append(paraboloid("dish", 0.45, 0.1, rm["dish white"], 30, vertex))
    feed = vertex + dish_axis(30) * 0.5
    parts.append(strut("feed arm", vertex + Vector((0, 0, -0.3)) + dish_axis(30) * 0.02, feed, 0.025,
                       mats["galvanised"]))
    parts.append(B.box("lnb", (0.08, 0.06, 0.06), tuple(feed), mats["plastic"]))
    return B.join(parts, "dish")


def duct(mats, more, rm):
    """A duct piece, 2 m along +X: a galvanised duct with flanged ends on two
    stands; a run is a chain of them, end to end. 0.6 m wide."""
    parts = [
        B.box("duct", (1.94, 0.52, 0.48), (0, 0, 0.55), mats["galvanised"]),
        B.box("seam", (1.95, 0.53, 0.02), (0, 0, 0.79), rm["housing"]),
    ]
    for x in (-0.975, 0.975):
        parts.append(B.box("flange", (0.05, 0.6, 0.56), (x, 0, 0.55), mats["gunmetal"]))
    for x in (-0.6, 0.6):
        parts.append(B.box("stand", (0.08, 0.56, 0.3), (x, 0, 0.16), mats["gunmetal"]))
        parts.append(B.box("pad", (0.2, 0.6, 0.04), (x, 0, 0.02), mats["rubber"]))
    return B.join(parts, "duct")


def solar(mats, more, rm):
    """A solar panel row, 1.2 m: a 4 m panel tilted 25 degrees to face its
    front, on three pairs of legs on ballast rails. 1.8 by 4.0 m."""
    panel = [
        B.box("frame", (1.76, 3.96, 0.04), (0, 0, -0.02), mats["galvanised"]),
        B.box("cells", (1.7, 3.9, 0.02), (0, 0, 0.005), rm["glass solar"]),
    ]
    for k in range(1, 6):
        panel.append(B.box("cell line", (1.7, 0.015, 0.006), (0, -1.95 + k * 0.65, 0.018), mats["galvanised"]))
    panel.append(B.box("cell line", (0.015, 3.9, 0.006), (0, 0, 0.018), mats["galvanised"]))
    board = B.join(panel, "panel")
    board.data.transform(Matrix.Translation((0, 0, 0.78)) @ Matrix.Rotation(math.radians(25), 4, "Y"))
    parts = [board]
    lean = math.tan(math.radians(25))
    for y in (-1.6, 0.0, 1.6):
        parts.append(B.box("rail", (1.8, 0.12, 0.08), (0, y, 0.04), mats["concrete"]))
        for x in (-0.65, 0.65):
            top = 0.78 - x * lean - 0.05
            parts.append(B.box("leg", (0.05, 0.05, top - 0.08), (x, y, 0.08 + (top - 0.08) / 2), mats["gunmetal"]))
    return B.join(parts, "solar")


def billboard(mats, more, rm):
    """A rooftop billboard frame, 5 m: a 7 by 3 m face on a steel back frame
    raised on three braced posts, a catwalk and three lamps along its
    front. Its face carries colour blocks and no brand. 0.6 by 7 m."""
    parts = []
    for y in (-3.0, 0.0, 3.0):
        parts.append(B.box("post", (0.2, 0.2, 1.75), (-0.18, y, 0.875), mats["gunmetal"]))
        parts.append(strut("kicker", (-0.24, y, 0.05), (-0.2, y, 1.4), 0.08, mats["gunmetal"]))
        parts.append(B.box("foot", (0.46, 0.4, 0.06), (-0.05, y, 0.03), mats["gunmetal"]))
    parts.append(B.box("back", (0.14, 7.0, 3.0), (-0.12, 0, 3.25), mats["gunmetal"]))
    parts.append(B.box("face", (0.03, 6.9, 2.9), (-0.035, 0, 3.25), rm["board"]))
    parts.append(B.box("stripe", (0.01, 6.9, 0.55), (-0.015, 0, 2.3), rm["board stripe"]))
    parts.append(B.box("block", (0.01, 2.4, 1.5), (-0.015, -2.0, 3.5), rm["board dark"]))
    parts.append(B.box("block", (0.01, 2.6, 0.3), (-0.015, 1.6, 3.9), rm["board dark"]))
    parts.append(B.box("catwalk", (0.42, 7.0, 0.04), (0.08, 0, 1.73), mats["galvanised"]))
    parts.append(B.box("toe rail", (0.03, 7.0, 0.1), (0.28, 0, 1.79), mats["galvanised"]))
    for y in (-2.3, 0.0, 2.3):
        parts.append(strut("lamp arm", (-0.05, y, 4.7), (0.2, y, 4.95), 0.04, mats["gunmetal"]))
        parts.append(B.box("lamp", (0.16, 0.4, 0.1), (0.2, y, 4.92), mats["gunmetal"]))
    return B.join(parts, "billboard")


def big_dish(mats, more, rm):
    """A large dish, a landmark, 8 m: a 7.2 m dish raised 35 degrees to its
    front on a yoke, a pedestal and a concrete base; four struts carry its
    feed. 8 m square."""
    elevation = 35
    vertex = Vector((-0.6, 0, 4.4))
    axis = dish_axis(elevation)
    across = Vector((-math.sin(math.radians(elevation)), 0, math.cos(math.radians(elevation))))
    side = Vector((0, 1, 0))
    radius, depth = 3.6, 0.9
    parts = [
        B.box("base", (3.2, 3.2, 0.4), (0, 0, 0.2), mats["concrete"], bevel=0.02),
        B.cylinder("pedestal", 0.9, 2.4, (0, 0, 1.6), rm["housing"], segments=16),
        B.box("turntable", (1.6, 1.8, 0.3), (-0.5, 0, 2.95), mats["gunmetal"], bevel=0.02),
        B.box("yoke", (1.0, 2.6, 0.4), (-0.9, 0, 3.3), mats["gunmetal"]),
    ]
    # The yoke stands behind the dish, its arms holding the hub's axle.
    for y in (-1.15, 1.15):
        parts.append(B.box("yoke arm", (0.5, 0.3, 1.2), (-1.0, y, 4.0), mats["gunmetal"]))
    parts.append(B.box("axle", (0.3, 2.6, 0.3), (-1.0, 0, 4.3), mats["gunmetal"]))
    parts.append(paraboloid("dish", radius, depth, rm["dish white"], elevation, vertex, rings=9, segments=32))
    hub = B.cylinder("hub", 0.7, 0.8, (0, 0, 0), rm["housing"], segments=12)
    hub.data.transform(Matrix.Translation(vertex - axis * 0.4) @ Matrix.Rotation(math.radians(90 - elevation), 4, "Y"))
    parts.append(hub)
    rim_z = vertex + axis * depth
    feed = vertex + axis * (radius * radius / (4 * depth)) * 0.85
    for d in (across, -across, side, -side):
        parts.append(strut("feed strut", rim_z + d * radius * 0.96, feed, 0.07, mats["galvanised"]))
    horn = B.cylinder("feed horn", 0.22, 0.5, (0, 0, 0), mats["gunmetal"], segments=10, radius2=0.12)
    horn.data.transform(Matrix.Translation(feed) @ Matrix.Rotation(math.radians(90 - elevation), 4, "Y"))
    parts.append(horn)
    for k in range(6):
        a = 2 * math.pi * k / 6
        d = across * math.cos(a) + side * math.sin(a)
        parts.append(strut("back rib", vertex - axis * 0.4 + d * 0.6, vertex + d * radius * 0.8 + axis * (depth * 0.64 - 0.2),
                           0.08, mats["gunmetal"]))
    return B.join(parts, "big-dish")


def mast(mats, more, rm):
    """A lattice mast, a landmark, 27 m: a square lattice tapering from
    2.6 m to 0.8 m over 24 m in red and white bands, braced on every face,
    on a concrete plinth; panel antennas and a whip at the top, a red
    beacon on the whip and one at mid-height. 3 m square."""
    parts = [B.box("plinth", (3.0, 3.0, 0.5), (0, 0, 0.25), mats["concrete"], bevel=0.02)]
    sections, height, base, top = 8, 24.0, 1.3, 0.4

    def corner(level, sx, sy):
        f = level / sections
        half = base + (top - base) * f
        return (sx * half, sy * half, 0.5 + height * f)

    corners = [(1, 1), (-1, 1), (-1, -1), (1, -1)]
    for level in range(sections):
        band = rm["mast red"] if level % 2 == 0 else rm["mast white"]
        for i, (sx, sy) in enumerate(corners):
            nx, ny = corners[(i + 1) % 4]
            parts.append(strut("leg", corner(level, sx, sy), corner(level + 1, sx, sy), 0.14, band))
            parts.append(strut("brace", corner(level, sx, sy), corner(level + 1, nx, ny), 0.06, band))
            parts.append(strut("brace", corner(level, nx, ny), corner(level + 1, sx, sy), 0.06, band))
            parts.append(strut("ring", corner(level + 1, sx, sy), corner(level + 1, nx, ny), 0.07, band))
    z_top = 0.5 + height
    parts.append(B.box("platform", (1.4, 1.4, 0.08), (0, 0, z_top + 0.04), mats["galvanised"]))
    for x, y in ((0.5, 0), (-0.5, 0), (0, 0.5), (0, -0.5)):
        parts.append(B.box("panel", (0.12 if x else 0.35, 0.35 if x else 0.12, 1.4),
                           (x * 1.2, y * 1.2, z_top - 0.9), more["sign white"], bevel=0.01))
    parts.append(B.cylinder("whip", 0.05, 3.0, (0, 0, z_top + 1.58), mats["galvanised"], segments=8))
    parts.append(B.cylinder("beacon", 0.13, 0.26, (0, 0, z_top + 3.2), rm["beacon"], segments=12))
    mid = corner(sections // 2, 1, 1)
    parts.append(B.cylinder("beacon", 0.11, 0.22, (mid[0] + 0.2, mid[1] + 0.2, mid[2] + 0.2), rm["beacon"],
                            segments=12))
    return B.join(parts, "mast")


# ---- the tiers


def deck(dx, dy, h, rm):
    """A tier's top: the roof's membrane, its upper face at exactly `h`."""
    return B.box("deck", (dx - 0.06, dy - 0.06, 0.04), (0, 0, h - 0.02), rm["roof deck"])


def plinth(name, mats, more, rm):
    """A plant plinth, its height 1.2 or 1.5 m: a concrete platform with a
    coping band, a steel ladder up its front."""
    dx, dy = FOOTPRINT[name]
    h = TIER_HEIGHT[name]
    parts = [
        B.box("body", (dx, dy, h - 0.04), (0, 0, (h - 0.04) / 2), mats["concrete"], bevel=0.02, segments=1),
        B.box("coping", (dx, dy, 0.1), (0, 0, h - 0.09), mats["dark concrete"]),
        deck(dx, dy, h, rm),
    ]
    for y in (-0.25, 0.25):
        parts.append(B.box("ladder rail", (0.05, 0.05, h + 0.9), (dx / 2 + 0.12, y, (h + 0.9) / 2), mats["galvanised"]))
    for k in range(int(h / 0.3)):
        parts.append(B.box("rung", (0.03, 0.5, 0.03), (dx / 2 + 0.12, 0, 0.3 + k * 0.3), mats["galvanised"]))
    return B.join(parts, name)


def room(name, mats, more, rm):
    """A rooftop machine room, 3.5 or 4 m: concrete walls under a slab roof,
    a louvre band on its sides and back, a steel door and its lamp on its
    front, an exhaust fan on one side."""
    dx, dy = FOOTPRINT[name]
    h = TIER_HEIGHT[name]
    parts = [
        B.box("walls", (dx - 0.1, dy - 0.1, h - 0.2), (0, 0, (h - 0.2) / 2), rm["tier wall"], bevel=0.02, segments=1),
        B.box("slab", (dx, dy, 0.2), (0, 0, h - 0.1), mats["dark concrete"], bevel=0.01),
        deck(dx, dy, h, rm),
    ]
    band = 0.7
    for y in (-dy / 2 + 0.04, dy / 2 - 0.04):
        parts.append(B.box("louvres", (dx * 0.6, 0.02, band), (0, y, h - 1.0), rm["louvre"]))
    parts.append(B.box("louvres", (0.02, dy * 0.6, band), (-dx / 2 + 0.04, 0, h - 1.0), rm["louvre"]))
    door_y = -dy / 4
    parts += [
        B.box("door frame", (0.06, 1.2, 2.3), (dx / 2 - 0.04, door_y, 1.15), mats["gunmetal"]),
        B.box("door", (0.04, 1.0, 2.1), (dx / 2 - 0.01, door_y, 1.05), more["municipal green"], bevel=0.006),
        B.box("handle", (0.04, 0.04, 0.14), (dx / 2 + 0.01, door_y + 0.38, 1.05), mats["galvanised"]),
        B.box("lamp", (0.12, 0.24, 0.1), (dx / 2 - 0.0, door_y, 2.5), mats["gunmetal"]),
        B.box("lamp lens", (0.02, 0.2, 0.05), (dx / 2 + 0.05, door_y, 2.47), mats["lamp glow"]),
        B.cylinder("fan housing", 0.45, 0.12, (0, 0, 0), mats["galvanised"], axis="Y", segments=16),
    ]
    parts[-1].data.transform(Matrix.Translation((dx * 0.2, dy / 2 - 0.02, h * 0.45)))
    parts.append(B.cylinder("fan", 0.38, 0.05, (dx * 0.2, dy / 2 + 0.03, h * 0.45), mats["plastic"], axis="Y", segments=16))
    return B.join(parts, name)


def setback(name, mats, more, rm):
    """A setback storey, 6 or 7 m: walls with a window band right round
    under a cornice, mullions every 1.5 m, double doors on its front."""
    dx, dy = FOOTPRINT[name]
    h = TIER_HEIGHT[name]
    glass = rm["glass window"]
    parts = [
        B.box("walls", (dx - 0.1, dy - 0.1, h - 0.3), (0, 0, (h - 0.3) / 2), rm["tier wall"], bevel=0.02, segments=1),
        B.box("cornice", (dx + 0.2, dy + 0.2, 0.3), (0, 0, h - 0.15), mats["dark concrete"], bevel=0.01),
        deck(dx, dy, h, rm),
        B.box("plinth band", (dx - 0.04, dy - 0.04, 0.5), (0, 0, 0.25), mats["dark concrete"]),
    ]
    low, high = 2.8, h - 0.9
    z, tall = (low + high) / 2, high - low
    for x in (-dx / 2 + 0.04, dx / 2 - 0.04):
        parts.append(B.box("windows", (0.02, dy - 1.0, tall), (x, 0, z), glass))
    for y in (-dy / 2 + 0.04, dy / 2 - 0.04):
        parts.append(B.box("windows", (dx - 1.0, 0.02, tall), (0, y, z), glass))
    for x in (-dx / 2 + 0.03, dx / 2 - 0.03):
        n = int((dy - 1.0) / 1.5)
        for k in range(n + 1):
            parts.append(B.box("mullion", (0.04, 0.08, tall), (x + (0.01 if x > 0 else -0.01), -(dy - 1.0) / 2 + k * (dy - 1.0) / n, z), mats["gunmetal"]))
    for y in (-dy / 2 + 0.03, dy / 2 - 0.03):
        n = int((dx - 1.0) / 1.5)
        for k in range(n + 1):
            parts.append(B.box("mullion", (0.08, 0.04, tall), (-(dx - 1.0) / 2 + k * (dx - 1.0) / n, y + (0.01 if y > 0 else -0.01), z), mats["gunmetal"]))
    # Double doors on the front, under the window band.
    parts += [
        B.box("door frame", (0.06, 2.2, 2.5), (dx / 2 - 0.02, 0, 1.25), mats["gunmetal"]),
        B.box("doors", (0.04, 2.0, 2.4), (dx / 2, 0, 1.2), more["municipal green"], bevel=0.006),
    ]
    return B.join(parts, name)


def catalogue(mats, more, rm):
    builders = {
        "ac-small": ac_small,
        "ac-large": ac_large,
        "vent": vent,
        "cowl": cowl,
        "water-tank": water_tank,
        "hut": hut,
        "skylight": skylight,
        "antenna": antenna,
        "dish": dish,
        "duct": duct,
        "solar": solar,
        "billboard": billboard,
        "big-dish": big_dish,
        "mast": mast,
    }
    for name in TIER_HEIGHT:
        kind = name.split("-")[0]
        build = {"plinth": plinth, "room": room, "setback": setback}[kind]
        builders[name] = lambda m, mo, r, n=name, b=build: b(n, m, mo, r)
    return {name: (lambda f=f: f(mats, more, rm)) for name, f in builders.items()}


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not args:
        raise SystemExit("usage: blender -b -P build_roof_props.py -- <new-output-dir> [prop ...]")
    out = os.path.abspath(args[0])
    only = set(args[1:])
    if os.path.exists(out):
        raise SystemExit(f"{out} exists; renders go into a new folder")
    os.makedirs(out)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mats = B.palette()
    more = B.more_materials()
    rm = roof_materials()
    cam = B.setup_scene()
    ground = B.box("roof", (400, 400, 0.02), (0, 0, -0.01), mats["dark concrete"])
    report = {}
    built = []
    for i, (name, build) in enumerate(catalogue(mats, more, rm).items()):
        if only and name not in only:
            continue
        obj = build()
        obj.location.x += i * 40.0
        fig = B.figure(mats, (i * 40.0, -(obj.dimensions.y / 2 + 0.9), 0))
        built.append((name, obj, fig))
        dims = obj.dimensions
        lo = [min(v.co[k] for v in obj.data.vertices) for k in range(3)]
        hi = [max(v.co[k] for v in obj.data.vertices) for k in range(3)]
        footprint = FOOTPRINT[name]
        spill = 0.01 + (TIER_SPILL if name in TIER_HEIGHT else 0.0)
        report[name] = {
            "triangles": B.triangles(obj),
            "size_m": [round(dims.x, 2), round(dims.y, 2), round(dims.z, 2)],
            "footprint_m": footprint,
            "bounds_m": [[round(v, 3) for v in lo], [round(v, 3) for v in hi]],
            "within_footprint": abs(lo[0]) <= footprint[0] / 2 + spill and hi[0] <= footprint[0] / 2 + spill
            and abs(lo[1]) <= footprint[1] / 2 + spill and hi[1] <= footprint[1] / 2 + spill and lo[2] > -0.02,
            # A tier's top at its height: the highest point of its deck.
            "top_m": round(hi[2], 3),
        }
        print(f"built {name}: {report[name]}")
    slot = len(FOOTPRINT)
    for name, obj, fig in list(built):
        if name not in B.WRECK:
            continue
        w = B.wreck(obj, name)
        w.location.x = slot * 40.0
        wfig = B.figure(mats, (slot * 40.0, -(obj.dimensions.y / 2 + 0.9), 0))
        built.append((name + "-wreck", w, wfig))
        report[name + "-wreck"] = {"triangles": B.triangles(w)}
        print(f"built {name}-wreck: {report[name + '-wreck']}")
        slot += 1
    for name, obj, fig in built:
        for _, other, other_fig in built:
            hidden = other is not obj
            other.hide_render = hidden
            other_fig.hide_render = hidden
        ground.location.x = obj.location.x
        B.frame(cam, obj, fig)
        bpy.context.scene.render.filepath = os.path.join(out, f"{name}.png")
        bpy.ops.render.render(write_still=True)
        print(f"rendered {name}")
    import json

    with open(os.path.join(out, "props.json"), "w", encoding="utf-8") as f:
        json.dump(report, f, indent=1)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(out, "props.blend"))
    print("done")


if __name__ == "__main__":
    main()
