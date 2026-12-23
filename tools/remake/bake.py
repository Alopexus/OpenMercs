"""Bake a finalised Mech's full detail into maps for its game mesh.

    blender -b --factory-startup --python tools/remake/bake.py -- \
        <final.blend> <output-dir> [--size 2048] [--ao-samples 64] [--dense PART:x0,x1,z0,z1:FACTOR]

`--dense` (opt-in) gives one region of one part FACTOR times the texel
density along each side (`atlas.unwrap`'s `dense`): the Atlas's face, for
the owner's skull artwork, is `AT1_HEAD:-165,160,1165,1420:3`.

`--reach-at faces` (opt-in) measures the ray reach at the game mesh's
triangle centres as well as its vertices (`reach`): for a static model from
`prepare_static.py`, whose round hull sags between vertices that all lie on
the detail.

`--resplit 1` (opt-in, the Nova): an island the unwrap squashed into a point
is cut again (`atlas.unwrap`'s `resplit`).

The game mesh is about 20,000 triangles; the detail that makes the model read
as modern (panel lines, rivets, seams) exists only in the full-detail parts,
about 1.5 million. This moves it across once, as three maps sharing one UV
atlas:

- `normal.png`: tangent space, +Y, as Blender bakes and glTF expects, which is
  what the shell's shader reads (`shell_world.wgsl` builds its bitangent from
  a V that runs down the image and subtracts it). 8-bit, non-colour, as the
  shell's own normal maps are.
- `ao.png`: ambient occlusion, white open and dark in crevices; the material
  stage uses it for grime and packs it as the red of an ORM map.
- `curvature.png`: the full detail's pointiness, mid-grey flat, bright on
  convex edges and dark in concave ones; the material stage wears paint off
  the bright ones.

Choices, and why:

- **One atlas** for every baked part, so a Mech is one material and one set
  of maps. The windscreen is left out (the game draws its own glass) and so
  are the insignia plates (they carry the insignia, not detail). Islands are
  packed further apart than the bake bleeds its edges, so one part's bleed
  cannot overwrite another's pixels even though each part is baked in its own
  pass into the shared images.
- **Each part bakes from its own detail only.** Every other part is hidden
  from the bake's rays, so a thigh cannot pick up the hip beside it.
- **Occlusion is baked with each part alone.** At rest the hip shades the top
  of the thigh; baked in, that shadow would stay put when the leg swings.
- **The ray reach is measured per part**: how far the reduced surface strays
  from the detail (its 99th percentile), with room to spare, rather than one
  guess for every part.

Writes the three maps, `baked.blend` (the game mesh with its atlas and a
preview material wiring the maps in), and `bake.json` with the numbers.
"""
import json
import sys
import time
from pathlib import Path

import bpy
import numpy as np
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from atlas import unwrap  # noqa: E402

GLASS = ("WINSH",)
# The unwrap is `atlas.unwrap` (one island a plate, none thinner than
# atlas.MIN_TEXELS); it replaced Smart UV Project at 89 degrees, which cut the
# Commando into about 3,000 islands, many a single sliver. The bleed each bake
# adds round its islands, in pixels, which atlas.UNWRAP_GAP must be twice.
BLEED = 2
# The occlusion search distance, in archive units: the depth of a panel seam
# or a recess between plates, not of the gap between the legs.
AO_DISTANCE = 30.0
# Pointiness mapped to the curvature map's 0..1; about 0.5 is flat.
CURVATURE_RANGE = (0.44, 0.56)


def options():
    args = sys.argv[sys.argv.index("--") + 1:]
    parsed = {"size": 2048, "ao-samples": 64, "dense": None, "reach-at": "vertices", "resplit": 0}
    positional = []
    it = iter(args)
    for arg in it:
        if arg == "--dense":
            # PART:x0,x1,z0,z1:FACTOR (atlas.unwrap's `dense`).
            part, box, factor = next(it).split(":")
            parsed["dense"] = (part, tuple(float(v) for v in box.split(",")), float(factor))
        elif arg == "--reach-at":
            parsed["reach-at"] = next(it)
        elif arg.startswith("--"):
            parsed[arg[2:]] = int(next(it))
        else:
            positional.append(arg)
    return positional[0], Path(positional[1]), parsed


def use_gpu():
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        for kind in ("OPTIX", "CUDA", "HIP", "METAL", "ONEAPI"):
            try:
                prefs.compute_device_type = kind
            except TypeError:
                continue
            prefs.get_devices()
            devices = [d for d in prefs.devices if d.type == kind]
            if devices:
                for d in prefs.devices:
                    d.use = d.type == kind
                bpy.context.scene.cycles.device = "GPU"
                return f"{kind}: {', '.join(d.name for d in devices)}"
    except Exception as error:  # a machine without a usable GPU bakes on the CPU
        return f"CPU ({error})"
    return "CPU"


def world_points(ob):
    m = np.array(ob.matrix_world)
    v = np.array([vv.co[:] + (1.0,) for vv in ob.data.vertices])
    return (v @ m.T)[:, :3]


