"""The reference bake for `remake::tests::the_composition_matches_the_reference_shader`.

    blender -b --factory-startup --python tools/remake/composition_reference.py -- \
        <commando-dir> <schemes.json> <digits.png> <insignia.png> <scheme> <number> <out.png>

Builds `camo_preview.py`'s material (the shader the game's livery composition
is held to) for one scheme, number and team insignia, and bakes its colour,
as the emission the graph computes, onto the Commando's atlas: one quad over
the whole atlas, every texel sampled at its own centre. The alpha marks the
texels the Mech's own model covers (`model.glb`, baked white onto a clear
image), as the test's doc says. `<insignia.png>` is the team's insignia, an
image the caller extracts from the archive: it is not in the repository.

Nothing here is the engine's arithmetic: the numbers come out of Blender's
nodes, so the test sets the Rust composition against an independent drawing.
"""
import importlib.util
import json
import sys
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
spec = importlib.util.spec_from_file_location("camo_preview", HERE / "camo_preview.py")
camo = importlib.util.module_from_spec(spec)
spec.loader.exec_module(camo)  # main() runs only as __main__


def bake_to(image, ob, material_with_image):
    ob.data.materials.clear()
    ob.data.materials.append(material_with_image)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 1
    scene.cycles.use_denoising = False
    scene.render.bake.margin = 0
    scene.render.bake.use_clear = True
    scene.render.bake.use_selected_to_active = False
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.bake(type="EMIT")


def with_target(material, image):
    """`material` with an active image node for the bake to write into."""
    node = material.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    material.node_tree.nodes.active = node
    return material


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    commando, schemes, digits, insignia, scheme_name, number, out = args
    commando, out = Path(commando).resolve(), Path(out).resolve()
    scheme = next(s for s in json.loads(Path(schemes).read_text())["schemes"] if s["name"] == scheme_name)

    def load(path, colour="Non-Color"):
        image = bpy.data.images.load(str(Path(path).resolve()))
        image.colorspace_settings.name = colour
        return image

    textures = {
        "albedo": load(commando / "albedo.png", "sRGB"),
        "paint_mask": load(commando / "paint_mask.png"),
        "camo": load(commando / "camo.png"),
        "orm": load(commando / "orm.png"),
        "normal": load(commando / "normal.png"),
        "slots": load(commando / "number.png"),
        "digits": load(digits),
        "insignia": load(insignia, "sRGB"),
        "insignia_slots": load(commando / "insignia.png"),
    }
    textures["insignia_slots"].alpha_mode = "CHANNEL_PACKED"
    size = textures["albedo"].size[0]
    bpy.context.scene.view_settings.view_transform = "Standard"

    # The colour: the material's own tinted colour as emission, on a quad.
    mesh = bpy.data.meshes.new("atlas")
    mesh.from_pydata([(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)], [], [(0, 1, 2, 3)])
    uv = mesh.uv_layers.new(name="uv")
    for loop, at in zip(mesh.loops, [(0, 0), (1, 0), (1, 1), (0, 1)]):
        uv.data[loop.index].uv = at
    quad = bpy.data.objects.new("atlas", mesh)
    bpy.context.scene.collection.objects.link(quad)
    material = camo.scheme_material(scheme, textures, number)
    tree = material.node_tree
    combine = next(n for n in tree.nodes if n.type == "COMBINE_COLOR")
    emission = tree.nodes.new("ShaderNodeEmission")
    tree.links.new(combine.outputs[0], emission.inputs["Color"])
    surface = next(n for n in tree.nodes if n.type == "OUTPUT_MATERIAL").inputs["Surface"]
    tree.links.new(emission.outputs[0], surface)
    colour = bpy.data.images.new("colour", size, size, alpha=True)
    colour.colorspace_settings.name = "sRGB"
    bake_to(colour, quad, with_target(material, colour))

    # The coverage: the model's own islands, baked white onto a clear image.
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(commando / "model.glb"))
    model = [o for o in bpy.data.objects if o not in before and o.type == "MESH" and o.data.uv_layers
             and not o.name.endswith(camo.GLASS) and "DECL" not in o.name]
    cover = bpy.data.images.new("cover", size, size, alpha=True)
    cover.generated_color = (0, 0, 0, 0)
    white = bpy.data.materials.new("white")
    white.use_nodes = True
    wt = white.node_tree
    emit = wt.nodes.new("ShaderNodeEmission")
    emit.inputs["Color"].default_value = (1, 1, 1, 1)
    wt.links.new(emit.outputs[0], next(n for n in wt.nodes if n.type == "OUTPUT_MATERIAL").inputs["Surface"])
    with_target(white, cover)
    bpy.ops.object.select_all(action="DESELECT")
    for o in model:
        o.data.materials.clear()
        o.data.materials.append(white)
        o.select_set(True)
    bpy.context.view_layer.objects.active = model[0]
    scene = bpy.context.scene
    scene.render.bake.margin = 0
    scene.render.bake.use_clear = True
    scene.render.bake.use_selected_to_active = False
    bpy.ops.object.bake(type="EMIT")

    rgb = list(colour.pixels)
    alpha = list(cover.pixels)
    pixels = rgb[:]
    covered = 0
    for i in range(size * size):
        a = 1.0 if alpha[i * 4 + 3] > 0.5 else 0.0
        covered += a > 0
        pixels[i * 4 + 3] = a
    result = bpy.data.images.new("reference", size, size, alpha=True)
    result.colorspace_settings.name = "sRGB"
    result.pixels = pixels
    result.filepath_raw = str(out)
    result.file_format = "PNG"
    result.save()
    print(f"composition_reference: {covered} covered texels, wrote {out}")


main()
