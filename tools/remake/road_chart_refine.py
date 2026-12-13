"""road_chart_refine.py SRC DST [--tol M] [--rounds N] [--whole-cm] [--leave POLY:X,Z,R ...]: the road's edge chart
made right between its rows, the surface not moved (lane wr9-roadedge, 2026-12-09).

A new corner made this way lies off the whole centimetre (a half to a thirty-second of one), which
`terrain_synth.package` refuses of the corners it writes; `--whole-cm` keeps every corner on it (`whole_cm_cut`),
which mends the level floor (the road's end) but not a ramp's foot, whose tilted triangles have no whole-centimetre
point on their edges. `--leave`: places left as they are (the bridge's ends).

The road's UV on the edge's chart (`along-edge-16m`, `terrain_synth.road_curve.chart`) is right at every vertex: v * 16
is the distance to the nearest side there. Between the vertices the drawing interpolates it linearly, and where a
triangle is large and the distance bends inside it (a ramp's foot, where wr8-roadgeo3 left the rows out to keep the
flown surface: 25 m triangles from a side to the ridge; the last metres before the floor's cap), the chart is out by up
to 2.3 m. This tool splits such triangles **in their own planes**: an edge is cut at its exact middle, and both
triangles that share it (the road's, and the ground's across the road's outline) each become two. A middle is taken
only where it is exact in the package's float32 centimetres (all three coordinates), so every new corner lies exactly
on the edge it cuts and the surface is the same set of points; an edge the middle of which is not exact is not cut.
The sheet's own outline (an edge one triangle of the welded sheet uses: a seam with a neighbour) is never cut, nor an
edge one of whose triangles is not a plain pair (no T-junction can arise).

A new corner takes: its position, the exact middle; its normal, the mean of the edge's two (not normalised: the drawn
normal field along the edge and inside the halves is the one drawn before); its UV, the mean of the two (the ground's
chart, and the road's u, the metres along: the image drawn on each half is the one drawn before), but the road's v,
the true distance to the nearest side over 16 (the sides as the chart drew them: the road's own outline edges off the
sheet's outline whose two corners both lie at v = 0). A road corner whose u * 16 would lie within `END_GUARD` metres of
the road's least or greatest u * 16 is not made (`sheet_surface::road_ends_of` takes the mean of the corners within a
metre of each end: the ends stay where they are). Only road triangles all of whose corners already agree with the true
distance (within 5 mm) are refined, so a place where the chart's sides and these differ (the bridge's cap corner) is
left as it is.

Writes DST/packages/<package>/model.glb and remake.json (`triangles`, the road's `triangles` and `vertices`, the
collision's `triangles` and `positions_sha256` brought up to date, and `road_chart_refine`: what was done); no
sidecar (run `build_sheet_lods.py` on DST/packages after). Deterministic: the same SRC, the same bytes."""
import argparse
import hashlib
import json
import struct
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from terrain_synth.road_curve import _seg_distance  # noqa: E402

END_GUARD = 1.01
AGREE = 0.005
CT = {5126: np.float32, 5125: np.uint32, 5123: np.uint16}
NC = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3}


def read_glb(path):
    b = Path(path).read_bytes()
    ln = struct.unpack('<I', b[12:16])[0]
    doc = json.loads(b[20:20 + ln])
    blob = b[20 + ln + 8:]

    def acc(i):
        a = doc['accessors'][i]
        v = doc['bufferViews'][a['bufferView']]
        return np.frombuffer(blob, dtype=CT[a['componentType']], count=a['count'] * NC[a['type']],
                             offset=v.get('byteOffset', 0) + a.get('byteOffset', 0)).reshape(a['count'], NC[a['type']])
    prims = []
    for p in doc['meshes'][0]['primitives']:
        prims.append({'pos': acc(p['attributes']['POSITION']).copy(), 'nrm': acc(p['attributes']['NORMAL']).copy(),
                      'uv': acc(p['attributes']['TEXCOORD_0']).copy(),
                      'idx': acc(p['indices']).reshape(-1, 3).astype(np.int64)})
    return doc, prims


def _pad(raw, fill=b'\x00'):
    return raw + fill * (-len(raw) % 4)


