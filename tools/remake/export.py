"""Package a remade Mech for the engine, and check its rig (ADR 0043).

    blender -b --factory-startup --python tools/remake/export.py -- \
        <baked-dir> <painted-dir> <marked-dir> <parts.json> <package-dir> [--force]
        [--cockpit-cut <cockpit layout dir>] [--owner-hinge <authored key>]...
        [--drawn-muzzle <authored key>=<x>,<y>,<z>]... [--dark-face <dark painted-dir>]
        [--gait <field>=<value>]...

The package is the authored work the engine draws, committed under
`assets/remake/<chassis>/`; everything else the pipeline writes stays in
`imports/`. It carries **no archive numbers**:

- `model.glb`: each drawn part's game mesh **in its own node's frame**, named
  as the archive's part, with its atlas UVs and its normals (the armour flat,
  as the normal map was baked against it; the glass smooth,
  `atlas.smooth_glass`). No nodes and no materials: an unmoved node's position
  is the archive's, and the client takes it from the player's archive at load.
  Axes as `parts.json`'s (the glTF exporter's y-up is the archive's). The
  insignia plates (`DECL`) are listed but not packaged: they are the
  original's cards, moved, and the remade Mech paints the insignia on
  instead.
- the maps: `albedo.png`, `orm.png`, `paint_mask.png`, `camo.png` from
  `material.py`, `normal.png` from `bake.py`, `number.png` and `insignia.png`
  from `markings.py`.
- `remake.json`: the chassis, each part's node and whether it is drawn,
  **the moved nodes' own positions** (the owner's hinges), the maps' sizes,
  the triangle count, and the rig check. Not the Mech's height, which is the
  archive's.

**The rig check.** The simulation keeps the archive's rig (ADR 0043), so what
the fit moved is where the drawn and simulated Mechs disagree. Every node is
compared with the archive's: a moved node must be within MOVE_CAP of it (the
fit's own cap), and a fire origin or the eye, **and every hinge each turns
about** (its ancestors: the torso pivot, an arm's elevation), within
RIG_LIMIT, the owner's 10 units, or the chassis is refused (`--force`
packages it anyway and records that). A moved hinge above a muzzle does not
move it at rest, but swings it on another arc: on the Commando the torso
pivot, which carries the head, moved 9.2. The check is repeated on the package: each part rebuilt from it and the
archive's pivots must land on the fitted part within REBUILT.

**A hinge the owner moved** (`--owner-hinge <authored key>`, the Panther's
torso, 2026-11-15): a hinge moved on the owner's word past RIG_LIMIT for the
points that turn about it (the Panther's torso onto its remade waist, 51:
the drawn muzzles and eye part from the simulation's by 2 d sin(angle / 2)
as the torso turns, which he accepted). Each watched point records
`hinges_moved` over every hinge as before, and `hinges_moved_but_the_owners`
over the rest; `rig_check.owner_hinges` names each such hinge and how far it
moved. Only the rest is held to RIG_LIMIT here, and the client
(`remake::forced_with_muzzles_kept`) holds a forced package to the same.

**A drawn muzzle** (`--drawn-muzzle <authored key>=<x>,<y>,<z>`, the
Panther's PPC, 2026-11-16): where a drawn barrel's tip stands, in
`parts.json`'s axes, for the fire origin on that node, written to
`remake.json`'s `drawn_muzzles`. The fire origin itself is not moved and the
rig check is unchanged: the simulation fires from the archive's origin, and
the client draws that shot from the drawn tip, easing it onto the
simulation's line (`bolts::DRAWN_MUZZLE_EASE`; the client refuses a tip
more than 150 from its origin). The Panther's PPC barrel ends 87.9 from its
origin, 61.5 behind it and 63 outboard, after the owner shortened the
forearm. **Given again for the same node** (the Warhawk's arms, two barrels
each and one fire origin, 2026-12-22), it names the next barrel: the first is
the entry's `position`, the others its `more`, and the arm's weapons take them
in turn (`remake::barrel_of`).

**Barrels that recoil** (`--barrels <part>=<z>`, the Warhawk, 2026-12-23;
the owner: "Could we have each of the weapon (PPC) barrels recoil on each
shot before resetting to their correct position half a second later?"): the
part is cut across at that `z` (the archive's axes, about the Mech), what
stands ahead of it parted among the part's drawn muzzles by the nearest, and
each barrel written as a mesh of its own, `<part>@barrel<n>`, in the order the
arm's weapons take them. The housing is capped where they stood, so none of
its inside shows as one slides back into it. `barrels` in `remake.json` says
which is which; the client slides and heats them (`barrels.rs`).

**Barrels on the torso** (`--barrels <part>=<z>:<reach>`, the Awesome's two
chest guns, 2026-12-23): with a reach, only what stands ahead of `z` within
`<reach>` of a drawn muzzle's own line is a barrel, so the nose between the
guns stays, and the part may carry the drawn muzzles of several fire origins
(each side torso's), a barrel each. Without a reach nothing is changed.
From the cockpit the client hides the torso and its barrels alike and draws
the cockpit's cut of it, which keeps them standing still.

**A chassis's own walk** (`--gait <field>=<value>`, the Crab, 2026-12-02):
the walk's tuning fields this chassis walks on over the game's defaults, by
the names the IK lab and the client's `MERCS_MECH_GAIT_*` levers use, written
to `remake.json`'s `gait`. The client applies them to this chassis alone
(`remake::Package::gait`) and refuses a name that is no field. The Crab's,
tuned with the owner in the lab: `stride=0.7 bob=0.4 run_stride=1.71
lead=0.65 drift_step=0.6`.

**A dark face** (`--dark-face <dark painted-dir>`, the Atlas, 2026-11-22):
`material.py`'s painting of the same Mech with a darker face, whose
`albedo.png` is packaged as `albedo_dark.png` and listed in `maps`. The
client wears it under a scheme marked `"face": "dark"` in `schemes.json`
(the owner's black skull for his seven bright schemes) and shares every
other map with the albedo, so the dark painting's `orm.png`,
`paint_mask.png` and `camo.png` must be the painting's to the texel, or
nothing is packaged.
"""
import json
import shutil
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from atlas import GLASS, smooth_glass  # noqa: E402

