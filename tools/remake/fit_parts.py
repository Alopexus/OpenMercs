"""Fit a generated Mech to the original's rig: cut it into the original's parts
and hang each part on the original's node, at the original's pivot.

    blender -b --factory-startup --python tools/remake/fit_parts.py -- \
        <generated.glb> <parts.json> <original.obj> <output-dir> [target-triangles] \
        [--visor-mask <mask.png>] [--mirror-from left|right|none] [--mirror-plane <x>] [--glass-unreduced]

`--visor-mask` is `visor_mask.py`'s output: the concept's glass, which is where
the windscreen is taken from when given. **Where the generated model has the
windscreen as a piece of its own** (Meshy cut the Catapult's canopy out), that
piece is the glass, no pane is laid over it, and the head keeps its own
surface (the owner's choice, 2026-09-27: Meshy's canopy over the flat pane). Without it the windscreen falls back
to the original windscreen's box and facing, which misses a visor the concept
has moved.

Inputs are what `mercs-remake turnaround` writes (`parts.json`, `original.obj`)
and a generated model split into a handful of watertight parts (Meshy's
auto-split). Writes `<output-dir>/fitted.blend`, with the cut high-poly parts in
a `high` collection for baking and their reduced copies in `low`, and
`fitted.glb`, the low parts under the node hierarchy.

**Axes.** The archive's frame is x = the Mech's left, y up, z forward, which is
glTF's. Blender is z up, so an archive point (x, y, z) is Blender (x, -z, y).
The glTF exporter maps it back, so `fitted.glb` is in archive units and axes.

How the cut is decided, so it runs unchanged on another chassis:

1. The generated model is scaled to the original's height and its box centred
   on the original's box, feet on the ground. The box is `fit_bounds` where
   `fit_bounds.py` wrote one: the archive's box without a thin form the concept
   replaced (the Centurion's whip antenna set its top and back alone).
2. Every original vertex votes for the generated part nearest to it. A
   generated part covers the original parts that voted for it, **but not a
   part across the centre line from it**: a generated part lying wholly on one
   side does not cover a part whose centre is on the other. (The Catapult's
   toes nearly meet at the centre line, and a quarter of the right toe's votes
   went to the left foot.)
3. A generated part covering several original parts is cut between parent and
   child with a plane midway between their boxes, on the axis they separate
   along most. Each cut is capped, so a part stays closed when its joint bends.
   **Siblings in one generated part** (the Catapult's feet, each a toe and a
   heel on the lower leg) are cut apart the same way, with no hinge between
   them.
4. A child whose box lies inside its parent's (the windscreen in the head)
   cannot be separated by a plane. It takes the faces inside its box that face
   the way its original faces do. **The other way about, a parent inside its
   child's box**, is left to another generated part that covers it, where
   there is one: the Catapult's hip block sits within its upper body's box,
   Meshy's hips-and-thighs piece holds it, and the body piece, which took
   half the hips' votes from beneath, goes to the upper body whole rather
   than being torn along the faces' facing.
5. Decals (two-triangle plates the insignia is drawn on) are not cut out of
   anything. The original's plate is copied as a placeholder.
"""
import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from atlas import cut  # noqa: E402

# Blender's Python buffers a redirected stdout and ignores PYTHONUNBUFFERED,
# so a crash lost every line before it: write each line as it is printed.
sys.stdout.reconfigure(line_buffering=True)

DECAL_MAX_TRIANGLES = 2   # a part this small is an insignia card, but never the glass (`is_decal`)
# The share of an original part's votes that makes a generated part cover it.
# Measured on the Commando: the real straddle is 35%, joint noise at most 11%.
COVERS = 0.2
# A child is separable by a plane when, along some axis, its box overlaps its
# parent's by at most this fraction of the shorter of the two. The Commando's
# knee overlaps by 23%; its windscreen, inside the head, by 100% on every axis.
SEPARABLE = 0.35
# How far either side of a planned cut to look for the model's narrowest
# section, as a fraction of the parent part's length along the cut axis; the
# step between samples and the half-thickness of each sample slab, in units.
NECK_SEARCH = 0.15
NECK_STEP = 2.0
NECK_SLAB = 2.0
# The furthest a hinge may move to reach the generated model's joint, in
# archive units. The Commando's knee moves about 12 to its disc.
PIVOT_REACH = 40.0
# The round-joint search: how far from the original pivot to look for a disc's
# centre, the radii a disc may have, and how far its best score must stand
# above the median to count. Measured on the Commando: the knees 2.5 to 3.0
# depending on where the search starts, the disc unmistakable in the render;
# hips, shoulders, ankle and waist 1.8 to 2.1, and the waist's pick was 30
# units off the centre line, so those are noise. The margin is thin: recheck
# it on the next chassis before trusting it.
ROUND_REACH = 30.0
ROUND_RADII = (6.0, 45.0)
ROUND_STRENGTH = 2.3
# Clearance left between a found disc and the cut that keeps it whole.
ROUND_CLEARANCE = 2.0
# How much of a parent's box must lie inside a child's for the child to count
# as enclosing it (step 4's other way about). The Catapult's hips lie 78% inside
# its upper body's box.
ENCLOSED = 0.6
# The contained-child selection: how far past the original box to look, and
# how closely a face must agree with the original faces' mean normal.
CONTAINED_MARGIN = 0.15
CONTAINED_FACING = 0.5
# The windscreen pane: how far in front of the plate it covers it sits, and
# how closely its outline follows the mask, in mask pixels.
PANE_OFFSET = 0.8
PANE_SIMPLIFY = 1.0
# Insignia plates: rays per side of the grid fired across the plate, how far
# behind the outermost hit a hit may be and still shape the plate's plane (so
# a recess under it does not tilt it), and how far proud of the surface it sits.
DECAL_RAYS = 7
DECAL_DEPTH = 12.0
DECAL_OFFSET = 0.5
# How far the plate may slide from the original's position to find a flat
# patch, and the step of that search, in archive units.
DECAL_SLIDE = 30.0
DECAL_SLIDE_STEP = 5.0
# A part this small is not reduced: the windscreen pane is a few triangles.
REDUCE_ABOVE = 500
LEG_SECTIONS = ("left_leg", "right_leg")


