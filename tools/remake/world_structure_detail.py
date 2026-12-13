"""The structures' detail pass (stream W, task W3:
docs/PLAN_ENHANCED_WORLD_AND_VR.md; docs/world-assets/detail.md).

    blender -b --factory-startup --python tools/remake/world_structure_detail.py -- \
        <recipes.json> <exports folder> <families.csv> <new output folder> [--only <poly>,...]

    mercs-remake world-box-check <exports folder> <output folder>/packages --csv <file>

The exports are what `mercs-remake world-export` writes (one world block per
.glb, archive units under a root scaled 0.01; `docs/world-assets/export.md`).
The recipes (`tools/remake/world_detail/recipes.json`) say which structures
to remake, what each original image paints (its windows, bands, trim and
vents, in texel coordinates), and how deep each is cut. The families table is
stream T's (`crates/mercs-texgen/data/families.csv`, T2), keyed by the
image's pixel key.

For every structure in the recipes, and its destroyed form, in one Blender
process:

1. Import the export. Rename the original's objects `orig.<name>` and keep
   them, hidden from the package, for the review renders.
2. Copy the drawn blocks (the nearest alternative and every part; the far
   alternatives are left to the original). Weld the copy, and join each
   archive face back from its triangles by the `_FACE` attribute, so the
   detail works on the faces the game draws.
3. Give every material slot the name of its image's **pixel key** (stream
   T's), and the image as a placeholder albedo; a face with no image is
   `flat.<surface word>`. The slot carries the image's name, its family and
   material from T2's table, and its surface words.
4. Detail, every step of it **inward** from the original surface, so the
   remake stays inside the original's box (the collider of kinds 0 and 1)
   and on or behind its faces (the collider of kinds 2 and 7):
   - the painted layout cut in: each face is cut along the edges of what its
     image paints (`images` in the recipes), mapped through the face's own
     texture mapping, and each feature recessed by its depth, with a flush
     frame where it has one (windows, doors, light bands, vents, panels
     between trim);
   - a panel grid on the large faces an image paints no layout on;
   - roofs: a parapet and a recessed deck with plant on it, every top below
     the original roof;
   - the original's sharp edges bevelled;
   - a recipe's `fill` (off unless named; `fill_pass`): a slab between a
     deck's two edge girders, with an image of its own on top and under.
5. Package it: `packages/<poly>-<first 16 digits of the geometry key>/`
   with `model.glb` (y-up, archive units under a root scaled 0.01, normals
   and UVs, materials named by pixel key, **no images**) and `remake.json`.
6. Render the original and the remake from the same cameras, intact and
   destroyed, into `renders/<structure>/` (`world_detail_sheet.py` lays them
   out), and save `blend/<structure>.blend`: the original and the remake,
   intact and destroyed, one collection each, with the placeholder images.

Blender exits 0 when a script raises, so this prints a closing line,
`world_structure_detail: N structures, all built`, and leaves through
os._exit(1) on any failure. Check the exit status and grep for Traceback.
"""
import csv
import hashlib
import json
import math
import os
import random
import struct
import sys
import traceback
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(line_buffering=True)

EXPORT_FORMAT = "openmercs-world-block"
REMAKE_FORMAT = "openmercs-world-remake"
REMAKE_VERSION = 1
UNIT_SCALE = 0.01
# Archive units per metre: the mesh data is in archive units.
M = 100.0
# Corners closer than this (archive units) are one vertex.
WELD = 0.5
UP = Vector((0.0, 0.0, 1.0))


def log(*a):
    print(*a, flush=True)


# --- reading the export -----------------------------------------------------

def glb_json(path):
    data = Path(path).read_bytes()
    length, kind = struct.unpack_from("<I4s", data, 12)
    if data[:4] != b"glTF" or kind != b"JSON":
        raise ValueError(f"{path} is not a binary glTF with a JSON chunk")
    return json.loads(data[20:20 + length])


def export_root(document):
    nodes = document["nodes"]
    root = nodes[document["scenes"][document.get("scene", 0)]["nodes"][0]]
    extras = root.get("extras", {})
    if extras.get("format") != EXPORT_FORMAT:
        raise ValueError("not a world-export file")
    if "geometry_key" not in extras:
        raise ValueError("the export carries no geometry_key; re-export with W3's mercs-remake")
    return root, extras


def box_in_blender(extras_box):
    """An export box (archive units, glTF y-up) as Blender local archive units
    (x, -z, y)."""
    lo, hi = extras_box["min"], extras_box["max"]
    a = (lo[0], -hi[2], lo[1])
    b = (hi[0], -lo[2], hi[1])
    return Vector(a), Vector(b)


def find_export(exports, poly):
    hits = [p for p in Path(exports).rglob("*.glb")
            if p.stem.split("-", 1)[-1].lower() == poly.lower()]
    if len(hits) != 1:
        raise ValueError(f"{poly}: {len(hits)} exports under {exports}")
    return hits[0]


