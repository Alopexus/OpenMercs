"""The terrain sheets' detail pass (stream W, task W3s:
docs/PLAN_ENHANCED_WORLD_AND_VR.md, *W3*; docs/world-assets/sheets.md).

    blender -b --factory-startup --python tools/remake/world_sheet_detail.py -- \
        <sheets.json> <exports folder> <families.csv> <new output folder> [--only <poly>,...]
        [--markers <markers.json>,...]

    mercs-remake world-sheet-check <MW2.PRJ> <scene> <output folder>/packages --csv <file>
        [--markers <markers.json>]

A recipe's `style` is `cliff` (the default: W3s's canyon walls and hill) or
`ground` (L8: a sheet a Mech walks on, lut4scn1's valley; see the section
"the ground style" below and docs/world-assets/lut4-valley.md). A ground
recipe reads the markers files `world-sheet-check --markers` writes, one per
scene that places the sheet, and keeps its carve clear of every marker and
spawn in them. L9a (the geometric rollout, docs/world-assets/geometric-rollout.md)
adds to the ground style, each absent from L8's recipe and markers files, so
lut4's packages come out as they did: the structures standing on a sheet
(the markers files' `structures_model`; `structure_clear`, with a finer mesh
round them), images kept as the original's plane (`keep_images`,
`keep_clear`: a road painted on a sheet), a block's `build_scale` (carved as
every scene places it), and `floor_levels` with every triangle a floor
crosses held as the original's (a sheet authored partly under the floor, or
placed lower in another scene).

L11 (the space station's ice, spa1-3; geometric-rollout.md, section L11)
adds per-sheet fields, each absent from every earlier recipe, so their
packages come out as they did (checked byte for byte on gra1 and mou1):
`marker_scenes` and `structure_scenes` (the scenes whose markers, spawns and
structures stand on the sheet, where sheets stack: spa3's cave lies under the
deck), `keep_under` (remade sheets standing on this one keep its carve clear
as structures do, distance taken in space), `room_with` (another sheet's
surface bounds the room behind each face, so two carves toward each other
never meet), `keep_facing` (no remade face turns past the horizontal from its
original's: W15's RULE 55 stands an actor only on an upward face),
`carve_scale` (0: refined, not carved), and `floor_line_touch` (a floor
line held on both sides: the triangles reaching into its band, and nothing
under a level carved up across it). A neighbour's model frame is taken to
this sheet's by an `offset`.

L11b (the owner's Q11 of stage 10: a narrow unfilled face near spa3's start)
adds `keep_seams`, absent from every earlier recipe: the neighbours whose
open edges rest on this sheet's surface inside its border (spa3's cave walls'
foot across its floor's ramp, the ramp's side against the walls). Each such
seam keeps the original's surface under it and the carve comes in over
`border_falloff` from it, as from the border, so a neighbour's pinned border
keeps meeting this sheet; carved away under it, the seam opened by 1.57 m.
The held corners' positions go into remake.json (`stats.seam_held_positions`)
for the level-of-detail builder, which pins them as well.

terrain-3 (round twenty-four, batch 2) adds `floor_split_up`, absent from
every earlier recipe: the refinement's midpoint of an edge between two floor
levels is raised to the upper level. TLAMTNWA's apron lies between two floor
levels a centimetre apart (its model's y = 0 and a corner at -0.01, the floor
of the scenes, which place it 1 cm up): an edge split between them took a
midpoint half a centimetre up, inside the check's floor band, and
`world-sheet-check` counted the pieces' edges from it as floor border up to
27 m from the original's (an apron face split along its edge with the rising
face beside it; a vertical fin's foot). Raised, the floor meets the remade
apron where it met the original's, at the low corner and along the edges
between low corners; the surface moves under a centimetre.

The exports are what `mercs-remake world-export` writes (one world block per
.glb, archive units under a root scaled 0.01; `docs/world-assets/export.md`).
The recipes (`tools/remake/world_detail/sheets.json`) list the sheets and how
each is carved. The families table is stream T's
(`crates/mercs-texgen/data/families.csv`), keyed by pixel key.

For every sheet in the recipes, in one Blender process:

1. Import the export. Keep the original's objects as `orig.*`, for the
   review renders.
2. Copy the drawn blocks, weld them and join each archive face back from its
   triangles (W3's helpers, `world_structure_detail.py`), with the weld's
   area guard and the two-sided faces set aside and restored.
3. Name every material slot by its image's **pixel key**, the original image
   as placeholder albedo (W3's `remade_material`).
4. **The border.** Every open edge, and every edge lying on the floor (both
   ends at the model's `y = 0`), is the sheet's border: where it meets the
   floor, or a neighbouring sheet, or nothing. Its vertices are pinned. A
   pinned vertex never moves, and an edge on the border is only ever split at
   its midpoint, so the remade border is the original's polyline. G2's mask
   holds the floor's relief at exactly zero over every sheet's footprint
   (`mercs_terrain::MaskRules::V1`, `sheet_clearance` 0), so the original's
   border is where the floor's relief meets it, at any strength and in every
   scene that places the sheet. `mercs-remake world-sheet-check` proves it.
5. **Refine.** Split every edge longer than `refine.edge`, or rising more than
   `refine.rise`, at its midpoint, and triangulate, until none is; the mesh
   stays conforming, and each piece keeps its archive face and its texture
   mapping.
6. **Carve.** Each vertex moves straight back along the original surface's
   normal, never out, by `w × (strata + gullies + bulk + rough)`: horizontal
   beds with soft ones recessed, near-vertical erosion channels deepening
   toward the top, broad recesses, and fine unevenness. The weight `w` rises from zero at the border
   over `border_falloff` metres. A carve is held to under half the room
   behind the face (a ray back into the original). The noise is an integer
   hash and value noise, seeded from the recipe's `seed` text, so a run
   rebuilds the same mesh.
7. Package it: `packages/<poly>-<first 16 digits of the geometry key>/` with
   `model.glb` (y-up, archive units under a root scaled 0.01, normals and UVs,
   materials named by pixel key, **no images**) and `remake.json`, which
   records what the sheet's collision would be under the relief rule (W5): its
   own remade triangles. With the rule off it stays the original's.
8. Save `blend/<poly>.blend`, the original and the remake, one collection
   each, with the placeholder images packed. `world_sheet_review.py` renders
   them over the floor's relief.

Blender exits 0 when a script raises, so this prints a closing line,
`world_sheet_detail: N sheets, all built`, and leaves through os._exit(1) on
any failure. Check the exit status and grep for Traceback.
"""
import hashlib
import json
import math
import os
import sys
import traceback
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
import world_structure_detail as w3  # noqa: E402  (W3's import, weld and material helpers)

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(line_buffering=True)

REMAKE_FORMAT = w3.REMAKE_FORMAT
REMAKE_VERSION = 1
UNIT_SCALE = w3.UNIT_SCALE
M = w3.M
# A vertex this close to the model's y = 0 (archive units) is on the floor.
FLOOR_EPS = 0.5
# Border samples for the weight's distance, every this many archive units.
BORDER_SAMPLE = 1.0 * M
# The most refinement rounds: each halves the longest edge.
MAX_ROUNDS = 16
# L11b: a neighbour's open edge this close to a sheet's original surface
# rests on it (archive units: spa3's cave floor's ramp sides lie 0.9 units
# off its walls' faces in the archive), sampled every SEAM_STEP.
SEAM_TOL = 0.02 * M
SEAM_STEP = 0.25 * M


def log(*a):
    print(*a, flush=True)


# --- the noise --------------------------------------------------------------
#
# An integer hash (the SplitMix64 finaliser) on a lattice, value noise with
# the quintic fade, in numpy's wrapping uint64. No platform maths beyond
# + - * /, so a rerun on another machine carves the same mesh.

MASK64 = (1 << 64) - 1
C_MIX1 = np.uint64(0xBF58476D1CE4E5B9)
C_MIX2 = np.uint64(0x94D049BB133111EB)
C_X = np.uint64(0x9E3779B97F4A7C15)
C_Y = np.uint64(0xC2B2AE3D27D4EB4F)
C_Z = np.uint64(0x165667B19E3779F9)


def seed_of(text, salt):
    return int.from_bytes(hashlib.sha256(f"{text}\0{salt}".encode()).digest()[:8], "little")


def mix(z):
    z = (z ^ (z >> np.uint64(30))) * C_MIX1
    z = (z ^ (z >> np.uint64(27))) * C_MIX2
    return z ^ (z >> np.uint64(31))


def lattice(seed, ix, iy, iz):
    """A value in [0, 1) per lattice point."""
    h = np.full(ix.shape, np.uint64(seed), dtype=np.uint64)
    h = mix(h ^ (ix.astype(np.int64).view(np.uint64) * C_X))
    h = mix(h ^ (iy.astype(np.int64).view(np.uint64) * C_Y))
    h = mix(h ^ (iz.astype(np.int64).view(np.uint64) * C_Z))
    return (h >> np.uint64(11)).astype(np.float64) / float(1 << 53)


def fade(t):
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0)


def value_noise(seed, x, y, z):
    """Value noise in [0, 1) at arrays of points, one lattice cell per unit."""
    fx, fy, fz = np.floor(x), np.floor(y), np.floor(z)
    ix, iy, iz = fx.astype(np.int64), fy.astype(np.int64), fz.astype(np.int64)
    u, v, w = fade(x - fx), fade(y - fy), fade(z - fz)
    out = np.zeros_like(x)
    for dx in (0, 1):
        wx = u if dx else 1.0 - u
        for dy in (0, 1):
            wy = v if dy else 1.0 - v
            for dz in (0, 1):
                wz = w if dz else 1.0 - w
                out += wx * wy * wz * lattice(seed, ix + dx, iy + dy, iz + dz)
    return out


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def unit(seed, k):
    """A value in [0, 1) for an integer k."""
    return float(lattice(seed, np.array([k]), np.array([0]), np.array([0]))[0])


# --- the carve --------------------------------------------------------------

def strata_depth(recipe, p, s_seed):
    """Horizontal beds: a share of them soft and recessed, blended over
    `edge` metres at each bed's boundary. `p` in metres, Blender axes."""
    st = recipe["strata"]
    dip = st.get("dip", [0.0, 0.0])
    s = p[:, 2] + dip[0] * p[:, 0] + dip[1] * p[:, 1]
    # Beds from a fixed origin, so every sheet that shares the seed shares
    # its beds, wherever its own vertices lie.
    lo, hi = float(s.min()) - 100.0, float(s.max()) + 100.0
    origin = -2000.0
    edges = [origin]
    depths = []
    k = 0
    while edges[-1] < hi:
        thick = st["base"] + st["spread"] * unit(s_seed, 3 * k)
        soft = unit(s_seed, 3 * k + 1) < st["soft_share"]
        amount = unit(s_seed, 3 * k + 2)
        depths.append(st["depth"] * (0.5 + 0.5 * amount) if soft else st["depth"] * 0.12 * amount)
        edges.append(edges[-1] + thick)
        k += 1
    edges = np.array(edges)
    depths = np.array(depths + [0.0])
    assert lo > origin
    band = np.clip(np.searchsorted(edges, s, side="right") - 1, 0, len(depths) - 2)
    e0, e1 = edges[band], edges[band + 1]
    d = depths[band].copy()
    half = st["edge"] / 2.0
    below = (s - e0) < half
    above = (e1 - s) < half
    prev = depths[np.maximum(band - 1, 0)]
    nxt = depths[band + 1]
    t_lo = smoothstep(0.0, 1.0, (s - e0) / st["edge"] + 0.5)
    t_hi = smoothstep(0.0, 1.0, (s - e1) / st["edge"] + 0.5)
    d = np.where(below, prev + (d - prev) * t_lo, d)
    d = np.where(above & ~below, d + (nxt - d) * t_hi, d)
    return d


