"""Tests of the structures' detail pass's options for a terrain sheet in building cladding (the wrecked liner).

    blender -b --factory-startup --python tools/remake/test_world_structure_detail.py

Blender exits 0 when a script raises, so this prints a closing line, `test_world_structure_detail: N passed`, and
leaves through os._exit(1) on any failure.
"""
import os
import sys
import traceback
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import bmesh  # noqa: E402
from mathutils import Vector  # noqa: E402

import world_structure_detail as w  # noqa: E402


def liner_pair():
    """The liner's two-sided face in small: archive face 0 is one triangle; archive face 1 is a quad fanned to two
    triangles, the first of which is face 0's reverse (tl1wreka's faces 58 and 59)."""
    bm = bmesh.new()
    fl = bm.faces.layers.int.new("archive_face")
    p = [Vector(c) for c in ((0, 0, 0), (1000, 0, 0), (0, 1000, 0), (1000, 1000, 300))]

    def tri(a, b, c, fid):
        f = bm.faces.new([bm.verts.new(p[a]), bm.verts.new(p[b]), bm.verts.new(p[c])])
        f[fl] = fid
        return f

    tri(0, 1, 2, 0)
    tri(0, 2, 1, 1)
    tri(1, 3, 2, 1)
    bm.normal_update()
    return bm, fl


def area(bm):
    return sum(f.calc_area() for f in bm.faces)


def test_whole_faces_miss_the_pair():
    bm, fl = liner_pair()
    fronts, backs, _ = w.split_two_sided(bm, fl, None)
    assert not fronts and not backs, (fronts, backs)
    before = area(bm)
    w.archive_faces(bm, fl)
    # The fault the option mends: the weld drops one of the two triangles on the same corners.
    assert area(bm) < before - 1.0, (before, area(bm))


def test_reversed_triangle_gets_its_own_id():
    bm, fl = liner_pair()
    moved = w.own_ids_for_reversed_triangles(bm, fl)
    assert moved == 1, moved
    assert sorted(f[fl] for f in bm.faces) == [0, 1, 2], sorted(f[fl] for f in bm.faces)
    fronts, backs, back_ids = w.split_two_sided(bm, fl, None)
    assert fronts == {0} and back_ids == {2} and len(backs) == 1, (fronts, back_ids, backs)
    before = area(bm)
    w.archive_faces(bm, fl)
    assert abs(area(bm) - before) < 1e-3, (before, area(bm))
    w.restore_two_sided(bm, backs, None)
    assert len(bm.faces) == 3, len(bm.faces)


def test_restored_back_meets_its_cut_neighbour():
    """The rest of the quad is cut along the shared edge: the back comes back with a corner at the cut too."""
    bm, fl = liner_pair()
    w.own_ids_for_reversed_triangles(bm, fl)
    _, backs, _ = w.split_two_sided(bm, fl, None)
    w.archive_faces(bm, fl)
    # A cut across the front and the rest of the quad, through the shared edge p1-p2 (and p0-p1).
    w.bisect(bm, list(bm.faces), Vector((500, 0, 0)), Vector((1, 0, 0)))
    on_edge = [v.co.copy() for v in bm.verts if abs(v.co.x - 500) < 1e-3 and abs(v.co.x + v.co.y - 1000) < 1e-3]
    assert len(on_edge) == 1, on_edge
    w.restore_two_sided(bm, backs, None, edge_points=True)
    bm.faces.ensure_lookup_table()
    back = bm.faces[-1]
    # The cut crosses two of the back's edges (p0-p1 and p1-p2): five corners.
    assert len(back.verts) == 5, back
    assert any((v.co - on_edge[0]).length == 0.0 for v in back.verts)
    # Without the option, three corners, as before.
    bm2, fl2 = liner_pair()
    w.own_ids_for_reversed_triangles(bm2, fl2)
    _, backs2, _ = w.split_two_sided(bm2, fl2, None)
    w.archive_faces(bm2, fl2)
    w.bisect(bm2, list(bm2.faces), Vector((500, 0, 0)), Vector((1, 0, 0)))
    w.restore_two_sided(bm2, backs2, None)
    bm2.faces.ensure_lookup_table()
    assert len(bm2.faces[-1].verts) == 3


def test_a_true_pair_is_left_alone():
    """A two-sided face authored as two single-triangle faces (the first batch's synthetic pair) is not moved."""
    bm = bmesh.new()
    fl = bm.faces.layers.int.new("archive_face")
    p = [Vector(c) for c in ((0, 0, 0), (1000, 0, 0), (0, 1000, 0))]
    for fid, order in ((0, (0, 1, 2)), (1, (0, 2, 1))):
        f = bm.faces.new([bm.verts.new(p[i]) for i in order])
        f[fl] = fid
    bm.normal_update()
    assert w.own_ids_for_reversed_triangles(bm, fl) == 0
    fronts, _, back_ids = w.split_two_sided(bm, fl, None)
    assert fronts == {0} and back_ids == {1}, (fronts, back_ids)