FORMAT = "mercs-remake-package/1"
MOVE_CAP = 40.0       # fit_parts.py's cap on a moved hinge, in archive units
RIG_LIMIT = 10.0      # the most a fire origin or the eye may move (the owner, 2026-09-26)
REBUILT = 0.05        # how far a rebuilt part may land from the fitted one
MAPS = {"albedo.png": "painted", "orm.png": "painted", "paint_mask.png": "painted",
        "camo.png": "painted", "normal.png": "baked", "number.png": "marked",
        "insignia.png": "marked"}
DARK_FACE = "albedo_dark.png"
SHARED_WITH_DARK_FACE = ("orm.png", "paint_mask.png", "camo.png")


def same_pixels(a, b):
    """Whether two images hold the same size and pixels, as Blender reads them."""
    import numpy as np

    first, second = bpy.data.images.load(str(a)), bpy.data.images.load(str(b))
    try:
        if tuple(first.size) != tuple(second.size) or first.channels != second.channels:
            return False
        pixels = []
        for image in (first, second):
            values = np.empty(len(image.pixels), dtype=np.float32)
            image.pixels.foreach_get(values)
            pixels.append(values)
        return bool(np.array_equal(*pixels))
    finally:
        bpy.data.images.remove(first)
        bpy.data.images.remove(second)


def to_archive(v):
    """Blender's axes to the archive's (fit_parts.archive_to_blender, inverted)."""
    return [v[0], v[2], -v[1]]


# ------------------------------------------------- the cockpit's own head part

