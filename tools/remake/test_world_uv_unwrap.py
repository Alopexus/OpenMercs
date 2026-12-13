"""Focused regression checks for W3u's geometry-preserving UV writer."""
import copy
from pathlib import Path
import tempfile
import unittest

import numpy as np
import world_uv_unwrap as uv


class UVPassTests(unittest.TestCase):
    def fixture(self):
        doc = {'asset': {'version': '2.0'}, 'buffers': [{}], 'bufferViews': [],
               'accessors': [], 'nodes': [{'mesh': 0, 'extras': {'block_index': 0}}],
               'meshes': [{'primitives': []}]}
        blob = bytearray()
        p = uv.append_array(doc, blob, [[0, 0, 0], [100, 0, 0], [0, 100, 0], [100, 100, 0]], 'VEC3')
        t = uv.append_array(doc, blob, [[0, 0], [1, 0], [0, 1], [1, 1]], 'VEC2')
        i = uv.append_array(doc, blob, [[0], [1], [2], [1], [3], [2]], 'SCALAR', 5123)
        prim = {'attributes': {'POSITION': p, 'TEXCOORD_0': t}, 'indices': i}
        doc['meshes'][0]['primitives'].append(prim)
        return doc, blob, prim

    def test_seam_duplicates_preserve_ordered_collision_and_survive_glb(self):
        doc, blob, prim = self.fixture()
        digest = uv.collision_digest(doc, blob)
        corners = uv.triangles(doc, blob)[0][1].tobytes()
        changed = np.array([[[0, 0], [1, 0], [0, 1]], [[4, 0], [5, 0], [4, 1]]], '<f4')
        uv.rewrite_primitive(doc, blob, prim, changed)
        self.assertEqual(len(uv.array(doc, blob, prim['attributes']['POSITION'])), 6)
        self.assertEqual(digest, uv.collision_digest(doc, blob))
        self.assertEqual(corners, uv.triangles(doc, blob)[0][1].tobytes())
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)/'model.glb'
            uv.write_glb(path, doc, blob)
            loaded, data = uv.read_glb(path)
            self.assertEqual(digest, uv.collision_digest(loaded, data))

    def test_digest_detects_winding_and_a_position_bit(self):
        doc, blob, prim = self.fixture()
        digest = uv.collision_digest(doc, blob)
        indices = uv.array(doc, blob, prim['indices'])
        indices[[0, 1]] = indices[[1, 0]]
        prim['indices'] = uv.append_array(doc, blob, indices, 'SCALAR', 5125)
        self.assertNotEqual(digest, uv.collision_digest(doc, blob))
        doc, blob, prim = self.fixture()
        p = uv.array(doc, blob, prim['attributes']['POSITION'])
        p[1, 0] = np.nextafter(p[1, 0], np.float32(101))
        prim['attributes']['POSITION'] = uv.append_array(doc, blob, p, 'VEC3')
        self.assertNotEqual(digest, uv.collision_digest(doc, blob))

    def test_structure_facade_is_bit_exact_and_collapsed_reveal_gets_area(self):
        doc, blob, prim = self.fixture()
        p = uv.array(doc, blob, prim['attributes']['POSITION'])
        indices = uv.array(doc, blob, prim['indices']).reshape(-1, 3)
        tex = uv.array(doc, blob, prim['attributes']['TEXCOORD_0'])
        repaired, count = uv.repair_structure(p, indices, tex)
        self.assertEqual(count, 0)
        self.assertEqual(repaired.tobytes(), tex[indices].tobytes())
        tex[:] = 0
        repaired, count = uv.repair_structure(p, indices, tex)
        self.assertEqual(count, 2)
        stats, _, _ = uv.metrics(p[indices].astype(float)*0.01, repaired)
        self.assertEqual(stats['collapsed'], 0)
        self.assertAlmostEqual(stats['anisotropy_p95'], 1)

    def test_repair_never_collapses_a_previously_valid_sliver(self):
        for thickness in [1e-3, 1e-5, 1e-7, 1e-9]:
            p = np.array([[0, 0, 0], [100, 0, 0], [100, thickness, 0]], '<f4')
            ix = np.array([[0, 1, 2]])
            tex = np.array([[0, 0], [1, 0], [1, 0.001]], '<f4')
            before, _, _ = uv.metrics(p[ix].astype(float)*0.01, tex[ix])
            repaired, _ = uv.repair_structure(p, ix, tex)
            after, _, _ = uv.metrics(p[ix].astype(float)*0.01, repaired)
            self.assertLessEqual(after['collapsed'], before['collapsed'])
    def test_metric_reports_known_stretch(self):
        p = np.array([[[0, 0, 0], [1, 0, 0], [0, 1, 0]]], float)
        q = np.array([[[0, 0], [4, 0], [0, 1]]], float)
        stats, _, _ = uv.metrics(p, q)
        self.assertAlmostEqual(stats['anisotropy_p95'], 4)
        self.assertAlmostEqual(stats['metres_per_tile_p50'], 0.5)


if __name__ == '__main__':
    unittest.main()
