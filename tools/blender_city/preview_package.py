"""Render a street-prop package's props as exported, each prop's three
levels side by side in its baked maps (docs/PLAN_CITY_UPLIFT.md, stage 2).

    blender -b --factory-startup -P tools/blender_city/preview_package.py -- <package-dir> <new-output-dir> [prop ...]

Reads the package's `props.glb` and `dressing.json`, dresses every node in
its material's maps (the albedo times the occlusion, the roughness and the
metal from the ORM, a cut-out's alpha), and writes `<prop>.png` per prop: its
levels 0, 1 and 2 from left to right, beside a 1.8 m figure.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy  # noqa: E402
from mathutils import Vector  # noqa: E402

import build_props as B  # noqa: E402

sys.stdout.reconfigure(line_buffering=True)


def material(name, spec, folder):
    m = bpy.data.materials.new("package " + name)
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    bsdf = nodes["Principled BSDF"]

    def image(file, colour):
        node = nodes.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(os.path.join(folder, file))
        node.image.colorspace_settings.name = "sRGB" if colour else "Non-Color"
        return node

    albedo = image(spec["albedo"], True)
    orm = image(spec["orm"], False)
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(orm.outputs["Color"], split.inputs["Color"])
    multiply = nodes.new("ShaderNodeMix")
    multiply.data_type = "RGBA"
    multiply.blend_type = "MULTIPLY"
    multiply.inputs["Factor"].default_value = 1.0
    links.new(albedo.outputs["Color"], multiply.inputs["A"])
    links.new(split.outputs["Red"], multiply.inputs["B"])
    links.new(multiply.outputs["Result"], bsdf.inputs["Base Color"])
    links.new(split.outputs["Green"], bsdf.inputs["Roughness"])
    links.new(split.outputs["Blue"], bsdf.inputs["Metallic"])
    if spec.get("alpha", "opaque").startswith("cutout"):
        links.new(albedo.outputs["Alpha"], bsdf.inputs["Alpha"])
        m.surface_render_method = "DITHERED"
    return m


def main():
    args = sys.argv[sys.argv.index("--") + 1 :]
    package, out = os.path.abspath(args[0]), os.path.abspath(args[1])
    only = set(args[2:])
    if os.path.exists(out):
        raise SystemExit(f"{out} exists; renders go into a new folder")
    os.makedirs(out)
    manifest = json.load(open(os.path.join(package, "dressing.json"), encoding="utf-8"))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mats = B.palette()
    cam = B.setup_scene()
    B.box("ground", (2000, 2000, 0.02), (0, 0, -0.01), mats["ground"])
    bpy.ops.import_scene.gltf(filepath=os.path.join(package, "props.glb"))
    materials = {k: material(k, v, package) for k, v in manifest["materials"].items()}
    nodes = {o.name: o for o in bpy.context.scene.objects if ".lod" in o.name}
    for o in nodes.values():
        # The package is in centimetres; the preview in metres.
        o.scale = (0.01, 0.01, 0.01)
        o.data.materials.clear()
        o.data.materials.append(materials[o.name.rsplit(".", 1)[1]])
        o.hide_render = True
    for prop in manifest["props"]:
        if only and prop["name"] not in only:
            continue
        shown = []
        x = 0.0
        width = max(prop["bounds_units"][1][0] - prop["bounds_units"][0][0], 100) / 100 * 1.25
        for level, spec in enumerate(prop["levels"]):
            for n in spec["nodes"]:
                o = nodes[n["node"]]
                o.location = (x, 0, 0)
                o.hide_render = False
                shown.append(o)
            x += width
        fig = B.figure(mats, (-width * 0.6, 0, 0))
        bpy.context.view_layer.update()
        group = shown[0]
        # Frame the levels and the figure together.
        pts = [o.matrix_world @ Vector(c) for o in shown + [fig] for c in o.bound_box]
        lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
        hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
        anchor = B.box("frame", tuple(hi - lo), tuple((hi + lo) / 2), mats["figure"])
        anchor.hide_render = True
        B.frame(cam, anchor, fig)
        bpy.context.scene.render.filepath = os.path.join(out, prop["name"] + ".png")
        bpy.ops.render.render(write_still=True)
        print("rendered", prop["name"], [l["triangles"] for l in prop["levels"]])
        for o in shown + [fig, anchor]:
            o.hide_render = True
        bpy.data.objects.remove(fig)
        bpy.data.objects.remove(anchor)
        del group
    print("done")


main()