def families(path):
    out = {}
    with open(path, newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            out[row["key"]] = row
    return out


# --- the import -------------------------------------------------------------

def import_export(path, tag):
    """Import one export; return its root object and the drawn block objects.
    Every imported object is renamed `<tag>.<name>`."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    new = [o for o in bpy.data.objects if o not in before]
    root = next(o for o in new if o.parent is None and o.get("format") == EXPORT_FORMAT)
    for o in new:
        o["source_name"] = o.name
        o.name = f"{tag}.{o.name}"
    drawn = [o for o in new if o.type == "MESH" and o.get("drawn")]
    drawn.sort(key=lambda o: o["source_name"])
    return root, new, drawn


def material_key(material):
    return material.get("pixel_key")


def remade_material(original, table, cache):
    """The remake's slot for an original material: named by pixel key."""
    key = material_key(original)
    word = int(original.get("surface_word", 0))
    name = key if key else f"flat.{word:04x}"
    if name in cache:
        m = cache[name]
        words = list(m["surface_words"])
        if word not in words:
            m["surface_words"] = words + [word]
        return m
    m = original.copy()
    m.name = name
    for k in list(m.keys()):
        del m[k]
    m["surface_words"] = [word]
    if key:
        row = table.get(key, {})
        m["pixel_key"] = key
        m["image"] = original.get("cel", "")
        m["family"] = row.get("family", "unclassified")
        m["kind"] = row.get("kind", "")
        m["material"] = row.get("material", "")
        m["broad_colour"] = row.get("broad_colour", "")
        m["placeholder"] = "the original image as albedo until stream T fills this slot"
    else:
        m["family"] = "flat"
        m["placeholder"] = "a flat face: the client colours it by class"
    cache[name] = m
    return m


# --- topology ---------------------------------------------------------------

def split_two_sided(bm, face_layer, uv_layer):
    """Take out the back of every two-sided face, to put back at the end.

    The archive makes a face two-sided by authoring it twice on the same
    corners, once in each winding (W2 found it in `tl1wreka` and
    `tl1solaa`). A weld leaves one face per vertex set, so the back would be
    lost: invisible in a render that draws both sides of a face, and a hole
    in the game, which culls back faces. So the back is set aside before the
    weld, its front is left without detail (there is no room behind a face
    with another face on it), and the back comes back unchanged. (No
    structure in the first batch has one; the weld's area guard and the
    coverage check below would catch a lost face either way.)

    Returns the front faces' archive ids, the backs' triangles and the
    backs' archive ids."""
    bm.normal_update()
    groups = {}
    for f in bm.faces:
        groups.setdefault(f[face_layer], []).append(f)
    by_corners = {}
    for fid, faces in groups.items():
        key = frozenset(tuple(round(c, 1) for c in v.co) for f in faces for v in f.verts)
        by_corners.setdefault(key, []).append(fid)
    fronts, backs, back_ids = set(), [], set()
    doomed = []
    for fids in by_corners.values():
        if len(fids) != 2:
            continue
        a, b = (groups[fid] for fid in fids)
        if a[0].normal.dot(b[0].normal) > -0.99:
            continue
        fronts.add(fids[0])
        back_ids.add(fids[1])
        for f in b:
            backs.append((f.material_index,
                          [(v.co.copy(), loop[uv_layer].uv.copy() if uv_layer else None)
                           for v, loop in zip(f.verts, f.loops)]))
            doomed.append(f)
    if doomed:
        bmesh.ops.delete(bm, geom=doomed, context="FACES")
    return fronts, backs, back_ids


def own_ids_for_reversed_triangles(bm, face_layer):
    """Give every triangle that is the reverse of another archive face's
    triangle, inside an archive face of more than one triangle, an archive id
    of its own, so `split_two_sided` pairs it.

    The recipes' `"two_sided": "triangles"` (off unless a recipe names it):
    the wrecked liner's `tl1wreka` authors its two-sided face as one triangle
    (archive face 58) and the reverse of it as the first triangle of a quad
    (face 59, fanned to two). Paired by whole faces' corners, 3 corners
    against 4, nothing is found, and the weld then drops one of the two
    triangles on the same corners: 409 m2 lost. Returns how many were given
    an id of their own."""
    bm.normal_update()
    size = {}
    for f in bm.faces:
        size[f[face_layer]] = size.get(f[face_layer], 0) + 1
    by_corners = {}
    for f in bm.faces:
        if len(f.verts) != 3:
            continue
        key = frozenset(tuple(round(c, 1) for c in v.co) for v in f.verts)
        by_corners.setdefault(key, []).append(f)
    # In mesh order: a new id must not depend on a set's iteration.
    next_id = max(size, default=-1) + 1
    moved = 0
    for f in bm.faces:
        if len(f.verts) != 3 or size[f[face_layer]] < 2:
            continue
        key = frozenset(tuple(round(c, 1) for c in v.co) for v in f.verts)
        if any(g is not f and g[face_layer] != f[face_layer] and g.normal.dot(f.normal) < -0.99
               for g in by_corners[key]):
            size[f[face_layer]] -= 1
            f[face_layer] = next_id
            size[next_id] = 1
            next_id += 1
            moved += 1
    return moved


def with_edge_points(bm, corners):
    """A restored back's corners with, along each edge, a corner wherever the
    detailed mesh has a vertex on that edge, at that vertex's own position:
    so the back meets its neighbours vertex for vertex, as the original did.

    With `"two_sided": "triangles"`: on `tl1wreka` the back's edge is also an
    edge of the rest of its quad, which the painted layout cuts; restored on
    its three corners alone, the back's 47.8 m edge was a crack, open to
    `world-sheet-check`'s border by exact bits."""
    out = []
    count = len(corners)
    for i in range(count):
        (a, ua), (b, ub) = corners[i], corners[(i + 1) % count]
        out.append((a, ua))
        ab = b - a
        length2 = ab.length_squared
        if length2 <= 0.0:
            continue
        mids = {}
        for v in bm.verts:
            t = (v.co - a).dot(ab) / length2
            if 1e-6 < t < 1.0 - 1e-6 and (a + ab * t - v.co).length < 0.05:
                mids.setdefault(tuple(v.co), t)
        for co, t in sorted(mids.items(), key=lambda item: (item[1], item[0])):
            out.append((Vector(co), ua.lerp(ub, t) if ua is not None else None))
    return out


def restore_two_sided(bm, backs, uv_layer, edge_points=False):
    for material, corners in backs:
        if edge_points:
            corners = with_edge_points(bm, corners)
        verts = [bm.verts.new(co) for co, _ in corners]
        f = bm.faces.new(verts)
        f.material_index = material
        if uv_layer:
            for loop, (_, uv) in zip(f.loops, corners):
                loop[uv_layer].uv = uv


def coverage_samples(bm, face_layer):
    """Points on every original face, each with the face's normal: the
    centre of each triangle and a point toward each corner."""
    out = []
    for f in bm.faces:
        if f.calc_area() < 1.0:
            continue
        c = f.calc_center_median()
        n = f.normal.copy()
        out.append((f[face_layer], c.copy(), n))
        for v in f.verts:
            out.append((f[face_layer], c.lerp(v.co, 0.6), n))
    return out


def uncovered_samples(bm, samples, plane=0.02):
    """The samples the remake does not cover from their front: a ray from
    just in front of the original face, back along it, must first meet a face
    of the remake that looks the same way, within the deepest recess.

    `plane` (archive units) is how near the face met from behind another,
    looking this way, must lie to count as one slab drawn both ways. The
    recipes' `coverage_plane` (metres; off unless a recipe names it) widens
    it: the wrecked liner's `tl1wrekb` authors two RUBBLE slivers of its cut
    end (archive faces 17 and 18) looking apart on one edge, the third
    corner of one 4.1 mm off the other's plane, so they cross; the original
    itself is met from behind there, 2.4 mm in front of the face sampled."""
    bm.normal_update()
    tree = BVHTree.FromBMesh(bm)
    out = []
    for fid, p, n in samples:
        # Reach past the deepest cut: a roof's deck sinks 0.8 m.
        hit = tree.ray_cast(p + n * 1.0, -n, 1.0 + 1.5 * M)
        if hit[0] is None:
            out.append((fid, [round(c) for c in p]))
        elif hit[1].dot(n) <= 0.0 and not any(
                normal.dot(n) > 0.5 for _, normal, _, _ in tree.find_nearest_range(hit[0], plane)):
            # Met from behind, and no face on that plane looks this way (two
            # faces on one plane looking apart are a slab drawn both ways).
            out.append((fid, [round(c) for c in p]))
    return out


def archive_faces(bm, face_layer):
    """Weld, then join each archive face's triangles back into one face.
    Returns (faces before, faces after, edges dissolved, area before, area after)."""
    before = len(bm.faces)
    area_before = sum(f.calc_area() for f in bm.faces)
    bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=WELD)
    joined = 0
    by_face = {}
    for f in bm.faces:
        by_face.setdefault(f[face_layer], []).append(f)
    for fid, group in by_face.items():
        if len(group) < 2:
            continue
        # Join only a flat fan: a face whose fan triangles face different
        # ways stays as its triangles, with no detail.
        n0 = group[0].normal
        if any(f.normal.dot(n0) < 0.9999 for f in group):
            continue
        # In mesh order, never a set's: a set of mesh elements iterates by
        # address, and two runs then cut and join the same faces differently.
        inner = {}
        members = set(group)
        for f in group:
            for e in f.edges:
                if len(e.link_faces) == 2 and all(g in members for g in e.link_faces):
                    inner[e] = None
        if inner:
            # use_verts would also dissolve a corner only two edges meet, which
            # on an open mesh (a hangar's strut) is a real corner: 97 m2 lost.
            res = bmesh.ops.dissolve_edges(bm, edges=list(inner), use_verts=False,
                                           use_face_split=False)
            joined += len(inner)
            for f in res["region"]:
                f[face_layer] = fid
    area_after = sum(f.calc_area() for f in bm.faces)
    return before, len(bm.faces), joined, area_before, area_after


# --- the painted layout -----------------------------------------------------

class FaceMap:
    """A planar face's texture mapping: plane coordinates (s, t) about an
    origin, and the affine map from them to Blender UV, and back."""

    def __init__(self, face, uv_layer):
        n = face.normal.normalized()
        horizontal = UP.cross(n)
        if horizontal.length < 1e-6:
            horizontal = Vector((1.0, 0.0, 0.0))
        self.e1 = horizontal.normalized()
        self.e2 = n.cross(self.e1).normalized()
        self.n = n
        self.o = face.calc_center_median()
        pts, uvs = [], []
        for loop in face.loops:
            d = loop.vert.co - self.o
            pts.append((d.dot(self.e1), d.dot(self.e2)))
            uvs.append(tuple(loop[uv_layer].uv) if uv_layer is not None else (0.0, 0.0))
        self.pts = pts
        # `ok`: the texture mapping is usable (a flat face has none); the
        # plane frame always is.
        self.ok = False
        # Least squares u = a s + b t + c, v = d s + e t + f.
        sxx = sxy = syy = sx = sy = 0.0
        k = len(pts)
        for s, t in pts:
            sxx += s * s
            sxy += s * t
            syy += t * t
            sx += s
            sy += t
        A = Matrix(((sxx, sxy, sx), (sxy, syy, sy), (sx, sy, float(k))))
        if abs(A.determinant()) < 1e-9:
            return
        Ai = A.inverted()
        coef = []
        for c in range(2):
            bx = sum(p[0] * q[c] for p, q in zip(pts, uvs))
            by = sum(p[1] * q[c] for p, q in zip(pts, uvs))
            b1 = sum(q[c] for q in uvs)
            coef.append(Ai @ Vector((bx, by, b1)))
        self.u = coef[0]
        self.v = coef[1]
        J = Matrix(((self.u[0], self.u[1]), (self.v[0], self.v[1])))
        if abs(J.determinant()) < 1e-12:
            return
        self.Ji = J.inverted()
        self.ok = True

    def plane(self, p):
        d = p - self.o
        return d.dot(self.e1), d.dot(self.e2)

    def uv_at(self, p):
        s, t = self.plane(p)
        return (self.u[0] * s + self.u[1] * t + self.u[2],
                self.v[0] * s + self.v[1] * t + self.v[2])

    def grad(self, which):
        """The 3D direction in which u (0) or v (1) grows, and its rate per
        archive unit."""
        c = self.u if which == 0 else self.v
        g = self.e1 * c[0] + self.e2 * c[1]
        return g

    def uv_range(self):
        us, vs = [], []
        for s, t in self.pts:
            us.append(self.u[0] * s + self.u[1] * t + self.u[2])
            vs.append(self.v[0] * s + self.v[1] * t + self.v[2])
        return min(us), max(us), min(vs), max(vs)

    def point_for(self, which, value):
        """A point in 3D on the line where u (or v) equals `value`."""
        g = self.grad(which)
        c = self.u if which == 0 else self.v
        # Along the gradient from the origin: value = c2 + |g|^2 * k.
        k = (value - c[2]) / max(g.length_squared, 1e-18)
        return self.o + g * k


def texel(uv, size):
    """Blender UV to texel coordinates, x right and y down within the tile."""
    w, h = size
    x = (uv[0] % 1.0) * w
    y = ((1.0 - uv[1]) % 1.0) * h
    return x, y


def cut_lines(fmap, rects, size):
    """The (which, value) lines along every rectangle edge, over every tile
    the face spans."""
    w, h = size
    u0, u1, v0, v1 = fmap.uv_range()
    lines = set()
    for r in rects:
        x0, y0, x1, y1 = r["rect"]
        for x in (x0, x1):
            if x % w == 0:
                continue
            for k in range(math.floor(u0) - 1, math.ceil(u1) + 1):
                u = k + x / w
                if u0 + 1e-6 < u < u1 - 1e-6:
                    lines.add((0, round(u, 9)))
        for y in (y0, y1):
            if y % h == 0:
                continue
            for k in range(math.floor(v0) - 1, math.ceil(v1) + 1):
                v = k + 1.0 - y / h
                if v0 + 1e-6 < v < v1 - 1e-6:
                    lines.add((1, round(v, 9)))
    return sorted(lines)


