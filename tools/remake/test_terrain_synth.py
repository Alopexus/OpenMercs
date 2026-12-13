"""The terrain synthesis' own rules, on small made-up sheets; no archive, Blender or GPU.

    python tools/remake/test_terrain_synth.py
"""
import sys
import unittest
from pathlib import Path

import numpy as np
from matplotlib.path import Path as Outline
from scipy import ndimage

sys.path.insert(0, str(Path(__file__).resolve().parent))

from terrain_synth import bore as Bore  # noqa: E402
from terrain_synth import boulder as Bo  # noqa: E402
from terrain_synth import build as Build  # noqa: E402
from terrain_synth import canyon as Ca  # noqa: E402
from terrain_synth import crater as C  # noqa: E402
from terrain_synth import field as F  # noqa: E402
from terrain_synth import mesh as Mesh  # noqa: E402
from terrain_synth import mountain as M  # noqa: E402
from terrain_synth import ramp as Ramp  # noqa: E402


def cone(grid, height, radius):
    x, z = grid.xz()
    r = np.hypot(x, z)
    return np.maximum(height * (1.0 - r / radius), 0.0), r < radius


def ring(grid, outer, crest, inner, height, sides=8):
    """An octagonal rim and bowl: the original's kind of crater."""
    x, z = grid.xz()
    bearing = np.arctan2(z, x)
    step = 2 * np.pi / sides
    # a regular polygon's radius along a bearing, against its circumradius
    poly = np.cos(step / 2) / np.cos((bearing % step) - step / 2)
    r = np.hypot(x, z) / poly
    h = np.where(r >= crest, height * (outer - r) / (outer - crest), height * (r - inner) / (crest - inner))
    mask = (r < outer) & (r > inner)
    return np.where(mask, np.maximum(h, 0.0), 0.0), mask


class FieldTests(unittest.TestCase):
    def test_scree_brings_a_cone_to_the_limit_and_moves_nothing_at_rest(self):
        grid = F.Grid(-60, -60, 1.0, 121, 121)
        h, mask = cone(grid, 80.0, 50.0)
        out = F.scree_erosion(h, ~mask, 35.0, 1.0, rounds=6000)
        slope = F.slope_degrees(out, 1.0)[mask]
        # kept between neighbours in eight bearings: at most 1.08 times the tangent
        self.assertLess(slope.max(), np.degrees(np.arctan(1.09 * np.tan(np.radians(35.0)))))
        again = F.scree_erosion(out, ~mask, 35.0, 1.0, rounds=50)
        self.assertLess(np.abs(again - out).max(), 0.05)

    def test_the_cap_only_takes_ground_away_and_keeps_a_valley(self):
        grid = F.Grid(-60, -60, 1.0, 121, 121)
        h, mask = cone(grid, 80.0, 50.0)
        x, z = grid.xz()
        h = np.where(np.abs(x) < 4.0, h * 0.3, h)  # a cut across the cone
        out = F.slope_cap(h, ~mask, 40.0, 1.0)
        self.assertTrue(np.all(out <= h + 1e-9))
        np.testing.assert_allclose(out[np.abs(x) < 3.0], h[np.abs(x) < 3.0], atol=1e-9)
        self.assertLess(F.slope_degrees(out, 1.0)[mask & (np.abs(x) > 8)].max(),
                        np.degrees(np.arctan(1.09 * np.tan(np.radians(40.0)))))

    def test_the_noise_is_the_seeds(self):
        x, z = np.meshgrid(np.arange(40.0), np.arange(40.0))
        a = F.fbm(x, z, F.seed_of('a seed', 'k'), 12.0)
        b = F.fbm(x, z, F.seed_of('a seed', 'k'), 12.0)
        c = F.fbm(x, z, F.seed_of('another', 'k'), 12.0)
        np.testing.assert_array_equal(a, b)
        self.assertGreater(np.abs(a - c).max(), 0.1)


class ShapeTests(unittest.TestCase):
    def test_a_mountain_stays_inside_its_footprint_and_under_its_caps(self):
        grid = F.Grid(-150, -150, 2.0, 151, 151)
        h0, m0 = cone(grid, 70.0, 120.0)
        params = {'drops_per_node': 0.5, 'scree_rounds': 20}
        h, m1, report = M.synthesise(h0, m0, grid, 'a test hill', params)
        self.assertEqual(report['outside_original_m'], 0.0)
        self.assertTrue(np.all(h[~m1] == 0.0))
        self.assertTrue(np.all(h >= 0.0))
        self.assertLess(abs(report['summit_m'] - 70.0), 0.15 * 70.0)
        # the cone was walkable everywhere (30 degrees), so nothing may pass the walk cap
        # by more than the eight bearings allow; the crags' share is its top alone
        slope = F.slope_degrees(h, grid.cell)
        low = m1 & (h0 < 0.4 * 70.0)
        self.assertLess(slope[low].max(), 48.0)
        again, _, _ = M.synthesise(h0, m0, grid, 'a test hill', params)
        np.testing.assert_array_equal(h, again)

    def test_a_boulder_keeps_its_summit_inside_its_footprint_and_is_planes(self):
        grid = F.Grid(-10, -10, 0.25, 81, 81)
        h0, m0 = cone(grid, 7.0, 6.5)
        # mcc-boulders.json's standard style
        params = {'outline_dip': 88.5, 'flank_inset': 0.0, 'crowns': 3, 'crown_low': 6.0, 'crown_high': 24.0,
                  'edge_round': 0.15, 'shoulders': 5, 'joints': 2, 'spall': 0.9, 'flake_amp': 0.18,
                  'dip_low': 58.0, 'dip_high': 84.0}
        h, m1, report = Bo.synthesise(h0, m0, grid, 'a test boulder', params)
        self.assertTrue(np.all(h[~m1] == 0.0))
        self.assertTrue(np.all(h >= 0.0))
        self.assertTrue(np.all(m1 <= m0))
        # the summit the original's, give or take the skin's roughness
        self.assertLess(abs(report['summit_m'] - 7.0), 0.1)
        # planes, not the cone blurred: the cone is 47 degrees everywhere, the
        # boulder sheer flanks (a sixth of it past 60) under gentler bevels
        slope = F.slope_degrees(h, grid.cell)[m1]
        self.assertGreater((slope > 60.0).mean(), 0.12)
        self.assertGreater(((slope > 30.0) & (slope < 50.0)).mean(), 0.5)
        again, _, _ = Bo.synthesise(h0, m0, grid, 'a test boulder', params)
        np.testing.assert_array_equal(h, again)

    def test_a_crater_is_round_inside_the_octagon_and_keeps_its_height(self):
        grid = F.Grid(-110, -110, 1.0, 221, 221)
        h0, m0 = ring(grid, 100.0, 35.0, 22.0, 8.0)
        h, m1, report = C.synthesise(h0, m0, grid, (0.0, 0.0), 'a test crater', {})
        self.assertEqual(report['outside_original_m'], 0.0)
        self.assertFalse(report['cone'])
        self.assertLess(abs(report['crest_m'] - 8.0), 0.3 * 8.0)
        self.assertTrue(np.all(h[~m1] == 0.0))
        # round: the outline's radius varies far less than the octagon's (8%)
        x, z = grid.xz()
        edge = m1 & ~np.roll(m1, 1, axis=0) | m1 & ~np.roll(m1, 1, axis=1)
        r = np.hypot(x, z)[edge & (np.hypot(x, z) > 60)]
        self.assertLess((r.max() - r.min()) / r.mean(), 0.07)
        # the wall a Mech can walk: at least two crest heights wide
        self.assertLess(report['slope_max_deg'], 40.0)

    def test_a_ring_of_one_sheet_keeps_its_pit_under_the_floor_and_digs_no_deeper(self):
        # lut1scn1's big ring: one sheet, an octagon whose bowl runs down to a
        # point 4 m under the floor (a Mech stands in it)
        grid = F.Grid(-110, -110, 1.0, 221, 221)
        rim, _ = ring(grid, 100.0, 36.0, 0.0, 15.7)
        x, z = grid.xz()
        r = np.hypot(x, z)
        m0 = rim > 0.0
        m0 |= r < 40.0
        h0 = np.where(r < 36.0, -4.0 + 19.7 * r / 36.0, rim)
        h, m1, report = C.synthesise(h0, m0, grid, (0.0, 0.0), 'a test pit', {'pit': True})
        self.assertTrue(report['cone'])
        self.assertEqual(report['outside_original_m'], 0.0)
        self.assertAlmostEqual(report['pit_original_m'], -4.0, places=6)
        # as deep as the original's at the middle, and nowhere deeper
        self.assertLess(abs(report['pit_m'] + 4.0), 0.3)
        self.assertGreaterEqual(float(h.min()), -4.0)
        self.assertLess(abs(report['crest_m'] - 15.7), 0.3 * 15.7)
        # a Mech walks out of it
        self.assertLess(report['slope_max_deg'], 40.0)
        # without `pit` the bowl's point lies on the floor, as the out maps' craters'
        flat, _, plain = C.synthesise(np.maximum(h0, 0.0), m0, grid, (0.0, 0.0), 'a test pit', {})
        self.assertGreaterEqual(float(flat.min()), 0.0)
        self.assertNotIn('pit_m', plain)


class MeshTests(unittest.TestCase):
    def test_a_held_crease_off_the_grid_is_followed_by_its_extra_points(self):
        # a ridge whose crest runs between the grid's nodes (x = 0.3 on a 1 m
        # grid): held ground there with grid nodes alone leaves the facet
        # across it standing proud; points on the crest itself do not
        from scipy.interpolate import LinearNDInterpolator
        grid = F.Grid(-50, -50, 1.0, 101, 101)
        x, z = grid.xz()
        h = np.maximum(0.0, 30.0 - 0.8 * np.abs(x - 0.3))
        mask = (h > 0.0) & (np.abs(z) < 40.0)
        fine = (np.abs(x) < 10.0) & (np.abs(z) < 10.0)
        crest = np.array([(0.3, q, 30.0) for q in np.arange(-10.0, 10.01, 0.5)])
        on = np.array([(0.3, q) for q in np.arange(-9.75, 9.8, 0.5)])

        def proud(extra):
            report = {}
            pts, heights, _ = Mesh.triangulate(h, mask, grid, 3.0, 0.2, 4000, report=report, fine=fine,
                                               fine_tolerance=0.005, fine_separation=1.0, extra=extra)
            self.assertEqual(report['border_edges_off_the_outline'], 0)
            return pts, float(np.max(np.abs(LinearNDInterpolator(pts, heights)(on) - 30.0)))

        _, without = proud(None)
        pts, with_points = proud(crest)
        self.assertGreater(without, 0.05)
        self.assertLess(with_points, 0.005)
        # the extra points are the mesh's own, where they were given
        self.assertTrue(all(np.any(np.all(np.abs(pts - p[:2]) < 1e-9, axis=1)) for p in crest))

    def test_the_mesh_follows_the_outline_faces_up_and_stays_near_the_field(self):
        grid = F.Grid(-110, -110, 1.0, 221, 221)
        h0, m0 = ring(grid, 100.0, 35.0, 22.0, 8.0)
        h, m1, _ = C.synthesise(h0, m0, grid, (0.0, 0.0), 'a test crater', {})
        report = {}
        pts, heights, tris = Mesh.triangulate(h, m1, grid, 5.0, 0.2, 2000, report=report)
        self.assertEqual(report['border_edges_off_the_outline'], 0)
        self.assertEqual(report['border_edges'], report['border_points'])
        self.assertLessEqual(report['worst_error_m'], 0.2 + 1e-9)
        a, b, c = pts[tris[:, 0]], pts[tris[:, 1]], pts[tris[:, 2]]
        up = (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0]) - (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1])
        self.assertTrue(np.all(up > 0.0))
        self.assertTrue(np.all(heights[:report['border_points']] == 0.0))
        # every triangle falls to one of two sheets, and the seam's corners are shared
        inner = np.hypot(*grid.xz()) < 40.0
        label = Mesh.labels_of([m0 & inner, m0 & ~inner], m1)
        owner = Mesh.split(pts, tris, label, grid, [m0 & inner, m0 & ~inner])
        self.assertEqual(set(np.unique(owner)), {0, 1})
        shared = np.intersect1d(np.unique(tris[owner == 0]), np.unique(tris[owner == 1]))
        self.assertGreater(len(shared), 8)

    def test_an_outline_corner_is_lit_as_the_plane_only_where_its_foot_is_gentle(self):
        # two strips of two faces rising from the plane's edge x = 0: gently (10 degrees)
        # and steeply (50); the upper corners keep what they are given
        pts = np.array([[0.0, 0.0], [0.0, 7.0], [5.0, 0.0], [5.0, 7.0],
                        [0.0, 20.0], [0.0, 27.0], [5.0, 20.0], [5.0, 27.0]])
        rise = [5.0 * np.tan(np.radians(10.0)), 5.0 * np.tan(np.radians(50.0))]
        heights = np.array([0.0, 0.0, rise[0], rise[0], 0.0, 0.0, rise[1], rise[1]])
        tris = np.array([[0, 1, 2], [1, 3, 2], [4, 5, 6], [5, 7, 6]])
        given = np.tile([0.6, 0.8, 0.0], (8, 1))
        n = Mesh.outline_normals(given, pts, heights, tris)
        self.assertTrue(np.all(n[[0, 1]] == [0.0, 1.0, 0.0]))
        steep = [-np.sin(np.radians(50.0)), np.cos(np.radians(50.0)), 0.0]
        self.assertTrue(np.allclose(n[[4, 5]], steep, atol=1e-9))
        self.assertTrue(np.all(n[[2, 3, 6, 7]] == given[[2, 3, 6, 7]]))
        # the steep faces turn from a light 45 degrees up behind them, and so do their corners
        toward = np.array([np.cos(np.radians(45.0)), np.sin(np.radians(45.0)), 0.0])
        self.assertTrue(np.all(n[[4, 5]] @ toward < 0.0))
        # between the two bounds a corner is neither
        heights[[6, 7]] = 5.0 * np.tan(np.radians(22.0))
        mid = Mesh.outline_normals(given, pts, heights, tris)[4]
        self.assertTrue(0.0 < np.degrees(np.arccos(mid[1])) < 22.0)


    def test_a_flat_corner_takes_its_faces_normal_where_the_fields_is_far_off(self):
        # a fan of six level faces round corner 0 at 5 m, a fan of six faces tilted 40 degrees round corner 7 at 10 m
        # (neither at the plane), a crease (two faces 60 degrees apart) at corner 14, and a level fan round
        # corner 14 on the plane (an outline corner); every corner is given a normal 80 degrees off upright
        def fan(centre, rise, first, tilt=0.0):
            ring = [[np.cos(a) * 6.0, np.sin(a) * 6.0] for a in np.arange(6) * np.pi / 3.0]
            at = np.array([[centre[0], centre[1]]] + [[centre[0] + x, centre[1] + z] for x, z in ring])
            h = np.array([rise] + [rise + np.tan(np.radians(tilt)) * x for x, _ in ring])
            t = np.array([[0, 1 + k, 1 + (k + 1) % 6] for k in range(6)]) + first
            return at, h, t
        parts = [fan((0.0, 0.0), 5.0, 0), fan((50.0, 0.0), 10.0, 7, 40.0), fan((100.0, 0.0), 0.0, 14)]
        pts = np.concatenate([p[0] for p in parts])
        heights = np.concatenate([p[1] for p in parts])
        tris = np.concatenate([p[2] for p in parts])
        field = np.tile([np.sin(np.radians(80.0)), np.cos(np.radians(80.0)), 0.0], (len(pts), 1))
        out, taken = Mesh.flat_normals(field, pts, heights, tris)
        self.assertEqual(taken, 7)
        self.assertTrue(np.allclose(out[:7], [0.0, 1.0, 0.0], atol=1e-12))
        self.assertTrue(np.all(out[7:] == field[7:]))
        # a field normal within 20 degrees of the faces' stays as given
        near = field.copy()
        near[0] = [np.sin(np.radians(15.0)), np.cos(np.radians(15.0)), 0.0]
        self.assertTrue(np.all(Mesh.flat_normals(near, pts, heights, tris)[0][0] == near[0]))
        # the second fan taken as flat once `flat` allows 40 degrees; the outline's corners (height 0) never
        out, taken = Mesh.flat_normals(field, pts, heights, tris, flat=45.0)
        self.assertEqual(taken, 14)
        self.assertTrue(np.allclose(out[7:14, 1], np.cos(np.radians(40.0)), atol=1e-9))
        self.assertTrue(np.all(out[14:] == field[14:]))
        # a crease: two faces 60 degrees apart at a corner are not parallel, whatever `off`
        cp = np.array([[0.0, 0.0], [-5.0, -5.0], [-5.0, 5.0], [5.0, -5.0], [5.0, 5.0]])
        ch = np.array([5.0, 5.0 + 5.0 * np.tan(np.radians(60.0)), 5.0 + 5.0 * np.tan(np.radians(60.0)), 5.0, 5.0])
        ct = np.array([[0, 1, 2], [0, 3, 4], [0, 2, 4], [0, 1, 3]])
        cf = np.tile([1.0, 0.0, 0.0], (5, 1))
        self.assertTrue(np.all(Mesh.flat_normals(cf, cp, ch, ct, 15.0, 20.0, 90.0)[0][0] == cf[0]))


class BoreTests(unittest.TestCase):
    """A ridge 60 m high along z with a road under it along x."""

    def ridge(self):
        grid = F.Grid(-150, -100, 1.0, 301, 201)
        x, z = grid.xz()
        h = np.maximum(60.0 - np.abs(x) * 0.75, 0.0)
        xs = np.arange(-200.0, 200.0, 2.0)
        ws = np.arange(-15.0, 15.01, 2.0)
        road = np.array([[a, 10.0 + w] for a in xs for w in ws])
        return grid, h, road

    def test_the_portals_stand_where_the_rock_over_the_roof_is_thick_enough(self):
        grid, h, road = self.ridge()
        spec = dict(Bore.DEFAULTS)
        where = Bore.plan(h, grid, road, spec)
        self.assertAlmostEqual(abs(where['axis'][0]), 1.0, places=5)
        self.assertAlmostEqual(where['origin'][1], 10.0, places=1)
        # the crown at 22 m with 8 m over it: the ridge is 30 m high 40 m from its crest
        self.assertAlmostEqual(where['portal_west'] + where['origin'][0], -40.0, delta=1.0)
        self.assertAlmostEqual(where['portal_east'] + where['origin'][0], 40.0, delta=1.0)
        self.assertGreaterEqual(where['rock_least'], spec['rock'])
        self.assertGreaterEqual(where['surface_least_over_floor'], spec['band'])
        # a ridge too low for a bore is refused, and so is a road that bends
        with self.assertRaises(ValueError):
            Bore.plan(h * 0.4, grid, road, spec)
        bent = road.copy()
        bent[:, 1] += np.where(bent[:, 0] > 0, bent[:, 0] * 0.3, 0.0)
        with self.assertRaises(ValueError):
            Bore.plan(h, grid, bent, spec)

    def test_the_roof_is_an_arch_over_walls_that_lean_in(self):
        spec = dict(Bore.DEFAULTS)
        self.assertAlmostEqual(float(Bore.roof(0.0, spec)), spec['crown'])
        self.assertAlmostEqual(float(Bore.roof(spec['spring_half_width'], spec)), spec['spring'])
        self.assertAlmostEqual(float(Bore.roof(spec['half_width'], spec)), 0.0)
        self.assertEqual(float(Bore.roof(spec['half_width'] + 1.0, spec)), 0.0)
        self.assertGreater(float(Bore.roof(12.0, spec)), 17.8)  # the tallest Mech, 4 m from the wall

    def test_the_cutters_are_closed_and_nothing_of_them_stands_straight_up(self):
        grid, h, road = self.ridge()
        spec = dict(Bore.DEFAULTS)
        where = Bore.plan(h, grid, road, spec)
        for v, f, part in Bore.cutters(where, spec):
            edges = np.sort(np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]]), axis=1)
            _, counts = np.unique(edges, axis=0, return_counts=True)
            self.assertTrue((counts == 2).all())
            # every face looks out of its solid
            c = v[f]
            n = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])
            self.assertTrue(((n * (c[:, 0] - v.mean(axis=0))).sum(axis=1) > -1e-6).all())
            # the faces kept (the bore's, the headwall's, the cutting's sides') have area in plan: none
            # stands straight up, so no corner of one stands exactly under another
            kept = np.isin(part, [Bore.CUT_SIDE, Bore.HEADWALL, Bore.BORE])
            plan = np.abs(n[kept][:, 1]) / np.linalg.norm(n[kept], axis=1)
            self.assertGreater(plan.min(), 0.01)
            # and the bore's and the headwall's look into the cut a little downward: out of the solid
            # is up for them, so in the mountain they look down and hold nothing
            down = np.isin(part, [Bore.HEADWALL, Bore.BORE])
            self.assertTrue((n[down][:, 1] > 0).all())

    def test_the_cut_is_put_in_one_order_and_closed_by_a_wall_at_every_foot(self):
        # two triangles on the floor's edge and a wall leaning over it, in two orders
        v = np.array([[0, 0, 0], [4, 0, 0], [4, 3, 4], [0, 3, 4], [0.004, 0, 0], [2, 5, 0.2], [0, 5, 0.2]], dtype=float)
        f = np.array([[0, 1, 2], [4, 2, 3], [0, 6, 5], [0, 5, 1]])
        p = np.array([Bore.TOP, Bore.TOP, Bore.BORE, Bore.UNDER])
        a = Bore.tidy(v, f, p)
        order = np.array([3, 1, 0, 2])
        b = Bore.tidy(v, f[order][:, [1, 2, 0]], p[order])
        for x, y in zip(a[:3], b[:3]):
            self.assertTrue(np.array_equal(x, y))
        tv, tf, tp, report = a
        self.assertEqual(report['triangles_of_other_parts_dropped'], 1)
        self.assertEqual(len(tv), 6)  # the two corners a millimetre apart are one
        sv, sn, sf, part = Bore.shaded(tv, tf, tp, lambda q: np.tile([0.0, 1.0, 0.0], (len(q), 1)))
        self.assertEqual(len(sv), 4 + 3)  # the surface's four, the bore's three of its own
        wv, wn, wall, over = Bore.skirt(sv, sn, sf, 0.28)
        low = wv[len(sv):]
        self.assertTrue((low[:, 1] == -0.28).all())
        # each wall triangle looks the way the face over it looks, level
        c = wv[wall]
        n = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])
        self.assertTrue((np.abs(n[:, 1]) < 1e-9).all())
        cf = sv[sf[over]]
        face = np.cross(cf[:, 1] - cf[:, 0], cf[:, 2] - cf[:, 0])
        level = np.linalg.norm(face[:, [0, 2]], axis=1) > 1e-6
        self.assertTrue(((n[level][:, [0, 2]] * face[level][:, [0, 2]]).sum(axis=1) > 0).all())



