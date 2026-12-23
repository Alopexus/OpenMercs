"""What the atlas stages share: per-texel geometry, and the plates.

Imported by `zones.py`, `material.py` and `markings.py`, which Blender runs as
scripts; each puts this directory on `sys.path` first. Every stage that
numbers faces or plates numbers them here, so a plate in `markings.py` is the
same plate `material.py` tints and `camo.png` records.

So is the atlas itself (`unwrap`), which `bake.py` lays out once: one island a
plate, so a panel is one piece of texture however its faces fall.

So is the insignia plates' layout (`insignia_frame`): `markings.py` lays
the team's insignia out on the armour under each plate in that frame. And the
windscreen's shading (`smooth_glass`), which `finalise.py` gives the model and
`camo_preview.py` a Mech finalised before it did.
"""
import bmesh
import bpy
import numpy as np
from mathutils import Vector

# A plate grows across faces turning less than the first of these, and never
# past the second from its seed.
PLATE_ANGLES = (12, 35)
# The atlas (`unwrap`): the gap between islands as a fraction of its side (4
# pixels at 2048, at least twice the bake's bleed), and the thinnest an island
# may be, in texels, measured as twice its area over its perimeter. The first
# atlas (Smart UV Project at 89 degrees) cut the Commando into about 3,000
# islands and the Catapult into more, many a single sliver less than a texel
# across, which no bake or zone could write: the owner saw its flaws on the
# Commando, and the Catapult's pod backs smeared.
UNWRAP_GAP = 0.002
MIN_TEXELS = 4.0
# The islands' own growth, wider than a marking's plate: an island may curve
# further, and fewer islands waste less of the atlas in gaps. Markings lay a
# decal out by position, not by island, so the two need not agree. Measured on
# the Commando (islands, atlas used, surface stretched past 1.5x): at the
# plates' own (12, 35) 2,523, 39.6%, 1.1%, a texel 14% coarser than Smart UV
# Project's 42.9%; (45, 90) 817, 47.9%, 2.2%; (50, 100) 578, 49.8%, 7.9%;
# (60, 120) 308, 60.1%, 35.4%. Past (45, 90) the stretch grows faster than
# the texels.
UNWRAP_ANGLES = (45, 90)
# `resplit`: a face is squashed under this share of its island's texel density (area), and an island is cut again
# when that share of its surface is squashed.
RESPLIT_DENSITY = 0.1
RESPLIT_SHARE = 0.03
# and the most a thin island is then enlarged: a sliver of no width enlarged to MIN_TEXELS was as long as the atlas.
RESPLIT_GROW = 4.0
# Each island is turned square to the texel grid, and the pack turns islands
# only by quarter turns: packed at any angle, a third of the Catapult's flat
# upright plates lay more than 20 degrees off the grid and mirrored plates
# came out at different angles, so one knee's hazard band stepped along every
# edge and its mirror's did not (the owner's note, 2026-09-27). What is
# squared is the world's up on a face, or on a face within ORIENT_LEVEL of
# level the Mech's back, averaged over the island modulo 90 degrees: turning
# the plain average onto the atlas's up did half as well, because an island
# that wraps a curve pulls it off. Measured on the Catapult's flat upright
# plates (median off the grid, within 3 degrees, past 20; atlas used): packed
# at any angle 6.9, 32%, 32%, 40.5%; the plain average 2.9, 51%, 14%, 34.6%;
# modulo 90 degrees 1.6, 64%, 11%, 36.0%. The rest lie on islands that curve.
ORIENT_LEVEL = 0.6


