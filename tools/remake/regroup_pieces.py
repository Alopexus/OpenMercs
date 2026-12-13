"""Regroup a generated model's pieces before the fit, and take its glass out.

    blender -b --factory-startup --python tools/remake/regroup_pieces.py -- \
        <generated.glb> <out.glb> [--join <name>=<piece>,<piece>,...]... \
        [--cut <piece>:<into>:<axis><'<' or '>'><value>]... \
        [--symmetrise <piece>:<'+x' or '-x'>]... [--mirror <from>:<to>]... \
        [--plug <piece>:<x>,<z>,<radius>]... \
        [--glass <piece> <concept-visor-mask.png> <parts.json> [--glass-painted <png> <cameras.json>]]

They run in that order: joins, cuts, symmetry, mirrors, plugs, the glass. Every
coordinate is the GLB's own as Blender reads it (`z` up, the front `-y`, the
Mech's left `+x`), the model's size as Meshy made it.

Meshy's auto-split cuts where it likes, and the fit wants pieces that are the
original's rigid parts or unions of them: a piece that wins less than COVERS of
any original part's votes covers nothing and is lost. On the Timber Wolf
(2026-10-30) Meshy cut 23 pieces where the original has 13 drawn parts: the
missile pods apart from the body (6 and 8% of the torso's votes each), each arm
into four, each shin's blade apart from the shin. The owner's split asked for
ten and the glass, and Meshy did not take the glass out.

`--join` makes one piece called `<name>` from the pieces listed, as they are
placed in the model; one piece listed renames it. Pieces no join names are
written as they were read. Nothing is welded: the Timber Wolf's pieces came
in with no open edge, and a weld at a hundredth of a unit collapsed slivers and
opened up to 12. Each written piece's open edges are counted and printed.

`--cut` moves what of `<piece>` lies on the given side of a plane square to an
axis into `<into>`, both halves capped (`atlas.cut`, the fit's own). The
Timber Wolf's upper arms each carried a slab of the torso's side under the pod
(the owner's note): `arm_left:torso:x<0.0224` gives it back.

`--symmetrise` rebuilds a piece from one half of itself, mirrored about its own
centre plane across `x`: the half on the side named is kept. The plane is
searched near the piece's box centre for where its mirrored vertices land
nearest its own surface. Each of the Timber Wolf's feet had a round socket at
the root of one front toe and not the other (the owner's note).

`--mirror` replaces `<to>` with `<from>` mirrored across `x`. The plane is the
midpoint of each mirrored pair's box centres, averaged over the pairs, so the
mirrored side stands where its own stood. The owner judged the right shin's
joint with its foot the better one; the fit's `--mirror-from right` mirrors the
whole right leg again later, so this is for the review before it.

`--plug` fills a hole that faces the front, at `x`, `z`, of the given radius,
with a cylinder from its floor to just behind the face round it, and crowns it
with a low dome: a lens's body, which `markings.py --lens` then paints as
glass. The floor and the face are measured by rays from the front. Meshy
modelled a full tube in the cell of each Timber Wolf pod where the concept and
the original draw the red lens (the owner chose to fill it, 2026-10-30); the
Catapult's cell was empty in the model and needed no plug.

`--glass` takes the cockpit glass out of `<piece>` (after the joins) as a piece
of its own, `glass`, which the fit takes as the windscreen. It is found as
`visor_mask.py`'s mask laid on the model: the model is placed in the original's
frame as the fit's first step places it (scaled to the original's height, its
box centred on the original's, feet on the ground), so a point is a pixel of
the concept's front view as `visor_mask.py` and the fit compute it.

1. The seeds: faces facing forward (Blender -y) whose centre is inside the mask
   shrunk by SEED_ERODE pixels, and which a ray from the front meets first.
2. The pane: grown from the seeds across edges where the surface bends less
   than GROW_ANGLE, within the mask grown by GROW_DILATE pixels, and facing
   within GROW_CONE of the seeds' mean, and turned down from it by no more
   than GROW_DROP. The Timber Wolf's pane is a smooth surface inside a raised
   frame: the frame stops the growth at its sides, the turn down at its bottom
   lip, and over the top of the nose nothing does.
3. The pane is trimmed to the mask's outline seen from the front: cut by a
   plane along each edge of the mask's convex hull, square to the front view.
   Faces kept or dropped whole by the mask left the top's edge ragged, a
   triangle at a time; the cut leaves it straight.
4. The glass is those faces copied, pushed GLASS_OFFSET archive units out along
   their normals; the torso keeps its own surface whole beneath it, as the
   fit's own pane leaves the head whole (`fit_parts.py`, `take_masked`), so no
   cut edge is left in the torso.

`--glass-painted` replaces steps 1 to 3 with the owner's own hand: a review
sheet of renders on which the glass is painted pure red, and the orthographic
camera of each panel (`cameras.json`: per panel its place in the sheet, the
direction it looks back along, its centre and its ortho scale, up toward +z).
Every face of `<piece>` is projected into each panel where it faces the camera
and nothing of the piece lies between them, and it is glass where those
panels paint it red more than not, each weighed by how squarely it sees it. The owner painted the Timber Wolf's
(`regrouped-glass-correction.png`, 2026-10-30) after the rules above left a
strip over the lip and stopped short of the pod over the top.

Positions only are written, as `mirror_piece.py` writes them: the exporter
writes a vertex per corner wherever normals or texture coordinates differ.
"""
import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from atlas import cut  # noqa: E402