def cut_for_cockpit(ob, cabin):
    """**The head part as the pilot sees it from the cockpit** (the owner,
    2026-10-30: the Timber Wolf's pods seen from a leaning head in VR): the
    part less the cabin's volume, `cockpit_layout.py`'s `cabin.json` (its
    closed inner surface, the shell's faces and the glass over its rim, and
    its flat faces' planes). Cut cleanly: every face meeting a flat face's
    bounds is split along its plane, then each face whose centre the cabin
    holds (a ray straight up crosses its surface an odd number of times) is
    left out. What stands within the walls' thickness is hidden by them.
    Where the layout asks (`behind_glass`, the Warhawk's), the hull lying
    just behind the glass and along it goes too. A new mesh in the part's
    own frame."""
    from mathutils.bvhtree import BVHTree
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.transform(ob.matrix_world)
    for plane in cabin["planes"]:
        co, no = Vector(plane["co"]), Vector(plane["no"])
        lo, hi = Vector(plane["lo"]) - Vector((0.5,) * 3), Vector(plane["hi"]) + Vector((0.5,) * 3)
        meets = [f for f in bm.faces
                 if all(min(v.co[i] for v in f.verts) <= hi[i] and max(v.co[i] for v in f.verts) >= lo[i]
                        for i in range(3))]
        if meets:
            geom = meets + list({e for f in meets for e in f.edges}) + list({v for f in meets for v in f.verts})
            bmesh.ops.bisect_plane(bm, geom=geom, plane_co=co, plane_no=no)
    points = [Vector(p) for tri in cabin["surface"] for p in tri]
    tree = BVHTree.FromPolygons(points, [(3 * i, 3 * i + 1, 3 * i + 2) for i in range(len(cabin["surface"]))])
    up = Vector((0, 0, 1))

    def held(p):
        crossings, at = 0, p
        while True:
            hit = tree.ray_cast(at, up)
            if hit[0] is None:
                return crossings % 2 == 1
            crossings += 1
            at = hit[0] + up * 0.01

    bmesh.ops.delete(bm, geom=[f for f in bm.faces if held(f.calc_center_median())], context="FACES")
    behind = cabin.get("behind_glass")
    if behind:
        # The hull Meshy left whole just behind the glass, where the pane leans out past the cabin's front.
        glass = BVHTree.FromPolygons([Vector(p) for tri in behind["glass"] for p in tri],
                                     [(3 * i, 3 * i + 1, 3 * i + 2) for i in range(len(behind["glass"]))])
        doomed = []
        for f in bm.faces:
            near = glass.find_nearest(f.calc_center_median(), behind["within"])
            if near[0] is not None and abs(near[1].dot(f.normal)) > behind["agree"]:
                doomed.append(f)
        bmesh.ops.delete(bm, geom=doomed, context="FACES")
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    bm.transform(ob.matrix_world.inverted())
    mesh = bpy.data.meshes.new(f"{ob.name}-cockpit")
    bm.to_mesh(mesh)
    bm.free()
    return mesh


def hangs_on(key, part, report):
    """Whether the node of authored key `key` is `part`'s or stands under it."""
    nodes = {n["key"]: n for n in report["nodes"]}
    at = next((k for k, n in nodes.items() if n["authored_key"] == key), None)
    seen = set()
    while at in nodes and at not in seen:
        if part in nodes[at]["parts"]:
            return True
        seen.add(at)
        at = nodes[at].get("parent")
    return False


def first_part(key, report):
    """The part the node of authored key `key` rides: the first up its chain."""
    nodes = {n["key"]: n for n in report["nodes"]}
    at = next((k for k, n in nodes.items() if n["authored_key"] == key), None)
    seen = set()
    while at in nodes and at not in seen:
        if nodes[at]["parts"]:
            return nodes[at]["parts"][0]
        seen.add(at)
        at = nodes[at].get("parent")
    return None