def bake_geometry(parts, size):
    """Each texel's world position, true normal, coverage and face, baked from
    the game mesh itself into float images. Faces are numbered across every
    part in order; a texel no face covers has face -1."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 1
    bake = scene.render.bake
    bake.use_selected_to_active = False
    bake.use_clear = True
    bake.margin = 0

    mat = bpy.data.materials.new("geometry-bake")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    geometry = nodes.new("ShaderNodeNewGeometry")
    emission = nodes.new("ShaderNodeEmission")
    output = nodes.new("ShaderNodeOutputMaterial")
    links.new(emission.outputs["Emission"], output.inputs["Surface"])
    target = nodes.new("ShaderNodeTexImage")
    one = nodes.new("ShaderNodeRGB")
    one.outputs[0].default_value = (1, 1, 1, 1)
    face = nodes.new("ShaderNodeAttribute")
    face.attribute_type = "GEOMETRY"
    face.attribute_name = "zone_face"
    first = 1
    for ob in parts:
        attribute = ob.data.attributes.get("zone_face") or ob.data.attributes.new("zone_face", "FLOAT", "FACE")
        attribute.data.foreach_set("value", np.arange(first, first + len(ob.data.polygons), dtype=np.float32))
        first += len(ob.data.polygons)
    saved = {ob.name: list(ob.data.materials) for ob in parts}
    for ob in parts:
        ob.data.materials.clear()
        ob.data.materials.append(mat)
    bpy.ops.object.select_all(action="DESELECT")
    for ob in parts:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]

    out = {}
    for name, socket in (("position", geometry.outputs["Position"]),
                         ("normal", geometry.outputs["True Normal"]),
                         ("coverage", one.outputs[0]),
                         ("face", face.outputs["Fac"])):
        img = bpy.data.images.new(name, size, size, alpha=False, float_buffer=True)
        img.colorspace_settings.name = "Non-Color"
        img.generated_color = (0, 0, 0, 1)
        target.image = img
        nodes.active = target
        links.new(socket, emission.inputs["Color"])
        bpy.ops.object.bake(type="EMIT")
        out[name] = np.array(img.pixels[:], dtype=np.float32).reshape(size, size, 4)[..., :3]
    for ob in parts:
        ob.data.materials.clear()
        for m in saved[ob.name]:
            ob.data.materials.append(m)
    return (out["position"], out["normal"], out["coverage"][..., 0] > 0.5,
            np.rint(out["face"][..., 0]).astype(np.int64) - 1)


def grow_plates(bm, first=0, angles=PLATE_ANGLES):
    """`plates`' growth on one mesh: each face's plate, numbered from `first`,
    and the next free number."""
    step, reach = (np.cos(np.radians(a)) for a in angles)
    count = first
    label = np.full(len(bm.faces), -1)
    for seed in sorted(bm.faces, key=lambda f: -f.calc_area()):
        if label[seed.index] >= 0:
            continue
        label[seed.index] = count
        stack = [seed]
        while stack:
            f = stack.pop()
            for e in f.edges:
                for h in e.link_faces:
                    if (label[h.index] < 0 and h.normal.dot(f.normal) >= step
                            and h.normal.dot(seed.normal) >= reach):
                        label[h.index] = count
                        stack.append(h)
        count += 1
    return label, count


def island_thickness(bm, label, measure):
    """Each plate's thickness, twice its area over its perimeter, where
    `measure(face)` gives a face's area and `measure(face, edge)` an edge's
    length in the same space."""
    area, perimeter = {}, {}
    for f in bm.faces:
        k = label[f.index]
        area[k] = area.get(k, 0.0) + measure(f)
        for e in f.edges:
            if not any(h is not f and label[h.index] == k for h in e.link_faces):
                perimeter[k] = perimeter.get(k, 0.0) + measure(f, e)
    return {k: 2 * area[k] / max(perimeter.get(k, 0.0), 1e-12) for k in area}


def dense_faces(ob, region):
    """Which of a part's faces a `dense` region takes: its centre inside the
    box (world x0..x1, z0..z1), in front of the Mech's middle (y below 0,
    -y forward), and not facing away from the front (its normal's -y at least
    -0.1, as `face_paint.py`'s projection reaches)."""
    x0, x1, z0, z1 = region
    world = ob.matrix_world
    turn = world.to_3x3()
    picked = set()
    for f in ob.data.polygons:
        c = world @ f.center
        n = (turn @ f.normal).normalized()
        if x0 <= c.x <= x1 and z0 <= c.z <= z1 and c.y < 0 and -n.y >= -0.1:
            picked.add(f.index)
    return picked


def unwrap(parts, size, gap=UNWRAP_GAP, min_texels=MIN_TEXELS, angles=None, dense=None, resplit=False):
    """**The atlas: one island a plate, none thinner than `min_texels`.**

    `dense` (opt-in: (part name, (x0, x1, z0, z1), factor)) gives one region
    of one part `factor` times the texel density along each side: its faces
    (`dense_faces`) are cut from their plates into islands of their own and
    scaled up before the pack, which then fits every island to the atlas as
    before, so the rest comes out a little coarser. Made for the Atlas's
    face, which carries the owner's skull artwork (2026-11-22): at the one
    density its smallest strokes, about 3.7 units, were one or two texels.

    1. Each part's faces are grown into plates (`grow_plates`), and a plate too
       thin for `min_texels` at the density the atlas will have is merged into
       the neighbour it shares the longest edge with, so a sliver goes with its
       panel instead of becoming an island of its own.
    2. Seams on the plates' borders; an angle-based unwrap, each island scaled
       to one texel density and turned square to the texel grid (`orient`,
       ORIENT_LEVEL); packed, turning islands only by quarter turns.
    3. An island still thinner than `min_texels` after the pack is enlarged
       about its centre to that thickness, and the atlas packed again: a small
       surface is given more texels than its share rather than fewer than it
       can hold.

    `resplit` (opt-in, the Nova's arms, 2026-12-23): an island that wraps a
    closed or branching shape (thin plates merged round a clevis) comes out of
    the angle-based unwrap with most of its surface squashed into a point: a
    tenth of each arm had no texels, and nothing said so. Such an island
    (RESPLIT_SHARE of its area under RESPLIT_DENSITY of its own density) is cut
    into its faces' six directions, and everything unwrapped again.

    Returns what the atlas came to."""
    import math

    total_area = sum(p.area for ob in parts for p in ob.data.polygons)
    # The density a half-used atlas gives, for judging a plate before the pack.
    density = size * math.sqrt(0.5 / max(total_area, 1e-9))
    labels = {}
    merged = 0
    dense_labels = set()
    if dense is not None and dense[0] not in {ob.name for ob in parts}:
        raise ValueError(f"dense: no part {dense[0]}")
    for ob in parts:
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        bm.faces.ensure_lookup_table()
        label, _ = grow_plates(bm, 0, angles or UNWRAP_ANGLES)
        for _ in range(8):
            thick = island_thickness(bm, label,
                                     lambda f, e=None: e.calc_length() if e else f.calc_area())
            thin = {k for k, t in thick.items() if t * density < min_texels}
            if not thin:
                break
            changed = False
            faces_of = {}
            for f in bm.faces:
                faces_of.setdefault(label[f.index], []).append(f)
            for k in sorted(thin):
                shared = {}
                for f in faces_of.get(k, []):
                    if label[f.index] != k:
                        continue
                    for e in f.edges:
                        for h in e.link_faces:
                            other = label[h.index]
                            if other != k:
                                shared[other] = shared.get(other, 0.0) + e.calc_length()
                if shared:
                    into = max(shared, key=shared.get)
                    for f in faces_of.get(k, []):
                        label[f.index] = into
                    faces_of.setdefault(into, []).extend(faces_of.pop(k, []))
                    merged += 1
                    changed = True
            if not changed:
                break
        if dense is not None and ob.name == dense[0]:
            # The region's faces become islands of their own: their plates'
            # numbers moved past every other, so seams fall on its border.
            picked = dense_faces(ob, dense[1])
            offset = int(max(label)) + 1
            for f in bm.faces:
                if f.index in picked:
                    label[f.index] += offset
            dense_labels = {int(label[i]) for i in picked}
        for e in bm.edges:
            faces = e.link_faces
            e.seam = bool(len(faces) == 2 and label[faces[0].index] != label[faces[1].index])
        bm.to_mesh(ob.data)
        bm.free()
        labels[ob.name] = label

    bpy.ops.object.select_all(action="DESELECT")
    for ob in parts:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]

    def pack():
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.select_all(action="SELECT")
        bpy.ops.uv.pack_islands(udim_source="CLOSEST_UDIM", rotate=True, rotate_method="CARDINAL",
                                shape_method="CONCAVE", margin_method="FRACTION", margin=gap)
        bpy.ops.object.mode_set(mode="OBJECT")

    def orient():
        """Turn each island so its faces' up (the world's, or the Mech's back
        on a face near level) lies along the texel grid, averaged modulo 90
        degrees, since a quarter turn keeps an edge on the grid."""
        for ob in parts:
            bm = bmesh.new()
            bm.from_mesh(ob.data)
            uv = bm.loops.layers.uv.active
            label = labels[ob.name]
            world = ob.matrix_world
            want = {}
            for f in bm.faces:
                p = [world @ l.vert.co for l in f.loops[:3]]
                t = [l[uv].uv for l in f.loops[:3]]
                e1, e2 = p[1] - p[0], p[2] - p[0]
                n = e1.cross(e2)
                area = n.length / 2
                if area < 1e-9:
                    continue
                n.normalize()
                up = Vector((0.0, 0.0, 1.0)) if abs(n.z) <= ORIENT_LEVEL else Vector((0.0, 1.0, 0.0))
                up -= n * up.dot(n)
                if up.length < 1e-6:
                    continue
                up.normalize()
                # Up as a e1 + b e2 in the face's plane, and so in the atlas.
                g11, g12, g22 = e1.dot(e1), e1.dot(e2), e2.dot(e2)
                r1, r2 = up.dot(e1), up.dot(e2)
                det = g11 * g22 - g12 * g12
                if abs(det) < 1e-12:
                    continue
                a = (r1 * g22 - r2 * g12) / det
                b = (r2 * g11 - r1 * g12) / det
                d = (t[1] - t[0]) * a + (t[2] - t[0]) * b
                if d.length < 1e-12:
                    continue
                four = 4 * math.atan2(d.y, d.x)
                w = want.setdefault(label[f.index], [0.0, 0.0])
                w[0] += math.cos(four) * area
                w[1] += math.sin(four) * area
            faces_of = {}
            for f in bm.faces:
                faces_of.setdefault(label[f.index], []).append(f)
            for k, (x, y) in want.items():
                if x * x + y * y < 1e-18:
                    continue
                turn = -math.atan2(y, x) / 4
                c, s = math.cos(turn), math.sin(turn)
                loops = [l for f in faces_of[k] for l in f.loops]
                centre = sum((l[uv].uv for l in loops), loops[0][uv].uv * 0) / len(loops)
                for l in loops:
                    q = l[uv].uv - centre
                    l[uv].uv = centre + Vector((c * q.x - s * q.y, s * q.x + c * q.y))
            bm.to_mesh(ob.data)
            bm.free()

    def flatten():
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.unwrap(method="ANGLE_BASED", fill_holes=True, correct_aspect=True,
                          margin_method="FRACTION", margin=gap)
        bpy.ops.uv.select_all(action="SELECT")
        bpy.ops.uv.average_islands_scale()
        bpy.ops.object.mode_set(mode="OBJECT")

    flatten()
    resplit_count = 0
    for turn in range(4 if resplit else 0):
        again = 0
        for ob in parts:
            label = labels[ob.name]
            bm = bmesh.new()
            bm.from_mesh(ob.data)
            bm.faces.ensure_lookup_table()
            uv = bm.loops.layers.uv.active
            faces_of = {}
            for f in bm.faces:
                faces_of.setdefault(int(label[f.index]), []).append(f)
            fresh = int(max(label)) + 1
            for k, faces in faces_of.items():
                rows = []
                for f in faces:
                    c = [l[uv].uv for l in f.loops]
                    rows.append((sum(abs((c[i] - c[0]).cross(c[i + 1] - c[0])) / 2 for i in range(1, len(c) - 1)), f.calc_area()))
                flat, solid = sum(r[0] for r in rows), sum(r[1] for r in rows)
                # The island's own density, by its better half: a squashed majority drags the mean with it.
                ratios = sorted(r[0] / max(r[1], 1e-9) for r in rows)
                own = max(flat / max(solid, 1e-9), ratios[len(ratios) // 2])
                bad = sum(a3 for a2, a3 in rows if a2 < RESPLIT_DENSITY * own * a3)
                if len(faces) < 3 or bad < RESPLIT_SHARE * solid:
                    continue
                again += 1
                way = {}
                for f in faces:
                    n = f.normal
                    axis = max(range(3), key=lambda i: abs(n[i]))
                    way[f] = (axis, n[axis] > 0)
                left = set(faces)
                while left:
                    seed = left.pop()
                    stack = [seed]
                    while stack:
                        f = stack.pop()
                        label[f.index] = fresh
                        for e in f.edges:
                            for h in e.link_faces:
                                if h in left and way[h] == way[seed]:
                                    left.discard(h)
                                    stack.append(h)
                    fresh += 1
                # The slivers go with the neighbour they share most with, but in the last turn, so that a merge
                # that squashes again is not the end of it.
                for _ in range(6 if turn < 3 else 0):
                    inside = set(faces)
                    sub = {}
                    for f in faces:
                        sub.setdefault(int(label[f.index]), []).append(f)
                    changed = False
                    for j, group in sorted(sub.items(), key=lambda kv: sum(f.calc_area() for f in kv[1])):
                        group = [f for f in group if label[f.index] == j]
                        rim, shared = 0.0, {}
                        for f in group:
                            for e in f.edges:
                                others = [h for h in e.link_faces if h is not f]
                                if all(label[h.index] == j for h in others) and others:
                                    continue
                                rim += e.calc_length()
                                for h in others:
                                    if h in inside:
                                        shared[int(label[h.index])] = shared.get(int(label[h.index]), 0.0) + e.calc_length()
                        thick = 2 * sum(f.calc_area() for f in group) / max(rim, 1e-9)
                        if shared and thick * density < min_texels:
                            into = max(shared, key=shared.get)
                            for f in group:
                                label[f.index] = into
                            changed = True
                    if not changed:
                        break
            for e in bm.edges:
                faces = e.link_faces
                e.seam = bool(len(faces) == 2 and label[faces[0].index] != label[faces[1].index])
            bm.to_mesh(ob.data)
            bm.free()
        if not again:
            break
        resplit_count += again
        flatten()
    dense_report = None
    if dense is not None:
        ob = bpy.data.objects[dense[0]]
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        uv = bm.loops.layers.uv.active
        label = labels[ob.name]
        count = 0
        for k in dense_labels:
            loops = [l for f in bm.faces if label[f.index] == k for l in f.loops]
            if not loops:
                continue
            centre = sum((l[uv].uv for l in loops), loops[0][uv].uv * 0) / len(loops)
            for l in loops:
                l[uv].uv = centre + (l[uv].uv - centre) * dense[2]
            count += 1
        bm.to_mesh(ob.data)
        bm.free()
        dense_report = {"part": dense[0], "box": list(dense[1]), "factor": dense[2], "islands": count,
                        "faces": sum(1 for f in ob.data.polygons if label[f.index] in dense_labels)}
    orient()
    pack()

    def uv_measure(uv):
        def measure(f, e=None):
            if e is None:
                c = [l[uv].uv for l in f.loops]
                return sum(abs((c[k] - c[0]).cross(c[k + 1] - c[0])) / 2 for k in range(1, len(c) - 1))
            loop = next(l for l in f.loops if l.edge is e)
            return (loop[uv].uv - loop.link_loop_next[uv].uv).length
        return measure

    def audit():
        islands = thin = 0
        smallest = math.inf
        used = 0.0
        for ob in parts:
            bm = bmesh.new()
            bm.from_mesh(ob.data)
            uv = bm.loops.layers.uv.active
            thick = island_thickness(bm, labels[ob.name], uv_measure(uv))
            islands += len(thick)
            for t in thick.values():
                smallest = min(smallest, t * size)
                thin += t * size < min_texels
            used += sum(uv_measure(uv)(f) for f in bm.faces)
            bm.free()
        return islands, thin, smallest, used

    islands, thin, smallest, used = audit()
    before = (thin, smallest)
    if thin:
        for ob in parts:
            bm = bmesh.new()
            bm.from_mesh(ob.data)
            uv = bm.loops.layers.uv.active
            label = labels[ob.name]
            thick = island_thickness(bm, label, uv_measure(uv))
            grow = {k: min(min_texels / max(t * size, 1e-6), RESPLIT_GROW if resplit else math.inf)
                    for k, t in thick.items() if t * size < min_texels}
            for k, factor in grow.items():
                loops = [l for f in bm.faces if label[f.index] == k for l in f.loops]
                centre = sum((l[uv].uv for l in loops), loops[0][uv].uv * 0) / len(loops)
                for l in loops:
                    l[uv].uv = centre + (l[uv].uv - centre) * factor
            bm.to_mesh(ob.data)
            bm.free()
        pack()
        islands, thin, smallest, used = audit()
    texel = math.sqrt(total_area / max(used * size * size, 1e-9))
    report = {"islands": islands, "plates_merged": merged, "units_per_texel": round(texel, 3), "thin_before": before[0],
              "thinnest_before_texels": round(before[1], 2), "thin_after": thin,
              "thinnest_texels": round(smallest, 2), "atlas_used": round(used, 4)}
    if dense_report is not None:
        report["dense"] = dense_report
    if resplit:
        report["resplit"] = resplit_count
    return report


def plates(parts):
    """Split every part's faces into plates, and give each plate a random
    value in a face attribute, `plate`.

    A plate grows from its largest face across neighbours that turn less than
    PLATE_ANGLES[0] from the face they are reached from and less than
    PLATE_ANGLES[1] from the seed, so a flat or gently curved panel is one
    plate and a box's six sides are six. Returns each face's plate, numbered
    across every part in `bake_geometry`'s order, and the plates' values."""
    rng = np.random.default_rng(1)
    count = 0
    labels, drawn = [], []
    for ob in parts:
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        bm.faces.ensure_lookup_table()
        label, count = grow_plates(bm, count)
        bm.free()
        # One draw of every plate so far per part: the first recipe's sequence,
        # kept so the plates' values (and the patchworks) do not change.
        values = rng.random(count).astype(np.float32)
        attribute = ob.data.attributes.get("plate") or ob.data.attributes.new("plate", "FLOAT", "FACE")
        attribute.data.foreach_set("value", values[label])
        labels.append(label)
        drawn.append(values[label])
    labels, drawn = np.concatenate(labels), np.concatenate(drawn)
    plate_values = np.zeros(count, dtype=np.float32)
    plate_values[labels] = drawn
    return labels, plate_values


GLASS = "WINSH"  # the windscreen part's name ends with this


def smooth_glass(ob):
    """Shade the windscreen smooth, so its panes read as one curved visor.

    The glass is drawn as a reflection (`camo_preview.py`): a flat-shaded pane
    reflects a single direction and fills with one flat colour, which does not
    read as glass. Smoothed, the reflection grades across the visor as its
    normal turns. The normals go out in the model, so the engine sees them too."""
    for poly in ob.data.polygons:
        poly.use_smooth = True


def insignia_frame(ob):
    """An insignia plate's (a `DECL` part's; the Warhawk's is named `DECAL`, so the tools look for `DEC`) layout, in the world: its centre,
    the directions across and up it as seen from outside, its outward normal,
    and its size.

    Up is the world's up flattened onto the plate, and across runs to the
    viewer's right, so an insignia laid out in this frame reads the right way
    round on either side of the Mech and is never mirrored. Size is the
    plate's longer side: a place on the plate is
    `0.5 + (point - centre) . (across, up) / size`, 0 to 1 over the plate."""
    world = ob.matrix_world
    verts = np.array([(world @ v.co)[:] for v in ob.data.vertices])
    normal = np.zeros(3)
    for poly in ob.data.polygons:
        normal += np.array((world.to_3x3() @ poly.normal)[:]) * poly.area
    normal /= np.linalg.norm(normal)
    up = np.array([0.0, 0.0, 1.0]) - normal * normal[2]
    up /= np.linalg.norm(up)
    across = np.cross(up, normal)
    s, t = verts @ across, verts @ up
    size = max(np.ptp(s), np.ptp(t))
    centre = (across * (s.min() + s.max()) / 2 + up * (t.min() + t.max()) / 2
              + normal * float(np.mean(verts @ normal)))
    return centre, across, up, normal, size


def cut(bm, point, normal):
    """Split a watertight mesh by a plane into (behind, in front), each capped."""
    halves = []
    for keep_front in (False, True):
        half = bm.copy()
        geom = half.verts[:] + half.edges[:] + half.faces[:]
        bmesh.ops.bisect_plane(
            half,
            geom=geom,
            dist=1e-5,
            plane_co=point,
            plane_no=normal,
            clear_inner=keep_front,
            clear_outer=not keep_front,
        )
        boundary = [e for e in half.edges if e.is_boundary]
        if boundary:
            filled = bmesh.ops.triangle_fill(half, use_beauty=True, use_dissolve=False,
                                             edges=boundary, normal=normal)
            # A cap faces out of the part it closes.
            outward = normal if not keep_front else -normal
            for face in filled["geom"]:
                if isinstance(face, bmesh.types.BMFace):
                    face.normal_update()
                    if face.normal.dot(outward) < 0:
                        face.normal_flip()
        halves.append(half)
    return halves
