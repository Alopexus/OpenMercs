"""The city's street props as a dressing package (docs/PLAN_CITY_UPLIFT.md, stage 2).

Run headless:

    blender -b --factory-startup -P tools/blender_city/package_props.py -- <new-output-dir> [--roofs] [prop ...]

`--roofs` packages the roof props of `build_roof_props.py` instead (layer
3), as format `mercs-dressing-roofs/1`, each prop its own kind
(`mercs_dressing::roofs::RoofKind`'s names), the tiers left out.
`--tiers` packages its eight tiers alone (`mercs_terrain::roofs::TierKind`'s
names), as format `mercs-dressing-tiers/1`: the package the client draws the
solid tiers from under Enhanced's rule (ADR 0108), kept in the repository's
`assets/remake/city-tiers` as the Mechs' are, so no lever is needed.

Builds every prop of `build_props.py` with its paint neutral where the game
tints it per copy, then for each:

- unwraps it and bakes its look (Cycles) into its own maps: `<prop>_albedo`
  (the materials' colour and grime), `<prop>_orm` (ambient occlusion,
  roughness, metal) and a flat `<prop>_normal`;
- makes its wreck (`build_props.wreck`) from the unwrapped prop, so the
  wreck shares the prop's maps; the game darkens a wreck by its copy's tint;
- makes its three levels, the last two decimated;

and writes them as the dressing's package lays one out (`mercs-dressing`'s
`package.rs`): `props.glb`, one node per prop, level and material, named
`<prop>.lod<level>.<material>`, in archive units (a centimetre) with y up
and each prop's foot at the origin, its front along +x; the maps beside it;
and `dressing.json`, the manifest. The chain-link fence's mesh keeps a tiling
cut-out material of its own, `chainlink`.

The output folder must not exist yet. The package goes to the share, never
into the repository.
"""

import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy  # noqa: E402
import numpy as np  # noqa: E402
from mathutils import Matrix  # noqa: E402

import build_props as B  # noqa: E402
import build_roof_props as R  # noqa: E402

sys.stdout.reconfigure(line_buffering=True)

FORMAT = "mercs-dressing-urban/1"
UNITS_PER_METRE = 100.0
# Each level's share of the prop's triangles. A small prop has the first two
# only and is not drawn past them: at 15%, a prop of overlapping parts (a
# crate stack, a hydrant) decimated into spikes (2026-10-28).
LOD_RATIOS = [1.0, 0.45, 0.25]
# Occlusion's floor: a face hidden under another part bakes dark, and a
# decimated level can bring its texels into view; at 0.3 they read shadowed,
# not black.
AO_FLOOR = 0.3
# A prop's maps: 512 texels, a small prop's 256.
SMALL = {"wheel-stop", "hydrant", "bin", "bollard", "sign", "bench", "planter", "crate", "sandbags", "barrier", "fence"}
# Which of `mercs_dressing::urban::UrbanKind` each prop is; the six cars are
# designs of one kind.
KIND = {
    "car": "car", "hovercar": "car", "compact": "car", "pickup": "car", "executive": "car", "mpv": "car",
    "van": "van",
}
# The props the game tints per copy: their paint is baked neutral.
TINTED = {"car", "hovercar", "compact", "pickup", "executive", "mpv", "van", "container"}
CHAIN = "chainlink"


# The roof props' package: its format, and its props drawn with 512 texels
# (the rest 256: seen from above and afar).
ROOF_FORMAT = "mercs-dressing-roofs/1"
ROOF_LARGE = {"water-tank", "hut", "billboard", "big-dish", "mast"}
TIER_FORMAT = "mercs-dressing-tiers/1"


def args():
    a = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if not a:
        raise SystemExit("usage: blender -b -P package_props.py -- <new-output-dir> [--roofs] [prop ...]")
    mode = "tiers" if "--tiers" in a[1:] else "roofs" if "--roofs" in a[1:] else "street"
    return os.path.abspath(a[0]), {n for n in a[1:] if not n.startswith("--")}, mode


def select_only(obj):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj


def split_chain_link(obj):
    """Part the fence's chain-link faces off into an object of their own,
    which keeps its tiling image and is not baked."""
    slots = [i for i, m in enumerate(obj.data.materials) if m is not None and m.name == "chain link"]
    if not slots:
        return None
    select_only(obj)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="DESELECT")
    obj.active_material_index = slots[0]
    bpy.ops.object.material_slot_select()
    bpy.ops.mesh.separate(type="SELECTED")
    bpy.ops.object.mode_set(mode="OBJECT")
    chain = [o for o in bpy.context.selected_objects if o is not obj][0]
    return chain