def archive_to_blender(v):
    return Vector((v[0], -v[2], v[1]))


def is_decal(name, triangles):
    """An insignia card (the DECL parts, two triangles each): a part of DECAL_MAX_TRIANGLES or fewer, but never the
    glass. The Centurion's windscreen CT1WINSH is one quad, two triangles, and was taken for a card (2026-12-03)."""
    return len(triangles) <= DECAL_MAX_TRIANGLES and not name.upper().endswith("WINSH")


def fit_box(report):
    """The archive box a generated model is aligned on: `fit_bounds` where `fit_bounds.py` wrote one (a thin form
    the remake replaces left out, the Centurion's whip), else `bounds`. The sheet's camera keeps `bounds`."""
    return report.get("fit_bounds") or report["bounds"]


def blender_box(bounds):
    lo, hi = bounds["min"], bounds["max"]
    return (
        Vector((lo[0], -hi[2], lo[1])),
        Vector((hi[0], -lo[2], hi[1])),
    )


def read_obj(path):
    """The original's parts: name -> list of triangles in archive coordinates."""
    parts, vertices, current = {}, [], None
    for line in Path(path).read_text().splitlines():
        if line.startswith("o "):
            current = line[2:].strip()
            parts[current] = []
        elif line.startswith("v "):
            vertices.append(tuple(float(x) for x in line.split()[1:4]))
        elif line.startswith("f "):
            a, b, c = (int(x.split("/")[0]) - 1 for x in line.split()[1:4])
            parts[current].append((vertices[a], vertices[b], vertices[c]))
    return parts


def world_bounds(objects):
    lo = Vector((math.inf,) * 3)
    hi = Vector((-math.inf,) * 3)
    for o in objects:
        for v in o.data.vertices:
            w = o.matrix_world @ v.co
            for i in range(3):
                lo[i] = min(lo[i], w[i])
                hi[i] = max(hi[i], w[i])
    return lo, hi


def bm_of(obj):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    return bm


def narrowest(bm, axis, planned, reach):
    """Where, within `reach` of `planned` along `axis`, the mesh's section is
    smallest: the product of the extents of the vertices in a thin slab.

    The original's boxes say roughly where a joint is; the generated model's
    own neck says exactly. On the Commando's second model the plan cut the
    top off both foot plates (60.5 against a neck at 74) and split the knee
    disc in half (292.5 against a neck at 326, just above the disc)."""
    import numpy as np

    coords = np.array([v.co[:] for v in bm.verts])
    others = [i for i in range(3) if i != axis]
    best, best_area = planned, math.inf
    steps = int(reach / NECK_STEP)
    for k in range(-steps, steps + 1):
        at = planned + k * NECK_STEP
        slab = coords[np.abs(coords[:, axis] - at) < NECK_SLAB]
        if len(slab) < 3:
            continue
        area = float(np.ptp(slab[:, others[0]]) * np.ptp(slab[:, others[1]]))
        # Strictly smaller wins, so of equal sections the one nearest the plan
        # is kept: the loop runs outward from the most negative offset, so
        # compare distances on a tie.
        if area < best_area or (area == best_area and abs(at - planned) < abs(best - planned)):
            best, best_area = at, area
    slab = coords[np.abs(coords[:, axis] - best) < NECK_SLAB]
    centre = Vector(((slab.min(axis=0) + slab.max(axis=0)) / 2).tolist()) if len(slab) else None
    return best, centre


def round_joint(bm, hinge, guess):
    """The centre of a disc or cylinder about a hinge along `hinge`, near `guess`.

    Seen along its axis, a shape turned about a hinge puts many vertices at a
    few exact radii. Each candidate centre within ROUND_REACH is scored by how
    many vertices share its three most popular radii; the best is accepted
    only if it stands ROUND_STRENGTH times above the median score, which a flat
    panel or a boxy joint does not reach. Returns (centre, radius, strength)
    or None."""
    import numpy as np

    coords = np.array([v.co[:] for v in bm.verts])
    others = [i for i in range(3) if i != hinge]
    target = np.array([guess[i] for i in others])
    rmin, rmax = ROUND_RADII
    plane = coords[:, others]
    plane = plane[np.linalg.norm(plane - target, axis=1) < ROUND_REACH + rmax]
    if len(plane) < 100:
        return None
    grid = np.arange(-ROUND_REACH, ROUND_REACH + 1.0, 1.0)
    scores = []
    best = (-1, None, None)
    for du in grid:
        for dv in grid:
            c = target + np.array([du, dv])
            r = np.linalg.norm(plane - c, axis=1)
            r = r[(r > rmin) & (r < rmax)]
            if not len(r):
                continue
            h = np.bincount((r / 0.5).astype(int))
            score = int(np.sort(h)[-3:].sum())
            scores.append(score)
            if score > best[0]:
                best = (score, c, float(np.argsort(h)[-3:].max() * 0.5))
    strength = best[0] / max(float(np.median(scores)), 1.0)
    if strength < ROUND_STRENGTH:
        return None
    centre = Vector(guess)
    for i, value in zip(others, best[1]):
        centre[i] = float(value)
    return centre, best[2], strength


def hinge_axis(node):
    """The Blender axis a node's walk channels rotate it about, or None."""
    for channel in node["animated"]:
        kind = channel["kind"]
        if isinstance(kind, dict) and "Rotate" in kind:
            # Archive x, y, z are Blender x, z, y.
            return {"X": 0, "Y": 2, "Z": 1}[kind["Rotate"]]
    return None