def write_glb(path, doc, prims):
    """`doc` with its accessors and buffer views replaced by the primitives' own, in package.py's order."""
    views, accessors, blob = [], [], b''
    for k, p in enumerate(prims):
        arrays = (np.ascontiguousarray(p['pos'], dtype='<f4'), np.ascontiguousarray(p['nrm'], dtype='<f4'),
                  np.ascontiguousarray(p['uv'], dtype='<f4'), np.ascontiguousarray(p['idx'], dtype='<u4').reshape(-1))
        for data, target in zip(arrays, (34962, 34962, 34962, 34963)):
            raw = data.tobytes()
            views.append({'buffer': 0, 'byteOffset': len(blob), 'byteLength': len(raw), 'target': target})
            blob += _pad(raw)
        pos = arrays[0]
        base = 4 * k
        accessors += [
            {'bufferView': base, 'componentType': 5126, 'count': len(pos), 'type': 'VEC3',
             'min': [float(v) for v in pos.min(0)], 'max': [float(v) for v in pos.max(0)]},
            {'bufferView': base + 1, 'componentType': 5126, 'count': len(pos), 'type': 'VEC3'},
            {'bufferView': base + 2, 'componentType': 5126, 'count': len(pos), 'type': 'VEC2'},
            {'bufferView': base + 3, 'componentType': 5125, 'count': len(arrays[3]), 'type': 'SCALAR'}]
        prim = doc['meshes'][0]['primitives'][k]
        prim['attributes'] = {'POSITION': base, 'NORMAL': base + 1, 'TEXCOORD_0': base + 2}
        prim['indices'] = base + 3
    doc['accessors'], doc['bufferViews'], doc['buffers'] = accessors, views, [{'byteLength': len(blob)}]
    text = _pad(json.dumps(doc, separators=(',', ':')).encode('utf-8'), b' ')
    total = 12 + 8 + len(text) + 8 + len(blob)
    Path(path).write_bytes(struct.pack('<4sII', b'glTF', 2, total) + struct.pack('<I4s', len(text), b'JSON') + text
                           + struct.pack('<I4s', len(blob), b'BIN\x00') + blob)


class Sheet:
    """The two primitives as lists, welded by their float32 positions' bits for the edges' pairs."""

    def __init__(self, prims):
        self.pos = [list(map(tuple, p['pos'].astype(np.float64))) for p in prims]
        self.nrm = [list(map(tuple, p['nrm'].astype(np.float64))) for p in prims]
        self.uv = [list(map(tuple, p['uv'].astype(np.float64))) for p in prims]
        self.tris = {}
        self.edges = {}
        n = 0
        for k, p in enumerate(prims):
            for t in p['idx'].tolist():
                self.tris[n] = (k, t)
                for e in self._edges_of(k, t):
                    self.edges.setdefault(e, set()).add(n)
                n += 1
        self.next = n
        self.made = {}

    def key(self, k, v):
        return self.pos[k][v]

    def _edges_of(self, k, t):
        out = []
        for i in range(3):
            a, b = self.key(k, t[i]), self.key(k, t[(i + 1) % 3])
            out.append((a, b) if a < b else (b, a))
        return out

    def add(self, k, t):
        n = self.next
        self.next += 1
        self.tris[n] = (k, t)
        for e in self._edges_of(k, t):
            self.edges.setdefault(e, set()).add(n)
        return n

    def drop(self, n):
        k, t = self.tris.pop(n)
        for e in self._edges_of(k, t):
            s = self.edges[e]
            s.discard(n)
            if not s:
                del self.edges[e]


def exact_middle(a, b):
    m = (np.asarray(a) + np.asarray(b)) / 2.0
    return tuple(m.tolist()) if np.array_equal(m.astype(np.float32).astype(np.float64), m) else None