class CanyonTests(unittest.TestCase):
    """A canyon wall made the canyon's side of a tableland (`canyon.py`), on a made-up leaning ribbon."""

    @classmethod
    def setUpClass(cls):
        # a ribbon 60 m high with one bend, leaning 14 degrees: its foot runs along +x, its face looks to -z
        foot = np.array([[0.0, 0.0], [220.0, 0.0], [400.0, -60.0]])
        back = []
        for a, b in zip(foot[:-1], foot[1:]):
            d = (b - a) / np.linalg.norm(b - a)
            back.append(np.array([-d[1], d[0]]))
        corner = [back[0], (back[0] + back[1]) / np.linalg.norm(back[0] + back[1]), back[1]]
        top = np.array([foot[k] + corner[k] * 15.0 for k in range(3)])
        tris = []
        for k in range(2):
            f0, f1, t0, t1 = ([*foot[k]], [*foot[k + 1]], [*top[k]], [*top[k + 1]])
            a, b = [f0[0], 0.0, f0[1]], [f1[0], 0.0, f1[1]]
            c, d = [t1[0], 60.0, t1[1]], [t0[0], 60.0, t0[1]]
            tris += [[a, c, b], [a, d, c]]
        cls.tris = np.array(tris)
        cls.params = {'back': 70.0, 'depth': 40.0, 'cove_depth': 8.0, 'joint_size': 14.0, 'drops_per_node': 0.0}
        cls.spec = {'cell': 1.5, 'spacing': 3.5, 'spacing_far': 8.0, 'tolerance': 1.0, 'max_points': 400, 'coarse': 40.0}
        lo, hi = cls.tris.reshape(-1, 3).min(0), cls.tris.reshape(-1, 3).max(0)
        cls.grid = F.Grid.around((lo[0], lo[2]), (hi[0], hi[2]), 1.5, 8.0 + Ca.room(cls.params, 60.0))
        h0, m0 = F.rasterise(cls.tris, cls.grid)
        play = np.array([[200.0, -120.0]])
        cls.h, cls.m1, cls.report = Ca.synthesise(cls.tris, 0.0, h0, m0, cls.grid, 'a wall', cls.params, mesh=cls.spec, play=play)
        cls.aux = cls.report.pop('_mesh')
        cls.mesh_report = {}
        cls.pts, cls.heights, cls.faces = Ca.triangulate(cls.h, cls.m1, cls.grid, cls.spec, cls.aux, report=cls.mesh_report)
        cls.foot, cls.front, cls.band = Ca._chain(cls.tris, 0.0, 60.0)

    def test_nothing_stands_before_the_foot_line_and_the_toe_lies_on_the_floor_inside_the_band(self):
        u, _ = Ca._nearest(self.pts[:, 0] + 0.0, self.pts[:, 1] + 0.0, self.foot, self.front)
        self.assertGreaterEqual(u.min(), 0.0)
        n = self.aux['toe_points']
        self.assertTrue(np.all(self.heights[:n] == 0.0))
        self.assertTrue(np.all(Ca._band_distance(self.pts[:n], self.tris) == 0.0))
        # in the band no corner lies under the floor
        in_band = Ca._band_distance(self.pts, self.tris) == 0.0
        self.assertGreaterEqual(self.heights[in_band].min(), 0.0)

    def test_the_top_keeps_the_height_and_the_back_lies_under_the_floor_in_the_region_it_names(self):
        self.assertAlmostEqual(float(self.heights.max()), 60.0, places=6)
        border = self.aux['border']
        deep = self.aux['border_heights'] < -0.6
        self.assertTrue(deep.any())
        self.assertAlmostEqual(float(self.aux['border_heights'].min()), -40.0, places=6)
        region = self.aux['beyond'][0]
        inside = Outline(np.vstack([region, region[:1]])).contains_points(border)
        # every border point off the floor, and every corner outside the band, lies in `beyond`
        self.assertTrue(np.all(inside[deep]))
        outside = Ca._band_distance(self.pts, self.tris) > 0.0
        self.assertTrue(np.all(Outline(np.vstack([region, region[:1]])).contains_points(self.pts[outside])))
        # and `beyond` does not reach forward of the foot line between the wall's ends
        mid = (region[:-1] + region[1:]) / 2.0
        u, _ = Ca._nearest(mid[:, 0] + 0.0, mid[:, 1] + 0.0, self.foot, self.front)
        between = (mid[:, 0] > 5.0) & (mid[:, 0] < 390.0)
        self.assertGreater(u[between].min(), 0.0)
        self.assertEqual(Ca.manifest(self.aux)['dressing'], 'bare')

    def test_the_mesh_is_one_sheet_facing_up_with_no_fold_and_its_border_the_outline(self):
        a, b, c = self.pts[self.faces[:, 0]], self.pts[self.faces[:, 1]], self.pts[self.faces[:, 2]]
        up = (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0]) - (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1])
        # every triangle has area in plan (none upright: the client draws such a wall collapsed) and faces up
        self.assertGreater(up.min(), 1e-9)
        self.assertEqual(self.mesh_report['folded_triangles'], 0)
        self.assertEqual(self.mesh_report['border_edges_off_the_outline'], 0)
        self.assertEqual(self.mesh_report['edges_shared_by_more_than_two'], 0)
        self.assertEqual(self.mesh_report['border_edges'], len(self.aux['border']))
        self.assertEqual(self.mesh_report['points_unused'], 0)

    def test_a_ray_keeps_a_bed_where_the_formula_puts_it(self):
        # a ray's own heights are the grid's formula read finer: on the level top and on the talus they agree
        # with the grid within a little; on the cliff the ray is the truer (the grid cannot hold a sheer face)
        rx, rz, rh, end = self.aux['ray_x'], self.aux['ray_z'], self.aux['ray_h'], self.aux['ray_end']
        mid = len(end) // 2
        top = rh[mid, end[mid]]
        self.assertAlmostEqual(float(top), float(self.grid.sample(self.h, rx[mid, end[mid]], rz[mid, end[mid]])), delta=0.5)
        self.assertEqual(float(rh[mid, 0]), 0.0)
        self.assertGreater(float(np.max(np.diff(rh[mid, :end[mid] + 1]))), 1.0)



class CanyonCaveTests(unittest.TestCase):
    """A wall's foot in two lines joined, and the chambers and fallen blocks of its cave (`canyon.py`)."""

    def test_a_foot_in_two_lines_is_one_through_the_joining_points(self):
        # two leaning ribbons 60 m high that meet at a corner with a gap between their feet
        def ribbon(a, b, back):
            a, b, back = np.array(a), np.array(b), np.array(back)
            f0, f1 = [a[0], 0.0, a[1]], [b[0], 0.0, b[1]]
            t0, t1 = [a[0] + back[0] * 15.0, 60.0, a[1] + back[1] * 15.0], [b[0] + back[0] * 15.0, 60.0, b[1] + back[1] * 15.0]
            n = np.cross(np.array(t1) - np.array(f0), np.array(f1) - np.array(f0))
            # wound so the face looks away from `back` and up
            tris = [[f0, t1, f1], [f0, t0, t1]]
            if (n[0] * back[0] + n[2] * back[1]) > 0:
                tris = [[f0, f1, t1], [f0, t1, t0]]
            return tris
        tris = np.array(ribbon([0.0, 0.0], [200.0, 0.0], [0.0, 1.0]) + ribbon([230.0, 30.0], [230.0, 200.0], [-1.0, 0.0]))
        with self.assertRaises(ValueError):
            Ca._chain(tris, 0.0, 60.0)
        foot, front, band = Ca._chain(tris, 0.0, 60.0, join=[[215.0, 8.0]])
        self.assertEqual(len(foot), 5)
        self.assertEqual(len(front), 4)
        # the joining segments look the way their neighbours do: away from the rock, toward +x and -z
        for k in (1, 2):
            self.assertGreater(float(front[k] @ np.array([1.0, -1.0])), 0.5)
            self.assertAlmostEqual(float(np.linalg.norm(front[k])), 1.0, places=9)
            self.assertAlmostEqual(float(band[k]), 15.0, places=6)

    def test_the_caves_chambers_are_closed_and_hold_nothing_and_its_fallen_blocks_are_ground(self):
        cave = dict(Ca.CAVE)
        cave.update({'mouth': [0.0, 0.0], 'axis': [0.0, 1.0], 'spawn_in': 18.0, 'end': 38.0, 'seed': 7})

        def closed_and_outward(v, f):
            edges = np.sort(np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]]), axis=1)
            _, counts = np.unique(edges, axis=0, return_counts=True)
            self.assertTrue((counts == 2).all())
            c = v[f]
            n = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])
            self.assertTrue(((n * (c.mean(axis=1) - v.mean(axis=0))).sum(axis=1) > -1e-6).all())
            return n

        chambers = Ca._cave_cutters(cave)
        self.assertEqual(len(chambers), len(cave['chambers']))
        for v, f, part in chambers:
            n = closed_and_outward(v, f)
            kept = part == Bore.BORE
            # a chamber's walls and roof look out of the solid upward: in the rock they look down, and hold
            # nothing; none stands straight up
            self.assertTrue((n[kept][:, 1] > 0).all())
            self.assertGreater((n[kept][:, 1] / np.linalg.norm(n[kept], axis=1)).min(), 0.01)
            self.assertLessEqual(float(v[:, 1].max()), cave['crown'])
        blocks = Ca._cave_rubble(cave)
        self.assertGreater(len(blocks), 6)
        for v, f, part in blocks:
            n = closed_and_outward(v, f)
            self.assertTrue((n[part == Bore.CUT_SIDE][:, 1] > 0).all())
            # none within the spawn's clearance, none before the foot line
            self.assertGreaterEqual(float(np.hypot(v[:, 0], v[:, 2] - 18.0).min()), cave['clear'])
            self.assertGreaterEqual(float(v[:, 2].min()), 0.8)
        # where a chamber opens out of the cliff its roof is no lower than the brow
        for (start, *_), (ring, _, (level, du, dw, mu, mw)) in zip(cave['chambers'], Ca._cave_chambers(cave)):
            if start == 'mouth':
                self.assertGreaterEqual(float((level + (ring - np.array([mu, mw])) @ np.array([du, dw])).min()), cave['brow'] - 1e-9)
        # the roof stands over the spawn and round it, and the wall is held clear of it
        g = np.arange(-12.0, 12.01, 1.0)
        uu, ww = np.meshgrid(g, g)
        near = np.hypot(uu, ww) <= 12.0
        self.assertGreater(float(Ca._cave_roof(cave, uu + 18.0, ww)[near].min()), 18.9)
        self.assertEqual(float(Ca._cave_roof(cave, np.array(-20.0), np.array(0.0))), 0.0)
        hold = Ca._cave_hold(cave, np.array([0.0, 0.0, 30.0]), np.array([18.0, -5.0, 18.0]))
        # over the hall the wall is held at least to the crown, the rock and the spare (the buttress may stand higher)
        self.assertGreaterEqual(float(hold[0]), cave['crown'] + cave['rock'] + cave['spare'] - 1e-6)
        self.assertEqual(float(hold[1]), 0.0)
        self.assertEqual(float(hold[2]), 0.0)


class RampTests(unittest.TestCase):
    """A way up made for a slab that has none (`ramp.py`: wol1scn1's `TLAWOLMA` to `MD`)."""

    @staticmethod
    def slab():
        grid = F.Grid(-140, -140, 1.0, 281, 281)
        x, z = grid.xz()
        r = np.hypot(x, z)
        # a wall of 80 degrees all round, as the slabs' (a step of one node would let a corner node pass for level)
        return grid, np.clip((120.0 - r) * np.tan(np.radians(80.0)), 0.0, 19.0), r < 120.0

    def test_a_slab_with_no_way_up_is_walked_to_its_top_by_the_draw(self):
        grid, h0, mask = self.slab()
        walk = lambda h: F.reach((F.slope_degrees(h, 1.0) < 40.0) & mask, mask)
        self.assertFalse((walk(h0) & (h0 > 18.0)).any())
        out, report = Ramp.cut(h0, mask, grid, {'bearing': 0.0, 'slope': 15.0})
        # ground is only taken away, and only inside the footprint
        self.assertTrue(np.all(out <= h0 + 1e-9))
        np.testing.assert_array_equal(out[~mask], h0[~mask])
        # the floor climbs from the outline to the top at the slope asked for
        reached = walk(out)
        self.assertTrue((reached & (out > 18.9)).any())
        self.assertAlmostEqual(report['length_m'], 19.0 / np.tan(np.radians(15.0)) + 3.0, places=6)
        self.assertGreater(report['floor_m2'], 1500.0)
        self.assertEqual(report['turned_deg'], 0.0)
        # the top far from the draw is the original's
        x, z = grid.xz()
        np.testing.assert_array_equal(out[mask & (x < 0.0)], h0[mask & (x < 0.0)])

    def test_the_draw_turns_until_it_is_clear_of_what_stands_on_the_slab(self):
        grid, h0, mask = self.slab()
        marker = np.array([[80.0, 0.0]])  # on the first bearing's line, 40 m in from the outline
        out, report = Ramp.cut(h0, mask, grid, {'bearing': 0.0}, avoid=marker)
        self.assertNotEqual(report['turned_deg'], 0.0)
        self.assertEqual(float(grid.sample(out, 80.0, 0.0)), 19.0)
        again, same = Ramp.cut(h0, mask, grid, {'bearing': 0.0}, avoid=marker)
        np.testing.assert_array_equal(out, again)
        self.assertEqual(report, same)
        # a slab covered in markers has no clear bearing: said, not cut through one
        ring = np.array([[100.0 * np.cos(a), 100.0 * np.sin(a)] for a in np.radians(np.arange(0.0, 360.0, 10.0))])
        with self.assertRaises(ValueError):
            Ramp.cut(h0, mask, grid, {'bearing': 0.0}, avoid=ring)


class LidTests(unittest.TestCase):
    """A ring of wall read as closed over its top (`build.lid_of`: sig2scn1's four mesas are hollow rings)."""

    @staticmethod
    def hollow():
        grid = F.Grid(-160, -160, 1.0, 321, 321)
        x, z = grid.xz()
        r = np.hypot(x, z)
        # a wall leaning back 60 m over 188 m, its rim 80 m from the middle, nothing inside it
        mask = (r <= 140.0) & (r >= 80.0)
        return grid, np.where(mask, 188.0 * (140.0 - r) / 60.0, 0.0), mask

    def test_the_inside_of_a_ring_is_level_ground_at_its_top(self):
        grid, h0, mask = self.hollow()
        h, m, inside = Build.lid_of(h0, mask)
        x, z = grid.xz()
        np.testing.assert_array_equal(inside, np.hypot(x, z) < 80.0)
        np.testing.assert_array_equal(m, mask | inside)
        self.assertTrue(np.all(h[inside] == 188.0))
        # the wall's own heights are the original's
        np.testing.assert_array_equal(h[mask], h0[mask])
        # a footprint with no inside has no lid
        self.assertIsNone(Build.lid_of(h, m))

    def test_the_package_names_the_inside_a_metre_wide_of_it(self):
        grid, h0, mask = self.hollow()
        _, _, inside = Build.lid_of(h0, mask)
        more = Build.lid_manifest(inside, grid, (10.0, -5.0), 'bare')
        self.assertEqual(more['dressing'], 'bare')
        self.assertEqual(len(more['beyond']), 1)
        region = np.array(more['beyond'][0]) + np.array([10.0, -5.0])
        # the region holds every node of the inside and reaches no further than a metre and a half past it
        x, z = grid.xz()
        nodes = np.stack([x[inside], z[inside]], axis=1)
        self.assertTrue(Outline(region).contains_points(nodes).all())
        self.assertLess(float(np.hypot(region[:, 0], region[:, 1]).max()), 81.5)
        self.assertNotIn('dressing', Build.lid_manifest(inside, grid, (0.0, 0.0)))


class TablelandTests(unittest.TestCase):
    """A ring of walls round a basin read with its tableland behind it (`build.tableland_of`, `build.dive`:
    sig2scn1's outer ring looks in on its basin and has nothing behind its faces)."""

    SPEC = {'back': 60.0, 'back_slope': 80.0, 'depth': 40.0, 'spare': 20.0, 'fall': 10.0}

    @staticmethod
    def basin():
        grid = F.Grid(-300, -300, 2.0, 301, 301)
        x, z = grid.xz()
        r = np.hypot(x, z)
        # the faces look in: the foot 100 m from the middle, the rim 30 m behind it and 90 m up
        mask = (r >= 100.0) & (r <= 130.0)
        return grid, np.where(mask, 90.0 * (r - 100.0) / 30.0, 0.0), mask

    def test_the_ground_behind_the_ring_is_level_at_its_top_and_the_basin_is_left(self):
        grid, h0, mask = self.basin()
        t = Build.tableland_of(h0, mask, grid.cell, self.SPEC)
        x, z = grid.xz()
        r = np.hypot(x, z)
        run = (90.0 + 40.0) / np.tan(np.radians(80.0))
        self.assertAlmostEqual(t['run'], run, places=9)
        level = (r > 132.0) & (r < 130.0 + 60.0 + run + 20.0 - 2.0)
        self.assertTrue(np.all(t['h0'][level] == 90.0))
        self.assertTrue(t['m0'][level].all())
        # the basin is no footprint and the walls' own heights are the original's
        self.assertFalse(t['m0'][r < 98.0].any())
        np.testing.assert_array_equal(t['h0'][mask], h0[mask])
        # the plateau ends in a wall of its own, so it is ground a wall holds up
        self.assertFalse(t['m0'][r > 130.0 + 60.0 + run + 20.0 + 10.0 + 2.0].any())
        self.assertGreater(Build.tableland_room(90.0, self.SPEC), 60.0 + run + 30.0)
        # a footprint with no inside is no ring
        with self.assertRaises(ValueError):
            Build.tableland_of(np.where(r < 130.0, 90.0, 0.0), r < 130.0, grid.cell, self.SPEC)

    def test_the_back_is_one_plane_down_to_its_foot_under_the_floor_and_the_region_has_no_hole(self):
        grid, h0, mask = self.basin()
        t = Build.tableland_of(h0, mask, grid.cell, self.SPEC)
        x, z = grid.xz()
        r = np.hypot(x, z)
        # what a kind would hand back: the plateau's ground, its foot 8 m inside the walls' footprint (the mesa
        # kind's is 10 m and more: the plan named reaches two nodes past the kind's own, never onto the basin)
        m1 = t['m0'] & (r > 108.0)
        h, keep, behind, _ = Build.dive(np.where(m1, t['h0'], 0.0), m1, t)
        foot = 130.0 + 60.0 + t['run']
        self.assertFalse(keep[r > foot + 2.0].any())
        self.assertTrue(keep[(r > 110.0) & (r < foot - 2.0)].all())
        # level to the crest, then the plane: 80 degrees, its foot `depth` under the floor
        self.assertTrue(np.all(h[(r > 132.0) & (r < 188.0)] == 90.0))
        on_back = keep & (r > 192.0)
        fall = (90.0 - h[on_back]) / (t['dist'][on_back] - 60.0)
        np.testing.assert_allclose(fall, np.tan(np.radians(80.0)), rtol=1e-9)
        self.assertLess(float(h[keep].min()), -30.0)
        self.assertGreaterEqual(float(h[keep].min()), -40.0 - 1e-9)
        # the plan behind the walls: none of the walls' own footprint, none of the basin
        self.assertFalse((behind & (r <= 130.0)).any())
        more = Build.region_manifest(behind, grid, (0.0, 0.0), 'bare', strip=80.0)
        inside = lambda q: any(Outline(np.array(poly)).contains_point(q) for poly in more['beyond'])
        self.assertGreater(len(more['beyond']), 4)
        for q in ((0.0, 0.0), (60.0, -40.0), (0.0, 97.0), (-110.0, 0.0)):
            self.assertFalse(inside(q), q)
        for q in ((0.0, 160.0), (-170.0, 20.0), (120.0, 120.0), (0.0, -200.0)):
            self.assertTrue(inside(q), q)

    def test_a_border_under_the_floor_keeps_its_depth_in_the_mesh(self):
        grid, h0, mask = self.basin()
        t = Build.tableland_of(h0, mask, grid.cell, self.SPEC)
        x, z = grid.xz()
        m1 = t['m0'] & (np.hypot(x, z) > 108.0)
        h, keep, _, border = Build.dive(np.where(m1, t['h0'], 0.0), m1, t)
        report = {}
        pts, heights, tris = Mesh.triangulate(h, keep, grid, 8.0, 0.5, 4000, coarse=30.0, report=report, border_field=border)
        n = report['border_points']
        r = np.hypot(pts[:n, 0], pts[:n, 1])
        # the basin's side of the border is on the floor, the back's foot deep under it
        self.assertTrue(np.all(heights[:n][r < 120.0] == 0.0))
        self.assertTrue(np.all(heights[:n][r > 150.0] < -20.0))
        self.assertEqual(report['border_edges_off_the_outline'], 0)
        # without the field every border point is on the floor, as before
        _, flat, _ = Mesh.triangulate(h, keep, grid, 8.0, 0.5, 4000, coarse=30.0)
        self.assertTrue(np.all(flat[:n] == 0.0))


class SummitsTests(unittest.TestCase):
    """A group's `summits` (`mountain.summits_held`: tra's 29 sand hills, each at its own height)."""

    def test_each_summit_comes_back_to_its_height_under_the_caps(self):
        grid = F.Grid(-280, -170, 2.0, 281, 171)
        x, z = grid.xz()
        # two cones 80 and 50 m high (28 and 24 degrees), 200 m apart, joined at their feet
        h0 = np.maximum(np.maximum(80.0 * (1 - np.hypot(x + 80, z) / 150.0), 0.0),
                        np.maximum(50.0 * (1 - np.hypot(x - 120, z) / 110.0), 0.0))
        m0 = h0 > 0.0
        params = {'drops_per_node': 0.5, 'scree_rounds': 20, 'mass_sigma': 20.0, 'peak_radius': 0.0, 'cliff_cap': 37.3}
        spec = {'blur': 6.0, 'radius': 40.0, 'least': 8.0, 'round': 30.0, 'lift_slope': 6.0, 'rounds': 3}
        plain, _, before = M.synthesise(h0, m0, grid, 'two hills', params)
        h, m1, report = M.synthesise(h0, m0, grid, 'two hills', {**params, 'summits': spec})
        self.assertNotIn('summits_held', before)
        self.assertEqual(sorted(round(r[2]) for r in report['summits_held']), [50, 80])
        for cx, top in ((-80.0, 80.0), (120.0, 50.0)):
            near = np.hypot(x - cx, z) < 20.0
            self.assertLess(abs(float(h[near].max()) - top), 0.02 * top)
        # what the option is for: without it the blur leaves the lower one low
        self.assertLess(float(plain[np.hypot(x - 120, z) < 20.0].max()), 0.97 * 50.0)
        # no face past the caps', the footprint the kind's own, and ground only added away from the tops
        self.assertLess(float(F.slope_degrees(h, grid.cell)[m1].max()), 39.5)
        self.assertTrue(np.all(h[~m1] == 0.0))
        far = (np.hypot(x + 80, z) > 40.0) & (np.hypot(x - 120, z) > 40.0)
        self.assertTrue(np.all(h[far] >= plain[far] - 0.05))