def mirrored(bm, plane_x):
    """A copy of `bm` reflected across the plane x = plane_x, faces turned."""
    copy = bm.copy()
    for v in copy.verts:
        v.co.x = 2 * plane_x - v.co.x
    bmesh.ops.reverse_faces(copy, faces=copy.faces[:])
    copy.normal_update()
    return copy


def symmetrised(bm, plane_x, keep_positive):
    """`bm` rebuilt from one half and its reflection across x = plane_x."""
    half = bm.copy()
    bmesh.ops.bisect_plane(half, geom=half.verts[:] + half.edges[:] + half.faces[:],
                           dist=1e-5, plane_co=(plane_x, 0, 0), plane_no=(1, 0, 0),
                           clear_inner=keep_positive, clear_outer=not keep_positive)
    other = mirrored(half, plane_x)
    scratch = bpy.data.meshes.new("scratch")
    other.to_mesh(scratch)
    half.from_mesh(scratch)
    bpy.data.meshes.remove(scratch)
    seam = [v for v in half.verts if abs(v.co.x - plane_x) < 1e-3]
    bmesh.ops.remove_doubles(half, verts=seam, dist=1e-3)
    return half


def convex_hull(points):
    """Andrew's monotone chain, for mask pixels given as (x, y)."""
    points = sorted(set(points))
    if len(points) < 3:
        return points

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


