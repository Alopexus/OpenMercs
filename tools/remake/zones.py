"""Paint a baked Mech's material zones into its atlas, read off its concept.

    blender -b --factory-startup --python tools/remake/zones.py -- \
        <baked.blend> <parts.json> <concept-views-prefix> <output-dir> \
        [--bright N] [--hole-reach N] [--hole-depth N]

`<concept-views-prefix>` names the concept's cut views, `<prefix>-front.png`
and so on (`concept2-clean` for the Commando). The concept paints what is
armour and what is machinery, and the material stage needs exactly that: paint
and camouflage on armour, bare metal on machinery, nothing in the holes.

Three options, all opt-in, so every approved chassis's zones come out as
before. `--bright N` replaces BRIGHT (the luminance from which a concept
pixel is armour whatever its tint): a concept painted all one neutral grey
(the Atlas's, its armour warmth 1 to 2 against the Panther's 3 to 4) has no
warm paint to go on, so its armour is told by brightness alone, and a plate
turned from the concept's light falls under 115. `--hole-reach N` replaces
HOLE_REACH: a round hole is found only where its rim is within reach in all
eight directions, so the reach must span the widest hole's diameter, and the
Atlas's launcher bores are 52 across against the Catapult's 33 to 40 (at 40
only each bore's floor was found, its walls walked in machinery).
`--hole-depth N` keeps only holes at least N deep, rim to floor: a wider
reach also finds shallow round pockets, which on the Atlas are 22 to 36 deep
(the spine's two insets, the shoulders' backs) against the bores' 80. The
Catapult's tubes are about 21 deep, so it has no use there.

`--no-holes` (opt-in) skips rule 6, the round holes found on the model. Its
fine depth map is HOLE_FINE units a pixel over the model's extent, which on
a 139 m DropShip is 15,563 pixels a side and 7 GB a view; at that scale the
rule only finds rivets and vent slots, and the concept's own cavity stands.

Writes `zones.png` in the bake's UV atlas: red armour, green machinery, blue
cavity (muzzles, launch tubes, deep holes), each a soft mask; `read.png`, which
view read each texel (front red, left green, back blue, right yellow, top
magenta, black filled across the surface), to find where a wrong zone came
from with `render_views.py --texture`; and `zones.json` with the shares and
the registration of each view.

**Per texel, not per face.** The first version gave each face of the game mesh
one zone. Those faces are large, so a misjudged face, or a boundary that cut
across one, put a hard triangle of steel on the armour. Here every texel of the
atlas is classified on its own, so a boundary follows the concept's shapes.

How a texel is read:

1. Its position, facing and coverage are baked from the game mesh itself.
2. Each concept view is turned into a map of classes: cavity below CAVITY
   luminance (with the ink lines the concept outlines plates with removed, as
   strokes are thinner than LINE), armour if warm or bright, machinery
   otherwise, background never voting. Measured on the Commando's second
   concept: armour paint is warm, red about 8 levels above blue at any
   brightness; machinery is neutral and dark (40 to 100); highlights on armour
   edges are drawn near white, so a bright pixel is armour whatever its tint.
3. Each view is registered to the model: the scale and shift that best overlay
   the model's own silhouette on the concept's. On the Commando the right view
   went from 0.835 to 0.937 overlap, the top from 0.827 to 0.882.
4. Of the views it faces by FACING or more, a texel takes the most squarely
   faced one in which it is the visible surface (a depth map per view, from the
   model's triangles) and the concept shows the model, not background.
5. Texels no view can read (the inner faces of the legs and arms, inside
   joints, the backs of recesses; half the Commando's) are filled across the
   model's surface, not across the atlas. A face of the game mesh with enough
   read texels (KNOWN) gives its unread ones its majority; a face with none
   takes the zone of the nearest known face, walking the mesh from face to
   face, with a walk around a sharp corner costing more (BEND) than one along
   a plate. So the inner face of a thigh takes the armour it wraps around.
   Before the walk, an unread face among the largest (PLATE, the top 5% by
   area) takes what its part's large read faces mostly are, and seeds the
   walk: the reduction keeps big flat triangles on plates and small ones on
   machinery. On the Commando's read faces that rule agrees with the concept
   95% of the time by area; the misses are the toes, which the concept paints
   steel, and which the per-part majority keeps steel. Without it the inner
   face of the launcher arm had four of its largest triangles walked in from
   machinery.
   The first version filled from neighbours in the atlas, whose 3,000 islands
   put unrelated surfaces side by side: the inner arm box and stripes down the
   inner thigh and shin came out machinery. Cavity carried by a walk stays
   only where the baked occlusion is below DEEP, the inside of a tube; on an
   open surface (it put black patches on the inside of the shoulder) it is
   machinery. A part with no known face at all is machinery. A MODE-square majority settles speckle, and a light blur
   softens the step where two zones meet.
6. **Round holes are the model's, not the concept's.** The concept is too
   coarse for them: on the Catapult's launchers its tube grid sits half a
   tube off the model's, which one registration per view cannot take out, so
   the tubes were painted as face, black discs sat on the face beside them,
   and the tube walls, which every view sees edge on, walked in the pod's
   armour and took the camouflage (the owner's note, 2026-09-27). So each
   view gets a finer depth map of its own (HOLE_FINE), and a hole in it is a
   pixel whose surface in all eight directions within HOLE_REACH stands
   HOLE_STEP nearer; a connected hole is kept only if it is round (HOLE_AREA,
   HOLE_FILL, HOLE_ASPECT), since every other recess the test finds (under
   the hips, behind the thighs, round the feet) is long, thin or ragged, and
   the concept draws those right. Every texel down a kept hole, below its rim
   and not past its floor, is cavity, read or not; and the face within
   HOLE_BESIDE of one, at its rim's height, is machinery, whatever the
   concept read there: a face pierced by round holes is a launcher's (rule
   2's pierced surface, found on the model), and the concept's offset put
   its cavity on it beside the tubes and its pod frame, armour, on it beside
   the inner column, which took the camouflage round those tubes' rims. The
   frame stands 6 to 8 units proud of the face and keeps its armour, as does
   the pod's chamfer, which crosses the face's height but not square to the
   holes (HOLE_FACING).
   Nothing else changes. An earlier try took every depth hole and turned
   24,000 texels of approved recesses to machinery; one before it read the
   holes from the concept and inherited its offset.
"""
import heapq
import json
import sys
from collections import deque
from pathlib import Path