class NotchTests(unittest.TestCase):
    """A group's `notch` (`mountain.notch_eased`: TLAMNTNB's outline notch cut a sheer slot down its north face)."""

    def test_a_narrow_notch_is_a_flared_reentrant_not_a_slot(self):
        grid = F.Grid(-170, -170, 2.0, 171, 171)
        x, z = grid.xz()
        # a cone 150 m high, 120 m across (51 degrees: a cliff all round), a notch 20 m wide to its middle
        h0, m0 = cone(grid, 150.0, 120.0)
        m0 &= ~((np.abs(z) < 10.0) & (x > 0.0))
        h0 = np.where(m0, h0, 0.0)
        params = {'drops_per_node': 0.3, 'scree_rounds': 10, 'peak_radius': 0.0, 'outline_inset': 2.0}
        spec = {'width': 40.0, 'reach': 60.0, 'wander': 0.0}
        plain, m1, before = M.synthesise(h0, m0, grid, 'notched cone', params)
        h, m2, report = M.synthesise(h0, m0, grid, 'notched cone', {**params, 'notch': spec})
        notch = M.notch_ground(m0, grid.cell, 40.0)
        # the notch is found, and only the notch (no sliver anywhere else)
        self.assertTrue(np.all(notch <= ((np.abs(z) < 10.0) & (x > 0.0))))
        self.assertGreater(report['notch_m2'], 0.8 * 20.0 * 110.0)
        self.assertNotIn('notch_m2', before)
        # without it, a slot: walls past 60 degrees beside the notch
        off = F.distance_outside(notch, grid.cell)
        beside = m1 & (off < 20.0) & (np.hypot(x, z) < 100.0)
        self.assertGreater(float(F.slope_degrees(plain, grid.cell)[beside].max()), 60.0)
        # with it, no face past the walk's cap within the reach (where it is the walk's, short of the easing;
        # 40: the AI's obstacle, the cap's 39.5 in eight bearings and a hair at the outline's eased edge)
        within = m2 & (off < 0.5 * spec['reach'] - 4.0)
        self.assertLess(float(F.slope_degrees(h, grid.cell)[within].max()), 40.0)
        # ground only taken away, the outline untouched, the far side as it was
        self.assertTrue(np.all(h <= plain + 1e-9))
        self.assertTrue(np.array_equal(m1, m2))
        far = off > spec['reach'] + 20.0
        self.assertTrue(np.array_equal(h[far], plain[far]))
        # a group that does not name it builds the same field
        none, _, _ = M.synthesise(h0, m0, grid, 'notched cone', {**params, 'notch': None})
        self.assertTrue(np.array_equal(none, plain))