def simplify(ring, tolerance):
    """Drop corners of a closed outline that sit within `tolerance` of the line
    between their neighbours, least significant first."""
    ring = list(ring)
    while len(ring) > 3:
        worst, worst_distance = None, math.inf
        for i, p in enumerate(ring):
            a, b = ring[i - 1], ring[(i + 1) % len(ring)]
            length = math.hypot(b[0] - a[0], b[1] - a[1]) or 1.0
            distance = abs((b[0] - a[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (b[1] - a[1])) / length
            if distance < worst_distance:
                worst, worst_distance = i, distance
        if worst_distance > tolerance:
            break
        ring.pop(worst)
    return ring


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    def option(flag, default):
        if flag not in args:
            return default
        at = args.index(flag)
        value = args[at + 1]
        del args[at:at + 2]
        return value

    visor_mask = option("--visor-mask", None)
    # The windscreen kept at full detail, its share taken from the rest. The
    # Timber Wolf's curved glass (2,610 triangles) reduced to 49 with the
    # rest, whose chords cut under the reduced head 0.8 units below it, and
    # the head showed through. A flag, so the Catapult's build reproduces.
    glass_unreduced = "--glass-unreduced" in args
    if glass_unreduced:
        args.remove("--glass-unreduced")
    mirror_from = option("--mirror-from", "left")
    # The plane the legs are mirrored about and the hips rebuilt on, in
    # archive units, in place of the leg pivots' midpoint. The Timber Wolf's
    # original has lopsided front-toe pivots (+287, -217), which put that
    # midpoint at 17.6 and the legs 9 units to one side of the torso Meshy
    # made, centred at 8.6 (the owner's note, 2026-10-30). Moving the legs
    # sideways leaves the walk as it was: every leg hinge only pitches.
    mirror_plane = option("--mirror-plane", None)
    mirror_plane = float(mirror_plane) if mirror_plane is not None else None
    if mirror_from not in ("left", "right", "none"):
        raise SystemExit("--mirror-from takes left, right or none")
    glb, parts_path, obj_path, out = args[0], args[1], args[2], Path(args[3])
    target = int(args[4]) if len(args) > 4 else 20000
    out.mkdir(parents=True, exist_ok=True)

    report = json.loads(Path(parts_path).read_text())
    original = read_obj(obj_path)
    parts = {p["name"]: p for p in report["parts"]}
    nodes = {n["key"]: n for n in report["nodes"]}

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=glb)
    generated = sorted((o for o in bpy.context.scene.objects if o.type == "MESH"),
                       key=lambda o: o.name)
    for o in generated:
        o.data.transform(o.matrix_world)
        o.parent = None
        o.matrix_world = Matrix.Identity(4)
    for o in [o for o in bpy.context.scene.objects if o.type != "MESH"]:
        bpy.data.objects.remove(o)

    # 1. Scale to the original's height; centre the boxes, feet on the ground.
    lo, hi = world_bounds(generated)
    olo, ohi = blender_box(fit_box(report))
    scale = (ohi.z - olo.z) / (hi.z - lo.z)
    centre = (lo + hi) / 2
    ocentre = (olo + ohi) / 2
    fit = (Matrix.Translation(Vector((ocentre.x, ocentre.y, olo.z)))
           @ Matrix.Scale(scale, 4)
           @ Matrix.Translation(-Vector((centre.x, centre.y, lo.z))))
    for o in generated:
        o.data.transform(fit)
        o.data.update()
    lo, hi = world_bounds(generated)
    print(f"fit: scale {scale:.1f}; size {tuple(round(v) for v in hi - lo)} "
          f"against the original's {tuple(round(v) for v in ohi - olo)}")

    # 2. Every original vertex votes for its nearest generated part.
    trees = {o.name: BVHTree.FromObject(o, bpy.context.evaluated_depsgraph_get())
             for o in generated}
    covers = {o.name: [] for o in generated}
    decals = []
    for name, triangles in original.items():
        if name not in parts:
            continue
        if is_decal(name, triangles):
            decals.append(name)
            continue
        votes = {}
        for triangle in triangles:
            for v in triangle:
                p = archive_to_blender(v)
                best = min(trees, key=lambda k: (trees[k].find_nearest(p)[3] or math.inf))
                votes[best] = votes.get(best, 0) + 1
        # Many to many: an original part can straddle two generated parts (the
        # Commando's upper body is Meshy's chest and Meshy's head), and a
        # generated part can hold several original parts. Near a joint a few
        # vertices always vote across it, so a share below COVERS is noise.
        total = sum(votes.values())
        # Across the centre line: a generated part wholly on the other side
        # of the original's middle from this part's centre does not cover it.
        middle = (olo.x + ohi.x) / 2
        centre_x = sum(blender_box(parts[name]["bounds"]), Vector()).x / 2
        across = set()
        if abs(centre_x - middle) > 1.0:
            for k in votes:
                glo, ghi = world_bounds([next(o for o in generated if o.name == k)])
                if (centre_x < middle and glo.x > middle) or (centre_x > middle and ghi.x < middle):
                    across.add(k)
        winners = [k for k, n in votes.items() if n / total >= COVERS and k not in across]
        for winner in winners:
            covers[winner].append(name)
        print(f"vote: {name:10s} -> {winners}  {votes}"
              + (f"  (across the centre line: {sorted(across)})" if across else ""))

    # Legs come in mirrored pairs; the original names them with an L and an R
    # in the same place (CM1LULEG and CM1RULEG). Which is which side is taken
    # from where the part sits, since the section tags can be swapped
    # (ADR 0024).
    leg_parts = [n for n, p in parts.items() if p["section"] in LEG_SECTIONS and n not in decals]
    pairs = []  # (left part, right part), by the Mech's own sides
    for a in leg_parts:
        for b in leg_parts:
            differ = [i for i, (x, y) in enumerate(zip(a, b)) if x != y]
            if len(a) == len(b) and len(differ) == 1 and {a[differ[0]], b[differ[0]]} == {"L", "R"} \
                    and parts[a]["side_by_position"] == "left" and parts[b]["side_by_position"] == "right":
                pairs.append((a, b))
    # The original's centre line, from its paired legs' pivots.
    plane_x = None
    if pairs:
        plane_x = sum((nodes[parts[a]["node"]]["pivot"][0] + nodes[parts[b]["node"]]["pivot"][0]) / 2
                      for a, b in pairs) / len(pairs)
        if mirror_plane is not None:
            print(f"symmetry: the legs mirrored about x = {mirror_plane:.1f}, as given, "
                  f"not the leg pivots' {plane_x:.1f}")
            plane_x = mirror_plane
        # Centre the model on its legs, not on its box: the box is skewed by
        # whatever sticks out further on one side, such as a longer gun arm.
        leg_objects = [o for o in generated
                       if covers[o.name] and all(m in leg_parts for m in covers[o.name])]
        if len(leg_objects) == 2:
            centres = []
            for o in leg_objects:
                l_, h_ = world_bounds([o])
                centres.append((l_.x + h_.x) / 2)
            shift = plane_x - sum(centres) / 2
            for o in generated:
                o.data.transform(Matrix.Translation(Vector((shift, 0, 0))))
                o.data.update()
            print(f"symmetry: legs centred on the original's centre line x = {plane_x:.1f} "
                  f"(moved {shift:+.1f}); {len(pairs)} leg pairs; mirroring from the {mirror_from}")

    # 3 and 4. Cut each generated part among the original parts it covers.
    def ancestors(part_name):
        key = nodes[parts[part_name]["node"]]["parent"]
        while key is not None:
            yield key
            key = nodes[key]["parent"]

    def part_box(name):
        return blender_box(parts[name]["bounds"])

    pieces = {}  # original part name -> list of bmesh
    joints = {}  # child part name -> (axis, cut position, section centre)

    def separation(a, b):
        """The axis two parts' boxes overlap least along, and that overlap as
        a share of the shorter of the two."""
        alo, ahi = part_box(a)
        blo, bhi = part_box(b)
        best_axis, best_overlap = None, math.inf
        for axis in range(3):
            shared = min(ahi[axis], bhi[axis]) - max(alo[axis], blo[axis])
            shorter = min(ahi[axis] - alo[axis], bhi[axis] - blo[axis])
            overlap = shared / max(shorter, 1e-6)
            if overlap < best_overlap:
                best_axis, best_overlap = axis, overlap
        return best_axis, best_overlap

    def split_siblings(bm, members, roots):
        """Siblings in one generated part: cut between the two that separate
        best, at the narrowest section across the gap, and each side split on
        with the members whose boxes lie on it."""
        a, b = min(((x, y) for x in roots for y in roots if x < y),
                   key=lambda pair: separation(*pair)[1])
        axis, overlap = separation(a, b)
        if overlap > SEPARABLE:
            raise SystemExit(f"cannot separate the siblings {a} and {b}: overlap {overlap:.2f}")
        alo, ahi = part_box(a)
        blo, bhi = part_box(b)
        sign = 1 if (blo[axis] + bhi[axis]) > (alo[axis] + ahi[axis]) else -1
        planned = (max(alo[axis], blo[axis]) + min(ahi[axis], bhi[axis])) / 2
        reach = abs(((blo[axis] + bhi[axis]) - (alo[axis] + ahi[axis])) / 2) * NECK_SEARCH * 2
        position, _ = narrowest(bm, axis, planned, reach)
        normal = Vector((0, 0, 0))
        normal[axis] = sign
        point = Vector((0, 0, 0))
        point[axis] = position
        keep, taken = cut(bm, point, normal)
        print(f"cut: siblings {a} | {b} on blender {'xyz'[axis]} = {position:.1f} "
              f"(planned {planned:.1f}, overlap {overlap:.2f})")

        def on_b_side(m):
            lo_, hi_ = part_box(m)
            return ((lo_[axis] + hi_[axis]) / 2 - position) * sign > 0

        near = [m for m in members if not on_b_side(m)]
        far = [m for m in members if on_b_side(m)]
        print(f"  siblings: {near} | {far}")
        if not near or not far:
            raise SystemExit(f"the cut between {a} and {b} left every member on one side")
        split(keep, near)
        split(taken, far)

    def split(bm, members):
        member_nodes = {parts[m]["node"]: m for m in members}
        roots = [m for m in members if not any(a in member_nodes for a in ancestors(m))]
        if len(roots) > 1 and len({parts_parent(r) for r in roots}) == 1:
            split_siblings(bm, members, roots)
            return
        if len(roots) != 1:
            raise SystemExit(f"cannot order {members}: roots {roots}")
        root = roots[0]
        rest = [m for m in members if m != root]
        # Direct children: members whose nearest member ancestor is the root.
        children = [m for m in rest
                    if next(member_nodes[a] for a in ancestors(m) if a in member_nodes) == root]
        remaining = bm
        for child in children:
            subtree = [child] + [m for m in rest
                                 if parts[child]["node"] in ancestors(m)]
            plo, phi = part_box(root)
            clo, chi = part_box(child)
            best_axis, best_overlap = None, math.inf
            for axis in range(3):
                shared = min(phi[axis], chi[axis]) - max(plo[axis], clo[axis])
                shorter = min(phi[axis] - plo[axis], chi[axis] - clo[axis])
                overlap = shared / max(shorter, 1e-6)
                if overlap < best_overlap:
                    best_axis, best_overlap = axis, overlap
            if best_overlap <= SEPARABLE:
                axis = best_axis
                sign = 1 if (clo[axis] + chi[axis]) > (plo[axis] + phi[axis]) else -1
                # Planned at the middle of the shared stretch, or of the gap
                # when the boxes do not meet; then moved to the narrowest
                # section nearby, which is where the generated model has its
                # joint.
                planned = (max(plo[axis], clo[axis]) + min(phi[axis], chi[axis])) / 2
                position, section = narrowest(remaining, axis, planned,
                                              (phi[axis] - plo[axis]) * NECK_SEARCH)
                # A round joint, where the model has one, is the hinge: the
                # part turns about the disc's own centre, and the cut moves
                # just past the disc on the parent's side so the disc stays
                # whole. A round disc turning in place opens no gap. The
                # Commando's knee disc (radius 32 about height 307) reached
                # 339, above the neck at 328.5, which shaved its top off.
                disc = None
                hinge = hinge_axis(nodes[parts[child]["node"]])
                if hinge is not None and hinge != axis:
                    disc = round_joint(remaining, hinge,
                                       archive_to_blender(nodes[parts[child]["node"]]["pivot"]))
                if disc is not None:
                    centre, radius, strength = disc
                    edge = centre[axis] - sign * (radius + ROUND_CLEARANCE)
                    position = min(position, edge) if sign > 0 else max(position, edge)
                    print(f"round: {child} hinge at {tuple(round(v) for v in centre)} "
                          f"radius {radius:.1f} (x{strength:.1f}); cut kept past it")
                joints[child] = (axis, position, section, disc)
                normal = Vector((0, 0, 0))
                normal[axis] = sign
                point = Vector((0, 0, 0))
                point[axis] = position
                keep, taken = cut(remaining, point, normal)
                print(f"cut: {root} | {child} on blender {'xyz'[axis]} = {position:.1f} "
                      f"(planned {planned:.1f}, overlap {best_overlap:.2f})")
            else:
                keep, taken = take_contained(remaining, child)
            remaining = keep
            split(taken, subtree)
        pieces.setdefault(root, []).append(remaining)

    def take_masked(bm, child):
        """A clean windscreen pane, and the head left whole.

        The plate the concept paints as glass is found as the faces facing
        forward, inside the mask in the front view, and first met by a ray from
        the front. Cutting those faces out left a ragged hole and a ragged
        pane, so they are used only to fit a plane: the pane is the mask's
        outline laid on that plane, PANE_OFFSET in front of it."""
        image = bpy.data.images.load(visor_mask)
        size = image.size[0]
        pixels = image.pixels[:]
        units = report["sheet"]["orthographic_units_per_pixel"] * report["sheet"]["panel_pixels"] / size
        lo, hi = report["bounds"]["min"], report["bounds"]["max"]
        cx, cy = (lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2
        # The mask is the concept's, drawn in the turnaround's frame: the model goes into it as the whole box
        # would place it. Step 1 placed it on the fit's box (`fit_bounds`, the Centurion's whip left out), so
        # undo that here; with no fit_bounds this is no change. On the fit's box the Centurion's scripted pick
        # took the bevel above its visor (regroup_pieces.py's glass, regrouped3 against regrouped3-mainpick).
        flo, fhi = fit_box(report)["min"], fit_box(report)["max"]
        k = (hi[1] - lo[1]) / (fhi[1] - flo[1])
        fcx = (flo[0] + fhi[0]) / 2

        def lit(px, py):
            return pixels[((size - 1 - py) * size + px) * 4] > 0.5  # stored bottom-up

        def glass(point):
            # Blender (x, y, z) is archive (x, -z... , y); the front view
            # looks along archive -z, so a pixel is archive x across, y down.
            ax = (point.x - fcx) * k + cx
            ay = (point.z - flo[1]) * k + lo[1]
            px = int(size / 2 + (ax - cx) / units)
            py = int(size / 2 - (ay - cy) / units)
            if not (0 <= px < size and 0 <= py < size):
                return False
            row = size - 1 - py  # Blender images are stored bottom-up
            return pixels[(row * size + px) * 4] > 0.5

        bm.faces.ensure_lookup_table()
        bm.faces.index_update()
        tree = BVHTree.FromBMesh(bm)
        front = min(v.co.y for v in bm.verts) - 1000
        chosen = set()
        for face in bm.faces:
            if face.normal.y > -0.3:  # forward is Blender -y
                continue
            c = face.calc_center_median()
            if not glass(c):
                continue
            hit = tree.ray_cast(Vector((c.x, front, c.z)), Vector((0, 1, 0)))
            if hit[2] == face.index or (hit[0] is not None and (hit[0] - c).length < 1.0):
                chosen.add(face.index)
        if not chosen:
            raise SystemExit(f"{child}: no forward-facing surface under {visor_mask}")

        # The plate's plane: area-weighted centre and normal of what it covers.
        area = 0.0
        point = Vector()
        normal = Vector()
        for face in bm.faces:
            if face.index in chosen:
                a = face.calc_area()
                area += a
                point += face.calc_center_median() * a
                normal += face.normal * a
        point /= area
        normal.normalize()
        if normal.y > 0:
            normal = -normal  # out of the front, which is Blender -y

        # The mask's outline: the convex hull of its pixels, thinned to the
        # corners that matter.
        lit_pixels = [(px, py) for py in range(size) for px in range(size) if lit(px, py)]
        hull = convex_hull(lit_pixels)
        hull = simplify(hull, PANE_SIMPLIFY)

        # Each outline corner, seen from the front, dropped onto the plane.
        pane = bmesh.new()
        verts = []
        for px, py in hull:
            x = cx + (px + 0.5 - size / 2) * units
            z = cy - (py + 0.5 - size / 2) * units
            y = point.y + (normal.x * (point.x - x) + normal.z * (point.z - z)) / normal.y
            verts.append(pane.verts.new(Vector((x, y, z)) + normal * PANE_OFFSET))
        face = pane.faces.new(verts)
        face.normal_update()
        if face.normal.dot(normal) < 0:
            bmesh.ops.reverse_faces(pane, faces=[face])
        bmesh.ops.triangulate(pane, faces=pane.faces[:])
        print(f"masked: {child} is a {len(hull)}-sided pane over {len(chosen)} plate faces, "
              f"facing {tuple(round(v, 2) for v in normal)}; the head is left whole")
        return bm, pane

    def take_contained(bm, child):
        if child.upper().endswith("WINSH"):
            own = [k for k, m in covers.items() if m == [child]]
            if own:
                print(f"glass: {child} is the generated model's own piece {own}; "
                      f"no pane, and the head is left whole")
                return bm, bmesh.new()
        if visor_mask and child.upper().endswith("WINSH"):
            return take_masked(bm, child)
        lo_, hi_ = part_box(child)
        pad = (hi_ - lo_) * CONTAINED_MARGIN
        lo_, hi_ = lo_ - pad, hi_ + pad
        facing = Vector((0, 0, 0))
        for a, b, c in original[child]:
            a, b, c = (archive_to_blender(v) for v in (a, b, c))
            facing += (b - a).cross(c - a)
        facing.normalize()
        # The winding of the archive's faces is not known, so the facing's sign
        # is taken from the child's offset from the parent's centre, **along
        # the facing's own main axis**. The whole offset will not do: the
        # Commando's windscreen faces forward and down, and sits above the
        # head's centre by more than it sits in front of it.
        parent_centre = sum(part_box(parts_parent(child)), Vector()) / 2
        main = max(range(3), key=lambda i: abs(facing[i]))
        if facing[main] * ((lo_ + hi_) / 2 - parent_centre)[main] < 0:
            facing = -facing
        bm.faces.index_update()
        keep, taken = bm.copy(), bm.copy()
        chosen = set()
        for face in bm.faces:
            c = face.calc_center_median()
            if all(lo_[i] <= c[i] <= hi_[i] for i in range(3)) and face.normal.dot(facing) > CONTAINED_FACING:
                chosen.add(face.index)
        for target, drop_chosen in ((keep, True), (taken, False)):
            target.faces.index_update()
            doomed = [f for f in target.faces if (f.index in chosen) == drop_chosen]
            bmesh.ops.delete(target, geom=doomed, context="FACES")
        print(f"contained: {child} takes {len(chosen)} faces facing {tuple(round(v, 2) for v in facing)}")
        return keep, taken

    def parts_parent(name):
        return next(p for p in parts if parts[p]["node"] == next(
            a for a in ancestors(name) if any(parts[q]["node"] == a for q in parts)))

    # Step 4's other way about: a parent enclosed by a child in the same
    # generated part, and covered by another generated part too, is that
    # other part's.
    def enclosed_share(inner, outer):
        ilo, ihi = part_box(inner)
        olo_, ohi_ = part_box(outer)
        share = 1.0
        for axis in range(3):
            span = max(ihi[axis] - ilo[axis], 1e-6)
            share *= max(0.0, min(ihi[axis], ohi_[axis]) - max(ilo[axis], olo_[axis])) / span
        return share

    for o in generated:
        members = covers[o.name]
        for parent in list(members):
            elsewhere = [k for k, m in covers.items() if k != o.name and parent in m]
            if not elsewhere:
                continue
            for child in members:
                if child != parent and parts_parent(child) == parent \
                        and enclosed_share(parent, child) >= ENCLOSED:
                    members.remove(parent)
                    print(f"enclosed: {parent} lies {enclosed_share(parent, child):.0%} inside "
                          f"{child}'s box; {o.name} leaves it to {elsewhere}")
                    break

    for o in generated:
        members = covers[o.name]
        if not members:
            print(f"warning: {o.name} covers no original part and is dropped")
            continue
        print(f"split: {o.name} ({len(o.data.polygons)} faces) among {members}")
        split(bm_of(o), members)

    # Symmetry: generation draws the two legs separately, and the Commando's
    # came out up to 9 units apart at the hip joint (99th percentile; the
    # median was 0.3). One side is kept and reflected onto the other, legs
    # whole and the part they hang from by halves. Arms and torso are left
    # alone: weapons make them asymmetric on purpose.
    mirror_pairs = []
    if pairs and plane_x is not None and mirror_from != "none":
        mirror_pairs = [(a, b) if mirror_from == "left" else (b, a) for a, b in pairs]
        for source, target_part in mirror_pairs:
            if source in pieces:
                pieces[target_part] = [mirrored(b, plane_x) for b in pieces[source]]
        roots = {a for a, b in pairs if not any(parts_parent(a) == x for pair in pairs for x in pair)}
        for trunk in {parts_parent(r) for r in roots}:
            if trunk in pieces:
                pieces[trunk] = [symmetrised(b, plane_x, mirror_from == "left") for b in pieces[trunk]]
                print(f"symmetry: {trunk} rebuilt from its {mirror_from} half; "
                      f"{', '.join(t for _, t in mirror_pairs)} mirrored")

    # Assemble: one high and one low object per original part.
    high = bpy.data.collections.new("high")
    low = bpy.data.collections.new("low")
    rig = bpy.data.collections.new("rig")
    for c in (high, low, rig):
        bpy.context.scene.collection.children.link(c)
    for o in generated:
        bpy.data.objects.remove(o)

    # Positions are set as plain parent-relative offsets rather than by reading
    # `matrix_world` back: an object's world matrix is not evaluated until the
    # view layer updates, so reading it here returns the identity, and the
    # first version of this script exported every node at the origin. The
    # original's nodes carry no rotation at rest, so an offset is the whole
    # transform.
    # **Hinges move to the generated model's own joints** (owner's decision,
    # 2026-09-26). Where a part was cut from its parent, its node's pivot goes
    # onto the cut plane, since a hinge turning within the cut face opens the
    # smallest gap, and across the plane to the centre of the cut section. The
    # walk data still supplies the angles; only where the hinges sit changes.
    # A move longer than PIVOT_REACH is refused and the original kept.
    # A found disc overrides that: the hinge is the disc's centre.
    moved = {}
    for child, (axis, position, section, disc) in joints.items():
        key = parts[child]["node"]
        authored = archive_to_blender(nodes[key]["pivot"])
        if disc is not None:
            snapped = disc[0].copy()
        else:
            snapped = section.copy() if section is not None else authored.copy()
            snapped[axis] = position
        shift = (snapped - authored).length
        if shift > PIVOT_REACH:
            print(f"pivot: {child} would move {shift:.0f}, over {PIVOT_REACH}; kept")
            continue
        moved[key] = snapped
        print(f"pivot: {child} node {nodes[key]['authored_key']} moved {shift:.0f} "
              f"from {tuple(round(v) for v in authored)} to {tuple(round(v) for v in snapped)} (blender axes)")
    # A mirrored part's hinge is its source's, reflected.
    for source, target_part in mirror_pairs:
        source_key, target_key = parts[source]["node"], parts[target_part]["node"]
        moved.pop(target_key, None)
        if source_key in moved:
            m = moved[source_key].copy()
            m.x = 2 * plane_x - m.x
            moved[target_key] = m

    def pivot(key):
        if key in moved:
            return moved[key]
        node = nodes.get(key)
        return archive_to_blender(node["pivot"]) if node and node["pivot"] else Vector()

    empties = {}
    for key, node in nodes.items():
        empty = bpy.data.objects.new(f"node_{node['authored_key']}", None)
        empty.empty_display_size = 20
        empty["node_key"] = key
        empty["parts"] = ",".join(node["parts"])
        empty["animated"] = json.dumps(node["animated"])
        if key in moved and node["pivot"]:
            empty["original_pivot"] = json.dumps(node["pivot"])
        rig.objects.link(empty)
        empties[key] = empty
    for key, node in nodes.items():
        empty = empties[key]
        if node["parent"] in empties:
            empty.parent = empties[node["parent"]]
            empty.location = pivot(key) - pivot(node["parent"])
        else:
            empty.location = pivot(key)

    def place_decal(name, verts):
        """Lay an insignia plate on the new surface it belongs to.

        The plate keeps the original's size. Its host is the part its node
        hangs off. Around the original position, within DECAL_SLIDE, rays are
        fired at the host's full-detail surface across the plate's footprint,
        and the position whose outermost hits fit a plane best wins: the
        flattest patch, so the plate does not straddle a step in the armour
        (the Commando's original spot crosses the edge of a raised panel).
        The plate is set on that plane, then lifted just clear of the reduced
        surface under it, which the plane fitted to the full detail can leave
        poking through."""
        import numpy as np

        host = parts_parent(name)
        if host not in pieces:
            print(f"decal: {name} has no host geometry; left where the original had it")
            return
        lo_ = Vector([min(v[i] for v in verts) for i in range(3)])
        hi_ = Vector([max(v[i] for v in verts) for i in range(3)])
        thin = min(range(3), key=lambda i: hi_[i] - lo_[i])
        u, w = [i for i in range(3) if i != thin]
        host_lo, host_hi = part_box(host)
        middle = (lo_[thin] + hi_[thin]) / 2
        sign = 1 if middle > (host_lo[thin] + host_hi[thin]) / 2 else -1
        trees = [BVHTree.FromBMesh(b) for b in pieces[host]]
        direction = Vector()
        direction[thin] = -sign

        def fit(du, dw):
            hits = []
            for i in range(DECAL_RAYS):
                for j in range(DECAL_RAYS):
                    origin = Vector()
                    origin[u] = lo_[u] + du + (hi_[u] - lo_[u]) * i / (DECAL_RAYS - 1)
                    origin[w] = lo_[w] + dw + (hi_[w] - lo_[w]) * j / (DECAL_RAYS - 1)
                    origin[thin] = middle + sign * 1000
                    found = [f for f in (t.ray_cast(origin, direction) for t in trees) if f[0] is not None]
                    if not found:
                        return None  # the plate would hang off the part's edge
                    hits.append((origin[u], origin[w], min(found, key=lambda f: f[3])[0][thin]))
            hits = np.array(hits)
            outer = (sign * hits[:, 2]).max() * sign
            if (np.abs(hits[:, 2] - outer) >= DECAL_DEPTH).any():
                return None  # part of the plate would sit over a recess
            design = np.c_[np.ones(len(hits)), hits[:, 0], hits[:, 1]]
            coef, residual = np.linalg.lstsq(design, hits[:, 2], rcond=None)[:2]
            rms = math.sqrt(residual[0] / len(hits)) if len(residual) else 0.0
            return rms, coef

        best = None
        steps = range(-int(DECAL_SLIDE), int(DECAL_SLIDE) + 1, int(DECAL_SLIDE_STEP))
        for du in steps:
            for dw in steps:
                result = fit(du, dw)
                if result is None:
                    continue
                key = (round(result[0], 1), math.hypot(du, dw))
                if best is None or key < best[0]:
                    best = (key, du, dw, result[1])
        if best is None:
            print(f"decal: {name} found no flat patch within {DECAL_SLIDE:.0f}; left where the original had it")
            return
        (rms, _), du, dw, (a, b, c) = best
        for v in verts:
            v[u] += du
            v[w] += dw
            v[thin] = a + b * v[u] + c * v[w]

        # Clear the reduced surface under the plate.
        reduced = bpy.data.objects[host].data
        offset = pivot(parts[host]["node"])
        lift = 0.0
        plo = [min(v[i] for v in verts) for i in range(3)]
        phi = [max(v[i] for v in verts) for i in range(3)]
        for vertex in reduced.vertices:
            p = vertex.co + offset
            if plo[u] <= p[u] <= phi[u] and plo[w] <= p[w] <= phi[w]:
                lift = max(lift, sign * (p[thin] - (a + b * p[u] + c * p[w])))
        for v in verts:
            v[thin] += sign * (lift + DECAL_OFFSET)
        print(f"decal: {name} on {host}, slid ({du:+d}, {dw:+d}) to a patch flat to {rms:.1f} rms, "
              f"lifted {lift:.1f} clear of the reduced surface")

    def is_glass(name):
        return glass_unreduced and name.upper().endswith("WINSH")

    total_high = sum(len(b.faces) for name, bms in pieces.items() if not is_glass(name) for b in bms)
    kept_whole = sum(len(b.faces) for name, bms in pieces.items() if is_glass(name) for b in bms)
    ratio = min(1.0, (target - kept_whole) / max(total_high, 1))
    summary = []
    for name in parts:
        if name in decals:
            continue  # placed once the reduced surfaces they sit on exist
        elif name in pieces:
            merged = bmesh.new()
            for piece in pieces[name]:
                scratch = bpy.data.meshes.new("scratch")
                piece.to_mesh(scratch)
                merged.from_mesh(scratch)
                bpy.data.meshes.remove(scratch)
            bmesh.ops.triangulate(merged, faces=merged.faces[:])
            mesh = bpy.data.meshes.new(name + "_high")
            merged.to_mesh(mesh)
            sources = [("high", mesh)]
        else:
            print(f"warning: {name} received no geometry")
            continue
        node_empty = empties[parts[name]["node"]]
        for kind, mesh in sources:
            # Vertices in the node's own frame, so the part turns about the
            # node's origin and the exported mesh needs no offset of its own.
            mesh.transform(Matrix.Translation(-pivot(parts[name]["node"])))
            obj = bpy.data.objects.new(mesh.name, mesh)
            (high if kind == "high" else low).objects.link(obj)
            obj.parent = node_empty
            if kind == "high":
                reduced = obj.copy()
                reduced.data = mesh.copy()
                reduced.data.name = name
                reduced.name = name
                low.objects.link(reduced)
                bpy.context.view_layer.update()
                modifier = reduced.modifiers.new("reduce", "DECIMATE")
                modifier.ratio = (ratio if len(mesh.polygons) > REDUCE_ABOVE and not is_glass(name)
                                  else 1.0)
                bpy.context.view_layer.objects.active = reduced
                with bpy.context.temp_override(object=reduced, active_object=reduced):
                    bpy.ops.object.modifier_apply(modifier="reduce")
                bm = bmesh.new()
                bm.from_mesh(reduced.data)
                open_edges = sum(1 for e in bm.edges if e.is_boundary)
                bm.free()
                summary.append((name, len(mesh.polygons), len(reduced.data.polygons), open_edges))
    for name in decals:
        if name not in parts:
            continue
        verts, faces = [], []
        for triangle in original[name]:
            faces.append(tuple(range(len(verts), len(verts) + 3)))
            verts.extend(archive_to_blender(v) for v in triangle)
        place_decal(name, verts)
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(verts, [], faces)
        mesh.transform(Matrix.Translation(-pivot(parts[name]["node"])))
        obj = bpy.data.objects.new(name, mesh)
        low.objects.link(obj)
        obj.parent = empties[parts[name]["node"]]

    for name, h, l, open_edges in summary:
        print(f"part: {name:10s} high {h:7d}  low {l:6d}  open edges {open_edges}")
    print(f"low total {sum(s[2] for s in summary)} triangles (target {target})")

    bpy.ops.wm.save_as_mainfile(filepath=str(out / "fitted.blend"))
    bpy.ops.object.select_all(action="DESELECT")
    for o in list(low.objects) + list(rig.objects):
        o.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(out / "fitted.glb"), use_selection=True,
                              export_extras=True)
    print("wrote", out / "fitted.blend", "and", out / "fitted.glb")


main()
