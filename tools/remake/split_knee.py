"""Split each knee where the thigh and the shin meet about its round joint.

    blender -b --factory-startup --python tools/remake/split_knee.py -- \
        <fitted_fixed.blend> <output.blend> [--radius 34] [--front 20] \
        [--armour 78:262,30:290]

`fit_parts.py` gives a knee's whole disc to the shin and cuts the thigh flat
just above it, so as the knee bends the shin's flat top and its front
mechanism swing out under the thigh. This recuts the two as a real knee is
built (the owner's rule, 2026-09-26, chosen from mock-ups in
`knee-split1` to `knee-split3`). The thigh takes

- inside RADIUS of the knee's axis, everything on the outer side of the
  joint's middle (the plane through the hinge, square to its axis): the outer
  disc, which then stays still while the shin turns behind it;
- outside RADIUS, everything above the hinge, so the shin's top is round about
  it and turns inside the thigh;
- outside RADIUS, the mechanism in front of the disc: more than FRONT ahead
  of the hinge and above the shin's front armour, whose top edge is the line
  through the two `--armour` points (how far ahead of the hinge, and height);

and the shin keeps the inner disc, the knee's core and everything below.

**How it cuts, so no triangle is handed whole to one side.** A block round
the knee is cut by every boundary plane, each cut capped (`capped`), and the
faces straddling the circle are split along a prism of SIDES faces, uncapped:
the two parts share that surface and it turns onto itself, so nothing can
show through it. Every face then lies in one region and goes to its part.
**A cap is kept only where it closes a part against the other**: one whose two
sides fall in the same part is inside it and is removed, which is also what
happens to the fit's old flat cut, now inside the thigh. The block's own
bottom cut, far below every boundary, is removed the same way.

**Measured on the Commando**: the disc's radius 32 about the hinge the fit
found (height 307), and 2 of clearance, `fit_parts.py`'s ROUND_CLEARANCE; the
front armour's top edge rising from height 262 at 78 ahead of the hinge to
290 at 30 ahead, read off an orthographic view with a grid; the mechanism
from 20 ahead. Another chassis measures its own.

Both legs, the game mesh (`low`) and the full detail (`high`) alike; the right
leg's outer side is its own. Run it on the hand-fixed fit, before
`finalise.py`, and save under a new name: the hand fixes are kept and the
file they are in is not touched.
"""
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

SIDES = 32
MARGIN = 3.0  # above the armour's edge, so its rim stays with the shin (1 left a hair of it)
BLOCK = 40.0  # how far below the armour's lowest point the block reaches
CAP = "knee_cap"
STEP = 0.25  # how far across a cap its two sides are asked about
ON_PLANE = 1e-3
FLAT = math.radians(0.5)  # faces this near parallel across a cut were one face


def options():
    args = sys.argv[sys.argv.index("--") + 1:]
    parsed = {"radius": 34.0, "front": 20.0, "armour": "78:262,30:290"}
    positional = []
    it = iter(args)
    for arg in it:
        if arg in ("--radius", "--front", "--armour"):
            parsed[arg[2:]] = next(it)
        else:
            positional.append(arg)
    parsed["radius"], parsed["front"] = float(parsed["radius"]), float(parsed["front"])
    parsed["armour"] = [tuple(float(v) for v in point.split(":")) for point in parsed["armour"].split(",")]
    parsed["source"], parsed["out"] = (str(Path(p).resolve()) for p in positional)
    return parsed