def whole_cm_cut(a, b, c1, c2, both_road):
    """`--whole-cm`: a corner on the whole centimetre (as `terrain_synth.package` asks of every corner) that cuts the
    edge (a, b) between the triangles (a, b, c1) and (b, a, c2) with the surface the same set of points: the whole-
    centimetre point on the edge nearest its middle (the edge's steps over their greatest common divisor), between a
    quarter and three quarters along; or, where both triangles are the road's and level at one whole height, the
    whole-centimetre point nearest the middle if it lies inside the two (the four halves keep their turn). None where
    there is none."""
    ai, bi = np.asarray(a, dtype=np.int64), np.asarray(b, dtype=np.int64)
    if not (np.array_equal(ai, a) and np.array_equal(bi, b)):
        return None
    step = bi - ai
    g = int(np.gcd.reduce(np.abs(step)))
    if g >= 2:
        k = int(round(g / 2.0))
        if 0.25 <= k / g <= 0.75:
            return tuple((ai + step // g * k).astype(np.float64).tolist())
    if not both_road or not (a[1] == b[1] == c1[1] == c2[1]):
        return None
    m = np.round((ai + bi) / 2.0).astype(np.float64)
    m[1] = a[1]
    p = (m[0], m[2])

    def turn(u, v, w):
        return (v[0] - u[0]) * (w[2] - u[2]) - (v[2] - u[2]) * (w[0] - u[0])
    pp = (p[0], 0.0, p[1])
    t1, t2 = turn(a, b, c1), turn(b, a, c2)
    for (u, v, w), t in (((a, pp, c1), t1), ((pp, b, c1), t1), ((b, pp, c2), t2), ((pp, a, c2), t2)):
        if turn(u, v, w) * t <= 0.0:
            return None
    return tuple(m.tolist())


def refine(prims, tol=0.05, rounds=60, max_new=60000, leave=(), whole_cm=False, log=print):
    road = prims[1]
    sheet = Sheet(prims)
    # the chart's sides: the road's outline edges (beside the ground, or the sheet's outline on the floor's tail),
    # both corners at v = 0 (a millimetre)
    sides = []
    for e, owners in sheet.edges.items():
        ks = [sheet.tris[n][0] for n in owners]
        if ks.count(1) != 1 or len(owners) > 2:
            continue
        n = next(n for n in owners if sheet.tris[n][0] == 1)
        _, t = sheet.tris[n]
        vs = [v for v in t if sheet.key(1, v) in e]
        if all(sheet.uv[1][v][1] * 16.0 < 1e-3 for v in vs):
            sides.append([[e[0][0] / 100.0, e[0][2] / 100.0], [e[1][0] / 100.0, e[1][2] / 100.0]])
    sides = np.asarray(sorted(sides), dtype=np.float64)
    sa, sb = sides[:, 0], sides[:, 1]
    smin, smax = float(road['uv'][:, 0].min()) * 16.0, float(road['uv'][:, 0].max()) * 16.0

    def true_d(p):
        p = np.asarray(p, dtype=np.float64).reshape(-1, 2)
        if not len(p):
            return np.zeros(0)
        lo, hi = p.min(0) - 40.0, p.max(0) + 40.0
        near = ((np.maximum(sa[:, 0], sb[:, 0]) >= lo[0]) & (np.minimum(sa[:, 0], sb[:, 0]) <= hi[0])
                & (np.maximum(sa[:, 1], sb[:, 1]) >= lo[1]) & (np.minimum(sa[:, 1], sb[:, 1]) <= hi[1]))
        d, _, _ = _seg_distance(p, sa[near], sb[near]) if near.any() else (np.full(len(p), np.inf), None, None)
        far = d > 40.0
        if far.any():
            d[far], _, _ = _seg_distance(p[far], sa, sb)
        return d

    n_s = 8
    ii, jj = np.meshgrid(np.arange(n_s + 1), np.arange(n_s + 1))
    ok = ii + jj <= n_s
    W = np.stack([1 - (ii[ok] + jj[ok]) / n_s, ii[ok] / n_s, jj[ok] / n_s], 1)

    def errors(ids):
        if not ids:
            return np.zeros(0)
        P = np.array([[sheet.pos[1][v] for v in sheet.tris[n][1]] for n in ids])[:, :, [0, 2]] / 100.0
        V = np.array([[sheet.uv[1][v][1] for v in sheet.tris[n][1]] for n in ids]) * 16.0
        pts = np.einsum('sj,njk->nsk', W, P)
        interp = np.einsum('sj,nj->ns', W, V)
        d = np.zeros_like(interp)
        # by 64 m tiles of the triangles' middles (each tile's sides within 40 m of its points' box)
        tile = np.floor(P.mean(axis=1) / 64.0).astype(np.int64)
        _, group = np.unique(tile, axis=0, return_inverse=True)
        for g in range(int(group.max()) + 1):
            sel = np.nonzero(group.reshape(-1) == g)[0]
            d[sel] = true_d(pts[sel].reshape(-1, 2)).reshape(len(sel), -1)
        return np.abs(interp - d).max(axis=1)

    # the road's triangles whose corners agree with the true distance (the place the chart's sides are these)
    road_ids = [n for n, (k, _) in sheet.tris.items() if k == 1]
    vd = true_d(road['pos'][:, [0, 2]].astype(np.float64) / 100.0)
    agree = np.abs(vd - road['uv'][:, 1].astype(np.float64) * 16.0) <= AGREE
    left = np.zeros(len(road['pos']), dtype=bool)
    for x, z, r in leave:
        left |= np.hypot(road['pos'][:, 0] / 100.0 - x, road['pos'][:, 2] / 100.0 - z) <= r
    cand = [n for n in road_ids if all(agree[v] and not left[v] for v in sheet.tris[n][1])]
    err = errors(cand)
    report = {'tolerance_m': tol, 'whole_cm': bool(whole_cm), 'sides': int(len(sides)), 'road_triangles_checked': len(cand),
              'road_triangles_left_alone': len(road_ids) - len(cand), 'worst_before_m': float(err.max()),
              'refined_before': int((err > tol).sum()), 'cuts': 0, 'refused': {'outline': 0, 'inexact': 0,
                                                                                 'end': 0, 'not_a_pair': 0}}
    bad = [n for n, e in zip(cand, err) if e > tol]
    made = 0
    for r in range(rounds):
        if not bad or made > max_new:
            break
        new = set()
        for n in bad:
            if n not in sheet.tris:
                continue
            k, t = sheet.tris[n]
            corners = [sheet.pos[k][v] for v in t]
            order = sorted(range(3), key=lambda i: -np.hypot(corners[i][0] - corners[(i + 1) % 3][0],
                                                             corners[i][2] - corners[(i + 1) % 3][2]))
            for i in order:
                a, b = corners[i], corners[(i + 1) % 3]
                e = (a, b) if a < b else (b, a)
                owners = sheet.edges.get(e, set())
                if len(owners) != 2:
                    report['refused']['outline' if len(owners) == 1 else 'not_a_pair'] += 1
                    continue
                if whole_cm:
                    tri_of = {}
                    for o in owners:
                        ko, to = sheet.tris[o]
                        tri_of[o] = [sheet.key(ko, v) for v in to]
                    c1 = next(c for c in tri_of[n] if c not in e)
                    o2 = next(o for o in owners if o != n)
                    c2 = next(c for c in tri_of[o2] if c not in e)
                    m = whole_cm_cut(a, b, c1, c2, all(sheet.tris[o][0] == 1 for o in owners))
                else:
                    m = exact_middle(a, b)
                if m is None:
                    report['refused']['inexact'] += 1
                    continue
                ab = np.asarray(b) - np.asarray(a)
                along = float(np.clip(np.dot(np.asarray(m) - np.asarray(a), ab) / np.dot(ab, ab), 0.0, 1.0))
                # the road's corners there: u * 16 clear of the ends
                ends_ok = True
                for o in owners:
                    ko, to = sheet.tris[o]
                    if ko == 1:
                        va, vb = [v for v in to if sheet.key(1, v) in e]
                        if sheet.key(1, va) != a:
                            va, vb = vb, va
                        u16 = (sheet.uv[1][va][0] * (1.0 - along) + sheet.uv[1][vb][0] * along) * 16.0
                        if min(abs(u16 - smin), abs(u16 - smax)) <= END_GUARD:
                            ends_ok = False
                if not ends_ok:
                    report['refused']['end'] += 1
                    continue
                for o in list(owners):
                    ko, to = sheet.tris[o]
                    j = next(j for j in range(3) if {sheet.key(ko, to[j]), sheet.key(ko, to[(j + 1) % 3])} == set(e))
                    va, vb, vc = to[j], to[(j + 1) % 3], to[(j + 2) % 3]
                    mk = (ko, min(va, vb), max(va, vb))
                    if mk not in sheet.made:
                        f = along if sheet.key(ko, va) == a else 1.0 - along
                        nn = tuple((np.asarray(sheet.nrm[ko][va]) * (1.0 - f) + np.asarray(sheet.nrm[ko][vb]) * f).tolist())
                        uv = [sheet.uv[ko][va][c] * (1.0 - f) + sheet.uv[ko][vb][c] * f for c in (0, 1)]
                        if ko == 1:
                            uv[1] = float(true_d([[m[0] / 100.0, m[2] / 100.0]])[0]) / 16.0
                        sheet.pos[ko].append(m)
                        sheet.nrm[ko].append(nn)
                        sheet.uv[ko].append(tuple(uv))
                        sheet.made[mk] = len(sheet.pos[ko]) - 1
                    vm = sheet.made[mk]
                    sheet.drop(o)
                    new.discard(o)
                    for tt in ([va, vm, vc], [vm, vb, vc]):
                        nt = sheet.add(ko, tt)
                        if ko == 1:
                            new.add(nt)
                report['cuts'] += 1
                made += 1
                break
        ids = sorted(new)
        e2 = errors(ids)
        bad = [n for n, e in zip(ids, e2) if e > tol]
        log(f'  round {r + 1}: {len(ids)} new road triangles, {len(bad)} still over {tol} m (worst '
            f'{float(e2.max()) if len(e2) else 0.0:.3f})')
    report['rounds'] = r + 1
    out = []
    for k in range(len(prims)):
        idx = np.array([t for n, (kk, t) in sorted(sheet.tris.items()) if kk == k], dtype=np.int64)
        out.append({'pos': np.asarray(sheet.pos[k], dtype=np.float32), 'nrm': np.asarray(sheet.nrm[k], dtype=np.float32),
                    'uv': np.asarray(sheet.uv[k], dtype=np.float32), 'idx': idx})
    # the triangles' order: the kept triangles keep theirs, each split one's halves at the end
    road_ids = [n for n, (k, _) in sheet.tris.items() if k == 1]
    rp = np.asarray(sheet.pos[1])[:, [0, 2]] / 100.0
    agree = np.abs(true_d(rp) - np.asarray(sheet.uv[1])[:, 1] * 16.0) <= AGREE
    for x, z, r in leave:
        agree &= np.hypot(rp[:, 0] - x, rp[:, 1] - z) > r
    err_after = errors([n for n in road_ids if all(agree[v] for v in sheet.tris[n][1])])
    report.update({'worst_after_m': float(err_after.max()), 'over_tolerance_after': int((err_after > tol).sum()),
                   'triangles_added': {'ground': int(len(out[0]['idx']) - len(prims[0]['idx'])),
                                       'road': int(len(out[1]['idx']) - len(prims[1]['idx']))},
                   'vertices_added': {'ground': int(len(out[0]['pos']) - len(prims[0]['pos'])),
                                      'road': int(len(out[1]['pos']) - len(prims[1]['pos']))}})
    return out, report


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('src', help='a packages folder')
    ap.add_argument('dst', help='a folder: DST/packages/<package> is written')
    ap.add_argument('--tol', type=float, default=0.05)
    ap.add_argument('--rounds', type=int, default=60)
    ap.add_argument('--whole-cm', action='store_true',
                    help='every new corner on the whole centimetre (whole_cm_cut), as terrain_synth.package asks')
    ap.add_argument('--leave', action='append', default=[], metavar='POLY:X,Z,R',
                    help="a place left as it is: a road triangle with a corner within R metres of (X, Z), the sheet's "
                         "model metres, is not refined (the bridge's ends: kept as flown, chart and all)")
    a = ap.parse_args()
    src = Path(a.src)
    for folder in sorted(p for p in src.iterdir() if (p / 'model.glb').exists()):
        meta = json.loads((folder / 'remake.json').read_text(encoding='utf-8'))
        if meta.get('road', {}).get('uv') != 'along-edge-16m':
            continue
        doc, prims = read_glb(folder / 'model.glb')
        print(f'{folder.name}:', flush=True)
        leave = [tuple(float(v) for v in w.split(':', 1)[1].split(',')) for w in a.leave
                 if w.split(':', 1)[0].upper() == meta['poly'].upper()]
        out, report = refine(prims, a.tol, a.rounds, leave=leave, whole_cm=a.whole_cm)
        report['left_alone'] = [list(w) for w in leave]
        dst = Path(a.dst) / 'packages' / folder.name
        dst.mkdir(parents=True, exist_ok=False)
        write_glb(dst / 'model.glb', doc, out)
        count = int(sum(len(p['idx']) for p in out))
        corners = np.concatenate([np.ascontiguousarray(p['pos'], dtype='<f4')[p['idx']] for p in out])
        report['source_glb_sha256'] = hashlib.sha256((folder / 'model.glb').read_bytes()).hexdigest()
        report['glb_sha256'] = hashlib.sha256((dst / 'model.glb').read_bytes()).hexdigest()
        meta['triangles'] = count
        meta['collision']['relief_rule_on_w5']['triangles'] = count
        meta['collision']['relief_rule_on_w5']['positions_sha256'] = hashlib.sha256(corners.tobytes()).hexdigest()
        meta['road']['triangles'] = int(len(out[1]['idx']))
        meta['road']['vertices'] = int(len(out[1]['pos']))
        meta['road_chart_refine'] = {'tool': 'tools/remake/road_chart_refine.py', **report}
        (dst / 'remake.json').write_text(json.dumps(meta, indent=2, default=str), encoding='utf-8')
        print(f'  {json.dumps(report)}', flush=True)


if __name__ == '__main__':
    main()
