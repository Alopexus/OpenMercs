"""What limits a sheet's levels (L12d, the owner of L12c's 0.6%: "Is that tiny
saving actually representitive of some shortcoming of the LOD/culling system
that we have in place perhaps?").

Runs `world_sheet_lod.py`'s reduction again in plain Python (no Blender, no
output written beside the packages) on one package's `model.glb`, as built and
with one rule changed at a time, and says what stops it:

  built      the builder's rules exactly (must reproduce its sheet-lod.json
             counts, primitive by primitive: the trial's own check)
  onto-pins  a free vertex may collapse onto a pinned one (the pinned vertex
             never moves; the builder refuses any edge with a pinned end)
  no-cells   the cells' border pins left out (L12's cost)
  no-seams   the UV chart seams' copies left out of the pins (W5b's
             charts); their split vertices still open the mesh along each
             seam, so the open-edge pins hold them all the same
  geometry   onto-pins with only the open edges and creases pinned (no
             cells; the seams' open edges still pinned)
  welded     the mesh welded by position (the UV charts' copies one vertex,
             so a seam is no edge at all), onto-pins, only the true open
             borders and creases pinned, no UV checks: what the error bound
             and the morph's checks alone allow (a ceiling: the texture
             mapping is not kept)

Each keeps W5b's error bounds (0.35 m plane error for level 1, 1.25 m for
level 2), the 6 m morph cap, the fold and UV-flip checks and the 0.55 target.
For the built and onto-pins runs it also takes a census of the edges left
at the end, each by the first rule that keeps it from collapsing.

Run it with the Python Blender bundles (its numpy), which the builder ran
under: the system Python's numpy differs in the last bits and lands a few
triangles off (16 of 23,146 on TL1GRAVA's first primitive).

"C:/Program Files/Blender Foundation/Blender 5.2/5.2/python/bin/python.exe" -I \\
    tools/remake/sheet_lod_limits.py <package folder> <out.json> [--variants built,onto-pins,...]
"""
import argparse
import heapq
import json
import math
from pathlib import Path
import sys
import time

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from world_uv_unwrap import read_glb, array  # noqa: E402
from world_sheet_lod import has_area, model_cells, cell_pins  # noqa: E402

VARIANTS = ("built", "onto-pins", "no-cells", "no-seams", "geometry", "welded")
LEVELS = ((.55, .35), (.55, 1.25))
CAP = 6.0


def pin_classes(positions, triangles):
    """The builder's own pins on `triangles`, by class: open edges and
    55-degree creases (`shape`), UV chart copies (`seams`)."""
    p = positions.astype(np.float64) * .01
    t = triangles.astype(np.int64)
    cross = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    normals = cross / np.maximum(np.linalg.norm(cross, axis=1)[:, None], 1e-30)
    edges = {}
    for fi, tri in enumerate(t):
        for a, b in zip(tri, np.roll(tri, -1)):
            edges.setdefault(tuple(sorted((int(a), int(b)))), []).append(fi)
    n = len(p)
    shape = np.zeros(n, dtype=bool)
    for (a, b), fs in edges.items():
        if len(fs) != 2 or normals[fs[0]] @ normals[fs[1]] < math.cos(math.radians(55)):
            shape[a] = shape[b] = True
    seams = np.zeros(n, dtype=bool)
    seen = {}
    for i, v in enumerate(positions):
        seen.setdefault(v.tobytes(), []).append(i)
    for ids in seen.values():
        if len(ids) > 1:
            seams[ids] = True
    return shape, seams