def in_rect(x, y, rect, size):
    x0, y0, x1, y1 = rect
    w, h = size
    for dx in (0, w, -w):
        for dy in (0, h, -h):
            if x0 <= x + dx <= x1 and y0 <= y + dy <= y1:
                return True
    return False


def faces_of(bm, layer, fid):
    return [f for f in bm.faces if f[layer] == fid]


def bisect(bm, faces, co, no):
    if not faces:
        return
    edges = dict.fromkeys(e for f in faces for e in f.edges)
    verts = dict.fromkeys(v for f in faces for v in f.verts)
    bmesh.ops.bisect_plane(bm, geom=list(faces) + list(edges) + list(verts),
                           dist=0.01, plane_co=co, plane_no=no)


def margin_inside(face_poly, fmap, p, margin):
    """Whether plane point p lies at least `margin` inside the convex polygon
    (in plane coordinates, counter-clockwise about the normal)."""
    s, t = fmap.plane(p)
    n = len(face_poly)
    for i in range(n):
        a = face_poly[i]
        b = face_poly[(i + 1) % n]
        ex, ey = b[0] - a[0], b[1] - a[1]
        length = math.hypot(ex, ey)
        if length < 1e-9:
            continue
        # Inward normal of a counter-clockwise polygon is (-ey, ex).
        d = ((s - a[0]) * -ey + (t - a[1]) * ex) / length
        if d < margin - 1e-6:
            return False
    return True


class Room:
    """How far behind a face the detail may cut: inside the limit box, and
    no further than halfway to the next surface of the original behind it.

    The second bound is for thin and two-sided walls (an open hangar's skin
    is a face each way on one plane): pushed back by its full depth, a recess
    in the inner face would come out through the outer one, and past the box
    where the outer face is on it."""

    def __init__(self, lo, hi, bm):
        self.lo = lo
        self.hi = hi
        self.bvh = BVHTree.FromBMesh(bm)

    def depth(self, points, n, want):
        allowed = want
        back = -n
        for p in points:
            for axis in range(3):
                d = back[axis]
                if d > 1e-9:
                    allowed = min(allowed, (self.hi[axis] - p[axis]) / d)
                elif d < -1e-9:
                    allowed = min(allowed, (self.lo[axis] - p[axis]) / d)
            allowed = min(allowed, self.behind(p, n, want * 2.0 + 1.0) * 0.5)
        return max(allowed, 0.0)

    def behind(self, p, n, reach):
        """How far behind p, along -n, the nearest face of the original
        that looks the other way lies. The ray starts just in front of the
        face and passes faces looking the same way (the face itself), so a
        face on the same plane looking the other way (a wreck's slab, drawn
        from both sides by two different faces) counts at distance zero."""
        start = 0.5
        origin = p + n * start
        travelled = 0.0
        for _ in range(8):
            hit = self.bvh.ray_cast(origin, -n, reach + start - travelled)
            if hit[0] is None:
                return reach
            travelled += hit[3]
            # Facing back at the face (not a neighbour met edge-on at a
            # corner, which a ray from a panel's corner grazes).
            if hit[1].dot(n) < -0.5:
                return max(travelled - start, 0.0)
            # A face on this same plane looking the other way: the ray met
            # its twin first and would step past both.
            for _, normal, _, _ in self.bvh.find_nearest_range(hit[0], 0.02):
                if normal.dot(n) < -0.5:
                    return max(travelled - start, 0.0)
            origin = hit[0] - n * 0.01
            travelled += 0.01
        return 0.0


def recess(bm, faces, frame, depth, n=None, room=None, stats=None):
    """Recess `faces` by `depth` (archive units) behind a flush frame of
    width `frame`. Every new vertex is on or behind the faces' plane, and no
    deeper than `room` allows: a feature with less than a third of its depth
    to spare is left flush."""
    if not faces:
        return []
    region = list(faces)
    if room is not None and n is not None and depth > 0:
        points = [v.co.copy() for f in region for v in f.verts]
        allowed = room.depth(points, n, depth)
        if allowed < depth:
            if stats is not None:
                stats["recesses_limited"] = stats.get("recesses_limited", 0) + 1
            if allowed < depth / 3.0:
                return []
            depth = allowed * 0.999
    if frame > 0:
        # No even offset: at an acute corner of a region (a sliver the cuts
        # left) it threw a frame vertex 0.14 m out past the hangar's box.
        bmesh.ops.inset_region(bm, faces=region, thickness=frame, depth=0.0,
                               use_even_offset=False, use_interpolate=True, use_boundary=True)
        region = [f for f in region if f.is_valid]
    if depth > 0:
        sink(bm, region, n if n is not None else region[0].normal.copy(), depth)
    return region


def sink(bm, region, n, depth):
    """Push `region` straight back along -n by `depth`, walled to where it
    was. Not inset_region's own depth: that moves each vertex along its own
    normal, which at an open mesh's boundary (an open hangar's end wall)
    pointed out of the box, 0.2 m past it."""
    bmesh.ops.inset_region(bm, faces=region, thickness=0.0, depth=0.0,
                           use_even_offset=True, use_interpolate=True, use_boundary=True)
    verts = list(dict.fromkeys(v for f in region if f.is_valid for v in f.verts))
    bmesh.ops.translate(bm, vec=-n.normalized() * depth, verts=verts)


# --- the pass ---------------------------------------------------------------

def detail_object(obj, recipe, limit, layout_of, stats, table=None):
    """Detail one block object in place."""
    me = obj.data
    bm = bmesh.new()
    bm.from_mesh(me)
    uv_layer = bm.loops.layers.uv.active
    fl = bm.faces.layers.int.new("archive_face")
    face_attr = bm.verts.layers.float.get("_FACE")
    for f in bm.faces:
        f[fl] = int(round(f.verts[0][face_attr])) if face_attr is not None else f.index
    stats["triangles_in"] = stats.get("triangles_in", 0) + len(bm.faces)
    if recipe.get("two_sided") == "triangles":
        stats["reversed_triangles_own_id"] = own_ids_for_reversed_triangles(bm, fl)
    samples = coverage_samples(bm, fl)
    twins, backs, back_ids = split_two_sided(bm, fl, uv_layer)
    before, after, joined, a0, a1 = archive_faces(bm, fl)
    stats["archive_faces"] = stats.get("archive_faces", 0) + after
    stats["two_sided_backs"] = stats.get("two_sided_backs", 0) + len(backs)
    # The weld must lose no area: a lost face is a hole in the game.
    if abs(a1 - a0) > max(1e-4 * a0, 10.0):
        raise ValueError(f"{obj.name}: the weld changed the area by {(a1 - a0) / (M * M):.3f} m2")
    stats["weld_area_change_m2"] = stats.get("weld_area_change_m2", 0.0) + (a1 - a0) / (M * M)
    room = Room(limit[0], limit[1], bm)

    # The sharp edges of the original, to bevel last.
    sharp_layer = bm.edges.layers.int.new("sharp_original")
    sharp = math.radians(recipe.get("bevel_angle", 25.0))
    for e in bm.edges:
        if len(e.link_faces) == 2 and e.calc_face_angle(0.0) > sharp:
            e[sharp_layer] = 1

    margin = recipe.get("corner_margin", 0.3) * M
    grid = recipe.get("panel_grid")
    roof = recipe.get("roof")
    # The recipes' `floor_flush` (metres; off unless a recipe names it): a
    # face lying on the floor stays flush (see `on_floor`).
    floor_band = recipe.get("floor_flush")
    floor_band = None if floor_band is None else floor_band * M
    # Faces a painted feature took: the panel grid leaves them alone.
    claimed = bm.faces.layers.int.new("claimed")
    fids = sorted({f[fl] for f in bm.faces})
    for fid in fids:
        faces = faces_of(bm, fl, fid)
        if len(faces) != 1 or fid in twins:
            continue
        face = faces[0]
        mat = obj.material_slots[face.material_index].material if obj.material_slots else None
        key = mat.get("pixel_key") if mat else None
        layout = layout_of.get(key) if key else None
        area_m2 = face.calc_area() / (M * M)
        fmap = FaceMap(face, uv_layer)
        # A roof: a level face looking up. Everything the roof pass adds
        # sits at or below the face, so it need not be the building's top.
        is_top = face.normal.dot(UP) > 0.99
        # The corners before any cut; counter-clockwise about the normal, so
        # counter-clockwise in the map's (s, t) too (e1 x e2 = n).
        corners = [v.co.copy() for v in face.verts]
        poly = [fmap.plane(c) for c in corners]
        if floor_band is not None and on_floor(corners, limit, floor_band):
            stats["floor_faces_flush"] = stats.get("floor_faces_flush", 0) + 1
            continue
        if roof and is_top and area_m2 >= roof.get("min_area", 30.0) and poly is not None:
            stats["roofs"] = stats.get("roofs", 0) + 1
            roof_pass(bm, face, roof, fl, fid, room, stats)
            continue
        if layout and fmap.ok:
            size = (layout["width"], layout["height"])
            feats = layout["features"]
            for which, value in cut_lines(fmap, feats, size):
                no = fmap.grad(which).normalized()
                bisect(bm, faces_of(bm, fl, fid), fmap.point_for(which, value), no)
            if margin > 0:
                n = len(poly)
                for i in range(n):
                    a = corners[i]
                    b = corners[(i + 1) % n]
                    edge = (b - a)
                    if edge.length < 1e-6:
                        continue
                    inward = fmap.n.cross(edge).normalized()
                    bisect(bm, faces_of(bm, fl, fid), a + inward * margin, inward)
            groups = {}
            for f in faces_of(bm, fl, fid):
                c = f.calc_center_median()
                if not margin_inside(poly, fmap, c, margin):
                    continue
                x, y = texel(fmap.uv_at(c), size)
                for k, feat in enumerate(feats):
                    if in_rect(x, y, feat["rect"], size):
                        groups.setdefault(k, []).append(f)
                        break
            for k, fs in sorted(groups.items()):
                feat = feats[k]
                for f in fs:
                    f[claimed] = 1
                recess(bm, fs, feat.get("frame", 0.0) * M, feat.get("depth", 0.0) * M,
                       fmap.n, room, stats)
                stats.setdefault("features", {}).setdefault(feat["kind"], 0)
                stats["features"][feat["kind"]] += 1
        # The grid is for faces the painted layout left plain.
        took = any(f[claimed] for f in faces_of(bm, fl, fid))
        if grid and not took and area_m2 >= grid.get("min_area", 12.0) and (
                "*" in grid.get("images", []) or (key or "flat") in grid.get("images", [])):
            panel_grid(bm, fmap, grid, fl, fid, poly, claimed, room, stats)

    # Bevel what was sharp in the original.
    width = recipe.get("bevel", 0.08) * M
    edges = [e for e in bm.edges if e.is_valid and e[sharp_layer] == 1 and len(e.link_faces) == 2]
    if edges and width > 0:
        bmesh.ops.bevel(bm, geom=edges, offset=width, offset_type="OFFSET",
                        segments=recipe.get("bevel_segments", 2), profile=0.5,
                        affect="EDGES", clamp_overlap=True, harden_normals=False)
        stats["bevelled_edges"] = stats.get("bevelled_edges", 0) + len(edges)
    restore_two_sided(bm, backs, uv_layer, edge_points=recipe.get("two_sided") == "triangles")
    fill = recipe.get("fill")
    if fill:
        fill_pass(bm, obj, fill, limit, uv_layer, table, stats)
    # A two-sided face's two sides are on one plane, where a ray may meet
    # either first; both are the original's, untouched, so they are left out.
    plane = recipe.get("coverage_plane")
    uncovered = uncovered_samples(
        bm, [x for x in samples if x[0] not in twins and x[0] not in back_ids],
        *(() if plane is None else (plane * M,)))
    stats["coverage_samples"] = stats.get("coverage_samples", 0) + len(samples)
    if uncovered:
        raise ValueError(f"{obj.name}: {len(uncovered)} points of the original's faces are not "
                         f"covered from their front by the remake, e.g. {uncovered[:3]}")
    bm.faces.layers.int.remove(fl)
    bm.faces.layers.int.remove(claimed)
    bm.edges.layers.int.remove(sharp_layer)
    bm.to_mesh(me)
    bm.free()
    for a in [a for a in me.attributes if a.name.startswith("_")]:
        me.attributes.remove(a)
    me.update()
    for p in me.polygons:
        p.use_smooth = True
    me.set_sharp_from_angle(angle=math.radians(recipe.get("smooth_angle", 35.0)))