def cut_barrels(mesh, origin, z, tips, reach=None):
    """`mesh` (a part in its own frame, `origin` its node's place, archive
    axes) cut across at the archive's `z`: returns the housing, capped, and a
    mesh for each of `tips` (archive points), the pieces ahead of the cut
    nearest to it. With `reach`, only the faces within it of a tip's line."""
    # The archive's (x, y, z) is Blender's (x, -z, y): ahead is -y.
    plane = Vector((0.0, -(z - origin[2]), 0.0))
    axes = [Vector((t[0] - origin[0], t[1] - origin[1])) for t in tips]
    def nearest(f):
        c = f.calc_center_median()
        return min(range(len(axes)), key=lambda n: (Vector((c.x, c.z)) - axes[n]).length)
    def held(f):
        """Within `reach` of a barrel's line, every corner of it."""
        return reach is None or any(all((Vector((v.co.x, v.co.z)) - a).length <= reach for v in f.verts) for a in axes)
    made = []
    for keep in [None, *range(len(tips))]:
        bm = bmesh.new()
        bm.from_mesh(mesh)
        across = [f for f in bm.faces if held(f)]
        geom = (list(bm.verts) + list(bm.edges) + list(bm.faces) if reach is None else
                list({v for f in across for v in f.verts}) + list({e for f in across for e in f.edges}) + across)
        bmesh.ops.bisect_plane(bm, geom=geom, plane_co=plane, plane_no=Vector((0.0, 1.0, 0.0)))
        ahead = [f for f in bm.faces if f.calc_center_median().y < plane.y and held(f)]
        if keep is None:
            bmesh.ops.delete(bm, geom=ahead, context="FACES")
            rim = [e for e in bm.edges if e.is_boundary and all(abs(v.co.y - plane.y) < 0.01 for v in e.verts)]
            caps = bmesh.ops.triangulate(bm, faces=bmesh.ops.holes_fill(bm, edges=rim, sides=0)["faces"])["faces"]
            uv = bm.loops.layers.uv.active
            for f in caps:
                f.smooth = False
                if f.normal.y > 0:
                    f.normal_flip()
                if uv:   # one texel of the housing beside it
                    beside = next(lp for v in f.verts for lp in v.link_loops if lp.face not in caps)
                    for lp in f.loops:
                        lp[uv].uv = beside[uv].uv
            print(f"export: {len(caps)} faces cap the housing over {len(rim)} rim edges")
            if not caps:
                raise SystemExit("--barrels: the housing was not capped; nothing packaged")
        else:
            bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.calc_center_median().y >= plane.y or nearest(f) != keep
                                       or not held(f)], context="FACES")
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
        if not bm.faces:
            raise SystemExit(f"--barrels: nothing stands ahead of {z} by muzzle {keep}; nothing packaged")
        out = mesh.copy()
        bm.to_mesh(out)
        bm.free()
        made.append(out)
    return made[0], made[1:]


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    force = "--force" in args
    args = [a for a in args if a != "--force"]
    owner_hinges = set()
    while "--owner-hinge" in args:
        at = args.index("--owner-hinge")
        owner_hinges.add(int(args[at + 1]))
        del args[at:at + 2]
    drawn_tips = {}
    while "--drawn-muzzle" in args:
        at = args.index("--drawn-muzzle")
        key, xyz = args[at + 1].split("=")
        tip = [float(c) for c in xyz.split(",")]
        assert len(tip) == 3, f"--drawn-muzzle {args[at + 1]}: three numbers"
        drawn_tips.setdefault(int(key), []).append(tip)
        del args[at:at + 2]
    recoiling = {}
    while "--barrels" in args:
        at = args.index("--barrels")
        part, z = args[at + 1].split("=")
        z, _, reach = z.partition(":")
        recoiling[part] = (float(z), float(reach) if reach else None)
        del args[at:at + 2]
    gait = {}
    while "--gait" in args:
        at = args.index("--gait")
        field, value = args[at + 1].split("=")
        gait[field.strip().lower()] = float(value)
        assert gait[field.strip().lower()] >= 0, f"--gait {args[at + 1]}: a value of zero or more"
        del args[at:at + 2]
    dark = None
    if "--dark-face" in args:
        at = args.index("--dark-face")
        dark = Path(args[at + 1]).resolve()
        del args[at:at + 2]
    cut = None
    if "--cockpit-cut" in args:
        at = args.index("--cockpit-cut")
        cut = Path(args[at + 1]).resolve()
        del args[at:at + 2]
    baked, painted, marked, parts_path, out = (Path(a).resolve() for a in args)
    dirs = {"baked": baked, "painted": painted, "marked": marked}
    report = json.loads(parts_path.read_text())
    nodes = {n["key"]: n for n in report["nodes"]}

    bpy.ops.wm.open_mainfile(filepath=str(baked / "baked.blend"))
    if dark is not None:
        differ = [name for name in ("albedo.png", *SHARED_WITH_DARK_FACE)
                  if not (dark / name).exists()]
        differ += [name for name in SHARED_WITH_DARK_FACE
                   if name not in differ and not same_pixels(painted / name, dark / name)]
        if differ:
            raise SystemExit(f"--dark-face {dark}: {', '.join(differ)} missing or not the painting's; "
                             "nothing packaged")
        print(f"export: the dark face from {dark}; its {', '.join(SHARED_WITH_DARK_FACE)} are the painting's")
    for layer_collection in bpy.context.view_layer.layer_collection.children:
        layer_collection.exclude = False
    bpy.context.view_layer.update()

    # The rig check: every node against the archive's.
    placed = {}
    for empty in bpy.data.collections["rig"].objects:
        placed[empty["node_key"]] = to_archive(empty.matrix_world.translation)
    moved, problems = {}, []
    for key, node in nodes.items():
        here, there = Vector(placed[key]), Vector(node["pivot"] or (0, 0, 0))
        shift = (here - there).length
        if shift > 0.5:
            moved[key] = (node, [round(c, 3) for c in placed[key]], shift)
            if shift > MOVE_CAP + 0.5:
                problems.append(f"node {node['authored_key']} moved {shift:.1f}, past the fit's cap of {MOVE_CAP:.0f}")
    watched = {f"fire origin {name}": origin["node"] for name, origin in report["fire_origins"].items()}
    watched["the eye"] = report["eye"]["node"]
    rig = {}
    for label, key in watched.items():
        # The node itself, then every hinge it turns about.
        chain, at = [], key
        while at is not None:
            chain.append(at)
            at = nodes[at]["parent"]
        shifts = {k: (moved[k][2] if k in moved else 0.0) for k in chain}
        hinges = {k: v for k, v in shifts.items() if k != key}
        others = {k: v for k, v in hinges.items() if nodes[k]["authored_key"] not in owner_hinges}
        rig[label] = {"moved": round(shifts[key], 2),
                      "hinges_moved": round(max(hinges.values(), default=0.0), 2)}
        if owner_hinges:
            rig[label]["hinges_moved_but_the_owners"] = round(max(others.values(), default=0.0), 2)
        worst = max([shifts[key], *others.values()])
        if worst > RIG_LIMIT:
            problems.append(f"{label} or a hinge it turns about moved {worst:.1f}, past the limit of {RIG_LIMIT:.0f}")
    owned = {str(node["authored_key"]): round(shift, 2)
             for node, _, shift in moved.values() if node["authored_key"] in owner_hinges}
    missing = owner_hinges - {int(k) for k in owned}
    if missing:
        raise SystemExit(f"--owner-hinge {sorted(missing)}: no such hinge moved; nothing packaged")
    for key, shift in owned.items():
        print(f"rig: node {key} moved {shift:.1f} on the owner's word (--owner-hinge)")
    # The drawn muzzles: each on a fire origin's node, by its authored key.
    origins = {origin["node"]: origin["position"] for origin in report["fire_origins"].values()}
    drawn_muzzles = {}
    for authored, tips in sorted(drawn_tips.items()):
        node = next((k for k, n in nodes.items() if n["authored_key"] == authored), None)
        if node not in origins:
            raise SystemExit(f"--drawn-muzzle {authored}: no fire origin on that node; nothing packaged")
        for tip in tips:
            reach = (Vector(tip) - Vector(origins[node])).length
            print(f"rig: the fire origin on node {authored} drawn from its barrel's tip, {reach:.1f} from it (--drawn-muzzle)")
        tips = [[round(c, 3) for c in tip] for tip in tips]
        drawn_muzzles[str(node)] = {"authored_key": authored, "position": tips[0], **({"more": tips[1:]} if tips[1:] else {})}
    for key, (node, _, shift) in sorted(moved.items(), key=lambda m: -m[1][2]):
        print(f"rig: node {node['authored_key']} ({', '.join(node['parts']) or 'no part'}) moved {shift:.1f}")
    print("rig: fire origins and eye moved at most {:.1f}; the hinges they turn about at most {:.1f}".format(
        max(r["moved"] for r in rig.values()), max(r["hinges_moved"] for r in rig.values())))
    for problem in problems:
        print("problem:", problem)
    if problems and not force:
        raise SystemExit(f"{len(problems)} problem(s); fix the fit by hand, or --force; nothing packaged")

    # The parts, each in its own node's frame, and nothing else.
    low = bpy.data.collections["low"]
    part_node = {p["name"]: p["node"] for p in report["parts"]}
    package = bpy.data.collections.new("package")
    bpy.context.scene.collection.children.link(package)
    parts, triangles, barrels = {}, 0, []
    for ob in sorted(low.objects, key=lambda o: o.name):
        if ob.type != "MESH":
            continue
        name = ob.name
        if name not in part_node:
            raise SystemExit(f"{name} is not a part of the original")
        if "DEC" in name:
            parts[name] = {"node": part_node[name], "triangles": 0, "drawn": False}
            continue
        if name.endswith(GLASS):
            smooth_glass(ob)
        # The copy takes the part's name, so the fitted part gives it up.
        ob.name = f"{name}-fitted"
        mesh = ob.data.copy()
        mesh.materials.clear()
        copy = bpy.data.objects.new(name, mesh)
        package.objects.link(copy)
        count = sum(len(p.vertices) - 2 for p in mesh.polygons)
        triangles += count
        parts[name] = {"node": part_node[name], "triangles": count, "drawn": True}
        fitted_mesh = mesh
        # Rebuilt from the package and the archive, the part must land where
        # it was fitted.
        key = part_node[name]
        origin = Vector(moved[key][1] if key in moved else (nodes[key]["pivot"] or (0, 0, 0)))
        worst = 0.0
        for v, w in zip(fitted_mesh.vertices, ob.data.vertices):
            rebuilt = origin + Vector(to_archive(v.co))
            fitted = Vector(to_archive(ob.matrix_world @ w.co))
            worst = max(worst, (rebuilt - fitted).length)
        if worst > REBUILT:
            raise SystemExit(f"{name}: rebuilt from the package it lands {worst:.2f} from the fit")
        if name in recoiling:
            muzzles = [m for m in drawn_muzzles.values() if hangs_on(m["authored_key"], name, report)]
            root, reach = recoiling[name]
            if reach:
                # An arm's origin stands under the torso's node too.
                muzzles = [m for m in muzzles if first_part(m["authored_key"], report) == name]
            if len(muzzles) != 1 and not (muzzles and reach):
                raise SystemExit(f"--barrels {name}: {len(muzzles)} drawn muzzles hang on it; nothing packaged")
            tips = [p for m in muzzles for p in (m["position"], *m.get("more", []))]
            owners = [m["authored_key"] for m in muzzles for _ in (m["position"], *m.get("more", []))]
            housing, made = cut_barrels(mesh, origin, root, tips, reach)
            copy.data = housing
            triangles -= count
            parts[name]["triangles"] = sum(len(p.vertices) - 2 for p in housing.polygons)
            triangles += parts[name]["triangles"]
            for n, (barrel, tip) in enumerate(zip(made, tips)):
                package.objects.link(bpy.data.objects.new(f"{name}@barrel{n}", barrel))
                size = sum(len(p.vertices) - 2 for p in barrel.polygons)
                triangles += size
                barrels.append({"part": name, "mesh": f"{name}@barrel{n}", "muzzle": owners[n],
                                "tip": tip, "root": root, "triangles": size})
                print(f"export: {name}'s barrel {n}, {size} triangles from {root:.0f} to its tip at {tip[2]:.0f}")
    missing = sorted(set(part_node) - set(parts))
    if missing:
        raise SystemExit(f"parts missing from the model: {', '.join(missing)}")
    # **The cockpit's own head part** (`--cockpit-cut <layout dir>`): the
    # head less the cabin the layout built (its `cabin.json`), a second mesh
    # `<part>@cockpit` the runtime draws from the cockpit in place of the
    # part it hides there.
    cockpit_parts = {}
    if cut is not None:
        cabin = json.loads((cut / "cabin.json").read_text())
        head = cabin["head"]
        mesh = cut_for_cockpit(low.objects[f"{head}-fitted"], cabin)
        mesh.materials.clear()
        package.objects.link(bpy.data.objects.new(f"{head}@cockpit", mesh))
        count = sum(len(p.vertices) - 2 for p in mesh.polygons)
        cockpit_parts[head] = {"node": part_node[head], "triangles": count}
        print(f"export: {head} from the cockpit, less its cabin ({cut / 'cabin.json'}): {count} triangles "
              f"of {parts[head]['triangles']}")

    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.object.select_all(action="DESELECT")
    for ob in package.objects:
        ob.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(out / "model.glb"), use_selection=True, export_materials="NONE",
                              export_normals=True, export_texcoords=True, export_extras=False)

    maps = {}
    for name, source in MAPS.items():
        shutil.copyfile(dirs[source] / name, out / name)
        image = bpy.data.images.load(str(out / name))
        maps[name] = list(image.size)
    if dark is not None:
        shutil.copyfile(dark / "albedo.png", out / DARK_FACE)
        image = bpy.data.images.load(str(out / DARK_FACE))
        maps[DARK_FACE] = list(image.size)
        if maps[DARK_FACE] != maps["albedo.png"]:
            raise SystemExit(f"--dark-face: its albedo is {maps[DARK_FACE]}, the atlas {maps['albedo.png']}")
    (out / "remake.json").write_text(json.dumps({
        "format": FORMAT,
        "chassis": report["chassis"],
        "axes": report["axes"],
        "triangles": triangles,
        "parts": parts,
        **({"cockpit_parts": cockpit_parts} if cockpit_parts else {}),
        "moved_nodes": {str(key): {"authored_key": node["authored_key"], "position": position}
                        for key, (node, position, _) in sorted(moved.items())},
        **({"drawn_muzzles": drawn_muzzles} if drawn_muzzles else {}),
        **({"barrels": barrels} if barrels else {}),
        **({"gait": dict(sorted(gait.items()))} if gait else {}),
        "maps": maps,
        "rig_check": {"watched": rig, "limit": RIG_LIMIT, "forced": bool(problems),
                      **({"owner_hinges": owned} if owned else {})},
    }, indent=1) + "\n", newline="\n")
    print(f"export: {len(parts)} parts, {triangles} triangles, {len(moved)} moved nodes, {len(maps)} maps to {out}")


main()