class BuildScaleTests(unittest.TestCase):
    """A recipe's `build_scale` (`build.build_scale_of`: tra1scn1 to tra4scn1 place TLADUN* at [1, 5, 1]):
    the heights read as they stand in the world, written back divided."""

    @staticmethod
    def export(folder, height):
        """A one-sheet export of a made-up hill `height` metres high as authored: a cone of 24 facets."""
        import json
        import struct
        angles = np.radians(np.arange(24) * 15.0)
        ring = np.stack([110.0 * np.cos(angles), np.zeros(24), 110.0 * np.sin(angles)], axis=1)
        mid = np.stack([55.0 * np.cos(angles + 0.13), np.full(24, height / 2.0), 55.0 * np.sin(angles + 0.13)], axis=1)
        pos = np.round(np.concatenate([ring, mid, [[3.0, height, -2.0]]]) * 100.0).astype('<f4')
        tris = []
        for k in range(24):
            a, b = k, (k + 1) % 24
            tris += [[a, 24 + a, b], [b, 24 + a, 24 + b], [24 + a, 48, 24 + b]]
        idx = np.array(tris, dtype='<u4')
        pb, ib = pos.tobytes(), idx.tobytes()
        doc = {'asset': {'version': '2.0'},
               'nodes': [{'name': 'b00.HILL', 'mesh': 0,
                          'extras': {'drawn': True, 'block_index': 0, 'chain_threshold': 0, 'name': 'HILL'}},
                         {'name': 'TESTHILL', 'children': [0], 'extras': {'geometry_key': 'ab' * 32, 'role': 'terrain-sheet'}}],
               'materials': [{'name': 'm', 'extras': {'pixel_key': 'cd' * 16, 'surface_word': 0, 'cel': 'TEST'}}],
               'meshes': [{'primitives': [{'attributes': {'POSITION': 0}, 'indices': 1, 'material': 0}]}],
               'accessors': [{'bufferView': 0, 'componentType': 5126, 'count': len(pos), 'type': 'VEC3'},
                             {'bufferView': 1, 'componentType': 5125, 'count': idx.size, 'type': 'SCALAR'}],
               'bufferViews': [{'buffer': 0, 'byteOffset': 0, 'byteLength': len(pb)},
                               {'buffer': 0, 'byteOffset': len(pb), 'byteLength': len(ib)}],
               'buffers': [{'byteLength': len(pb) + len(ib)}]}
        text = json.dumps(doc).encode()
        text += b' ' * ((4 - len(text) % 4) % 4)
        blob = pb + ib
        glb = (struct.pack('<4sII', b'glTF', 2, 28 + len(text) + len(blob)) + struct.pack('<I4s', len(text), b'JSON')
               + text + struct.pack('<I4s', len(blob), b'BIN\x00') + blob)
        Path(folder).mkdir(parents=True)
        (Path(folder) / 'hill.glb').write_bytes(glb)
        (Path(folder) / 'export.json').write_text(json.dumps({'blocks': [{'poly': 'TESTHILL', 'file': 'hill.glb'}]}))

    @staticmethod
    def build(root, height, scale, group=None, mesh=None, structures=None):
        import json
        from terrain_synth import blocks as Blocks
        BuildScaleTests.export(Path(root) / 'export', height)
        empty = np.zeros((0, 2))
        facts = {'s1': {'place': {'TESTHILL': [{'placement': 0, 'm': np.eye(2), 't': np.zeros(2)}]},
                        'floors': {'TESTHILL': 0.0},
                        'structures': {'TESTHILL': empty if structures is None else structures},
                        'over': {'TESTHILL': np.array([[60.0, 10.0]])}, 'every': {'TESTHILL': empty},
                        'under': {'TESTHILL': {}}, 'sha256': ''}}
        recipe = {'seed': 'scale test', 'scenes': ['s1'], 'reference_scene': 's1', 'small_crater_under': 90.0,
                  'structures': {'clear': 6.0}, 'markers': {'inner': 12.0, 'fall': 14.0, 'slope': 20.0},
                  'mountain': {'standard': {'drops_per_node': 0.5, 'scree_rounds': 20}},
                  'mesh': {'mountain': {'standard': {'cell': 2.0, 'spacing': 6.0, 'tolerance': 0.25, 'max_points': 3000,
                                                     'coarse': 20.0, **(mesh or {})}}},
                  'groups': {'TESTHILL': group or {}},
                  **({'build_scale': scale} if scale is not None else {})}
        row = Build.build_group(['TESTHILL'], recipe, Blocks.Export(Path(root) / 'export'), facts, Path(root) / 'out', {})
        folder = Path(root) / 'out' / 'packages' / row['packages'][0]['package']
        doc, blob = Blocks.read_glb(folder / 'model.glb')
        pos = Blocks.accessor(doc, blob, 0).astype(np.float64)
        nrm = Blocks.accessor(doc, blob, 1).astype(np.float64)
        return row, pos, nrm, json.loads((folder / 'remake.json').read_text())

    def test_a_hill_at_scale_five_builds_the_world_shape_of_one_authored_five_times_taller(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            tall, tall_pos, tall_nrm, tall_doc = self.build(Path(tmp) / 'tall', 60.0, None)
            low, low_pos, low_nrm, low_doc = self.build(Path(tmp) / 'low', 12.0, [1, 5, 1])
            # the same hill in the world: summit, plan and every corner within the 5 cm the rounding gives
            self.assertAlmostEqual(low['report']['summit_m'], tall['report']['summit_m'], places=6)
            self.assertAlmostEqual(low['report']['summit_m'], 60.0, delta=6.0)
            np.testing.assert_array_equal(low_pos[:, [0, 2]], tall_pos[:, [0, 2]])
            # (centimetres: the tall one rounded to the nearest, the scaled one down to its 5 cm step)
            world = low_pos[:, 1] * 5.0
            self.assertLess(float(np.abs(world - tall_pos[:, 1]).max()), 5.0 + 1e-6)
            self.assertTrue(np.all(world <= tall_pos[:, 1] + 0.5))
            # the marker's 20 degrees held in world metres, so the same in both
            self.assertAlmostEqual(low['markers_over'][0]['slope_deg'], tall['markers_over'][0]['slope_deg'], places=6)
            # the normals the model surface's own: the world's turned back by the scale
            back = tall_nrm * np.array([1.0, 5.0, 1.0])
            back /= np.linalg.norm(back, axis=1, keepdims=True)
            np.testing.assert_allclose(low_nrm, back, atol=1e-5)
            # the scale in the recipe's record (the UV pass reads it), none without it
            self.assertEqual(low_doc['recipe']['build_scale'], [1.0, 5.0, 1.0])
            self.assertNotIn('build_scale', tall_doc['recipe'])

    def test_the_ground_an_under_lowers_is_meshed_to_its_tolerance(self):
        """A wreck on ground a few centimetres over the floor (tra's on TLADUNM): the field can lie no lower than
        the floor there, so the mesh must follow it closely or stand over the original's (`build.under_fine_of`)."""
        import tempfile
        # the pad: samples 2 m apart on the hill's flank, 16 to 24 m up
        gx, gz = np.meshgrid(np.arange(66.0, 81.0, 2.0), np.arange(-10.0, 11.0, 2.0))
        pad = np.stack([gx.ravel(), gz.ravel()], axis=1)
        group = {'under': {'clear': 3.0, 'fall': 5.0, 'drop': 0.3, 'reach': 1.5}}
        with tempfile.TemporaryDirectory() as tmp:
            rows = {}
            for name, mesh in (('coarse', None), ('fine', {'under_tolerance': 0.005, 'hold_separation': 2.0})):
                row, _, _, _ = self.build(Path(tmp) / name, 60.0, None, group=group, mesh=mesh, structures=pad)
                with np.load(Path(tmp) / name / 'out' / 'fields' / 'testhill.npz') as npz:
                    f = {k: npz[k] for k in ('grid', 'verts', 'faces', 'h0', 'h')}
                g = f['grid']
                grid = F.Grid(g[0], g[1], g[2], int(g[3]), int(g[4]))
                v, faces = f['verts'], f['faces']
                # the mesh at every pad sample against the original's ground there
                from matplotlib.tri import LinearTriInterpolator, Triangulation
                drawn = LinearTriInterpolator(Triangulation(v[:, 0], v[:, 2], faces), v[:, 1])(pad[:, 0], pad[:, 1])
                self.assertFalse(np.ma.is_masked(drawn), 'every pad sample over the new sheet')
                drawn = np.asarray(drawn)
                rows[name] = (row, float((drawn - grid.sample(f['h0'], pad[:, 0], pad[:, 1])).max()),
                              float(np.abs(drawn - grid.sample(f['h'], pad[:, 0], pad[:, 1])).max()))
            self.assertNotIn('fine_nodes', rows['coarse'][0]['mesh'])
            self.assertGreater(rows['fine'][0]['mesh']['fine_nodes'], 0)
            self.assertLessEqual(rows['fine'][0]['mesh']['fine_worst_error_m'], 0.005)
            # the drawn surface over the pad follows the field to the tolerance, where the sheet's own left 0.19 m
            self.assertGreater(rows['coarse'][2], 0.05)
            self.assertLess(rows['fine'][2], 0.006)
            # and never over the original's ground there (the field lies `drop` under it)
            self.assertLess(rows['fine'][1], 0.0)

    def test_only_a_height_scale_is_read_and_one_is_none(self):
        self.assertIsNone(Build.build_scale_of({}))
        self.assertIsNone(Build.build_scale_of({'build_scale': [1, 1, 1]}))
        self.assertEqual(Build.build_scale_of({'build_scale': [1, 5, 1]}), 5.0)
        with self.assertRaises(ValueError):
            Build.build_scale_of({'build_scale': [2, 5, 1]})


class HeldInsetTests(unittest.TestCase):
    """A held level top drawn in (`build.held_inset`: iva1scn1's table mountains, faces of 40 to 89 degrees from the rim)."""

    def test_the_held_top_is_drawn_in_by_the_inset_and_a_narrow_part_is_let_go(self):
        from scipy import ndimage
        grid = F.Grid(-150, -150, 1.0, 301, 301)
        x, z = grid.xz()
        # a level top 100 m across and a strip 16 m wide beside it
        top = (np.hypot(x, z) <= 50.0) | ((np.abs(z) <= 8.0) & (x > 60.0) & (x < 140.0))
        held = Build.held_inset(top, grid.cell, 12.0)
        self.assertTrue(np.all(held <= top))
        r = np.hypot(x, z)[held & (np.abs(x) < 55.0)]
        self.assertAlmostEqual(float(r.max()), 38.0, delta=1.0)
        # the strip is narrower than twice the inset
        self.assertFalse((held & (x > 60.0)).any())
        # so the ground the hold eases out over lies on the top itself
        reach = ndimage.distance_transform_edt(~held) * grid.cell
        self.assertTrue(np.all(top[(reach <= 11.0) & (np.abs(x) < 55.0)]))

    def test_a_held_top_capped_again_keeps_its_level_and_its_rim_under_the_caps(self):
        grid = F.Grid(-170, -170, 2.0, 171, 171)
        x, z = grid.xz()
        r = np.hypot(x, z)
        # a table: level at 100 m inside 60 m, a face of 59 degrees to the floor at 120 m
        m0 = r < 120.0
        h0 = np.where(m0, np.minimum(100.0, 100.0 * (120.0 - r) / 60.0), 0.0)
        keep = 1.0 - F.smootherstep(0.0, 8.0, r - 48.0)  # the top drawn in by 12 m, eased out over 8
        params = {'drops_per_node': 0.5, 'scree_rounds': 20, 'ridge_amp': 0.1}
        h, m1, _ = M.synthesise(h0, m0, grid, 'a test table', {**params, 'held_capped': True}, keep=keep)
        # the rim rounds down into the kind's ground some 20 m below it; the top inside stays level
        np.testing.assert_allclose(h[r < 25.0], 100.0, atol=1e-9)
        # nowhere past the cliff cap by more than its eight bearings allow, the rim included
        slope = F.slope_degrees(h, grid.cell)[m1 & (F.distance_inside(m1, grid.cell) > 6.0)]
        self.assertLess(slope.max(), np.degrees(np.arctan(1.09 * np.tan(np.radians(62.0)))) + 1.0)
        # a summit lifted past the top: nothing stands over the held top, and more of it is level
        high, _, _ = M.synthesise(h0, m0, grid, 'a test table', {**params, 'summit': 1.3, 'held_capped': True}, keep=keep)
        self.assertLessEqual(float(high.max()), 100.0 + 1e-9)
        self.assertGreater(int((np.abs(high - 100.0) < 0.01).sum()), int((np.abs(h - 100.0) < 0.01).sum()))
        # and off, as before
        before, _, _ = M.synthesise(h0, m0, grid, 'a test table', params, keep=keep)
        again, _, _ = M.synthesise(h0, m0, grid, 'a test table', {**params, 'held_capped': False}, keep=keep)
        np.testing.assert_array_equal(before, again)


class TrenchedTablelandTests(unittest.TestCase):
    """gra4scn1's tableland `TL1GRAVB` by the mesa kind: a level top held up by walls, a trench cut into it whose
    floor is a ramp from the plain to the top (`build.plateau_above_of`, `hold_floor_of`, `ledges_of`; gra2scn1's
    variant cut 10 m up, `floor_cut_of`, `cut_at`)."""

    @staticmethod
    def table():
        grid = F.Grid(-200, -200, 2.0, 201, 201)
        x, z = grid.xz()
        edge = np.maximum(np.abs(x), np.abs(z))
        m0 = edge < 190.0
        # a top at 100 m out to 150 m, a wall of 68 degrees to the outline at 190
        base = np.where(edge <= 150.0, 100.0, 100.0 * (190.0 - edge) / 40.0)
        # the trench: a floor 60 m wide from the outline (z 190) up to the top's level at the head (z -100), 19
        # degrees, its sides walls of 70 degrees
        floor = 98.0 * (190.0 - z) / 290.0
        trench = np.where(z > -100.0, floor + np.maximum(np.abs(x) - 30.0, 0.0) * np.tan(np.radians(70.0)), np.inf)
        h0 = np.where(m0, np.minimum(base, trench), 0.0)
        return grid, x, z, h0, m0, (np.abs(x) < 30.0) & (z > -100.0) & m0

    def test_the_plateau_named_over_a_height_is_the_gentle_ground_there_and_the_kind_keeps_it_level(self):
        from terrain_synth import mesa as Mesa
        grid, x, z, h0, m0, trench = self.table()
        named = Build.plateau_above_of(h0, m0, 90.0, grid.cell)
        # the top, and the trench's floor only where it has risen over 90 m (its head); never a wall
        self.assertTrue(named[(np.abs(x) > 80.0) & (np.abs(x) < 140.0) & (np.abs(z) < 130.0)].all())
        self.assertFalse((named & trench & (h0 < 89.0)).any())
        self.assertFalse((named & (np.maximum(np.abs(x), np.abs(z)) > 156.0)).any())
        # the kind found no plateau before (the top joined to the floor by the ramp is all apron)
        params = {'drops_per_node': 0.0, 'scree_rounds': 10}
        with self.assertRaises(ValueError):
            Mesa.synthesise(h0, m0, grid, 'a test tableland', params)
        h, m1, report = Mesa.synthesise(h0, m0, grid, 'a test tableland', params, plateau=named)
        middle = (np.abs(x) > 70.0) & (np.abs(x) < 120.0) & (np.abs(z) < 100.0)
        self.assertLess(float(np.abs(h[middle] - 100.0).max()), 1.0)

    def test_the_floor_is_held_spills_under_the_walls_beside_it_and_never_where_the_original_falls_away(self):
        grid, x, z, h0, m0, trench = self.table()
        floor = trench & (np.abs(x) < 26.0)
        # the kind's ground: the floor 10 m low, and beside it, where the original's walls rise, a trough 10 m
        # under the floor's level (its apron run on under the walls)
        kind = np.where(floor, h0 - 10.0, h0)
        trough = m0 & (np.abs(x) >= 30.0) & (np.abs(x) < 40.0) & (z > -90.0) & (z < 140.0)
        kind = np.where(trough, 98.0 * (190.0 - z) / 290.0 - 10.0, kind)
        out, report = Build.hold_floor_of(kind, m0, h0, m0, grid.cell, {'below': 99.0, 'slope': 30.0, 'sigma': 4.0,
                                                                         'fall': 8.0, 'spill': 8.0})
        self.assertGreater(report['held_m2'], 0.0)
        # the floor's middle is the original's again
        middle = (np.abs(x) < 20.0) & (z > -80.0) & (z < 170.0)
        self.assertLess(float(np.abs(out - h0)[middle].max()), 0.5)
        # the trough under the trench's walls is filled to near the floor's level
        self.assertTrue(np.all(out[trough] >= kind[trough]))
        self.assertGreater(float((out - kind)[trough].mean()), 5.0)
        # the outer walls, where the original falls away from the top, are the kind's
        far = m0 & (np.abs(x) > 80.0)
        np.testing.assert_array_equal(out[far], kind[far])
        # nothing changes outside the footprint
        np.testing.assert_array_equal(out[~m0], kind[~m0])

    def test_a_ledge_is_level_within_the_markers_reach_cut_back_into_the_wall_and_falls_from_its_edge(self):
        grid = F.Grid(-200, -200, 1.0, 401, 401)
        x, z = grid.xz()
        # a wall of 60 degrees from the floor at x -50 to 150 m
        h0 = np.clip((x + 50.0) * np.tan(np.radians(60.0)), 0.0, 150.0)
        m1 = np.ones_like(h0, dtype=bool)
        out, rows = Build.ledges_of(h0, m1, h0, grid, {'at': [[0.0, 0.0]], 'radius': 22.0, 'clear': 16.0}, {}, 'a test ledge')
        level = 50.0 * np.tan(np.radians(60.0))
        self.assertAlmostEqual(rows[0]['level_m'], level, delta=0.01)
        near = np.hypot(x, z) <= 13.0
        np.testing.assert_allclose(out[near], level, atol=1e-9)
        # the wall behind is cut back to the alcove, the ground before is raised, and far off it is the original's
        self.assertTrue(np.all(out[(x > 0.0) & near] <= h0[(x > 0.0) & near]))
        self.assertTrue(np.all(out[(x < 0.0) & near] >= h0[(x < 0.0) & near]))
        far = np.hypot(x, z) > 120.0
        np.testing.assert_array_equal(out[far], h0[far])
        # the shelf falls from its edge: 40 m out before it the ground is well under the shelf
        self.assertLess(float(grid.sample(out, -40.0, 0.0)), level - 60.0)
        # the point is no longer one of the kind's markers
        pts = np.array([[0.0, 0.0], [10.0, 10.0], [0.4, -0.3]])
        np.testing.assert_array_equal(Build.apart_from(pts, [[0.0, 0.0]]), [[10.0, 10.0]])

    def test_a_scene_whose_floor_lies_higher_has_the_same_field_cut_at_its_floor(self):
        facts = {'gra4scn1': {'floors': {'P': 0.0}}, 'gra2scn1': {'floors': {'P': 10.0}}}
        scenes = ['gra4scn1', 'gra2scn1']
        self.assertEqual(Build.floor_cut_of(['gra2scn1'], scenes, facts, 'P', None), ([0.0], None))
        self.assertEqual(Build.floor_cut_of(['gra2scn1'], scenes, facts, 'P', ['gra2scn1']), ([0.0], 10.0))
        grid, x, z, h0, m0, trench = self.table()
        h, m = Build.cut_at(h0, m0, 10.0, grid.cell)
        self.assertTrue(np.all(m <= (m0 & (h0 > 10.0))))
        np.testing.assert_allclose(h[m], h0[m] - 10.0)
        self.assertTrue(np.all(h[~m] == 0.0))
        # the trench's mouth is cut back to where its floor stands 10 m up
        mouth = m & trench & (np.abs(x) < 10.0)
        self.assertLess(float(z[mouth].max()), 190.0 - 10.0 * 290.0 / 98.0 + 2.0)

    def test_a_group_with_no_lid_still_says_its_dressing(self):
        self.assertEqual(Build.dressing_manifest('bare'), {'dressing': 'bare'})


class AirTests(unittest.TestCase):
    """A sheet whose borders end in the air (a group's `air`: `build.air_of`, `build.air_cliff`, the mountain's
    `air`; lut3scn1's valley is a cut block whose west side stands 212 to 355 m over the ground at its west border)."""

    SPEC = {'band': 60.0, 'depth': 30.0}
    PARAMS = {'drops_per_node': 0.3, 'scree_rounds': 20, 'foot': 20.0, 'outline_sigma': 6.0, 'outline_inset': 4.0,
              'mass_sigma': 8.0}

    @staticmethod
    def block():
        """A slope 300 by 400 m rising west from its foot on the floor at x 0 to 120 m at x -300, its west border
        and its north end (z 200) cut in the air, its south end coming down to the floor over its last 100 m. The
        two halves are drawn in different steps along z, so the line between them is 800 m of T-junction cracks."""
        def height(x, z):
            return 120.0 * (-x / 300.0) * np.clip((z + 200.0) / 100.0, 0.0, 1.0)
        tris = []
        for xs, step in (((-300.0, -225.0, -150.0), 50.0), ((-150.0, -75.0, 0.0), 100.0)):
            zs = np.arange(-200.0, 200.0 + 1e-9, step)
            for xa, xb in zip(xs[:-1], xs[1:]):
                for za, zb in zip(zs[:-1], zs[1:]):
                    p = [np.array([x, height(x, z), z]) for x, z in ((xa, za), (xb, za), (xb, zb), (xa, zb))]
                    tris += [[p[0], p[1], p[2]], [p[0], p[2], p[3]]]
        tris = np.array(tris)
        grid = F.Grid.around((-300.0, -200.0), (0.0, 200.0), 2.0, 8.0 + Build.air_room(120.0, AirTests.SPEC))
        h0, m0 = F.rasterise(tris, grid)
        return grid, tris, np.where(m0, np.maximum(h0, 0.0), 0.0), m0

    def test_the_open_borders_are_read_from_the_footprint_and_a_crack_is_none(self):
        grid, tris, h0, m0 = self.block()
        air = Build.air_of(h0, m0, grid, tris, self.SPEC)
        x, z = grid.xz()
        band = air['band']
        self.assertTrue(band.any())
        # past the west border and the north end; never past the foot on the floor nor the south end
        self.assertFalse(band[(x > -296.0) & (z < 196.0)].any())
        self.assertFalse(band[x > 2.0].any())
        self.assertFalse(band[z < -200.0].any())
        self.assertTrue(band[(x < -310.0) & (x > -350.0) & (np.abs(z) < 150.0)].all())
        # the west border and the north end less its first metres over the floor; the cracks are no border
        self.assertGreater(air['open_m'], 690.0)
        self.assertLess(air['open_m'], 701.0)
        self.assertAlmostEqual(air['cracks_m'], 800.0, places=6)
        # another sheet's footprint past the north end (a floor strip's end) gets no band
        strip = (x > -100.0) & (x < -50.0) & (z > 201.0) & (z < 212.0)
        kept = Build.air_of(h0, m0, grid, tris, self.SPEC, taken=strip)['band']
        self.assertFalse(kept[(x > -102.0) & (x < -48.0) & (z > 200.0) & (z < 214.0)].any())
        np.testing.assert_array_equal(kept[x < -160.0], band[x < -160.0])
        # a footprint with no border in the air has none
        with self.assertRaises(ValueError):
            Build.air_of(np.zeros_like(h0), m0, grid, tris * np.array([1.0, 0.0, 1.0]), self.SPEC)

    def test_the_edge_keeps_its_height_the_back_dives_and_the_package_names_the_strip(self):
        grid, tris, h0, m0 = self.block()
        air = Build.air_of(h0, m0, grid, tris, self.SPEC)
        h, m1, _ = M.synthesise(h0, m0, grid, 'air test', self.PARAMS, air=air['band'])
        out, keep, named, border, report = Build.air_cliff(h, m1, m0, air, grid)
        x, z = grid.xz()
        # the west edge's ground keeps its height to the edge; without the band the kind eased it to the floor
        edge = m0 & (x < -296.0) & (np.abs(z) < 120.0)
        self.assertTrue(keep[edge].all())
        self.assertGreater(float(np.median(out[edge])), 0.75 * float(np.median(h0[edge])))
        h_was, m_was, _ = M.synthesise(h0, m0, grid, 'air test', self.PARAMS)
        self.assertFalse(m_was[edge].any())
        # behind it one plane at 80 degrees from the edge's own height, its foot `depth` under the floor
        row = int(round((0.0 - grid.z0) / grid.cell))
        cols = np.nonzero(keep[row] & ~m0[row] & (x[row] < -300.0))[0]
        self.assertGreater(len(cols), 5)
        fall = -np.diff(out[row, cols[::-1]]) / grid.cell
        np.testing.assert_allclose(fall, np.tan(np.radians(80.0)), rtol=1e-6)
        self.assertGreaterEqual(float(out[keep].min()), -30.0)
        self.assertLess(float(out[keep].min()), -30.0 + np.tan(np.radians(80.0)) * grid.cell)
        self.assertFalse(keep[x < -300.0 - (130.0 + 30.0) / np.tan(np.radians(80.0)) - 2.0 * grid.cell].any())
        # on the floor the foot is seated as every mountain's: inside the footprint, the mesh's border on the floor
        self.assertFalse((keep & ~m0)[(x > -296.0) & (z < 196.0)].any())
        report_mesh = {}
        pts, heights, _ = Mesh.triangulate(out, keep, grid, 6.0, 0.5, 6000, coarse=30.0, report=report_mesh,
                                           border_field=border)
        n = report_mesh['border_points']
        east = pts[:n, 0] > -20.0
        south = pts[:n, 1] < -180.0
        self.assertTrue(np.all(heights[:n][east & (pts[:n, 1] < 180.0)] == 0.0))
        self.assertTrue(np.all(heights[:n][south & (pts[:n, 0] > -280.0)] == 0.0))
        self.assertTrue(np.all(heights[:n][pts[:n, 0] < -305.0] < -20.0))
        # the plan the package names: the back, none of the footprint, nothing on the floor's side
        named = Build.air_marks(named, pts, heights, n, grid, keep)
        more = Build.region_manifest(named, grid, (0.0, 0.0), None, strip=80.0)
        inside = lambda q: any(Outline(np.array(poly)).contains_point(q) for poly in more['beyond'])
        for q in ((-305.0, 0.0), (-310.0, -150.0), (-150.0, 204.0), (-290.0, 206.0)):
            self.assertTrue(inside(q), q)
        for q in ((-150.0, 0.0), (-285.0, 0.0), (20.0, 0.0), (-150.0, -215.0), (-150.0, 180.0)):
            self.assertFalse(inside(q), q)
        under = heights[:n] < 0.0
        self.assertTrue(all(inside(q) for q in pts[:n][under]))
        self.assertGreater(report['open_border_m'], 690.0)

    def test_the_crease_is_held_by_points_on_the_open_edges(self):
        grid, tris, h0, m0 = self.block()
        air = Build.air_of(h0, m0, grid, tris, {**self.SPEC, 'crease': 3.0})
        h, m1, _ = M.synthesise(h0, m0, grid, 'air test', self.PARAMS, air=air['band'])
        pts = Build.air_crease(h, air, grid)
        # on the west border and the north end, 3 m apart or closer, at the surface's own height there
        on_edge = (np.abs(pts[:, 0] + 300.0) < 1e-6) | (np.abs(pts[:, 1] - 200.0) < 1e-6)
        self.assertTrue(on_edge.all())
        self.assertGreater(len(pts), 690.0 / 3.0)
        np.testing.assert_allclose(pts[:, 2], grid.sample(h, pts[:, 0], pts[:, 1]))
        # off unless named
        self.assertIsNone(Build.air_crease(h, Build.air_of(h0, m0, grid, tris, self.SPEC), grid))

    def test_with_the_option_unnamed_the_block_builds_as_before(self):
        grid, tris, h0, m0 = self.block()
        h1, m1, r1 = M.synthesise(h0, m0, grid, 'air test', self.PARAMS)
        h2, m2, r2 = M.synthesise(h0, m0, grid, 'air test', self.PARAMS, air=None)
        np.testing.assert_array_equal(h1, h2)
        np.testing.assert_array_equal(m1, m2)
        self.assertEqual(r1['reach_top_m'], r2['reach_top_m'])

    def test_a_sheet_named_alone_is_a_group_of_its_own(self):
        groups = [['TL1LUTRA', 'TL1LUTRB', 'TL1LUTRC'], ['TLAMTNFA']]
        self.assertEqual(Build.alone_groups(groups, ['tl1lutra', 'TL1LUTRB']),
                         [['TL1LUTRC'], ['TL1LUTRA'], ['TL1LUTRB'], ['TLAMTNFA']])
        self.assertEqual(Build.alone_groups(groups, []), groups)
        with self.assertRaises(ValueError):
            Build.alone_groups(groups, ['TL1NOSUCH'])


class BaseTests(unittest.TestCase):
    """The mountain kind's detail grown on the relief over a smooth base (a group's `base`, `keep_forms` and
    `meander`: lut3scn1's valley, whose benches stand 30 to 128 m up and are not 128 m of relief)."""

    PARAMS = {'drops_per_node': 0.3, 'scree_rounds': 20, 'foot': 20.0, 'outline_sigma': 6.0, 'outline_inset': 4.0,
              'mass_sigma': 8.0, 'ridge_amp': 0.45, 'crag_above': 0.58, 'rain_least': 0.003}

    @staticmethod
    def slope_with_a_hill():
        """A plane rising west at 6 degrees from 20 m at x 650 (a bench far up, 1.3 by 1.3 km), a hill 60 m tall
        and 120 m round on it at (-100, 0), and a ring wall 4 m high and 50 m round at (150, 150)."""
        grid = F.Grid(-670.0, -670.0, 2.5, 537, 537)
        x, z = grid.xz()
        m0 = (np.abs(x) < 650.0) & (np.abs(z) < 650.0)
        plane = 20.0 + np.tan(np.radians(6.0)) * (650.0 - x)
        hill = 60.0 * np.clip(1.0 - np.hypot(x + 100.0, z) / 120.0, 0.0, 1.0)
        rr = np.hypot(x - 150.0, z - 150.0)
        wall = 4.0 * np.clip(1.0 - np.abs(rr - 25.0) / 6.0, 0.0, 1.0)
        return grid, np.where(m0, plane + hill + wall, 0.0), m0, plane, hill, wall

    def test_a_bench_keeps_its_plane_and_the_hill_on_it_is_ridged(self):
        grid, h0, m0, plane, hill, _ = self.slope_with_a_hill()
        x, z = grid.xz()
        h, m1, report = M.synthesise(h0, m0, grid, 'base test', self.PARAMS, base={})
        open_plane = m0 & (np.abs(x) < 300.0) & (np.abs(z) < 300.0) & (np.hypot(x + 100.0, z) > 260.0) \
            & (np.hypot(x - 150.0, z - 150.0) > 120.0)
        gz, gx = np.gradient(h, grid.cell)
        n = np.stack([-gx, np.ones_like(gx), -gz], axis=-1)
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        n0 = np.array([np.tan(np.radians(6.0)), 1.0, 0.0])
        n0 /= np.linalg.norm(n0)
        off = np.degrees(np.arccos(np.clip(n @ n0, -1.0, 1.0)))
        self.assertLess(float(np.percentile(off[open_plane], 90)), 3.0)
        # without `base` the detail is a share of the height over the floor (20 to 157 m here) and the plane is lost
        h_was, _, _ = M.synthesise(h0, m0, grid, 'base test', self.PARAMS)
        gz, gx = np.gradient(h_was, grid.cell)
        n = np.stack([-gx, np.ones_like(gx), -gz], axis=-1)
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        off_was = np.degrees(np.arccos(np.clip(n @ n0, -1.0, 1.0)))
        self.assertGreater(float(np.percentile(off_was[open_plane], 90)), 6.0)
        # the hill carries the detail: ridged, far rougher than the plane, and its top the original's
        on_hill = m0 & (np.hypot(x + 100.0, z) < 90.0)
        rough = np.abs(h - F.blur(h, 12.0 / grid.cell))
        self.assertGreater(float(np.percentile(rough[on_hill], 90)), 4.0 * float(np.percentile(rough[open_plane], 90)))
        self.assertGreater(float(np.percentile(rough[on_hill], 90)), 1.0)
        top0 = float(h0.max())
        near = m0 & (np.hypot(x + 100.0, z) < 90.0)
        self.assertLess(abs(float(h[near].max()) - top0), 0.03 * top0)
        self.assertIn('base', report)
        again, _, _ = M.synthesise(h0, m0, grid, 'base test', self.PARAMS, base={})
        np.testing.assert_array_equal(h, again)

    def test_a_kept_form_stands_on_the_new_ground(self):
        grid, h0, m0, plane, hill, wall = self.slope_with_a_hill()
        x, z = grid.xz()
        h, _, report = M.synthesise(h0, m0, grid, 'base test', self.PARAMS, base={}, forms=[(150.0, 150.0, 40.0)])
        rr = np.hypot(x - 150.0, z - 150.0)
        crest = m0 & (np.abs(rr - 25.0) < 1.0)
        inside = m0 & (rr < 12.0)
        outside = m0 & (rr > 36.0) & (rr < 40.0)
        # the wall stands its 4 m over the ground either side of it, softened by a few metres
        self.assertGreater(float(np.median(h[crest])) - 0.5 * (float(np.median(h[inside])) + float(np.median(h[outside]))), 2.5)
        self.assertGreater(report['base']['form_nodes'], 0)
        # without the form the ring is grown over as any relief of 4 m is
        h_was, _, _ = M.synthesise(h0, m0, grid, 'base test', self.PARAMS, base={})
        self.assertFalse(np.array_equal(h[crest], h_was[crest]))
        np.testing.assert_array_equal(h[m0 & (rr > 120.0)], h_was[m0 & (rr > 120.0)])

    def test_with_the_options_unnamed_the_mountain_builds_as_before(self):
        grid, h0, m0, _, _, _ = self.slope_with_a_hill()
        h1, m1, r1 = M.synthesise(h0, m0, grid, 'base test', self.PARAMS)
        h2, m2, r2 = M.synthesise(h0, m0, grid, 'base test', self.PARAMS, base=None, forms=None)
        np.testing.assert_array_equal(h1, h2)
        np.testing.assert_array_equal(m1, m2)
        self.assertNotIn('base', r1)

    def test_the_meander_is_still_at_a_marker_a_form_and_the_border(self):
        grid = F.Grid(-320.0, -620.0, 2.0, 321, 621)
        x, z = grid.xz()
        m0 = (np.abs(x) < 300.0) & (np.abs(z) < 600.0)
        # a staircase drawn along z: steps at x -100 and 100
        h0 = np.where(m0, 20.0 + 15.0 * F.smoothstep(-110.0, -90.0, -x) + 15.0 * F.smoothstep(90.0, 110.0, -x), 0.0)
        marker = np.array([[-100.0, 0.0]])
        out, size, report = Build.meander_of(h0, m0, grid, {}, marker, 7, discs=[(100.0, 300.0, 30.0)])
        # none within `still` of the marker, inside the disc or within it of the border
        still = (np.hypot(x + 100.0, z) <= 12.0) | (np.hypot(x - 100.0, z - 300.0) <= 30.0) \
            | (ndimage.distance_transform_edt(m0) * grid.cell <= 12.0)
        np.testing.assert_array_equal(out[still], h0[still])
        self.assertEqual(report['throw_at_still_most_m'], 0.0)
        # elsewhere the steps' edges wander, and the map never folds
        self.assertGreater(report['throw_most_m'], 15.0)
        self.assertGreater(report['jacobian_least'], 0.2)
        edge = [x[k][np.argmin(np.abs(out[k] - 27.5) + 1e3 * (np.abs(x[k] + 100.0) > 60.0))] for k in range(150, 470, 10)]
        self.assertGreater(float(np.ptp(edge)), 10.0)
        self.assertTrue(np.all(out[~m0] == h0[~m0]))


class EastSideTests(unittest.TestCase):
    """The options lut3scn1's valley's east side asked for (lane lute): a kept form's `round`, the meander's second
    wave, the base's least on level ground and the ground held round what stands on level ground; each off unless
    named."""

    @staticmethod
    def hexagon(grid, cx, cz, radius, height=4.0, half=4.0):
        """A ring wall whose crest is a regular hexagon (corners at `radius`) round (cx, cz)."""
        x, z = grid.xz()
        a = np.mod(np.arctan2(z - cz, x - cx), np.pi / 3.0) - np.pi / 6.0
        crest = radius * np.cos(np.pi / 6.0) / np.cos(a)
        return height * np.clip(1.0 - np.abs(np.hypot(x - cx, z - cz) - crest) / half, 0.0, 1.0), crest

    @staticmethod
    def crest_radii(field, grid, cx, cz, most):
        out = []
        for b in np.radians(np.arange(0.0, 360.0, 3.0)):
            r = np.arange(0.0, most, 0.25)
            v = grid.sample(field, cx + r * np.cos(b), cz + r * np.sin(b))
            out.append(r[int(np.argmax(v))])
        return np.array(out)

    def test_round_takes_a_hexagons_corners_and_keeps_its_wall(self):
        grid = F.Grid(-100.0, -100.0, 1.0, 201, 201)
        form, _ = self.hexagon(grid, 10.0, -5.0, 40.0)
        was = self.crest_radii(form, grid, 10.0, -5.0, 60.0)
        self.assertGreater(float(np.ptp(was)), 4.0)
        out = M.form_rounded(form, grid, 10.0, -5.0, 55.0, 70.0, 40.0)
        now = self.crest_radii(out, grid, 10.0, -5.0, 60.0)
        # the corners go: the crest's line within a metre of a circle, against 5.4 m for the hexagon
        self.assertLess(float(np.ptp(now)), 1.0)
        # and the wall stays a wall at its height
        tops = [float(grid.sample(out, 10.0 + r * np.cos(b), -5.0 + r * np.sin(b)))
                for r, b in zip(now, np.radians(np.arange(0.0, 360.0, 3.0)))]
        self.assertGreater(min(tops), 3.0)
        self.assertGreater(float(out.max()), 3.3)
        # nothing past its reach changes
        x, z = grid.xz()
        far = np.hypot(x - 10.0, z + 5.0) > 71.0
        np.testing.assert_array_equal(out[far], form[far])

    def test_a_disc_without_round_builds_as_before(self):
        grid, h0, m0, _, _, _ = BaseTests.slope_with_a_hill()
        h1, _, _ = M.synthesise(h0, m0, grid, 'base test', BaseTests.PARAMS, base={}, forms=[(150.0, 150.0, 40.0)])
        h2, _, _ = M.synthesise(h0, m0, grid, 'base test', BaseTests.PARAMS, base={}, forms=[(150.0, 150.0, 40.0, 0.0)])
        np.testing.assert_array_equal(h1, h2)
        h3, _, _ = M.synthesise(h0, m0, grid, 'base test', BaseTests.PARAMS, base={}, forms=[(150.0, 150.0, 40.0, 40.0)])
        x, z = grid.xz()
        rr = np.hypot(x - 150.0, z - 150.0)
        self.assertFalse(np.array_equal(h1[rr < 40.0], h3[rr < 40.0]))
        np.testing.assert_array_equal(h1[m0 & (rr > 120.0)], h3[m0 & (rr > 120.0)])

    def test_the_level_least_smooths_level_ground_alone(self):
        grid = F.Grid(-670.0, -670.0, 2.5, 537, 537)
        x, z = grid.xz()
        m0 = (np.abs(x) < 650.0) & (np.abs(z) < 650.0)
        # a level plateau at 50 m east of x 0, a plane rising west at 6 degrees from it
        h0 = np.where(m0, 50.0 + np.tan(np.radians(6.0)) * np.maximum(-x, 0.0), 0.0)
        params = dict(BaseTests.PARAMS, drops_per_node=0.0)
        h1, _, r1 = M.synthesise(h0, m0, grid, 'level test', params, base={})
        h2, _, r2 = M.synthesise(h0, m0, grid, 'level test', params, base={'level_least': 0.3, 'masked': True})
        h3, _, _ = M.synthesise(h0, m0, grid, 'level test', params, base={'level_least': None})
        np.testing.assert_array_equal(h1, h3)
        level = m0 & (x > 150.0) & (x < 500.0) & (np.abs(z) < 450.0)
        sloped = m0 & (x < -150.0) & (x > -500.0) & (np.abs(z) < 450.0)
        self.assertLess(float(np.ptp(h2[level])), 0.5 * float(np.ptp(h1[level])))
        # a breath of roughness: under 3 degrees, and under a metre from the base within 150 m
        self.assertLess(float(np.percentile(F.slope_degrees(h2, grid.cell)[level], 99)), 3.0)
        middle = level & (x > 200.0) & (x < 450.0)
        self.assertLess(float(np.ptp(h2[middle])), 1.0)
        # the sloped ground as the masked base alone makes it
        h4, _, _ = M.synthesise(h0, m0, grid, 'level test', params, base={'masked': True})
        np.testing.assert_array_equal(h4[sloped], h2[sloped])
        self.assertGreater(float(np.ptp(h4[middle])), float(np.ptp(h2[middle])))

    def test_the_meanders_second_wave_is_still_where_the_first_is(self):
        grid = F.Grid(-320.0, -620.0, 2.0, 321, 621)
        x, z = grid.xz()
        m0 = (np.abs(x) < 300.0) & (np.abs(z) < 600.0)
        h0 = np.where(m0, 20.0 + 15.0 * F.smoothstep(-110.0, -90.0, -x) + 15.0 * F.smoothstep(90.0, 110.0, -x), 0.0)
        marker = np.array([[-100.0, 0.0]])
        one, _, r1 = Build.meander_of(h0, m0, grid, {}, marker, 7)
        same, _, _ = Build.meander_of(h0, m0, grid, {'throw2': 0.0}, marker, 7)
        np.testing.assert_array_equal(one, same)
        two, _, r2 = Build.meander_of(h0, m0, grid, {'throw2': 10.0, 'wavelength2': 200.0}, marker, 7)
        self.assertFalse(np.array_equal(one, two))
        self.assertEqual(r2['throw_at_still_most_m'], 0.0)
        still = (np.hypot(x + 100.0, z) <= 12.0) | (ndimage.distance_transform_edt(m0) * grid.cell <= 12.0)
        np.testing.assert_array_equal(two[still], h0[still])
        self.assertGreater(r2['jacobian_least'], 0.2)

    def test_a_narrow_steep_lip_stays_steep_with_a_narrower_walk_blur(self):
        grid = F.Grid(-200.0, -300.0, 2.0, 201, 301)
        x, z = grid.xz()
        m0 = (np.abs(x) < 180.0) & (np.abs(z) < 280.0)
        # a bank: 18 degrees from the floor at x -150 to 16 m, then a lip of 44 degrees 6 m up over 6.2 m (lut4scn1's
        # east bank at z -250), a bench; the lip kept as a form (keep_forms), softened by half a metre
        rise = np.tan(np.radians(18.0)) * np.clip(x + 150.0, 0.0, None)
        low = np.minimum(rise, 16.0)
        x1 = -150.0 + 16.0 / np.tan(np.radians(18.0))
        lip = np.clip((x - x1) * np.tan(np.radians(44.0)), 0.0, 6.0)
        h0 = np.where(m0, low + lip + 0.02 * np.clip(x - x1 - 7.0, 0.0, None), 0.0)
        params = dict(BaseTests.PARAMS, drops_per_node=0.0, mass_sigma=6.0, foot=8.0, walk_cap=35.5, spur_cap=35.5)
        kw = {'base': {'form_soften': 0.5}, 'forms': [(x1 + 3.0, 0.0, 150.0)]}
        h6, _, _ = M.synthesise(h0, m0, grid, 'lip test', params, **kw)
        h6b, _, _ = M.synthesise(h0, m0, grid, 'lip test', dict(params, walk_blur=6.0), **kw)
        np.testing.assert_array_equal(h6, h6b)
        h2, _, _ = M.synthesise(h0, m0, grid, 'lip test', dict(params, walk_blur=2.0), **kw)
        band = m0 & (np.abs(x - x1 - 3.0) < 7.0) & (np.abs(z) < 200.0)
        s6 = F.slope_degrees(h6, grid.cell)[band]
        s2 = F.slope_degrees(h2, grid.cell)[band]
        # at 6 m the lip is read as walked and capped at 35.5; at 2 m it stays past 40
        self.assertLess(float(np.percentile(s6, 99)), 37.0)
        self.assertGreater(float(np.percentile(s2, 99)), 40.0)

    def test_the_ground_is_held_wide_round_what_stands_on_level_ground_alone(self):
        grid = F.Grid(-400.0, -400.0, 2.0, 401, 401)
        x, z = grid.xz()
        m0 = (np.abs(x) < 380.0) & (np.abs(z) < 380.0)
        h0 = np.where(m0, 30.0 + np.tan(np.radians(10.0)) * np.maximum(-x, 0.0), 0.0)
        pads = np.array([[200.0, 0.0], [204.0, 0.0], [-200.0, 0.0]])
        w, n = Build.held_level(pads, h0, m0, grid, {'clear': 50.0, 'fall': 10.0})
        self.assertEqual(n, 2)
        self.assertEqual(float(grid.sample(w, 200.0, 45.0)), 1.0)
        self.assertEqual(float(grid.sample(w, -200.0, 0.0)), 0.0)
        none, k = Build.held_level(pads[2:], h0, m0, grid, {})
        self.assertIsNone(none)
        self.assertEqual(k, 0)


class DishTests(unittest.TestCase):
    """mou1scn1's T_1DSHLD (lane dish): a group's `way`, `ribs` and `table`, the mesh's held rings, the pit."""

    def test_a_way_keeps_its_sector_walked_across_its_width(self):
        grid = F.Grid(-200, -200, 2.0, 201, 201)
        x, z = grid.xz()
        # a cone 160 m high, 160 m across (45 degrees: past the walk all round)
        h0, m0 = cone(grid, 160.0, 160.0)
        params = {'drops_per_node': 0.3, 'scree_rounds': 10, 'peak_radius': 0.0, 'outline_inset': 2.0, 'spur_width': 0.0}
        way = {'centre': [0.0, 0.0], 'from': 330.0, 'to': 30.0, 'fall': 3.0, 'slope': 30.0, 'cap': 33.0, 'detail': 0.0,
               'rough': 0.0, 'rain': 0.0, 'soften': 3.0, 'ribs': 2.0, 'ribs_across': 40.0}
        plain, m1, before = M.synthesise(h0, m0, grid, 'way cone', params)
        h, m2, report = M.synthesise(h0, m0, grid, 'way cone', {**params, 'way': way})
        w = M.way_sector(grid, way)
        bearing = np.degrees(np.arctan2(x, z)) % 360.0
        inside = (bearing >= 333.0) | (bearing <= 27.0)
        self.assertTrue(np.all(w[inside] > 0.999))
        self.assertTrue(np.all(w[(bearing > 40.0) & (bearing < 320.0)] < 1e-9))
        self.assertNotIn('way_m2', before)
        self.assertGreater(report['way_m2'], 0.0)
        self.assertTrue(np.array_equal(m1, m2))
        # the sector walked from its foot to the top's shoulder, no face there past the walk
        r = np.hypot(x, z)
        # (from 60 m out: nearer the top the sector is a slot between the cone's own steeper sides)
        band = inside & m2 & (r > 60.0) & (r < 140.0)
        self.assertLess(float(F.slope_degrees(h, grid.cell)[band].max()), 40.0)
        reached = F.reach((F.slope_degrees(h, grid.cell) < 40.0) & m2, m2)
        self.assertTrue(reached[band].all())
        # without it the same ground is not walked
        self.assertGreater(float(F.slope_degrees(plain, grid.cell)[band].mean()), 40.0)
        # a group that does not name it builds the same field
        none, _, _ = M.synthesise(h0, m0, grid, 'way cone', {**params, 'way': None})
        self.assertTrue(np.array_equal(none, plain))

    def test_ribs_cut_gullies_down_the_fall_line_of_a_cliff(self):
        grid = F.Grid(-170, -170, 2.0, 171, 171)
        x, z = grid.xz()
        h0, m0 = cone(grid, 200.0, 150.0)
        params = {'drops_per_node': 0.0, 'scree_rounds': 10, 'peak_radius': 0.0, 'outline_inset': 2.0, 'spur_width': 0.0,
                  'ridge_amp': 0.0, 'ridge2_amp': 0.0, 'swell_amp': 0.0, 'rough_amp': 0.0, 'cliff_cap': 60.0}
        ribs = {'amp': 12.0, 'depth': 15.0, 'across': 40.0, 'down': 400.0, 'fade': 10.0}
        plain, m1, _ = M.synthesise(h0, m0, grid, 'ribbed cone', params)
        h, m2, _ = M.synthesise(h0, m0, grid, 'ribbed cone', {**params, 'ribs': ribs})
        self.assertTrue(np.array_equal(m1, m2))
        # round the cone at mid height the plain wall is level, the ribbed one is not
        r = np.hypot(x, z)
        mid = m1 & (np.abs(r - 75.0) < 1.5)
        self.assertLess(float(np.std(plain[mid])), 2.0)
        self.assertGreater(float(np.std(h[mid])), 1.8 * float(np.std(plain[mid])))
        # the noise runs down the fall line: along a radius it changes far less than round the cone
        d = F.distance_inside(m0, grid.cell)
        n = M.fall_noise(grid, m0, d, 7, 40.0, 400.0, 0.0)
        th = np.arctan2(x, z)
        down = m0 & (np.abs(th - 0.3) < 0.01) & (r > 40.0) & (r < 140.0)
        round_ = m0 & (np.abs(r - 90.0) < 1.0)
        self.assertLess(float(np.std(n[down])), 0.5 * float(np.std(n[round_])))
        # a group that does not name them builds the same field
        none, _, _ = M.synthesise(h0, m0, grid, 'ribbed cone', {**params, 'ribs': None})
        self.assertTrue(np.array_equal(none, plain))

    def test_a_held_table_stands_as_held_and_its_edge_rounds_down(self):
        grid = F.Grid(-170, -170, 2.0, 171, 171)
        x, z = grid.xz()
        r = np.hypot(x, z)
        # a mesa: a table tilted 12 degrees, 100 m across, over walls of 60 degrees to the floor
        tilt = 150.0 + np.tan(np.radians(12.0)) * z
        h0 = np.where(r < 100.0, tilt, np.maximum(tilt - (r - 100.0) * np.tan(np.radians(60.0)), 0.0))
        m0 = (r < 160.0) & (h0 > 0.0)
        h0 = np.where(m0, h0, 0.0)
        table = r < 100.0
        near = r < 30.0
        # (the caps' last run may round the edge down 30 m in: `build.table_of`'s `roll`)
        hard = near | (r < 70.0)
        held = {'w': np.where(table, 1.0, 0.0), 'target': np.where(table, h0, tilt), 'hard': hard, 'ceiling': tilt}
        params = {'drops_per_node': 0.3, 'scree_rounds': 10, 'peak_radius': 0.0, 'outline_inset': 2.0}
        plain, _, _ = M.synthesise(h0, m0, grid, 'table', params)
        h, m1, _ = M.synthesise(h0, m0, grid, 'table', params, table_hold=held)
        # held fast where it is hard, never over the plane anywhere, the table nowhere raised
        self.assertTrue(np.array_equal(h[near], h0[near]))
        self.assertLessEqual(float((h - tilt)[m1].max()), 1e-9)
        self.assertLessEqual(float((h - h0)[table].max()), 1e-9)
        # the table inside its roll as it was, its rim rounded down
        self.assertTrue(np.array_equal(h[hard], h0[hard]))
        rim = table & (r > 95.0)
        self.assertLess(float((h - h0)[rim].mean()), -1.0)
        none, _, _ = M.synthesise(h0, m0, grid, 'table', params, table_hold=None)
        self.assertTrue(np.array_equal(none, plain))

    def test_edge_free_lets_the_caps_round_a_table_held_to_its_edge(self):
        # (lane dish2: the table held hard within `still` of the pit to its very edge stood 12 m over the wall in a cell)
        grid = F.Grid(-80, -80, 1.0, 161, 161)
        x, z = grid.xz()
        r = np.hypot(x, z)
        table = r < 50.0
        # the table at 100 m, the wall beside it 15 m lower at once, then falling at 60 degrees
        h = np.where(table, 100.0, np.maximum(85.0 - (r - 50.0) * np.tan(np.radians(60.0)), 0.0))
        fixed = np.zeros_like(table)
        cap = np.full(h.shape, 70.0)
        held = {'w': np.where(table, 1.0, 0.0), 'target': h, 'ceiling': np.full(h.shape, 100.0), 'hard': table.copy(),
                'keep': table * 1.0}
        band = (r[:, 1:] > 40) & (r[:, 1:] < 60)

        def step(g):
            return float(np.max(np.abs(np.diff(g, axis=1))[band]))
        lip = M.table_held(h, fixed, cap, grid.cell, held)
        self.assertGreater(step(lip), 10.0)
        hard, keep = Build.table_edge_free(table, held['hard'], held['keep'], 10.0, grid.cell)
        inside = F.distance_inside(table, grid.cell)
        self.assertFalse(hard[table & (inside < 10.0)].any())
        self.assertTrue(hard[table & (inside >= 10.0)].all())
        self.assertTrue(np.all(keep[table & (inside <= 5.0)] == 0.0))
        self.assertTrue(np.all(keep[table & (inside >= 10.0)] == 1.0))
        rounded = M.table_held(h, fixed, cap, grid.cell, {**held, 'hard': hard, 'keep': keep})
        # the edge rounded down at the cap, the table deeper in as held, nothing raised
        self.assertLess(step(rounded), np.tan(np.radians(70.0)) * grid.cell * 1.5)
        self.assertTrue(np.array_equal(rounded[inside >= 10.0], h[inside >= 10.0]))
        self.assertLessEqual(float((rounded - h).max()), 1e-9)
        # without a keep it leaves none
        self.assertIsNone(Build.table_edge_free(table, held['hard'], None, 10.0, grid.cell)[1])

    def test_pit_reach_follows_the_ground_round_the_pit_first(self):
        grid = F.Grid(-60, -60, 1.0, 121, 121)
        x, z = grid.xz()
        m1 = (np.abs(x) < 55) & (np.abs(z) < 55)
        pit = {'inside': (np.abs(x) < 10) & (np.abs(z) < 10)}
        fine, tol = Build.pit_fine(None, None, pit, m1, grid, {'tolerance': 0.25, 'pit_reach': 20.0})
        self.assertEqual(tol, 0.25)
        self.assertFalse(fine[pit['inside']].any())
        d = F.distance_outside(pit['inside'], grid.cell)
        self.assertTrue(fine[m1 & ~pit['inside'] & (d < 20.0)].all())
        self.assertFalse(fine[d >= 20.0].any())
        way = m1 & (z > 40)
        both, tol2 = Build.pit_fine(way, 0.3, pit, m1, grid, {'tolerance': 0.25, 'pit_reach': 20.0, 'pit_tolerance': 0.4})
        self.assertEqual(tol2, 0.3)
        self.assertTrue(np.array_equal(both, way | fine))

    def test_held_rings_are_inner_borders_of_the_mesh_point_for_point(self):
        grid = F.Grid(-60, -60, 1.0, 121, 121)
        x, z = grid.xz()
        h = 20.0 + 0.1 * x
        mask = (np.abs(x) < 55) & (np.abs(z) < 55)
        corners = np.array([[20.0 * np.cos(a), 20.0 * np.sin(a)] for a in np.linspace(0, 2 * np.pi, 13)[:-1]])
        ring = np.column_stack([corners, 20.0 + 0.1 * corners[:, 0]])
        nodes = Build.held_nodes(ring, 3.0, 0.5)
        inside = Mesh.inside_rings([nodes], grid)
        report = {}
        pts, heights, tris = Mesh.triangulate(h, mask & ~inside, grid, 4.0, 0.05, 20000, report=report, held=[nodes])
        self.assertEqual(report['held_edges_missing'], 0)
        first, count = report['held_starts'][0]
        self.assertTrue(np.allclose(pts[first:first + count], nodes[:, :2]))
        self.assertTrue(np.allclose(heights[first:first + count], nodes[:, 2]))
        # no triangle inside the ring
        middle = pts[tris].mean(axis=1)
        self.assertFalse(Outline(nodes[:, :2]).contains_points(middle).any())
        # every corner of the ring among the points (on whole centimetres), the points no further apart than asked
        for c in ring:
            self.assertLess(float(np.hypot(*(nodes[:, :2] - np.round(c[:2] * 100.0) / 100.0).T).min()), 1e-9)
        self.assertTrue(np.allclose(nodes * 100.0, np.round(nodes * 100.0)))
        self.assertTrue(np.all(np.hypot(*np.diff(np.vstack([nodes[:, :2], nodes[:1, :2]]), axis=0).T) <= 3.6))
        # a mesh without them is as before
        a = Mesh.triangulate(h, mask, grid, 4.0, 0.05, 20000)
        b = Mesh.triangulate(h, mask, grid, 4.0, 0.05, 20000, held=None)
        self.assertTrue(all(np.array_equal(p, q) for p, q in zip(a, b)))

    def test_a_pit_has_a_level_floor_and_walls_with_no_open_edge(self):
        grid = F.Grid(-60, -60, 1.0, 121, 121)
        x, z = grid.xz()
        h = 30.0 + 0.1 * z
        mask = (np.abs(x) < 55) & (np.abs(z) < 55)
        corners = np.array([[-15.0, -10.0, 29.0], [15.0, -10.0, 29.0], [15.0, 10.0, 31.0], [-15.0, 10.0, 31.0]])
        nodes = Build.held_nodes(corners, 3.0, 0.5)
        inside = Mesh.inside_rings([nodes], grid)
        report = {}
        pts, heights, tris = Mesh.triangulate(h, mask & ~inside, grid, 4.0, 0.05, 20000, report=report, held=[nodes])
        first, count = report['held_starts'][0]
        pts2, h2, tris2, normals, depth, pit = Build.pit_closed(pts, heights, tris, first, count, 29.0, 3.0)
        self.assertAlmostEqual(pit['rim_deepest_m'], 2.0)
        c = np.stack([pts2[tris2][:, :, 0], h2[tris2], pts2[tris2][:, :, 1]], axis=-1)
        n = np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])
        wall = np.abs(n[:, 1]) < 1e-9
        self.assertEqual(int(wall.sum()), pit['wall_triangles'])
        self.assertGreater(pit['wall_triangles'], 0)
        floor = Outline(nodes[:, :2]).contains_points(c[~wall][:, :, [0, 2]].mean(axis=1))
        self.assertTrue(np.allclose(c[~wall][floor][:, :, 1], 29.0))
        self.assertTrue(np.all(n[~wall][:, 1] > 0))
        # by position, the only open edges are the outline's on the floor
        key = np.round(c * 1000).astype(np.int64)
        edges = {}
        for t in key:
            for i in range(3):
                e = tuple(sorted((tuple(t[i]), tuple(t[(i + 1) % 3]))))
                edges[e] = edges.get(e, 0) + 1
        open_ = [e for e, k in edges.items() if k == 1]
        self.assertTrue(open_)
        self.assertTrue(all(e[0][1] == 0 and e[1][1] == 0 for e in open_))
        # the wall's faces look into the pit
        mid = c[wall].mean(axis=1)
        self.assertTrue(np.all((n[wall][:, [0, 2]] * -mid[:, [0, 2]]).sum(axis=1) > 0))

    def test_a_loop_of_border_edges_is_read_in_order(self):
        sq = np.array([[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]], dtype=float)
        edges = np.array([[sq[i], sq[(i + 1) % 4]] for i in (2, 0, 3, 1)])
        loops = Build.loops_of(edges)
        self.assertEqual(len(loops), 1)
        self.assertEqual(len(loops[0]), 4)
        with self.assertRaises(ValueError):
            Build.loops_of(np.concatenate([edges, [[sq[0], sq[2]]]]))

    def test_a_table_of_the_original_with_its_named_options(self):
        grid = F.Grid(-150, -150, 2.0, 151, 151)
        x, z = grid.xz()
        # the table: a square 160 m across tilted 12 degrees (two faces), in a footprint 260 m across
        t = np.tan(np.radians(12.0))
        q = np.array([[-80.0, -80.0], [80.0, -80.0], [80.0, 80.0], [-80.0, 80.0]])
        c = np.array([[p[0], 100.0 + t * p[1], p[1]] for p in q])
        every = np.array([[c[0], c[2], c[1]], [c[0], c[3], c[2]]])
        m0 = (np.abs(x) < 130.0) & (np.abs(z) < 130.0)
        h0 = np.where(m0, np.where((np.abs(x) < 80.0) & (np.abs(z) < 80.0), 100.0 + t * z, 20.0), 0.0)
        pads = [np.array([[0.0, 0.0]])]
        way = {'centre': [0.0, 0.0], 'from': 330.0, 'to': 30.0, 'fall': 8.0}
        plain, report = Build.table_of(every, m0, h0, grid, {}, [], pads, 'table')
        self.assertAlmostEqual(report['plane'][2], t, places=6)
        self.assertNotIn('keep', plain)
        self.assertNotIn('calm', plain)
        # held exactly near what stands on it, never over the plane carried out
        near = np.hypot(x, z) < 25.0
        self.assertTrue(np.all(plain['hard'][near]))
        self.assertTrue(np.all(plain['w'][near] == 1.0))
        self.assertLessEqual(float(np.abs(plain['target'] - (100.0 + t * z) + 0.02)[near].max()), 1e-9)
        # `roll_way`: the edge may round further in within the way's sector (north: +z) than elsewhere
        rolled, _ = Build.table_of(every, m0, h0, grid, {'roll': 20.0, 'roll_way': 60.0}, [], pads, 'table', way=way)
        north = (np.abs(x) < 5.0) & (z > 30.0) & (z < 50.0)
        south = (np.abs(x) < 5.0) & (z < -30.0) & (z > -50.0)
        self.assertFalse(rolled['hard'][north].any())
        self.assertTrue(rolled['hard'][south].all())
        # `ease`: the hold eased back, 1 near what stands on it and deep in, 0 at the edge; only the near ground hard
        eased, _ = Build.table_of(every, m0, h0, grid, {'roll': 20.0, 'ease': 20.0}, [], pads, 'table')
        self.assertTrue(np.all(eased['keep'][near] == 1.0))
        self.assertEqual(float(grid.sample(eased['keep'], 0.0, 79.0)), 0.0)
        self.assertTrue(np.array_equal(eased['hard'], eased['hard'] & (np.hypot(x, z) < 32.0)))
        # `calm`: the kind's ridges none on the table and beside it, whole further out
        calm, _ = Build.table_of(every, m0, h0, grid, {'calm': 40.0}, [], pads, 'table')
        self.assertEqual(float(calm['calm'][75, 75]), 1.0)
        self.assertEqual(float(grid.sample(calm['calm'], 0.0, 125.0)), 0.0)
        self.assertEqual(float(grid.sample(calm['calm'], 0.0, 90.0)), 1.0)

    def test_ribs_above_the_original_never_cut_a_cliff_back_from_its_foot(self):
        grid = F.Grid(-120, -120, 2.0, 121, 121)
        x, z = grid.xz()
        # a cone of 70 degrees, steeper than the caps
        h0, m0 = cone(grid, 220.0, 80.0)
        params = {'drops_per_node': 0.0, 'scree_rounds': 10, 'peak_radius': 0.0, 'outline_inset': 2.0, 'spur_width': 0.0,
                  'ridge_amp': 0.0, 'ridge2_amp': 0.0, 'swell_amp': 0.0, 'rough_amp': 0.0, 'cliff_cap': 55.0,
                  'cliff_slope': 50.0, 'mass_sigma': 4.0, 'foot': 4.0}
        ribs = {'amp': 0.0, 'depth': 0.0}
        cut, _, _ = M.synthesise(h0, m0, grid, 'steep cone', {**params, 'ribs': ribs})
        kept, _, _ = M.synthesise(h0, m0, grid, 'steep cone', {**params, 'ribs': {**ribs, 'above_original': 2.0}})
        self.assertGreater(float(kept.max()), float(cut.max()) + 40.0)
        self.assertTrue(np.all(kept >= cut - 1e-9))

    def test_a_mesh_follows_its_fine_ground_to_its_own_tolerance(self):
        # (a group's mesh `way_tolerance`: the way's ground as the `fine` ground, followed first)
        grid = F.Grid(-60, -60, 1.0, 121, 121)
        x, z = grid.xz()
        h = 20.0 + 3.0 * np.sin(x / 4.0) * np.cos(z / 5.0)
        mask = (np.abs(x) < 55) & (np.abs(z) < 55)
        way = M.way_sector(grid, {'centre': [0.0, 0.0], 'from': 330.0, 'to': 30.0, 'fall': 3.0}) > 0.5
        report = {}
        Mesh.triangulate(h, mask, grid, 4.0, 1.0, 1500, report=report, fine=way & mask, fine_tolerance=0.2,
                         fine_separation=2.0)
        self.assertLessEqual(report['fine_worst_error_m'], 0.2)
        self.assertGreater(report['worst_error_m'], 0.2)