def gully_depth(recipe, p, g_seed, height):
    g = recipe["gullies"]
    a = g["across"]
    st = g["stretch"]
    n1 = value_noise(g_seed, p[:, 0] / a, p[:, 1] / a, p[:, 2] / (a * st))
    n2 = value_noise(g_seed + 1, 2 * p[:, 0] / a, 2 * p[:, 1] / a, 2 * p[:, 2] / (a * st))
    n = 0.65 * n1 + 0.35 * n2
    channel = smoothstep(0.45, 0.75, n)
    gain = 1.0 - g["top_gain"] + g["top_gain"] * np.clip(p[:, 2] / max(height, 1.0), 0.0, 1.0)
    return g["depth"] * channel * gain


def bulk_depth(recipe, p, b_seed):
    """Broad recesses: the wall's large-scale unevenness, so a face of the
    original no longer reads as one plane."""
    b = recipe.get("bulk")
    if not b:
        return np.zeros(len(p))
    a = b["across"]
    n = value_noise(b_seed, p[:, 0] / a, p[:, 1] / a, p[:, 2] / (a * b.get("stretch", 1.0)))
    return b["depth"] * smoothstep(0.25, 0.85, n)


def rough_depth(recipe, p, r_seed):
    r = recipe["rough"]
    a = r["across"]
    n1 = value_noise(r_seed, p[:, 0] / a, p[:, 1] / a, p[:, 2] / a)
    n2 = value_noise(r_seed + 1, 2 * p[:, 0] / a, 2 * p[:, 1] / a, 2 * p[:, 2] / a)
    return r["depth"] * (n1 + 0.5 * n2) / 1.5


# --- the border -------------------------------------------------------------

# L9a: the heights (archive units, as carved) at which some placement's floor
# meets the sheet: always the model's y = 0, and a ground recipe's
# `floor_levels` besides (gra2scn1 places TL1GRAVB 10 m lower than gra4scn1,
# so its floor crosses the crags 10 m up). Set per sheet by `carve_ground`.
FLOOR_LEVELS = [0.0]


def on_floor(v):
    return any(abs(v.co.z - level) <= FLOOR_EPS for level in FLOOR_LEVELS)


def floor_line_vertices(bm, touching=False):
    """L9a: the corners of every triangle that crosses a floor level (a sheet
    authored partly under the floor, tra1's dunes; a placement that sinks the
    sheet, gra2's): the floor meets the sheet along a line through these
    triangles, not along an edge, so they keep the original's surface
    exactly (pinned, like the border) and the line stays where it was. A
    sheet that crosses no level (every W3s and L8 sheet) has none.

    L11: with `touching` (a ground recipe's `floor_line_touch`), every
    triangle reaching into the floor band as well: a refined piece that
    crosses the level by less than the band on one side (spa3's slab, whose
    floor crosses its sloping underside 95.11 m up the model) carries the
    line too, and left free it moved the line by a centimetre."""
    out = set()
    for f in bm.faces:
        zs = [v.co.z for v in f.verts]
        for level in FLOOR_LEVELS:
            if touching:
                crosses = min(zs) < level + FLOOR_EPS and max(zs) > level - FLOOR_EPS
            else:
                crosses = min(zs) < level - FLOOR_EPS and max(zs) > level + FLOOR_EPS
            if crosses:
                out.update(v.index for v in f.verts)
    return sorted(out)


def open_edge_segments(tris):
    """L11b: the open edges of a triangle soup ((N, 3, 3), this sheet's
    frame): an edge one triangle uses, corners welded by exact position, in
    the triangles' order."""
    ids = {}
    corner = np.empty(tris.shape[:2], dtype=np.int64)
    for i in range(len(tris)):
        for j in range(3):
            corner[i, j] = ids.setdefault(tuple(tris[i, j]), len(ids))
    points = np.array(list(ids.keys()), dtype=np.float64)
    count = {}
    for a, b, c in corner:
        if len({a, b, c}) < 3:
            continue
        for e in ((a, b), (b, c), (c, a)):
            key = (min(e), max(e))
            count[key] = count.get(key, 0) + 1
    return np.array([[points[a], points[b]] for (a, b), n in count.items() if n == 1]).reshape(-1, 2, 3)


def seam_vertices(bm, tree, parts, edges):
    """L11b: the seams a sheet keeps (`keep_seams`): every open edge of the
    neighbours `parts` (triangle soups in this sheet's frame), sampled every
    SEAM_STEP, where it lies within SEAM_TOL of this sheet's original surface
    (`tree`) and not on this sheet's own border (`edges`, pinned already).
    Returns the corners of every refined triangle within half a step of a
    seam sample (sorted), the samples (for the border's falloff) and the
    seams' length in metres."""
    segs = np.concatenate([open_edge_segments(t) for t in parts])
    pts = []
    for a, b in segs:
        n = max(1, int(math.ceil(np.linalg.norm(b - a) / SEAM_STEP)))
        pts.append(a + (b - a) * np.linspace(0.0, 1.0, n + 1)[:, None])
    pts = np.concatenate(pts) if pts else np.zeros((0, 3))
    on = np.array([tree.find_nearest(Vector(p), SEAM_TOL)[0] is not None for p in pts], dtype=bool)
    pts = pts[on]
    if len(pts) and edges:
        ba = np.array([tuple(e.verts[0].co) for e in edges], dtype=np.float64)
        ab = np.array([tuple(e.verts[1].co) for e in edges], dtype=np.float64) - ba
        ll = np.maximum(np.einsum("ij,ij->i", ab, ab), 1e-12)
        near = np.zeros(len(pts), dtype=np.float64)
        for k, p in enumerate(pts):
            t = np.clip(np.einsum("ij,ij->i", p - ba, ab) / ll, 0.0, 1.0)
            near[k] = np.linalg.norm(p - (ba + ab * t[:, None]), axis=1).min()
        pts = pts[near > SEAM_TOL]
    bm.faces.ensure_lookup_table()
    refined = BVHTree.FromBMesh(bm)
    held = set()
    for p in pts:
        for hit in refined.find_nearest_range(Vector(p), 0.5 * SEAM_STEP + SEAM_TOL):
            held.update(v.index for v in bm.faces[hit[2]].verts)
    return sorted(held), [Vector(p) for p in pts], len(pts) * SEAM_STEP / M