def test_on_floor():
    limit = (Vector((0, 0, -4)), Vector((1000, 1000, 2000)))
    band = 0.1 * w.M
    assert w.on_floor([Vector((0, 0, -4)), Vector((900, 0, -4)), Vector((0, 800, 5))], limit, band)
    assert not w.on_floor([Vector((0, 0, -4)), Vector((900, 0, -4)), Vector((0, 800, 20))], limit, band)
    assert not w.on_floor([Vector((0, 0, -4))], None, band)


def test_coverage_plane():
    """tl1wrekb's archive faces 17 and 18, as exported (archive units): two RUBBLE slivers looking apart on one
    edge, crossing. The original alone fails the coverage check at its default plane; at 1 cm it passes."""
    bm = bmesh.new()
    fl = bm.faces.layers.int.new("archive_face")
    for fid, corners in ((17, ((-32943, -4, 5451), (-33633, 4123, 1901), (-33130, -4, 4493))),
                         (18, ((-33633, 4123, 1901), (-32943, -4, 5451), (-32999, 71, 5166)))):
        f = bm.faces.new([bm.verts.new(Vector(c)) for c in corners])
        f[fl] = fid
    bm.normal_update()
    samples = w.coverage_samples(bm, fl)
    assert w.uncovered_samples(bm, samples), "the default plane passes the crossing pair"
    assert not w.uncovered_samples(bm, samples, 0.01 * w.M), w.uncovered_samples(bm, samples, 0.01 * w.M)


def test_fill_slab_and_canonical_order():
    """A deck in small (archive units): two girders' four walls, a lattice of one up strip and one twisted down quad in
    the plane of their tops. The fill drops the up strips, leaves a slab whose top is that plane, and `canonical_order`
    rewrites a glb to the same bytes a second time."""
    import tempfile
    import bpy
    key_top, key_under = "a" * 64, "b" * 64
    table = {key_top: {"names": "ROAD", "family": "paved", "broad_colour": "#3d3535"},
             key_under: {"names": "STEEL", "family": "metal-panel", "broad_colour": "#4c4e53"}}
    top = 169.0
    bm = bmesh.new()

    def quad(pts):
        f = bm.faces.new([bm.verts.new(Vector(c)) for c in pts])
        f.material_index = 0
        return f

    x1 = 4000.0
    quad(((0, 0, -100), (x1, 0, -100), (x1, 0, top), (0, 0, top)))            # outer low, looks -y
    quad(((x1, 100, -100), (0, 100, -100), (0, 100, top), (x1, 100, top)))    # inner low, looks +y
    quad(((0, 900, -100), (x1, 900, -100), (x1, 900, top), (0, 900, top)))    # inner high, looks -y
    quad(((x1, 1000, -100), (0, 1000, -100), (0, 1000, top), (x1, 1000, top)))  # outer high, looks +y
    quad(((1000, 300, top), (2000, 300, top), (2000, 500, top), (1000, 500, top)))   # a strip looking up
    bm.normal_update()
    me = bpy.data.meshes.new("fill-test")
    me.materials.append(bpy.data.materials.new("original"))
    obj = bpy.data.objects.new("fill-test", me)
    stats = {}
    fill = {"top": {"key": key_top, "metres": [16.0, 16.0]}, "under": {"key": key_under, "metres": [3.0, 3.0]},
            "thickness": 0.25, "cell": 16.0, "min_wall": 1.0}
    limit = (Vector((0, 0, -100)), Vector((x1, 1000, top)))
    w.fill_pass(bm, obj, fill, limit, None, table, stats)
    bm.normal_update()
    ups = [f for f in bm.faces if f.normal.z > 0.99]
    assert stats["fill"]["strips_dropped"] == 1, stats
    assert ups and all(abs(f.calc_center_median().z - top) < 1e-6 for f in ups), "a top off the lattice's plane"
    assert all(me.materials[f.material_index].name == key_top for f in ups), "the top is not the road's"
    assert abs(sum(f.calc_area() for f in ups) - x1 * 800.0) < 1.0, "the top does not fill the plan between the walls"
    assert all(v.co.z <= top + 1e-6 for v in bm.verts), "a vertex above the plane"
    under = [f for f in bm.faces if f.normal.z < -0.99]
    assert under and all(me.materials[f.material_index].name == key_under and abs(f.calc_center_median().z - (top - 25.0)) < 1e-6
                         for f in under), "the underside is not the steel under the slab"
    try:
        w.fill_pass(bm, obj, dict(fill, lift=0.05), limit, None, table, {})
        raise AssertionError("a top 5 cm above the box was accepted")
    except ValueError:
        pass
    bm.free()
    # canonical_order: a glb of two triangles in the other order, written twice, is the same bytes
    out = Path(tempfile.mkdtemp()) / "m.glb"
    m2 = bpy.data.meshes.new("canon")
    m2.from_pydata([(0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0)], [], [(0, 1, 2), (1, 3, 2)])
    m2.materials.append(bpy.data.materials.new("m"))
    o2 = bpy.data.objects.new("canon", m2)
    bpy.context.scene.collection.objects.link(o2)
    o2.select_set(True)
    bpy.context.view_layer.objects.active = o2
    bpy.ops.export_scene.gltf(filepath=str(out), export_format="GLB", use_selection=True, export_texcoords=True,
                              export_normals=True, export_image_format="NONE")
    w.canonical_glb(out)
    first = out.read_bytes()
    w.canonical_glb(out)
    assert out.read_bytes() == first, "canonical_glb is not idempotent"