def unwrap(obj):
    """A UV map of its own for the bake, `bake`, made active for rendering
    and export; the parts' own map stays for the materials that read it
    until the bake is done."""
    select_only(obj)
    uv = obj.data.uv_layers.new(name="bake")
    obj.data.uv_layers.active = uv
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.004)
    bpy.ops.object.mode_set(mode="OBJECT")


def bake_target(obj, image):
    """Point every material of `obj` at `image` for the bake, reading the
    materials' own textures through the parts' map."""
    for m in obj.data.materials:
        nodes = m.node_tree.nodes
        node = nodes.get("bake target") or nodes.new("ShaderNodeTexImage")
        node.name = "bake target"
        node.image = image
        uv = nodes.get("bake uv") or nodes.new("ShaderNodeUVMap")
        uv.name = "bake uv"
        uv.uv_map = "bake"
        m.node_tree.links.new(uv.outputs["UV"], node.inputs["Vector"])
        nodes.active = node


def bake(obj, kind, image, samples, **extra):
    bake_target(obj, image)
    bpy.context.scene.cycles.samples = samples
    select_only(obj)
    bpy.ops.object.bake(type=kind, margin=4, use_clear=True, **extra)


def pixels(image):
    a = np.empty(image.size[0] * image.size[1] * 4, dtype=np.float32)
    image.pixels.foreach_get(a)
    return a.reshape(image.size[1], image.size[0], 4)


def save(array, name, folder, colour=True):
    h, w = array.shape[:2]
    img = bpy.data.images.new(name, w, h, alpha=True)
    img.colorspace_settings.name = "sRGB" if colour else "Non-Color"
    img.pixels.foreach_set(array.astype(np.float32).ravel())
    img.filepath_raw = os.path.join(folder, name + ".png")
    img.file_format = "PNG"
    img.save()
    return img


def bake_occlusion(obj, scratch):
    """Ambient occlusion, as every material swapped for one that emits its
    Ambient Occlusion node's value, so the reach is this one's (0.6 m), not
    the world's, which this scene has none of. Faces hidden under another
    part (a body's top under its canopy) bake dark; nothing sees them.
    Cycles' own AO bake gives the same picture (correlation 0.92 on the
    car), darker for its longer reach."""
    probe = bpy.data.materials.get("occlusion probe")
    if probe is None:
        probe = bpy.data.materials.new("occlusion probe")
        probe.use_nodes = True
        nodes, links = probe.node_tree.nodes, probe.node_tree.links
        nodes.remove(nodes["Principled BSDF"])
        ao = nodes.new("ShaderNodeAmbientOcclusion")
        ao.samples = 16
        ao.inputs["Distance"].default_value = 0.6
        # The prop alone: every prop is built at the origin, so another
        # prop's geometry overlaps it there (the first run's later props
        # baked wholly occluded, 2026-10-28).
        ao.only_local = True
        emit = nodes.new("ShaderNodeEmission")
        links.new(ao.outputs["AO"], emit.inputs["Strength"])
        links.new(emit.outputs["Emission"], nodes["Material Output"].inputs["Surface"])
    kept = list(obj.data.materials)
    for i in range(len(kept)):
        obj.data.materials[i] = probe
    bake(obj, "EMIT", scratch, 32)
    ao = pixels(scratch)[:, :, 0].copy()
    for i, m in enumerate(kept):
        obj.data.materials[i] = m
    return ao