def export_triangles(exports, poly):
    """L11: an export's drawn triangles in Blender's axes (x, -z, y), archive
    units (the mesh data under the root's 0.01), read from the .glb itself so
    the scene is not touched: `room_with` and `keep_under` read neighbouring
    sheets in this sheet's model frame."""
    import struct
    path = w3.find_export(exports, poly)
    raw = path.read_bytes()
    size = struct.unpack_from("<I", raw, 12)[0]
    doc = json.loads(raw[20:20 + size])
    blob = raw[28 + size:]
    comp = {5121: "<u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}

    def array(i):
        a = doc["accessors"][i]
        view = doc["bufferViews"][a["bufferView"]]
        dt = np.dtype(comp[a["componentType"]])
        w = width[a["type"]]
        return np.ndarray((a["count"], w), dtype=dt, buffer=blob,
                          offset=view.get("byteOffset", 0) + a.get("byteOffset", 0),
                          strides=(view.get("byteStride", dt.itemsize * w), dt.itemsize)).astype(np.float64)

    out = []
    for node in doc["nodes"]:
        if "mesh" not in node or not (node.get("extras") or {}).get("drawn"):
            continue
        if any(k in node for k in ("matrix", "translation", "rotation", "scale")):
            raise ValueError(f"{poly}: a drawn node with its own transform")
        for prim in doc["meshes"][node["mesh"]]["primitives"]:
            pos = array(prim["attributes"]["POSITION"])
            idx = array(prim["indices"]).astype(np.int64).reshape(-1) if "indices" in prim \
                else np.arange(len(pos))
            out.append(pos[idx].reshape(-1, 3, 3))
    t = np.concatenate(out)
    return np.stack([t[..., 0], -t[..., 2], t[..., 1]], axis=-1)


def plan_samples(tris, step):
    """L11: points every `step` (archive units) on the ground plane covering
    the triangles' plan footprint, with their corners and edges."""
    a, b, c = tris[:, 0, :2], tris[:, 1, :2], tris[:, 2, :2]
    out = []
    for p, q, r in zip(a, b, c):
        lo = np.floor(np.minimum(np.minimum(p, q), r) / step) * step
        hi = np.maximum(np.maximum(p, q), r)
        xs = np.arange(lo[0], hi[0] + step, step)
        ys = np.arange(lo[1], hi[1] + step, step)
        g = np.stack(np.meshgrid(xs, ys), axis=-1).reshape(-1, 2)
        den = (q[1] - r[1]) * (p[0] - r[0]) + (r[0] - q[0]) * (p[1] - r[1])
        if abs(den) > 1e-9:
            l1 = ((q[1] - r[1]) * (g[:, 0] - r[0]) + (r[0] - q[0]) * (g[:, 1] - r[1])) / den
            l2 = ((r[1] - p[1]) * (g[:, 0] - r[0]) + (p[0] - r[0]) * (g[:, 1] - r[1])) / den
            out.append(g[(l1 >= 0) & (l2 >= 0) & (l1 + l2 <= 1)])
        for e0, e1 in ((p, q), (q, r), (r, p)):
            n = max(int(np.ceil(np.linalg.norm(e1 - e0) / step)), 1)
            t = np.linspace(0.0, 1.0, n + 1)[:, None]
            out.append(e0 + (e1 - e0) * t)
    return np.unique(np.round(np.concatenate(out), 3), axis=0)


def border_edges(bm):
    """The sheet's border: every open edge, and every edge on the floor."""
    return [e for e in bm.edges
            if len(e.link_faces) == 1 or (on_floor(e.verts[0]) and on_floor(e.verts[1]))]


def border_samples(edges):
    out = []
    for e in edges:
        a, b = e.verts[0].co, e.verts[1].co
        n = max(1, int(math.ceil((b - a).length / BORDER_SAMPLE)))
        for i in range(n + 1):
            out.append(a.lerp(b, i / n))
    return out


# --- refinement -------------------------------------------------------------

def too_long(e, ref):
    """Whether an edge is to be split. Lengths grow with height above
    `ref["near"]` (archive units), by one more of themselves per `ref["over"]`:
    a Mech sees the foot of a wall from close by and its top from far off.
    An edge only on faces lying on the floor (a closed sheet's underside,
    never seen) is never split for itself. A ground sheet's recipe (L8)
    hands `limit_of` instead, which sets the limits by the original face's
    slope and the distance from the play (`ground_limit`)."""
    a, b = e.verts[0], e.verts[1]
    if e.link_faces and all(all(on_floor(v) for v in f.verts) for f in e.link_faces):
        return False
    if "limit_of" in ref:
        return (b.co - a.co).length > ref["limit_of"](e)
    low = min(a.co.z, b.co.z)
    grow = 1.0 + max(0.0, low - ref["near"]) / ref["over"]
    d = b.co - a.co
    return d.length > ref["edge"] * grow or abs(d.z) > ref["rise"] * grow


def is_flat(vs, i):
    """Whether corner `i` of a polygon lies on the line of its neighbours."""
    v = vs[i].co
    a = vs[i - 1].co - v
    b = vs[(i + 1) % len(vs)].co - v
    return a.cross(b).length <= 1e-7 * a.length * b.length


def on_line(vs, i, j):
    """Whether corner `j` lies on the line through flat corner `i`."""
    v = vs[i].co
    a = vs[i - 1].co - v
    x = vs[j].co - v
    return a.cross(x).length <= 1e-7 * a.length * x.length


def triangulate_split(face):
    """Triangulate a convex polygon left by midpoint splits.

    A general triangulator may join the two ends of a split edge across the
    midpoint between them, which leaves a degenerate triangle on the line and
    the long edge back where it was (the first trial looped on 38 edges for
    ever). So a corner lying on its neighbours' line (a midpoint) is joined
    first, to the nearest corner off that line; a polygon with no such corner
    takes its shortest diagonal. Every piece of a triangle is convex, so any
    diagonal lies inside it. `face_split` keeps the face's layers and its
    corners' UVs."""
    queue = [face]
    while queue:
        f = queue.pop()
        vs = list(f.verts)
        n = len(vs)
        if n == 3:
            continue
        flats = [i for i in range(n) if is_flat(vs, i)]
        best = None
        for i in (flats[:1] if flats else range(n)):
            for j in range(n):
                if j in (i, (i - 1) % n, (i + 1) % n):
                    continue
                if flats and on_line(vs, i, j):
                    continue
                if flats == [] and j < i:
                    continue
                length = (vs[i].co - vs[j].co).length
                if best is None or length < best[0]:
                    best = (length, i, j)
        if best is None:
            raise ValueError(f"no diagonal for a polygon of {n} corners")
        new, _ = bmesh.utils.face_split(f, vs[best[1]], vs[best[2]])
        queue += [f, new]


def refine(bm, ref):
    """Split every edge longer than `ref["edge"]` or rising more than
    `ref["rise"]` (archive units; see `too_long`) at its midpoint, and triangulate, until none is. Mesh order
    throughout: a set of mesh elements iterates by address (W3's finding)."""
    bmesh.ops.triangulate(bm, faces=bm.faces[:], quad_method="BEAUTY", ngon_method="BEAUTY")
    rounds = 0
    before = set(bm.verts) if ref.get("floor_split_up") else None
    while True:
        bm.edges.ensure_lookup_table()
        long = [e for e in bm.edges if too_long(e, ref)]
        if not long:
            break
        rounds += 1
        # L10: a recipe may allow more rounds (`refine.max_rounds`): lut4's
        # TL1LUTRB refines to 4 m round 105 structures over 16 km2.
        if rounds > ref.get("max_rounds", MAX_ROUNDS):
            raise ValueError(f"refinement did not settle in {ref.get('max_rounds', MAX_ROUNDS)} rounds")
        log(f"  refine round {rounds}: {len(long)} edges split, {len(bm.faces)} faces")
        bmesh.ops.subdivide_edges(bm, edges=long, cuts=1, use_grid_fill=False)
        for face in [f for f in bm.faces if len(f.verts) > 3]:
            triangulate_split(face)
        left = [f for f in bm.faces if len(f.verts) != 3]
        if left:
            raise ValueError(f"{len(left)} faces left untriangulated after round {rounds}")
    if before is not None:
        # terrain-3: `floor_split_up`, once the refinement has settled, a
        # split corner between two floor levels raised to the upper one (out
        # of the check's floor band).
        levels = sorted(FLOOR_LEVELS)
        for v in bm.verts:
            if v in before:
                continue
            for lo, hi in zip(levels, levels[1:]):
                if lo < v.co.z < hi:
                    v.co.z = hi
                    break
    return rounds


# --- one sheet --------------------------------------------------------------

def carve_object(obj, recipe, stats):
    me = obj.data
    bm = bmesh.new()
    bm.from_mesh(me)
    uv_layer = bm.loops.layers.uv.active
    fl = bm.faces.layers.int.new("archive_face")
    face_attr = bm.verts.layers.float.get("_FACE")
    for f in bm.faces:
        f[fl] = int(round(f.verts[0][face_attr])) if face_attr is not None else f.index
    stats["triangles_in"] = stats.get("triangles_in", 0) + len(bm.faces)
    twins, backs, back_ids = w3.split_two_sided(bm, fl, uv_layer)
    if backs:
        # A two-sided face has no room behind it; this pass does not carve
        # one yet, and no sheet in the batch has one.
        raise ValueError(f"{obj.name}: {len(backs)} two-sided faces; not handled for sheets")
    before, after, joined, a0, a1 = w3.archive_faces(bm, fl)
    if abs(a1 - a0) > max(1e-4 * a0, 10.0):
        raise ValueError(f"{obj.name}: the weld changed the area by {(a1 - a0) / (M * M):.3f} m2")
    stats["archive_faces"] = stats.get("archive_faces", 0) + after
    stats["weld_area_change_m2"] = stats.get("weld_area_change_m2", 0.0) + (a1 - a0) / (M * M)
    bm.normal_update()

    # The original, for the room behind each face and for the normals.
    original = bm.copy()
    tree = BVHTree.FromBMesh(original)
    normal_of = {}
    for f in bm.faces:
        normal_of.setdefault(f[fl], f.normal.copy())

    # The border, before any split: its polyline is what must not move.
    edges = border_edges(bm)
    open_edges = sum(1 for e in edges if len(e.link_faces) == 1)
    ground = [e for e in edges if on_floor(e.verts[0]) and on_floor(e.verts[1])]
    stats["border_edges"] = stats.get("border_edges", 0) + len(edges)
    stats["border_m"] = stats.get("border_m", 0.0) + sum(e.calc_length() for e in edges) / M
    stats["floor_border_m"] = stats.get("floor_border_m", 0.0) + sum(
        e.calc_length() for e in ground) / M
    stats["open_edges"] = stats.get("open_edges", 0) + open_edges
    border_before = sorted(tuple(v.co) for e in edges for v in e.verts)

    ref = recipe["refine"]
    stats["refine_rounds"] = refine(bm, {
        "edge": ref["edge"] * M, "rise": ref["rise"] * M,
        "near": ref.get("near", 1e9) * M, "over": ref.get("over", 1.0) * M})

    # Pinned: every vertex on the border after the splits. A split of a
    # border edge puts its new vertex at the midpoint, on the polyline.
    bm.verts.ensure_lookup_table()
    pinned = np.zeros(len(bm.verts), dtype=bool)
    for e in border_edges(bm):
        for v in e.verts:
            pinned[v.index] = True
    samples = border_samples(border_edges(bm))
    kd = KDTree(len(samples))
    for i, p in enumerate(samples):
        kd.insert(p, i)
    kd.balance()

    co = np.array([tuple(v.co) for v in bm.verts], dtype=np.float64)
    normals = np.zeros_like(co)
    for v in bm.verts:
        fids = []
        for f in v.link_faces:
            if f[fl] not in fids:
                fids.append(f[fl])
        n = Vector((0.0, 0.0, 0.0))
        for fid in fids:
            n += normal_of[fid]
        normals[v.index] = tuple(n.normalized()) if n.length > 0 else (0.0, 0.0, 0.0)
    dist = np.array([kd.find(v.co)[2] for v in bm.verts]) / M

    p = co / M
    seed = recipe["seed"]
    height = float(p[:, 2].max())
    d = (strata_depth(recipe, p, seed_of(seed, "strata"))
         + gully_depth(recipe, p, seed_of(seed, "gullies"), height)
         + bulk_depth(recipe, p, seed_of(seed, "bulk"))
         + rough_depth(recipe, p, seed_of(seed, "rough")))
    weight = smoothstep(0.0, recipe["border_falloff"], dist)
    d = np.maximum(d * weight, 0.0)
    d[pinned] = 0.0

    # Room behind: half the distance back to the original's own surface.
    held = 0
    for v in bm.verts:
        i = v.index
        if d[i] <= 0.0:
            continue
        n = Vector(normals[i])
        if n.length == 0.0:
            d[i] = 0.0
            continue
        reach = d[i] * M
        hit = tree.ray_cast(v.co - n * 1.0, -n, 2.0 * reach + 2.0)
        if hit[0] is not None:
            room = 0.45 * max(hit[3] - 1.0, 0.0) / M
            if room < d[i]:
                d[i] = room
                held += 1
    for v in bm.verts:
        i = v.index
        if d[i] > 0.0:
            v.co = Vector(co[i] - normals[i] * d[i] * M)
    stats["held_by_room"] = stats.get("held_by_room", 0) + held
    stats["carve_max_m"] = max(stats.get("carve_max_m", 0.0), float(d.max()))
    stats["carve_mean_m"] = float(d[~pinned].mean()) if (~pinned).any() else 0.0
    stats["pinned_vertices"] = stats.get("pinned_vertices", 0) + int(pinned.sum())

    # The guards: the border did not move, and nothing came out.
    moved = 0.0
    for v in bm.verts:
        if pinned[v.index]:
            moved = max(moved, (v.co - Vector(co[v.index])).length)
    if moved != 0.0:
        raise ValueError(f"{obj.name}: a pinned border vertex moved {moved} units")
    out = float(np.max(np.einsum("ij,ij->i",
                                 np.array([tuple(v.co) for v in bm.verts]) - co, normals)))
    if out > 1e-6:
        raise ValueError(f"{obj.name}: a vertex came out of the original surface by {out} units")
    corners = set(border_before)
    if not corners <= {tuple(v.co) for e in border_edges(bm) for v in e.verts}:
        raise ValueError(f"{obj.name}: an original border corner is no longer on the border")
    stats["border_corners_kept"] = stats.get("border_corners_kept", 0) + len(corners)

    bm.faces.layers.int.remove(fl)
    bm.to_mesh(me)
    bm.free()
    original.free()
    for a in [a for a in me.attributes if a.name.startswith("_")]:
        me.attributes.remove(a)
    me.update()
    for poly in me.polygons:
        poly.use_smooth = True
    me.set_sharp_from_angle(angle=math.radians(recipe.get("smooth_angle", 50.0)))


# --- the ground style (L8: lut4's valley) ------------------------------------
#
# A ground sheet (`"style": "ground"`) is terrain a Mech walks on, not a
# wall: lut4scn1's TL1LUTRA and TL1LUTRB, two sheets of a few hundred large
# triangles rising from the valley floor to plateaus 50 to 355 m up. The
# cliff style's horizontal beds and vertical gullies are a wall's; a ground
# sheet takes, still carved inward only and with its border pinned:
#
# - **gullies and ridges down the fall line**: each original face carries
#   channels stretched along its own fall line, blended between faces within
#   `gullies.blend` metres so the pattern is continuous across creases; the
#   ridges are what the channels leave. Deeper on steeper ground;
# - **ledges**: the cliff style's horizontal beds, on steep ground only;
# - **broken rock**: blocks of rock set back by a random depth each, with
#   cracks between them (cellular noise), on steep ground only;
# - **bulk** hollows on every slope, so a plateau or a face is no longer one
#   plane and a crest line is notched;
# - **scree**: lumpy ground on the lower slopes, at the mesh's resolution;
# - **rough**: fine unevenness everywhere.
#
# Then the limits, in order: the weight falls to zero at the border and
# round every marker and spawn the recipe's markers file names (each
# placement's, in the package's own space); no vertex goes under the floor;
# a crest (an edge of the original where two faces meet convexly) drops by
# at most `crest_drop` metres, the bound opening with the distance from the
# crest; each vertex moves along the vertex normals smoothed over the mesh
# (`normal_smoothing`), so the small triangles by a crease are not sheared;
# the carve's own gradient is bounded (`max_gradient`, and on a walkable
# face that face's own room); and **a triangle made from an original face
# the AI walks (under `walkable.limit`, its 40 degrees) stays at or under
# `walkable.target`, and one from a face a Mech's feet still hold (under
# `walkable.contact_limit`, the 45 degrees past which a contact is a wall)
# at or under `walkable.contact_target`** (L10: and one from a face just past
# that, under `walkable.smooth_limit`, within `walkable.smooth_excess`
# degrees of its face's slope either way, a smooth wall), and no triangle turns over
# against its original face: the carve on a breaking triangle is drawn
# toward its mean, then bounded tighter, then halved, round by round, until
# none breaks, so a walkable face comes back as it was rather than steeper.
# The refinement is by the original face's slope (`refine.by_slope`) and
# grows with the distance from the nearest marker (`refine.focus`).


def slope_of(n):
    """The slope of a face with normal `n` (Blender axes, z up), degrees."""
    return math.degrees(math.acos(min(1.0, abs(n.z) / max(n.length, 1e-12))))


def frame_of(n):
    """A face's contour and up-slope directions (unit, in its plane), or None
    for a face too flat to have a fall line."""
    n = n.normalized()
    up = Vector((0.0, 0.0, 1.0))
    u = up - n * up.dot(n)
    if u.length < 0.05:
        return None
    u.normalize()
    c = n.cross(u).normalized()
    return c, u


def worley(seed, q):
    """Cellular noise at points `q` (lattice units): the nearest and second
    nearest feature distances, and a value in [0, 1) for each of those two
    cells."""
    base = np.floor(q).astype(np.int64)
    f1 = np.full(len(q), np.inf)
    f2 = np.full(len(q), np.inf)
    v1 = np.zeros(len(q))
    v2 = np.zeros(len(q))
    for dx in (-1, 0, 1):
        for dy in (-1, 0, 1):
            for dz in (-1, 0, 1):
                cx, cy, cz = base[:, 0] + dx, base[:, 1] + dy, base[:, 2] + dz
                jx = lattice(seed, cx, cy, cz)
                jy = lattice(seed + 1, cx, cy, cz)
                jz = lattice(seed + 2, cx, cy, cz)
                fp = np.stack([cx + jx, cy + jy, cz + jz], axis=1)
                dist = np.linalg.norm(q - fp, axis=1)
                value = lattice(seed + 3, cx, cy, cz)
                nearer = dist < f1
                second = ~nearer & (dist < f2)
                f2 = np.where(nearer, f1, np.where(second, dist, f2))
                v2 = np.where(nearer, v1, np.where(second, value, v2))
                v1 = np.where(nearer, value, v1)
                f1 = np.where(nearer, dist, f1)
    return f1, f2, v1, v2


def rock_depth(recipe, p, seed):
    """Blocks of rock set back by a random share of `depth` each, flat inside
    a block and blended to the neighbour's at the boundary, so the surface
    stays continuous; and cracks along the boundaries."""
    r = recipe["rock"]
    q = p / r["across"]
    f1, f2, v1, v2 = worley(seed, q)
    gap = f2 - f1
    # At a boundary (gap 0) both blocks meet halfway between their depths.
    blend = 0.5 * (1.0 - smoothstep(0.0, r.get("edge", 0.25), gap))
    block = v1 * (1.0 - blend) + v2 * blend
    crack = 1.0 - smoothstep(0.0, r.get("crack_width", 0.12), gap)
    return r["depth"] * (r.get("block_share", 0.7) * block + (1.0 - r.get("block_share", 0.7)) * crack)


def ground_gullies(recipe, p, pairs, frames, seed):
    """Channels down each face's fall line, blended over the faces near each
    vertex. `pairs` is (vertex, face id, weight) arrays; `frames` maps a face
    id to (contour, up-slope) or None."""
    g = recipe["gullies"]
    vi, fi, w = pairs
    c = np.array([tuple(frames[f][0]) if frames[f] else (0.0, 0.0, 0.0) for f in fi])
    u = np.array([tuple(frames[f][1]) if frames[f] else (0.0, 0.0, 0.0) for f in fi])
    has = np.array([frames[f] is not None for f in fi])
    pv = p[vi]
    s = np.einsum("ij,ij->i", pv, c)
    t = np.einsum("ij,ij->i", pv, u)
    a, st = g["across"], g["stretch"]
    zero = np.zeros_like(s)
    n1 = value_noise(seed, s / a, t / (a * st), zero)
    n2 = value_noise(seed + 1, 2 * s / a, 2 * t / (a * st), zero)
    channel = smoothstep(g.get("low", 0.45), g.get("high", 0.75), 0.65 * n1 + 0.35 * n2) * has
    total = np.bincount(vi, weights=w * channel, minlength=len(p))
    weight = np.bincount(vi, weights=w, minlength=len(p))
    return g["depth"] * total / np.maximum(weight, 1e-12)


def close_t_junctions(bm):
    """L10: **close the archive's zero-width T-junction cracks** before the
    carve (a recipe's `close_t_junctions`). The originals carry a few: one
    face's long edge along two shorter edges of its neighbour, never joined
    (L8 found 6 on TL1LUTRA and 15 on TL1LUTRB; `world-sheet-check` leaves
    them out of the border). The two sides are separate vertices, so once a
    side is refined and carved on its own the crack opens into a real gap:
    lut4's rebuild with L9a's 4 m mesh round the town opened TL1LUTRB's by up
    to 0.3 m along 1 km. Here each open edge with another open vertex on its
    line, strictly inside it within 0.01 units, is split at that vertex and
    the two merged, until none is left, so the mesh is joined there and both
    sides carve as one. Mesh order throughout (a set of mesh elements
    iterates by address). Returns how many it closed."""
    closed = 0
    for _ in range(4096):
        bm.verts.index_update()
        bm.edges.ensure_lookup_table()
        open_edges = [e for e in bm.edges if len(e.link_faces) == 1]
        open_verts = sorted({v.index: v for e in open_edges for v in e.verts}.items())
        found = None
        for e in open_edges:
            a, b = e.verts[0].co, e.verts[1].co
            ab = b - a
            length2 = ab.length_squared
            if length2 == 0.0:
                continue
            for _, v in open_verts:
                if v in e.verts:
                    continue
                t = (v.co - a).dot(ab) / length2
                if t <= 1e-6 or t >= 1.0 - 1e-6:
                    continue
                if (a + ab * t - v.co).length <= 0.01:
                    found = (e, v, t)
                    break
            if found:
                break
        if found is None:
            return closed
        e, v, t = found
        _, new_vert = bmesh.utils.edge_split(e, e.verts[0], t)
        bmesh.ops.pointmerge(bm, verts=[new_vert, v], merge_co=v.co.copy())
        closed += 1
    raise ValueError("the T-junction cracks did not close")


def remove_flaps(bm):
    """L10: **remove the sliver flaps the fine mesh can leave** (with a
    recipe's `close_t_junctions`). Round lut4's town the 4 m mesh left
    triangles A-M-B with M the midpoint of an edge A-B that two other faces
    still share whole: a fold of no area hanging on the edge, its two short
    edges open, which `world-sheet-check` reads as border moved 699 m. A
    face of under 0.01 m2 on an edge three or more faces share is removed,
    and a vertex left with no face with it. Mesh order throughout. Returns
    how many it removed."""
    bm.faces.ensure_lookup_table()
    flaps = []
    for e in bm.edges:
        if len(e.link_faces) > 2:
            for f in e.link_faces:
                if f.calc_area() < 0.01 * M * M and f not in flaps:
                    flaps.append(f)
    if flaps:
        bmesh.ops.delete(bm, geom=flaps, context="FACES_ONLY")
        loose = [v for v in bm.verts if not v.link_faces]
        if loose:
            bmesh.ops.delete(bm, geom=loose, context="VERTS")
    return len(flaps)


def carve_ground(obj, recipe, stats):
    """The ground style: see the section's header above."""
    me = obj.data
    bm = bmesh.new()
    bm.from_mesh(me)
    uv_layer = bm.loops.layers.uv.active
    fl = bm.faces.layers.int.new("archive_face")
    face_attr = bm.verts.layers.float.get("_FACE")
    for f in bm.faces:
        f[fl] = int(round(f.verts[0][face_attr])) if face_attr is not None else f.index
    stats["triangles_in"] = stats.get("triangles_in", 0) + len(bm.faces)
    twins, backs, back_ids = w3.split_two_sided(bm, fl, uv_layer)
    if backs:
        raise ValueError(f"{obj.name}: {len(backs)} two-sided faces; not handled for sheets")
    before, after, joined, a0, a1 = w3.archive_faces(bm, fl)
    if abs(a1 - a0) > max(1e-4 * a0, 10.0):
        raise ValueError(f"{obj.name}: the weld changed the area by {(a1 - a0) / (M * M):.3f} m2")
    stats["archive_faces"] = stats.get("archive_faces", 0) + after
    if recipe.get("close_t_junctions"):
        stats["t_junctions_closed"] = stats.get("t_junctions_closed", 0) + close_t_junctions(bm)
    bm.normal_update()

    original = bm.copy()
    original.faces.ensure_lookup_table()
    ofl = original.faces.layers.int.get("archive_face")
    tree = BVHTree.FromBMesh(original)
    normal_of = {}
    for f in bm.faces:
        normal_of.setdefault(f[fl], f.normal.copy())
    slope = {fid: slope_of(n) for fid, n in normal_of.items()}
    frames = {fid: frame_of(n) for fid, n in normal_of.items()}

    # Crests: edges of the original where two faces meet convexly.
    crest_keys = set()
    for e in bm.edges:
        if len(e.link_faces) != 2:
            continue
        f0, f1_ = e.link_faces
        if f0[fl] == f1_[fl]:
            continue
        if (f1_.calc_center_median() - f0.calc_center_median()).dot(f0.normal) < 0.0:
            crest_keys.add((tuple(e.verts[0].co), tuple(e.verts[1].co)))
    crest_lines = [(Vector(a), Vector(b)) for a, b in crest_keys]

    edges = border_edges(bm)
    ground = [e for e in edges if on_floor(e.verts[0]) and on_floor(e.verts[1])]
    stats["border_edges"] = stats.get("border_edges", 0) + len(edges)
    stats["border_m"] = stats.get("border_m", 0.0) + sum(e.calc_length() for e in edges) / M
    stats["floor_border_m"] = stats.get("floor_border_m", 0.0) + sum(
        e.calc_length() for e in ground) / M
    stats["open_edges"] = stats.get("open_edges", 0) + sum(1 for e in edges if len(e.link_faces) == 1)
    border_before = sorted(tuple(v.co) for e in edges for v in e.verts)

    # The markers and spawns, on the ground plane (Blender x, y).
    marks = [Vector((m[0], m[1], 0.0)) for m in recipe.get("_markers", [])]
    mark_kd = None
    if marks:
        mark_kd = KDTree(len(marks))
        for i, m in enumerate(marks):
            mark_kd.insert(m, i)
        mark_kd.balance()

    def mark_distance(co):
        if mark_kd is None:
            return float("inf")
        return mark_kd.find(Vector((co.x, co.y, 0.0)))[2] / M

    # L9a: every structure standing over the sheet in any scene that places
    # it (`world-sheet-check --markers`' `structures_model`: each footprint,
    # the plan's hull of its drawn corners, sampled every 2 m), on the ground
    # plane. The carve keeps `structure_clear`'s radius round each untouched
    # and comes in over its falloff, so a structure stands on the original's
    # ground (W11 settles structures against it).
    stands = [Vector((q[0], q[1], 0.0)) for q in recipe.get("_structures", [])]
    # L10: with `structure_clear.over_sheet_only`, only the footprint samples
    # that lie over this sheet in plan, off the floor (lut4's valley floor
    # TL1LUTRC, a sheet left the original's, lists 56,827 samples beside
    # TL1LUTRA and TL1LUTRB; the 2,274 over TL1LUTRA lie where its surface is
    # the floor, on its pinned border): a sample beside the sheet, or on its
    # border at the floor, stands on ground the carve cannot move, and kept,
    # it refines a 4 m strip along the whole border. Absent, every sample
    # counts, as L9a's and L9b's recipes did.
    if stands and recipe.get("structure_clear", {}).get("over_sheet_only"):
        top = 1.0e9

        def over_sheet(q):
            hit = tree.ray_cast(Vector((q.x, q.y, top)), Vector((0.0, 0.0, -1.0)), 2.0 * top)
            return hit[0] is not None and hit[0].z > FLOOR_EPS

        kept_stands = [q for q in stands if over_sheet(q)]
        stats["structure_points_beside_the_sheet"] = len(stands) - len(kept_stands)
        stands = kept_stands
    # L11: `keep_under`, remade sheets standing on this one (spa's crags on
    # the station's deck, in one model frame): their plan footprints,
    # sampled every 2 m at their feet's level, keep the carve clear as a
    # structure's do (`structure_clear`), so the deck stays the original's
    # plane under every crag's pinned foot and no gap opens beneath it. The
    # distance is taken in space, not in plan, so the slab's underside
    # 100 m below the crags is neither held nor refined (refined there, the
    # 4 m mesh opened a 2 m hole in the archive's underside).
    keep_kd = None
    if recipe.get("_keep_under") is not None:
        under = plan_samples(recipe["_keep_under"], 2.0 * M)
        foot = float(recipe["_keep_under"][..., 2].min())
        stats["keep_under_points"] = len(under)
        keep_kd = KDTree(len(under))
        for i, q in enumerate(under):
            keep_kd.insert(Vector((q[0], q[1], foot)), i)
        keep_kd.balance()
        # (Build's own copy of the recipe, as `_keep_under` is: the
        # package's remake.json records the recipe as merged.)
        recipe["_keep_kd"] = keep_kd
    stand_kd = None
    if stands:
        stand_kd = KDTree(len(stands))
        for i, q in enumerate(stands):
            stand_kd.insert(q, i)
        stand_kd.balance()

    ref = recipe["refine"]
    table = ref["by_slope"]
    focus = ref.get("focus", {})

    def limit_of(e):
        s = max((slope[f[fl]] for f in e.link_faces), default=90.0)
        edge = next((m for top, m in table if s < top), table[-1][1])
        mid = (e.verts[0].co + e.verts[1].co) * 0.5
        grow = 1.0
        if focus and mark_kd is not None:
            grow = min(focus.get("max_grow", 3.0),
                       1.0 + max(0.0, mark_distance(mid) - focus["near"]) / focus["over"])
        # L9a: near a structure the mesh is fine enough (`structure_clear`'s
        # `edge`) that every triangle under a footprint has its corners in
        # the untouched radius: a long triangle reaching out of it would tilt
        # the ground the structure stands on. (Not an edge of a sliver, a
        # face of no area: its pieces would be slivers again, split for ever.)
        # (L11: `structure_clear.refine`, how far out the finer mesh reaches,
        # the radius and falloff together when absent: spa's deck takes a
        # long falloff, so no rim shows round a clearing on its flat ice,
        # and the 4 m mesh keeps to the first 30 m.)
        if stand_kd is not None:
            sclear = recipe["structure_clear"]
            near = stand_kd.find(Vector((mid.x, mid.y, 0.0)))[2] / M
            if near < sclear.get("refine", sclear["radius"] + sclear["falloff"]) and all(
                    f.calc_area() > 0.01 * M * M for f in e.link_faces):
                return min(edge * grow, sclear.get("edge", 4.0)) * M
        if keep_kd is not None:
            sclear = recipe["structure_clear"]
            if keep_kd.find(mid)[2] / M < sclear.get("refine", sclear["radius"] + sclear["falloff"]) and all(
                    f.calc_area() > 0.01 * M * M for f in e.link_faces):
                return min(edge * grow, sclear.get("edge", 4.0)) * M
        return edge * grow * M

    # L9a: the floor levels (model metres, as carved).
    global FLOOR_LEVELS
    FLOOR_LEVELS = [0.0] + [level * M * recipe.get("_level_scale", 1.0)
                            for level in recipe.get("floor_levels", [])]
    try:
        stats["refine_rounds"] = refine(bm, {"limit_of": limit_of,
                                             "max_rounds": ref.get("max_rounds", MAX_ROUNDS),
                                             "floor_split_up": recipe.get("floor_split_up", False)})
        if recipe.get("close_t_junctions"):
            stats["flaps_removed"] = remove_flaps(bm)
        _carve_ground_rest(obj, me, bm, recipe, stats, fl, original, ofl, tree, normal_of, slope, frames,
                           crest_lines, border_before, marks, mark_distance, stands, stand_kd, mark_kd)
    finally:
        FLOOR_LEVELS = [0.0]


def _carve_ground_rest(obj, me, bm, recipe, stats, fl, original, ofl, tree, normal_of, slope, frames,
                       crest_lines, border_before, marks, mark_distance, stands, stand_kd, mark_kd):
    """`carve_ground` from the refinement on (split off so the floor levels
    are restored whatever happens)."""

    bm.verts.ensure_lookup_table()
    bm.faces.ensure_lookup_table()
    pinned = np.zeros(len(bm.verts), dtype=bool)
    for e in border_edges(bm):
        for v in e.verts:
            pinned[v.index] = True
    samples = border_samples(border_edges(bm))
    held = floor_line_vertices(bm, touching=bool(recipe.get("floor_line_touch")))
    pinned[held] = True
    samples += [bm.verts[i].co.copy() for i in held]
    stats["vertices_held_on_floor_lines"] = len(held)
    # L11b: `keep_seams`, the seams where a neighbour's border rests on this
    # sheet's surface inside its border (spa3's cave: the walls' foot lies
    # across the floor's ramp, the ramp's side against the walls' face).
    # Pinned on its own sheet, such a border stays the original's while the
    # surface under it carves away, and the seam opened by up to 1.57 m
    # (the owner's 'narrow unfilled face' near spa3's start). The corners
    # of every triangle the seam lies on keep the original's surface, as a
    # floor line's do, and the carve comes in over `border_falloff` from
    # it, as from the border.
    if recipe.get("_keep_seams") is not None:
        seam_held, seam_samples, seam_m = seam_vertices(bm, tree, recipe["_keep_seams"], border_edges(bm))
        pinned[seam_held] = True
        samples += seam_samples
        stats["seam_m"] = seam_m
        stats["vertices_held_on_seams"] = len(seam_held)
        # Their positions as model.glb stores them (glTF axes: x, z, -y;
        # archive units): the level-of-detail builder pins them too
        # (`world_sheet_lod.py`), or its collapses reopen the seam.
        stats.setdefault("seam_held_positions", []).extend(
            [bm.verts[i].co.x, bm.verts[i].co.z, -bm.verts[i].co.y] for i in seam_held)
    kd = KDTree(len(samples))
    for i, q in enumerate(samples):
        kd.insert(q, i)
    kd.balance()

    co = np.array([tuple(v.co) for v in bm.verts], dtype=np.float64)
    normals = np.zeros_like(co)
    for v in bm.verts:
        fids = []
        for f in v.link_faces:
            if f[fl] not in fids:
                fids.append(f[fl])
        n = Vector((0.0, 0.0, 0.0))
        for fid in fids:
            n += normal_of[fid]
        normals[v.index] = tuple(n.normalized()) if n.length > 0 else (0.0, 0.0, 0.0)
    dist = np.array([kd.find(v.co)[2] for v in bm.verts]) / M
    vslope = np.degrees(np.arccos(np.clip(np.abs(normals[:, 2]), 0.0, 1.0)))

    # The carve's direction: the vertex normals smoothed over the mesh
    # (`normal_smoothing` rounds of a neighbour mean). Moved along its own
    # face's normal, a vertex by a crease shears against one moved along the
    # crease's mean, and the small triangles there tilt or fold; a smooth
    # field offsets them together. Still inward: a vertex whose smoothed
    # direction is not behind every face it lies on keeps its own normal.
    sa = np.array([e.verts[0].index for e in bm.edges], dtype=np.int64)
    sb = np.array([e.verts[1].index for e in bm.edges], dtype=np.int64)
    smooth = normals.copy()
    for _ in range(int(recipe.get("normal_smoothing", 0))):
        acc = smooth.copy()
        np.add.at(acc, sa, smooth[sb])
        np.add.at(acc, sb, smooth[sa])
        smooth = acc / np.maximum(np.linalg.norm(acc, axis=1, keepdims=True), 1e-12)
    kept_own = 0
    for v in bm.verts:
        i = v.index
        if any(Vector(smooth[i]).dot(normal_of[f[fl]].normalized()) < 0.2 for f in v.link_faces):
            smooth[i] = normals[i]
            kept_own += 1
    normals = smooth
    stats["normal_smoothing_kept_own"] = kept_own

    # The faces near each vertex, for the gullies' blend.
    blend = recipe["gullies"]["blend"] * M
    vi, fi, wi = [], [], []
    for v in bm.verts:
        for hit in tree.find_nearest_range(v.co, blend):
            fid = original.faces[hit[2]][ofl]
            vi.append(v.index)
            fi.append(fid)
            wi.append(1.0 - float(smoothstep(0.0, blend, np.array([hit[3]]))[0]) + 1e-6)
    pairs = (np.array(vi, dtype=np.int64), np.array(fi, dtype=np.int64), np.array(wi))

    p = co / M
    seed = recipe["seed"]
    k = recipe["by_slope"]
    gk = smoothstep(k["gullies"][0], k["gullies"][1], vslope)
    sk = smoothstep(k["ledges"][0], k["ledges"][1], vslope)
    rk = smoothstep(k["rock"][0], k["rock"][1], vslope)
    bk = k["bulk_flat"] + (1.0 - k["bulk_flat"]) * smoothstep(k["bulk"][0], k["bulk"][1], vslope)
    sc = recipe["scree"]
    scree_w = (smoothstep(sc["slope"][0], sc["slope"][1], vslope)
               * (1.0 - smoothstep(sc["below"] * 0.5, sc["below"], p[:, 2])))
    parts = {
        "gullies": gk * ground_gullies(recipe, p, pairs, frames, seed_of(seed, "gullies")),
        "ledges": sk * strata_depth(recipe, p, seed_of(seed, "strata")),
        "rock": rk * rock_depth(recipe, p, seed_of(seed, "rock")),
        "bulk": bk * bulk_depth(recipe, p, seed_of(seed, "bulk")),
        "scree": scree_w * rough_depth({"rough": sc}, p, seed_of(seed, "scree")),
        "rough": rough_depth(recipe, p, seed_of(seed, "rough")),
    }
    d = sum(parts.values())
    # L11: `carve_scale` scales every part (0: refined, not carved; spa's
    # plate, a flat pad lying a centimetre over the station's deck, which a
    # carve would sink into it). Absent, the carve is as it was.
    if "carve_scale" in recipe:
        d = d * float(recipe["carve_scale"])
    weight = smoothstep(0.0, recipe["border_falloff"], dist)
    clear = recipe.get("marker_clear", {"radius": 0.0, "falloff": 1.0})
    mdist = np.array([mark_distance(v.co) for v in bm.verts])
    weight = weight * smoothstep(clear["radius"], clear["radius"] + clear["falloff"], mdist)
    if stand_kd is not None:
        sclear = recipe["structure_clear"]
        sdist = np.array([stand_kd.find(Vector((v.co.x, v.co.y, 0.0)))[2] for v in bm.verts]) / M
        weight = weight * smoothstep(sclear["radius"], sclear["radius"] + sclear["falloff"], sdist)
        stats["structure_points"] = len(stands)
        stats["vertices_held_by_structures"] = int((sdist < sclear["radius"]).sum())
    if recipe.get("_keep_kd") is not None:
        sclear = recipe["structure_clear"]
        kdist = np.array([recipe["_keep_kd"].find(v.co)[2] for v in bm.verts]) / M
        weight = weight * smoothstep(sclear["radius"], sclear["radius"] + sclear["falloff"], kdist)
        stats["vertices_held_under_kept_sheets"] = int((kdist < sclear["radius"]).sum())
    # L9a: faces wearing an image the recipe keeps (`keep_images`: a road
    # painted on the sheet) stay the original's plane, and the carve comes in
    # over `keep_clear` round them, so a road is not cut by a gully.
    keep = {name.upper() for name in recipe.get("keep_images", [])}
    if keep:
        mats = obj.data.materials
        kept_faces = [f for f in bm.faces
                      if f.material_index < len(mats) and mats[f.material_index] is not None
                      and str(mats[f.material_index].get("image", "")).upper() in keep]
        kept_verts = {v.index: v.co for f in kept_faces for v in f.verts}
        if kept_verts:
            keep_kd = KDTree(len(kept_verts))
            for i, (_, c) in enumerate(sorted(kept_verts.items())):
                keep_kd.insert(Vector((c.x, c.y, 0.0)), i)
            keep_kd.balance()
            kclear = recipe["keep_clear"]
            kdist = np.array([keep_kd.find(Vector((v.co.x, v.co.y, 0.0)))[2] for v in bm.verts]) / M
            weight = weight * smoothstep(kclear["radius"], kclear["radius"] + kclear["falloff"], kdist)
        stats["kept_image_faces"] = len(kept_faces)
        stats["kept_image_area_m2"] = float(sum(f.calc_area() for f in kept_faces) / (M * M))
    d = np.maximum(d * weight, 0.0)
    d[pinned] = 0.0
    raw_mean = float(d[~pinned].mean())
    stats["markers"] = len(marks)
    stats["vertices_held_by_markers"] = int((mdist < clear["radius"]).sum())

    # Not under the floor: the carve's drop is at most the height above it.
    nz = normals[:, 2]
    # (L9a: above a floor level, no lower than that level.)
    base = np.zeros(len(p))
    for level in FLOOR_LEVELS[1:]:
        base = np.where(p[:, 2] * M >= level - FLOOR_EPS, np.maximum(base, level / M), base)
    floor_cap = np.where(nz > 1e-6, np.maximum(p[:, 2] - base - 0.01, 0.0) / np.maximum(nz, 1e-6), np.inf)
    held_floor = int((d > floor_cap).sum())
    d = np.minimum(d, floor_cap)
    # L11: with `floor_line_touch`, the other side too: under a floor level
    # a face that faces down (spa3's slab underside, below its floor) is
    # carved up toward that level and never across it, so the floor plane
    # cuts the sheet only along the original's line.
    rise_cap = None
    if recipe.get("floor_line_touch"):
        top = np.full(len(p), np.inf)
        for level in FLOOR_LEVELS:
            top = np.where(p[:, 2] * M < level - FLOOR_EPS, np.minimum(top, level / M), top)
        rise_cap = np.where((nz < -1e-6) & np.isfinite(top),
                            np.maximum(top - p[:, 2] - 2.0 * FLOOR_EPS / M, 0.0) / np.maximum(-nz, 1e-6), np.inf)
        stats["held_under_floor_levels"] = int((d > rise_cap).sum())
        d = np.minimum(d, rise_cap)

    # Crests drop by at most `crest_drop`, and the bound opens with the
    # distance from the crest (`crest_open` metres more per metre), so the
    # carve meets a crest smoothly rather than in teeth.
    on_crest = np.zeros(len(bm.verts), dtype=bool)
    crest_dist = np.full(len(bm.verts), np.inf)
    if crest_lines:
        seg_kd = KDTree(sum(max(1, int((b - a).length // (2.0 * M))) + 1 for a, b in crest_lines))
        n_seg = 0
        for a, b in crest_lines:
            steps = max(1, int((b - a).length // (2.0 * M)))
            for i in range(steps + 1):
                seg_kd.insert(a.lerp(b, i / steps), n_seg)
                n_seg += 1
        seg_kd.balance()
        for v in bm.verts:
            crest_dist[v.index] = seg_kd.find(v.co)[2] / M
        on_crest = crest_dist <= 1.5
    crest_cap = (recipe["crest_drop"] + recipe.get("crest_open", 0.0) * np.maximum(crest_dist - 1.5, 0.0)
                 ) / np.maximum(np.abs(nz), 0.05)
    d = np.minimum(d, crest_cap)

    # Walkable stays walkable; nothing turns over.
    tri = np.array([[v.index for v in f.verts] for f in bm.faces], dtype=np.int64)
    tri_fid = [f[fl] for f in bm.faces]
    orig_n = np.array([tuple(normal_of[fid].normalized()) for fid in tri_fid])
    orig_s = np.array([slope[fid] for fid in tri_fid])
    wk = recipe["walkable"]
    # Two limits: a face the AI walks (under `limit`, its 40 degrees) stays
    # at or under `target`; a face only a Mech's feet hold (under
    # `contact_limit`, the 45 degrees past which a contact is a wall,
    # `GROUND_CONTACT_NORMAL_Y`) stays at or under `contact_target`.

    # L10 (the owner's Q9 of stage 6, "agreed, smooth them"): a third band.
    # A face just past the contact limit (from `contact_limit` to
    # `smooth_limit`, 45 to 50 degrees) is a wall a Mech's feet already meet
    # as one, and broken into facets (one gra1 face to 86 degrees) it reads
    # as climbable rock that stops you. Such a face takes a smooth, bounded
    # carve: every triangle made from it stays within `smooth_excess`
    # degrees of the face's own slope, steeper or shallower, so no facet
    # stands proud of the wall and no ledge forms on it, and on its edges
    # the gradient bound is the band's own room, as a walkable face's is. A
    # recipe without `smooth_limit` carves as L8 and L9a did.
    smooth_limit = wk.get("smooth_limit")
    smooth_excess = float(wk.get("smooth_excess", 3.0))

    def target_of(s_f):
        if s_f < wk["limit"]:
            return wk["target"]
        if s_f < wk["contact_limit"]:
            return wk["contact_target"]
        if smooth_limit is not None and s_f < smooth_limit:
            return s_f + smooth_excess
        return None

    walk = orig_s < wk["contact_limit"]
    ai_walk = orig_s < wk["limit"]
    band = np.zeros(len(orig_s), dtype=bool)
    if smooth_limit is not None:
        band = (orig_s >= wk["contact_limit"]) & (orig_s < smooth_limit)
    target = np.maximum(np.where(ai_walk, wk["target"], wk["contact_target"]), orig_s)
    target = np.where(band, orig_s + smooth_excess, target)

    def judge(dd):
        q = co - normals * (dd * M)[:, None]
        a_, b_, c_ = q[tri[:, 0]], q[tri[:, 1]], q[tri[:, 2]]
        n = np.cross(b_ - a_, c_ - a_)
        ln = np.maximum(np.linalg.norm(n, axis=1), 1e-12)
        s = np.degrees(np.arccos(np.clip(np.abs(n[:, 2]) / ln, 0.0, 1.0)))
        facing = np.einsum("ij,ij->i", n, orig_n) / ln
        return s, facing

    # A sliver the refinement left (under 0.01 m2) has no slope worth the
    # name; it is judged by its neighbours.
    area = 0.5 * np.linalg.norm(np.cross(co[tri[:, 1]] - co[tri[:, 0]], co[tri[:, 2]] - co[tri[:, 0]]), axis=1) / (M * M)
    sized = area >= 0.01
    walk = walk & sized
    ai_walk = ai_walk & sized
    band = band & sized
    s0, _ = judge(np.zeros_like(d))
    # The target is each triangle's own slope at no carve where that is the
    # steeper: a joined archive face is flat only to its weld's tolerance.
    target = np.maximum(target, s0)
    # L10: the band's floor, its face's slope less `smooth_excess` but never
    # under the contact limit, so a wall stays a wall and no foothold opens
    # on it (or the triangle's own slope at no carve, if shallower); -inf
    # off the band.
    low = np.where(band, np.minimum(np.maximum(orig_s - smooth_excess, wk["contact_limit"]), s0), -np.inf)
    # The triangles a slope rule holds: walkable, contact, and the band.
    kept = walk | band

    def breaking(s_, facing_):
        return sized & ((kept & (s_ > target + 0.01)) | (band & (s_ < low - 0.01))
                        | (facing_ < wk["facing"]))
    # First a bound on the carve's own gradient everywhere: no vertex is
    # carved more than `max_gradient` times its distance deeper than a
    # neighbour (less on a walkable face, below), so the carve meets a pinned
    # border, a crest's bound or a marker's clearing as a ramp, never a
    # spike, and no triangle folds.
    ea = np.array([e.verts[0].index for e in bm.edges], dtype=np.int64)
    eb = np.array([e.verts[1].index for e in bm.edges], dtype=np.int64)
    el = np.linalg.norm(co[ea] - co[eb], axis=1) / M
    degree = np.bincount(ea, minlength=len(d)) + np.bincount(eb, minlength=len(d))

    def lipschitz(dd, k, active):
        """Lower `dd` on `active` vertices until no edge's carve differs by
        more than `k` times its length. Only ever lowers; settles."""
        dd = dd.copy()
        for _ in range(100000):
            before = dd.copy()
            lim_a = dd[eb] + k * el
            lim_b = dd[ea] + k * el
            np.minimum.at(dd, ea[active[ea]], lim_a[active[ea]])
            np.minimum.at(dd, eb[active[eb]], lim_b[active[eb]])
            if np.array_equal(dd, before):
                return dd
        raise ValueError("the carve's gradient bound did not settle")

    # On an edge of a walkable face the bound is the face's own budget. A
    # carve whose gradient along the face is g tilts the face by atan(g)
    # toward it: along the fall line the slope may grow by target - slope,
    # so g up to tan(target - slope); across it (a channel's side) the tilts
    # add as cos(new) = cos(slope) / sqrt(1 + g2), so g up to
    # sqrt(cos2(slope) / cos2(target) - 1). An edge between the two
    # directions takes the ellipse between, and `budget` of it, the rest for
    # a triangle's two edges at their bounds together and what the vertex
    # normals add.
    edge_k = np.full(len(ea), float(recipe["max_gradient"]))
    for i, e in enumerate(bm.edges):
        v = e.verts[1].co - e.verts[0].co
        if v.length == 0.0:
            continue
        v = v.normalized()
        for f in e.link_faces:
            fid = f[fl]
            s_f = slope[fid]
            t_f = target_of(s_f)
            if t_f is None:
                continue
            cos_t = math.cos(math.radians(t_f))
            along = math.tan(math.radians(max(t_f - s_f, 0.0))) * wk["budget"]
            cos_s = math.cos(math.radians(s_f))
            across = math.sqrt(max(cos_s * cos_s / (cos_t * cos_t) - 1.0, 0.0)) * wk["budget"]
            fr = frames[fid]
            if fr is None:
                k_f = along
            else:
                fa, fc = abs(v.dot(fr[1])), abs(v.dot(fr[0]))
                k_f = 1.0 / math.sqrt((fa / max(along, 1e-9)) ** 2 + (fc / max(across, 1e-9)) ** 2 + 1e-18)
            edge_k[i] = min(edge_k[i], k_f)
    everywhere = np.ones(len(d), dtype=bool)
    stats["carve_mean_m_stages"] = {"weighted": raw_mean, "capped": float(d[~pinned].mean())}
    d = lipschitz(d, edge_k, everywhere)
    stats["carve_mean_m_stages"]["gradient_bound"] = float(d[~pinned].mean())
    s_b, facing_b = judge(d)
    bad_b = breaking(s_b, facing_b)
    multi = np.zeros(len(d), dtype=bool)
    for v in bm.verts:
        multi[v.index] = len({f[fl] for f in v.link_faces}) > 1
    stats["breaking_after_bound"] = {
        "triangles": int(bad_b.sum()),
        "walkable": int((bad_b & walk).sum()),
        "folded": int((bad_b & (facing_b < wk["facing"])).sum()),
        "touching_a_crease": int((bad_b & multi[tri].any(axis=1)).sum()),
        "original_slope_p50": float(np.median(s0[bad_b])) if bad_b.any() else 0.0,
        "excess_p50": float(np.median((s_b - target)[bad_b & walk])) if (bad_b & walk).any() else 0.0,
    }
    # Then each round draws the carve on a breaking triangle's deeper
    # corners toward the triangle's own mean, keeping `shrink` of each
    # corner's difference from it (a vertex in several breaking triangles
    # takes their average; a shallower corner is never deepened, so every
    # bound above still holds): the triangle's own gradient is what makes it
    # steep or turns it over, and this takes it out without punching a pit. Past `rounds`, the gradient bound is tightened round by round
    # over the walkable triangles' vertices within three rings of a breaking
    # triangle, down to none; then any triangle still breaking a rule has
    # the carve halved round it, round by round, which must settle.
    walk_verts = np.zeros(len(d), dtype=bool)
    walk_verts[np.unique(tri[kept])] = True
    tighten = [0.5, 0.3, 0.18, 0.1, 0.05, 0.02, 0.0]
    rounds = 0
    while True:
        s, facing = judge(d)
        bad = breaking(s, facing)
        if not bad.any():
            break
        rounds += 1
        hit = np.zeros(len(d), dtype=bool)
        hit[np.unique(tri[bad])] = True
        if rounds <= wk["rounds"]:
            corners = tri[bad]
            mean = d[corners].mean(axis=1, keepdims=True)
            drawn = mean + wk["shrink"] * (d[corners] - mean)
            total = np.bincount(corners.ravel(), weights=drawn.ravel(), minlength=len(d))
            count = np.bincount(corners.ravel(), minlength=len(d))
            d = np.where(count > 0, np.minimum(d, total / np.maximum(count, 1)), d)
            d[pinned] = 0.0
        elif rounds - wk["rounds"] <= len(tighten):
            k = tighten[rounds - wk["rounds"] - 1]
            near = hit.copy()
            for _ in range(3):
                near[ea[near[eb]]] = True
                near[eb[near[ea]]] = True
            d = lipschitz(d, np.minimum(edge_k, k), near & (walk_verts | hit))
        elif rounds - wk["rounds"] - len(tighten) <= 200:
            # A fold where the vertex normals part (a sharp crease) survives
            # an even carve: halve it there and two rings round, then ramp
            # again; at worst the spot comes back to the original's surface.
            ring = hit.copy()
            for _ in range(2):
                ring[ea[ring[eb]]] = True
                ring[eb[ring[ea]]] = True
            d[ring] *= 0.5
            d[d < 0.01] = 0.0
            d = lipschitz(d, edge_k, everywhere)
        else:
            raise ValueError(f"{obj.name}: the walkable limit did not settle: {int(bad.sum())} triangles, "
                             f"slopes {s[bad][:5]}, at no carve {s0[bad][:5]}, original {orig_s[bad][:5]}, "
                             f"facing {facing[bad][:5]}, largest carve on them {d[np.unique(tri[bad])].max()}")
    s, facing = judge(d)
    stats["carve_mean_m_stages"]["walkable"] = float(d[~pinned].mean())
    stats["slivers"] = int((~sized).sum())
    stats["walkable_rounds"] = rounds
    held = sized & walk
    stats["walkable_triangles"] = int(ai_walk.sum())
    stats["walkable_max_slope_deg"] = float(s[ai_walk].max()) if ai_walk.any() else 0.0
    stats["walkable_original_max_slope_deg"] = float(s0[ai_walk].max()) if ai_walk.any() else 0.0
    stats["walkable_area_m2"] = float(area[ai_walk].sum())
    contact = walk & ~ai_walk
    stats["contact_triangles"] = int(contact.sum())
    stats["contact_max_slope_deg"] = float(s[contact].max()) if contact.any() else 0.0
    stats["contact_original_max_slope_deg"] = float(s0[contact].max()) if contact.any() else 0.0
    stats["over_target_most_deg"] = float((s - target)[held].max()) if held.any() else 0.0
    stats["steep_area_m2_original"] = float(area[s0 >= wk["limit"]].sum())
    stats["steep_area_m2_remade"] = float(area[s >= wk["limit"]].sum())
    stats["wall_area_m2_original"] = float(area[s0 >= wk["contact_limit"]].sum())
    stats["wall_area_m2_remade"] = float(area[s >= wk["contact_limit"]].sum())
    stats["least_facing"] = float(facing[sized].min())
    stats["held_by_floor"] = held_floor
    # L10: what the carve made of the faces from the contact limit to 50
    # degrees, whatever the recipe (so a run without the band says what L8's
    # and L9a's carve made of them): their triangles' slopes, a histogram by
    # whole degree (count and area), and the band's own bounds when it runs.
    f45 = sized & (orig_s >= wk["contact_limit"]) & (orig_s < 50.0)
    bins = np.clip(np.floor(s[f45]).astype(np.int64), 0, 89)
    stats["faces_45_50"] = {
        "triangles": int(f45.sum()),
        "area_m2": float(area[f45].sum()),
        "slope_max_deg": float(s[f45].max()) if f45.any() else 0.0,
        "slope_min_deg": float(s[f45].min()) if f45.any() else 0.0,
        "steeper_than_face_most_deg": float((s - orig_s)[f45].max()) if f45.any() else 0.0,
        "shallower_than_face_most_deg": float((orig_s - s)[f45].max()) if f45.any() else 0.0,
        "triangles_past_60_deg": int((f45 & (s >= 60.0)).sum()),
        "triangles_past_80_deg": int((f45 & (s >= 80.0)).sum()),
        "triangles_under_45_deg": int((f45 & (s < wk["contact_limit"])).sum()),
        "count_by_degree": np.bincount(bins, minlength=90).tolist(),
        "area_m2_by_degree": [round(float(v), 1) for v in np.bincount(bins, weights=area[f45], minlength=90)],
        "smooth_limit": smooth_limit,
        "smooth_excess": smooth_excess if smooth_limit is not None else None,
    }
    if band.any():
        over = float((s - target)[band].max())
        under = float((low - s)[band].max())
        stats["faces_45_50"]["band_over_most_deg"] = over
        stats["faces_45_50"]["band_under_most_deg"] = under
        if over > 0.02 or under > 0.02:
            raise ValueError(f"{obj.name}: a face of the 45-50 degree band came out {over:.2f} degrees steeper "
                             f"or {under:.2f} shallower than its bound")

    # L11: the walkable rounds draw corners toward their triangle's mean,
    # which may deepen one; the cap under a floor level holds again.
    if rise_cap is not None:
        d = np.minimum(d, rise_cap)

    # Room behind (an open terrain sheet has none: kept for a closed one).
    # L11: `room_with`, other sheets in this one's model frame whose surface
    # lies behind it (spa3's cave walls and roof under the station's deck):
    # the room is to the nearer of its own original and theirs, so two
    # sheets carved toward each other each keep under half the gap and
    # neither breaks through the other.
    others = None
    if recipe.get("_room_with") is not None:
        tris = recipe["_room_with"]
        others = BVHTree.FromPolygons([tuple(c) for c in tris.reshape(-1, 3)],
                                      [(3 * k, 3 * k + 1, 3 * k + 2) for k in range(len(tris))])
    held = 0
    held_by_others = 0
    for v in bm.verts:
        i = v.index
        if d[i] <= 0.0:
            continue
        n = Vector(normals[i])
        if n.length == 0.0:
            d[i] = 0.0
            continue
        hit = tree.ray_cast(v.co - n * 1.0, -n, 2.0 * d[i] * M + 2.0)
        if hit[0] is not None:
            room = 0.45 * max(hit[3] - 1.0, 0.0) / M
            if room < d[i]:
                d[i] = room
                held += 1
        if others is not None and d[i] > 0.0:
            hit = others.ray_cast(v.co - n * 1.0, -n, 2.0 * d[i] * M + 2.0)
            if hit[0] is not None:
                room = 0.45 * max(hit[3] - 1.0, 0.0) / M
                if room < d[i]:
                    d[i] = room
                    held_by_others += 1
    if others is not None:
        stats["held_by_room_with"] = stats.get("held_by_room_with", 0) + held_by_others
    # L11: `keep_facing` (spa3's cave walls, which overhang the floor and
    # face into the cave): no remade triangle's winding normal turns past
    # the horizontal from its original face's. W15 (RULE 55) stands an actor
    # only on a polygon facing up and meets a wall only from the side it
    # faces, so an overhang's piece carved to face up would be ground inside
    # the rock and one carved to face away would let a Mech through. Each
    # round halves the carve at the corners of every triangle that turned
    # (or came within a hair of turning); past the rounds those corners
    # keep the original's surface, on which every triangle faces as its
    # face does.
    if recipe.get("keep_facing"):
        tri = np.array([[v.index for v in f.verts] for f in bm.faces], dtype=np.int64)
        if tri.ndim != 2 or tri.shape[1] != 3:
            raise ValueError(f"{obj.name}: keep_facing needs a triangulated mesh")
        want = np.array([normal_of[f[fl]].normalized().z for f in bm.faces])
        margin = np.minimum(1e-4, 0.5 * np.abs(want))
        rounds = 0
        held_facing = set()
        while True:
            q = co - normals * d[:, None] * M
            fn = np.cross(q[tri[:, 1]] - q[tri[:, 0]], q[tri[:, 2]] - q[tri[:, 0]])
            fz = fn[:, 2] / np.maximum(np.linalg.norm(fn, axis=1), 1e-12)
            bad = np.sign(want) * fz < margin
            if not bad.any():
                break
            rounds += 1
            if rounds > 80:
                raise ValueError(f"{obj.name}: {int(bad.sum())} triangles still turned after 80 facing rounds")
            corners = np.unique(tri[bad])
            held_facing.update(int(c) for c in corners)
            if rounds <= 40:
                d[corners] *= 0.5
            else:
                d[corners] = 0.0
        stats["facing_rounds"] = rounds
        stats["facing_held_vertices"] = len(held_facing)
    for v in bm.verts:
        i = v.index
        if d[i] > 0.0:
            v.co = Vector(co[i] - normals[i] * d[i] * M)
    drop = d * np.abs(nz)
    stats["held_by_room"] = stats.get("held_by_room", 0) + held
    stats["carve_max_m"] = max(stats.get("carve_max_m", 0.0), float(d.max()))
    stats["carve_mean_m"] = float(d[~pinned].mean()) if (~pinned).any() else 0.0
    stats["crest_vertices"] = int(on_crest.sum())
    stats["crest_drop_max_m"] = float(drop[on_crest].max()) if on_crest.any() else 0.0
    stats["crest_drop_mean_m"] = float(drop[on_crest].mean()) if on_crest.any() else 0.0
    stats["pinned_vertices"] = stats.get("pinned_vertices", 0) + int(pinned.sum())
    stats["parts_max_m"] = {name: float((part * weight).max()) for name, part in parts.items()}

    moved = 0.0
    for v in bm.verts:
        if pinned[v.index]:
            moved = max(moved, (v.co - Vector(co[v.index])).length)
    if moved != 0.0:
        raise ValueError(f"{obj.name}: a pinned border vertex moved {moved} units")
    out = float(np.max(np.einsum("ij,ij->i",
                                 np.array([tuple(v.co) for v in bm.verts]) - co, normals)))
    if out > 1e-6:
        raise ValueError(f"{obj.name}: a vertex came out of the original surface by {out} units")
    # A carved vertex never goes under the floor. (L9a: a sheet authored
    # partly under it, tra1's dunes, keeps those vertices where they are:
    # the floor cap above leaves them uncarved.)
    lowest = min((v.co.z - min(co[v.index][2], 0.0) for v in bm.verts if d[v.index] > 0.0), default=0.0)
    if lowest < -FLOOR_EPS:
        raise ValueError(f"{obj.name}: a carved vertex went {lowest / M:.3f} m under the floor")
    corners = set(border_before)
    if not corners <= {tuple(v.co) for e in border_edges(bm) for v in e.verts}:
        raise ValueError(f"{obj.name}: an original border corner is no longer on the border")
    if stats["over_target_most_deg"] > 0.02:
        raise ValueError(f"{obj.name}: a walkable face came out {stats['over_target_most_deg']:.2f} degrees past its limit")
    stats["border_corners_kept"] = stats.get("border_corners_kept", 0) + len(corners)

    bm.faces.layers.int.remove(fl)
    bm.to_mesh(me)
    bm.free()
    original.free()
    for a in [a for a in me.attributes if a.name.startswith("_")]:
        me.attributes.remove(a)
    me.update()
    for poly in me.polygons:
        poly.use_smooth = True
    me.set_sharp_from_angle(angle=math.radians(recipe.get("smooth_angle", 50.0)))


def scale_mesh(me, factors, divide_by=None):
    """Scale a mesh's corners per axis in float64: by `factors`, or divided by
    `divide_by` (so an integer corner scaled up and back is the same bits)."""
    co = np.empty(len(me.vertices) * 3, dtype=np.float32)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3).astype(np.float64)
    co = co / divide_by if divide_by is not None else co * factors
    me.vertices.foreach_set("co", co.astype(np.float32).reshape(-1))
    me.update()


def merged(recipes, entry):
    recipe = json.loads(json.dumps(recipes.get("defaults", {})))
    for k, v in entry.items():
        recipe[k] = v
    return recipe


def build(poly, recipe, exports, table, collection, cache):
    path = w3.find_export(exports, poly)
    document = w3.glb_json(path)
    _, extras = w3.export_root(document)
    if 5 not in [int(k) for k in (extras.get("kinds") or {}).keys()] and extras.get("role") != "terrain-sheet":
        raise ValueError(f"{poly}: not a terrain sheet ({extras.get('role')}, kinds {extras.get('kinds')})")
    root, new, drawn = w3.import_export(path, "orig")
    original = bpy.data.collections.new(f"original {poly}")
    bpy.context.scene.collection.children.link(original)
    for o in new:
        for c in o.users_collection:
            c.objects.unlink(o)
        original.objects.link(o)
        if o.type == "MESH" and not o.get("drawn"):
            o.hide_render = True
            o.hide_set(True)
    stats = {}
    blocks = w3.remake_copy(drawn, table, cache)
    rroot = bpy.data.objects.new(extras["poly"], None)
    rroot.empty_display_type = "CUBE"
    collection.objects.link(rroot)
    rroot.scale = (UNIT_SCALE,) * 3
    # L9a: a block every scene places at one build scale other than one
    # (tra1's dunes, [1, 5, 1]: five times as high as authored) is carved
    # as it stands in the world, so slopes, lengths and the walkable limits
    # are the world's: the mesh is scaled up before the carve and back after
    # (in float64, exact for the archive's integer corners), and the marker
    # and structure points with it. The package stays in model space, placed
    # with the build scale as the original is.
    scale = [float(v) for v in recipe.get("build_scale", [1, 1, 1])]
    plan = scale[0], scale[2]
    blender_scale = np.array([scale[0], scale[2], scale[1]], dtype=np.float64)
    scaled = scale != [1.0, 1.0, 1.0]
    if scaled:
        if recipe.get("style") != "ground":
            raise ValueError(f"{poly}: a build scale is carved by the ground style only")
        recipe = dict(recipe)
        for k in ("_markers", "_structures"):
            if k in recipe:
                recipe[k] = [[q[0] * plan[0], q[1] * plan[1]] for q in recipe[k]]
        recipe["_level_scale"] = scale[1]
    # L11: neighbouring sheets (spa's blocks): `room_with`'s surfaces bound
    # the carve's room, `keep_under`'s stand on this sheet and keep its carve
    # clear. Each is a POLY, in this sheet's model frame, or {"poly",
    # "offset"}: the offset (glTF axes, archive units) takes its model frame
    # to this one's, as every scene that places both places them (read from
    # one marker's model point in each, `world-sheet-check --markers`).
    for key, field in (("_room_with", "room_with"), ("_keep_under", "keep_under")):
        if recipe.get(field):
            if scaled:
                raise ValueError(f"{poly}: {field} with a build scale is not handled")
            recipe = dict(recipe)
            parts = []
            for other in recipe[field]:
                name, off = (other, [0.0, 0.0, 0.0]) if isinstance(other, str) else (other["poly"], other["offset"])
                parts.append(export_triangles(exports, name) + np.array([off[0], -off[2], off[1]], dtype=np.float64))
            recipe[key] = np.concatenate(parts)
    # L11b: `keep_seams`' neighbours likewise, each kept apart (its open
    # edges are its own).
    if recipe.get("keep_seams"):
        if scaled:
            raise ValueError(f"{poly}: keep_seams with a build scale is not handled")
        recipe = dict(recipe)
        recipe["_keep_seams"] = []
        for other in recipe["keep_seams"]:
            name, off = (other, [0.0, 0.0, 0.0]) if isinstance(other, str) else (other["poly"], other["offset"])
            recipe["_keep_seams"].append(
                export_triangles(exports, name) + np.array([off[0], -off[2], off[1]], dtype=np.float64))
    for c in blocks:
        collection.objects.link(c)
        c.parent = rroot
        if scaled:
            scale_mesh(c.data, blender_scale)
        if recipe.get("style") == "ground":
            carve_ground(c, recipe, stats)
        else:
            carve_object(c, recipe, stats)
        if scaled:
            scale_mesh(c.data, 1.0 / blender_scale, divide_by=blender_scale)
    rroot["format"] = REMAKE_FORMAT
    rroot["version"] = REMAKE_VERSION
    rroot["poly"] = extras["poly"]
    rroot["geometry_key"] = extras["geometry_key"]
    rroot["units_per_metre"] = 100
    rroot["basis"] = ("the archive's placement basis, as the export: x right, y up, z the authored z "
                      "negated. Mesh data in archive units; this node's scale makes metres")
    rroot["source"] = "W3s sheet detail pass, tools/remake/world_sheet_detail.py"
    rroot["limit"] = "the original's surface: carved inward only; the border pinned"
    return path, extras, original, rroot, blocks, stats


def export_package(out_dir, rroot, blocks, extras, export_path, recipe, stats, provenance):
    key = extras["geometry_key"]
    folder = out_dir / "packages" / f"{extras['poly'].lower()}-{key[:16]}"
    folder.mkdir(parents=True, exist_ok=False)
    bpy.ops.object.select_all(action="DESELECT")
    for o in [rroot] + blocks:
        o.hide_set(False)
        o.select_set(True)
    bpy.context.view_layer.objects.active = rroot
    glb = folder / "model.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(glb), export_format="GLB", export_yup=True, export_apply=False,
        export_normals=True, export_texcoords=True, export_attributes=False,
        export_extras=True, export_materials="EXPORT", export_image_format="NONE",
        use_selection=True, check_existing=False)
    materials = {}
    for o in blocks:
        for m in o.data.materials:
            if m is not None:
                materials[m.name] = {k: w3.plain(m[k]) for k in m.keys()}
    triangles = w3.triangles_of(blocks)
    manifest = {
        "format": REMAKE_FORMAT,
        "version": REMAKE_VERSION,
        "poly": extras["poly"],
        "geometry_key": key,
        "role": extras.get("role"),
        "colliders": w3.plain(extras.get("colliders", [])),
        "kinds": extras.get("kinds"),
        "limit": "the original's surface: every vertex on it or behind it; the border pinned",
        "blocks": [b.name for b in blocks],
        "far_alternatives": "not remade: the world's far levels of detail stay the original's",
        "triangles": triangles,
        "archive_triangles": stats.get("triangles_in"),
        "collision": {
            "relief_rule_off": "the original's: the sheet's own archive triangles "
                               f"({stats.get('triangles_in')}), as today; only the drawing changes",
            "relief_rule_on_w5": {
                "what": "the remade sheet's own triangles: every triangle of model.glb's drawn "
                        "blocks, in archive units under the root, placed as the original is",
                "triangles": triangles,
                "note": "W5 decides whether the simulation takes these as they are or a reduced "
                        "set; `world-sheet-check` prints their positions' SHA-256",
            },
        },
        "materials": materials,
        "recipe": recipe,
        "stats": stats,
        "source_export": export_path.name,
        "provenance": provenance,
        "images": "none: each material slot is named by its image's pixel key, and the client "
                  "binds the player's own image (or stream T's remake) by that key",
    }
    (folder / "remake.json").write_text(json.dumps(manifest, indent=2, default=str), encoding="utf-8")
    return folder, manifest


def one_sheet(entry, recipes, exports, table, out_dir, provenance):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    cache = {}
    recipe = merged(recipes, entry)
    poly = entry["poly"]
    col = bpy.data.collections.new(f"remade {poly}")
    bpy.context.scene.collection.children.link(col)
    path, extras, original, rroot, blocks, stats = build(poly, recipe, exports, table, col, cache)
    folder, manifest = export_package(out_dir, rroot, blocks, extras, path, recipe, stats, provenance)
    log(f"{poly}: {manifest['archive_triangles']} archive triangles -> {manifest['triangles']}; "
        f"carve up to {stats['carve_max_m']:.2f} m, mean {stats['carve_mean_m']:.2f} m; "
        f"border {stats['border_m']:.0f} m ({stats['floor_border_m']:.0f} m on the floor); "
        f"package {folder.name}")
    blend = out_dir / "blend" / f"{poly.lower()}.blend"
    blend.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.file.pack_all()
    bpy.ops.wm.save_as_mainfile(filepath=str(blend))
    return {"poly": poly, "package": folder.relative_to(out_dir).as_posix(),
            "blend": blend.relative_to(out_dir).as_posix(),
            "triangles": manifest["triangles"], "archive_triangles": manifest["archive_triangles"],
            "stats": stats}


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    only = None
    if "--only" in argv:
        i = argv.index("--only")
        only = {p.strip().upper() for p in argv[i + 1].split(",")}
        del argv[i:i + 2]
    markers = None
    if "--markers" in argv:
        # L8: `mercs-remake world-sheet-check --markers` writes, per POLY,
        # every marker and spawn of every scene that places it, in the
        # sheet's own glTF model space (archive units, y up); a ground
        # recipe clears its carve round them. One file per scene, comma
        # separated: a shared block keeps clear of every scene's.
        i = argv.index("--markers")
        markers_paths = [Path(a).resolve() for a in argv[i + 1].split(",")]
        markers = {}
        structures = {}
        # L11: each file's scene, for a sheet that keeps clear of some
        # scenes' points only (`marker_scenes`, `structure_scenes`).
        markers_by_scene = {}
        structures_by_scene = {}
        for path in markers_paths:
            for poly, entry in json.loads(path.read_text(encoding="utf-8")).items():
                markers.setdefault(poly, []).extend(entry.get("model", []))
                markers_by_scene.setdefault(poly, {}).setdefault(entry.get("scene"), []).extend(
                    entry.get("model", []))
                # L9a: the structures standing over the sheet, footprints
                # sampled every 2 m (absent from L8's files).
                if entry.get("structures_model"):
                    structures.setdefault(poly, []).extend(entry["structures_model"])
                    structures_by_scene.setdefault(poly, {}).setdefault(entry.get("scene"), []).extend(
                        entry["structures_model"])
        del argv[i:i + 2]
    if len(argv) != 4:
        print(__doc__)
        os._exit(2)
    recipes_path, exports, families_path, out = (Path(a).resolve() for a in argv)
    if out.exists():
        print(f"{out} exists; this writes into a new folder")
        os._exit(2)
    out.mkdir(parents=True)
    recipes = json.loads(recipes_path.read_text(encoding="utf-8"))
    table = w3.families(families_path)
    provenance = {
        "script_sha256": w3.file_sha256(__file__),
        "helpers_sha256": w3.file_sha256(w3.__file__),
        "recipes_sha256": w3.file_sha256(recipes_path),
        "families_sha256": w3.file_sha256(families_path),
        "blender": bpy.app.version_string,
        "exports": str(exports),
    }
    if markers is not None:
        provenance["markers_sha256"] = [w3.file_sha256(path) for path in markers_paths]
    summary = {"provenance": provenance, "sheets": []}
    failed = 0
    entries = [e for e in recipes["sheets"] if only is None or e["poly"].upper() in only]
    if markers is not None:
        for e in entries:
            # glTF model space (x, y up, z) to Blender's (x, -z, y): the
            # ground plane's (x, -z).
            points = markers.get(e["poly"].upper(), [])
            # L11: `marker_scenes` / `structure_scenes` name the scenes whose
            # markers and spawns / structures stand on this sheet (spa3's
            # actors stand in the cave 106 m under the station's deck, and
            # the plate on the deck stands 54 m and more over the cave's
            # roof and floor, which lie under both in plan). Absent, every
            # scene's, as before.
            if "marker_scenes" in e:
                by = markers_by_scene.get(e["poly"].upper(), {})
                points = [q for s in e["marker_scenes"] for q in by.get(s, [])]
            e["_markers"] = [[q[0], -q[2]] for q in points]
            standing = structures.get(e["poly"].upper(), [])
            if "structure_scenes" in e:
                by = structures_by_scene.get(e["poly"].upper(), {})
                standing = [q for s in e["structure_scenes"] for q in by.get(s, [])]
            if standing:
                e["_structures"] = [[q[0], -q[2]] for q in standing]
    for entry in entries:
        try:
            summary["sheets"].append(one_sheet(entry, recipes, exports, table, out, provenance))
        except Exception:
            failed += 1
            print(f"{entry['poly']}: FAILED")
            traceback.print_exc()
    (out / "summary.json").write_text(json.dumps(summary, indent=2, default=str), encoding="utf-8")
    if failed or not entries:
        print(f"world_sheet_detail: {failed} of {len(entries)} sheets FAILED")
        sys.stdout.flush()
        os._exit(1)
    print(f"world_sheet_detail: {len(entries)} sheets, all built")
    sys.stdout.flush()


if __name__ == "__main__":
    main()