class Knee:
    """One knee's regions: which part a point belongs to."""

    def __init__(self, hinge, o):
        self.hinge = hinge
        self.outward = 1.0 if hinge.x > 0 else -1.0
        self.radius = o["radius"]
        self.front = o["front"]
        (a0, z0), (a1, z1) = o["armour"]
        self.a0, self.z0 = a0, z0 + MARGIN
        self.slope = (z1 - z0) / (a0 - a1)  # rise a unit nearer the hinge
        self.normals = [Vector((0.0, math.cos(2 * math.pi * k / SIDES), math.sin(2 * math.pi * k / SIDES)))
                        for k in range(SIDES)]

    def inside(self, p):
        """Within the prism about the knee's axis."""
        d = p - self.hinge
        return max(d.dot(n) for n in self.normals) < self.radius

    def armour(self, p):
        """The front armour's top edge at `p`'s distance ahead."""
        ahead = self.hinge.y - p.y
        return self.z0 + (self.a0 - ahead) * self.slope

    def thigh(self, p):
        if self.inside(p):
            return (p.x - self.hinge.x) * self.outward > 0
        if p.z > self.hinge.z:
            return True
        return self.hinge.y - p.y > self.front and p.z > self.armour(p)

    def planes(self):
        """Every boundary plane but the prism's, as (point, normal)."""
        h = self.hinge
        edge = Vector((0.0, h.y - self.a0, self.z0))
        return [
            (h.copy(), Vector((0.0, 0.0, 1.0))),
            (Vector((0.0, h.y - self.front, 0.0)), Vector((0.0, -1.0, 0.0))),
            (edge, Vector((0.0, -self.slope, 1.0)).normalized()),
            (h.copy(), Vector((self.outward, 0.0, 0.0))),
        ]

    def block_floor(self):
        """Below every boundary: the armour's lowest point and the prism's."""
        lowest = min(self.armour(Vector((0.0, self.hinge.y - self.a0 - 20.0, 0.0))),
                     self.hinge.z - self.radius / math.cos(math.pi / SIDES))
        return lowest - BLOCK


def layer(bm):
    return bm.faces.layers.int.get(CAP) or bm.faces.layers.int.new(CAP)


def capped(bm, point, normal):
    """(behind, in front) of a plane, each closed with caps tagged CAP, or
    None where nothing is on that side. Only
    the edges the cut made on the plane are capped, so a hole the mesh had
    before stays as it was."""
    out = []
    for keep_front in (False, True):
        half = bm.copy()
        tag = layer(half)
        bmesh.ops.bisect_plane(half, geom=half.verts[:] + half.edges[:] + half.faces[:], dist=1e-5,
                               plane_co=point, plane_no=normal,
                               clear_inner=keep_front, clear_outer=not keep_front)
        edges = [e for e in half.edges if e.is_boundary
                 and all(abs((v.co - point).dot(normal)) < ON_PLANE for v in e.verts)]
        if edges:
            filled = bmesh.ops.triangle_fill(half, use_beauty=True, use_dissolve=False,
                                             edges=edges, normal=normal)
            outward = normal if not keep_front else -normal
            for face in filled["geom"]:
                if isinstance(face, bmesh.types.BMFace):
                    face.normal_update()
                    if face.normal.dot(outward) < 0:
                        face.normal_flip()
                    face[tag] = 1
        out.append(half if half.faces else None)
    return out


def world_bmesh(ob):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.transform(ob.matrix_world)
    return bm


def pooled(pieces):
    out = bmesh.new()
    layer(out)
    for piece in pieces:
        layer(piece)
        scratch = bpy.data.meshes.new("scratch")
        piece.to_mesh(scratch)
        out.from_mesh(scratch)
        bpy.data.meshes.remove(scratch)
        piece.free()
    return out


def tag_flat_cut(bm, z):
    """The fit's own flat cut at height `z`: faces lying on it, tagged as caps."""
    tag = layer(bm)
    for face in bm.faces:
        if abs(face.normal.z) > 0.99 and all(abs(v.co.z - z) < 0.05 for v in face.verts):
            face[tag] = 1


def trace_prism(bm, knee):
    """Split every face that straddles the prism along its faces, uncapped."""
    for normal in knee.normals:
        straddling = [f for f in bm.faces
                      if len({knee.inside(v.co) for v in f.verts}) > 1]
        if not straddling:
            break
        edges = list({e for f in straddling for e in f.edges})
        verts = list({v for f in straddling for v in f.verts})
        bmesh.ops.bisect_plane(bm, geom=verts + edges + straddling, dist=1e-5,
                               plane_co=knee.hinge + normal * knee.radius, plane_no=normal)