class TerraceCraterTests(unittest.TestCase):
    """gra1scn1's TL1GRAVA (lane gra1): a group's `terrace` (a level table behind a bedded wall, `build.terrace_input`,
    `terrace_of`) and `crater_top` (a crater cut in a summit, `build.crater_top_input`, `crater_top_of`)."""

    @staticmethod
    def plateau():
        # a plateau at 30 m, its south and east sides a 10 m step of 75 degrees onto an apron of 12 degrees, its north
        # side a ramp of 18 degrees to the floor; a square of 40 m in its middle 20 m higher
        grid = F.Grid(-200, -200, 1.0, 401, 401)
        x, z = grid.xz()
        m0 = (np.abs(x) < 190.0) & (np.abs(z) < 190.0)
        out = np.maximum(np.maximum(x - 100.0, -100.0 - z), 0.0)
        step = np.clip(out * np.tan(np.radians(75.0)), 0.0, 10.0)
        apron = np.maximum(20.0 - np.maximum(out - 10.0 / np.tan(np.radians(75.0)), 0.0) * np.tan(np.radians(12.0)), 0.0)
        h0 = np.where(out > 0.0, np.where(step < 10.0, 30.0 - step, apron), 30.0)
        ramp = np.maximum(30.0 - np.maximum(z - 100.0, 0.0) * np.tan(np.radians(18.0)), 0.0)
        h0 = np.where(z > 100.0, np.minimum(h0, ramp), h0)
        h0 = np.where((np.abs(x + 20.0) < 20.0) & (np.abs(z) < 20.0), 50.0, h0)
        return grid, x, z, np.where(m0, h0, 0.0), m0

    def test_a_terrace_holds_its_table_level_stands_its_wall_and_eases_into_the_ramp(self):
        grid, x, z, h0, m0 = self.plateau()
        h_in, parts = Build.terrace_input(h0, m0, grid, {})
        self.assertAlmostEqual(parts['level'], 30.0, places=2)
        # the body sunk near the walls only: the table behind the south wall read 10 m lower, the north (ramp) not
        self.assertAlmostEqual(float(h_in[100, 200]), 20.0, places=6)
        self.assertEqual(float(h_in[290, 200]), 30.0)
        # (and the step's faces down to the wall's foot; the ground under the foot as it was)
        low = h0 <= 20.0
        self.assertTrue(np.array_equal(h_in[low], h0[low]))
        self.assertLessEqual(float(h_in[(np.abs(x) < 50.0) & (z < -100.0) & (z > -103.0)].max()), 20.0 + 1e-9)
        # a kind's ground: what it read, roughened by 1.5 m everywhere
        rough = np.where(m0, h_in + 1.5 * np.sin(x / 7.0) * np.cos(z / 9.0), 0.0)
        pads = [np.array([[0.0, -50.0], [10.0, -50.0]])]
        points = [np.array([[60.0, -110.0]])]
        out, m_out, report = Build.terrace_of(rough, m0, grid, parts, 'a test terrace', pads, points)
        # the table exactly level round what stands on it
        near = (np.abs(x - 5.0) < 15.0) & (np.abs(z + 50.0) < 10.0)
        self.assertLess(float(np.abs(out[near] - 30.0).max()), 1e-9)
        self.assertLess(report['still_off_level_most_m'], 1e-9)
        # a wall along the south: from the table at 30 m down 8 m or more within 25 m, faces past 60 degrees
        s = F.slope_degrees(out, grid.cell)
        for xi in (-150.0, -60.0, 20.0):
            col = (np.abs(x - xi) < 0.5) & (z < -92.0) & (z > -117.0)
            self.assertGreater(float(out[col].max() - out[col].min()), 8.0)
            self.assertGreater(float(s[col].max()), 60.0)
        # the ramp on the north side keeps no wall: nothing past 35 degrees on it
        ramp = (np.abs(x) < 60.0) & (z > 102.0) & (z < 150.0)
        self.assertLess(float(s[ramp].max()), 35.0)
        # the raised square on the body is the kind's ground, never under the table's level
        self.assertTrue(np.all(out[(np.abs(x + 20.0) < 15.0) & (np.abs(z) < 15.0)] >= 30.0))
        self.assertTrue(np.array_equal(out[~m0], rough[~m0]))
        self.assertNotIn('ramp', report)
        self.assertNotIn('points', report)
        # with `ramp` and `points` named: the way up the original's (blurred), the marker's ground the original's
        steep_kind = np.where(m0, h_in + 4.0 * np.sin(x / 5.0) * np.cos(z / 6.0), 0.0)
        _, parts2 = Build.terrace_input(h0, m0, grid, {'ramp': {'relief': 0.0}, 'points': {}, 'foot': {}})
        # (a second marker on the apron, 50 m off the wall)
        points2 = [np.array([[60.0, -110.0], [-150.0, -160.0]])]
        out2, m_out2, report2 = Build.terrace_of(steep_kind, m0, grid, parts2, 'a test terrace', pads, points2)
        self.assertGreater(report2['ramp']['ramp_m2'], 0.0)
        mid_ramp = (np.abs(x) < 60.0) & (z > 110.0) & (z < 150.0)
        # (within a metre: the ramp runs off this footprint's border 2.6 m up, and rises from it at `foot_slope`)
        self.assertLess(float(np.abs(out2 - h0)[mid_ramp].max()), 1.0)
        s2 = F.slope_degrees(out2, grid.cell)
        self.assertLess(float(s2[mid_ramp].max()), 20.0)
        # the wall's foot on the original's apron: nowhere in front of the south wall lower than it, less a little
        apron = (np.abs(x + 60.0) < 30.0) & (z < -105.0) & (z > -112.0)
        self.assertGreater(float((out2 - h0)[apron].min()), -0.6)
        self.assertLess(float((steep_kind - h0)[apron].min()), -2.0)
        self.assertGreater(report2['foot_raised_most_m'], 2.0)
        # the marker 7 m off the wall's foot: the original's ground (and its wall) kept round it; the one on the open
        # apron: its height, and nothing past the slope within 12 m
        near_wall, open_apron = report2['points']
        self.assertTrue(near_wall['original_kept'])
        self.assertFalse(open_apron['original_kept'])
        r = np.hypot(x - 60.0, z + 110.0)
        np.testing.assert_allclose(out2[r <= 6.0], h0[r <= 6.0], atol=1e-9)
        for row in (near_wall, open_apron):
            self.assertLess(abs(row['after_m'] - row['original_m']), 0.05)
        r2 = np.hypot(x + 150.0, z + 160.0)
        self.assertLess(float(s2[r2 < 12.0].max()), 19.5)
        # a kind's outline drawn 8 m in: the way's own ground runs out again to 2 m inside the original's edge
        m_in = F.distance_inside(m0, grid.cell) > 8.0
        out3, m_out3, report3 = Build.terrace_of(np.where(m_in, steep_kind, 0.0), m_in, grid, parts2, 'a test terrace',
                                                 pads, points2)
        self.assertTrue(np.all(m_out3 >= m_in))
        self.assertGreater(report3['ramp']['outline_grown_m2'], 0.0)
        grown = m_out3 & ~m_in
        self.assertTrue(grown[(np.abs(x) < 50.0) & (z > 183.0) & (z < 188.0)].all())
        # (the ramp's gentle ground runs on round the north-east corner onto the east apron, within its reach of
        # the table's edge; none of it as far as the south)
        self.assertFalse(grown[z < -50.0].any())
        self.assertTrue(np.all(out3[~m_out3] == 0.0))

    def test_a_crater_top_cuts_a_floor_and_a_crest_in_a_summit(self):
        grid = F.Grid(-150, -150, 1.0, 301, 301)
        x, z = grid.xz()
        r = np.hypot(x, z)
        # a cone to 100 m with a square pit 40 m across, 20 m deep
        cone_h = np.maximum(100.0 - np.maximum(r - 40.0, 0.0) * np.tan(np.radians(35.0)), 0.0)
        pit = (np.abs(x) < 20.0) & (np.abs(z) < 20.0)
        h0 = np.where(pit, 80.0, cone_h)
        m0 = h0 > 0.0
        h_in, parts = Build.crater_top_input(h0, m0, grid, {})
        self.assertAlmostEqual(parts['floor'], 80.0, places=6)
        self.assertAlmostEqual(parts['crest'], 100.0, places=6)
        self.assertGreater(float(h_in[pit].min()), 95.0)
        # the kind's cone: the filled top, rounded
        kind = np.where(m0, F.blur(h_in, 3.0), 0.0)
        out, report = Build.crater_top_of(kind, m0, grid, parts, 'a test crater')
        self.assertLess(abs(float(out[r < 0.5 * parts['floor_radius']].min()) - 80.0), 2.0)
        self.assertLess(abs(report['crest_m'] - 100.0), 3.0)
        self.assertGreater(float(out.max()), 97.0)
        # the inner wall steep, nothing far outside the crater changed
        s = F.slope_degrees(out, grid.cell)
        wall = (r > parts['floor_radius'] * 1.2) & (r < parts['crest_radius'] * 0.85)
        self.assertGreater(float(np.median(s[wall])), 40.0)
        far = r > parts['crest_radius'] + 80.0
        np.testing.assert_array_equal(out[far], kind[far])
        # a fill named to the crest and on outward as a cone: the shoulders over the original stand on it
        h_cone, parts3 = Build.crater_top_input(h0, m0, grid, {'fill': 100.0, 'fill_slope': 30.0})
        band = m0 & (np.abs(r - parts3['crest_radius'] - 20.0) < 1.0)
        self.assertTrue(np.all(h_cone[band] >= 100.0 - (r[band] - parts3['crest_radius']) * np.tan(np.radians(30.0)) - 1e-9))
        self.assertTrue(np.all(h_cone >= h0))
        self.assertTrue(np.array_equal(h_cone[r > parts3['crest_radius'] + 200.0], h0[r > parts3['crest_radius'] + 200.0]))
        self.assertIsNone(parts3['keep'])
        # (with `fill_reach` it runs no further than that past the crest)
        h_near, parts5 = Build.crater_top_input(h0, m0, grid, {'fill': 100.0, 'fill_slope': 20.0, 'fill_reach': 15.0})
        beyond = r > parts5['crest_radius'] + 20.0
        self.assertTrue(np.array_equal(h_near[beyond], h0[beyond]))
        self.assertGreater(float((h_near - h0)[m0 & (np.abs(r - parts5['crest_radius'] - 12.0) < 1.0)].max()), 0.0)
        # a hold named: the kind keeps its (blurred) input round the crest, none of it far off
        h_held, parts4 = Build.crater_top_input(h0, m0, grid, {'hold': {'reach': 5.0, 'fall': 20.0, 'blur': 3.0}})
        keep = parts4['keep']
        self.assertTrue(np.all(keep[m0 & (r <= parts4['crest_radius'] + 5.0)] == 1.0))
        self.assertTrue(np.all(keep[r >= parts4['crest_radius'] + 25.0] == 0.0))
        self.assertTrue(np.array_equal(h_held[r >= parts4['crest_radius'] + 25.0], h_in[r >= parts4['crest_radius'] + 25.0]))

    def test_a_crater_cone_puts_back_the_originals_flank_and_crest(self):
        # (lane cone, gra1scn1's second take) a cone of 42 degrees from a level crest at 100 m, 40 m out, with a
        # pit 66 m across (its square floor 40 m, its walls 60 degrees) and 20 m deep; the kind left a dome over it (a
        # 30 degree cone, its top rounded)
        grid = F.Grid(-200, -200, 1.0, 401, 401)
        x, z = grid.xz()
        r = np.hypot(x, z)
        m0 = r < 190.0
        h0 = np.maximum(100.0 - np.maximum(r - 40.0, 0.0) * np.tan(np.radians(42.0)), 0.0)
        wall = 80.0 + np.maximum(np.maximum(np.abs(x), np.abs(z)) - 20.0, 0.0) * np.tan(np.radians(60.0))
        h0 = np.where(m0, np.minimum(h0, wall), 0.0)
        _, parts = Build.crater_top_input(h0, m0, grid, {})
        dome = np.minimum(F.blur(np.maximum(97.0 - r * np.tan(np.radians(30.0)), 0.0), 6.0), 97.0)
        dome = np.where(m0, np.maximum(dome + 0.8 * np.sin(x / 6.0) * np.cos(z / 7.0), 0.0), 0.0)
        spec = {'above': 20.0, 'fall': 20.0, 'crater': {'crest_radius': 30.0, 'floor_radius': 18.0, 'radius_wander': 0.0}}
        out, cut, report = Build.crater_cone_of(dome, m0, h0, m0, grid, parts, spec, 'a test cone')
        # the flank is the original's: 42 degrees, not the dome's 30, and within a metre or so of its heights
        s = F.slope_degrees(out, grid.cell)
        flank = m0 & (r > 70.0) & (r < 100.0)
        self.assertGreater(float(np.median(s[flank])), 39.0)
        self.assertLess(float(np.median(s[flank])), 45.0)
        self.assertLess(float(np.median(np.abs(out - h0)[flank])), 1.5)
        # the crest kept within half a metre of the original's 100 m; the crater cut with the cut's own radii, the
        # kind's input (the group's own radii) as it was
        self.assertLess(abs(report['crest_smoothed_m'][1] - 100.0), 0.5)
        self.assertEqual((cut['crest_radius'], cut['floor_radius']), (30.0, 18.0))
        self.assertNotEqual(parts['crest_radius'], 30.0)
        cut_h, _ = Build.crater_top_of(out, m0, grid, cut, 'a test cone')
        self.assertLess(abs(float(cut_h[r < 10.0].min()) - 80.0), 2.0)
        self.assertLess(abs(float(cut_h.max()) - 100.0), 1.0)
        # outside the cone and its fall the kind's ground untouched (the original under 20 m lies past r 129)
        far = r > 150.0
        np.testing.assert_array_equal(out[far], dome[far])
        # the kind's detail laid on, and none of it with relief 0
        _, _, report0 = Build.crater_cone_of(dome, m0, h0, m0, grid, parts, {**spec, 'relief': 0.0}, 'a test cone')
        self.assertEqual(report0['detail_most_m'], 0.0)
        self.assertGreater(report['detail_most_m'], 0.1)


