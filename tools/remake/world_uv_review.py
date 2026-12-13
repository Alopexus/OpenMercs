"""Loaded-package UV review, CPU Cycles only. Blender -b -t 2 --python this.py
-- OLD_PACKAGE NEW_PACKAGE ORIGINAL_EXPORT OUT. Same camera/light in every pair.
"""
import json
import math
from pathlib import Path
import sys
import traceback

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import world_uv_unwrap as data


def load(path, name):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    objects = [o for o in bpy.data.objects if o not in before]
    col = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(col)
    for obj in objects:
        for old in list(obj.users_collection):
            old.objects.unlink(obj)
        col.objects.link(obj)
    return col


def main():
    args = sys.argv[sys.argv.index('--')+1:]
    old, new, export, out = map(Path, args)
    out.mkdir(parents=True, exist_ok=False)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    archive = load(export, 'archive-images-only')
    materials = {}
    for obj in archive.objects:
        if obj.type == 'MESH':
            for mat in obj.data.materials:
                if mat and mat.get('pixel_key'):
                    materials[mat['pixel_key']] = mat
    archive.hide_render = True
    cols = {'before': load(old/'model.glb', 'before'), 'after': load(new/'model.glb', 'after')}
    for col in cols.values():
        col.hide_render = True
        for obj in col.objects:
            if obj.type == 'MESH':
                for i, mat in enumerate(obj.data.materials):
                    key = mat.get('pixel_key', mat.name[:64])
                    if key in materials:
                        obj.data.materials[i] = materials[key]
                    elif not mat.name.startswith('flat.'):
                        raise ValueError(f'No original material for {key}')
    checker = bpy.data.materials.new('UV checker; 16 cells per texture tile')
    checker.use_nodes = True
    nodes = checker.node_tree.nodes
    check = nodes.new('ShaderNodeTexChecker')
    check.inputs['Scale'].default_value = 16
    check.inputs['Color1'].default_value = (0.03, 0.09, 0.15, 1)
    check.inputs['Color2'].default_value = (0.85, 0.85, 0.85, 1)
    coord = nodes.new('ShaderNodeTexCoord')
    checker.node_tree.links.new(coord.outputs['UV'], check.inputs['Vector'])
    checker.node_tree.links.new(check.outputs['Color'], nodes['Principled BSDF'].inputs['Base Color'])
    nodes['Principled BSDF'].inputs['Roughness'].default_value = 1
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.device = 'CPU'
    scene.cycles.samples = 32
    scene.cycles.seed = 0
    scene.cycles.use_denoising = True
    scene.cycles.use_adaptive_sampling = False
    scene.render.threads_mode = 'FIXED'
    scene.render.threads = 2
    scene.render.resolution_x, scene.render.resolution_y = 960, 640
    scene.render.resolution_percentage = 100
    scene.view_settings.view_transform = 'Standard'
    scene.view_settings.look = 'None'
    world = bpy.data.worlds.new('same review world')
    world.use_nodes = True
    world.node_tree.nodes['Background'].inputs[0].default_value = (0.6, 0.65, 0.7, 1)
    world.node_tree.nodes['Background'].inputs[1].default_value = 0.8
    scene.world = world
    sun = bpy.data.objects.new('same sun', bpy.data.lights.new('sun', 'SUN'))
    scene.collection.objects.link(sun)
    sun.data.energy = 2
    sun.rotation_euler = (0.5, -0.6, -0.3)
    camera = bpy.data.objects.new('same camera', bpy.data.cameras.new('camera'))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.data.lens = 45
    camera.data.clip_end = 50000
    doc, blob = data.read_glb(new/'model.glb')
    tri = np.concatenate([t for _, t in data.triangles(doc, blob)]).astype(float)
    tri = tri[:, :, [0, 2, 1]] * [0.01, -0.01, 0.01]
    centre = tri.mean(axis=1)
    normal = np.cross(tri[:, 1]-tri[:, 0], tri[:, 2]-tri[:, 0])
    normal /= np.maximum(np.linalg.norm(normal, axis=1)[:, None], 1e-20)
    lo, hi = tri.min(axis=(0, 1)), tri.max(axis=(0, 1))
    middle = (lo+hi)/2
    target = middle.copy()
    target[2] = lo[2]+(hi[2]-lo[2])*0.3
    candidates = np.where(np.abs(normal[:, 2]) < 0.65)[0]
    pick = candidates[np.argmin(np.linalg.norm(centre[candidates]-target, axis=1))]
    target = centre[pick]
    outward = normal[pick]
    views = {'overview': (middle, np.array([0.7, -0.7, 0.4]), max(hi-lo)*1.7),
             'close': (target, outward+np.array([0, 0, 0.12]), min(160, max(hi-lo)*0.8))}
    manifest = {'old': str(old), 'new': str(new), 'archive_export': str(export), 'views': {}}
    for view, (target, direction, distance) in views.items():
        direction /= np.linalg.norm(direction)
        camera.location = Vector(target+direction*distance)
        camera.rotation_euler = (Vector(target)-camera.location).to_track_quat('-Z', 'Y').to_euler()
        manifest['views'][view] = {'target': target.tolist(), 'camera': list(camera.location)}
        for style in ['material', 'checker']:
            scene.view_layers[0].material_override = checker if style == 'checker' else None
            for name, col in cols.items():
                col.hide_render = False
                scene.render.filepath = str(out/f'{view}-{style}-{name}.png')
                bpy.ops.render.render(write_still=True)
                col.hide_render = True
    (out/'review.json').write_text(json.dumps(manifest, indent=2), encoding='utf-8')
    print('world_uv_review: 8 loaded-package frames, all rendered', flush=True)


if __name__ == '__main__':
    try:
        main()
    except Exception:
        traceback.print_exc()
        sys.stdout.flush()
        import os
        os._exit(1)