def simplify(positions, uvs, triangles, ratio, tolerance, pinned, onto_pins, census, uv_checks=True):
    """`world_sheet_lod.simplify` with its pins given (`pinned`), and, with
    `onto_pins`, a free vertex allowed to collapse onto a pinned one. Returns
    the kept triangles, the map, and the census of the edges left (by the
    first rule that holds each), when asked."""
    p = positions.astype(np.float64) * .01
    uv = uvs.astype(np.float64)
    t = triangles.copy().astype(np.int64)
    n = len(p)
    active = np.ones(len(t), dtype=bool)
    alive = np.ones(n, dtype=bool)
    parent = np.arange(n, dtype=np.uint32)
    members = [{i} for i in range(n)]
    adjacent = [set() for _ in range(n)]
    edges = set()
    cross = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    normals = cross / np.maximum(np.linalg.norm(cross, axis=1)[:, None], 1e-30)
    planes = np.column_stack((normals, -np.sum(normals * p[t[:, 0]], axis=1)))
    quadrics = np.zeros((n, 4, 4))
    for fi, tri in enumerate(t):
        q = np.outer(planes[fi], planes[fi])
        for v in tri:
            adjacent[v].add(fi)
            quadrics[v] += q
        for a, b in zip(tri, np.roll(tri, -1)):
            edges.add(tuple(sorted((int(a), int(b)))))
    original_adjacent = [set(fs) for fs in adjacent]
    version = np.zeros(n, dtype=np.uint32)
    heap = []

    def directions(a, b):
        if onto_pins:
            if pinned[a] and pinned[b]:
                return []
            if pinned[a]:
                return [(a, b)]
            if pinned[b]:
                return [(b, a)]
        elif pinned[a] or pinned[b]:
            return []
        return [(a, b), (b, a)]

    def best(a, b):
        q = quadrics[a] + quadrics[b]
        costs = []
        for to, src in directions(a, b):
            h = np.append(p[to], 1.)
            costs.append((max(0., float(h @ q @ h)), to, src))
        return min(costs) if costs else None

    def push(a, b):
        if a == b or not alive[a] or not alive[b]:
            return
        found = best(a, b)
        if found is None:
            return
        cost, to, src = found
        heapq.heappush(heap, (cost, to, src, int(version[to]), int(version[src])))

    def check(cost, to, src):
        """None if the collapse of `src` onto `to` is allowed, else the rule
        that refuses it; the new triangles when allowed."""
        common = adjacent[to] & adjacent[src]
        if len(common) != 2:
            return "topology", None
        neighbours_to = {int(v) for f in adjacent[to] for v in t[f]} - {to}
        neighbours_src = {int(v) for f in adjacent[src] for v in t[f]} - {src}
        opposite = {int(v) for f in common for v in t[f]} - {to, src}
        if neighbours_to & neighbours_src != opposite:
            return "topology", None
        fs = sorted(adjacent[src] - common)
        if not fs:
            return "topology", None
        old = t[fs]
        new = np.where(old == src, to, old)
        old_cross = np.cross(p[old[:, 1]] - p[old[:, 0]], p[old[:, 2]] - p[old[:, 0]])
        new_cross = np.cross(p[new[:, 1]] - p[new[:, 0]], p[new[:, 2]] - p[new[:, 0]])
        dots = np.sum(old_cross * new_cross, axis=1)
        norms = np.linalg.norm(old_cross, axis=1) * np.linalg.norm(new_cross, axis=1)
        if np.any(dots < .25 * norms) or np.any(norms < 1e-16):
            return "fold", None
        old_uv = uv[old[:, 1]] - uv[old[:, 0]]
        old_v = uv[old[:, 2]] - uv[old[:, 0]]
        new_uv = uv[new[:, 1]] - uv[new[:, 0]]
        new_v = uv[new[:, 2]] - uv[new[:, 0]]
        if uv_checks and np.any((old_uv[:, 0] * old_v[:, 1] - old_uv[:, 1] * old_v[:, 0])
                                * (new_uv[:, 0] * new_v[:, 1] - new_uv[:, 1] * new_v[:, 0]) <= 0):
            return "uv-flip", None
        cluster = members[to] | members[src]
        if math.sqrt(cost) > tolerance:
            return "error", None
        if np.max(np.linalg.norm(p[list(cluster)] - p[to], axis=1)) > CAP:
            return "morph-cap", None
        original_faces = sorted({f for v in cluster for f in original_adjacent[v]})
        original = triangles[original_faces]
        mapped = parent[original].copy()
        mapped[np.isin(original, list(cluster))] = to
        q0 = p[original]
        delta = p[mapped] - q0
        e1, e2 = q0[:, 1] - q0[:, 0], q0[:, 2] - q0[:, 0]
        d1, d2 = delta[:, 1] - delta[:, 0], delta[:, 2] - delta[:, 0]
        normal0 = np.cross(e1, e2)
        aa = np.sum(np.cross(d1, d2) * normal0, axis=1)
        bb = np.sum((np.cross(d1, e2) + np.cross(e1, d2)) * normal0, axis=1)
        cc = np.sum(normal0 * normal0, axis=1)
        extremum = np.clip(np.divide(-bb, 2 * aa, out=np.zeros_like(bb), where=aa > 0), 0, 1)
        minimum = np.minimum(np.minimum(cc, aa + bb + cc), aa * extremum ** 2 + bb * extremum + cc)
        if np.any(minimum < -1e-10 * np.maximum(cc, 1e-12)):
            return "morph-fold", None
        uq = uv[original]
        ud = uv[mapped] - uq
        ue1, ue2 = uq[:, 1] - uq[:, 0], uq[:, 2] - uq[:, 0]
        ud1, ud2 = ud[:, 1] - ud[:, 0], ud[:, 2] - ud[:, 0]

        def cross2(a, b):
            return a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]
        base_uv = cross2(ue1, ue2)
        ua = cross2(ud1, ud2) * base_uv
        ub = (cross2(ud1, ue2) + cross2(ue1, ud2)) * base_uv
        uc = base_uv * base_uv
        ut = np.clip(np.divide(-ub, 2 * ua, out=np.zeros_like(ub), where=ua > 0), 0, 1)
        umin = np.minimum(np.minimum(uc, ua + ub + uc), ua * ut ** 2 + ub * ut + uc)
        if uv_checks and np.any(umin < -1e-10 * np.maximum(uc, 1e-20)):
            return "morph-uv-flip", None
        return None, (common, fs, cluster, neighbours_to | neighbours_src)

    for a, b in sorted(edges):
        push(a, b)
    wanted = max(1, int(len(t) * ratio))
    count = len(t)
    while heap and count > wanted:
        cost, to, src, vt, vs = heapq.heappop(heap)
        if not alive[to] or not alive[src] or version[to] != vt or version[src] != vs:
            continue
        refused, done = check(cost, to, src)
        if refused:
            continue
        common, fs, cluster, around = done
        for f in common:
            active[f] = False
            for v in t[f]:
                adjacent[v].discard(f)
        for f in fs:
            adjacent[src].discard(f)
            adjacent[to].add(f)
            t[f][t[f] == src] = to
        quadrics[to] += quadrics[src]
        members[to] = cluster
        members[src] = set()
        parent[list(cluster)] = to
        alive[src] = False
        adjacent[src].clear()
        version[to] += 1
        version[src] += 1
        for v in around:
            push(to, v)
        count -= len(common)
    reasons = {}
    if census:
        left = set()
        for f in np.flatnonzero(active):
            tri = t[f]
            for a, b in zip(tri, np.roll(tri, -1)):
                left.add(tuple(sorted((int(a), int(b)))))
        for a, b in sorted(left):
            if pinned[a] and pinned[b]:
                why = "both ends pinned"
            elif (pinned[a] or pinned[b]) and not onto_pins:
                why = "one end pinned"
            else:
                why = None
                for to, src in directions(a, b):
                    h = np.append(p[to], 1.)
                    cost = max(0., float(h @ (quadrics[a] + quadrics[b]) @ h))
                    refused, _ = check(cost, to, src)
                    if refused is None:
                        why = "allowed (the target reached)"
                        break
                    why = why or refused
            reasons[why] = reasons.get(why, 0) + 1
    for i in range(n):
        v = i
        while parent[v] != v:
            v = int(parent[v])
        parent[i] = v
    return t[active], parent, reasons