sys.stdout.reconfigure(line_buffering=True)

# The symmetry plane's search: how far either side of the box centre to look,
# as a fraction of the piece's width, the steps, and the vertices sampled.
SYMMETRY_SEARCH = 0.08
SYMMETRY_STEPS = 81
SYMMETRY_SAMPLE = 4000
# A plug, as shares of the hole's radius: its own radius (biting a little into
# the tube's wall, so no gap shows round it), how far behind the face its top
# stops, and the dome's base and height. On the Timber Wolf's pods the tubes
# are 13 units across the radius, so the dome stands 4 units proud.
PLUG_FIT = 1.03
PLUG_RECESS = 0.04
PLUG_DOME = 1.0
PLUG_DOME_HEIGHT = 0.3
PLUG_SEGMENTS = 48

# Facing forward, for a seed: the face's normal's -y at least this.
SEED_FACING = 0.2
# Mask pixels shaved off for the seeds, so none sits on the frame.
SEED_ERODE = 3
# The most the surface may bend across one edge inside the pane, in degrees.
GROW_ANGLE = 12.0
# Mask pixels added for the growth, so the faces the outline's cut crosses are
# reached; the cut trims what lies past it.
GROW_DILATE = 8
# An outline corner turning less than this, in degrees, is dropped: the hull of
# a pixel mask steps along every slanted edge.
HULL_TURN = 4.0
# How far a pane face may turn from the seeds' mean normal, in degrees.
GROW_CONE = 50.0
# How far a pane face may turn down from the seeds' mean, seen from the side,
# in degrees. The Timber Wolf's pane rounds over its bottom lip a little at a
# time, so neither GROW_ANGLE nor the mask stopped it; a cone tight enough to
# (40 degrees) ate the pane's sides, which turn sideways, not down.
GROW_DROP = 35.0
# A painted pane grows to its creases over faces whose panels' "not red"
# weighs no more than this, the cosine of the most squarely seen: about 70
# degrees off the panel's line of sight.
PAINTED_GRAZE = 0.35
# ...and which every panel that sees them puts within this many pixels of red.
PAINTED_REACH = 4
# How far the glass stands proud of the torso's surface, in archive units. At
# 0.8, the fit's own pane's PANE_OFFSET, the Timber Wolf's reduced head rose
# through it by up to 0.09 where the nose is a little concave, two slivers the
# owner saw in the camouflage review (2026-10-30); 1.5 clears them by 0.4.
GLASS_OFFSET = 1.5