def bake_maps(obj, name, size, folder):
    """Bake `obj`'s albedo, its occlusion, roughness and metal, and a flat
    normal into `<name>_*.png`."""
    scratch = bpy.data.images.new(name + " scratch", size, size, alpha=False, float_buffer=True)
    scratch.colorspace_settings.name = "Non-Color"
    bake(obj, "DIFFUSE", scratch, 4, pass_filter={"COLOR"})
    albedo = pixels(scratch).copy()
    bake(obj, "ROUGHNESS", scratch, 4)
    rough = pixels(scratch)[:, :, 0].copy()
    ao = bake_occlusion(obj, scratch)
    # Metal: each material's constant, carried out through its emission.
    kept = []
    for m in obj.data.materials:
        bsdf = m.node_tree.nodes["Principled BSDF"]
        metal = bsdf.inputs["Metallic"].default_value
        kept.append((bsdf, tuple(bsdf.inputs["Emission Color"].default_value), bsdf.inputs["Emission Strength"].default_value))
        bsdf.inputs["Emission Color"].default_value = (metal, metal, metal, 1)
        bsdf.inputs["Emission Strength"].default_value = 1.0
    bake(obj, "EMIT", scratch, 1)
    metal = pixels(scratch)[:, :, 0].copy()
    for bsdf, colour, strength in kept:
        bsdf.inputs["Emission Color"].default_value = colour
        bsdf.inputs["Emission Strength"].default_value = strength
    albedo[:, :, 3] = 1.0
    # The diffuse bake is linear; the albedo map is sRGB.
    albedo[:, :, :3] = np.where(
        albedo[:, :, :3] <= 0.0031308,
        albedo[:, :, :3] * 12.92,
        1.055 * np.power(np.clip(albedo[:, :, :3], 0, None), 1 / 2.4) - 0.055,
    )
    save(np.clip(albedo, 0, 1), name + "_albedo", folder)
    ao = AO_FLOOR + (1.0 - AO_FLOOR) * ao
    orm = np.stack([ao, rough, metal, np.ones_like(ao)], axis=2)
    save(np.clip(orm, 0, 1), name + "_orm", folder, colour=False)
    flat = np.zeros((size, size, 4), dtype=np.float32)
    flat[:, :] = (0.5, 0.5, 1.0, 1.0)
    save(flat, name + "_normal", folder, colour=False)
    bpy.data.images.remove(scratch)


def chain_maps(folder):
    """The chain link's tiling maps, from the builder's image: its colour
    with the wire as alpha, a flat normal, rough metal."""
    src = bpy.data.images["chain link"]
    a = pixels(src).copy()
    save(a, CHAIN + "_albedo", folder)
    h, w = a.shape[:2]
    flat = np.zeros((h, w, 4), dtype=np.float32)
    flat[:, :] = (0.5, 0.5, 1.0, 1.0)
    save(flat, CHAIN + "_normal", folder, colour=False)
    orm = np.zeros((h, w, 4), dtype=np.float32)
    orm[:, :] = (1.0, 0.5, 0.8, 1.0)
    save(orm, CHAIN + "_orm", folder, colour=False)
    return [w, h]


def finish(obj, keep_uv):
    """Leave `obj` one UV map, `keep_uv`, its sway attribute zero (a street
    prop is rigid), in archive units."""
    for uv in list(obj.data.uv_layers):
        if uv.name != keep_uv:
            obj.data.uv_layers.remove(uv)
    sway = obj.data.attributes.get("_SWAY") or obj.data.attributes.new("_SWAY", "FLOAT", "POINT")
    sway.data.foreach_set("value", [0.0] * len(obj.data.vertices))
    obj.data.transform(Matrix.Scale(UNITS_PER_METRE, 4))


def levels(obj, prop, material, small):
    """The prop's levels of `obj`: itself, and decimated copies, flat areas
    first dissolved where they keep their outline, then collapsed; a small
    prop's first two only."""
    out = []
    for level, ratio in enumerate(LOD_RATIOS[:2] if small else LOD_RATIOS):
        copy = obj.copy()
        copy.data = obj.data.copy()
        B.link(copy)
        copy.name = f"{prop}.lod{level}.{material}"
        copy.data.name = copy.name
        if ratio < 1.0:
            planar = copy.modifiers.new("planar", "DECIMATE")
            planar.decimate_type = "DISSOLVE"
            planar.angle_limit = math.radians(2)
            planar.use_dissolve_boundaries = False
            B.apply_all(copy)
            mod = copy.modifiers.new("decimate", "DECIMATE")
            mod.decimate_type = "COLLAPSE"
            mod.ratio = ratio
            mod.use_collapse_triangulate = True
            B.apply_all(copy)
        out.append(copy)
    return out


def bounds(obj):
    vs = np.array([v.co[:] for v in obj.data.vertices])
    return vs.min(axis=0), vs.max(axis=0)