def run(package, variants):
    doc, blob = read_glb(package / "model.glb")
    nodes = sorted((n for n in doc["nodes"] if "mesh" in n), key=lambda n: n["extras"]["block_index"])
    out = {"package": package.name, "primitives": []}
    for node in nodes:
        parts = doc["meshes"][node["mesh"]]["primitives"]
        sources = [(array(doc, blob, prim["attributes"]["POSITION"]),
                    array(doc, blob, prim["attributes"]["TEXCOORD_0"]),
                    array(doc, blob, prim["indices"]).reshape(-1, 3).astype("<u4")) for prim in parts]
        sources = [(p, uv, t[has_area(p, t)]) for p, uv, t in sources]
        cells, bands = model_cells([(p, t) for p, _, t in sources])
        for (p, uv, t), cell, band in zip(sources, cells, bands):
            cell_pin = cell_pins(len(p), t, cell, band)
            shape, seams = pin_classes(p, t)
            # The cells' own triangle counts: how many cells, and how small.
            per_cell = np.bincount(cell, minlength=64)
            record = {
                "block": node["extras"]["block_index"],
                "triangles": int(len(t)),
                "vertices": int(len(p)),
                "used_vertices": int(len(np.unique(t))),
                "pinned": {
                    "shape": int(shape.sum()), "seams": int(seams.sum()), "cells": int(cell_pin.sum()),
                    "any": int((shape | seams | cell_pin).sum()),
                    "cells_only": int((cell_pin & ~shape & ~seams).sum()),
                    "seams_only": int((seams & ~shape & ~cell_pin).sum()),
                },
                "cells": {"with_triangles": int((per_cell > 0).sum()),
                          "under_500_triangles": int(((per_cell > 0) & (per_cell < 500)).sum()),
                          "largest": int(per_cell.max())},
                "variants": {},
            }
            for variant in variants:
                began = time.time()
                tri, pos, uvs = t, p, uv
                if variant == "welded":
                    # One vertex a position: the charts' copies merged.
                    keys = {}
                    weld = np.array([keys.setdefault(v.tobytes(), len(keys)) for v in p], dtype=np.int64)
                    pos = np.zeros((len(keys), 3), dtype=p.dtype)
                    pos[weld] = p
                    uvs = np.zeros((len(keys), 2), dtype=np.float64)
                    tri = weld[t.astype(np.int64)].astype("<u4")
                    tri = tri[np.all(tri != np.roll(tri, 1, axis=1), axis=1)]
                levels = []
                for ratio, tolerance in LEVELS:
                    # The builder's pins are taken again on each level's own
                    # triangles (shape and seams), the cells' on the full mesh.
                    s, m = pin_classes(pos, tri)
                    use = {
                        "built": lambda: s | m | cell_pin,
                        "onto-pins": lambda: s | m | cell_pin,
                        "no-cells": lambda: s | m,
                        "no-seams": lambda: s | cell_pin,
                        "geometry": lambda: s,
                        "welded": lambda: s,
                    }[variant]()
                    onto = variant in ("onto-pins", "geometry", "welded")
                    census = variant in ("built", "onto-pins", "welded")
                    reduced, _, reasons = simplify(pos, uvs, tri, ratio, tolerance, use, onto, census,
                                                   uv_checks=variant != "welded")
                    levels.append({"triangles": int(len(reduced)), "census": reasons})
                    tri = reduced.astype("<u4")
                record["variants"][variant] = {"levels": levels, "seconds": round(time.time() - began, 1)}
                print(package.name, record["block"], variant, [l["triangles"] for l in levels], flush=True)
            out["primitives"].append(record)
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("package", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--variants", default=",".join(VARIANTS))
    a = ap.parse_args()
    variants = [v for v in a.variants.split(",") if v in VARIANTS]
    result = run(a.package, variants)
    built = a.package / "sheet-lod.json"
    if built.exists() and "built" in variants:
        # The trial's own check: the built run reproduces the sidecar's counts.
        records = json.loads(built.read_text(encoding="utf-8"))["primitives"]
        mine = [l["triangles"] for r in result["primitives"] for l in r["variants"]["built"]["levels"]]
        theirs = [r["triangles_after"] for r in records]
        result["reproduces_sidecar"] = mine == theirs
        result["sidecar_counts"] = theirs
        print("reproduces the sidecar's counts:", mine == theirs, mine, theirs, flush=True)
    a.out.write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