import bmesh
import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from atlas import bake_geometry  # noqa: E402

FACING = 0.3
CAVITY = 35
WARM = 4
BRIGHT = 115
LINE = 2
MODE = 5
REGISTER = 14
KNOWN = 0.5  # a face is known if this share of its texels were read
BEND = 3.0          # a walk's extra cost per radian turned between faces
DEEP = 0.45         # occlusion below which carried cavity is kept
PLATE = 95          # the area percentile above which an unread face is a plate
# A surface pierced all over by cavities (a launcher's face, a grille) is
# machinery whatever its brightness: armour where cavity covers PIERCED of the
# square PIERCED_RADIUS about it. Measured on the Catapult's concept, whose
# launcher plates carry a brushed sheen up to 167 luminance, into armour's
# range (its armour peaks near 140, its machinery near 60): a tube cell there
# is about 25 pixels at 512, and a cell is about 30% tube. A lone port, or two,
# stays under 10%, and the pod's plain frame keeps its armour.
PIERCED = 0.2
PIERCED_RADIUS = 12
# The model's own round holes (rule 6), in units, measured on the Catapult's
# launcher tubes in a front depth map at HOLE_FINE: 30 holes, 33 to 40 units
# across, 940 to 1,220 square units, filling 0.75 to 0.83 of their bounds,
# about 21 deep. Nothing else on that Mech comes near in any view: the next
# is a recess of 533 square units filling 0.37, then slots 5 units wide.
HOLE_FINE = 1.0     # units a pixel of the depth maps holes are found in
HOLE_REACH = 40     # a hole's rim is looked for this far round it
HOLE_STEP = 8       # and stands this much nearer than its floor
HOLE_AREA = 300     # a kept hole is at least this big (about 20 across)
HOLE_FILL = 0.6     # fills this share of its bounds (round, not a slot)
HOLE_ASPECT = 1.5   # and is no longer than this for its width
HOLE_FACING = 0.9   # and faces down the hole's axis this squarely: the pod's 45-degree
                    # chamfer crosses the face's height within HOLE_BESIDE of the outer tubes