class SeatTests(unittest.TestCase):
    """iva3scn1 and iva5scn1's TL1IVAME (lane iva-form): a dead-level plateau walled to the floor, hills standing on
    it (`build.seat_input`, `seat_of`), its rim held inside the plateau and plain near what it holds (`mesa`'s
    `rim_inside`, `rim_bias`, `calm`; `build.under_calm_of`, `floor_calm_of`), a held ramp's foot (`hold_floor`'s
    `foot_slope`)."""

    @staticmethod
    def mesa():
        grid = F.Grid(-300, -300, 2.0, 301, 301)
        x, z = grid.xz()
        edge = np.maximum(np.abs(x), np.abs(z))
        m0 = edge < 280.0
        # a plateau at 60 m out to 220 m, a wall of 45 degrees to the outline at 280; a cone 30 m over it, 80 m round
        body = np.where(edge <= 220.0, 60.0, 60.0 * (280.0 - edge) / 60.0)
        hill = np.maximum(30.0 * (1.0 - np.hypot(x - 40.0, z) / 80.0), 0.0)
        h0 = np.where(m0, body + np.where(edge <= 220.0, hill, 0.0), 0.0)
        return grid, x, z, h0, m0, edge

    def test_a_hill_is_made_on_the_level_and_set_on_it(self):
        from terrain_synth import mesa as Mesa
        grid, x, z, h0, m0, edge = self.mesa()
        h_in, body, parts = Build.seat_input(h0, m0, grid, {})
        self.assertAlmostEqual(parts['level'], 60.0, places=6)
        self.assertEqual(len(parts['hills']), 1)
        self.assertTrue(np.all(h_in[body] == 60.0))
        params = {'drops_per_node': 0.0, 'scree_rounds': 10, 'plateau_relief': 0.0}
        h, m1, report = Mesa.synthesise(h_in, m0, grid, 'a test seat', params, plateau=body)
        inner = edge < 190.0
        np.testing.assert_allclose(h[inner], 60.0, atol=1e-9)
        recipe = {'mountain': {'standard': {'drops_per_node': 0.0, 'scree_rounds': 10, 'foot': 15.0}}}
        # a spawn on the hill's side, 20 m from its top: the original's ground kept round it
        points = [np.array([[60.0, 0.0]])]
        out, rep = Build.seat_of(h, m1, grid, parts, recipe, 'a test seat', points)
        self.assertEqual(len(rep['hills']), 1)
        self.assertEqual(rep['hills'][0]['points_kept'], 1)
        r = np.hypot(x - 40.0, z)
        # the hill on the plateau: its top near the original's 90 m, its foot the level, nothing outside its piece
        self.assertGreater(float(out.max()), 60.0 + 0.85 * 30.0)
        self.assertLess(float(out.max()), 90.5)
        np.testing.assert_array_equal(out[r > 80.0], h[r > 80.0])
        self.assertTrue(np.all(out >= h))
        self.assertLess(abs(float(grid.sample(out, 60.0, 0.0)) - float(grid.sample(h0, 60.0, 0.0))), 0.05)
        # `make` false: the plateau alone
        _, _, parts0 = Build.seat_input(h0, m0, grid, {'make': False})
        out0, rep0 = Build.seat_of(h, m1, grid, parts0, recipe, 'a test seat', points)
        self.assertIs(out0, h)
        self.assertFalse(rep0['made'])

    def test_a_seated_hill_row_may_hold_its_level_top(self):
        # (lane iva-f: iva3scn1's F hills 1 and 4, level-topped hills on TL1IVAMF's plateau; `build.seat_held_top`)
        from terrain_synth import mesa as Mesa
        grid, x, z, _, m0, edge = self.mesa()
        r = np.hypot(x - 40.0, z)
        # a table 40 m over the plateau: a level cap 50 m round at 100 m, faces of 45 degrees out to 90 m
        table = np.clip(90.0 - r, 0.0, 40.0)
        h0 = np.where(m0, np.where(edge <= 220.0, 60.0 + table, 60.0 * (280.0 - edge) / 60.0), 0.0)
        cap = r <= 50.0
        h_in, body, _ = Build.seat_input(h0, m0, grid, {})
        h, m1, _ = Mesa.synthesise(h_in, m0, grid, 'a test seat', {'drops_per_node': 0.0, 'scree_rounds': 10,
                                                                    'plateau_relief': 0.0}, plateau=body)
        recipe = {'mountain': {'standard': {'drops_per_node': 0.0, 'scree_rounds': 10, 'foot': 15.0}}}

        def seated(hills):
            _, _, parts = Build.seat_input(h0, m0, grid, {'hills': hills})
            return Build.seat_of(h, m1, grid, parts, recipe, 'a test seat', [])

        plain, _ = seated([])
        # the kind alone rounds the table: almost none of its cap is left at 100 m
        self.assertLess(float((np.abs(plain - 100.0) <= 0.5)[cap].mean()), 0.1)
        # a row without `hold_above`: the same bytes as no row
        same, rep = seated([{'at': [40.0, 0.0], 'style': 'standard'}])
        np.testing.assert_array_equal(same, plain)
        self.assertNotIn('held_top', rep['hills'][0])
        # a row holding its top (measured over the level: 0.998 of 40 m): the cap level at the original's 100 m
        held, rep = seated([{'at': [40.0, 0.0], 'hold_above': 0.998, 'hold_fall': 8.0}])
        self.assertGreaterEqual(float((np.abs(held - 100.0) <= 0.5)[cap].mean()), 0.9)
        self.assertLess(float(held.max()), 100.0 + 1e-6)
        self.assertGreaterEqual(rep['hills'][0]['held_top']['within_half_metre_m2'],
                                0.9 * rep['hills'][0]['held_top']['original_m2'])
        # off the hill's piece nothing moves
        np.testing.assert_array_equal(held[r > 95.0], plain[r > 95.0])
        # with the companions and the kind's `held_capped` (iva1's table mountains): nothing over the cap, the rim
        # rounding down into the faces
        capped, _ = seated([{'at': [40.0, 0.0], 'hold_above': 0.998, 'hold_inset': 6.0, 'hold_wander': 3.0,
                             'hold_fall': 8.0, 'params': {'held_capped': True}}])
        self.assertLess(float(capped.max()), 100.0 + 1e-6)
        self.assertGreaterEqual(float((np.abs(capped - 100.0) <= 0.5)[r <= 30.0].mean()), 0.99)

    def test_a_held_tops_way_up_and_a_crack_closed(self):
        # (lane iva-f: `seat_held_top`'s `hold_way`, F hill 4's top walked to at 15.5 degrees; `seat_closed`, the crack
        # of TL1IVAMF's road approach)
        from terrain_synth import mesa as Mesa
        grid, x, z, _, m0, edge = self.mesa()
        r = np.hypot(x - 40.0, z)
        # the table of the test above with a ramp of 21.8 degrees from its cap east down to the plateau, 24 m wide
        ramp = np.where((np.abs(z) < 12.0) & (x > 40.0), np.clip(40.0 * (190.0 - x) / 100.0, 0.0, 40.0), 0.0)
        h0 = np.where(m0, np.where(edge <= 220.0, 60.0 + np.maximum(np.clip(90.0 - r, 0.0, 40.0), ramp),
                                   60.0 * (280.0 - edge) / 60.0), 0.0)
        cap = r <= 50.0
        h_in, body, _ = Build.seat_input(h0, m0, grid, {})
        h, m1, _ = Mesa.synthesise(h_in, m0, grid, 'a test seat', {'drops_per_node': 0.0, 'scree_rounds': 10,
                                                                    'plateau_relief': 0.0}, plateau=body)
        recipe = {'mountain': {'standard': {'drops_per_node': 0.0, 'scree_rounds': 10, 'foot': 15.0}}}

        def walked(row):
            _, _, parts = Build.seat_input(h0, m0, grid, {'hills': [row]})
            out, _ = Build.seat_of(h, m1, grid, parts, recipe, 'a test seat', [])
            s, on = F.slope_degrees(out, grid.cell), out > 60.5
            return out, bool((F.reach((s < 30.0) & on, on) & cap).any())

        row = {'at': [40.0, 0.0], 'hold_above': 0.998, 'hold_fall': 8.0}
        out, up = walked(row)
        self.assertFalse(up)
        out2, up2 = walked({**row, 'hold_way': 8.0, 'hold_way_slope': 30.0})
        self.assertTrue(up2)
        line = (np.abs(z) < 2.0) & (x > 100.0) & (x < 185.0)
        np.testing.assert_allclose(out2[line], h0[line], atol=1e-6)
        np.testing.assert_array_equal(out2[cap], out[cap])
        # a crack 2 m wide across the plateau: closed at the level by `close`, a hole of the footprint without it
        crack = (np.abs(x + 150.0) < 1.0) & (np.abs(z - 100.0) < 9.0)
        m0c = m0 & ~crack
        _, body_c, parts_c = Build.seat_input(h0, m0c, grid, {'close': 100.0})
        self.assertTrue(np.array_equal(parts_c['closed'], crack))
        self.assertTrue(bool(body_c[crack].all()))
        self.assertIsNone(Build.seat_input(h0, m0c, grid, {})[2]['closed'])
        self.assertIsNone(Build.seat_input(h0, m0c, grid, {'close': 10.0})[2]['closed'])

    def test_the_rim_stays_inside_the_plateau_and_is_plain_where_calm(self):
        from terrain_synth import mesa as Mesa
        grid, x, z, h0, m0, edge = self.mesa()
        h_in, body, _ = Build.seat_input(h0, m0, grid, {})
        params = {'drops_per_node': 0.0, 'scree_rounds': 10, 'plateau_relief': 0.0}
        level_outside = lambda h: int(((np.abs(h - 60.0) < 0.05) & (edge > 226.0)).sum())
        h, _, _ = Mesa.synthesise(h_in, m0, grid, 'a test seat', params, plateau=body)
        self.assertGreater(level_outside(h), 0)
        held = {**params, 'rim_inside': True, 'rim_bias': 6.0}
        h2, _, _ = Mesa.synthesise(h_in, m0, grid, 'a test seat', held, plateau=body)
        self.assertEqual(level_outside(h2), 0)
        # calm over the east side: the rim there on the plateau's edge (x 220) all along, flute- and wander-free
        pads = np.stack([np.full(41, 230.0), np.linspace(-200.0, 200.0, 41)], axis=1)
        calm = Build.under_calm_of(pads, grid, {'calm': 30.0, 'calm_fall': 10.0})
        self.assertEqual(float(calm[(np.abs(x - 220.0) < 1.0) & (np.abs(z) < 150.0)].min()), 1.0)
        h3, _, _ = Mesa.synthesise(h_in, m0, grid, 'a test seat', held, plateau=body, calm=calm)
        for zi in (-120.0, -40.0, 30.0, 110.0):
            row = (np.abs(z - zi) < 0.5) & (x > 150.0) & (x < 260.0)
            rim = float(x[row & (np.abs(h3 - 60.0) < 0.05)].max())
            self.assertGreater(rim, 214.0)
            self.assertLessEqual(rim, 220.0)
        # without `calm` and the two parameters the kind is as it was
        h4, _, _ = Mesa.synthesise(h_in, m0, grid, 'a test seat', params, plateau=body, calm=None)
        np.testing.assert_array_equal(h4, h)

    def test_a_held_ramps_foot_rises_from_the_outline_and_its_rim_is_calm(self):
        grid, x, z, h0, m0, trench = TrenchedTablelandTests.table()
        spec = {'below': 99.0, 'slope': 30.0, 'sigma': 4.0, 'fall': 8.0, 'spill': 8.0}
        # the kind's outline 6 m inside the original's: the trench's original stands 1.2 to 2 m up there
        m1 = F.distance_inside(m0, grid.cell) > 6.0
        kind = np.where(m1, h0, 0.0)
        out, _ = Build.hold_floor_of(kind, m1, h0, m0, grid.cell, spec)
        out2, _ = Build.hold_floor_of(kind, m1, h0, m0, grid.cell, {**spec, 'foot_slope': 24.0})
        s, s2 = F.slope_degrees(np.where(m1, out, 0.0), grid.cell), F.slope_degrees(np.where(m1, out2, 0.0), grid.cell)
        foot = (np.abs(x) < 20.0) & (z > 170.0) & (z < 184.0) & m1
        self.assertGreater(float(s[foot].max()), 24.5)
        self.assertLess(float(s2[foot].max()), 24.5)
        # higher up the trench it is held as before
        up = (np.abs(x) < 20.0) & (z > 0.0) & (z < 120.0)
        np.testing.assert_array_equal(out2[up], out[up])
        # the rim calm: 1 on the trench and within `calm` of it, nothing far off
        calm = Build.floor_calm_of(h0, m0, grid, {**spec, 'calm': 10.0, 'calm_fall': 10.0})
        self.assertTrue(np.all(calm[trench & (np.abs(x) < 26.0)] == 1.0))
        self.assertTrue(np.all(calm[np.abs(x) > 80.0] == 0.0))