def reach(low, high, at_faces=False):
    """How far the reduced surface strays from the detail: the 99th
    percentile of its vertices' distances to the detail's surface, and with
    `at_faces` its triangles' centres' too. A Mech's plates are flat, so its
    vertices tell; a static model's round hull sags between them, and its
    game mesh (`prepare_static.py`) has every vertex on the detail, so the
    vertices alone measure nothing (the DropShip's 0.00, which left most of
    its texels unbaked)."""
    m = high.matrix_world
    verts = [m @ v.co for v in high.data.vertices]
    tree = BVHTree.FromPolygons(verts, [p.vertices[:] for p in high.data.polygons])
    points = world_points(low)
    if at_faces:
        lm = np.array(low.matrix_world)
        centres = np.array([p.center[:] + (1.0,) for p in low.data.polygons]) @ lm.T
        points = np.concatenate([points, centres[:, :3]])
    step = max(1, len(points) // 3000)
    d = [tree.find_nearest(p)[3] for p in points[::step]]
    d = [x for x in d if x is not None]
    return float(np.percentile(d, 99)) if d else 5.0


def image(name, size):
    img = bpy.data.images.new(name, size, size, alpha=False)
    img.colorspace_settings.name = "Non-Color"
    return img


def target_material(ob, img):
    """Point every material slot of `ob` at `img`: the bake writes to the
    active image node of the object's material."""
    mat = bpy.data.materials.new(f"bake-{ob.name}")
    mat.use_nodes = True
    node = mat.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = img
    mat.node_tree.nodes.active = node
    ob.data.materials.clear()
    ob.data.materials.append(mat)


def audit(pairs, normal, ao, size):
    """How much of the atlas the model uses, and how much of its surface
    (weighted by area, not by face count: the many tiny faces in joints
    otherwise dominate) baked an inverted normal or deep occlusion. Each face
    is judged by the pixel under its UV centre."""
    import bmesh

    n = np.array(normal.pixels[:]).reshape(size, size, 4)
    a = np.array(ao.pixels[:]).reshape(size, size, 4)[..., 0]
    uv_area = surface = inverted = dark = 0.0
    for game, _ in pairs:
        bm = bmesh.new()
        bm.from_mesh(game.data)
        uv = bm.loops.layers.uv.active
        for face in bm.faces:
            coords = [loop[uv].uv for loop in face.loops]
            for k in range(1, len(coords) - 1):
                uv_area += abs((coords[k] - coords[0]).cross(coords[k + 1] - coords[0])) / 2
            centre = sum(coords, coords[0] * 0) / len(coords)
            x = min(size - 1, max(0, int(centre.x * size)))
            y = min(size - 1, max(0, int(centre.y * size)))
            area = face.calc_area()
            surface += area
            inverted += area * (n[y, x, 2] < 0.5)
            dark += area * (a[y, x] < 0.5)
        bm.free()
    return {"atlas_used": uv_area, "inverted_normal": inverted / surface, "dark_occlusion": dark / surface}


def main():
    blend, out, opts = options()
    size = opts["size"]
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.open_mainfile(filepath=blend)
    for lc in bpy.context.view_layer.layer_collection.children:
        lc.exclude = False
    bpy.context.view_layer.update()
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    device = use_gpu()
    print("device:", device)

    low = bpy.data.collections["low"]
    pairs = []
    for ob in low.objects:
        if ob.type != "MESH" or any(ob.name.endswith(g) for g in GLASS):
            continue
        high = bpy.data.objects.get(ob.name + "_high")
        if high is not None:
            pairs.append((ob, high))
    print(f"baking {len(pairs)} parts: {', '.join(l.name for l, _ in pairs)}")

    # One atlas for every baked part: one island a plate, none thinner than
    # atlas.MIN_TEXELS (`atlas.unwrap`).
    layout = unwrap([l for l, _ in pairs], size, dense=opts["dense"], resplit=bool(opts["resplit"]))
    print("atlas: " + ", ".join(f"{k} {v}" for k, v in layout.items()))

    normal = image("normal", size)
    ao = image("ao", size)
    curvature = image("curvature", size)

    # Curvature is read off the detail: an emission of its pointiness.
    curve = bpy.data.materials.new("pointiness")
    curve.use_nodes = True
    nodes, links = curve.node_tree.nodes, curve.node_tree.links
    nodes.clear()
    geometry = nodes.new("ShaderNodeNewGeometry")
    remap = nodes.new("ShaderNodeMapRange")
    remap.inputs["From Min"].default_value, remap.inputs["From Max"].default_value = CURVATURE_RANGE
    emission = nodes.new("ShaderNodeEmission")
    output = nodes.new("ShaderNodeOutputMaterial")
    links.new(geometry.outputs["Pointiness"], remap.inputs["Value"])
    links.new(remap.outputs["Result"], emission.inputs["Color"])
    links.new(emission.outputs["Emission"], output.inputs["Surface"])
    for _, h in pairs:
        h.data.materials.clear()
        h.data.materials.append(curve)

    bake = scene.render.bake
    bake.use_selected_to_active = True
    bake.use_clear = False
    bake.margin = BLEED
    bake.normal_space = "TANGENT"
    scene.cycles.samples = opts["ao-samples"]
    if scene.world is None:
        scene.world = bpy.data.worlds.new("world")
    scene.world.light_settings.distance = AO_DISTANCE

    everything = [ob for ob in bpy.data.objects if ob.type == "MESH"]

    def only(game, detail):
        """Leave one part's detail as the only thing the bake's rays can
        meet. The game part has to stay renderable to be baked into, but is
        made invisible to rays: otherwise it shades the detail it sits on,
        a few units away, and the occlusion comes out black."""
        for ob in everything:
            ob.hide_render = ob not in (game, detail)
            rays = ob is detail
            ob.visible_camera = ob.visible_diffuse = ob.visible_glossy = rays
            ob.visible_shadow = ob.visible_transmission = rays

    # Start from clean images: the first pass clears, the rest add to them.
    for img in (normal, ao, curvature):
        img.generated_color = (0.5, 0.5, 1.0, 1.0) if img is normal else (1.0, 1.0, 1.0, 1.0)

    record = []
    started = time.time()
    for l, h in pairs:
        distance = reach(l, h, at_faces=opts["reach-at"] == "faces")
        bake.cage_extrusion = distance * 1.5 + 1.0
        bake.max_ray_distance = distance * 3.0 + 2.0
        bpy.ops.object.select_all(action="DESELECT")
        only(l, h)
        h.select_set(True)
        l.select_set(True)
        bpy.context.view_layer.objects.active = l
        timings = {}
        for kind, img in (("NORMAL", normal), ("AO", ao), ("EMIT", curvature)):
            target_material(l, img)
            t = time.time()
            bpy.ops.object.bake(type=kind)
            timings[kind] = round(time.time() - t, 1)
        record.append({"part": l.name, "triangles": len(l.data.polygons), "detail": len(h.data.polygons),
                       "stray_p99": round(distance, 2), "cage": round(bake.cage_extrusion, 2),
                       "seconds": timings})
        print(f"baked {l.name:10s} reach {distance:5.2f}  {timings}")

    for img, name in ((normal, "normal.png"), (ao, "ao.png"), (curvature, "curvature.png")):
        img.filepath_raw = str(out / name)
        img.file_format = "PNG"
        img.save()
    print(f"baked in {time.time() - started:.0f} s; wrote normal.png, ao.png, curvature.png")
    quality = audit(pairs, normal, ao, size)
    print(f"quality: atlas used {quality['atlas_used']:.1%}; surface with an inverted normal "
          f"{quality['inverted_normal']:.1%}; surface darker than half in occlusion {quality['dark_occlusion']:.1%}")

    # A preview material on the game mesh: grey paint, darkened by occlusion,
    # lifted on convex edges, lit through the normal map.
    preview = bpy.data.materials.new("baked-preview")
    preview.use_nodes = True
    nodes, links = preview.node_tree.nodes, preview.node_tree.links
    bsdf = nodes["Principled BSDF"]
    tex = {}
    for name, img in (("normal", normal), ("ao", ao), ("curvature", curvature)):
        node = nodes.new("ShaderNodeTexImage")
        node.image = img
        node.image.colorspace_settings.name = "Non-Color"
        tex[name] = node
    normal_map = nodes.new("ShaderNodeNormalMap")
    links.new(tex["normal"].outputs["Color"], normal_map.inputs["Color"])
    links.new(normal_map.outputs["Normal"], bsdf.inputs["Normal"])
    edge = nodes.new("ShaderNodeMix")
    edge.data_type = "RGBA"
    edge.inputs["A"].default_value = (0.42, 0.42, 0.44, 1)
    edge.inputs["B"].default_value = (0.75, 0.75, 0.77, 1)
    ramp = nodes.new("ShaderNodeMapRange")
    ramp.inputs["From Min"].default_value, ramp.inputs["From Max"].default_value = 0.55, 0.85
    links.new(tex["curvature"].outputs["Color"], ramp.inputs["Value"])
    links.new(ramp.outputs["Result"], edge.inputs["Factor"])
    shade = nodes.new("ShaderNodeMix")
    shade.data_type = "RGBA"
    shade.blend_type = "MULTIPLY"
    shade.inputs["Factor"].default_value = 1.0
    links.new(edge.outputs["Result"], shade.inputs["A"])
    links.new(tex["ao"].outputs["Color"], shade.inputs["B"])
    links.new(shade.outputs["Result"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.6
    for l, _ in pairs:
        l.data.materials.clear()
        l.data.materials.append(preview)
    for ob in everything:
        ob.hide_render = False
        ob.visible_camera = ob.visible_diffuse = ob.visible_glossy = ob.visible_shadow = True
    bpy.data.collections["high"].hide_render = True

    bpy.ops.wm.save_as_mainfile(filepath=str(out / "baked.blend"), copy=True)
    (out / "bake.json").write_text(json.dumps({"size": size, "device": device, "ao_samples": opts["ao-samples"],
                                               "ao_distance": AO_DISTANCE, "quality": quality,
                                               "atlas": layout,
                                               "parts": record}, indent=1))
    print("wrote baked.blend and bake.json")


main()