HOLE_DEPTH = 0      # and is at least this deep, rim to floor (--hole-depth; none by default)
NO_HOLES = False    # --no-holes: skip rule 6 (a static model too large for its fine map)
HOLE_WALL = 2       # pixels a hole grows by to take its walls, seen edge on
HOLE_BESIDE = 40    # the face this near a kept hole is machinery: past a tube's width,
                    # since the concept's grid sits up to half a tube off and draws a
                    # tube in the lens cell, 30 units from one
ZONE_NAMES = ["armour", "machinery", "cavity"]
BACKGROUND = 3
VIEWS = ("front", "left", "back", "right", "top")


def shift_all(mask, combine):
    out = mask.copy()
    for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        out = combine(out, np.roll(np.roll(mask, dy, axis=0), dx, axis=1))
    return out


def box_sum(a, radius):
    padded = np.pad(a.astype(np.float32), radius, mode="edge")
    c = np.pad(padded.cumsum(axis=0).cumsum(axis=1), ((1, 0), (1, 0)))
    k = 2 * radius + 1
    return c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]


def class_map(image):
    lum = image.mean(axis=2)
    border = np.concatenate([image[0], image[-1], image[:, 0], image[:, -1]])
    background = np.abs(image - np.median(border, axis=0)).sum(axis=2) <= 40
    cavity = lum < CAVITY
    for _ in range(LINE):
        cavity = shift_all(cavity, np.logical_and)
    for _ in range(LINE):
        cavity = np.logical_and(shift_all(cavity, np.logical_or), lum < CAVITY)
    armour = (image[..., 0] - image[..., 2] >= WARM) | (lum >= BRIGHT)
    pierced = box_sum(cavity, PIERCED_RADIUS) / (2 * PIERCED_RADIUS + 1) ** 2 >= PIERCED
    armour &= ~pierced
    cls = np.where(cavity, 2, np.where(armour, 0, 1))
    counts = np.stack([box_sum((cls == k) & ~background, MODE // 2) for k in range(3)])
    return np.where(background, BACKGROUND, counts.argmax(axis=0))


def depth_map(px, py, d, size):
    """The nearest surface under each pixel of a size-square view, from the
    triangles' projected corners (px, py) and their nearness d; -inf where
    the model is not."""
    zbuf = np.full((size, size), -np.inf, dtype=np.float32)
    for (ax, bx, cx), (ay, by, cy), (da, db, dc) in zip(px, py, d):
        x0, x1 = int(max(np.floor(min(ax, bx, cx)), 0)), int(min(np.ceil(max(ax, bx, cx)), size - 1))
        y0, y1 = int(max(np.floor(min(ay, by, cy)), 0)), int(min(np.ceil(max(ay, by, cy)), size - 1))
        if x1 < x0 or y1 < y0:
            continue
        area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
        if abs(area) < 1e-9:
            continue
        gy, gx = np.mgrid[y0:y1 + 1, x0:x1 + 1] + 0.5
        w0 = ((bx - gx) * (cy - gy) - (cx - gx) * (by - gy)) / area
        w1 = ((cx - gx) * (ay - gy) - (ax - gx) * (cy - gy)) / area
        w2 = 1 - w0 - w1
        inside = (w0 >= -1e-6) & (w1 >= -1e-6) & (w2 >= -1e-6)
        if not inside.any():
            continue
        z = w0 * da + w1 * db + w2 * dc
        region = zbuf[y0:y1 + 1, x0:x1 + 1]
        np.maximum(region, np.where(inside, z, -np.inf), out=region)
    return zbuf


def round_holes(near):
    """The round holes in a fine depth map (HOLE_FINE units a pixel): a pixel
    whose surface, in all eight directions within HOLE_REACH, stands nearer by
    HOLE_STEP or more, gathered into connected holes, of which only the round
    ones are kept (HOLE_AREA, HOLE_FILL, HOLE_ASPECT). Returns the holes'
    labels (0 none, grown HOLE_WALL pixels so the walls' edge-on ring is
    theirs), and each hole's rim and floor nearness, indexed by label."""
    reach = int(np.ceil(HOLE_REACH / HOLE_FINE))
    rims = []
    for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)):
        rim = np.full(near.shape, -np.inf, dtype=np.float32)
        for k in range(1, reach + 1):
            rim = np.maximum(rim, np.roll(np.roll(near, k * dy, axis=0), k * dx, axis=1))
        rims.append(rim)
    lowest = np.min(rims, axis=0)
    hole = np.isfinite(near) & (lowest >= near + HOLE_STEP)
    labels = np.zeros(near.shape, dtype=np.int32)
    rim_of, floor_of = [np.inf], [-np.inf]
    h, w = near.shape
    for y0, x0 in zip(*np.nonzero(hole)):
        if labels[y0, x0]:
            continue
        label = len(rim_of)
        labels[y0, x0] = label
        members, queue = [], deque([(y0, x0)])
        while queue:
            y, x = queue.popleft()
            members.append((y, x))
            for yy, xx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if 0 <= yy < h and 0 <= xx < w and hole[yy, xx] and not labels[yy, xx]:
                    labels[yy, xx] = label
                    queue.append((yy, xx))
        ys, xs = np.array(members).T
        tall, wide = (ys.max() - ys.min() + 1) * HOLE_FINE, (xs.max() - xs.min() + 1) * HOLE_FINE
        area = len(ys) * HOLE_FINE ** 2
        rim, floor = float(np.median(lowest[ys, xs])), float(near[ys, xs].min())
        if (area >= HOLE_AREA and area >= HOLE_FILL * tall * wide and max(tall, wide) <= HOLE_ASPECT * min(tall, wide)
                and rim - floor >= HOLE_DEPTH):
            rim_of.append(rim)
            floor_of.append(floor)
        else:
            labels[ys, xs] = -1
            rim_of.append(np.inf)
            floor_of.append(-np.inf)
    labels[labels < 0] = 0
    for _ in range(HOLE_WALL):
        grown = labels.copy()
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            grown = np.where(grown == 0, np.roll(np.roll(labels, dy, axis=0), dx, axis=1), grown)
        labels = grown
    return labels, np.array(rim_of), np.array(floor_of)


def face_graph(parts):
    """Every face of the game mesh, numbered as `bake_geometry` numbers them,
    with its neighbours across shared edges and the cost of stepping to each:
    the distance between centres, more for a sharper turn."""
    centres, normals, neighbours, areas, part = [], [], [], [], []
    first = 0
    for index, ob in enumerate(parts):
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        bm.transform(ob.matrix_world)
        bm.faces.ensure_lookup_table()
        for f in bm.faces:
            centres.append(f.calc_center_median()[:])
            normals.append(f.normal.normalized()[:])
            neighbours.append([first + h.index for e in f.edges for h in e.link_faces if h.index != f.index])
            areas.append(f.calc_area())
            part.append(index)
        first += len(bm.faces)
        bm.free()
    centres, normals = np.array(centres), np.array(normals)
    costs = []
    for f, steps in enumerate(neighbours):
        d = np.linalg.norm(centres[steps] - centres[f], axis=1)
        turn = np.arccos(np.clip(normals[steps] @ normals[f], -1, 1))
        costs.append(d * (1 + BEND * turn))
    return neighbours, costs, np.array(areas), np.array(part)


def fill_across_surface(zone_flat, face_of, faces, neighbours, costs, areas, part):
    """Unread texels (-1) take their face's majority, their part's plate
    majority if the face is a plate, or the nearest known face's zone by a
    walk over the mesh. Returns the filled zones, the share of faces that
    were known, and the share of faces set as plates."""
    read = zone_flat >= 0
    votes = np.zeros((faces, 3), dtype=np.int64)
    np.add.at(votes, (face_of[read], zone_flat[read]), 1)
    texels = np.bincount(face_of, minlength=faces)
    count = votes.sum(axis=1)
    known = (count > 0) & (count >= KNOWN * texels)
    face_zone = np.where(known, votes.argmax(axis=1), -1)
    big = areas >= np.percentile(areas, PLATE)
    plates = np.zeros(faces, dtype=bool)
    for p in np.unique(part):
        seen = (part == p) & known & big
        if not seen.any():
            continue
        majority = np.argmax([areas[seen & (face_zone == k)].sum() for k in range(3)])
        unseen = (part == p) & ~known & big
        face_zone[unseen] = majority
        plates |= unseen
    known = known | plates
    dist = np.where(known, 0.0, np.inf)
    heap = [(0.0, int(f)) for f in np.flatnonzero(known)]
    heapq.heapify(heap)
    while heap:
        d, f = heapq.heappop(heap)
        if d > dist[f]:
            continue
        for h, c in zip(neighbours[f], costs[f]):
            if d + c < dist[h]:
                dist[h] = d + c
                face_zone[h] = face_zone[f]
                heapq.heappush(heap, (d + c, h))
    face_zone[face_zone < 0] = 1
    return (np.where(read, zone_flat, face_zone[face_of]), float((known & ~plates).mean()),
            float(plates.mean()))


def main():
    global BRIGHT, HOLE_REACH, HOLE_DEPTH, NO_HOLES
    args = sys.argv[sys.argv.index("--") + 1:]
    positional = []
    it = iter(args)
    for arg in it:
        if arg == "--no-holes":
            NO_HOLES = True
        elif arg == "--bright":
            BRIGHT = int(next(it))
        elif arg == "--hole-reach":
            HOLE_REACH = int(next(it))
        elif arg == "--hole-depth":
            HOLE_DEPTH = int(next(it))
        else:
            positional.append(arg)
    blend, parts_path, prefix, out = positional
    out = Path(out)
    report = json.loads(Path(parts_path).read_text())
    lo, hi = report["bounds"]["min"], report["bounds"]["max"]
    cx, cy, cz = ((a + b) / 2 for a, b in zip(lo, hi))

    concept = {}
    for view in VIEWS:
        img = bpy.data.images.load(f"{prefix}-{view}.png")
        size = img.size[0]
        pixels = np.array(img.pixels[:], dtype=np.float32).reshape(size, size, 4)[::-1, :, :3] * 255
        concept[view] = class_map(pixels)
    size = next(iter(concept.values())).shape[0]
    units = report["sheet"]["orthographic_units_per_pixel"] * report["sheet"]["panel_pixels"] / size
    half = size / 2
    toward = {"front": np.array([0, -1, 0]), "left": np.array([1, 0, 0]), "back": np.array([0, 1, 0]),
              "right": np.array([-1, 0, 0]), "top": np.array([0, 0, 1])}

    def project(view, p, units=units, half=half):
        """Blender points (N, 3) to that view's concept pixels, as the
        turnaround draws the original: archive (x, y, z) is Blender (x, -y... );
        or to a finer map's, given its units a pixel and half its size."""
        x, y, z = p[..., 0], p[..., 2], -p[..., 1]  # archive axes
        return {
            "front": (half + (x - cx) / units, half - (y - cy) / units),
            "left": (half - (z - cz) / units, half - (y - cy) / units),
            "back": (half - (x - cx) / units, half - (y - cy) / units),
            "right": (half + (z - cz) / units, half - (y - cy) / units),
            "top": (half + (x - cx) / units, half + (z - cz) / units),
        }[view]

    bpy.ops.wm.open_mainfile(filepath=blend)
    for lc in bpy.context.view_layer.layer_collection.children:
        lc.exclude = lc.name == "high"
    bpy.context.view_layer.update()
    low = [ob for ob in bpy.data.collections["low"].objects if ob.type == "MESH"]
    parts = [ob for ob in low if ob.data.uv_layers and not ob.name.endswith("WINSH") and "DECL" not in ob.name]

    # Every triangle of the game mesh, in the world, for depth and silhouette.
    triangles = []
    for ob in low:
        m = np.array(ob.matrix_world)
        verts = np.array([v.co[:] + (1.0,) for v in ob.data.vertices]) @ m.T
        ob.data.calc_loop_triangles()
        for t in ob.data.loop_triangles:
            triangles.append(verts[list(t.vertices), :3])
    triangles = np.array(triangles)

    depth, registration, report_views = {}, {}, {}
    ys, xs = np.mgrid[0:size, 0:size]
    for view in VIEWS:
        d = triangles @ toward[view]  # larger is nearer the eye
        zbuf = depth_map(*project(view, triangles), d, size)
        depth[view] = zbuf

        model = np.isfinite(zbuf)
        target = concept[view] != BACKGROUND

        def iou(scale, dx, dy):
            sx = np.clip(((xs - half - dx) / scale + half).round().astype(int), 0, size - 1)
            sy = np.clip(((ys - half - dy) / scale + half).round().astype(int), 0, size - 1)
            t = target[sy, sx]
            return (model & t).sum() / max((model | t).sum(), 1)

        best = (iou(1.0, 0, 0), 1.0, 0, 0)
        unregistered = best[0]
        for scale in np.arange(0.90, 1.101, 0.02):
            for dx in range(-REGISTER, REGISTER + 1, 2):
                for dy in range(-REGISTER, REGISTER + 1, 2):
                    score = iou(scale, dx, dy)
                    if score > best[0]:
                        best = (score, float(scale), dx, dy)
        _, scale, dx, dy = best
        for fs in (scale - 0.01, scale, scale + 0.01):
            for fx in (dx - 1, dx, dx + 1):
                for fy in (dy - 1, dy, dy + 1):
                    score = iou(fs, fx, fy)
                    if score > best[0]:
                        best = (score, float(fs), fx, fy)
        registration[view] = best[1:]
        report_views[view] = {"overlap": round(unregistered, 3), "registered": round(best[0], 3),
                              "scale": round(best[1], 3), "shift": [best[2], best[3]]}
        print(f"zones: {view:6s} registered {unregistered:.3f} -> {best[0]:.3f} "
              f"(scale {best[1]:.2f}, shift {best[2]:+d}, {best[3]:+d})")

    atlas = bpy.data.images.get("ao")
    atlas_size = atlas.size[0] if atlas else 2048
    position, normal, covered, face_index = bake_geometry(parts, atlas_size)
    neighbours, costs, areas, part = face_graph(parts)
    covered &= face_index >= 0
    p = position[covered]
    n = normal[covered]
    n = n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-6)
    print(f"zones: {covered.sum()} texels to classify")

    score = np.full((len(p), len(VIEWS)), -np.inf, dtype=np.float32)
    sampled = np.full((len(p), len(VIEWS)), BACKGROUND, dtype=np.int8)
    for k, view in enumerate(VIEWS):
        facing = n @ toward[view]
        px, py = project(view, p)
        ix = np.clip(px.astype(int), 0, size - 1)
        iy = np.clip(py.astype(int), 0, size - 1)
        # Visible if nothing in the depth map sits in front of it, allowing
        # for the pixel's footprint on a surface seen at a slant.
        slope = np.sqrt(np.clip(1 - facing ** 2, 0, 1)) / np.maximum(facing, 0.05)
        visible = p @ toward[view] >= depth[view][iy, ix] - (3.0 + units * slope)
        scale, dx, dy = registration[view]
        sx = np.clip(((px - half - dx) / scale + half).astype(int), 0, size - 1)
        sy = np.clip(((py - half - dy) / scale + half).astype(int), 0, size - 1)
        cls = concept[view][sy, sx]
        ok = (facing >= FACING) & visible & (cls != BACKGROUND)
        score[:, k] = np.where(ok, facing, -np.inf)
        sampled[:, k] = cls
    best = score.argmax(axis=1)
    read = np.isfinite(score.max(axis=1))
    zone_flat = np.where(read, sampled[np.arange(len(p)), best], -1)

    filled, known_share, plate_share = fill_across_surface(
        zone_flat.astype(np.int64), face_index[covered], len(neighbours), neighbours, costs, areas, part)
    ao_image = bpy.data.images.load(str(Path(blend).parent / "ao.png"))
    ao_image.colorspace_settings.name = "Non-Color"
    ao = np.array(ao_image.pixels[:], dtype=np.float32).reshape(atlas_size, atlas_size, 4)[..., 0][covered]
    filled = np.where((zone_flat < 0) & (filled == 2) & (ao >= DEEP), 1, filled)

    # The model's round holes (rule 6), each view seeing down their axes.
    fine = int(np.ceil(size * units / HOLE_FINE))
    beside_reach = int(np.ceil(HOLE_BESIDE / HOLE_FINE))
    inside = np.zeros(len(p), dtype=bool)
    beside = np.zeros(len(p), dtype=bool)
    kept = 0
    for view in (() if NO_HOLES else VIEWS):
        near = depth_map(*project(view, triangles, HOLE_FINE, fine / 2), triangles @ toward[view], fine)
        labels, rim, floor = round_holes(near)
        kept += len(np.unique(labels)) - 1
        if not labels.any():
            continue
        for label in np.unique(labels[labels > 0]):
            ys, xs = np.nonzero(labels == label)
            print(f"zones: {view} hole at ({(xs.mean() - fine / 2) * HOLE_FINE:.0f}, "
                  f"{(fine / 2 - ys.mean()) * HOLE_FINE:.0f}), {(np.ptp(xs) + 1) * HOLE_FINE:.0f} by "
                  f"{(np.ptp(ys) + 1) * HOLE_FINE:.0f} with its walls, {rim[label] - floor[label]:.0f} deep")
        px, py = project(view, p, HOLE_FINE, fine / 2)
        ix = np.clip(px.astype(int), 0, fine - 1)
        iy = np.clip(py.astype(int), 0, fine - 1)
        which = labels[iy, ix]
        ahead = p @ toward[view]
        # In a hole: below its rim, not past its floor (the far side of the
        # Mech projects there too).
        here = (which > 0) & (ahead <= rim[which] - 1.0) & (ahead >= floor[which] - 3.0)
        inside |= here
        # Beside one: on the face round it, at its rim's height and facing
        # down its axis (the pod's chamfer passes through that height too).
        around, grown = labels > 0, labels.copy()
        for _ in range(beside_reach):
            around = shift_all(around, np.logical_or)
            grown = np.where(grown == 0, shift_all(grown, np.maximum), grown)
        near_one = grown[iy, ix]
        beside |= (around[iy, ix] & (which == 0) & (near_one > 0) & (np.abs(ahead - rim[near_one]) <= 3.0)
                   & (n @ toward[view] >= HOLE_FACING))
    opened = (filled != 1) & beside & ~inside
    filled = np.where(opened, 1, filled)
    filled = np.where(inside, 2, filled)
    print(f"zones: {kept} round holes in the model; {inside.sum()} texels in them made cavity, "
          f"{opened.sum()} of the face beside them read as cavity or armour made machinery")
    zone = np.full(covered.shape, -1, dtype=np.int8)
    zone[covered] = filled
    print(f"zones: read from a view {read.mean():.1%} of texels; {known_share:.1%} of faces known, "
          f"{plate_share:.1%} unread plates, the rest walked across the surface")

    # Settle speckle, then soften the steps between zones.
    votes = np.stack([box_sum((zone == k) & covered, MODE // 2) for k in range(3)])
    zone = np.where(covered, votes.argmax(axis=0), -1)
    masks = np.stack([box_sum((zone == k) & covered, 1) for k in range(3)], axis=-1)
    total = masks.sum(axis=-1, keepdims=True)
    masks = np.where(total > 0, masks / np.maximum(total, 1e-6), 0)
    # Bleed into the gaps between islands so a sample at an island's edge
    # does not pick up black.
    filled = total[..., 0] > 0
    for _ in range(6):
        grown = np.stack([box_sum(masks[..., k] * filled, 1) for k in range(3)], axis=-1)
        count = box_sum(filled, 1)[..., None]
        newly = ~filled & (count[..., 0] > 0)
        masks[newly] = (grown / np.maximum(count, 1e-6))[newly]
        filled |= newly

    out.mkdir(parents=True, exist_ok=True)
    view_colours = np.array([[1, 0, 0], [0, 1, 0], [0, 0, 1], [1, 1, 0], [1, 0, 1]], dtype=np.float32)
    which = np.zeros(covered.shape + (4,), dtype=np.float32)
    which[..., 3] = 1
    which[covered, :3] = np.where(read[:, None], view_colours[best], 0)
    img = bpy.data.images.new("read", atlas_size, atlas_size, alpha=False)
    img.colorspace_settings.name = "Non-Color"
    img.pixels.foreach_set(which.ravel())
    img.filepath_raw = str(out / "read.png")
    img.file_format = "PNG"
    img.save()

    img = bpy.data.images.new("zones", atlas_size, atlas_size, alpha=False)
    img.colorspace_settings.name = "Non-Color"
    rgba = np.concatenate([masks, np.ones(masks.shape[:2] + (1,))], axis=-1).astype(np.float32)
    img.pixels.foreach_set(rgba.ravel())
    img.filepath_raw = str(out / "zones.png")
    img.file_format = "PNG"
    img.save()
    shares = {ZONE_NAMES[k]: round(float((zone[covered] == k).mean()), 3) for k in range(3)}
    (out / "zones.json").write_text(json.dumps({
        "concept": prefix, "views": report_views, "texels": int(covered.sum()),
        "read_from_a_view": round(float(read.mean()), 3), "faces_known": round(known_share, 3),
        "faces_plates": round(plate_share, 3),
        "shares": shares,
        "rules": {"facing": FACING, "cavity_below": CAVITY, "armour_warmth_at_least": WARM,
                  "armour_brightness_at_least": BRIGHT, "pierced_cavity_share": PIERCED,
                  "pierced_radius": PIERCED_RADIUS, "ink_line": LINE, "majority_square": MODE,
                  "face_known": KNOWN, "bend": BEND, "deep": DEEP, "plate_percentile": PLATE,
                  "hole_fine": HOLE_FINE, "hole_reach": HOLE_REACH, "hole_step": HOLE_STEP,
                  "hole_area": HOLE_AREA, "hole_fill": HOLE_FILL, "hole_aspect": HOLE_ASPECT,
                  "hole_depth": HOLE_DEPTH, "hole_wall": HOLE_WALL, "hole_beside": HOLE_BESIDE,
                  "hole_facing": HOLE_FACING}}, indent=1))
    print("zones: wrote zones.png and zones.json;", ", ".join(f"{k} {v:.1%}" for k, v in shares.items()))


main()