def fill_material(key, table, like):
    """The remake's slot for an image named by pixel key, for a slab the
    original does not have: the slot already made for the key, else a plain
    one carrying the table's family, material and broad colour (the client
    binds the mission's image by the key, as for every slot; no image is
    packaged). `like` is a slot of the remake, whose settings a new one
    takes."""
    found = bpy.data.materials.get(key)
    if found is not None:
        return found
    row = table.get(key)
    if row is None:
        raise ValueError(f"fill: {key} is not in the families table")
    m = like.copy() if like is not None else bpy.data.materials.new(key)
    m.name = key
    for k in list(m.keys()):
        del m[k]
    m["surface_words"] = []
    m["pixel_key"] = key
    m["image"] = row.get("names", "")
    m["family"] = row.get("family", "unclassified")
    m["kind"] = row.get("kind", "")
    m["material"] = row.get("material", "")
    m["broad_colour"] = row.get("broad_colour", "")
    m["placeholder"] = "a slab the original does not have: the colour of the image, until the client binds it"
    colour = row.get("broad_colour", "#808080").lstrip("#")
    rgb = [int(colour[i:i + 2], 16) / 255.0 for i in (0, 2, 4)]
    rgb = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in rgb]
    m.use_nodes = True
    tree = m.node_tree
    for node in [n for n in tree.nodes if n.type == "TEX_IMAGE"]:
        tree.nodes.remove(node)
    bsdf = next((n for n in tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if bsdf is not None:
        for link in list(bsdf.inputs["Base Color"].links):
            tree.links.remove(link)
        bsdf.inputs["Base Color"].default_value = (rgb[0], rgb[1], rgb[2], 1.0)
    return m


def fill_pass(bm, obj, fill, limit, uv_layer, table, stats):
    """The recipes' `fill` (off unless a recipe names it): a slab over a
    deck's inner plan, between its two edge girders, the whole length of the
    girders. The archive's deck `S_1IVABG` has no slab: two box girders and a
    lattice of thin strips in the plane of their tops, 19 % of the strip
    between them (world-remake-8, lane d-deck).

    `fill` carries: `top` and `under`, each `{"key": <image's pixel key>,
    "metres": [along, across]}` (metres of the world a tile of the image
    spans, along x and along y); `thickness` (metres); `cell` (metres a quad
    spans along x); `overlap` (metres the slab runs into each girder, under
    its bevel); `lift` (metres the top lies above the lattice's plane; never
    more than 0.02 and never above the collision box's top by more than
    that); `keep_strips` (the lattice's up-facing strips stay; off drops them,
    which is the route where the slab's top is the lattice's own plane).

    The inner plan is read from the mesh: the girders' side walls (the four
    vertical faces looking along y, of at least `min_wall` m2), the middle
    two; its length is the longer of the walls' and the lattice's. Nothing the remake has outside the plan changes. Every vertex added
    is on or inside the collision box but for `lift`."""
    bm.normal_update()
    min_wall = fill.get("min_wall", 100.0) * M * M
    walls = sorted((f for f in bm.faces if abs(f.normal.y) > 0.99 and f.calc_area() >= min_wall),
                   key=lambda f: f.calc_center_median().y)
    signs = [1 if f.normal.y > 0 else -1 for f in walls]
    if signs != [-1, 1, -1, 1]:
        raise ValueError(f"{obj.name}: fill: the girders' walls are not outer, inner, inner, outer "
                         f"(normals {signs})")
    ya = walls[1].verts[0].co.y
    yb = walls[2].verts[0].co.y
    if any(abs(v.co.y - ya) > 0.01 for v in walls[1].verts) or any(abs(v.co.y - yb) > 0.01 for v in walls[2].verts):
        raise ValueError(f"{obj.name}: fill: an inner wall is not a plane across y")
    inner = (walls[1], walls[2])
    xs = [v.co.x for f in inner for v in f.verts]
    x0, x1 = min(xs), max(xs)
    if not ya < yb:
        raise ValueError(f"{obj.name}: fill: the inner walls are not in order")
    # The plane of the lattice: the up-facing faces between the walls.
    eps = 0.5
    strips = [f for f in bm.faces if f.normal.z > 0.99
              and all(ya - eps <= v.co.y <= yb + eps for v in f.verts)]
    if not strips:
        raise ValueError(f"{obj.name}: fill: no up-facing face between the girders")
    # The lattice runs a little past the girders' own ends (0.3 m at one
    # end): the slab runs as far as it does.
    x0 = min([x0] + [v.co.x for f in strips for v in f.verts])
    x1 = max([x1] + [v.co.x for f in strips for v in f.verts])
    zs = [v.co.z for f in strips for v in f.verts]
    plane = max(zs)
    if plane - min(zs) > 0.02 * M:
        raise ValueError(f"{obj.name}: fill: the strips are not in one plane ({(plane - min(zs)) / M:.3f} m)")
    lift = fill.get("lift", 0.0) * M
    top = plane + lift
    if lift > 0.02 * M or (limit is not None and top > limit[1].z + 0.02 * M):
        raise ValueError(f"{obj.name}: fill: the top is above the collision box's top by more than 2 cm")
    under = top - fill.get("thickness", 0.25) * M
    if limit is not None and under < limit[0].z:
        raise ValueError(f"{obj.name}: fill: the underside is below the collision box")
    dropped = 0
    if not fill.get("keep_strips", False):
        bmesh.ops.delete(bm, geom=strips, context="FACES")
        dropped = len(strips)
        # The original authors some of its thin down-facing strips as a
        # twisted quad (a bow tie: one half looks up, one down, 0.6 m2 each in
        # a 17 m diagonal), which a triangulation turns into an up-facing
        # triangle lying on the slab's top. Cut those into triangles and drop
        # the halves that look up.
        twisted = [f for f in bm.faces if len(f.verts) > 3 and f.normal.z < -0.99
                   and all(abs(v.co.z - plane) <= 0.02 * M and ya - eps <= v.co.y <= yb + eps for v in f.verts)]
        if twisted:
            bmesh.ops.triangulate(bm, faces=twisted, quad_method="BEAUTY", ngon_method="BEAUTY")
            bm.normal_update()
            halves = [f for f in bm.faces if f.normal.z > 0.01 and f.calc_area() > 0.0
                      and all(abs(v.co.z - plane) <= 0.02 * M and ya - eps <= v.co.y <= yb + eps for v in f.verts)]
            bmesh.ops.delete(bm, geom=halves, context="FACES")
            dropped += len(halves)
    overlap = fill.get("overlap", 0.0) * M
    ya -= overlap
    yb += overlap
    like = obj.data.materials[0] if len(obj.data.materials) else None
    slots = {}
    for name in ("top", "under"):
        m = fill_material(fill[name]["key"], table, like)
        if m.name not in [s.name for s in obj.data.materials if s is not None]:
            obj.data.materials.append(m)
        slots[name] = [s.name if s else None for s in obj.data.materials].index(m.name)
    old = set(bm.verts)
    cell = fill.get("cell", 16.0) * M
    count = max(1, round((x1 - x0) / cell))
    xs = [x0 + (x1 - x0) * i / count for i in range(count + 1)]

    def scale(name):
        return [s * M for s in fill[name]["metres"]]

    def add(corners, material, which):
        verts = [bm.verts.new(c) for c in corners]
        f = bm.faces.new(verts)
        f.material_index = material
        if uv_layer is not None:
            su, sv = scale(which)
            for loop in f.loops:
                p = loop.vert.co
                loop[uv_layer].uv = ((p.x - x0) / su, (p.y - ya) / sv)
        return f

    for i in range(count):
        a, b = xs[i], xs[i + 1]
        # Looking up from above, counter-clockwise: the top's normal is +z.
        add([(a, ya, top), (b, ya, top), (b, yb, top), (a, yb, top)], slots["top"], "top")
        add([(a, ya, under), (a, yb, under), (b, yb, under), (b, ya, under)], slots["under"], "under")
    # The two ends: the slab's own edge, in the underside's metal.
    add([(x0, ya, under), (x0, ya, top), (x0, yb, top), (x0, yb, under)], slots["under"], "under")
    add([(x1, ya, under), (x1, yb, under), (x1, yb, top), (x1, ya, top)], slots["under"], "under")
    # The slab's own corners shared between its quads (never with the girders').
    bmesh.ops.remove_doubles(bm, verts=[v for v in bm.verts if v.index < 0 or v not in old], dist=0.0001)
    stats["fill"] = {"strips_dropped": dropped, "plane_m": plane / M, "top_m": top / M,
                     "underside_m": under / M, "plan_y_m": [ya / M, yb / M], "x_m": [x0 / M, x1 / M],
                     "quads": 2 * count + 2}
    snow = fill.get("snow")
    if snow:
        snow_pass(bm, obj, snow, (x0, x1, ya, yb, top), limit, uv_layer, table, like, stats)


def value_noise(x, y, seed):
    """Smooth value noise in [0, 1] at arrays `x`, `y` (lattice units): a
    hash of the integer corners (no random state, so a build is the same
    bytes twice), blended by smoothstep."""
    import numpy as np
    xi = np.floor(x)
    yi = np.floor(y)
    fx = x - xi
    fy = y - yi
    xi = xi.astype(np.int64)
    yi = yi.astype(np.int64)

    def h(i, j):
        n = (i * 374761393 + j * 668265263 + seed * 1442695041) & 0xFFFFFFFF
        n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
        n = n ^ (n >> 16)
        return n.astype(np.float64) / 4294967296.0

    sx = fx * fx * (3.0 - 2.0 * fx)
    sy = fy * fy * (3.0 - 2.0 * fy)
    a = h(xi, yi) + (h(xi + 1, yi) - h(xi, yi)) * sx
    b = h(xi, yi + 1) + (h(xi + 1, yi + 1) - h(xi, yi + 1)) * sx
    return a + (b - a) * sy


def smoothstep(e0, e1, x):
    import numpy as np
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


# The snow's defaults (metres; `fill.snow` overrides any of them).
SNOW_DEFAULTS = {
    "lift": 0.01,          # the snow's top above the slab's (never more than the box's 2 cm)
    "cell": 0.25,          # the grid the snow's outline is traced on
    "metres": [8.0, 8.0],  # a tile of the snow's image
    "seed": 11,
    "ends": [3.0, 20.0],   # bare for the first metres from each end, full from the second
    "band": [0.25, 1.3],   # the band at a girder: least reach and the most added by a 11 m noise (its 1.6th power)
    "band_cell": 11.0,
    "tongue": 0.4,         # the band's border pushed in and out by a 0.9 m noise, this far each way
    "tongue_cell": 0.9,
    "flecks": [0.16, 0.004, 1.3],  # flecks' share of the deck at a girder, in the middle, and the fall (m)
    "crown": [5.1, 0.35, 0.05],    # packed snow between a lane's two tracks: middle and width (m), share added
    "fleck_cell": [2.0, 0.9],      # the flecks' noise cells, along and across
    "fleck_fine": [0.3, 0.45],     # the finer octave: its cells' scale and its weight
    "tracks": [4.2, 6.0],  # wheel tracks' middles, metres from each girder (the road's own)
    "track_width": 0.8,
    "track_wander": [0.8, 20.0],
    "track_keep": 0.1,     # the share of the flecks a track keeps
}


def snow_pass(bm, obj, snow, plan, limit, uv_layer, table, like, stats):
    """The fill's `snow` (off unless a recipe names it; world-remake-10, lane
    decksnow): a bit of snow on a deck's top, as a third material of the
    package, so the client draws it with nothing new. The owner on the iva
    bridge's asphalt deck (checklist 8): "The asphalt looks good, but needs a
    bit of snow on top of it."

    A package binds the mission's images by key and carries none of its own,
    so the snow cannot be painted into the asphalt's picture: it is geometry,
    thin faces `lift` above the slab's top in the image `key` names (the
    floor's snow), traced on a grid of `cell` by marching squares from a
    field of the plan. The field: a band along each girder, its reach
    wandering by a long noise and its border ragged by a short one; flecks
    over the rest, many by the girders and few in the middle, and fewer still
    in two wheel tracks a side, where the road's tracks run; all of it bare
    for the first metres from each end and full only further in, so the deck
    meets the road (whose snow fades to bare asphalt before the deck) as
    asphalt. Every vertex is within `lift` of the box's top."""
    cfg = dict(SNOW_DEFAULTS)
    cfg.update(snow)
    x0, x1, ya, yb, top = plan
    lift = cfg["lift"] * M
    if lift > 0.02 * M or (limit is not None and top + lift > limit[1].z + 0.02 * M):
        raise ValueError(f"{obj.name}: snow: the snow's top is above the collision box's top by more than 2 cm")
    m = fill_material(cfg["key"], table, like)
    # `tint` (world-remake-13, lane decksnow4; the owner, checklist 10 E12:
    # "dulling the snow on the deck a bit to match the dulled snow look on the
    # asphalt of the road"): the snow's own slot, `<key>.tint`, carrying
    # `albedo_tint` [r, g, b] (linear, each in [0, 1]), which a client that
    # knows it multiplies the image's remade albedo by (ADR 0049's amendment
    # of 2026-12-12); a client that does not draws the slot as the key's.
    tint = cfg.get("tint")
    if tint is not None:
        if len(tint) != 3 or not all(0.0 <= float(c) <= 1.0 for c in tint):
            raise ValueError(f"{obj.name}: snow: tint is not [r, g, b] in [0, 1]")
        name = f"{cfg['key']}.tint"
        tinted = bpy.data.materials.get(name)
        if tinted is None:
            tinted = m.copy()
            tinted.name = name
            tinted["albedo_tint"] = [float(c) for c in tint]
        m = tinted
    if m.name not in [s.name for s in obj.data.materials if s is not None]:
        obj.data.materials.append(m)
    slot = [s.name if s else None for s in obj.data.materials].index(m.name)
    xs, ys, v = snow_field(cfg, x0, x1, ya, yb)
    inside = v > 0.0
    z = top + lift
    verts = {}
    su, sv = [s * M for s in cfg["metres"]]

    def node(i, j):
        key = ("n", i, j)
        if key not in verts:
            verts[key] = bm.verts.new((xs[i], ys[j], z))
        return verts[key]

    def cross(i0, j0, i1, j1):
        key = ("e", i0, j0, i1, j1)
        if key not in verts:
            a, b = v[i0, j0], v[i1, j1]
            s = min(max(a / (a - b), 0.05), 0.95)
            verts[key] = bm.verts.new((xs[i0] + (xs[i1] - xs[i0]) * s, ys[j0] + (ys[j1] - ys[j0]) * s, z))
        return verts[key]

    faces = 0

    def face(vs):
        nonlocal faces
        f = bm.faces.new(vs)
        f.material_index = slot
        if uv_layer is not None:
            for loop in f.loops:
                p = loop.vert.co
                loop[uv_layer].uv = ((p.x - x0) / su, (p.y - ya) / sv)
        faces += 1

    for poly in snow_polygons(inside, v):
        face([node(*p[1:]) if p[0] == "n" else cross(*p[1:]) for p in poly])
    area = sum(f.calc_area() for f in bm.faces if f.material_index == slot) / (M * M)
    plan_area = (x1 - x0) * (yb - ya) / (M * M)
    stats["snow"] = {"faces": faces, "vertices": len(verts), "area_m2": round(area, 2),
                     "share_of_top": round(area / plan_area, 4), "lift_m": cfg["lift"], "top_m": z / M,
                     "grid": [len(xs) - 1, len(ys) - 1], "image": m.get("image", "")}


def snow_polygons(inside, v):
    """Marching squares over the grid: each cell a corner of which is inside
    gives one polygon (or two, a saddle whose middle is outside), its corners
    `("n", i, j)` (a grid node) or `("e", i0, j0, i1, j1)` (the crossing on
    the edge between two nodes, the pair in sorted order), counter-clockwise
    looking down from +z."""
    import numpy as np
    out = []
    cells = np.argwhere(inside[:-1, :-1] | inside[1:, :-1] | inside[1:, 1:] | inside[:-1, 1:])
    for i, j in cells:
        i = int(i)
        j = int(j)
        corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
        ins = [bool(inside[p]) for p in corners]

        def edge(p, q):
            a, b = sorted((p, q))
            return ("e", a[0], a[1], b[0], b[1])

        saddle = ins == [True, False, True, False] or ins == [False, True, False, True]
        if saddle and (v[i, j] + v[i + 1, j] + v[i + 1, j + 1] + v[i, j + 1]) <= 0.0:
            for k in range(4):
                if ins[k]:
                    p, prev, nxt = corners[k], corners[k - 1], corners[(k + 1) % 4]
                    out.append([("n",) + p, edge(p, nxt), edge(prev, p)])
            continue
        poly = []
        for k in range(4):
            p, q = corners[k], corners[(k + 1) % 4]
            if ins[k]:
                poly.append(("n",) + p)
            if ins[k] != ins[(k + 1) % 4]:
                poly.append(edge(p, q))
        if len(poly) >= 3:
            out.append(poly)
    return out


def snow_field(cfg, x0, x1, ya, yb):
    """The snow's field over the deck's plan (archive units in, the grid's
    node positions and the field out; inside where it is above 0)."""
    import numpy as np
    c = cfg["cell"] * M
    nx = max(1, round((x1 - x0) / c))
    ny = max(1, round((yb - ya) / c))
    xs = x0 + (x1 - x0) * np.arange(nx + 1) / nx
    ys = ya + (yb - ya) * np.arange(ny + 1) / ny
    X, Y = np.meshgrid(xs / M, ys / M, indexing="ij")
    seed = int(cfg["seed"])
    along = X - x0 / M
    e = np.minimum(Y - ya / M, yb / M - Y)
    # The ends: bare first, full further in, the front wandering.
    end = np.minimum(along, (x1 - x0) / M - along)
    lo, hi = cfg["ends"]
    t = smoothstep(lo, hi, end * (0.7 + 0.6 * value_noise(along / 13.0, np.full_like(along, 3.5), seed + 1)))
    # The band at each girder.
    b0, b1 = cfg["band"]
    side = (Y > (ya + yb) / (2 * M)).astype(np.float64)
    reach = (b0 + b1 * value_noise(along / cfg["band_cell"], 7.5 + 20.0 * side, seed + 2) ** 1.6) * t
    tongue = cfg["tongue"] * (2.0 * value_noise(along / cfg["tongue_cell"], Y / cfg["tongue_cell"], seed + 3) - 1.0) * t
    v_band = reach + tongue - e
    # The flecks: a share of each row of the grid by its distance from the girder.
    scale, weight = cfg["fleck_fine"]
    ca, cb = cfg["fleck_cell"]
    f = (1.0 - weight) * value_noise(along / ca, Y / cb, seed + 4) \
        + weight * value_noise(along / (scale * ca) + 0.31 * Y, Y / (scale * cb), seed + 5)
    near, mid, fall = cfg["flecks"]
    cm, cw, cs = cfg["crown"]
    share = mid + (near - mid) * np.exp(-e / fall) + cs * np.exp(-((e - cm) / cw) ** 2)
    w, period = cfg["track_wander"]
    in_track = np.zeros_like(e, dtype=bool)
    for k, middle in enumerate(cfg["tracks"]):
        wander = w * (2.0 * value_noise(along / period, 40.0 + 10.0 * k + 20.0 * side, seed + 6) - 1.0)
        in_track |= np.abs(e - (middle + wander)) < cfg["track_width"] / 2.0
    share = np.where(in_track, share * cfg["track_keep"], share) * t
    # The threshold that leaves `share` of the field's values above it, by its
    # own distribution (the field's sorted values over the whole grid).
    flat = np.sort(f.ravel())
    q = np.clip(1.0 - share, 0.0, 1.0)
    thr = flat[np.minimum((q * (flat.size - 1)).astype(np.int64), flat.size - 1)]
    thr = np.where(share <= 1e-6, 2.0, thr)
    v_fleck = (f - thr) / 0.05
    v = np.maximum(v_band, v_fleck)
    return xs, ys, np.where(np.abs(v) < 1e-6, -1e-6, v)


def on_floor(corners, limit, band):
    """Whether every corner lies within `band` (archive units) of the limit
    box's floor: a face lying on the floor.

    The recipes' `floor_flush`: the wrecked liner's sheets stand on strips
    of hull 8 to 10 m wide lying on the sand (the bilges). Recessed, their
    seams' walls rise off the floor and make floor border the original has
    not (`world-sheet-check`: "border moved 41.6 m"), and nobody sees them."""
    return limit is not None and all(c.z - limit[0].z <= band for c in corners)


def panel_grid(bm, fmap, grid, fl, fid, poly, claimed, room, stats):
    """A grid of sunk panels over what is left of a large face at its own
    plane once the painted features are cut: cladding seams."""
    size_s = grid.get("across", 3.0) * M
    size_t = grid.get("up", 3.0) * M
    ss = [p[0] for p in poly]
    ts = [p[1] for p in poly]
    for axis, step, lo, hi in ((fmap.e1, size_s, min(ss), max(ss)), (fmap.e2, size_t, min(ts), max(ts))):
        count = max(1, round((hi - lo) / step))
        for i in range(1, count):
            value = lo + (hi - lo) * i / count
            bisect(bm, flush(bm, fl, fid, fmap, claimed), fmap.o + axis * value, axis)
    seam = grid.get("seam", 0.04) * M
    # Only panels wide enough to take the seam on every side: an inset of a
    # sliver (a bisected wreck's triangles make them) throws its corners far
    # past the face, which the box check caught at 3 km.
    depth = grid.get("depth", 0.02) * M
    panels = [f for f in flush(bm, fl, fid, fmap, claimed) if inradius(f) > 3.0 * seam
              and room.depth([v.co.copy() for v in f.verts], fmap.n, depth) >= depth]
    bmesh.ops.inset_individual(bm, faces=panels, thickness=seam, depth=0.0,
                               use_even_offset=False, use_interpolate=True)
    for f in panels:
        if f.is_valid:
            bmesh.ops.translate(bm, vec=-fmap.n * depth, verts=list(f.verts))
    stats["panels"] = stats.get("panels", 0) + len(panels)


def inradius(face):
    """Twice the area over the perimeter: the inscribed circle's radius of a
    convex face, and small for a sliver whatever its length."""
    perimeter = sum(e.calc_length() for e in face.edges)
    return 2.0 * face.calc_area() / perimeter if perimeter > 0 else 0.0


def flush(bm, fl, fid, fmap, claimed):
    """The source face's pieces still at its own plane and not a feature's."""
    out = []
    for f in faces_of(bm, fl, fid):
        if f[claimed]:
            continue
        if f.normal.dot(fmap.n) < 0.999:
            continue
        if abs((f.calc_center_median() - fmap.o).dot(fmap.n)) > 0.5:
            continue
        out.append(f)
    return out


def roof_pass(bm, face, roof, fl, fid, room, stats):
    """A parapet, a deck sunk behind it, and plant on the deck: every top at
    or below the original roof."""
    parapet = roof.get("parapet", 0.5) * M
    drop = roof.get("sink", 0.7) * M
    drop = min(drop, room.depth([v.co.copy() for v in face.verts], face.normal.copy(), drop) * 0.999)
    if drop < 0.1 * M:
        return
    bmesh.ops.inset_region(bm, faces=[face], thickness=parapet, depth=0.0,
                           use_even_offset=False, use_interpolate=True, use_boundary=True)
    deck = face
    sink(bm, [deck], deck.normal.copy(), drop)
    # Plant: boxes standing on the deck, their tops below the roof line.
    rng = random.Random(roof.get("seed", 0) + fid)
    corners = [v.co.copy() for v in deck.verts]
    xs = [c.x for c in corners]
    ys = [c.y for c in corners]
    span_x, span_y = max(xs) - min(xs), max(ys) - min(ys)
    placed = []
    for _ in range(roof.get("units", 3)):
        for _attempt in range(20):
            w = rng.uniform(0.15, 0.3) * span_x
            d = rng.uniform(0.15, 0.3) * span_y
            h = rng.uniform(0.4, 0.85) * drop
            cx = rng.uniform(min(xs) + w * 0.6, max(xs) - w * 0.6)
            cy = rng.uniform(min(ys) + d * 0.6, max(ys) - d * 0.6)
            box = (cx - w / 2, cy - d / 2, cx + w / 2, cy + d / 2)
            if any(not (box[2] < b[0] or box[0] > b[2] or box[3] < b[1] or box[1] > b[3]) for b in placed):
                continue
            # Every corner on the deck: its box may be wider than the deck.
            if not all(inside_xy(corners, x, y) for x in (box[0], box[2]) for y in (box[1], box[3])):
                continue
            placed.append(box)
            z0 = deck.verts[0].co.z
            add_box(bm, box, z0, z0 + h, deck.material_index, fl, -1)
            break
    stats["roof_units"] = stats.get("roof_units", 0) + len(placed)


def inside_xy(polygon, x, y):
    """Whether (x, y) is inside a convex polygon, seen from above, either
    winding."""
    sign = 0
    n = len(polygon)
    for i in range(n):
        a, b = polygon[i], polygon[(i + 1) % n]
        cross = (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
        if abs(cross) < 1e-9:
            continue
        s = 1 if cross > 0 else -1
        if sign == 0:
            sign = s
        elif s != sign:
            return False
    return True


def add_box(bm, box, z0, z1, material, fl, fid):
    x0, y0, x1, y1 = box
    vs = [bm.verts.new((x, y, z)) for z in (z0, z1) for y in (y0, y1) for x in (x0, x1)]
    quads = [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]
    for q in quads[1:]:
        f = bm.faces.new([vs[i] for i in q])
        f.material_index = material
        f[fl] = fid


# --- one structure ----------------------------------------------------------

def remake_copy(drawn, table, cache):
    """Copies of the drawn blocks, named as the export names them, with the
    remake's materials."""
    out = []
    for o in drawn:
        c = o.copy()
        c.data = o.data.copy()
        c.name = o["source_name"]
        c.data.name = c.name
        c.parent = None
        c.matrix_world = Matrix.Identity(4)
        for k in list(c.keys()):
            if k not in ("block_index", "name", "chain_threshold", "linkage"):
                del c[k]
        # Slot by slot: clearing the list would send every face to slot 0.
        for i, m in enumerate(list(c.data.materials)):
            if m is not None:
                c.data.materials[i] = remade_material(m, table, cache)
        out.append(c)
    return out


def layouts(recipes):
    return {k: v for k, v in recipes.get("images", {}).items()}


def build(poly, recipe, recipes, exports, table, collection, cache):
    """Import one block's export, remake its drawn blocks into `collection`;
    return (export path, export extras, original objects, remade root, stats)."""
    path = find_export(exports, poly)
    document = glb_json(path)
    _, extras = export_root(document)
    root, new, drawn = import_export(path, "orig")
    original = bpy.data.collections.new(f"original {poly}")
    bpy.context.scene.collection.children.link(original)
    for o in new:
        for c in o.users_collection:
            c.objects.unlink(o)
        original.objects.link(o)
    box = None
    for o in new:
        if o.get("source_name") == "collision.box":
            box = box_in_blender({"min": list(o["min"]), "max": list(o["max"])})
    extent = extras.get("drawn_extent")
    own = box_in_blender(extent) if extent else None
    limit = box or own
    stats = {"box_top": limit[1].z if limit else 0.0}
    blocks = remake_copy(drawn, table, cache)
    rroot = bpy.data.objects.new(extras["poly"], None)
    rroot.empty_display_type = "CUBE"
    collection.objects.link(rroot)
    rroot.scale = (UNIT_SCALE,) * 3
    for c in blocks:
        collection.objects.link(c)
        c.parent = rroot
        detail_object(c, recipe, limit, layouts(recipes), stats, table)
    rroot["format"] = REMAKE_FORMAT
    rroot["version"] = REMAKE_VERSION
    rroot["poly"] = extras["poly"]
    rroot["geometry_key"] = extras["geometry_key"]
    rroot["units_per_metre"] = 100
    rroot["basis"] = ("the archive's placement basis, as the export: x right, y up, z the authored z "
                      "negated. Mesh data in archive units; this node's scale makes metres")
    rroot["source"] = "W3 detail pass, tools/remake/world_structure_detail.py"
    rroot["limit"] = "collision box" if box else "own extent (no collider)"
    stats.pop("box_top", None)
    return path, extras, original, rroot, blocks, stats, limit


# --- the package ------------------------------------------------------------


def canonical_glb(path):
    """Rewrite a package's glb in a canonical order (the recipes' `canonical_order`,
    off unless a recipe names it): Blender's bevel and inset leave the same
    triangles in a different order, and a texture coordinate a float ulp or
    two off, from one run to the next, so two builds of one recipe were not the
    same bytes. Every triangle starts at its smallest corner (winding kept),
    the triangles are sorted, the vertices are numbered by first use, and a
    texture coordinate is snapped to 1/1024 of a tile (float32 holds it
    exactly). The same triangles, the same positions and normals."""
    import numpy as np
    comp = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
    ncomp = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
    data = Path(path).read_bytes()
    jlen = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + jlen])
    off = 20 + jlen
    blen = struct.unpack_from("<I", data, off)[0]
    binary = data[off + 8:off + 8 + blen]

    def read(i):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        dt = np.dtype(comp[a["componentType"]])
        n = ncomp[a["type"]]
        start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        if v.get("byteStride", 0) not in (0, n * dt.itemsize):
            raise ValueError("an interleaved buffer view")
        return np.frombuffer(binary, dt, count=a["count"] * n, offset=start).reshape(a["count"], n)

    used = set()
    views, blob = [], bytearray()
    new_acc = {}

    def put(arr, target):
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": arr.nbytes, "target": target})
        blob.extend(arr.tobytes())
        return len(views) - 1

    for mesh in doc["meshes"]:
        for prim in mesh["primitives"]:
            names = sorted(prim["attributes"])
            attrs = [read(prim["attributes"][n]) for n in names]
            # A texture coordinate differs between two runs of the same recipe by a
            # float ulp or two (Blender's bevel and inset interpolate in an order that
            # varies): snap it to 1/1024 of a tile, which float32 holds exactly.
            attrs = [(np.round(a.astype(np.float64) * 1024.0) / 1024.0).astype(np.float32)
                     if n.startswith("TEXCOORD") else a for n, a in zip(names, attrs)]
            idx = read(prim["indices"]).reshape(-1)
            if len(idx) % 3:
                raise ValueError("not triangles")
            # One row a corner: every attribute's bytes, so equal corners are equal rows.
            rows = np.concatenate([np.ascontiguousarray(a).view(np.uint8).reshape(len(a), -1) for a in attrs], axis=1)
            corner = rows[idx].reshape(-1, 3, rows.shape[1])
            keys = [[bytes(c) for c in tri] for tri in corner]
            order = []
            for t, tri in enumerate(keys):
                r = min(range(3), key=lambda k: tri[k])
                rot = [tri[(r + k) % 3] for k in range(3)]
                order.append((rot, [int(idx[3 * t + (r + k) % 3]) for k in range(3)]))
            order.sort(key=lambda item: item[0])
            vert, remap = {}, []
            first = []
            for rot, src in order:
                for key, s in zip(rot, src):
                    if key not in vert:
                        vert[key] = len(vert)
                        first.append(s)
                    remap.append(vert[key])
            first = np.array(first, dtype=np.int64)
            for n, a, src_i in zip(names, attrs, [prim["attributes"][n] for n in names]):
                out = np.ascontiguousarray(a[first])
                acc = dict(doc["accessors"][src_i])
                acc["count"] = len(out)
                acc["bufferView"] = put(out, 34962)
                acc.pop("byteOffset", None)
                if n == "POSITION":
                    acc["min"] = out.min(0).astype(float).tolist()
                    acc["max"] = out.max(0).astype(float).tolist()
                new_acc[src_i] = acc
            ia = doc["accessors"][prim["indices"]]
            itype = np.uint16 if len(vert) < 65535 and ia["componentType"] == 5123 else np.uint32
            outi = np.array(remap, dtype=itype)
            acc = dict(ia)
            acc["componentType"] = 5123 if itype is np.uint16 else 5125
            acc["count"] = len(outi)
            acc["bufferView"] = put(outi, 34963)
            acc.pop("byteOffset", None)
            acc.pop("min", None)
            acc.pop("max", None)
            new_acc[prim["indices"]] = acc
    if len(new_acc) != len(doc["accessors"]):
        raise ValueError("an accessor outside the primitives")
    doc["accessors"] = [new_acc[i] for i in range(len(doc["accessors"]))]
    doc["bufferViews"] = views
    while len(blob) % 4:
        blob.append(0)
    doc["buffers"] = [{"byteLength": len(blob)}]
    js = json.dumps(doc, separators=(",", ":"), sort_keys=True).encode("utf-8")
    while len(js) % 4:
        js += b" "
    total = 12 + 8 + len(js) + 8 + len(blob)
    Path(path).write_bytes(b"glTF" + struct.pack("<II", 2, total) + struct.pack("<I", len(js)) + b"JSON" + js
                           + struct.pack("<I", len(blob)) + b"BIN\x00" + bytes(blob))


def file_sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def triangles_of(objects):
    n = 0
    for o in objects:
        for p in o.data.polygons:
            n += len(p.vertices) - 2
    return n


def plain(value):
    """A custom property as JSON."""
    if isinstance(value, (str, int, float, bool)) or value is None:
        return value
    try:
        return [plain(v) for v in value]
    except TypeError:
        return str(value)


def export_package(out_dir, rroot, blocks, extras, export_path, recipe, stats, limit, provenance):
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
                materials[m.name] = {k: plain(m[k]) for k in m.keys()}
    if recipe.get("canonical_order"):
        canonical_glb(glb)
    manifest = {
        "format": REMAKE_FORMAT,
        "version": REMAKE_VERSION,
        "poly": extras["poly"],
        "geometry_key": key,
        "role": extras.get("role"),
        "colliders": plain(extras.get("colliders", [])),
        "kinds": extras.get("kinds"),
        "limit": {
            "what": "collision box" if limit[2] else "own extent (no collider)",
            "min_blender_archive_units": list(limit[0]),
            "max_blender_archive_units": list(limit[1]),
        },
        "blocks": [b.name for b in blocks],
        "far_alternatives": "not remade: the world's far levels of detail stay the original's",
        "triangles": triangles_of(blocks),
        "archive_triangles": stats.get("triangles_in"),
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


# --- the review renders -----------------------------------------------------

VIEWS = [
    # name, azimuth about +z from +x (the authored front is +y), elevation,
    # distance as a share of the distance that frames the whole box
    ("front-right", 60.0, 22.0, 1.0),
    ("back-left", 240.0, 22.0, 1.0),
    ("close", 115.0, 9.0, 0.55),
]


def review_scene(limit_m):
    sc = bpy.context.scene
    # Cycles on the CPU with a fixed seed and no adaptive sampling, so the
    # same scene renders to the same pixels; the anchor render checks it.
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = 48
    sc.cycles.seed = 0
    sc.cycles.use_animated_seed = False
    sc.cycles.use_adaptive_sampling = False
    sc.cycles.use_denoising = True
    sc.cycles.denoiser = "OPENIMAGEDENOISE"
    sc.cycles.max_bounces = 4
    sc.render.resolution_x = 960
    sc.render.resolution_y = 640
    sc.render.film_transparent = False
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    world = bpy.data.worlds.new("review")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs[0].default_value = (0.42, 0.45, 0.5, 1.0)
    bg.inputs[1].default_value = 0.9
    sc.world = world
    sun = bpy.data.objects.new("review.sun", bpy.data.lights.new("review.sun", "SUN"))
    sun.data.energy = 3.2
    sun.data.angle = math.radians(2.0)
    sun.rotation_euler = (math.radians(48.0), 0.0, math.radians(-38.0))
    sc.collection.objects.link(sun)
    lo, hi = limit_m
    size = max(hi[i] - lo[i] for i in range(3))
    ground = bpy.data.meshes.new("review.ground")
    r = size * 6.0
    ground.from_pydata([(-r, -r, 0), (r, -r, 0), (r, r, 0), (-r, r, 0)], [], [(0, 1, 2, 3)])
    g = bpy.data.objects.new("review.ground", ground)
    gm = bpy.data.materials.new("review.ground")
    gm.use_nodes = True
    bsdf = gm.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.23, 0.22, 0.2, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.95
    ground.materials.append(gm)
    g.location.z = lo[2] - 0.005
    sc.collection.objects.link(g)
    cam = bpy.data.objects.new("review.camera", bpy.data.cameras.new("review.camera"))
    cam.data.lens = 35.0
    cam.data.clip_start = 0.05
    cam.data.clip_end = size * 40.0
    sc.collection.objects.link(cam)
    sc.camera = cam
    return cam


def place_camera(cam, limit_m, view):
    name, az, el, factor = view
    lo, hi = limit_m
    centre = Vector([(lo[i] + hi[i]) / 2 for i in range(3)])
    radius = (Vector(hi) - Vector(lo)).length / 2
    # The narrower field: the frame's height on a 3:2 frame and a 36 mm sensor.
    fov = 2 * math.atan(36.0 * (640 / 960) / 2 / cam.data.lens)
    distance = radius / math.sin(fov / 2) * 1.05 * factor
    a, e = math.radians(az), math.radians(el)
    direction = Vector((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e)))
    target = centre.copy()
    if name == "close":
        target.z = lo[2] + (hi[2] - lo[2]) * 0.4
    cam.location = target + direction * distance
    cam.rotation_euler = (target - cam.location).to_track_quat("-Z", "Y").to_euler()


def render_set(folder, cam, limit_m, collections, prefix, own, only=None):
    """Render each named collection (or those in `only`) alone, every other
    one hidden, from every view. The wide views frame the intact form's box
    (`limit_m`), so a wreck shows where it lies against its building; the
    close view frames each state's own box (`own[name]`, metres), and each
    stands on the ground at its own lowest point."""
    folder.mkdir(parents=True, exist_ok=True)
    written = []
    ground = bpy.data.objects["review.ground"]
    for name, col in collections.items():
        if only is not None and name not in only:
            continue
        ground.location.z = own[name][0][2] - 0.005
        for other in collections.values():
            other.hide_render = other is not col
        for view in VIEWS:
            place_camera(cam, own[name] if view[0] == "close" else limit_m, view)
            path = folder / f"{prefix}{name}-{view[0]}.png"
            bpy.context.scene.render.filepath = str(path)
            bpy.ops.render.render(write_still=True)
            written.append(path)
    for col in collections.values():
        col.hide_render = False
    return written


# --- the batch --------------------------------------------------------------

def merged(recipes, entry):
    recipe = dict(recipes.get("defaults", {}))
    recipe.update(entry)
    return recipe


def one_structure(entry, recipes, exports, table, out_dir, provenance):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    cache = {}
    results = []
    collections = {}
    limits = {}
    for poly in [entry["poly"], entry.get("destroyed")]:
        if not poly:
            continue
        recipe = merged(recipes, entry)
        recipe.pop("destroyed", None)
        recipe["poly"] = poly
        col = bpy.data.collections.new(f"remade {poly}")
        bpy.context.scene.collection.children.link(col)
        path, extras, original, rroot, blocks, stats, limit = build(
            poly, recipe, recipes, exports, table, col, cache)
        is_box = any(o.get("source_name") == "collision.box" for o in original.objects)
        for o in original.objects:
            if o.type == "MESH" and not o.get("drawn"):
                o.hide_render = True
                o.hide_set(True)
        folder, manifest = export_package(out_dir, rroot, blocks, extras, path, recipe, stats,
                                          (limit[0], limit[1], is_box), provenance)
        log(f"{poly}: {manifest['archive_triangles']} archive triangles -> {manifest['triangles']}; "
            f"{json.dumps(stats.get('features', {}))}; package {folder.name}")
        results.append({"poly": poly, "package": folder.relative_to(out_dir).as_posix(),
                        "triangles": manifest["triangles"],
                        "archive_triangles": manifest["archive_triangles"],
                        "stats": stats})
        state = "intact" if poly == entry["poly"] else "destroyed"
        collections[f"{state}-original"] = original
        collections[f"{state}-remade"] = col
        limits[state] = limit
    # Every state and both hands from the intact one's cameras.
    lo, hi = limits["intact"]
    limit_m = ([c * UNIT_SCALE for c in lo], [c * UNIT_SCALE for c in hi])
    cam = review_scene(limit_m)
    folder = out_dir / "renders" / entry["poly"].lower()
    own = {name: ([c * UNIT_SCALE for c in limits[name.split("-")[0]][0]],
                  [c * UNIT_SCALE for c in limits[name.split("-")[0]][1]]) for name in collections}
    written = render_set(folder, cam, limit_m, collections, "", own)
    # The anchor: the original intact, rendered again, must match its first
    # render to the pixel (world_detail_sheet.py checks it).
    anchor = render_set(folder, cam, limit_m, collections, "anchor-", own,
                        only={"intact-original"})[0]
    blend = out_dir / "blend" / f"{entry['poly'].lower()}.blend"
    blend.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.file.pack_all()
    bpy.ops.wm.save_as_mainfile(filepath=str(blend))
    return {"structure": entry["poly"], "destroyed": entry.get("destroyed"),
            "blend": blend.relative_to(out_dir).as_posix(),
            "renders": [p.relative_to(out_dir).as_posix() for p in written],
            "anchor": anchor.relative_to(out_dir).as_posix(),
            "assets": results, "views": [v[0] for v in VIEWS]}


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    only = None
    if "--only" in argv:
        i = argv.index("--only")
        only = {p.strip().upper() for p in argv[i + 1].split(",")}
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
    table = families(families_path)
    provenance = {
        "script_sha256": file_sha256(__file__),
        "recipes_sha256": file_sha256(recipes_path),
        "families_sha256": file_sha256(families_path),
        "blender": bpy.app.version_string,
        "exports": str(exports),
    }
    summary = {"provenance": provenance, "structures": []}
    failed = 0
    entries = [e for e in recipes["structures"] if only is None or e["poly"].upper() in only]
    for entry in entries:
        try:
            summary["structures"].append(
                one_structure(entry, recipes, exports, table, out, provenance))
        except Exception:
            failed += 1
            print(f"{entry['poly']}: FAILED")
            traceback.print_exc()
    (out / "summary.json").write_text(json.dumps(summary, indent=2, default=str), encoding="utf-8")
    if failed or not entries:
        print(f"world_structure_detail: {failed} of {len(entries)} structures FAILED")
        sys.stdout.flush()
        os._exit(1)
    print(f"world_structure_detail: {len(entries)} structures, all built")
    sys.stdout.flush()


if __name__ == "__main__":
    main()