def test_fill_snow():
    """The fill's `snow` (lane decksnow) on a deck in small, 60 m by 8 m: faces of the snow's own material lying
    `lift` over the top and looking up, never above the box's top by more than 2 cm, none within 2 m of either end (the
    deck meets the road as asphalt), more of it by the girders than in the middle, the same vertices on a second build,
    and a lift above 2 cm refused."""
    import bpy
    key_top, key_under, key_snow = "a" * 64, "b" * 64, "c" * 64
    table = {key_top: {"names": "ROAD", "family": "paved", "broad_colour": "#3d3535"},
             key_under: {"names": "STEEL", "family": "metal-panel", "broad_colour": "#4c4e53"},
             key_snow: {"names": "SNOW", "family": "ground", "broad_colour": "#eaf3ff"}}
    top, x1 = 169.0, 6000.0

    def build(snow):
        bm = bmesh.new()
        for pts in (((0, 0, -100), (x1, 0, -100), (x1, 0, top), (0, 0, top)),
                    ((x1, 100, -100), (0, 100, -100), (0, 100, top), (x1, 100, top)),
                    ((0, 900, -100), (x1, 900, -100), (x1, 900, top), (0, 900, top)),
                    ((x1, 1000, -100), (0, 1000, -100), (0, 1000, top), (x1, 1000, top)),
                    ((1000, 300, top), (2000, 300, top), (2000, 500, top), (1000, 500, top))):
            bm.faces.new([bm.verts.new(Vector(c)) for c in pts])
        bm.normal_update()
        me = bpy.data.meshes.new("snow-test")
        me.materials.append(bpy.data.materials.new("original"))
        obj = bpy.data.objects.new("snow-test", me)
        fill = {"top": {"key": key_top, "metres": [16.0, 16.0]}, "under": {"key": key_under, "metres": [3.0, 3.0]},
                "thickness": 0.25, "cell": 16.0, "min_wall": 1.0, "snow": snow}
        stats = {}
        w.fill_pass(bm, obj, fill, (Vector((0, 0, -100)), Vector((x1, 1000, top))), None, table, stats)
        bm.normal_update()
        return bm, me, stats

    bm, me, stats = build({"key": key_snow, "flecks": [0.3, 0.05, 1.0]})
    slot = [m.name for m in me.materials].index(key_snow)
    snow = [f for f in bm.faces if f.material_index == slot]
    assert snow and stats["snow"]["faces"] == len(snow), stats
    lift = w.SNOW_DEFAULTS["lift"] * w.M
    assert all(abs(v.co.z - (top + lift)) < 1e-6 for f in snow for v in f.verts), "a snow vertex off the lift"
    assert all(f.normal.z > 0.99 for f in snow), "a snow face not looking up"
    assert all(200.0 <= v.co.x <= x1 - 200.0 for f in snow for v in f.verts), "snow within 2 m of an end"
    edge = sum(f.calc_area() for f in snow if min(f.calc_center_median().y - 100, 900 - f.calc_center_median().y) < 100)
    middle = sum(f.calc_area() for f in snow if min(f.calc_center_median().y - 100, 900 - f.calc_center_median().y) >= 300)
    assert edge > 4 * middle, (edge, middle)
    first = sorted(tuple(round(c, 4) for c in v.co) for v in bm.verts)
    bm.free()
    bm, _, _ = build({"key": key_snow, "flecks": [0.3, 0.05, 1.0]})
    assert sorted(tuple(round(c, 4) for c in v.co) for v in bm.verts) == first, "a second build differs"
    bm.free()
    try:
        build({"key": key_snow, "lift": 0.03})
        raise AssertionError("a snow 3 cm above the box was accepted")
    except ValueError:
        pass


TESTS = [test_whole_faces_miss_the_pair, test_reversed_triangle_gets_its_own_id, test_restored_back_meets_its_cut_neighbour,
         test_a_true_pair_is_left_alone,
         test_on_floor, test_coverage_plane, test_fill_slab_and_canonical_order, test_fill_snow]


def main():
    failed = 0
    for t in TESTS:
        try:
            t()
            print(f"ok {t.__name__}")
        except Exception:
            failed += 1
            print(f"FAILED {t.__name__}")
            traceback.print_exc()
    if failed:
        print(f"test_world_structure_detail: {failed} of {len(TESTS)} FAILED")
        sys.stdout.flush()
        os._exit(1)
    print(f"test_world_structure_detail: {len(TESTS)} passed")
    sys.stdout.flush()


main()