class CliffTests(unittest.TestCase):
    """The mesa kind's rim wall as a cliff in courses (iva3scn1 and iva5scn1's TL1IVAME and TL1IVAMF, lane
    iva-final): `face_ease` (`mesa.eased_face`, a straight face eased at its ends) and `wall_fit` with its
    companions (`mesa.wall_fitted`, `wall_fit_reach`: the wall's slope fitted to the original's run node by node,
    benches of one width, the run beside a ramp measured to the ramp). Off unless a recipe names them."""

    @staticmethod
    def mesa():
        # a plateau at 120 m (|x|, |z| up to 200), walled to an outline 60 m out to the west, north and south (63
        # degrees) and 100 m out to the east (50 degrees), a ramp of 35 degrees down the north wall at |x| <= 40
        grid = F.Grid(-280.0, -280.0, 2.0, 321, 351)
        x, z = grid.xz()
        h0 = 120.0 * np.clip(np.minimum.reduce([1.0 - (x - 200.0) / 100.0, 1.0 - (-200.0 - x) / 60.0,
                                                1.0 - (z - 200.0) / 60.0, 1.0 - (-200.0 - z) / 60.0]), 0.0, 1.0)
        ramp = (np.abs(x) <= 40.0) & (z > 200.0)
        h0 = np.where(ramp, np.maximum(h0, 120.0 - (z - 200.0) * np.tan(np.radians(35.0))), h0)
        m0 = ((x > -260.0) & (x < 300.0) & (np.abs(z) < 260.0)) | (ramp & (h0 > 0.0))
        body = (np.abs(x) <= 200.0) & (np.abs(z) <= 200.0)
        return grid, x, z, np.where(m0, h0, 0.0), m0, body

    PARAMS = {'drops_per_node': 0.0, 'scree_rounds': 10, 'plateau_relief': 0.0, 'rim_wander': 0.0, 'flute_amp': 0.0,
              'bed_wander': 0.0, 'rough_amp': 0.0, 'cap_height': 30.0, 'bed_spacing': 30.0, 'wall_slope': 70.0,
              'bench_share': 0.2, 'foot': 6.0, 'foot_wander': 0.0}

    def test_an_eased_face_is_level_on_its_bench_and_straight_between_its_ends(self):
        from terrain_synth import mesa as Mesa
        part = np.linspace(0.0, 1.0, 100001)[:-1]
        f = Mesa.eased_face(part, 0.25, 0.1)
        self.assertTrue(np.all(f[part <= 0.25] == 0.0))
        self.assertTrue(np.all(np.diff(f) >= -1e-12))
        self.assertAlmostEqual(float(f[-1]), 1.0, places=6)
        rate = np.diff(f) / np.diff(part)
        # the face's own steepness, 1 / ((1 - bench) (1 - ease)), held over its middle, continuous at its ends
        np.testing.assert_allclose(rate[(part[1:] > 0.36) & (part[1:] < 0.89)], 1.0 / (0.75 * 0.9), rtol=1e-6)
        self.assertLess(float(np.abs(np.diff(rate)).max()), 1e-3)
        # without `face_ease` the fall is the smootherstep's, byte for byte
        p = dict(Mesa.DEFAULTS)
        e = np.linspace(-5.0, 120.0, 2001)
        np.testing.assert_array_equal(Mesa._fall(e, np.zeros_like(e), p), Mesa._fall(e, np.zeros_like(e), {**p, 'face_ease': None}))
        self.assertFalse(np.array_equal(Mesa._fall(e, np.zeros_like(e), p), Mesa._fall(e, np.zeros_like(e), {**p, 'face_ease': 0.1})))

    def test_a_fitted_wall_reaches_the_floor_at_the_original_foot_and_stands_past_55(self):
        from terrain_synth import mesa as Mesa
        grid, x, z, h0, m0, body = self.mesa()
        cell = grid.cell

        def wall(extra):
            h, m1, _ = Mesa.synthesise(h0, m0, grid, 'a test cliff', {**self.PARAMS, **extra}, plateau=body)
            s = F.slope_degrees(np.where(m1, h, 0.0), cell)
            return h, m1, s

        def inward(h, m1, metres):
            # the height `metres` in from the east outline along z = 0
            j = int(round((0.0 - grid.z0) / cell))
            return float(h[j, np.nonzero(m1[j])[0].max() - int(round(metres / cell))])

        def share(h, m, s, where, steep):
            w = m & (h > 1.0) & (h < 119.0) & where
            return float((w & ((s >= 55.0) if steep else (s < 40.0))).sum()) / max(int(w.sum()), 1)

        plain, m1, s0 = wall({})
        fitted, m1f, s1 = wall({'face_ease': 0.08, 'wall_fit': 4.0, 'wall_fit_bench': 4.0})
        east = (x > 200.0) & (np.abs(z) < 150.0)
        sides = (np.abs(x) > 80.0) & (x < 180.0)
        # no fit: a wall of one slope ends 60 m in from the long east side's outline; a talus of 33 degrees there
        self.assertLess(inward(plain, m1, 40.0), 25.0)
        self.assertGreater(share(plain, m1, s0, east, False), 0.5)
        # fitted: the wall stands on to the outline, the talus gone
        self.assertGreater(inward(fitted, m1f, 40.0), 40.0)
        self.assertLess(share(fitted, m1f, s1, east, False), 0.35)
        # on the 63-degree sides its plan past 55 degrees (of the ground 1 m over the floor to 1 m under the plateau)
        self.assertLess(share(plain, m1, s0, sides, True), 0.5)
        self.assertGreater(share(fitted, m1f, s1, sides, True), 0.65)
        # the plateau stays level and the rim is the original's
        inner = (np.abs(x) < 190.0) & (np.abs(z) < 190.0)
        np.testing.assert_allclose(fitted[inner], 120.0, atol=1e-9)
        # the names off: the same bytes as no name
        same, _, _ = wall({'face_ease': None, 'wall_fit': None})
        np.testing.assert_array_equal(same, plain)

    def test_a_wall_fit_reaches_a_ramp_not_past_it(self):
        from terrain_synth import mesa as Mesa
        grid, x, z, h0, m0, body = self.mesa()
        cell = grid.cell
        m1 = F.distance_inside(m0, cell) > 6.0
        slope0 = F.slope_degrees(h0, cell)
        reach = Mesa.wall_fit_reach(m0, m1, slope0, [body], cell, {})
        plain = F.distance_inside(m1, cell)
        # on the north wall beside the ramp (x 50 m, 10 m out from the rim) the reach is to the ramp's side, 10 m
        # off; with no ramp it would be the outline's 44 m
        k = (int(round((210.0 - grid.z0) / cell)), int(round((50.0 - grid.x0) / cell)))
        self.assertLess(float(reach[k]), 16.0)
        self.assertGreater(float(plain[k]), 40.0)
        # far from the ramp, the outline's own
        k2 = (int(round((210.0 - grid.z0) / cell)), int(round((-150.0 - grid.x0) / cell)))
        self.assertEqual(float(reach[k2]), float(plain[k2]))