def mend(bm, knee):
    """Undo the cuts that separate nothing: an edge a cut made, on one of the
    boundary planes or the prism's, between two faces of this part lying flat
    to each other, is dissolved, so a triangle split where no boundary runs
    is whole again."""
    planes = knee.planes() + [(knee.hinge + n * knee.radius, n) for n in knee.normals]

    def on_a_plane(edge):
        return any(all(abs((v.co - point).dot(normal)) < ON_PLANE for v in edge.verts)
                   for point, normal in planes)

    for face in bm.faces:
        face.normal_update()
    flat = [e for e in bm.edges
            if len(e.link_faces) == 2
            and e.link_faces[0].normal.angle(e.link_faces[1].normal, 0.0) < FLAT
            and on_a_plane(e)]
    if flat:
        bmesh.ops.dissolve_edges(bm, edges=flat, use_verts=True)


def resplit(thigh, shin, knee):
    """(thigh, shin) bmeshes, recut; both inputs in world space, consumed."""
    cut_z = min(v.co.z for v in thigh.verts)
    tag_flat_cut(thigh, cut_z)
    tag_flat_cut(shin, cut_z)
    below, block = capped(shin, Vector((0.0, 0.0, knee.block_floor())), Vector((0.0, 0.0, 1.0)))
    shin.free()
    pieces = [block] if block else []
    for point, normal in knee.planes():
        halves = []
        for piece in pieces:
            halves.extend(half for half in capped(piece, point, normal) if half)
            piece.free()
        pieces = halves
    pool = pooled([thigh] + ([below] if below else []) + pieces)
    trace_prism(pool, knee)
    tag = layer(pool)
    # Each face's part: 1 the thigh, 2 the shin, 0 a cap inside one of them.
    part = pool.faces.layers.int.new("knee_part")
    for face in pool.faces:
        c = face.calc_center_median()
        if face[tag]:
            own = knee.thigh(c - face.normal * STEP)
            other = knee.thigh(c + face.normal * STEP)
            face[part] = 0 if own == other else (1 if own else 2)
        else:
            face[part] = 1 if knee.thigh(c) else 2
    parts = []
    for side in (1, 2):
        bm = pool.copy()
        mark = bm.faces.layers.int["knee_part"]
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f[mark] != side], context="FACES")
        bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=1e-4)
        mend(bm, knee)
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        bmesh.ops.dissolve_degenerate(bm, edges=bm.edges[:], dist=1e-5)
        parts.append(bm)
    pool.free()
    return parts


def main():
    o = options()
    bpy.ops.wm.open_mainfile(filepath=o["source"])
    excluded = {lc.name: lc.exclude for lc in bpy.context.view_layer.layer_collection.children}
    for lc in bpy.context.view_layer.layer_collection.children:
        lc.exclude = False
    bpy.context.view_layer.update()
    low = bpy.data.collections["low"]
    thighs = [ob.name for ob in low.objects if ob.name.endswith("ULEG")]
    if len(thighs) != 2:
        raise SystemExit(f"expected two thighs in low, found {thighs}")
    for thigh_name in thighs:
        shin_name = thigh_name[:-4] + "LLEG"
        knee = Knee(bpy.data.objects[shin_name].parent.matrix_world.translation.copy(), o)
        for suffix in ("", "_high"):
            thigh, shin = bpy.data.objects[thigh_name + suffix], bpy.data.objects[shin_name + suffix]
            before = (len(thigh.data.polygons), len(shin.data.polygons))
            opened = [sum(1 for e in world_bmesh(ob).edges if len(e.link_faces) != 2) for ob in (thigh, shin)]
            parts = resplit(world_bmesh(thigh), world_bmesh(shin), knee)
            report = []
            for ob, bm in zip((thigh, shin), parts):
                report.append(sum(1 for e in bm.edges if len(e.link_faces) != 2))
                bm.transform(ob.matrix_world.inverted())
                bm.to_mesh(ob.data)
                bm.free()
                ob.data.update()
            print(f"knee: {thigh.name} {before[0]} -> {len(thigh.data.polygons)} triangles, "
                  f"{shin.name} {before[1]} -> {len(shin.data.polygons)}; open edges "
                  f"{opened[0]} -> {report[0]} and {opened[1]} -> {report[1]}; hinge {tuple(round(v, 1) for v in knee.hinge)}")
    for lc in bpy.context.view_layer.layer_collection.children:
        lc.exclude = excluded.get(lc.name, False)
    bpy.ops.wm.save_as_mainfile(filepath=o["out"], copy=True)
    print("wrote", o["out"])


main()