def main():
    out, only, mode = args()
    roofs = mode != "street"
    if os.path.exists(out):
        raise SystemExit(f"{out} exists; a package goes into a new folder")
    os.makedirs(out)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.render.bake.margin = 4
    mats = B.palette()
    more = B.more_materials()
    if roofs:
        catalogue = R.catalogue(mats, more, R.roof_materials())
        tiers = mode == "tiers"
        catalogue = {n: b for n, b in catalogue.items() if (n in R.TIER_HEIGHT) == tiers}
        small_set = set() if tiers else set(catalogue) - ROOF_LARGE
    else:
        catalogue = B.catalogue(mats, more, neutral=True)
        small_set = SMALL
    exported = []
    materials = {}
    props = []
    for name, build in catalogue.items():
        if only and name not in only:
            continue
        obj = build()
        chain = split_chain_link(obj)
        size = 256 if name in small_set else 512
        unwrap(obj)
        bake_maps(obj, name, size, out)
        materials[name] = {
            "albedo": f"{name}_albedo.png",
            "normal": f"{name}_normal.png",
            "orm": f"{name}_orm.png",
            "size": [size, size],
            "alpha": "opaque",
            "two_sided": False,
            "tiles": False,
        }
        variants = [(name, obj)]
        if name in B.WRECK:
            variants.append((name + "-wreck", B.wreck(obj, name)))
        for prop, source in variants:
            parts = [(source, name, "bake")]
            if chain is not None:
                parts.append((chain, CHAIN, B.UV))
            lo, hi = bounds(source)
            # A roof prop keeps three levels: a small one is still seen
            # whole from the air.
            small = name in SMALL and not roofs
            level_nodes = [[] for _ in (LOD_RATIOS[:2] if small else LOD_RATIOS)]
            for part, material, uv in parts:
                part_copy = part.copy()
                part_copy.data = part.data.copy()
                B.link(part_copy)
                finish(part_copy, uv)
                for level, node in enumerate(levels(part_copy, prop, material, small)):
                    tris = B.triangles(node)
                    level_nodes[level].append({"node": node.name, "material": material, "triangles": tris})
                    exported.append(node)
                bpy.data.objects.remove(part_copy)
            radius = float(max(abs(lo[0]), abs(hi[0]), abs(lo[1]), abs(hi[1])))
            props.append({
                "name": prop,
                "kind": KIND.get(name, name),
                "design": name,
                "wreck": prop.endswith("-wreck"),
                "wreck_of": name if prop.endswith("-wreck") else None,
                "tinted": name in TINTED,
                "height_m": round(float(hi[2]), 3),
                "radius_m": round(radius, 3),
                # Blender's +z up becomes the archive's +y; its +y the
                # archive's -z.
                "bounds_units": [
                    [round(float(lo[0]) * 100, 1), round(float(lo[2]) * 100, 1), round(float(-hi[1]) * 100, 1)],
                    [round(float(hi[0]) * 100, 1), round(float(hi[2]) * 100, 1), round(float(-lo[1]) * 100, 1)],
                ],
                "levels": [
                    {"triangles": sum(n["triangles"] for n in nodes), "nodes": nodes}
                    for nodes in level_nodes
                ],
            })
            print(f"packaged {prop}: levels {[l['triangles'] for l in props[-1]['levels']]}")
        if chain is not None and CHAIN not in materials:
            size = chain_maps(out)
            materials[CHAIN] = {
                "albedo": f"{CHAIN}_albedo.png",
                "normal": f"{CHAIN}_normal.png",
                "orm": f"{CHAIN}_orm.png",
                "size": size,
                "alpha": "cutout 0.5",
                "two_sided": True,
                "tiles": True,
            }
    bpy.ops.object.select_all(action="DESELECT")
    for node in exported:
        node.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=os.path.join(out, "props.glb"),
        use_selection=True,
        export_materials="NONE",
        export_attributes=True,
        export_texcoords=True,
        export_normals=True,
        export_yup=True,
    )
    manifest = {
        "format": {"tiers": TIER_FORMAT, "roofs": ROOF_FORMAT}.get(mode, FORMAT),
        "generator": "tools/blender_city/package_props.py" + ("" if mode == "street" else f" --{mode}"),
        "axes": "archive units (one unit a centimetre), y up; each prop's foot at the origin, its front along +x",
        "model": "props.glb",
        "drawn_only": "no colliders: nothing in the simulation reads a prop (ADR 0050)",
        "attributes": {"_SWAY": "0: a street prop is rigid"},
        "tint": "a tinted prop's paint is baked neutral; the game sets its colour per copy",
        "materials": materials,
        "props": props,
    }
    with open(os.path.join(out, "dressing.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(manifest, f, indent=1)
    print("done")


main()
