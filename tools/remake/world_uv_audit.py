"""Independently reload and audit a Build-WorldUV manifest; no Blender needed."""
import argparse
import hashlib
import json
from pathlib import Path
import numpy as np
import world_uv_unwrap as uv


def audit(entry):
    source = Path(entry['source'])
    output = Path(entry.get('consolidated_package', entry['package']))
    a, ab = uv.read_glb(source/'model.glb')
    b, bb = uv.read_glb(output/'model.glb')
    assert hashlib.sha256((output/'model.glb').read_bytes()).hexdigest() == entry['glb_sha256']
    assert a['nodes'] == b['nodes'] and a['materials'] == b['materials']
    assert uv.collision_digest(a, ab) == uv.collision_digest(b, bb) == entry['collision_digest_after']
    total, kept = 0, 0
    sheet = json.loads((source/'remake.json').read_text())['role'] == 'terrain-sheet'
    for am, bm in zip(a['meshes'], b['meshes']):
        assert len(am['primitives']) == len(bm['primitives'])
        for ap, bp in zip(am['primitives'], bm['primitives']):
            ai = uv.array(a, ab, ap['indices']).reshape(-1, 3)
            bi = uv.array(b, bb, bp['indices']).reshape(-1, 3)
            p = uv.array(a, ab, ap['attributes']['POSITION'])[ai]
            q = uv.array(b, bb, bp['attributes']['POSITION'])[bi]
            assert p.tobytes() == q.tobytes()
            for name, accessor in ap['attributes'].items():
                if name != 'TEXCOORD_0':
                    assert uv.array(a, ab, accessor)[ai].tobytes() == uv.array(b, bb, bp['attributes'][name])[bi].tobytes()
            old = uv.array(a, ab, ap['attributes']['TEXCOORD_0'])[ai]
            new = uv.array(b, bb, bp['attributes']['TEXCOORD_0'])[bi]
            assert np.isfinite(new).all()
            if not sheet:
                pm = p.astype(float)*0.01
                _, ratio, collapsed = uv.metrics(pm, old)
                area = np.linalg.norm(np.cross(pm[:, 1]-pm[:, 0], pm[:, 2]-pm[:, 0]), axis=1)/2
                preserve = ~collapsed & ((ratio <= 20) | (area >= 1))
                assert old[preserve].tobytes() == new[preserve].tobytes(), 'meaningful facade moved'
                kept += int(preserve.sum())
            total += len(ai)
    return {'poly': entry['poly'], 'triangles': total, 'preserved_facade_triangles': kept,
            'positions_normals_bindings_transforms_bit_exact': True,
            'collision_digest': entry['collision_digest_after']}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('manifest', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    assert not args.output.exists()
    report = [audit(e) for e in json.loads(args.manifest.read_text(encoding='utf-8-sig'))]
    args.output.write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(f"world_uv_audit: {len(report)} packages, all checked; "
          f"{sum(e['preserved_facade_triangles'] for e in report)} facade triangles bit-exact")


if __name__ == '__main__':
    main()