class RoadTests(unittest.TestCase):
    """A group's `road` (iva3scn1 and iva5scn1's TL1IVAME and TL1IVAMF, lane iva-road; `road.py`): the original's
    faces of a second image held as the band's planes, their edges kept as the mesh's, the band's faces written in
    a second primitive on the road's own material with the original's mapping."""

    # the road: a level piece at 30 m from x 40 to 70, a descent to 5 m at x 100, 14 m wide (z -7 to 7)
    LEVEL, LOW, A, B, C, HALF = 30.0, 5.0, 40.0, 70.0, 100.0, 7.0

    @classmethod
    def road_height(cls, x):
        return np.where(x <= cls.B, cls.LEVEL, cls.LEVEL + (cls.LOW - cls.LEVEL) * (x - cls.B) / (cls.C - cls.B))

    @classmethod
    def export(cls, folder):
        """BuildScaleTests' hill of 60 m with the road over it in a second primitive of its own image."""
        import json
        import struct
        BuildScaleTests.export(folder, 60.0)
        doc, blob = __import__('terrain_synth.blocks', fromlist=['x']).read_glb(Path(folder) / 'hill.glb')
        corners = []
        for x in (cls.A, cls.B, cls.C):
            for z in (-cls.HALF, cls.HALF):
                corners.append([x, float(cls.road_height(np.array(x))), z])
        c = np.array(corners)
        # each quad two triangles, each triangle its own corners and UVs (as the export writes the road)
        quads = [(0, 2, 3, 1), (2, 4, 5, 3)]
        tris = []
        for a, b, cc, d in quads:
            tris += [(a, b, cc), (a, cc, d)]
        rp = np.concatenate([c[list(t)] for t in tris]) * 100.0
        along = np.concatenate([[0.0], np.cumsum(np.hypot(np.diff(c[::2, 0]), np.diff(c[::2, 1])))])
        uv = []
        for t in tris:
            for k in t:
                uv.append([along[k // 2] / 16.0 + 0.25, 21.46 + 0.19 * (c[k, 2] + cls.HALF) / (2 * cls.HALF)])
        rp, ruv = rp.astype('<f4'), np.array(uv, dtype='<f4')
        ri = np.arange(len(rp), dtype='<u4')
        base = len(blob)
        extra = rp.tobytes() + ruv.tobytes() + ri.tobytes()
        n = len(doc['bufferViews'])
        doc['bufferViews'] += [{'buffer': 0, 'byteOffset': base, 'byteLength': rp.nbytes},
                               {'buffer': 0, 'byteOffset': base + rp.nbytes, 'byteLength': ruv.nbytes},
                               {'buffer': 0, 'byteOffset': base + rp.nbytes + ruv.nbytes, 'byteLength': ri.nbytes}]
        m = len(doc['accessors'])
        doc['accessors'] += [{'bufferView': n, 'componentType': 5126, 'count': len(rp), 'type': 'VEC3'},
                             {'bufferView': n + 1, 'componentType': 5126, 'count': len(ruv), 'type': 'VEC2'},
                             {'bufferView': n + 2, 'componentType': 5125, 'count': ri.size, 'type': 'SCALAR'}]
        doc['materials'].append({'name': 'r', 'extras': {'pixel_key': 'ef' * 32, 'surface_word': 7, 'cel': 'ROADTEST'}})
        doc['meshes'][0]['primitives'].append({'attributes': {'POSITION': m, 'TEXCOORD_0': m + 1}, 'indices': m + 2,
                                               'material': 1})
        blob = bytes(blob) + extra
        doc['buffers'][0]['byteLength'] = len(blob)
        text = json.dumps(doc).encode()
        text += b' ' * ((4 - len(text) % 4) % 4)
        glb = (struct.pack('<4sII', b'glTF', 2, 28 + len(text) + len(blob)) + struct.pack('<I4s', len(text), b'JSON')
               + text + struct.pack('<I4s', len(blob), b'BIN\x00') + blob)
        (Path(folder) / 'hill.glb').write_bytes(glb)
        return np.array([c[list(t)] for t in tris]), np.array(uv).reshape(-1, 3, 2)

    def build(self, root, road):
        """The hill built by BuildScaleTests' harness with the export above (`road`: the group's option)."""
        import shutil
        made = BuildScaleTests.export

        def export(folder, height):
            BuildScaleTests.export = made
            try:
                self.export(folder)
            finally:
                BuildScaleTests.export = export
        BuildScaleTests.export = export
        try:
            return BuildScaleTests.build(root, 60.0, None, group={'road': road} if road else None,
                                         mesh={'max_points': 4000})
        finally:
            BuildScaleTests.export = made
            shutil.rmtree(Path(root) / 'export', ignore_errors=True)

    def test_creases_and_the_band_edge_are_kept_and_a_quads_diagonal_is_not(self):
        from terrain_synth import road as Road
        tris = np.array([[[0, 0, 0], [10, 0, 0], [10, 0, 4]], [[0, 0, 0], [10, 0, 4], [0, 0, 4]],
                         [[10, 0, 0], [20, -5, 0], [20, -5, 4]], [[10, 0, 0], [20, -5, 4], [10, 0, 4]]], dtype=float)
        edges = Road.edges_of(tris)
        keep = Road.creases(tris, edges)
        kept = {tuple(np.round(e[:, :2].ravel(), 3)) for e in edges[keep]}
        # the two diagonals go; the crease at x 10 and the six edges of the outline stay
        self.assertEqual(len(edges), 9)
        self.assertEqual(int(keep.sum()), 7)
        self.assertIn((10.0, 0.0, 10.0, 4.0), kept)
        self.assertNotIn((0.0, 0.0, 10.0, 4.0), kept)

    def test_the_band_is_held_to_its_planes_in_a_second_primitive_mapped_as_the_original(self):
        import hashlib
        import tempfile
        from terrain_synth import blocks as Blocks
        with tempfile.TemporaryDirectory() as tmp:
            row, _, _, doc = self.build(Path(tmp) / 'road', {'image': 'ROADTEST', 'shoulder': 6.0})
            folder = Path(tmp) / 'road' / 'out' / 'packages' / row['packages'][0]['package']
            gdoc, blob = Blocks.read_glb(folder / 'model.glb')
            prims = gdoc['meshes'][0]['primitives']
            self.assertEqual([p['material'] for p in prims], [0, 1])
            self.assertEqual([m['extras']['image'] for m in gdoc['materials']], ['TEST', 'ROADTEST'])
            faces = []
            for p in prims:
                pos = Blocks.accessor(gdoc, blob, p['attributes']['POSITION']).astype(np.float64) / 100.0
                uv = Blocks.accessor(gdoc, blob, p['attributes']['TEXCOORD_0']).astype(np.float64)
                ix = Blocks.accessor(gdoc, blob, p['indices']).reshape(-1, 3)
                faces.append((pos[ix], uv[ix]))
            (ground, _), (road, road_uv) = faces
            self.assertGreater(len(road), 20)
            self.assertEqual(doc['road']['triangles'], len(road))
            # every road corner on the original's plane (to the centimetre the corners are rounded to)
            corners = road.reshape(-1, 3)
            self.assertLess(float(np.abs(corners[:, 1] - self.road_height(corners[:, 0])).max()), 0.006)
            # no face straddles the band: the road's middles in it, the ground's out of it
            mid = road.mean(axis=1)
            self.assertTrue(np.all((np.abs(mid[:, 2]) < self.HALF) & (mid[:, 0] > self.A) & (mid[:, 0] < self.C)))
            gm = ground.mean(axis=1)
            self.assertFalse(np.any((np.abs(gm[:, 2]) < self.HALF - 0.01) & (gm[:, 0] > self.A + 0.01) & (gm[:, 0] < self.C - 0.01)))
            # the crease at x 70 is a line of the mesh: no road face has corners on both sides of it
            self.assertFalse(np.any((road[:, :, 0].min(axis=1) < self.B - 0.01) & (road[:, :, 0].max(axis=1) > self.B + 0.01)))
            # the original's mapping: u 16 m a repeat along, v the thin slice across
            u_along = (road_uv[:, 1, 0] - road_uv[:, 0, 0]) / np.where(np.abs(road[:, 1, 0] - road[:, 0, 0]) > 0.5, road[:, 1, 0] - road[:, 0, 0], np.nan)
            level = np.isfinite(u_along) & (road[:, :, 0].max(axis=1) <= self.B + 0.01)
            np.testing.assert_allclose(u_along[level], 1.0 / 16.0, rtol=1e-3)
            self.assertTrue(np.all((road_uv[:, :, 1] > 21.46 - 1e-3) & (road_uv[:, :, 1] < 21.65 + 1e-3)))
            # the collision's hash is every triangle's, the ground's then the road's
            allpos = np.concatenate([ground, road]) * 100.0
            self.assertEqual(doc['collision']['relief_rule_on_w5']['positions_sha256'],
                             hashlib.sha256(allpos.astype('<f4').tobytes()).hexdigest())
            self.assertEqual(doc['triangles'], len(ground) + len(road))
            self.assertEqual(set(doc['materials']), {'cd' * 16, 'ef' * 32})
            # the UV pass keeps the road's mapping (world_uv_unwrap.py's `uv_kept`)
            self.assertEqual(doc['uv_kept'], ['ef' * 32])
            self.assertEqual(row['report']['road']['faces_a_sheet'], {'TESTHILL': 4})

    def test_a_road_charted_by_the_pass_is_not_kept_and_its_mesh_is_the_same(self):
        # (lane iva-final: the road's `uv` word; `pass` leaves the road to the UV pass's own chart, the carve's)
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            spec = {'image': 'ROADTEST', 'shoulder': 6.0}
            kept, _, _, doc_kept = self.build(Path(tmp) / 'kept', {**spec, 'uv': 'kept'})
            charted, _, _, doc_pass = self.build(Path(tmp) / 'pass', {**spec, 'uv': 'pass'})
            self.assertEqual(doc_kept['uv_kept'], ['ef' * 32])
            self.assertNotIn('uv_kept', doc_pass)
            self.assertIn("UV pass's own chart", doc_pass['road']['mapping'])
            glb = [(Path(tmp) / d / 'out' / 'packages' / r['packages'][0]['package'] / 'model.glb').read_bytes()
                   for d, r in (('kept', kept), ('pass', charted))]
            self.assertEqual(glb[0], glb[1])
            with self.assertRaises(ValueError):
                self.build(Path(tmp) / 'bad', {**spec, 'uv': 'both'})
            # `inside` (lane iva-final): the band's footprint added no nearer the original's edge than that; one
            # metres (the default one cell); nearer adds at least as much, deeper less
            near, _, _, _ = self.build(Path(tmp) / 'near', {**spec, 'inside': 1.0e-9})
            deep, _, _, _ = self.build(Path(tmp) / 'deep', {**spec, 'inside': 12.0})
            self.assertGreaterEqual(near['report']['road']['footprint_added_m2'], kept['report']['road']['footprint_added_m2'])
            self.assertLess(deep['report']['road']['footprint_added_m2'], kept['report']['road']['footprint_added_m2'])

    def test_off_unless_named_a_sheet_of_two_images_is_refused(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(ValueError):
                self.build(Path(tmp) / 'plain', None)


class RoadCurveTests(unittest.TestCase):
    """A road's `curve` (`road_curve.py`, off unless a group's road names it; the owner's "a bit curvier",
    checklist 6): the bend filleted, the edges wandering where the ground is level and held near a cap and off level
    ground, the lines the mesh keeps, and the UV that measures the road (s / 16, d / 16)."""

    def test_a_bend_is_rounded_the_edges_wander_where_level_and_the_uv_measures_the_road(self):
        from terrain_synth import road as Road
        from terrain_synth import road_curve as RC
        # an L of two legs 20 m wide on level ground at 10 m: x 0..400 (z -10..10), then z 10..400 (x 380..400);
        # its ends (caps) at x 0 and at z 400; a ramp of off-level ground beside the first leg's start (x < 60)
        quads = [((0, -10), (380, -10), (380, 10), (0, 10)), ((380, -10), (400, -10), (400, 10), (380, 10)),
                 ((380, 10), (400, 10), (400, 400), (380, 400))]
        tris = []
        for a, b, c, d in quads:
            for t in ((a, b, c), (a, c, d)):
                tris.append([[x, 10.0, z] for x, z in t])
        tris = np.array(tris, dtype=np.float64)
        edges = Road.edges_of(tris)
        band = {'tris': tris, 'edges': edges[Road.creases(tris, edges)], 'image': 'ROADTEST', 'per_sheet': {}}
        grid = F.Grid.around((-50.0, -50.0), (450.0, 450.0), 1.0, 0.0)
        x, z = grid.xz()
        h = np.where(x < 60.0, 10.0 + 0.2 * (60.0 - x), 10.0)
        spec = {'open': [[0.0, 0.0], [390.0, 400.0]], 'bends': [{'at': [390.0, 0.0], 'inner': 30.0, 'outer': 50.0}],
                'amplitude': 2.0, 'wavelengths': [120.0, 190.0], 'hold': 20.0, 'ease': 20.0}
        made = RC.make(band, spec, h, grid, ['TEST'])
        loop = made['curve']['loops'][0]
        inside = RC.inside(np.array([[398.0, -8.0], [378.0, 12.0], [200.0, 0.0], [200.0, 30.0]]), [loop])
        # the outer corner cut off, the inner corner taken in, the middle of a leg the road's, beside it not
        self.assertEqual(inside.tolist(), [False, True, True, False])
        # the edges wander by at most the amplitude, and not at all near the first cap (off-level ground) or a cap
        near_leg = (loop[:, 0] > 100.0) & (loop[:, 0] < 330.0)
        off = np.abs(np.abs(loop[near_leg, 1]) - 10.0)
        self.assertLessEqual(off.max(), 2.0 + 1e-9)
        self.assertGreater(off.max(), 1.0)
        held = loop[:, 0] < 79.0
        self.assertTrue(np.allclose(np.abs(loop[held & (np.abs(loop[:, 1]) < 11.0) & (loop[:, 0] > 1.0), 1]), 10.0))
        # the UV: d 0 on the edges, the half width on the ridge of a held stretch, s growing along the road
        uv, d = RC.chart(np.array([[50.0, -10.0], [50.0, 0.0], [50.0, 10.0], [390.0, 300.0]]), made['curve'])
        self.assertTrue(np.allclose(d[:3], [0.0, 10.0, 0.0], atol=1e-6))
        self.assertTrue(np.allclose(uv[:3, 1], d[:3] / 16.0))
        self.assertGreater(abs(uv[3, 0] - uv[1, 0]), 500.0 / 16.0)
        # the ridge and both sides are lines the mesh keeps (each edge as it is: no step cuts it), at the road's height
        kept = made['kept']
        self.assertTrue(np.isinf(kept['steps']).all())
        self.assertTrue(np.allclose(kept['edges'][:, :, 2], 10.0))
        ridge = made['curve']['ridge'][0]
        mid = (kept['edges'][:, 0, :2] + kept['edges'][:, 1, :2]) / 2.0
        on_ridge = RC._seg_distance(mid, ridge[:-1], ridge[1:])[0] < 1e-6
        self.assertGreater(int(on_ridge.sum()), 50)
        # the sheet's outline cutting the road 2 m in from the first leg's south side (wr8-roadgeo2: the floor's tail
        # drawn in from the original's edge): the ridge on the crest of the road as drawn there, else where it was
        box = [np.array([[-45.0, -8.0], [445.0, -8.0], [445.0, 445.0], [-45.0, 445.0]])]
        cut = RC.make(band, spec, h, grid, ['TEST'], outline=box)['curve']['ridge'][0]
        held_leg = (cut[:, 0] > 20.0) & (cut[:, 0] < 70.0)
        self.assertTrue(np.allclose(cut[held_leg, 1], 1.0, atol=0.01))
        self.assertTrue(np.allclose(ridge[(ridge[:, 0] > 20.0) & (ridge[:, 0] < 70.0), 1], 0.0, atol=0.01))
        far_leg = cut[:, 1] > 60.0
        self.assertTrue(np.allclose(cut[far_leg], ridge[ridge[:, 1] > 60.0]))
        # the mesh (`mesh.triangulate`'s `base`, wr8-roadgeo2): first without the curve, short of its budget, then
        # over that one's nodes with the curve's lines, new nodes only near the lines: away from them the same
        # triangles (TL1IVAMF's bridge-end wall: the budget's last round, moved by the road's points, left a
        # structure's ground 0.38 m proud), and near them the ground followed to the tolerance
        hill = h + np.where((z > 120.0) & (x < 300.0), 6.0 * np.sin(x / 23.0) * np.cos(z / 17.0) + 6.0, 0.0)
        mask = (x > -40.0) & (x < 440.0) & (z > -40.0) & (z < 440.0)
        first = {'_nodes': None}
        p1, h1, t1 = Mesh.triangulate(hill, mask, grid, 6.0, 0.1, 1500, report=first,
                                     kept={'edges': band['edges'], 'step': 1.0})
        self.assertGreaterEqual(first['points'], 1500)
        lines = np.concatenate([band['edges'][:, :, :2], kept['edges'][:, :, :2]])
        q = np.concatenate([np.linspace(a, b, 2 + int(np.hypot(*(b - a)) / 0.25)) for a, b in lines])
        marks = np.zeros(mask.shape, dtype=bool)
        marks[np.round((q[:, 1] - grid.z0) / grid.cell).astype(int), np.round((q[:, 0] - grid.x0) / grid.cell).astype(int)] = True
        second = {}
        p2, h2, t2 = Mesh.triangulate(hill, mask, grid, 6.0, 0.1, 1500, report=second, kept=kept,
                                      base={'nodes': first['_nodes'], 'near': ndimage.distance_transform_edt(~marks) <= 12.0,
                                            'pts': p1, 'simplices': t1, 'error': first['_error']})
        self.assertGreater(second['base_nodes_dropped'], 0)
        self.assertLessEqual(second['worst_error_m'], 0.1)
        # every node of the first pass's 20 m or more from the lines is the second's, and the hill's surface (78 m
        # and more from them) the same to the micrometre on a half-metre grid (`mesh.stitched`: a fresh
        # triangulation of the same nodes turned squares' diagonals there, 1.38 m)
        from matplotlib.tri import LinearTriInterpolator, Triangulation
        far1 = RC._seg_distance(p1, lines[:, 0], lines[:, 1])[0] > 20.0
        have = {tuple(v) for v in np.round(p2, 6).tolist()}
        self.assertTrue(all(tuple(v) in have for v in np.round(p1[far1], 6).tolist()))
        self.assertGreater(int(far1.sum()), 1000)
        gq = np.stack(np.meshgrid(np.arange(-30.0, 300.0, 0.5), np.arange(120.0, 430.0, 0.5)), axis=-1).reshape(-1, 2)
        gq = gq[(gq[:, 1] > 60.0) & (gq[:, 0] < 330.0)]
        one = np.ma.filled(LinearTriInterpolator(Triangulation(p1[:, 0], p1[:, 1], t1), h1)(gq[:, 0], gq[:, 1]), np.nan)
        two = np.ma.filled(LinearTriInterpolator(Triangulation(p2[:, 0], p2[:, 1], t2), h2)(gq[:, 0], gq[:, 1]), np.nan)
        ok = np.isfinite(one) & np.isfinite(two)
        self.assertGreater(int(ok.sum()), 100000)
        self.assertLess(float(np.abs(one - two)[ok].max()), 1e-6)
        # the places kept as flown (wr8-roadgeo3: `road_curve.as_flown`; the bridge-end walls 2.6 m off the flown
        # where new nodes and the curve's own points along an unmoved edge re-meshed them): within 40 m of the first
        # cap no new node, the first pass's points along the road's lines, the rows at the first pass's surface;
        # the ground there the first's to the micrometre, the rows on the first's surface, the cap's far side as before
        keep = made['keep']
        self.assertTrue(keep[int(round((0.0 - grid.z0) / grid.cell)), int(round((30.0 - grid.x0) / grid.cell))])
        self.assertFalse(keep[int(round((0.0 - grid.z0) / grid.cell)), int(round((60.0 - grid.x0) / grid.cell))])
        surface = LinearTriInterpolator(Triangulation(p1[:, 0], p1[:, 1], t1), h1)
        flown, rep = RC.as_flown(kept, {'edges': band['edges'], 'step': 1.0}, keep, grid, surface)
        self.assertGreater(rep['gave_way'], 10)
        self.assertGreater(rep['first_pieces'], 10)
        third = {}
        p3, h3, t3 = Mesh.triangulate(hill, mask, grid, 6.0, 0.1, 1500, report=third, kept=flown,
                                      base={'nodes': first['_nodes'], 'pts': p1, 'simplices': t1, 'error': first['_error'],
                                            'near': (ndimage.distance_transform_edt(~marks) <= 12.0) & ~keep})
        gk = np.stack(np.meshgrid(np.arange(-35.0, 25.0, 0.25), np.arange(-25.0, 25.0, 0.25)), axis=-1).reshape(-1, 2)
        gk = gk[(np.hypot(gk[:, 0], gk[:, 1]) < 30.0) & (np.abs(gk[:, 1]) > 11.0) & (gk[:, 0] > -38.0)]
        one = np.ma.filled(surface(gk[:, 0], gk[:, 1]), np.nan)
        three = np.ma.filled(LinearTriInterpolator(Triangulation(p3[:, 0], p3[:, 1], t3), h3)(gk[:, 0], gk[:, 1]), np.nan)
        ok = np.isfinite(one) & np.isfinite(three)
        self.assertGreater(int(ok.sum()), 5000)
        self.assertLess(float(np.abs(one - three)[ok].max()), 1e-6)
        rows_in = keep[np.clip(np.round((flown['edges'][:, 0, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1),
                       np.clip(np.round((flown['edges'][:, 0, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)]
        at = np.ma.filled(surface(flown['edges'][rows_in, 0, 0], flown['edges'][rows_in, 0, 1]), np.nan)
        self.assertLess(float(np.nanmax(np.abs(at - flown['edges'][rows_in, 0, 2]))), 1e-9)
        # the road's end is no side: faces cut 3 m short of a cap (the sheet's outline, as TL1IVAMF's floor end) keep
        # their two sides as sides, the cut not (d the distance to the side edges only)
        faces = np.array([[[0.0, -10.0], [97.0, -10.0], [97.0, 10.0]], [[0.0, -10.0], [97.0, 10.0], [0.0, 10.0]]])
        drawn = RC.drawn_sides(faces, np.array([[[100.0, -10.0], [100.0, 10.0]], [[-30.0, -10.0], [-30.0, 10.0]]]))
        self.assertEqual(sorted(np.round(drawn.mean(axis=1), 1).tolist()), [[0.0, 0.0], [48.5, -10.0], [48.5, 10.0]])


class RoadFillTests(unittest.TestCase):
    """A road's `fill`: the thin gap between two road strips (the original's crack) is road, and nothing else."""

    def test_the_gap_between_two_road_strips_is_road_and_a_sliver_beside_the_road_is_not(self):
        from terrain_synth import road as Road
        # two road quads 10 m by 10 m on level ground with a 0.69 m gap between them, x -10..-0.345 and 0.345..10
        gap = 0.345

        def quad(x0, x1):
            a, b, c, d = [x0, 5.0, -5.0], [x1, 5.0, -5.0], [x1, 5.0, 5.0], [x0, 5.0, 5.0]
            return [[a, b, c], [a, c, d]]
        tris = np.array(quad(-10.0, -gap) + quad(gap, 10.0))
        uvs = np.zeros((4, 3, 2))
        uvs[:, :, 0] = tris[:, :, 0] / 16.0
        uvs[:, :, 1] = tris[:, :, 2] / 16.0
        # the mesh: the two strips' triangles, the gap's two triangles, a sliver outside the road along its edge
        # (two corners on the road's edge, the third off it) and a fat triangle off the road
        pts = np.array([[-10.0, -5.0], [-gap, -5.0], [-gap, 5.0], [-10.0, 5.0],
                        [gap, -5.0], [10.0, -5.0], [10.0, 5.0], [gap, 5.0],
                        [-10.0, 5.2], [-10.0, 9.0], [20.0, 20.0], [20.0, 30.0], [30.0, 20.0]])
        pos = np.stack([pts[:, 0], np.full(len(pts), 5.0), pts[:, 1]], axis=1) * 100.0
        mesh = np.array([[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7],
                         [1, 4, 7], [1, 7, 2],
                         [3, 2, 8], [10, 11, 12]])
        ground, road, uv = Road.split(pos, mesh, tris, uvs)
        self.assertEqual(sorted(road.tolist()), [0, 1, 2, 3])
        ground, road, uv = Road.split(pos, mesh, tris, uvs, fill=1.0)
        self.assertEqual(sorted(road.tolist()), [0, 1, 2, 3, 4, 5])
        self.assertEqual(sorted(ground.tolist()), [6, 7])
        # the gap's corners are mapped by the road's UVs, a plane through them: u follows x
        gap_uv = uv[[k for k, r in enumerate(road) if r in (4, 5)]]
        self.assertTrue(np.allclose(gap_uv[:, :, 0], pts[mesh[[4, 5]]][:, :, 0] / 16.0, atol=1e-6))
        # a gap with road on one side only (the right piece ends at z -3): its triangle is no road
        half = np.array(quad(-10.0, -gap) + [[[gap, 5.0, -5.0], [10.0, 5.0, -5.0], [10.0, 5.0, -3.0]],
                                             [[gap, 5.0, -5.0], [10.0, 5.0, -3.0], [gap, 5.0, -3.0]]])
        pts2 = np.array([[-10.0, -5.0], [-gap, -5.0], [-gap, 5.0], [-10.0, 5.0], [gap, -5.0], [10.0, -5.0], [10.0, -3.0],
                         [gap, -3.0]])
        pos2 = np.stack([pts2[:, 0], np.full(len(pts2), 5.0), pts2[:, 1]], axis=1) * 100.0
        mesh2 = np.array([[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7], [1, 4, 7], [1, 7, 2]])
        self.assertEqual(sorted(Road.split(pos2, mesh2, half, uvs, fill=1.0)[1].tolist()), [0, 1, 2, 3, 4])
        # a gap wider than `fill` is left alone
        self.assertEqual(sorted(Road.split(pos, mesh, tris, uvs, fill=0.5)[1].tolist()), [0, 1, 2, 3])


    def test_a_road_vertex_on_level_road_faces_takes_their_normal_whatever_the_ground_beside_it_does(self):
        # (the road primitive's own faces judge its own corners: a bridge's end on the rim, the field's normal lit
        # toward the cliff, is on level road faces)
        from unittest import mock
        from terrain_synth import package as Package
        from terrain_synth import road as Road
        a, b, c, d = [0.0, 5.0, 0.0], [10.0, 5.0, 0.0], [10.0, 5.0, 10.0], [0.0, 5.0, 10.0]
        tris = np.array([[a, b, c], [a, c, d]])
        uvs = np.zeros((2, 3, 2))
        pts = np.array([[0, 0], [10, 0], [10, 10], [0, 10], [0, -10]], dtype=float)
        pos = np.stack([pts[:, 0], [5.0, 5.0, 5.0, 5.0, 0.0], pts[:, 1]], axis=1) * 100.0
        mesh = np.array([[0, 1, 2], [0, 2, 3], [0, 4, 1]])      # the third face (the ground's, a drop) is no road
        lit = np.tile([-0.93, 0.36, 0.0], (5, 1))
        with mock.patch.object(Road, 'faces_of', return_value=(tris, uvs, {'pixel_key': 'ab' * 32, 'surface_word': 1})):
            ground, (rp, rn, ru, rt, mat, report) = Package.road_primitive(None, 'X', pos, lit, mesh, 'ROAD')
            self.assertTrue(np.all(rn == lit[0]))
            ground, (rp, rn, ru, rt, mat, report) = Package.road_primitive(None, 'X', pos, lit, mesh, 'ROAD', None, (15.0, 20.0, 10.0))
        self.assertEqual(len(rp), 4)
        self.assertTrue(np.allclose(rn, [0.0, 1.0, 0.0]))
        self.assertEqual(report['flat_normals_taken'], 4)
        self.assertEqual(ground.tolist(), [[0, 4, 1]])


class TurnedMesaTests(unittest.TestCase):
    """buz1scn1's mesa (lane buz): five sheets each turned 301 degrees whose offsets fall off the whole centimetre
    (`build.offsets_turned`, a recipe's `offsets: 'turned'`), and a mesa whose level top and trenches the kind cannot
    keep, laid back over it where held (`build.held_kept`, a group's `hold_kept`)."""

    @staticmethod
    def facts(turn=301.0):
        a = np.radians(turn)
        m = np.array([[np.cos(a), np.sin(a)], [-np.sin(a), np.cos(a)]])
        place = {'A': [{'m': m, 't': np.array([-129.99, -967.90])}],
                 'B': [{'m': m, 't': np.array([812.90, -401.36])}]}
        return {'s': {'place': place}}, m

    def test_turned_offsets_are_measured_not_rounded(self):
        facts, m = self.facts()
        with self.assertRaises(ValueError):
            Build.offsets_of(['A', 'B'], facts, ['s'], None)
        offs = Build.offsets_turned(['A', 'B'], facts, ['s'])
        np.testing.assert_allclose(offs[0], 0.0, atol=1e-12)
        np.testing.assert_allclose(offs[1], np.linalg.inv(m) @ np.array([942.89, 566.54]), atol=1e-9)
        # a member turned against the first is refused, as offsets_of refuses it
        other, _ = self.facts(300.0)
        facts['s']['place']['B'] = other['s']['place']['B']
        with self.assertRaises(ValueError):
            Build.offsets_turned(['A', 'B'], facts, ['s'])

    def test_held_ground_is_laid_back_by_its_weight(self):
        h = np.full((3, 4), 50.0)
        h0 = np.array([[100.0, 100.0, 90.21, 0.0]] * 3)
        m0 = np.ones((3, 4), dtype=bool)
        m1 = m0.copy()
        m1[:, 3] = False
        keep = np.array([[1.0, 0.5, 1.0, 1.0]] * 3)
        out, report = Build.held_kept(h, h0, m0, m1, keep)
        np.testing.assert_array_equal(out[:, 0], 100.0)
        np.testing.assert_allclose(out[:, 1], 75.0)
        np.testing.assert_array_equal(out[:, 2], 90.21)
        # outside the new outline the kind's ground stands
        np.testing.assert_array_equal(out[:, 3], 50.0)
        self.assertEqual(report['held_whole_nodes'], 6)


class StandOnTests(unittest.TestCase):
    """spa's four ice crags (lane spa): a sheet whose floor is another sheet's level top, not a scene's plane
    (`build.stand_on_of`, a group's `stand_on`), and a massif's level benches held (`build.benches_held`, a
    group's `hold_benches`)."""

    @staticmethod
    def crag(low=202.87):
        # two triangles: a foot on the level and a top 36 m over it
        return np.array([[[0.0, low, 0.0], [10.0, low, 0.0], [0.0, low + 36.0, 10.0]],
                         [[10.0, low, 0.0], [10.0, low + 36.0, 10.0], [0.0, low + 36.0, 10.0]]])

    def test_the_floor_is_the_level_and_no_skirt(self):
        # spa3's plane 95.11 m, spa1's and spa2's -1794.89 m in the model frame: no skirt 1,890 m down
        self.assertEqual(Build.stand_on_of(202.87, self.crag(), [95.11, -1794.89, -1794.89]), (202.87, 202.87, 0.0))

    def test_refused_off_the_level_or_under_a_plane(self):
        with self.assertRaises(ValueError):
            Build.stand_on_of(202.87, self.crag(low=203.0), [95.11])
        with self.assertRaises(ValueError):
            Build.stand_on_of(202.87, self.crag(), [210.0])

    def test_benches_held_at_their_levels_alone(self):
        grid = F.Grid.around((0.0, 0.0), (100.0, 100.0), 1.0, 0.0)
        x, z = grid.xz()
        # a level bench at 59 m (x < 40), a slope from it, a level bench at 70.5 m (x > 70), nothing else level
        h0 = np.where(x < 40, 59.0, np.where(x > 70, 70.5, 59.0 + (x - 40) * 11.5 / 30))
        m0 = np.ones_like(h0, dtype=bool)
        w, report = Build.benches_held(h0, m0, grid, {'levels': [59.0, 70.5], 'fall': 4.0})
        self.assertTrue((w[x < 38] == 1.0).all() and (w[x > 72] == 1.0).all())
        self.assertTrue((w[(x > 50) & (x < 60)] == 0.0).all())
        self.assertGreater(report['59.00'], 3000.0)
        # off unless named: no level, nothing held
        w0, _ = Build.benches_held(h0, m0, grid, {})
        self.assertEqual(float(w0.max()), 0.0)

    def test_foot_normals_ease_the_foot_alone(self):
        # a face leaning 60 degrees: corners on the floor, 1 m, 2 m (half of 4 m), 4 m and 30 m up
        lean = np.array([np.sin(np.radians(60.0)), np.cos(np.radians(60.0)), 0.0])
        heights = np.array([0.0, 1.0, 2.0, 4.0, 30.0])
        nrm = np.tile(lean, (5, 1))
        out, eased = Mesh.foot_normals(nrm, heights, 4.0)
        self.assertEqual(eased, 2)
        self.assertTrue(np.allclose(out[0], [0.0, 1.0, 0.0]))
        tilt = np.degrees(np.arccos(out[:, 1]))
        self.assertTrue(0.0 < tilt[1] < tilt[2] < 60.0)
        self.assertTrue(np.allclose(out[2], (np.array([0.0, 1.0, 0.0]) + lean) / np.linalg.norm([0.0, 1.0, 0.0] + lean)))
        self.assertTrue(np.all(out[3:] == nrm[3:]))
        self.assertTrue(np.allclose(np.linalg.norm(out, axis=1), 1.0))
        with self.assertRaises(ValueError):
            Mesh.foot_normals(nrm, heights, 0.0)


if __name__ == '__main__':
    unittest.main()