def shift_all(mask, combine):
    out = mask.copy()
    for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        out = combine(out, np.roll(np.roll(mask, dy, axis=0), dx, axis=1))
    return out


def convex_hull(points):
    """Counter-clockwise hull of (x, y) points (Andrew's monotone chain)."""
    points = sorted(set(points))

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower, upper = [], []
    for p in points:
        while len(lower) >= 2 and cross(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    for p in reversed(points):
        while len(upper) >= 2 and cross(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    return lower[:-1] + upper[:-1]


def straighten(hull):
    """Drop the corners where the outline turns less than HULL_TURN."""
    limit = math.radians(HULL_TURN)
    changed = True
    while changed and len(hull) > 3:
        changed = False
        for i in range(len(hull)):
            a, b, c = hull[i - 1], hull[i], hull[(i + 1) % len(hull)]
            turn = math.atan2(c[1] - b[1], c[0] - b[0]) - math.atan2(b[1] - a[1], b[0] - a[0])
            turn = (turn + math.pi) % (2 * math.pi) - math.pi
            if abs(turn) < limit:
                del hull[i]
                changed = True
                break
    return hull


def world_mesh(obj):
    """The object's mesh in world space: Meshy keeps its y-up turn on the object."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.transform(obj.matrix_world)
    return bm


def open_edges(bm):
    return sum(1 for e in bm.edges if len(e.link_faces) == 1)


def merged(*meshes):
    """One bmesh holding all of the given ones, each left as it was."""
    out = bmesh.new()
    for bm in meshes:
        scratch = bpy.data.meshes.new("scratch")
        bm.to_mesh(scratch)
        out.from_mesh(scratch)
        bpy.data.meshes.remove(scratch)
    return out


def mirrored_x(bm, plane_x):
    """A copy of the mesh mirrored about x = plane_x, still facing out."""
    out = bm.copy()
    bmesh.ops.transform(out, verts=out.verts[:],
                        matrix=Matrix.Translation((plane_x, 0, 0)) @ Matrix.Scale(-1, 4, (1, 0, 0))
                        @ Matrix.Translation((-plane_x, 0, 0)))
    bmesh.ops.reverse_faces(out, faces=out.faces[:])
    return out


def box_centre_x(bm):
    xs = [v.co.x for v in bm.verts]
    return (min(xs) + max(xs)) / 2, max(xs) - min(xs)


def cut_off(bm, spec):
    """(kept, moved): `spec` is `x<0.0224`, the side of the plane that moves."""
    axis, op, value = spec[0], spec[1], float(spec[2:])
    if axis not in "xyz" or op not in "<>":
        raise SystemExit(f"--cut takes an axis, < or >, and a value, not {spec!r}")
    normal = Vector((0, 0, 0))
    normal["xyz".index(axis)] = 1
    point = normal * value
    behind, front = cut(bm, point, normal)
    return (front, behind) if op == "<" else (behind, front)


def symmetrised(bm, keep):
    """The piece rebuilt from its `keep` half (+x or -x) about its own centre plane."""
    centre, width = box_centre_x(bm)
    tree = BVHTree.FromBMesh(bm)
    verts = bm.verts[:]
    sample = verts[::max(1, len(verts) // SYMMETRY_SAMPLE)]
    best = None
    for i in range(SYMMETRY_STEPS):
        x0 = centre + width * SYMMETRY_SEARCH * (2 * i / (SYMMETRY_STEPS - 1) - 1)
        gaps = sorted(tree.find_nearest(Vector((2 * x0 - v.co.x, v.co.y, v.co.z)))[3] for v in sample)
        score = gaps[len(gaps) // 2]
        if best is None or score < best[1]:
            best = (x0, score)
    plane_x = best[0]
    half = bm.copy()
    bmesh.ops.bisect_plane(half, geom=half.verts[:] + half.edges[:] + half.faces[:], dist=1e-7,
                           plane_co=(plane_x, 0, 0), plane_no=(1, 0, 0),
                           clear_inner=keep == "+x", clear_outer=keep == "-x")
    whole = merged(half, mirrored_x(half, plane_x))
    seam = [v for v in whole.verts if abs(v.co.x - plane_x) < 1e-6]
    bmesh.ops.remove_doubles(whole, verts=seam, dist=1e-6)
    whole.normal_update()
    print(f"symmetrised: plane x = {plane_x:.5f} (box centre {centre:.5f}), its mirror's median gap "
          f"{best[1]:.6f} ({best[1] / width:.2%} of its width); kept the {keep} half")
    return whole


def plug(bm, x, z, radius):
    """A lens's body for the front-facing hole at (x, z): a cylinder from the
    hole's floor to just behind the face round it, and a dome on it."""
    tree = BVHTree.FromBMesh(bm)
    ys = [v.co.y for v in bm.verts]
    front = min(ys) - (max(ys) - min(ys))
    ahead = Vector((0, 1, 0))
    floor = tree.ray_cast(Vector((x, front, z)), ahead)[0]
    if floor is None:
        raise SystemExit(f"--plug: nothing behind ({x}, {z})")
    rim = []
    for k in range(12):
        a = 2 * math.pi * k / 12
        hit = tree.ray_cast(Vector((x + 1.6 * radius * math.cos(a), front, z + 1.6 * radius * math.sin(a))), ahead)
        if hit[0] is not None:
            rim.append(hit[0].y)
    face = sorted(rim)[len(rim) // 2]
    if floor.y - face < radius:
        raise SystemExit(f"--plug: the hole at ({x}, {z}) is {floor.y - face:.5f} deep, shallower than its radius")
    out = bmesh.new()
    # The body: from a little into the floor to just behind the face.
    back, top = floor.y + 0.1 * radius, face + PLUG_RECESS * radius
    body = bmesh.ops.create_cone(out, cap_ends=True, segments=PLUG_SEGMENTS, radius1=PLUG_FIT * radius,
                                 radius2=PLUG_FIT * radius, depth=back - top)
    bmesh.ops.transform(out, verts=body["verts"],
                        matrix=Matrix.Translation((x, (back + top) / 2, z)) @ Matrix.Rotation(math.pi / 2, 4, "X"))
    # The dome: a spherical cap of base PLUG_DOME and height PLUG_DOME_HEIGHT,
    # its base a little inside the body so the two never show a seam.
    a, h = PLUG_DOME * radius, PLUG_DOME_HEIGHT * radius
    sphere = (a * a + h * h) / (2 * h)
    base = top + 0.02 * radius
    rings = []
    for i in range(7):
        phi = math.asin(a / sphere) * (1 - i / 7)
        ring_r, rise = sphere * math.sin(phi), sphere * math.cos(phi) - (sphere - h)
        rings.append([out.verts.new((x + ring_r * math.cos(2 * math.pi * k / PLUG_SEGMENTS), base - rise,
                                     z + ring_r * math.sin(2 * math.pi * k / PLUG_SEGMENTS)))
                      for k in range(PLUG_SEGMENTS)])
    apex = out.verts.new((x, base - h, z))
    n = PLUG_SEGMENTS
    for lower, upper in zip(rings, rings[1:]):
        for k in range(n):
            out.faces.new((lower[k], lower[(k + 1) % n], upper[(k + 1) % n], upper[k]))
    for k in range(n):
        out.faces.new((rings[-1][k], rings[-1][(k + 1) % n], apex))
    out.faces.new(list(reversed(rings[0])))
    bmesh.ops.recalc_face_normals(out, faces=out.faces[:])
    out.normal_update()
    print(f"plug: the hole at ({x:.5f}, {z:.5f}) is {floor.y - face:.5f} deep; filled to "
          f"{PLUG_RECESS * radius:.5f} behind its face, a dome {h:.5f} proud")
    return out


def painted_faces(bm, painted_path, cameras_path):
    """The faces the owner painted red, by vote of the panels that see them."""
    image = bpy.data.images.load(painted_path)
    width, height = image.size
    rgb = np.array(image.pixels[:]).reshape(height, width, 4)[::-1, :, :3]  # top row first
    red = (rgb[:, :, 0] > 0.78) & (rgb[:, :, 1] < 0.27) & (rgb[:, :, 2] < 0.27)
    panels = []
    for panel in json.load(open(cameras_path))["panels"]:
        direction = Vector(panel["direction"]).normalized()
        axes = (-direction).to_track_quat("-Z", "Y").to_matrix()
        panels.append((panel, direction, axes.col[0], axes.col[1]))

    def where(panel, right, up, p):
        rel = p - Vector(panel["centre"])
        half = panel["ortho_scale"] / 2
        px = panel["left"] + (rel.dot(right) / half + 1) / 2 * panel["size"]
        py = panel["top"] + (1 - rel.dot(up) / half) / 2 * panel["size"]
        inside = (panel["left"] <= px < panel["left"] + panel["size"]
                  and panel["top"] <= py < panel["top"] + panel["size"])
        return (int(px), int(py)) if inside else None

    bm.faces.ensure_lookup_table()
    tree = BVHTree.FromBMesh(bm)
    lift = 1e-6

    near = red.copy()
    for _ in range(PAINTED_REACH):
        near = shift_all(near, np.logical_or)

    def vote(face, spots):
        """(red, not red, every seeing panel puts it near red), each panel
        that sees the face weighed by how squarely."""
        c = face.calc_center_median()
        yes = no = 0.0
        seen = 0
        close = True
        for (panel, direction, _, _), at in spots:
            facing = face.normal.dot(direction)
            if at is None or facing <= 0:
                continue
            hit = tree.ray_cast(c + face.normal * lift, direction)
            if hit[0] is not None:
                continue
            seen += 1
            close = close and bool(near[at[1], at[0]])
            # A panel that sees the face edge on says least about it: votes
            # counted whole tied on the pane's edge faces and left holes.
            if red[at[1], at[0]]:
                yes += facing
            else:
                no += facing
        return yes, no, seen > 0 and close

    def spots_of(face):
        c = face.calc_center_median()
        return [(entry, where(entry[0], entry[2], entry[3], c)) for entry in panels]

    chosen = []
    for face in bm.faces:
        spots = spots_of(face)
        if not any(at and red[at[1], at[0]] for _, at in spots):
            continue
        yes, no, _ = vote(face, spots)
        if yes > no:
            chosen.append(face.index)

    # The pane is one sheet; faces voted in apart from it are specks at the
    # painting's edge (the Timber Wolf's: 2 to 14 faces, eight of them).
    left, sheets = set(chosen), []
    while left:
        stack = [left.pop()]
        sheet = set(stack)
        while stack:
            for edge in bm.faces[stack.pop()].edges:
                for other in edge.link_faces:
                    if other.index in left:
                        left.remove(other.index)
                        sheet.add(other.index)
                        stack.append(other.index)
        sheets.append(sheet)
    sheets.sort(key=len, reverse=True)
    print(f"glass: {len(chosen)} faces painted red where the owner's panels see them; "
          f"the sheet is {len(sheets[0])}, {len(sheets) - 1} specks apart from it dropped "
          f"({sum(len(s) for s in sheets[1:])} faces)")

    # Where only a grazing panel sees the pane (the top of the Timber Wolf's
    # nose, seen by the front panel alone), a pixel of the painting spans
    # several units and the edge came out sawn short of the frame. The sheet
    # grows over the smooth surface to the next crease, into faces no panel
    # sees squarely as not red and every panel that sees them at all puts
    # within PAINTED_REACH pixels of the red. Without the reach it ran down
    # the side no panel sees (5,859 faces).
    sheet = sheets[0]
    voted = set(sheet)
    bend = math.cos(math.radians(GROW_ANGLE))
    stack, grown = list(sheet), 0
    while stack:
        face = bm.faces[stack.pop()]
        for edge in face.edges:
            for other in edge.link_faces:
                if other.index in sheet or face.normal.dot(other.normal) < bend:
                    continue
                _, no, close = vote(other, spots_of(other))
                if no > PAINTED_GRAZE or not close:
                    continue
                sheet.add(other.index)
                stack.append(other.index)
                grown += 1
    # A grown face held by one edge is a tooth (a long thin triangle stood up
    # past the Timber Wolf's crease); pruned until none is left.
    pruned = 0
    while True:
        teeth = [i for i in sheet if i not in voted
                 and sum(1 for e in bm.faces[i].edges for o in e.link_faces
                         if o.index != i and o.index in sheet) <= 1]
        if not teeth:
            break
        sheet.difference_update(teeth)
        pruned += len(teeth)
    # A face the sheet surrounds on every edge is a pinhole (one on the
    # Timber Wolf's): filled.
    holes = {o.index for i in sheet for e in bm.faces[i].edges for o in e.link_faces
             if o.index not in sheet
             and all(n.index in sheet for f in o.edges for n in f.link_faces if n.index != o.index)}
    sheet |= holes
    print(f"glass: grown {grown} faces to the creases where no panel saw them squarely, "
          f"{pruned} teeth pruned, {len(holes)} pinholes filled")
    return sorted(sheet)


def take_glass(bm, mask_path, parts_path, model_lo, model_hi, painted=None):
    report = json.load(open(parts_path))
    image = bpy.data.images.load(mask_path)
    size = image.size[0]
    lit = np.array(image.pixels[:]).reshape(size, size, 4)[::-1, :, 0] > 0.5  # top row first
    seed_mask, grow_mask = lit.copy(), lit.copy()
    for _ in range(SEED_ERODE):
        seed_mask = shift_all(seed_mask, np.logical_and)
    for _ in range(GROW_DILATE):
        grow_mask = shift_all(grow_mask, np.logical_or)

    # The mask is the concept's, drawn in the turnaround's frame, so the model goes into it on the whole box
    # (`bounds`), never the fit's (`fit_bounds`): on the fit's box the Centurion's pick took the bevel above its
    # visor (regrouped3); on the whole box it took the plate where the concept draws the slot (regrouped3-mainpick).
    lo, hi = report["bounds"]["min"], report["bounds"]["max"]
    scale = (hi[1] - lo[1]) / (model_hi.z - model_lo.z)
    model_cx = (model_lo.x + model_hi.x) / 2
    units = report["sheet"]["orthographic_units_per_pixel"] * report["sheet"]["panel_pixels"] / size
    cx, cy = (lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2

    def pixel(p):
        ax = (p.x - model_cx) * scale + cx
        ay = (p.z - model_lo.z) * scale + lo[1]
        px, py = int(size / 2 + (ax - cx) / units), int(size / 2 - (ay - cy) / units)
        return (px, py) if 0 <= px < size and 0 <= py < size else None

    def inside(mask, p):
        at = pixel(p)
        return at is not None and mask[at[1], at[0]]

    bm.faces.ensure_lookup_table()
    bm.faces.index_update()
    tree = BVHTree.FromBMesh(bm)
    front = model_lo.y - (model_hi.y - model_lo.y)
    if painted:
        seeds = chosen = set(painted_faces(bm, *painted))
        if not chosen:
            raise SystemExit("glass: nothing painted red lies on the piece; check the cameras")
        mean = sum((bm.faces[i].normal for i in chosen), Vector()).normalized()
    else:
        seeds = set()
        for face in bm.faces:
            if face.normal.y > -SEED_FACING:
                continue
            c = face.calc_center_median()
            if not inside(seed_mask, c):
                continue
            hit = tree.ray_cast(Vector((c.x, front, c.z)), Vector((0, 1, 0)))
            if hit[2] == face.index:
                seeds.add(face.index)
        if not seeds:
            raise SystemExit("glass: no forward-facing surface under the mask; cut it by hand")
        mean = sum((bm.faces[i].normal for i in seeds), Vector()).normalized()

        bend = math.cos(math.radians(GROW_ANGLE))
        cone = math.cos(math.radians(GROW_CONE))

        def pitch(n):
            """Degrees above facing straight forward (Blender -y), seen from the side."""
            return math.degrees(math.atan2(n.z, -n.y))

        lowest = pitch(mean) - GROW_DROP
        chosen, stack = set(seeds), list(seeds)
        while stack:
            face = bm.faces[stack.pop()]
            for edge in face.edges:
                for other in edge.link_faces:
                    if other.index in chosen:
                        continue
                    if face.normal.dot(other.normal) < bend or other.normal.dot(mean) < cone:
                        continue
                    if pitch(other.normal) < lowest:
                        continue
                    if not inside(grow_mask, other.calc_center_median()):
                        continue
                    chosen.add(other.index)
                    stack.append(other.index)

    glass = bmesh.new()
    verts = {}
    for i in sorted(chosen):
        face = bm.faces[i]
        corners = []
        for v in face.verts:
            if v.index not in verts:
                verts[v.index] = glass.verts.new(v.co)
            corners.append(verts[v.index])
        glass.faces.new(corners)

    # 3. The outline, from the mask's pixel corners into the model's x and z.
    def model_at(u, v):
        ax = cx + (u - size / 2) * units
        ay = cy - (v - size / 2) * units
        return ((ax - cx) / scale + model_cx, (ay - lo[1]) / scale + model_lo.z)

    if not painted:
        rows, columns = np.nonzero(lit)
        hull = straighten(convex_hull(
            model_at(px + du, py + dv) for py, px in zip(rows.tolist(), columns.tolist())
            for du in (0, 1) for dv in (0, 1)))
        for i, a in enumerate(hull):
            b = hull[(i + 1) % len(hull)]
            outward = Vector((b[1] - a[1], 0, -(b[0] - a[0]))).normalized()
            bmesh.ops.bisect_plane(glass, geom=glass.verts[:] + glass.edges[:] + glass.faces[:],
                                   plane_co=Vector((a[0], 0, a[1])), plane_no=outward,
                                   clear_outer=True)
        loose = [v for v in glass.verts if not v.link_faces]
        bmesh.ops.delete(glass, geom=loose, context="VERTS")
        print(f"glass: trimmed to the mask's {len(hull)}-sided outline")

    glass.normal_update()
    offset = GLASS_OFFSET / scale
    for v in glass.verts:
        v.co += v.normal * offset
    area = sum(f.calc_area() for f in glass.faces) * scale * scale
    print(f"glass: {len(seeds)} seed faces, {len(chosen)} in the pane "
          f"({area:,.0f} square archive units), facing {tuple(round(c, 2) for c in mean)}; "
          f"{GLASS_OFFSET} units proud of the torso, which is left whole")
    return glass


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    source, out = args[0], args[1]
    joins, cuts, symmetries, mirrors, plugs, glass_args, painted = [], [], [], [], [], None, None
    rest = args[2:]
    while rest:
        flag = rest.pop(0)
        if flag == "--join":
            name, pieces = rest.pop(0).split("=", 1)
            joins.append((name, pieces.split(",")))
        elif flag == "--cut":
            cuts.append(rest.pop(0).split(":"))
        elif flag == "--symmetrise":
            symmetries.append(rest.pop(0).split(":"))
        elif flag == "--mirror":
            mirrors.append(rest.pop(0).split(":"))
        elif flag == "--plug":
            piece, spec = rest.pop(0).split(":", 1)
            plugs.append((piece, [float(v) for v in spec.split(",")]))
        elif flag == "--glass":
            glass_args = rest[:3]
            del rest[:3]
        elif flag == "--glass-painted":
            painted = rest[:2]
            del rest[:2]
        else:
            raise SystemExit(f"unknown argument {flag!r}")

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=source)
    bpy.context.view_layer.update()
    meshes = {o.name: o for o in bpy.context.scene.objects if o.type == "MESH"}
    corners = [o.matrix_world @ Vector(c) for o in meshes.values() for c in o.bound_box]
    model_lo = Vector(min(c[i] for c in corners) for i in range(3))
    model_hi = Vector(max(c[i] for c in corners) for i in range(3))

    used = [p for _, pieces in joins for p in pieces]
    missing = sorted(set(used) - set(meshes))
    twice = sorted({p for p in used if used.count(p) > 1})
    if missing or twice:
        raise SystemExit(f"pieces unknown {missing}, joined twice {twice}; the pieces are {sorted(meshes)}")

    groups = [(name, pieces) for name, pieces in joins]
    groups += [(name, [name]) for name in sorted(meshes) if name not in used]
    written = {}
    for name, pieces in groups:
        bm = bmesh.new()
        for piece in pieces:
            part = world_mesh(meshes[piece])
            mesh = bpy.data.meshes.new("scratch")
            part.to_mesh(mesh)
            part.free()
            bm.from_mesh(mesh)
            bpy.data.meshes.remove(mesh)
        bm.normal_update()
        written[name] = bm
        print(f"piece {name:12s} from {', '.join(pieces)}: {len(bm.faces)} faces, "
              f"open edges {open_edges(bm)}")

    def known(*names):
        for name in names:
            if name not in written:
                raise SystemExit(f"no piece {name!r}; the pieces are {sorted(written)}")

    for piece, into, spec in cuts:
        known(piece, into)
        kept, moved = cut_off(written[piece], spec)
        print(f"cut: {spec} of {piece} into {into}: {len(moved.faces)} faces moved, "
              f"{len(kept.faces)} kept")
        written[piece] = kept
        written[into] = merged(written[into], moved)

    for piece, keep in symmetries:
        known(piece)
        if keep not in ("+x", "-x"):
            raise SystemExit(f"--symmetrise keeps +x or -x, not {keep!r}")
        written[piece] = symmetrised(written[piece], keep)

    if mirrors:
        known(*(n for pair in mirrors for n in pair))
        middles = [(box_centre_x(written[a])[0] + box_centre_x(written[b])[0]) / 2 for a, b in mirrors]
        plane_x = sum(middles) / len(middles)
        for (source, target), middle in zip(mirrors, middles):
            written[target] = mirrored_x(written[source], plane_x)
            print(f"mirror: {target} is now {source} mirrored about x = {plane_x:.5f} "
                  f"(this pair's own middle {middle:.5f})")

    for piece, (x, z, radius) in plugs:
        known(piece)
        written[piece] = merged(written[piece], plug(written[piece], x, z, radius))

    if glass_args:
        piece, mask_path, parts_path = glass_args
        if piece not in written:
            raise SystemExit(f"glass: no piece {piece!r}; the pieces are {sorted(written)}")
        written["glass"] = take_glass(written[piece], mask_path, parts_path, model_lo, model_hi,
                                      painted)

    for name, bm in written.items():
        # Triangulated here, so the file holds what is counted: the cuts leave
        # many-sided faces, and the exporter's own triangulation of them read
        # back with up to 954 open edges on the Timber Wolf's torso.
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        print(f"written {name:12s} {len(bm.faces):7d} faces, open edges {open_edges(bm)}")
    for o in list(bpy.context.scene.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    for name, bm in written.items():
        mesh = bpy.data.meshes.new(name)
        bm.to_mesh(mesh)
        bm.free()
        # Meshy's pieces carry its part colours per corner, which a cut's cap
        # does not, and the exporter writes a vertex apart wherever they
        # differ: every cap read back open (954 edges on the torso).
        for colours in list(mesh.color_attributes):
            mesh.color_attributes.remove(colours)
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(obj)
    bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", export_materials="NONE",
                              export_normals=False, export_texcoords=False)
    print(f"regroup_pieces: {len(meshes)} pieces into {len(written)}; wrote {out}")


main()
