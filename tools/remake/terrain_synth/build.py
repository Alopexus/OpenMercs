"""Every sheet of a recipe made anew and packaged.

    python tools/remake/world_terrain_synth.py build <recipe.json> <export dir> <markers dir> <new out dir>
        [--only <poly>,...] [--variant <name>]

The recipe (`tools/remake/world_detail/out1-anew.json`) names the scenes
that place the sheets, the styles and which group takes which. A group is
the sheets whose borders join: a range of mountains, a crater's rim and its
bowl. Each group is grown as one field in its first sheet's model frame,
meshed once, and cut into its sheets. Written: `packages/` (one a sheet),
`fields/<group>.npz` (the field and the group's mesh, for the reviews) and
`summary.json`.

**A variant** (`--variant <name>`, the recipe's `variants.<name>`): some
scenes' own making of some groups, where one scene wants of a range what
the others that place it do not (med1scn1's road: a bore through range A,
gaps through G and L). The variant's `groups` are laid over the recipe's,
only those groups are built (unless `--only` says otherwise), and each
package says in its `remake.json` which scenes it is for (`only_scenes`,
the variant's `scenes`): a client flying one of them takes it before the
package every scene shares, and a client flying any other leaves it.
"""
import hashlib
import json
import sys
import time
from collections import defaultdict
from pathlib import Path

import numpy as np
from scipy import ndimage

from . import blocks as B
from . import bore as Bore
from . import boulder as Boulder
from . import butte as Butte
from . import canyon as Canyon
from . import crater as C
from . import dune as Dune
from . import field as F
from . import mesa as Mesa
from . import mesh as Mesh
from . import mountain as M
from . import package as P
from . import pillar as Pillar
from . import ramp as Ramp
from . import road as Road
from . import road_curve as RoadCurve
from . import spire as Spire


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


# The largest hole inside a mountain group's footprint that is taken for a
# seam's pinhole and closed, square metres (`build_group`).
SEAM_HOLE_M2 = 9.0


def build_scale_of(recipe):
    """The recipe's `build_scale` ([x, y, z], glTF axes, y up): the scale every
    scene places its sheets at (tra1scn1 to tra4scn1's TLADUN*, [1, 5, 1]:
    five times as high as authored). Given, the heights are read as they
    stand in the world, so every rule (the caps, the markers' 20 degrees,
    the summits) works in world metres, and are written back divided. None
    where the recipe names none or [1, 1, 1]: only a height scale is read."""
    scale = recipe.get('build_scale')
    if scale is None or [float(v) for v in scale] == [1.0, 1.0, 1.0]:
        return None
    if float(scale[0]) != 1.0 or float(scale[2]) != 1.0 or float(scale[1]) <= 0.0:
        raise ValueError(f'build_scale {scale}: only a height scale is read')
    return float(scale[1])


def scaled_up(tris, height):
    """An export's triangles (model metres) as they stand in the world."""
    out = tris.copy()
    out[..., 1] *= height
    return out


def under_fine_of(weight, mesh_spec):
    """The ground a group's `under` lowers whole, for the mesh to follow to
    its `under_tolerance` (metres; tra's wreck stands on ground a few
    centimetres over the floor, where the field can lie no lower, and the
    sheet's own tolerance left the mesh up to 0.16 m over the original's
    there). None where the mesh names no `under_tolerance`."""
    if weight is None or mesh_spec.get('under_tolerance') is None:
        return None
    return weight >= 0.999


def scaled_down(y, normals, height):
    """World heights (metres) and normals back into the model frame: the
    heights in whole archive units (centimetres), rounded down, since the
    world's vertical step is then the scale's centimetres and ground held at
    or under an original's (a wreck's) must not round up over it; the
    normals the model surface's own, as the carve wrote them (the client
    turns them with the placement)."""
    cm = np.floor(y / height * 100.0 + 1e-6)
    n = normals * np.array([1.0, height, 1.0])
    return cm, n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def structure_samples(scene, poly, entry, under):
    """A sheet's structures' footprint samples (model x y z, the file's
    units), less those of the structures named in `under`: ground-level
    things a mountain stands over as the original's did (med1scn1's road
    `TL1IVARD`), which the mountain is not drawn back from. The file lists
    the samples structure after structure, in the order of `structures`."""
    samples = entry.get('structures_model', [])
    rows = entry.get('structures', [])
    if not under or not any(r['poly'].upper() in under for r in rows):
        return samples
    if sum(r['samples'] for r in rows) != len(samples):
        raise ValueError(f'{scene} {poly}: the structures\' samples do not add up to the file\'s')
    kept, at = [], 0
    for r in rows:
        if r['poly'].upper() not in under:
            kept += samples[at:at + r['samples']]
        at += r['samples']
    return kept


def under_samples(scene, poly, entry, under):
    """The footprint samples `structure_samples` leaves out, by the
    structure's name: what a group that opens one (`groups.<first>.open`,
    med1scn1's road through ranges G and L) is drawn back from after all."""
    samples = entry.get('structures_model', [])
    rows = entry.get('structures', [])
    out = {}
    if not under or not any(r['poly'].upper() in under for r in rows):
        return out
    if sum(r['samples'] for r in rows) != len(samples):
        raise ValueError(f'{scene} {poly}: the structures\' samples do not add up to the file\'s')
    at = 0
    for r in rows:
        if r['poly'].upper() in under:
            out.setdefault(r['poly'].upper(), []).extend(samples[at:at + r['samples']])
        at += r['samples']
    return out


def scene_facts(markers_dir, scenes, under=()):
    """Per scene: placements, and per sheet the floor's height in its model
    frame (metres), the structures' footprint samples, those of the
    structures named in `under` apart by name, and the markers and spawns
    over it (model x z, metres)."""
    out = {}
    under = {p.upper() for p in under}
    for scene in scenes:
        path = Path(markers_dir) / f'markers-{scene}.json'
        doc = json.loads(path.read_text(encoding='utf-8'))
        floors, structures, over, held, every = {}, {}, {}, {}, {}
        for poly, entry in doc.items():
            held[poly.upper()] = {name: np.array([[q[0], q[2]] for q in rows]).reshape(-1, 2) * B.UNITS
                                  for name, rows in under_samples(scene, poly, entry, under).items()}
            ys = sorted({round(p['model'][1] * B.UNITS, 4) for p in entry['points']})
            if len(ys) != 1:
                raise ValueError(f'{scene} {poly}: placements at different heights {ys}')
            floors[poly.upper()] = ys[0]
            structures[poly.upper()] = np.array([[q[0], q[2]] for q in structure_samples(scene, poly, entry, under)]).reshape(-1, 2) * B.UNITS
            over[poly.upper()] = np.array([[p['model'][0], p['model'][2]] for p in entry['points'] if p.get('over')]).reshape(-1, 2) * B.UNITS
            every[poly.upper()] = np.array([[p['model'][0], p['model'][2]] for p in entry['points']]).reshape(-1, 2) * B.UNITS
        out[scene] = {'place': B.placements(path), 'floors': floors, 'structures': structures, 'over': over,
                      'every': every, 'under': held, 'sha256': sha256(path)}
    return out


def held_kept(h, h0, m0, m1, keep):
    """A group's `hold_kept` (off unless it names it: buz1scn1's mesa, its level top and the trenches cut into it,
    which no kind makes): the mesa kind reads no `keep` (`hold`, `hold_above`), so the original's own ground is laid
    back over the kind's where `keep` holds it, by its weight, inside the new outline. Returns (heights, report)."""
    w = np.where(m1, np.clip(keep, 0.0, 1.0), 0.0)
    out = h * (1.0 - w) + np.where(m0, h0, 0.0) * w
    whole = w >= 1.0
    return out, {'held_whole_nodes': int(whole.sum()), 'held_any_nodes': int((w > 0.0).sum()),
                 'moved_most_m': float(np.abs(out - h)[m1].max()) if m1.any() else 0.0}


def offsets_turned(group, facts, scenes):
    """A recipe's `offsets: 'turned'` (off unless a recipe names it: buz1scn1's mesa, five sheets each turned 301
    degrees, whose offsets in the first's frame fall off the whole centimetre, so `offsets_of` refuses them): each
    member's offset as `offsets_of` measures it, not rounded. The group is made in the first's frame as before and each
    sheet's corners are rounded to the centimetre in its own frame when written, so a seam's two copies lie within
    half a centimetre of each other on each axis."""
    found = None
    for scene in scenes:
        place = facts[scene]['place']
        if group[0] not in place:
            continue
        if any(p not in place for p in group):
            raise ValueError(f'{scene} places only part of {group}')
        first = place[group[0]][0]
        inv = np.linalg.inv(first['m'])
        offs = []
        for poly in group:
            rows = place[poly]
            if len(rows) != len(place[group[0]]):
                raise ValueError(f'{scene}: {poly} is placed {len(rows)} times, {group[0]} {len(place[group[0]])}')
            best = min(rows, key=lambda r: float(np.linalg.norm(r['t'] - first['t'])))
            if not np.allclose(best['m'], first['m'], atol=1e-9):
                raise ValueError(f'{scene}: {poly} is turned against {group[0]}')
            offs.append(inv @ (best['t'] - first['t']))
        offs = np.array(offs)
        if found is None:
            found = offs
        elif not np.allclose(found, offs, atol=1e-6):
            raise ValueError(f'{group}: placed differently in {scene}')
    if found is None:
        raise ValueError(f'{group}: turned offsets need a scene that places the group')
    return found


def find_groups(export, facts, reference, scenes=(), join=()):
    """The groups as the reference scene places them: mountains by their
    joined borders, craters by their letter (a rim T_ACRTR<k> and its bowl
    T_ACRTZ<k>). A mountain the reference scene does not place is grouped
    as the first of `scenes` that places it does. `join` (the recipe's):
    lists of sheets that are one group whatever their borders say. A scene
    may place two sheets of one hill a centimetre off each other
    (sur1scn1's TLBMTNZA and TLBMTNZB, which touch at 24 corners from the
    floor to 364 m, the farthest pair 1.4 cm apart): the borders' test
    wants both ends of a segment within 2 cm after rounding and sees two
    hills, each then ending in a cliff along the seam."""
    place = facts[reference]['place']
    # a sheet the markers file does not know yet (no package of it has been
    # checked) is still built: a crater's two sheets share one model frame
    polys = sorted(p for p in export.blocks if p in place or p.startswith('T_ACRT'))
    craters = sorted({p[-1] for p in polys if p.startswith('T_ACRT')})
    groups = [[f'T_ACRTR{k}', f'T_ACRTZ{k}'] for k in craters]
    mountains = [p for p in polys if not p.startswith('T_ACRT')]
    shared, _ = B.adjacency(export, place, mountains)
    joined = [sorted({p for p, _ in g}) for g in B.groups_of(shared)]
    seen = {p for g in joined for p in g}
    groups += joined + [[p] for p in mountains if p not in seen]
    done = set(polys)
    for scene in scenes:
        if scene == reference:
            continue
        place = facts[scene]['place']
        mountains = sorted(p for p in export.blocks if p in place and p not in done)
        if not mountains:
            continue
        shared, _ = B.adjacency(export, place, mountains)
        joined = [sorted({p for p, _ in g}) for g in B.groups_of(shared)]
        seen = {p for g in joined for p in g}
        groups += joined + [[p] for p in mountains if p not in seen]
        done.update(mountains)
    for names in join:
        names = {n.upper() for n in names}
        hit = [g for g in groups if names & set(g)]
        missing = names - {p for g in hit for p in g}
        if missing:
            raise ValueError(f'join names {sorted(missing)}, which no scene of the recipe places')
        if len(hit) > 1:
            at = min(groups.index(g) for g in hit)
            merged = sorted({p for g in hit for p in g})
            groups = [g for g in groups if g not in hit]
            groups.insert(at, merged)
    return groups


def alone_groups(groups, alone):
    """The recipe's `alone` (off unless a recipe names it): sheets each made
    as a group of its own whatever their borders say. lut3scn1's valley: two
    sides join one floor strip along their feet, all three one group by
    their borders; each side is grown as its own mountain, its foot seated
    on the flat ground inside its own footprint, and the floor stays the
    archive's. What else a group held stays one group, where it was."""
    names = {n.upper() for n in alone}
    missing = names - {p for g in groups for p in g}
    if missing:
        raise ValueError(f'alone names {sorted(missing)}, which no scene of the recipe places')
    out = []
    for g in groups:
        rest = [p for p in g if p not in names]
        if rest:
            out.append(rest)
        out += [[p] for p in g if p in names]
    return out


def offsets_of(group, facts, scenes, export):
    """Each member's offset (x, z, metres) from the first's model frame,
    the same in every scene that places the group."""
    found = None
    if not scenes:
        # no markers file names the group: the sheets are taken to share a
        # model frame, which holds when their footprints touch or nest
        boxes = [export.triangles(p).reshape(-1, 3) for p in group]
        lo = np.max([b.min(0) for b in boxes], axis=0)
        hi = np.min([b.max(0) for b in boxes], axis=0)
        if lo[0] > hi[0] + 0.01 or lo[2] > hi[2] + 0.01:
            raise ValueError(f'{group}: no markers file places it and its sheets stand apart')
        return np.zeros((len(group), 2))
    for scene in scenes:
        place = facts[scene]['place']
        if group[0] not in place:
            continue
        if any(p not in place for p in group):
            raise ValueError(f'{scene} places only part of {group}')
        first = place[group[0]][0]
        inv = np.linalg.inv(first['m'])
        offs = []
        for poly in group:
            rows = place[poly]
            if len(rows) != len(place[group[0]]):
                raise ValueError(f'{scene}: {poly} is placed {len(rows)} times, {group[0]} {len(place[group[0]])}')
            # the member whose placement stands nearest the first's
            best = min(rows, key=lambda r: float(np.linalg.norm(r['t'] - first['t'])))
            if not np.allclose(best['m'], first['m'], atol=1e-9):
                raise ValueError(f'{scene}: {poly} is turned against {group[0]}')
            off = inv @ (best['t'] - first['t'])
            cm = np.round(off * 100.0)
            if np.abs(off * 100.0 - cm).max() > 1e-4:
                raise ValueError(f'{scene}: {poly} stands off the whole centimetre from {group[0]}: {off}')
            offs.append(cm / 100.0)
        offs = np.array(offs)
        if found is None:
            found = offs
        elif not np.allclose(found, offs, atol=1e-6):
            raise ValueError(f'{group}: placed differently in {scene}')
    return found


def disc_weight(points, grid, inner, fall):
    """1 within `inner` metres of any point, easing to 0 over `fall`."""
    if len(points) == 0:
        return None
    hit = np.zeros((grid.nz, grid.nx), dtype=bool)
    i = np.round((points[:, 0] - grid.x0) / grid.cell).astype(int)
    j = np.round((points[:, 1] - grid.z0) / grid.cell).astype(int)
    ok = (i >= 0) & (j >= 0) & (i < grid.nx) & (j < grid.nz)
    if not ok.any():
        return None
    hit[j[ok], i[ok]] = True
    d = ndimage.distance_transform_edt(~hit) * grid.cell
    return 1.0 - F.smootherstep(inner, inner + fall, d)


def held_inset(top, cell, inset):
    """A held top (`hold_above`) drawn in by `inset` metres, so the ground it eases into the kind's over
    `hold_fall` is its own level top and not the original's face beside it (iva1scn1's table mountains:
    faces of 40 to 89 degrees from the rim, which held whole a few metres past the edge stood a wall round
    the top). Parts narrower than twice `inset` are let go."""
    return ndimage.distance_transform_edt(top) * cell > inset


HOLD_BENCHES = {
    # a group's `hold_benches` (off unless it names them: spa's crag D, two level benches at 59.0 and 70.5 m on a
    # 103 m massif): `levels` (metres over the group's floor), the original's ground within `tolerance` metres of a
    # level and no steeper than `slope` degrees, in pieces of at least `least` square metres, held as the original's,
    # easing into the kind's over `fall` metres (`hold_above` would hold the whole top over the lower bench too)
    'levels': (),
    'tolerance': 1.0,
    'slope': 5.0,
    'least': 200.0,
    'fall': 8.0,
}


def benches_held(h0, m0, grid, spec):
    """A group's `hold_benches` (`HOLD_BENCHES`; off unless it names them): the weight (1 held) the kind keeps the
    original's ground by on its level benches, and the held plan in square metres a level."""
    spec = {**HOLD_BENCHES, **spec}
    cell = grid.cell
    ground = np.where(m0, h0, 0.0)
    slope = F.slope_degrees(ground, cell)
    held = np.zeros_like(m0)
    report = {}
    for level in spec['levels']:
        m = m0 & (np.abs(ground - float(level)) <= spec['tolerance']) & (slope <= spec['slope'])
        lab, n = ndimage.label(m)
        if n:
            sizes = np.asarray(ndimage.sum(m, lab, range(1, n + 1)))
            m = np.isin(lab, 1 + np.nonzero(sizes * cell * cell >= spec['least'])[0])
        report[f'{float(level):.2f}'] = float(m.sum() * cell * cell)
        held |= m
    if not held.any():
        return np.zeros(m0.shape), report
    reach = ndimage.distance_transform_edt(~held) * cell
    return 1.0 - F.smootherstep(0.0, spec['fall'], reach), report


HOLD_LEVEL = {
    # a group's `hold_level` (off unless it names it): round every structure
    # standing on the original's level ground (within `slope` degrees of
    # level: lut4scn1's town on the east plateau at 97.24 m), the original's
    # ground held whole within `clear` metres, easing out over `fall`
    'clear': 60.0,
    'fall': 20.0,
    'slope': 0.5,
}


def held_level(pads, h0, m0, grid, spec):
    """The held ground round the structures that stand on level ground (a
    group's `hold_level`): a weight in [0, 1] as `disc_weight`'s, with the
    count of footprint samples on level ground; (None, 0) when none is."""
    spec = {**HOLD_LEVEL, **(spec or {})}
    slope0 = F.slope_degrees(np.where(m0, h0, 0.0), grid.cell)
    i = np.clip(np.round((pads[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)
    j = np.clip(np.round((pads[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1)
    level = m0[j, i] & (slope0[j, i] < spec['slope'])
    if not level.any():
        return None, 0
    return disc_weight(pads[level], grid, spec['clear'], spec['fall']), int(level.sum())


def lid_of(h0, m0):
    """A ring of wall read as closed over its top: (heights, footprint, the
    ring's inside), the inside level ground at the ring's highest. None
    where the footprint has no inside."""
    inside = ndimage.binary_fill_holes(m0) & ~m0
    if not inside.any():
        return None
    return np.where(inside, float(h0[m0].max()), h0), m0 | inside, inside


TABLELAND = {
    # how far the level top runs behind the walls' top line (metres), the
    # back cliff's lean (degrees from level) and how far under the floor
    # plane its foot lies: the mcc canyon walls' (`canyon.DEFAULTS`), the
    # owner's "B: tableland, back dives under"
    'back': 365.0,
    'back_slope': 80.0,
    'depth': 175.0,
    # the plateau the kind is given runs this far past the back's foot and
    # then falls to the floor over `fall` metres, a wall of its own, so the
    # kind's own back stands clear of the cut
    'spare': 60.0,
    'fall': 20.0,
    # gaps in the ring's footprint narrower than this (metres) are closed
    'close': 3.0,
    # where a wall stands upright it has no footprint for a foot to end in
    # (sig2scn1's north arm: 126 m of its tip is closed by a sheet with no
    # width in plan), the kind's footprint ends behind it, on ground the
    # relief moves: the ground just outside the footprint there lies this
    # far under the floor, so the border between dives
    'foot_depth': 24.0,
}


def tableland_of(h0, m0, cell, spec=None):
    """A ring of walls round a basin read with the tableland behind it: the
    ground outside the ring is level at the walls' top out past the back's
    foot, so the group's kind makes the basin's side of a plateau of it.
    Returns what `dive` needs, with the heights and the footprint the kind
    reads. The ring's inside (the basin) is left as it is."""
    spec = {**TABLELAND, **(spec or {})}
    # where a face stands upright its footprint is thinner than a cell, and
    # where two sheets' seams are a centimetre apart no node lies in either
    # (sig2scn1's ring has a dozen such gaps at 5 m): the ring is closed
    # over `close` metres first, a gap's nodes taking the wall's height
    # beside them, or the basin is no inside and each gap a slit in the wall.
    # Only a gap that opens to the outside is closed: the closing also fills
    # the narrow end of a basin's arm (the ring's north tip, where the two
    # walls' feet meet), which is floor, not footprint, and a border there
    # stands on ground the relief moves
    k = max(1, int(round(spec['close'] / cell)))
    closed = ndimage.binary_closing(np.pad(m0, k + 1), iterations=k)[k + 1:-k - 1, k + 1:-k - 1]
    outside_closed = ~ndimage.binary_fill_holes(closed)
    gap = closed & ~m0 & ndimage.binary_dilation(outside_closed, iterations=k + 1)
    if gap.any():
        h0 = np.where(gap, ndimage.grey_dilation(np.where(m0, h0, 0.0), size=(2 * k + 1, 2 * k + 1)), h0)
        m0 = m0 | gap
    solid = ndimage.binary_fill_holes(m0)
    if not (solid & ~m0).any():
        raise ValueError('a tableland is for a ring of walls round a basin, and this footprint has no inside')
    top = float(h0[m0].max())
    dist = F.distance_outside(solid, cell)
    run = (top + spec['depth']) / np.tan(np.radians(spec['back_slope']))
    reach = spec['back'] + run + spec['spare']
    plateau = ~solid & (dist <= reach)
    wall = ~solid & (dist > reach) & (dist <= reach + spec['fall'])
    h = np.where(plateau, top, np.where(wall, top * (1.0 - (dist - reach) / spec['fall']), h0))
    return {'h0': h, 'm0': m0 | plateau | wall, 'ring': m0, 'cell': cell, 'plateau': plateau, 'solid': solid, 'dist': dist, 'top': top,
            'run': run, 'spec': spec,
            'closed_nodes': int(gap.sum())}


def plateau_above_of(h0, m0, above, cell, params=None):
    """A group's `plateau_above` (metres over the floor): the original's gentle ground (as the mesa kind reads it:
    `gentle_slope` on its slopes smoothed by `class_sigma`) at or over it, handed to the kind as its plateau by name
    (gra4scn1's tableland `TL1GRAVB`: its two tops are joined to the floor by the trench's ramp, so the kind read all
    500 ha of gentle ground as apron and found no plateau; named from under the ramp's head, the head is the tops'
    and its side to the south a wall from a rim as theirs are). Off unless a group names it."""
    from . import mesa as _Mesa
    p = {**_Mesa.DEFAULTS, **(params or {})}
    slope0 = F.slope_degrees(np.where(m0, h0, 0.0), cell)
    gentle = F.blur((slope0 < p['gentle_slope']).astype(np.float64), p['class_sigma'] / cell) > 0.5
    return m0 & gentle & (h0 >= float(above))


def hold_floor_of(h, m1, h0, m0, cell, spec):
    """A group's `hold_floor`: the original's gentle ground joined to the floor (its faces under `slope` degrees,
    under `below` metres, the pieces that touch the outline: gra4scn1's trench, a
    ramp from the plain to the tableland's top), held at the original's heights over it blurred by `sigma`, eased
    into the kind's ground over `fall` metres outside it, and spilling on under the walls falling at `spill` degrees
    where the original's ground stood as high as the floor beside it, or no more than `spill_below` metres under
    it (the trench's sides, and a face of 35 degrees running down into the floor: the kind's own ground
    there lies up to 12 m lower, its apron run on under the walls from the floor's edge; never where the original
    falls away, which a spill would make a new way up). The mesa kind reads such ground as apron and smooths it,
    and where the ramp meets the tops (the trench's head) left a wall of 4 to 27 m. Off unless a group names it.
    Returns (heights, report)."""
    from . import mesa as _Mesa
    s = float(spec.get('sigma', 4.0)) / cell
    # (read on the original's own faces: smoothed, the edge of a top beside a face of 33 degrees reads as gentle,
    # and a strip of it along the trench was held over the kind's wall)
    floor = m0 & (h0 < float(spec.get('below', np.inf))) & (F.slope_degrees(np.where(m0, h0, 0.0), cell) < float(spec.get('slope', 30.0)))
    lab, n = ndimage.label(floor)
    outside = ndimage.binary_dilation(~m0, iterations=max(2, int(round(6.0 / cell))))
    touching = set(np.unique(lab[outside & floor])) - {0}
    region = np.isin(lab, sorted(touching)) if touching else np.zeros_like(m0)
    # a crease of the original's faces a node wide reads steep and left a crack across the held floor: closed over
    # `close` metres, inside the footprint and under `below`
    k = int(round(float(spec.get('close', 6.0)) / cell))
    if k > 0:
        square = np.ones((3, 3), dtype=bool)
        shut = ndimage.binary_closing(np.pad(region, k + 1), structure=square, iterations=k)[k + 1:-k - 1, k + 1:-k - 1]
        region = ndimage.binary_fill_holes(shut) & m0 & (h0 < float(spec.get('below', np.inf)))
    # the floor's own heights: the blur over the floor alone, so the walls beside it do not lift its edge
    own = F.blur(np.where(region, h0, 0.0), s) / np.maximum(F.blur(region.astype(np.float64), s), 1e-9)
    fall = float(spec.get('fall', 12.0))
    target, _ = _Mesa._fill(np.where(region, own, 0.0), region, (fall, 3.0 * fall, 9.0 * fall), cell)
    away = F.distance_outside(region, cell)
    w = 1.0 - F.smootherstep(0.0, fall, away)
    out = h * (1.0 - w) + target * w
    spill = target - away * np.tan(np.radians(float(spec.get('spill', 30.0))))
    out = np.where(np.where(m0, h0, 0.0) >= target - float(spec.get('spill_below', 0.5)), np.maximum(out, spill), out)
    if spec.get('foot_slope') is not None:
        # (`foot_slope`, degrees; off unless named: `hold_floor_foot`)
        out = hold_floor_foot(out, w, region, np.where(m0, h0, 0.0), m1, cell, float(spec['foot_slope']))
    out = np.where(m1, out, h)
    return out, {'held_m2': float(region.sum() * cell * cell), 'moved_most_m': float(np.abs(out - h)[m1].max()) if m1.any() else 0.0}


def hold_floor_foot(out, w, region, h0, m1, cell, slope):
    """A held floor's foot (a group's `hold_floor` with `foot_slope`; off unless it names it): where the floor is
    held (`w` over 0) it rises from the kind's outline no steeper than `slope` degrees. The outline lies a cell or two
    inside the original's, where a ramp's original stands metres up (iva3scn1's `E ramp 1`, 32 degrees to its border
    on the floor: the held floor fell those metres to the outline at 43 to 53 degrees, the one place the way down was
    steeper than the original's). The cone stands only where the held floor (`region`) runs on past the kind's
    outline standing over the floor (`h0` over half a metre and under three cells of the slope: a
    road beside the outline 37 m up is no foot), and each piece of the held floor takes the cone of its
    own foot alone (`E ramp 2` runs down between walls a few tens of metres from the outline to a road on the floor
    inside it: a cone from the whole outline lowered it 40 m, and one from the walls' low fringe cut its sides)."""
    held = w >= 0.999
    lab, n = ndimage.label(held, structure=np.ones((3, 3), dtype=bool))
    tan = np.tan(np.radians(slope))
    past = ~m1 & region & (h0 > 0.5) & (h0 < 3.0 * cell * tan)
    for k in range(1, n + 1):
        piece = lab == k
        foot = past & (F.distance_outside(piece, cell) <= 3.0 * cell)
        if foot.any():
            cone = ndimage.distance_transform_edt(~foot) * cell * tan
            out = np.where(piece, np.minimum(out, cone), out)
    return out


def apart_from(points, at, within=1.0):
    """`points` (rows of model x z) less those within `within` metres of any of `at`: the markers and spawns a
    group's `ledge` stands (the kind's own rule for them, a disc of gentle ground, is not theirs)."""
    at = np.asarray(at, dtype=np.float64).reshape(-1, 2)
    keep = np.hypot(points[:, None, 0] - at[None, :, 0], points[:, None, 1] - at[None, :, 1]).min(axis=1) > within
    return points[keep]


def ledges_of(h, m1, h0, grid, spec, params, seed):
    """A group's `ledge`: a level shelf at the original's ground under each point of `at` (a spawn on a wall: gra4scn1's
    spawn 2 stands on a 51 degree face of the trench, 32 m under the top). The wall behind is cut back to `clear`
    metres from the point (an alcove whose back rises by the mesa kind's own wall, `mesa._fall`: the cap, the beds
    with their benches), and the shelf runs `radius` metres round the point (wandering by a quarter) back to it,
    falling from its edge by the same wall. The kind's rule for a point, a disc of gentle ground, dug the shelf out
    of a wall 75 degrees steep (the spawn stood 71 m lower, on 23.5 degrees). Off unless a group names it. Returns
    (heights, report)."""
    from . import mesa as _Mesa
    p = dict(_Mesa.DEFAULTS)
    p.update(params or {})
    x, z = grid.xz()
    radius = float(spec.get('radius', 22.0)) * (1.0 + 0.25 * F.fbm(x, z, F.seed_of(seed, 'ledge'), 40.0, 3))
    clear = float(spec.get('clear', 14.0))
    out = h.copy()
    rows = []
    for q in np.asarray(spec['at'], dtype=np.float64).reshape(-1, 2):
        level = float(grid.sample(h0, q[0], q[1]))
        alcove = level + _Mesa._fall(np.hypot(x - q[0], z - q[1]) - clear, 0.0, p)
        out = np.where(m1, np.minimum(out, alcove), out)
        high = m1 & (out > level + 0.5)
        if not high.any():
            raise ValueError(f'a ledge at {q.tolist()}: no ground of the group stands as high as {level:.2f} m')
        _, (jj, ii) = ndimage.distance_transform_edt(~high, return_indices=True)
        j = int(round((q[1] - grid.z0) / grid.cell))
        i = int(round((q[0] - grid.x0) / grid.cell))
        back = np.array([x[jj[j, i], ii[j, i]], z[jj[j, i], ii[j, i]]])
        # the distance from the segment between the point and the ground behind it
        d = back - q
        t = np.clip(((x - q[0]) * d[0] + (z - q[1]) * d[1]) / max(float(d @ d), 1e-9), 0.0, 1.0)
        e = np.hypot(x - q[0] - t * d[0], z - q[1] - t * d[1]) - radius
        shelf = level - np.where(e > 0.0, _Mesa._fall(e, 0.0, p), 0.0)
        out = np.where(m1, np.maximum(out, shelf), out)
        rows.append({'at': q.tolist(), 'level_m': level, 'back_m': float(np.hypot(*d)),
                     'raised_most_m': float((out - h)[m1].max())})
    return out, rows


def floor_cut_of(cut, scenes, facts, poly, only_scenes):
    """A group's `floor_cut` (scenes): the scenes whose floor lies over the reference scene's, each made its own
    variant (`--variant`) of the same field cut at its floor (gra2scn1 places `TL1GRAVB` 10 m lower than gra4scn1:
    its floor crosses the walls 10 m up). Returns (the floors that seat the group: the other scenes', the floor
    the variant is cut at, or None when this is not such a scene's variant). Off unless a group names it."""
    cut = set(cut)
    floors = [facts[s]['floors'][poly] for s in scenes if s not in cut]
    mine = sorted({facts[s]['floors'][poly] for s in (only_scenes or ()) if s in cut and s in scenes})
    if len(mine) > 1:
        raise ValueError(f'{poly}: a variant cut at one floor, and its scenes have {mine}')
    return floors, (mine[0] if mine else None)


def cut_at(h, m1, lift, cell):
    """The field cut at `lift` metres over its floor (`floor_cut`): the heights less it, the footprint where they stay
    over it, its pieces under 400 m2 let go. Returns (heights, footprint)."""
    h = h - lift
    m = m1 & (h > 0.0)
    lab, n = ndimage.label(m)
    if n > 1:
        sizes = np.asarray(ndimage.sum(m, lab, range(1, n + 1)))
        m = np.isin(lab, 1 + np.nonzero(sizes * cell * cell >= 400.0)[0])
    return np.where(m, h, 0.0), m


def stand_on_of(level, every, floors):
    """A group's `stand_on` (metres in the group's model frame; off unless a group names it: spa1scn1 to spa3scn1's four
    ice crags, free-standing on the deck `T_1IBTRE`'s level top, 107.76 m over spa3's plane and 1,997.76 m over spa1's
    and spa2's): the group's floor is that level, not a scene's plane. The heights are read over it, the outline is
    seated on it, and no skirt runs down to a lower plane (the deck is under the outline in every scene). Refused
    when the original's lowest corner is not on the level (within 5 cm), or a scene's plane lies over it. Returns
    (the reference floor, the lowest floor, the plinth)."""
    level = float(level)
    low = float(every[:, :, 1].min())
    if abs(low - level) > 0.05:
        raise ValueError(f'stand_on {level:.2f} m: the original\'s lowest corner is at {low:.2f} m, not on that level')
    if floors and max(floors) > level + 1e-6:
        raise ValueError(f'stand_on {level:.2f} m: a scene\'s floor ({max(floors):.2f} m) lies over the level')
    return level, level, 0.0


TERRACE = {
    # a group's `terrace` (off unless it names one): gra1scn1's TL1GRAVA, a town's plateau held level at the
    # original's height (`level`, metres over the floor; None: the height most of its level ground stands at, to the
    # centimetre), the original's ground at or over it (`level_tolerance`) its body, the level pieces of it larger than
    # `level_least` square metres its table
    'level': None,
    'level_tolerance': 0.05,
    'level_least': 2000.0,
    # where the original falls from the body's edge in faces of `steep` degrees or more (within `probe` metres outside
    # it, no more than `wall` + 3 metres under the level) its rim is a wall's: a step of `wall` metres. Its zone runs
    # `zone` metres from those faces, easing out over `zone_fall`; the kind reads the body there sunk by `wall` (its
    # apron then meets the wall's foot, not a blur of the step)
    'wall': 10.0,
    'steep': 40.0,
    'probe': 8.0,
    'zone': 12.0,
    'zone_fall': 10.0,
    # the wall, as the butte kind's cliffs (wol's tables' beds scaled to 10 m): beds (thickness m, face degrees,
    # ledge share), the ledges up to `ledge_width` m wide (narrower than wol's scaled 1.5 m: those made of the wall a
    # stair a walk on a 1 m raster climbed at 44 degrees), pinching out, sloping `ledge_slope`; under the beds
    # `low_slope`
    'beds': [[2.4, 84.0, 0.5], [1.5, 78.0, 1.0], [2.8, 82.0, 0.7], [1.25, 76.0, 1.1], [2.05, 80.0, 0.8]],
    'band_wander': 0.3,
    'band_wavelength': 70.0,
    'ledge_width': 0.6,
    'ledge_share': 0.6,
    'ledge_wavelength': 45.0,
    'ledge_slope': 24.0,
    'low_slope': 76.0,
    # its rim: drawn back `rim_retreat` m, wandering `rim_wander` m, stepped `joint_step` m on blocks `joint_size` m
    # across (none of it within `still` metres of a structure or a marker on the body); weathered round by `rim_round`
    # m over `rim_round_width` m
    'rim_retreat': 1.0,
    'rim_wander': 1.5,
    'rim_wavelength': 50.0,
    'joint_size': 12.0,
    'joint_step': 1.2,
    'joint_turn': 24.0,
    'rim_round': 0.5,
    'rim_round_width': 3.0,
    # the body held: exactly level on its table within `still` metres of what stands on it, the table at its level
    # and the rest of the body at least at it, eased into the kind's ground over `fall` metres where its edge is no
    # wall (a ramp, a slope that runs on down)
    'still': 12.0,
    'fall': 12.0,
    # `ramp` (off unless named: `TERRACE_RAMP`'s keys): the original's way up onto the table held (`terrace_ramp_of`)
    'ramp': None,
    # `points` (off unless named: `TERRACE_POINTS`'s keys): the original's ground kept round a marker or spawn off
    # the body (`terrace_points_of`)
    'points': None,
    # `foot` (off unless named: `TERRACE_FOOT`'s keys): the wall's foot on the original's apron (`terrace_foot_of`)
    'foot': None,
}

TERRACE_FOOT = {
    # in the wall's zone, off the body, the ground no lower than the original's there less `below` metres (the
    # original's own step taken down to the wall's foot, blurred `sigma` metres): the kind's rain and blur left the
    # apron at the wall's foot 2 to 7 m under the original's, the wall standing 13 to 17 m
    'below': 0.3,
    'sigma': 3.0,
}


def terrace_foot_of(h, m1, grid, parts, spec):
    """A terrace's `foot` (off unless named: `TERRACE_FOOT`): in the wall's zone, off the body, the ground raised to
    the original's apron less `below` where the kind left it lower, eased by the zone's weight. Returns (heights, the
    most it raised)."""
    spec = {**TERRACE_FOOT, **spec}
    level, wall = parts['level'], float(parts['spec']['wall'])
    low = np.minimum(parts['ground'], level - wall)
    floor_h = F.blur(np.where(parts['m0'], low, 0.0), float(spec['sigma']) / grid.cell) - float(spec['below'])
    w = np.where(m1 & ~parts['body'], parts['w_wall'], 0.0)
    out = np.maximum(h, h + (floor_h - h) * w)
    return out, float((out - h).max())

TERRACE_RAMP = {
    # the original's gentle ground under the table joined to its edges that are no wall (gra1scn1's north ramp, the
    # one way up): its faces under `slope` degrees within `reach` metres of such an edge, the pieces that touch it,
    # held at the original's heights blurred over it alone by `sigma` metres, with a relief of `relief` metres at
    # `relief_wavelength`, eased into the kind's ground over `fall` metres outside it; from the outline it rises no
    # steeper than `foot_slope` degrees (the border on the floor, seated, and the way on from it no steeper than the
    # original's)
    'slope': 30.0,
    'reach': 130.0,
    'sigma': 6.0,
    'relief': 0.4,
    'relief_wavelength': 40.0,
    'fall': 15.0,
    'foot_slope': 20.0,
}

TERRACE_POINTS = {
    # round a marker or spawn off the body (on the apron beside a wall): the original's ground, no further from the
    # point's own height than a cone of `slope` degrees allows, within `inner` metres, eased out over `fall`. Where
    # the original stands a face steeper than `slope` within `inner` of the point (a spawn at a wall's very foot),
    # the rule cannot be had there without cutting the wall back, and the original's own ground is kept within
    # `keep_inner` metres instead
    'inner': 12.0,
    'fall': 12.0,
    'slope': 19.0,
    'keep_inner': 6.0,
}


def terrace_ramp_of(parts, grid, spec):
    """A terrace's `ramp` (off unless named: `TERRACE_RAMP`): the original's way up onto the table, which the kind's
    ridges and roughness steepened past the original's walk (gra1scn1's north ramp, 20.4 degrees at its worst).
    Returns (its plan, its heights, the weight in [0, 1] they are held by, before the outline's ease)."""
    spec = {**TERRACE_RAMP, **spec}
    cell = grid.cell
    ground, m0, body, table, w_wall = parts['ground'], parts['m0'], parts['body'], parts['table'], parts['w_wall']
    # (the table's level ground stops a node or two short of its edge, where the slope's own reading leans)
    edge = ndimage.binary_dilation(table, iterations=3) & ~body & m0 & (w_wall < 0.5)
    if not edge.any():
        raise ValueError('terrace ramp: the table has no edge that is no wall')
    near = ndimage.distance_transform_edt(~edge) * cell
    cand = m0 & ~body & (parts['slope0'] < float(spec['slope'])) & (near <= float(spec['reach']))
    lab, n = ndimage.label(cand)
    touching = set(np.unique(lab[edge & cand])) - {0}
    region = np.isin(lab, sorted(touching)) if touching else np.zeros_like(m0)
    s = float(spec['sigma']) / cell
    own = F.blur(np.where(region, ground, 0.0), s) / np.maximum(F.blur(region.astype(np.float64), s), 1e-9)
    # (the original's own heights at the table's edge, eased into the blur over twice `sigma`: the blur rounds the
    # rim of a level table down by a metre, a step up onto the held table)
    raw = 1.0 - F.smoothstep(0.0, 2.0 * float(spec['sigma']), near)
    own = np.where(region, own * (1.0 - raw) + ground * raw, own)
    x, z = grid.xz()
    target = own + float(spec['relief']) * 1.6 * F.fbm(x, z, 7311, float(spec['relief_wavelength']), 3)
    w = np.where(m0, 1.0 - F.smootherstep(0.0, float(spec['fall']), F.distance_outside(region, cell)), 0.0)
    return region, target, w


def terrace_points_of(h, grid, parts, points, spec):
    """A terrace's `points` (off unless named: `TERRACE_POINTS`): round each marker or spawn off the body the
    original's ground kept, held within a cone of `slope` degrees from the point's own height (gra1scn1's spawn 3
    stands on 22.8 degrees at the wall's foot; the kind's ground lay 6 m under it there). Returns (heights, the
    points' heights before and after)."""
    spec = {**TERRACE_POINTS, **spec}
    cell = grid.cell
    x, z = grid.xz()
    ground = parts['ground']
    tan = np.tan(np.radians(float(spec['slope'])))
    reach = float(spec['inner']) + float(spec['fall'])
    k = int(np.ceil(reach / cell)) + 2
    out = h.copy()
    rows = []
    for qx, qz in points:
        ci, cj = int(round((qx - grid.x0) / cell)), int(round((qz - grid.z0) / cell))
        win = (slice(max(cj - k, 0), cj + k + 1), slice(max(ci - k, 0), ci + k + 1))
        r = np.hypot(x[win] - qx, z[win] - qz)
        at = float(grid.sample(ground, qx, qz))
        kept = float(parts['slope0'][win][r <= float(spec['inner'])].max()) > float(spec['slope'])
        if kept:
            # (a wall within reach in the original: its own ground kept, the wall with it)
            target = ground[win]
            w = 1.0 - F.smootherstep(float(spec['keep_inner']), float(spec['keep_inner']) + float(spec['fall']), r)
        else:
            # (the original's ground in a cone of the slope round the point's height, never higher than the cone at
            # `inner`, then no face steeper than the slope within the window: ground only taken away, the point and
            # the window's edge held)
            target = at + np.clip(ground[win] - at, -r * tan, r * tan)
            target = np.minimum(target, at + float(spec['inner']) * tan)
            fixed = (r > reach) | (r <= 0.5 * cell)
            target = F.slope_cap(target, fixed, np.full(target.shape, float(spec['slope'])), cell)
            w = 1.0 - F.smootherstep(float(spec['inner']), reach, r)
        before = float(grid.sample(out, qx, qz))
        out[win] = out[win] * (1.0 - w) + target * w
        rows.append({'at': [float(qx), float(qz)], 'original_m': at, 'before_m': before,
                     'after_m': float(grid.sample(out, qx, qz)), 'original_kept': kept})
    return out, rows


def terrace_input(h0, m0, grid, spec):
    """A group's `terrace` (off unless it names one: gra1scn1's TL1GRAVA, a crescent plateau a town stands on, held
    level, behind a 10 m wall, an apron below it and a cone rising from it), the kind's side: what of the original is
    the body, its table and its walls (`TERRACE`), and the original's heights as the kind is to read them, the body
    sunk by `wall` near its walls (the kind's blur would otherwise stand its apron half up the step). Returns (the
    heights for the kind, the parts `terrace_of` takes)."""
    spec = {**TERRACE, **spec}
    cell = grid.cell
    ground = np.where(m0, h0, 0.0)
    slope0 = F.slope_degrees(ground, cell)
    level = spec['level']
    if level is None:
        flat = m0 & (slope0 < 0.5) & (ground > 0.5)
        values, counts = np.unique(np.round(ground[flat], 2), return_counts=True)
        level = float(values[np.argmax(counts)])
    level = float(level)
    tol = float(spec['level_tolerance'])
    body = m0 & (ground >= level - tol)
    table = body & (np.abs(ground - level) < tol) & (slope0 < 1.0)
    lab, n = ndimage.label(table)
    if n:
        sizes = np.asarray(ndimage.sum(table, lab, range(1, n + 1))) * cell * cell
        table = np.isin(lab, 1 + np.nonzero(sizes >= float(spec['level_least']))[0])
    if not table.any():
        raise ValueError(f'terrace: no level ground of {spec["level_least"]:.0f} m2 at {level:.2f} m')
    steep = (m0 & ~body & (slope0 >= float(spec['steep'])) & (F.distance_outside(body, cell) <= float(spec['probe']))
             & (ground >= level - float(spec['wall']) - 3.0))
    near = ndimage.distance_transform_edt(~steep) * cell if steep.any() else np.full(ground.shape, np.inf)
    w_wall = 1.0 - F.smootherstep(float(spec['zone']), float(spec['zone']) + float(spec['zone_fall']), near)
    # (the step's own faces too: whatever stands over the wall's foot there is taken down to it)
    sink = w_wall * np.clip(ground - (level - float(spec['wall'])), 0.0, float(spec['wall']))
    h_in = np.where(m0, np.maximum(h0 - sink, 0.0), h0)
    return h_in, {'spec': spec, 'level': level, 'body': body, 'table': table, 'steep': steep, 'w_wall': w_wall,
                  'ground': ground, 'm0': m0, 'slope0': slope0}


def terrace_of(h, m1, grid, parts, seed, pads, points):
    """A group's `terrace`, after the kind (`terrace_input` says what it is): the table held at its level (exactly
    within `still` metres of what stands on it), the rest of the body at least at it, both eased into the kind's
    ground over `fall` metres where the body's edge is no wall; where it is, a wall of `wall` metres of bedded rock
    (the butte kind's cliffs: `butte._fall`) from a rim drawn back and broken on joints (never within `still`
    metres of a structure, marker or spawn), its foot on the kind's apron. Returns (heights, report)."""
    spec = parts['spec']
    cell = grid.cell
    x, z = grid.xz()
    level, body, table, w_wall = parts['level'], parts['body'], parts['table'], parts['w_wall']
    sd = F.seed_of(seed, 'terrace')
    tan = lambda degrees: np.tan(np.radians(degrees))
    # what stands on the body: no rim drawn back near it, the table exactly level round it
    marks = np.zeros(body.shape, dtype=bool)
    off_body = []
    for q in list(pads) + list(points):
        q = np.asarray(q, dtype=np.float64).reshape(-1, 2)
        i = np.clip(np.round((q[:, 0] - grid.x0) / cell).astype(int), 0, grid.nx - 1)
        j = np.clip(np.round((q[:, 1] - grid.z0) / cell).astype(int), 0, grid.nz - 1)
        marks[j, i] = True
    for q in points:
        q = np.asarray(q, dtype=np.float64).reshape(-1, 2)
        i = np.clip(np.round((q[:, 0] - grid.x0) / cell).astype(int), 0, grid.nx - 1)
        j = np.clip(np.round((q[:, 1] - grid.z0) / cell).astype(int), 0, grid.nz - 1)
        off_body.extend(q[~body[j, i]].tolist())
    still = float(spec['still'])
    near_things = ndimage.distance_transform_edt(~marks) * cell if marks.any() else np.full(body.shape, np.inf)
    free = F.smoothstep(still, 2.0 * still, near_things)
    # the rim: drawn back, wandering, stepped on joints
    wander = F.fbm(x, z, sd + 1, float(spec['rim_wavelength']), 3)
    xj, zj = F.warp(x, z, sd + 2, 60.0, 2.0)
    joint = Butte._blocks(xj, zj, sd + 3, float(spec['joint_size']), float(spec['joint_turn']))
    back = (float(spec['rim_retreat']) + float(spec['rim_wander']) * 1.6 * wander) * free \
        + float(spec['joint_step']) * joint * free
    e_r = F.distance_outside(body, cell) - F.distance_inside(body, cell) + back
    # the beds and their ledges, as the butte kind's
    band = lambda k: 1.0 + float(spec['band_wander']) * 1.6 * F.fbm(x, z, sd + 30 + k, float(spec['band_wavelength']), 3)
    ledge = lambda k: float(spec['ledge_width']) * F.smoothstep(
        -0.15, 0.35, F.fbm(x, z, sd + 40 + k, float(spec['ledge_wavelength']), 3) + (float(spec['ledge_share']) - 0.5))
    beds = []
    for k, (thick, steep, wide) in enumerate(spec['beds']):
        beds.append((thick * band(k) / tan(steep), tan(steep)))
        beds.append((wide * ledge(k), tan(float(spec['ledge_slope']))))
    # the run the beds take (at their mean)
    run = sum(thick / tan(steep) + wide * float(spec['ledge_width']) * 0.6 for thick, steep, wide in spec['beds'])
    fall = Butte._fall(np.maximum(e_r, 0.0), beds, tan(float(spec['low_slope'])))
    rw = float(spec['rim_round_width'])
    rounding = float(spec['rim_round']) * free * np.clip(1.0 + e_r / rw, 0.0, 1.0) ** 2
    wall_h = np.where(e_r > -rw, level - rounding - fall, np.inf)
    # the body's ground: the table at its level, the rest at least at it, eased into the kind's at edges no wall's
    edge_out = ndimage.binary_dilation(body) & ~body & (w_wall < 0.5)
    ramp_report = None
    if spec.get('ramp') is not None:
        # (a terrace's `ramp`, off unless named: the way up held; the table held whole to its edge there)
        ramp, ramp_h, ramp_w = terrace_ramp_of(parts, grid, spec['ramp'])
        # (the way's own ground out to a metre or two inside the original's edge, where the kind's outline was drawn
        # in: a foot drawn 8 m in stood the way 3 to 7 m under the original's all the way up, its piers in the air)
        grow = ramp & parts['m0'] & ~m1 & (F.distance_inside(parts['m0'], cell) >= max(1.0, 2.0 * cell))
        m1 = m1 | grow
        inside = F.distance_inside(m1, cell)
        foot_tan = np.tan(np.radians(float({**TERRACE_RAMP, **spec['ramp']}['foot_slope'])))
        ramp_h = np.minimum(ramp_h, inside * foot_tan) * F.smoothstep(0.0, 2.0, inside)
        h = np.where(m1, h * (1.0 - ramp_w) + ramp_h * ramp_w, h)
        edge_out &= ~ndimage.binary_dilation(ramp, iterations=2)
        ramp_report = {'ramp_m2': float(ramp.sum() * cell * cell), 'outline_grown_m2': float(grow.sum() * cell * cell)}
    foot_report = None
    if spec.get('foot') is not None:
        # (a terrace's `foot`, off unless named: the wall's foot on the original's apron)
        h, foot_report = terrace_foot_of(h, m1, grid, parts, spec['foot'])
    from_edge = ndimage.distance_transform_edt(~edge_out) * cell if edge_out.any() else np.full(body.shape, np.inf)
    hold = F.smootherstep(0.0, float(spec['fall']), from_edge)
    hold = np.maximum(hold, table & (near_things < still))
    target = np.where(table, level, np.maximum(h, level))
    h_body = h * (1.0 - hold) + target * hold
    plain = np.where(body, h_body, h)
    walled = np.maximum(h, np.minimum(np.where(body, h_body, np.inf), wall_h))
    out = plain + (walled - plain) * w_wall
    points_report = None
    if spec.get('points') is not None and off_body:
        # (a terrace's `points`, off unless named: the original's ground round a marker or spawn off the body)
        out, points_report = terrace_points_of(out, grid, parts, off_body, spec['points'])
    out = np.where(m1, np.maximum(out, 0.0), h)
    still_table = table & (near_things < still) & m1
    report = {'level_m': level, 'body_m2': float(body.sum() * cell * cell), 'table_m2': float(table.sum() * cell * cell),
              'wall_faces_m2': float(parts['steep'].sum() * cell * cell),
              'wall_zone_m2': float(((w_wall > 0.5) & m1).sum() * cell * cell),
              'still_m2': float(still_table.sum() * cell * cell),
              'still_off_level_most_m': float(np.abs(out - level)[still_table].max()) if still_table.any() else 0.0,
              'beds_run_m': float(run), **({'ramp': ramp_report} if ramp_report else {}),
              **({'points': points_report} if points_report else {}),
              **({'foot_raised_most_m': foot_report} if foot_report is not None else {})}
    return out, m1, report


CRATER_TOP = {
    # a group's `crater_top` (off unless it names one): a crater in a summit (gra1scn1's cone, a square pit in its
    # top). Its middle `at` (x, z on the group's grid; None: the middle of the original's highest level ground, its
    # pit's floor), its floor `floor` (metres over the floor; None: the pit floor's), the floor's radius (None: of a
    # disc of the pit floor's area) and the crest's (None: the floor's and the run of a wall of `wall_slope` degrees
    # from the floor up to `crest`, metres over the floor; None: the original's summit). The crest stands at the
    # kind's own ground there (the summit it grew over the filled pit), so the faces walked to it stay walked
    'at': None,
    'floor': None,
    'crest': None,
    'floor_radius': None,
    'crest_radius': None,
    'wall_slope': 55.0,
    # the pit's level ground: higher than this share of the summit, flatter than `flat` degrees
    'high': 0.6,
    'flat': 0.5,
    # the pit filled for the kind to `fill` (metres over the floor; None: the original's median round the crest's
    # radius) inside the crest's radius, and with `fill_slope` (degrees; None: off) on outward as a cone of that slope
    # wherever it stands over the original, `fill_reach` metres past the crest at most (None: as far as it stands
    # over it) (the kind's blur and rain round a level disc down by tens of metres at its edge, where the crest is to
    # stand)
    'fill': None,
    'fill_slope': None,
    'fill_reach': None,
    'fill_fall': 55.0,
    # `hold` (off unless named: `CRATER_HOLD`'s keys): the filled summit held as the kind's `keep` round the crest
    'hold': None,
    # `cone` (off unless named: `CRATER_CONE`'s keys): after the kind, the cone the original's own form, smoothed,
    # with the kind's detail on it (`crater_cone_of`), and the crater cut in that
    'cone': None,
    # the round's wander: radii by this share, the floor dished `floor_dish` metres to its edge, roughness
    # `rough_amp` m at `rough_wavelength` m on the wall and the rim
    'radius_wander': 0.08,
    'lobes': 1.6,
    'floor_dish': 1.5,
    'rough_amp': 0.8,
    'rough_wavelength': 12.0,
}


CRATER_HOLD = {
    # the filled summit, blurred `blur` metres, held whole within `reach` metres outside the crest's radius and eased
    # into the kind's ground over `fall` (gra1scn1's cone: the kind's ridges and rain left the ground round the crest
    # 15 to 30 m under the summit, so the crater's crest stood at 146 to 171 m against the original's 170 to 179)
    'reach': 10.0,
    'fall': 40.0,
    'blur': 8.0,
}


def crater_top_hold(h_in, m0, r, rc, cell, spec):
    """A crater's `hold` (off unless named: `CRATER_HOLD`): the weight the kind keeps its input by round the
    crest, and that input blurred there. Returns (heights, weight)."""
    spec = {**CRATER_HOLD, **spec}
    w = np.where(m0, 1.0 - F.smootherstep(rc + float(spec['reach']), rc + float(spec['reach']) + float(spec['fall']), r), 0.0)
    soft = F.blur(h_in, float(spec['blur']) / cell)
    return np.where(m0, h_in * (1.0 - w) + soft * w, h_in), w


def crater_top_input(h0, m0, grid, spec):
    """A group's `crater_top` (off unless it names one), the kind's side: the pit (`CRATER_TOP`) found and filled to
    the original's ground round its crest, so the kind grows a cone over it (its blur would otherwise sag the top
    into the pit). Returns (the heights for the kind, what `crater_top_of` takes)."""
    spec = {**CRATER_TOP, **spec}
    cell = grid.cell
    x, z = grid.xz()
    ground = np.where(m0, h0, 0.0)
    top0 = float(ground.max())
    pit = m0 & (ground > float(spec['high']) * top0) & (F.slope_degrees(ground, cell) < float(spec['flat']))
    lab, n = ndimage.label(pit)
    # (a hollow: the ground round it stands higher; the largest such)
    best, size = 0, 0
    for k in range(1, n + 1):
        piece = lab == k
        around = ndimage.binary_dilation(piece, iterations=3) & ~piece & m0
        if around.any() and float(ground[around].mean()) > float(ground[piece].mean()) + 1.0 and piece.sum() > size:
            best, size = k, int(piece.sum())
    if best == 0:
        raise ValueError('crater_top: no level hollow high on the summit')
    pit = lab == best
    at = spec['at'] if spec['at'] is not None else (float(x[pit].mean()), float(z[pit].mean()))
    floor = float(spec['floor']) if spec['floor'] is not None else float(np.median(ground[pit]))
    crest = float(spec['crest']) if spec['crest'] is not None else top0
    rf = float(spec['floor_radius']) if spec['floor_radius'] is not None else float(np.sqrt(pit.sum() * cell * cell / np.pi))
    rc = (float(spec['crest_radius']) if spec['crest_radius'] is not None
          else rf + (crest - floor) / np.tan(np.radians(float(spec['wall_slope']))))
    r = np.hypot(x - at[0], z - at[1])
    ring = m0 & (np.abs(r - rc) < 2.0 * cell)
    if spec['fill'] is not None:
        fill = float(spec['fill'])
    else:
        fill = float(np.median(ground[ring])) if ring.any() else crest
    if spec['fill_slope'] is not None:
        out_d = np.maximum(r - rc, 0.0)
        cone_h = fill - out_d * np.tan(np.radians(float(spec['fill_slope'])))
        if spec.get('fill_reach') is not None:
            # (`fill_reach`: the cone runs that far out from the crest, then falls away at `fill_fall` degrees under
            # the original)
            cone_h = cone_h - np.maximum(out_d - float(spec['fill_reach']), 0.0) * np.tan(np.radians(float(spec['fill_fall'])))
        h_in = np.where(m0, np.maximum(h0, cone_h), h0)
    else:
        h_in = np.where(m0 & (r <= rc), np.maximum(h0, fill), h0)
    keep = None
    if spec.get('hold') is not None:
        h_in, keep = crater_top_hold(h_in, m0, r, rc, cell, spec['hold'])
    return h_in, {'spec': spec, 'at': [float(at[0]), float(at[1])], 'floor': floor, 'crest': crest,
                  'floor_radius': rf, 'crest_radius': rc, 'fill': fill, 'keep': keep}


def crater_top_of(h, m1, grid, parts, seed):
    """A group's `crater_top`, after the kind (`crater_top_input`): a natural crater cut in the summit, lut1's
    craters' look (`crater.py`: a round rim wandering in line, roughness strongest on the rim): a dished floor at
    `floor` out to the floor's radius and a steep wall up to the crest at the crest's radius, the crest the kind's
    own ground there on each bearing (so it wanders in height as the summit does, and the faces walked to it meet
    it with no lip or step). Outside the crest the kind's ground. Returns (heights, report)."""
    spec = parts['spec']
    cell = grid.cell
    x, z = grid.xz()
    sd = F.seed_of(seed, 'crater top')
    cx, cz = parts['at']
    theta = np.arange(C.BEARINGS) * (2 * np.pi / C.BEARINGS)
    rw = float(spec['radius_wander'])
    rf_b = parts['floor_radius'] * (1.0 + rw * C._ring_noise(theta, sd + 1, float(spec['lobes'])))
    rc_b = parts['crest_radius'] * (1.0 + rw * C._ring_noise(theta, sd + 2, float(spec['lobes'])))
    # the kind's own ground at the crest, on each bearing
    hc_b = ndimage.map_coordinates(h, [(cz + rc_b * np.sin(theta) - grid.z0) / cell,
                                       (cx + rc_b * np.cos(theta) - grid.x0) / cell], order=1, mode='nearest')
    # (the wall as steep where the crest is low: the floor reaches out to the foot of a wall of `wall_slope` degrees
    # from the crest down, never nearer the middle than the floor's own radius; a low crest with the floor's radius
    # had a wall of 30 degrees, a way into the crater)
    run_b = np.maximum(hc_b - parts['floor'] - float(spec['floor_dish']), 0.0) / np.tan(np.radians(float(spec['wall_slope'])))
    rf_b = np.clip(rc_b - run_b, rf_b, 0.85 * rc_b)
    dx, dz = x - cx, z - cz
    r = np.hypot(dx, dz)
    b = (np.arctan2(dz, dx) % (2 * np.pi)) * (C.BEARINGS / (2 * np.pi))
    b0 = np.floor(b).astype(int) % C.BEARINGS
    b1 = (b0 + 1) % C.BEARINGS
    w = b - np.floor(b)
    at_b = lambda curve: curve[b0] * (1 - w) + curve[b1] * w
    rf, rc, hc = at_b(rf_b), at_b(rc_b), at_b(hc_b)
    floor = parts['floor']
    bowl = floor + float(spec['floor_dish']) * np.clip(r / np.maximum(rf, 1e-6), 0.0, 1.0) ** 2
    edge = floor + float(spec['floor_dish'])
    s = np.clip((r - rf) / np.maximum(rc - rf, 1e-6), 0.0, 1.0)
    wall = edge + (hc - edge) * F.smoothstep(0.0, 1.0, s)
    inner = np.where(r <= rf, bowl, wall)
    rough = float(spec['rough_amp']) * F.fbm(x, z, sd + 5, float(spec['rough_wavelength']), 3)
    # (roughness on the inner wall, none at the crest's own line, where the kind's ground goes on outward)
    on_wall = F.smoothstep(0.1, 0.4, s) * (1.0 - F.smoothstep(0.8, 1.0, s))
    out = np.where(r < rc, inner + rough * on_wall, h)
    out = np.where(m1, np.maximum(out, 0.0), h)
    report = {'at': parts['at'], 'floor_m': floor, 'crest_m': float(hc_b.max()), 'crest_least_m': float(hc_b.min()),
              'crest_median_m': float(np.median(hc_b)), 'floor_radius_m': float(parts['floor_radius']),
              'crest_radius_m': float(parts['crest_radius']), 'fill_m': parts['fill']}
    return out, report


CRATER_CONE = {
    # a crater's `cone` (off unless named: gra1scn1's cone, its second take): the kind left a convex dome there (the
    # fill's 33 degree cone over a pyramid of 40 to 45, its flank held at 37 by the walk's caps); after the kind the
    # cone is the original's own form, smoothed, with the kind's detail on it a few metres deep. The cone: the
    # original's ground at or over `above` metres (over the floor), within `reach` metres of the crater's middle, and
    # the pit; eased into the kind's ground over `fall` metres outside it
    'above': 70.0,
    'reach': 240.0,
    'fall': 20.0,
    # the original's crest round the pit: on each bearing its highest ground from `crest_from` to `crest_to` metres
    # out, its radius, height and flank (the fall over `flank` metres outside it) smoothed round the bearings by
    # `crest_round` degrees
    'crest_from': 15.0,
    'crest_to': 80.0,
    'crest_round': 6.0,
    'flank': 20.0,
    # the original smoothed by `blur` metres (the facets' creases go), its pit first filled by the flank run on
    # inward, so the crest is not blurred down; inside the crest the ground falls toward the crater at `lip_slope`
    # degrees
    'blur': 10.0,
    'lip_slope': 35.0,
    # the kind's own detail laid on: its ground less its blur by `relief_length` metres, times `relief`, no more than
    # `relief_most` metres either way, none at the crest and all of it `relief_in` metres out from it
    'relief': 1.0,
    'relief_length': 20.0,
    'relief_most': 4.0,
    'relief_in': 15.0,
    # and `relief_gentle` of it where the smoothed face is gentler than `gentle` degrees (eased over `gentle_ease`):
    # the faces a Mech walks to the crest keep their way up
    'relief_gentle': 1.0,
    'gentle': 34.0,
    'gentle_ease': 4.0,
    # the smoothed form read through a slow warp of `wander` metres at `wander_wavelength` (0: none), round the cone
    # alone (along its contours), so its arêtes wander and its faces stand where they stood; none at the crest, all
    # of it `relief_in` metres out from it
    'wander': 0.0,
    'wander_wavelength': 120.0,
    # the crater then cut with these in place of the group's `crater_top` values (`crest_radius`, `floor_radius`,
    # `radius_wander`; the kind read the group's own), so its crest lies inside the original's
    'crater': {},
}


def crater_cone_of(h, m1, h0, m0, grid, parts, spec, seed):
    """A crater's `cone` (off unless named: `CRATER_CONE`), after the kind and before the crater is cut
    (`crater_top_of`): within the cone the ground is the original's, smoothed, its crest kept, with the kind's detail
    on it. Returns (heights, the parts the crater is cut by, report)."""
    spec = {**CRATER_CONE, **spec}
    cell = grid.cell
    x, z = grid.xz()
    cx, cz = parts['at']
    ground0 = np.where(m0, h0, 0.0)
    nb = 720
    theta = np.arange(nb) * (2 * np.pi / nb)
    rs = np.arange(float(spec['crest_from']), float(spec['crest_to']) + 0.25 * cell, 0.5 * cell)

    def along(field, radii):
        # (the field on each bearing at the given radii: one per bearing, or a row of them for every bearing)
        rr = np.broadcast_to(radii, (nb,) + np.shape(radii)[1:]) if np.ndim(radii) else np.full(nb, radii)
        tt = theta.reshape((nb,) + (1,) * (rr.ndim - 1))
        return ndimage.map_coordinates(field, [(cz + rr * np.sin(tt) - grid.z0) / cell,
                                               (cx + rr * np.cos(tt) - grid.x0) / cell], order=1, mode='nearest')

    polar = along(ground0, np.broadcast_to(rs, (nb, len(rs))))
    crest_r = rs[np.argmax(polar, axis=1)]
    crest_h = polar.max(axis=1)
    fall_b = (crest_h - along(ground0, crest_r + float(spec['flank']))) / float(spec['flank'])
    sigma = float(spec['crest_round']) / (360.0 / nb)
    crest_r = ndimage.gaussian_filter1d(crest_r, sigma, mode='wrap')
    fall_b = np.clip(ndimage.gaussian_filter1d(fall_b, sigma, mode='wrap'), 0.0, np.tan(np.radians(60.0)))
    crest_h = ndimage.gaussian_filter1d(crest_h, sigma, mode='wrap')
    r = np.hypot(x - cx, z - cz)
    b = (np.arctan2(z - cz, x - cx) % (2 * np.pi)) * (nb / (2 * np.pi))
    b0 = np.floor(b).astype(int) % nb
    b1 = (b0 + 1) % nb
    w_b = b - np.floor(b)
    at_b = lambda curve: curve[b0] * (1 - w_b) + curve[b1] * w_b
    cr, ch, fl = at_b(crest_r), at_b(crest_h), at_b(fall_b)
    # the pit filled by the flank run on inward, then smoothed: a plane stays a plane under the blur, so the crest
    # holds its height and the facets' creases go
    filled = np.where(m0 & (r < cr), ch + (cr - r) * fl, ground0)
    # (never over the crest's own height on its bearing: where the ground outside the crest is not one plane, the
    # flank run on inward stands a little over it, and the blur would lift the crest by that)
    smooth = np.minimum(F.blur(filled, float(spec['blur']) / cell), ch)
    out_from_crest = F.smoothstep(0.0, float(spec['relief_in']), r - cr)
    if float(spec['wander']) > 0.0:
        xw, zw = F.warp(x, z, F.seed_of(seed, 'crater cone'), float(spec['wander_wavelength']),
                        float(spec['wander']))
        # (round the cone only, along its contours: the arêtes and gullies bend, the faces keep their heights)
        tx, tz = -(z - cz) / np.maximum(r, 1e-6), (x - cx) / np.maximum(r, 1e-6)
        along_t = ((xw - x) * tx + (zw - z) * tz) * out_from_crest
        xw, zw = x + along_t * tx, z + along_t * tz
        smooth = ndimage.map_coordinates(smooth, [(zw - grid.z0) / cell, (xw - grid.x0) / cell], order=1,
                                         mode='nearest')
    # inside the crest: down toward the crater from the smoothed crest's own height on each bearing
    crest_s_b = along(smooth, crest_r)
    crest_s = at_b(crest_s_b)
    target = np.where(r < cr, crest_s - (cr - r) * np.tan(np.radians(float(spec['lip_slope']))), smooth)
    # the kind's own detail on it (less of it on the gentle faces, the way up)
    detail = np.clip(h - F.blur(h, float(spec['relief_length']) / cell), -float(spec['relief_most']),
                     float(spec['relief_most']))
    steep = F.smoothstep(float(spec['gentle']) - float(spec['gentle_ease']), float(spec['gentle']),
                         F.slope_degrees(F.blur(smooth, 4.0 / cell), cell))
    share = float(spec['relief_gentle']) + (1.0 - float(spec['relief_gentle'])) * steep
    detail = detail * float(spec['relief']) * share * out_from_crest
    body = m0 & (((ground0 >= float(spec['above'])) & (r <= float(spec['reach']))) | (r < cr))
    w = 1.0 - F.smootherstep(0.0, float(spec['fall']), F.distance_outside(body, cell))
    w = np.where(m1, w, 0.0)
    out = np.where(m1, h * (1.0 - w) + (target + detail) * w, h)
    cut = dict(parts)
    crater = dict(spec.get('crater') or {})
    if 'radius_wander' in crater:
        cut['spec'] = {**parts['spec'], 'radius_wander': float(crater['radius_wander'])}
    for key in ('crest_radius', 'floor_radius'):
        if key in crater:
            cut[key] = float(crater[key])
    changed = w > 0.0
    report = {'crest_radius_m': [float(crest_r.min()), float(np.median(crest_r)), float(crest_r.max())],
              'crest_m': [float(crest_h.min()), float(np.median(crest_h)), float(crest_h.max())],
              'crest_smoothed_m': [float(crest_s_b.min()), float(np.median(crest_s_b)), float(crest_s_b.max())],
              'cone_m2': float((w >= 0.999).sum() * cell * cell), 'eased_m2': float((changed & (w < 0.999)).sum() * cell * cell),
              'raised_most_m': float((out - h)[changed].max()) if changed.any() else 0.0,
              'lowered_most_m': float((h - out)[changed].max()) if changed.any() else 0.0,
              'detail_most_m': float(np.abs(detail)[w > 0.5].max()) if (w > 0.5).any() else 0.0,
              'crater': {k: cut[k] for k in ('crest_radius', 'floor_radius')}}
    return out, cut, report


SEAT = {
    # a group's `seat` (off unless it names one: iva3scn1 and iva5scn1's TL1IVAME and TL1IVAMF, a dead-level plateau
    # 258 m up walled to the floor all round, hills standing on it). The plateau is the original's ground at or over
    # `level` (metres over the floor; None: the height most of its level ground stands at, to the centimetre) less
    # `tolerance`; the hills the pieces of it standing more than `over` metres over the level and larger than `least`
    # square metres. The kind (the mesa) reads the plateau cut down to the level and handed to it by name
    'level': None,
    'tolerance': 0.05,
    'over': 0.5,
    'least': 2000.0,
    # each hill made by the mountain kind as if the level were its floor (its foot eased to the level, its height
    # measured from there, its footprint its own piece), in the recipe's `mountain` style `style`, or a hill's own:
    # `hills`, rows of {"at": [x, z] on the group's frame, any node of its piece; "style"; "params"}; `params` laid
    # over every hill's. Then set on the plateau. `make` false: the plateau alone, the hills left out (a trial's).
    # A row may hold the hill's level top: `hold_above` with `hold_inset`, `hold_wander`, `hold_fall` as a group's,
    # measured over the level, and `hold_way` its way up (`seat_held_top`; off unless the row names `hold_above`)
    'make': True,
    'style': 'standard',
    'hills': [],
    'params': {},
    # round a marker or spawn on a hill the original's ground kept within `point_inner` metres, easing out over
    # `point_fall` (iva3scn1's spawn on E hill 9's side stands on 27 degrees: the markers' 20 degrees cannot be had
    # there without moving it)
    'point_inner': 12.0,
    'point_fall': 12.0,
    # the room round each hill its kind is grown in (metres)
    'pad': 24.0,
    # a hole in the footprint of at most `close` square metres with the plateau all round it closed at the level
    # (None: off). TL1IVAMF's road approach has a crack of the original's 0.69 m wide across it (world x -418.3 to
    # -417.6, z -845.5 to -820, between two road strips): a hole of nodes on the grid, which the kind dug to the floor
    # under marker #4 and two spawns
    'close': None,
}


def seat_input(h0, m0, grid, spec):
    """A group's `seat` (off unless it names one: `SEAT`), the kind's side: the plateau (the original's ground at or
    over the level) and the hills on it. Returns (the heights the kind reads, the plateau cut down to the level; the
    plateau's plan, handed to the kind as its plateau; the parts `seat_of` takes)."""
    spec = {**SEAT, **spec}
    cell = grid.cell
    ground = np.where(m0, h0, 0.0)
    level = spec['level']
    if level is None:
        flat = m0 & (F.slope_degrees(ground, cell) < 0.5) & (ground > 0.5)
        values, counts = np.unique(np.round(ground[flat], 2), return_counts=True)
        level = float(values[np.argmax(counts)])
    level = float(level)
    body = m0 & (ground >= level - float(spec['tolerance']))
    if not body.any():
        raise ValueError(f'seat: no ground at or over {level:.2f} m')
    lab, n = ndimage.label(m0 & (ground > level + float(spec['over'])))
    hills, small = [], 0
    for k in range(1, n + 1):
        part = lab == k
        if part.sum() * cell * cell < float(spec['least']):
            small += 1
            continue
        hills.append(part)
    closed = seat_closed(m0, body, cell, spec['close']) if spec['close'] is not None else None
    if closed is not None:
        body = body | closed
    return np.where(body, level, h0), body, {'spec': spec, 'level': level, 'body': body, 'hills': hills,
                                              'small': small, 'ground': ground, 'closed': closed}


def seat_closed(m0, body, cell, most_m2):
    """A `seat`'s `close` (square metres): the holes in the footprint of at most that area whose every neighbour is
    the plateau (a crack of the original's across it), or None when there is none."""
    holes = ndimage.binary_fill_holes(m0) & ~m0
    lab, n = ndimage.label(holes)
    closed = np.zeros_like(m0)
    for k in range(1, n + 1):
        part = lab == k
        ring = ndimage.binary_dilation(part) & ~part
        if part.sum() * cell * cell <= float(most_m2) and bool(body[ring].all()):
            closed |= part
    return closed if closed.any() else None


def seat_of(h, m1, grid, parts, recipe, seed, points):
    """A group's `seat`, after the kind (`seat_input` says what it is): each hill made by the mountain kind on a
    grid round its own piece, its heights over the level its original, the markers and spawns on it holding the
    original's ground (`point_inner`, `point_fall`), and added onto the kind's ground (the plateau, level there)
    inside the kind's footprint. Returns (heights, report)."""
    spec = parts['spec']
    cell = grid.cell
    level = parts['level']
    report = {'level_m': level, 'plateau_original_m2': float(parts['body'].sum() * cell * cell),
              'hills_found': len(parts['hills']), 'pieces_under_least': parts['small'], 'made': bool(spec['make']),
              'hills': []}
    if parts.get('closed') is not None:
        report['closed_m2'] = float(parts['closed'].sum() * cell * cell)
    if not spec['make']:
        return h, report
    pts = np.concatenate(points) if points else np.zeros((0, 2))
    pi = np.round((pts[:, 0] - grid.x0) / cell).astype(int)
    pj = np.round((pts[:, 1] - grid.z0) / cell).astype(int)
    p_in = (pi >= 0) & (pj >= 0) & (pi < grid.nx) & (pj < grid.nz)
    pad = max(1, int(np.ceil(float(spec['pad']) / cell)))
    out = h.copy()
    for k, part in enumerate(parts['hills']):
        jj, ii = np.nonzero(part)
        j0, j1 = max(int(jj.min()) - pad, 0), min(int(jj.max()) + pad + 1, grid.nz)
        i0, i1 = max(int(ii.min()) - pad, 0), min(int(ii.max()) + pad + 1, grid.nx)
        win = (slice(j0, j1), slice(i0, i1))
        sub = F.Grid(grid.x0 + i0 * cell, grid.z0 + j0 * cell, cell, i1 - i0, j1 - j0)
        mm0 = part[win]
        hh0 = np.where(mm0, np.maximum(parts['ground'][win] - level, 0.0), 0.0)
        style, own, held_row = spec['style'], {}, None
        for row in spec['hills']:
            qi = int(round((float(row['at'][0]) - grid.x0) / cell))
            qj = int(round((float(row['at'][1]) - grid.z0) / cell))
            if 0 <= qi < grid.nx and 0 <= qj < grid.nz and part[qj, qi]:
                style, own = row.get('style', style), row.get('params', {})
                held_row = row if row.get('hold_above') is not None else None
        p = dict(recipe['mountain']['standard'])
        p.update(recipe['mountain'].get(style, {}))
        p.update(spec['params'])
        p.update(own)
        on = p_in.copy()
        on[p_in] = part[pj[p_in], pi[p_in]]
        keep = disc_weight(pts[on], sub, float(spec['point_inner']), float(spec['point_fall'])) if on.any() else None
        if held_row is not None:
            # (a row's `hold_above`: its level top held, measured over the level; `seat_held_top`)
            held = seat_held_top(hh0, mm0, sub, held_row, f'{seed} seat {k}')
            keep = held if keep is None else np.maximum(keep, held)
        hh, mm, rep = M.synthesise(hh0, mm0, sub, f'{seed} seat {k}', p, keep=keep)
        out[win] = out[win] + np.where(m1[win], hh, 0.0)
        report['hills'].append({'centre': [float(grid.x0 + ii.mean() * cell), float(grid.z0 + jj.mean() * cell)],
                                'style': style, 'own_params': own, 'points_kept': int(on.sum()),
                                'over_level_original_m': rep['summit_original_m'], 'over_level_m': rep['summit_m'],
                                'reach_top_m': rep['reach_top_m'], 'footprint_original_m2': rep['footprint_original_m2'],
                                'footprint_m2': rep['footprint_m2'], 'slope_max_deg': rep['slope_max_deg']})
        if held_row is not None:
            top = mm0 & (hh0 >= float(held_row['hold_above']) * float(hh0[mm0].max()))
            report['hills'][-1]['held_top'] = {'original_m2': float(top.sum() * cell * cell),
                                               'within_half_metre_m2': float((top & (np.abs(hh - hh0) <= 0.5)).sum() * cell * cell)}
    return out, report


def seat_held_top(hh0, mm0, grid, row, seed_text):
    """A `seat` hill row's held level top (off unless the row names `hold_above`: iva3scn1's F hill 1, a crescent
    table, and F hill 4, a block with a marker and a spawn on its top). A group's `hold_above` and its companions
    (`hold_inset`, `hold_wander`, `hold_fall`) as `build_group` reads them, on the hill's own grid and measured over
    the seat's level (`hh0`: the hill's heights over it): its ground at or over that share of the hill's height is
    held whole as the original's, eased in over `hold_fall` metres. Returns the weight in [0, 1] the mountain kind
    takes as `keep` (with `held_capped` in the row's `params`, nothing of the kind's stands over the held top)."""
    cell = grid.cell
    top = mm0 & (hh0 >= float(row['hold_above']) * float(hh0[mm0].max()))
    if row.get('hold_inset'):
        top = held_inset(top, cell, row['hold_inset'])
    reach = ndimage.distance_transform_edt(~top) * cell - ndimage.distance_transform_edt(top) * cell
    if row.get('hold_wander'):
        gx, gz = grid.xz()
        reach = reach + float(row['hold_wander']) * F.fbm(gx, gz, F.seed_of(seed_text, 'hold'), 45.0, 3)
    w = 1.0 - F.smootherstep(0.0, float(row.get('hold_fall', 8.0)), reach)
    if row.get('hold_way'):
        # `hold_way` (metres; off unless the row names it): the original's own way up held too, `hold_way` metres
        # either side of the shortest way from the top down to the level through ground under `hold_way_slope`
        # degrees (F hill 4's top is walked to at 15.5 degrees, F hill 1's at 36.5: the held top's rim a cliff all
        # round took both)
        ground = np.where(mm0, hh0, 0.0)
        ok = mm0 & (F.slope_degrees(ground, cell) < float(row.get('hold_way_slope', 40.0)))
        way, _, _ = F.way_down(ok, mm0, ground)
        if way.any():
            off = ndimage.distance_transform_edt(~way) * cell
            w = np.maximum(w, 1.0 - F.smootherstep(float(row['hold_way']),
                                                   float(row['hold_way']) + float(row.get('hold_fall', 8.0)), off))
    return w


def under_calm_of(pads, grid, spec):
    """A group's `under` with `calm` (metres; off unless it names it): the weight in [0, 1] the mesa kind holds its
    rim and face plain by (`mesa.synthesise`'s `calm`), 1 within `calm` metres of what the group holds under, easing
    out over `calm_fall` (iva3scn1's bridge: its deck ends on the rim, its trusses stand in the wall)."""
    return disc_weight(pads, grid, float(spec['calm']), float(spec.get('calm_fall', 20.0)))


def floor_calm_of(h0, m0, grid, spec):
    """A group's `hold_floor` with `calm` (metres; off unless it names it): the weight in [0, 1] the mesa kind holds
    its rim plain by (`mesa.synthesise`'s `calm`), 1 within `calm` metres of the floor `hold_floor_of` holds, easing
    out over `calm_fall` (iva3scn1's ramps: the rim drawn in where a ramp meets the plateau left a ditch of the wall's
    cap between them, 38 degrees on the way down where the original's is 32). The floor read as `hold_floor_of`
    reads it (its faces under `slope`, under `below`, the pieces that touch the outline, closed over `close`)."""
    cell = grid.cell
    ground = np.where(m0, h0, 0.0)
    floor = m0 & (h0 < float(spec.get('below', np.inf))) & (F.slope_degrees(ground, cell) < float(spec.get('slope', 30.0)))
    lab, n = ndimage.label(floor)
    outside = ndimage.binary_dilation(~m0, iterations=max(2, int(round(6.0 / cell))))
    touching = set(np.unique(lab[outside & floor])) - {0}
    region = np.isin(lab, sorted(touching)) if touching else np.zeros_like(m0)
    k = int(round(float(spec.get('close', 6.0)) / cell))
    if k > 0:
        shut = ndimage.binary_closing(np.pad(region, k + 1), structure=np.ones((3, 3), dtype=bool), iterations=k)
        region = ndimage.binary_fill_holes(shut[k + 1:-k - 1, k + 1:-k - 1]) & m0 & (h0 < float(spec.get('below', np.inf)))
    if not region.any():
        return None
    away = ndimage.distance_transform_edt(~region) * cell
    return 1.0 - F.smootherstep(float(spec['calm']), float(spec['calm']) + float(spec.get('calm_fall', 20.0)), away)


def tableland_room(top, spec=None):
    """How far past the ring's box the grid must reach (metres)."""
    spec = {**TABLELAND, **(spec or {})}
    return spec['back'] + (top + spec['depth']) / np.tan(np.radians(spec['back_slope'])) + spec['spare'] + spec['fall'] + 20.0


def dive(h, m1, table):
    """The kind's surface with the tableland's back made the plain cliff
    that dives: past `back` metres behind the walls' top line the ground
    falls in one plane to `depth` under the floor, and the footprint ends at
    its foot. Returns (heights, footprint, the plan the package names as
    `beyond`, the field the mesh's border takes its depth from)."""
    spec, dist, solid = table['spec'], table['dist'], table['solid']
    outside = ~solid
    keep = m1 & ~(outside & (dist > spec['back'] + table['run']))
    plain = np.maximum(table['top'] - (dist - spec['back']) * (table['top'] + spec['depth']) / table['run'],
                       -spec['depth'])
    # (the plane runs on level at its foot's depth past the footprint, so a
    # border point read between the last node inside and the first outside
    # lies at the foot's depth, not half way up to the floor)
    h = np.where(outside & (dist > spec['back']), plain, np.where(keep, h, 0.0))
    # the basin's side of the plan behind the walls: where the footprint ends
    # there (not at the back), the nodes just outside it lie under the floor
    front = outside & ~keep & (dist <= spec['back']) & ndimage.binary_dilation(keep, iterations=2)
    h = np.where(front, -spec['foot_depth'], h)
    # the mesh's border takes its depth from this field. A border point is
    # seated only on the walls' own footprint, the one ground that is flat in
    # every scene (the basin's floor beside a wall with no width is not:
    # 0.2 m of relief at the north tip in sig3scn1); off it the field lies at
    # the foot's depth, so a point between a node on the footprint and one
    # off it lies part of the way down. The plan the package names holds
    # every node off the footprint within two of the kind's own, so each such
    # point is in it
    seated = table['ring']
    # (a node inside the footprint that no triangle covers, on a seam or an
    # edge, is footprint: its ground is as flat as its neighbours')
    pin, count = ndimage.label(ndimage.binary_fill_holes(seated) & ~seated)
    if count:
        sizes = np.asarray(ndimage.sum(pin > 0, pin, range(1, count + 1)))
        seated = seated | np.isin(pin, 1 + np.nonzero(sizes * table['cell'] ** 2 <= SEAM_HOLE_M2)[0])
    border = np.where(seated, h, np.minimum(h, -spec['foot_depth']))
    # (only beside the footprint's real edges: a node or two the kind left
    # out inside its footprint is meshed over and is no border, and naming
    # each made 3,000 pieces of a ring that needs 75)
    square = np.ones((3, 3), dtype=bool)
    gaps, count = ndimage.label(~keep)
    sizes = np.bincount(gaps.ravel(), minlength=count + 1)
    sizes[0] = 0
    beside = ndimage.binary_dilation(np.isin(gaps, np.nonzero(sizes * table['cell'] ** 2 > 400.0)[0]), structure=square, iterations=3)
    named = (keep & outside) | (beside & ndimage.binary_dilation(keep, structure=square, iterations=2) & ~seated)
    return h, keep, named, border


AIR = {
    # a node on the footprint's border standing more than this (metres) over
    # the floor is on a border that ends in the air (lut3scn1's valley: the
    # west side's west border at 212 to 355 m, its two ends cut from the
    # floor up); one on the floor or under it is seated as every foot is
    'over': 1.0,
    # how far past such a border the original's ground is carried for the
    # kind to grow over (`mountain.carried`): more than its outline's blur
    # and inset and its widest foot, so none of them reaches the border
    'band': 120.0,
    # the plain back behind it: its lean (degrees from level) and how far
    # under the floor plane its foot lies (the owner's "a plain back that
    # dives", as on mcc and sig2; the depth under the lowest ground the
    # check's cap gives in the strip, plus 20 m)
    'back_slope': 80.0,
    'depth': 50.0,
    # the crease between the top and the back held in the mesh by points on
    # the original's open edges this many metres apart (0: none; a group's
    # `air` names it): without them the triangles cut across the crease
    'crease': 0.0,
}


def air_room(top, spec=None):
    """How far past the group's box the grid must reach (metres)."""
    spec = {**AIR, **(spec or {})}
    return max(spec['band'], (top + spec['depth']) / np.tan(np.radians(spec['back_slope']))) + 20.0


def others_of(group, facts, scenes, export, grid):
    """The footprints of every other sheet the scenes place, in the group's
    first sheet's model frame on `grid`: ground another sheet holds, where a
    group's `air` grows no band and stands no back (lut3scn1's floor strip
    TL1LUTRC reaches 2.7 m past TL1LUTRA's south end beside its foot)."""
    taken = np.zeros((grid.nz, grid.nx), dtype=bool)
    for s in scenes:
        place = facts[s]['place']
        if group[0] not in place:
            continue
        first = place[group[0]][0]
        inv = np.linalg.inv(first['m'])
        for poly in sorted(p for p in export.blocks if p not in group and p in place):
            tris = export.triangles(poly)
            for row in place[poly]:
                xz = tris[:, :, [0, 2]] @ (inv @ row['m']).T + inv @ (row['t'] - first['t'])
                t = tris.copy()
                t[:, :, 0], t[:, :, 2] = xz[:, :, 0], xz[:, :, 1]
                taken |= F.rasterise(t, grid)[1]
    return taken


def air_of(h0, m0, grid, original, spec=None, taken=None):
    """A group's borders that end in the air (a group's `air`, off unless it
    names it): the footprint's outer border where it stands more than `over`
    over the floor. Read from the rasterised footprint, so a T-junction crack
    inside a sheet is no border; its line is the original's own border
    edges there (those with the footprint on one side only), so the back
    stands on the original's edge and not on the grid's steps. `original`:
    the group's triangles, heights over the floor. Returns what the kind
    (`band`) and `air_cliff` need."""
    spec = {**AIR, **(spec or {})}
    cell = grid.cell
    solid = ndimage.binary_fill_holes(m0)
    edge = m0 & ~ndimage.binary_erosion(m0)
    opened = edge & (h0 > spec['over'])
    if not opened.any():
        raise ValueError('air is for a footprint with a border in the air, and this one has none')
    dist, (jj, ii) = ndimage.distance_transform_edt(~edge, return_indices=True)
    dist = dist * cell
    airy = ~solid & opened[jj, ii]
    if taken is not None:
        # (`taken`: other sheets' footprints, kept clear by two nodes)
        airy &= ~ndimage.binary_dilation(taken & ~m0, structure=np.ones((3, 3), dtype=bool), iterations=2)
    run =(float(h0[m0].max()) + spec['depth']) / np.tan(np.radians(spec['back_slope']))
    band = airy & (dist <= spec['band'])
    near = airy & (dist <= run + 3.0 * cell)
    # the original's border edges over the floor with its footprint on one side
    edges = B.border_edges(original)
    a, b = edges[:, 0, [0, 2]], edges[:, 1, [0, 2]]
    high = np.maximum(edges[:, 0, 1], edges[:, 1, 1]) > spec['over']
    along = b - a
    length = np.hypot(along[:, 0], along[:, 1])
    side = np.stack([along[:, 1], -along[:, 0]], axis=1) / np.maximum(length, 1e-9)[:, None]
    mid = (a + b) / 2.0

    def solid_at(q):
        i = np.clip(np.round((q[:, 0] - grid.x0) / cell).astype(int), 0, grid.nx - 1)
        j = np.clip(np.round((q[:, 1] - grid.z0) / cell).astype(int), 0, grid.nz - 1)
        return solid[j, i]

    one_side = solid_at(mid + 1.5 * cell * side) != solid_at(mid - 1.5 * cell * side)
    use = high & one_side & (length > 1e-6)
    a, b = a[use], b[use]
    # each node near the border: the nearest point on those edges
    nj, ni = np.nonzero(near)
    px = np.stack([grid.x0 + ni * cell, grid.z0 + nj * cell], axis=1)
    best = np.full(len(px), np.inf)
    foot = np.zeros_like(px)
    for k in range(len(a)):
        d = b[k] - a[k]
        t = np.clip(((px - a[k]) @ d) / float(d @ d), 0.0, 1.0)
        q = a[k] + t[:, None] * d
        dd = np.hypot(px[:, 0] - q[:, 0], px[:, 1] - q[:, 1])
        better = dd < best
        best[better] = dd[better]
        foot[better] = q[better]
    return {'spec': spec, 'band': band, 'nodes': (nj, ni), 'dist': best, 'foot': foot, 'run': run, 'edges_ab': (a, b),
            'open_m': float(np.hypot(*(b - a).T).sum()), 'edges': int(len(a)),
            'cracks_m': float(length[high & ~one_side].sum())}


def air_cliff(h, m1, m0, air, grid):
    """The kind's surface cut at the original's edge where it ends in the
    air, with a plain back behind: from the surface's own height at the edge
    one plane down at `back_slope` to `depth` under the floor, the footprint
    ending at its foot. Inside the original's footprint the kind's ground
    and outline are as it grew them (the seated foot as every mountain's).
    Returns (heights, footprint, the plan the package names as `beyond`, the
    field the mesh's border takes its depth from, a report)."""
    spec = air['spec']
    nj, ni = air['nodes']
    top = grid.sample(h, air['foot'][:, 0], air['foot'][:, 1])
    plain = top - air['dist'] * np.tan(np.radians(spec['back_slope']))
    keep = m1 & m0
    out = np.where(keep, h, 0.0)
    on = plain > -spec['depth']
    out[nj[on], ni[on]] = plain[on]
    keep[nj[on], ni[on]] = True
    # the mesh's border: on the floor inside the original's footprint (the
    # seated foot), the back's depth outside it, so a border point between
    # the back's last node and the next lies at its foot
    border = np.where(keep, out, np.where(m0, 0.0, -spec['depth']))
    square = np.ones((3, 3), dtype=bool)
    back = keep & ~m0
    named = back | (ndimage.binary_dilation(back, structure=square, iterations=2) & ~m0)
    report = {'open_border_m': air['open_m'], 'open_edges': air['edges'], 'cracks_not_border_m': air['cracks_m'],
              'band_m2': float(air['band'].sum() * grid.cell ** 2), 'back_m2': float(back.sum() * grid.cell ** 2),
              'back_run_most_m': float(air['run']), 'depth_m': float(spec['depth']),
              'back_slope_deg': float(spec['back_slope']), 'edge_top_m': [float(top[on].min()), float(np.median(top[on])), float(top[on].max())] if on.any() else [],
              'footprint_inside_m2': float((m1 & m0).sum() * grid.cell ** 2)}
    return out, keep, named, border, report


def air_crease(h, air, grid):
    """Points (x, z, height) on the original's open edges, `crease` metres
    apart, at the surface's own height there (the back's top: `air_cliff`),
    for the mesh to hold (a group's `air` with `crease`). None without."""
    step = air['spec'].get('crease', 0.0)
    if not step:
        return None
    a, b = air['edges_ab']
    out = []
    for p, q in zip(a, b):
        n = max(1, int(np.ceil(np.hypot(*(q - p)) / step)))
        t = np.arange(n + 1)[:, None] / n
        out.append(p + t * (q - p))
    xz = np.unique(np.round(np.concatenate(out), 4), axis=0)
    return np.column_stack([xz, grid.sample(h, xz[:, 0], xz[:, 1])])


def air_marks(behind, pts, heights, n_border, grid, m1):
    """Every border point the mesh put under the floor added to the plan the
    package names: the nodes round it, and one more each way (as the
    tableland's, `build_group`)."""
    under = pts[:n_border][heights[:n_border] < 0.0]
    if not len(under):
        return behind
    marks = np.zeros_like(m1)
    i = np.clip(np.floor((under[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 2)
    j = np.clip(np.floor((under[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 2)
    for dj in (0, 1):
        for di in (0, 1):
            marks[j + dj, i + di] = True
    return behind | ndimage.binary_dilation(marks, structure=np.ones((3, 3), dtype=bool))


def loops_of(edges):
    """The closed loops a set of border edges ((m, 2, 3), each used once) makes, each as its corners (k, 3) in
    order round it. A corner shared by other than two of the edges is refused."""
    def key(p):
        return tuple(np.round(p, 3).tolist())
    nxt = defaultdict(list)
    at = {}
    for a, b in edges:
        nxt[key(a)].append(key(b))
        nxt[key(b)].append(key(a))
        at[key(a)], at[key(b)] = a, b
    if any(len(v) != 2 for v in nxt.values()):
        raise ValueError('a border corner joins other than two edges: no closed loop')
    loops, seen = [], set()
    for start in sorted(nxt):
        if start in seen:
            continue
        loop, prev, here = [], None, start
        while True:
            seen.add(here)
            loop.append(at[here])
            step = nxt[here][0] if nxt[here][0] != prev else nxt[here][1]
            prev, here = here, step
            if here == start:
                break
        loops.append(np.array(loop))
    return loops


HELD = {
    # a held ring's points (a group's `seam` or `pit`): its corners, and points between them no more than
    # `spacing` metres apart, each moved along its edge by at most `search` metres to where the point on
    # whole centimetres (as the package writes it) lies nearest the edge
    'spacing': 7.0,
    'search': 0.5,
}


def held_nodes(corners, spacing, search):
    """Points round a closed loop of straight edges (`corners`, rows of x, z, height): every corner, and
    between each two the fewest points no more than `spacing` metres apart in plan, each on whole centimetres
    where it lies nearest the edge within `search` metres of its even place. Rows of x, z, height."""
    out = []
    k = len(corners)
    for c in range(k):
        a, b = corners[c], corners[(c + 1) % k]
        out.append(np.round(a * 100.0) / 100.0)
        d = b - a
        run = float(np.hypot(d[0], d[1]))
        n = max(1, int(np.ceil(run / spacing)))
        u = d / np.linalg.norm(d)
        for m in range(1, n):
            ts = m / n + np.arange(-search, search + 1e-9, 0.01) / max(run, 1e-9)
            ts = ts[(ts > 0.5 / n) & (ts < 1.0 - 0.5 / n)]
            q = np.round((a + ts[:, None] * d) * 100.0) / 100.0
            w = q - a
            off = np.linalg.norm(w - (w @ u)[:, None] * u, axis=1)
            out.append(q[int(np.argmin(off))])
    return np.array(out)


def seam_of(group, spec, facts, reference, export, grid, floor_ref):
    """A group's `seam` (off unless it names one): the border of a sheet the recipe leaves the archive's
    (`sheet`: mou1scn1's dish T_1MNDSH, whose 12-gon rim T_1DSHLD's table joins all round, 1,552 m within 2 cm)
    held as the group's own border there, point for point on its edges (`held_nodes`), so the check reads it
    joined and no level of detail opens a gap (the edges are straight; every point lies on one). The recipe's
    `join` joins sheets it remakes; this one is not. The sheet's ground stands over the ring's inside for the
    kind to read. Returns the ring (x, z, height over the floor), its corners, the inside and the heights there."""
    spec = {**HELD, **spec}
    name = spec['sheet'].upper()
    place = facts[reference]['place']
    if name not in place:
        raise ValueError(f'seam: {reference} does not place {name}')
    first, other = place[group[0]][0], place[name][0]
    if not np.allclose(first['m'], other['m'], atol=1e-9):
        raise ValueError(f'seam: {name} is turned against {group[0]}')
    off = np.linalg.inv(first['m']) @ (other['t'] - first['t'])
    tris = export.triangles(name).copy()
    tris[:, :, 0] += off[0]
    tris[:, :, 2] += off[1]
    tris[:, :, 1] -= floor_ref
    loops = loops_of(B.border_edges(tris))
    if len(loops) != 1:
        raise ValueError(f'seam: {name}\'s border is {len(loops)} loops, not one')
    corners = loops[0][:, [0, 2, 1]]
    ring = held_nodes(corners, spec['spacing'], spec['search'])
    h, inside0 = F.rasterise(tris, grid)
    inside = Mesh.inside_rings([ring], grid)
    return {'ring': ring, 'corners': corners, 'inside': inside, 'h': np.where(inside0, h, 0.0), 'sheet': name,
            'offset': off.tolist()}


def pit_of(every, spec, grid, floor_ref, facts, reference, group, seam=None):
    """A group's `pit` (off unless it names one): an opening in the original's up surface that a structure
    stands in (mou1scn1's T_1DSHLD: a rectangle 124 by 102 m under the HPG station, its rim 465.3 to 488.4 m
    up and open in the air, nothing under it but the shell's base) made a pit with a level floor at `floor`
    (the reference scene's metres: the station's lowest corner) and walls straight down from the rim to it
    (`pit_closed`), so the structure stands on its floor and is buried no deeper than it was, and the rim is
    no border in the air. The opening is the loop of the original's open edges standing over the floor (not
    the `seam`'s) round `at` (x, z in the reference scene's world). Returns the ring (x, z, height over the
    floor), its corners, the floor, the inside and the plane through the rim over it (for the kind to read)."""
    spec = {**HELD, **spec}
    edges = B.border_edges(every - np.array([0.0, floor_ref, 0.0]))
    edges = edges[edges[:, :, 1].min(axis=1) > 1.0]
    if seam is not None:
        sc = seam['corners']
        sa, sb = sc[:, :2], np.roll(sc, -1, axis=0)[:, :2]

        def near_seam(p):
            d = sb - sa
            t = np.clip(((p - sa) * d).sum(axis=1) / np.maximum((d * d).sum(axis=1), 1e-12), 0.0, 1.0)
            return float(np.hypot(*(sa + t[:, None] * d - p).T).min()) <= 0.02
        edges = np.array([e for e in edges if not (near_seam(e[0, [0, 2]]) and near_seam(e[1, [0, 2]]))]).reshape(-1, 2, 3)
    at = world_to_group([spec['at']], facts, reference, group)[0]
    from matplotlib.path import Path as Outline
    found = [lp for lp in loops_of(edges) if Outline(lp[:, [0, 2]]).contains_point(at)]
    if len(found) != 1:
        raise ValueError(f'pit: {len(found)} open loops of the original stand round {spec["at"]}')
    corners = found[0][:, [0, 2, 1]]
    floor = float(spec['floor']) - floor_ref
    if floor > float(corners[:, 2].min()) + 0.005:
        raise ValueError(f'pit: the floor {spec["floor"]} stands over the rim\'s lowest corner')
    ring = held_nodes(corners, spec['spacing'], spec['search'])
    a = np.c_[np.ones(len(corners)), corners[:, 0], corners[:, 1]]
    plane, *_ = np.linalg.lstsq(a, corners[:, 2], rcond=None)
    x, z = grid.xz()
    return {'ring': ring, 'corners': corners, 'floor': floor, 'inside': Mesh.inside_rings([ring], grid),
            'plane_h': plane[0] + plane[1] * x + plane[2] * z, 'spacing': float(spec['spacing'])}


def pit_closed(pts, heights, simplices, start, count, floor, spacing):
    """The pit's floor and walls (a group's `pit`): the ring's points `start` to `start + count` of the mesh
    are its rim. Under each rim point standing over the floor a wall runs straight down to the floor, on its
    own corners (a copy of the rim's and one at the floor), its faces looking into the pit; where the rim lies
    on the floor the floor takes the rim's own point. The floor is level, meshed on points `spacing` apart.
    A wall has no area in plan, so nothing stands on it. Returns (points, heights, triangles, the pit's
    corners with their normals as (index, normal) rows, the rim's depth over each new corner, a report)."""
    from matplotlib.path import Path as Outline
    from scipy.spatial import Delaunay
    rim = np.arange(start, start + count)
    ring = pts[rim]
    deep = heights[rim] - floor > 0.005
    middle = ring.mean(axis=0)
    n0 = len(pts)
    new_pts, new_h, depth = [], [], []

    def add(p, h, dep):
        new_pts.append(p)
        new_h.append(h)
        depth.append(dep)
        return n0 + len(new_pts) - 1
    # the wall's corners: a copy of the rim point and one under it (one only where the rim is on the floor)
    wall_top = [add(ring[i], heights[rim[i]], 0.0) for i in range(count)]
    wall_low = [add(ring[i], floor, heights[rim[i]] - floor) if deep[i] else wall_top[i] for i in range(count)]
    # the floor's own corners round its edge: the rim's point where it lies on the floor
    floor_ring = [add(ring[i], floor, 0.0) if deep[i] else int(rim[i]) for i in range(count)]
    outline = Outline(np.vstack([ring, ring[:1]]))
    lo, hi = ring.min(axis=0), ring.max(axis=0)
    gx, gz = np.meshgrid(np.arange(lo[0] + 0.5 * spacing, hi[0], spacing), np.arange(lo[1] + 0.5 * spacing, hi[1], spacing))
    inner = np.stack([gx.ravel(), gz.ravel()], axis=1)
    if len(inner):
        a, b = ring, np.roll(ring, -1, axis=0)
        d = b - a
        t = np.clip(((inner[:, None, :] - a[None]) * d[None]).sum(axis=2) / np.maximum((d * d).sum(axis=1), 1e-12)[None], 0.0, 1.0)
        gap = np.hypot(*(a[None] + t[..., None] * d[None] - inner[:, None, :]).transpose(2, 0, 1)).min(axis=1)
        inner = inner[outline.contains_points(inner) & (gap > 0.6 * spacing)]
    inner_idx = [add(q, floor, 0.0) for q in inner]
    plan = np.concatenate([ring, inner]) if len(inner) else ring
    index = np.array(floor_ring + inner_idx)
    tri = Delaunay(plan)
    keep = outline.contains_points(plan[tri.simplices].mean(axis=1))
    floor_tris = index[tri.simplices[keep]]
    every_pts = np.concatenate([pts, np.array(new_pts)])
    every_h = np.concatenate([heights, np.array(new_h)])

    def up(t):
        a, b, c = every_pts[t[:, 0]], every_pts[t[:, 1]], every_pts[t[:, 2]]
        s = (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0]) - (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1])
        t = t.copy()
        t[s < 0] = t[s < 0][:, [0, 2, 1]]
        return t[np.abs(s) > 1e-9]
    floor_tris = up(floor_tris)
    walls = []
    for i in range(count):
        j = (i + 1) % count
        if not (deep[i] or deep[j]):
            continue
        for t in ((wall_top[i], wall_top[j], wall_low[j]), (wall_top[i], wall_low[j], wall_low[i])):
            if len(set(t)) < 3:
                continue
            c = np.stack([np.r_[every_pts[k][0], every_h[k], every_pts[k][1]] for k in t])
            n = np.cross(c[1] - c[0], c[2] - c[0])
            if np.linalg.norm(n) < 1e-9:
                continue
            inward = np.r_[middle[0], 0.0, middle[1]] - c.mean(axis=0)
            walls.append(t if n @ inward > 0 else (t[0], t[2], t[1]))
    walls = np.array(walls, dtype=simplices.dtype).reshape(-1, 3)
    # the wall's corners face into the pit, the floor's up
    normals = []
    for i in range(count):
        for k in {wall_top[i], wall_low[i]}:
            seg = ring[(i + 1) % count] - ring[i - 1]
            nrm = np.array([seg[1], 0.0, -seg[0]])
            nrm /= max(np.linalg.norm(nrm), 1e-12)
            if nrm[[0, 2]] @ (middle - ring[i]) < 0:
                nrm = -nrm
            normals.append((k, nrm))
    for k in set(int(v) for v in floor_ring + inner_idx) - set(int(v) for v in rim):
        normals.append((k, np.array([0.0, 1.0, 0.0])))
    report = {'rim_points': int(count), 'rim_over_floor': int(deep.sum()), 'floor_m': float(floor),
              'rim_deepest_m': float((heights[rim] - floor).max()), 'floor_triangles': int(len(floor_tris)),
              'wall_triangles': int(len(walls))}
    return every_pts, every_h, np.concatenate([simplices, floor_tris, walls]), normals, np.array(depth), report


def held_manifest(rings, pit, pit_depth, n_points, used, uv, tile, off, floor_ref, more):
    """What a package with held rings (a group's `seam` or `pit`) says and maps besides a sheet's fields: the
    pit's wall corners carry the rim's depth over them in v (a wall has no plan); `remake.json` names the pit's
    plan `filled` (polygons of [x, z] metres in the sheet's model frame: `world-sheet-check` reads the ground a
    structure had there as its own lowest corner, the original having no ground under it), and its stats list
    every held ring's point as `seam_held_positions` (archive units, as the package's corners), which the levels
    of detail keep where they are (`world_sheet_lod.py`). Returns (uv, more, stats)."""
    uv = uv.copy()
    if pit_depth is not None:
        # (the pit's corners are the mesh's last)
        depth = np.zeros(n_points)
        depth[n_points - len(pit_depth):] = pit_depth
        uv[:, 1] += depth[used] / tile
    more = dict(more or {})
    if pit is not None:
        more['filled'] = [[[round(float(q[0] - off[0]), 2), round(float(q[1] - off[1]), 2)] for q in pit['corners']]]
    held = np.concatenate([r['ring'] for r in rings])
    positions = np.round(np.stack([held[:, 0] - off[0], floor_ref + held[:, 2], held[:, 1] - off[1]], axis=1) * 100.0)
    return uv, more, {'seam_held_positions': positions.tolist(),
                      'held_rings': [{'points': int(len(r['ring'])), 'corners': int(len(r['corners'])),
                                      **({'sheet': r['sheet']} if 'sheet' in r else {}),
                                      **({'floor_m': floor_ref + r['floor']} if 'floor' in r else {})} for r in rings]}


TABLE = {
    # the table: the original's up faces gentler than `slope` degrees (and the held rings' insides)
    'slope': 20.0,
    # a gentle made relief of `relief` metres at `wavelength`, none within `still` metres of a held ring or a
    # structure's footprint, whole from `still` + `fall`; there the table lies `drop` metres under the original
    'relief': 1.5,
    'wavelength': 70.0,
    'still': 30.0,
    'fall': 20.0,
    'drop': 0.02,
    # the edge's roll: the held weight falls from `edge_in` metres inside the table's edge to `edge_out` outside
    'edge_in': 12.0,
    'edge_out': 6.0,
    # the caps' last run may round the table's edge down this far in (metres) and no further; in a group's `way`
    # sector `roll_way` metres where named (the way's walls meet the table's edge lower than the original's)
    'roll': 40.0,
    'roll_way': None,
}


def table_of(every, m0, h0, grid, spec, rings, pads, seed, way=None):
    """A group's `table` (off unless it names one): mou1scn1's T_1DSHLD carries the dish, the station and the
    arms on one tilted plane, 20.3 ha at 12.75 degrees from 314 to 503 m. The original's ground there is held
    (`mountain.table_held`): exactly the original's (less `drop`) within `still` metres of a held ring (the dish's
    seam, the pit) and of every structure's footprint, a gentle relief of `relief` metres further off; nothing of
    the kind's ground stands over the plane carried past the table's edge, and the edge rounds down into the walls
    over `edge_in` + `edge_out` metres. `every`: the group's triangles, heights over the floor. Returns (the held
    table for the kind, a report)."""
    spec = {**TABLE, **spec}
    cell = grid.cell
    n = np.cross(every[:, 1] - every[:, 0], every[:, 2] - every[:, 0])
    size = np.linalg.norm(n, axis=1)
    gentle = (n[:, 1] > 0) & (n[:, 1] >= np.cos(np.radians(spec['slope'])) * np.maximum(size, 1e-12))
    faces = every[gentle]
    if not len(faces):
        raise ValueError('table: no face of the original is gentler than its slope')
    _, table = F.rasterise(faces, grid)
    for r in rings:
        table |= r['inside']
    table &= m0
    corners = faces.reshape(-1, 3)
    a = np.c_[np.ones(len(corners)), corners[:, 0], corners[:, 2]]
    plane, *_ = np.linalg.lstsq(a, corners[:, 1], rcond=None)
    x, z = grid.xz()
    ceiling = plane[0] + plane[1] * x + plane[2] * z
    reach = F.distance_outside(table, cell) - F.distance_inside(table, cell)
    w = np.where(m0, 1.0 - F.smootherstep(-spec['edge_in'], spec['edge_out'], reach), 0.0)
    marks = np.zeros(m0.shape, dtype=bool)
    for r in rings:
        a, b = r['ring'][:, :2], np.roll(r['ring'], -1, axis=0)[:, :2]
        k = np.maximum(1, np.ceil(np.hypot(*(b - a).T) / (0.5 * cell)).astype(int))
        t = np.concatenate([np.arange(m) / m for m in k])
        s = np.repeat(np.arange(len(a)), k)
        q = a[s] + t[:, None] * (b[s] - a[s])
        marks[np.clip(np.round((q[:, 1] - grid.z0) / cell).astype(int), 0, grid.nz - 1),
              np.clip(np.round((q[:, 0] - grid.x0) / cell).astype(int), 0, grid.nx - 1)] = True
    for q in pads:
        q = np.asarray(q).reshape(-1, 2)
        marks[np.clip(np.round((q[:, 1] - grid.z0) / cell).astype(int), 0, grid.nz - 1),
              np.clip(np.round((q[:, 0] - grid.x0) / cell).astype(int), 0, grid.nx - 1)] = True
    near = ndimage.distance_transform_edt(~marks) * cell
    ease = F.smoothstep(spec['still'], spec['still'] + spec['fall'], near)
    relief = spec['relief'] * ease * F.fbm(x, z, F.seed_of(seed, 'table'), spec['wavelength'], 3)
    target = np.where(table, h0, ceiling) - spec['drop'] * (1.0 - ease) + relief
    for r in rings:
        # (a ring's inside, cut from the mesh, at the plane: the normals on the ring are read from the field round
        # them, and the dish's bowl there shaded the table dark along the seam)
        target = np.where(r['inside'], ceiling, target)
    # (held fast in the caps' last run: the ground near what stands on the table and the rings' insides; the rest
    # of the table is under every cap, and where a wall below stands lower than its edge the caps round it down)
    roll = spec['roll']
    if spec.get('roll_way') is not None and way:
        # (eased across the sector's fall: a roll that stops short on a bearing line leaves a cliff along it)
        roll = roll + (float(spec['roll_way']) - roll) * M.way_sector(grid, way)
    hard = table & ((near < spec['still']) | (F.distance_inside(table, cell) > roll))
    # (and there the table is held whole to its edge: no roll beside what stands on it)
    w = np.where(table & (near < spec['still']), 1.0, w)
    keep = None
    if spec.get('ease'):
        # `ease` (metres; off unless named): the hold eased back over the rounded edge across this many metres
        # past the roll's reach and the still ground's, so the roll ends in a slope and not in a step
        inside = F.distance_inside(table, cell)
        keep = table * np.maximum(1.0 - F.smoothstep(spec['still'], spec['still'] + spec['ease'], near),
                                  F.smoothstep(roll, roll + spec['ease'], inside))
        hard = table & (near < spec['still'])
    if spec.get('edge_free'):
        hard, keep = table_edge_free(table, hard, keep, float(spec['edge_free']), cell)
    for r in rings:
        hard |= r['inside']
    calm = None
    if spec.get('calm'):
        # `calm` (metres; off unless named): the kind's ridges none on the table and within half this of its
        # edge, whole from this far out
        calm = np.where(m0, 1.0 - F.smoothstep(0.5 * spec['calm'], spec['calm'], F.distance_outside(table, cell)), 0.0)
    held = {'w': w, 'target': target, 'hard': hard, 'ceiling': ceiling, **({'keep': keep} if keep is not None else {}),
            **({'calm': calm} if calm is not None else {})}
    report = {'table_m2': float(table.sum() * cell * cell), 'plane': [float(v) for v in plane],
              'held_m2': float((w >= 0.999).sum() * cell * cell), 'still_m2': float((table & (near < spec['still'])).sum() * cell * cell),
              'relief_most_m': float(np.abs(relief[table]).max()) if table.any() else 0.0, 'spec': spec}
    return held, report


def table_edge_free(table, hard, keep, free, cell):
    """A group's table `edge_free` (metres; off unless named: mou1scn1's T_1DSHLD, whose table near the station's
    pit was held to its very edge over walls standing 10 to 17 m lower, a step in one cell the mesh drew as stepped
    ledges): the table's ground within `free` metres of its edge is never held fast, near what stands on it too,
    so the caps' last run rounds the edge down into the wall there as elsewhere (the held table eased back from
    half of `free` to `free` in). Returns (hard, keep)."""
    inside = F.distance_inside(table, cell)
    hard = hard & ~(table & (inside < free))
    if keep is not None:
        keep = keep * F.smoothstep(0.5 * free, free, inside)
    return hard, keep


def pit_fine(fine, tolerance, pit, m1, grid, mesh_spec):
    """A group's mesh `pit_reach` (metres; off unless named: mou1scn1's T_1DSHLD, whose table's edge meets the walls
    in a crest a few metres from the station's pit, cut by the mesh's triangles 2 to 3 m when its points were spent
    elsewhere): the ground within this of the pit's plan followed first, to `pit_tolerance` (default the mesh's
    `tolerance`), as a way's ground is; with other such ground the lesser tolerance. Returns (fine, tolerance)."""
    near = m1 & ~pit['inside'] & (F.distance_outside(pit['inside'], grid.cell) < float(mesh_spec['pit_reach']))
    own = float(mesh_spec.get('pit_tolerance', mesh_spec['tolerance']))
    return (near if fine is None else fine | near), (own if tolerance is None else min(own, float(tolerance)))


def world_to_group(points, facts, reference, group):
    """Points (x, z, metres) of the reference scene's world in the group's
    first sheet's model frame (the frame its grid is in)."""
    first = facts[reference]['place'][group[0]][0]
    pts = np.asarray(points, dtype=np.float64).reshape(-1, 2)
    return (np.linalg.inv(first['m']) @ (pts - first['t']).T).T


def forms_of(keep_forms, facts, reference, group):
    """A group's `keep_forms` (off unless it names them): discs, each
    {"x", "z" in the reference scene's world, "r" metres}, where the
    original's own small form is kept (`mountain.forms_kept`), on the
    group's grid."""
    if not keep_forms:
        return None
    xz = world_to_group([[f['x'], f['z']] for f in keep_forms], facts, reference, group)
    # (a disc's `round`, degrees: its form smoothed round its middle,
    # `mountain.form_rounded`; off unless the disc names it)
    return [(float(p[0]), float(p[1]), float(f['r'])) + ((float(f['round']),) if f.get('round') else ())
            for p, f in zip(xz, keep_forms)]


MEANDER = {
    # the throw (metres) of the slow warp the original's heights are read
    # through, mostly along x (the share `across` of it along z), and its
    # wavelength along z and along x (metres; longer along x, so the warp
    # moves a bench's edge to and fro and does not fold the section)
    'throw': 40.0,
    'across': 0.25,
    'wavelength': 600.0,
    'stretch': 3.0,
    # the throw falls to nothing at every marker, spawn and structure, every
    # kept form's disc and the footprint's border: none within `still`
    # metres of them, the whole throw from `still` + `fall`
    'still': 12.0,
    'fall': 60.0,
    # a second, smaller wave on the first (metres; 0: none,
    # `meander_second`), at its own wavelength, so the edges wander at two
    # sizes and not as one long swing
    'throw2': 0.0,
    'wavelength2': 300.0,
}


def meander_second(x, z, size, spec, seed):
    """The meander's second wave (a group's `meander` with `throw2`): the
    first's shape at `throw2` metres and `wavelength2`, its own noise.
    Returns (dx, dz)."""
    wl = spec['wavelength2']
    dx = spec['throw2'] * size * np.tanh(2.0 * F.fbm(x / spec['stretch'], z, seed + 13, wl, 3))
    dz = spec['throw2'] * spec['across'] * size * np.tanh(2.0 * F.fbm(x / spec['stretch'], z, seed + 14, wl, 3))
    return dx, dz


def meander_of(h0, m0, grid, spec, still_points, seed, discs=None):
    """A group's `meander` (off unless it names it): the original's heights
    read through a slow warp of the plan, so its benches' edges and its
    banks' crests wander instead of running straight along a ruler (the
    owner on the carve's kept outlines: "much too angular and sharp ...
    create something new from the base assets"). The throw is none at every
    point of `still_points` (markers, spawns, structures: x z on `grid`),
    inside each disc of `discs` (x, z, radius) and on the footprint's
    border, growing to the whole over `fall` metres. Returns (heights, the
    throw's size field, a report)."""
    spec = {**MEANDER, **(spec or {})}
    cell = grid.cell
    x, z = grid.xz()
    near = np.full(h0.shape, np.inf)
    border = ndimage.distance_transform_edt(m0) * cell
    near = np.minimum(near, border)
    if still_points is not None and len(still_points):
        pin = np.zeros(h0.shape, dtype=bool)
        i = np.clip(np.round((still_points[:, 0] - grid.x0) / cell).astype(int), 0, grid.nx - 1)
        j = np.clip(np.round((still_points[:, 1] - grid.z0) / cell).astype(int), 0, grid.nz - 1)
        pin[j, i] = True
        near = np.minimum(near, ndimage.distance_transform_edt(~pin) * cell)
    for fx, fz, radius, *_ in discs or ():
        near = np.minimum(near, np.maximum(np.hypot(x - fx, z - fz) - radius, 0.0))
    size = F.smoothstep(spec['still'], spec['still'] + spec['fall'], near)
    wl = spec['wavelength']
    # (the noise drawn out by tanh, so the throw's most is near `throw`)
    dx = spec['throw'] * size * np.tanh(2.0 * F.fbm(x / spec['stretch'], z, seed + 11, wl, 3))
    dz = spec['throw'] * spec['across'] * size * np.tanh(2.0 * F.fbm(x / spec['stretch'], z, seed + 12, wl, 3))
    if spec['throw2'] > 0:
        dx2, dz2 = meander_second(x, z, size, spec, seed)
        dx, dz = dx + dx2, dz + dz2
    ground0 = np.where(m0, h0, 0.0)
    fi = np.clip((x + dx - grid.x0) / cell, 0.0, grid.nx - 1.0)
    fj = np.clip((z + dz - grid.z0) / cell, 0.0, grid.nz - 1.0)
    moved = ndimage.map_coordinates(ground0, [fj, fi], order=1, mode='nearest')
    out = np.where(m0, moved, h0)
    # the map's least stretch (1: none; at or under 0 it would fold)
    ddx_x = np.gradient(dx, cell, axis=1)
    ddz_z = np.gradient(dz, cell, axis=0)
    ddx_z = np.gradient(dx, cell, axis=0)
    ddz_x = np.gradient(dz, cell, axis=1)
    jac = (1.0 + ddx_x) * (1.0 + ddz_z) - ddx_z * ddz_x
    report = {'spec': spec, 'throw_most_m': float(np.hypot(dx, dz)[m0].max()) if m0.any() else 0.0,
              'jacobian_least': float(jac[m0].min()) if m0.any() else 1.0,
              'throw_at_still_most_m': float(np.hypot(dx, dz)[m0 & (near <= spec['still'])].max())
              if (m0 & (near <= spec['still'])).any() else 0.0}
    return out, size, report


def _fewer(ring, tolerance):
    """A closed line's corners thinned: none dropped that stands more than
    `tolerance` metres off the line between the two kept beside it."""
    n = len(ring)
    if n <= 8:
        return ring
    keep = np.zeros(n, dtype=bool)
    # two anchors far apart, then each run between kept corners split at its worst
    far = int(np.argmax(np.hypot(ring[:, 0] - ring[0, 0], ring[:, 1] - ring[0, 1])))
    keep[[0, far]] = True
    stack = [(0, far), (far, n)]
    while stack:
        a, b = stack.pop()
        if b - a < 2:
            continue
        pa, pb = ring[a], ring[b % n]
        d = pb - pa
        length = float(np.hypot(d[0], d[1]))
        q = ring[a + 1:b] - pa
        off = np.abs(q[:, 0] * d[1] - q[:, 1] * d[0]) / length if length > 1e-9 else np.hypot(q[:, 0], q[:, 1])
        k = int(np.argmax(off))
        if off[k] > tolerance:
            keep[a + 1 + k] = True
            stack += [(a, a + 1 + k), (a + 1 + k, b)]
    return ring[keep]


def region_manifest(region, grid, offset, dressing=None, strip=400.0):
    """`beyond` for a plan with a hole in it (a tableland round a basin):
    `world-sheet-check` reads the polygons as a union, so a ring is named as
    pieces, each the plan inside a strip `strip` metres wide, drawn a metre
    and two cells wide of itself (the mesh's border runs half a cell
    outside the footprint's last nodes, a piece's drawn corner is rounded
    where two strips meet on the back's line, and no border point may lie on
    the region's edge), its corners thinned to a quarter of a metre."""
    import contourpy
    x = grid.x0 + np.arange(grid.nx) * grid.cell
    z = grid.z0 + np.arange(grid.nz) * grid.cell
    width = max(1, int(round(strip / grid.cell)))
    polys = []
    reach = 1.0 + 2.0 * grid.cell
    pad = int(np.ceil((reach + 2.0) / grid.cell)) + 1
    for i0 in range(0, grid.nx, width):
        if not region[:, i0:i0 + width].any():
            continue
        lab, _ = ndimage.label(region[:, i0:i0 + width])
        # each piece in its own box (a strip of a ring 10 km across holds
        # pieces of a node or two beside ones 4 km long)
        for k, box in enumerate(ndimage.find_objects(lab), start=1):
            if box is None:
                continue
            j0, j1 = max(box[0].start - pad, 0), min(box[0].stop + pad, grid.nz)
            a0, a1 = max(i0 + box[1].start - pad, 0), min(i0 + box[1].stop + pad, grid.nx)
            part = np.zeros((j1 - j0, a1 - a0), dtype=bool)
            part[box[0].start - j0:box[0].stop - j0, i0 + box[1].start - a0:i0 + box[1].stop - a0] = lab[box] == k
            whole = ndimage.binary_fill_holes(part)
            if (whole & ~part).sum() * grid.cell * grid.cell > 400.0:
                raise ValueError('a piece of the region has a hole: name it in narrower strips')
            # (a pinhole, a node or two the kind's footprint left out, is
            # named with the piece: the region only says where a corner may
            # stand off the footprints)
            wide = F.distance_outside(whole, grid.cell)
            lines = contourpy.contour_generator(x=x[a0:a1], y=z[j0:j1], z=wide, name='serial').lines(reach)
            line = max(lines, key=len)
            ring = _fewer(line[:-1] if np.allclose(line[0], line[-1]) else line, 0.25)
            if len(ring) >= 3:
                polys.append([[round(float(q[0] - offset[0]), 2), round(float(q[1] - offset[1]), 2)] for q in ring])
    more = {'beyond': polys}
    if dressing is not None:
        more['dressing'] = dressing
    return more


def dressing_manifest(dressing):
    """What the `remake.json` of a group with no lid, tableland or canyon says besides a sheet's fields: its
    `dressing` ('bare': no prop stands on it; gra4scn1's tableland, the owner's standing decision for tablelands and
    mesa tops). Before, a group's `dressing` reached the package only through `lid_manifest` or `region_manifest`.
    Off unless a group names it."""
    return {'dressing': dressing}


def lid_manifest(lid, grid, offset, dressing=None):
    """What a lidded ring's `remake.json` says besides a sheet's fields:
    `beyond`, the plan of the ring's inside drawn a metre wide of it
    (polygons of [x, z] metres in the sheet's model frame), and the group's
    `dressing` where it names one ('bare': no prop stands on the top)."""
    import contourpy
    wide = F.distance_outside(lid, grid.cell)
    lines = contourpy.contour_generator(x=grid.x0 + np.arange(grid.nx) * grid.cell,
                                        y=grid.z0 + np.arange(grid.nz) * grid.cell,
                                        z=wide, name='serial').lines(1.0)
    polys = []
    for line in lines:
        if len(line) < 4:
            continue
        # a corner every 5 m or so is enough for a region's edge
        step = max(1, int(round(5.0 / grid.cell)))
        ring = line[:-1:step] if np.allclose(line[0], line[-1]) else line[::step]
        polys.append([[round(float(q[0] - offset[0]), 2), round(float(q[1] - offset[1]), 2)] for q in ring])
    more = {'beyond': polys}
    if dressing is not None:
        more['dressing'] = dressing
    return more


def build_group(group, recipe, export, facts, out, provenance, only_scenes=None):
    scenes = [s for s in recipe['scenes'] if group[0] in facts[s]['place']]
    reference = recipe['reference_scene']
    chosen = recipe.get('groups', {}).get(group[0], {})
    # a crater: the out maps' by their names (a rim and its bowl, two
    # sheets), or a group that says so (lut1scn1's rings, a sheet each)
    crater = group[0].startswith('T_ACRT') or chosen.get('kind', recipe.get('kind')) == 'crater'
    # what a group that is not a crater is made as: a mountain, unless the
    # recipe or the group says a mesa (flat ground over a cliff), a pillar
    # (standing rock: a field of separate columns) or a dune (a barchan of
    # sand fitted in the footprint) or a boulder (a block of jointed rock)
    # or a canyon (a wall made the canyon's side of a tableland: `canyon.py`)
    kind = 'crater' if crater else chosen.get('kind', recipe.get('kind', 'mountain'))
    if kind not in ('crater', 'mountain', 'mesa', 'pillar', 'spire', 'dune', 'butte', 'boulder', 'canyon'):
        raise ValueError(f'{group[0]}: the recipe names a kind this tool does not make: {kind}')
    # a scene that stands the group's sheets differently from the others
    # (dou1scn1 places TLAMTNQC and QD a centimetre nearer QA and QB than
    # rec2scn1 and wou1scn1 do): the group's `apart` names it. The build
    # every scene shares is made of the other scenes alone, and a variant
    # for the scene of its own scenes alone, so each is exact where it flies
    apart = set(chosen.get('apart', ()))
    if apart:
        if only_scenes is None:
            scenes = [s for s in scenes if s not in apart]
        else:
            scenes = [s for s in scenes if s in only_scenes]
    # (a recipe's `offsets: 'turned'`, off unless named: buz1scn1's mesa, `offsets_turned`)
    offs = offsets_turned(group, facts, scenes) if recipe.get('offsets') == 'turned' else offsets_of(group, facts, scenes, export)
    height_scale = build_scale_of(recipe)
    tris = []
    for poly, off in zip(group, offs):
        t = export.triangles(poly).copy()
        if height_scale:
            t = scaled_up(t, height_scale)
        t[:, :, 0] += off[0]
        t[:, :, 2] += off[1]
        tris.append(t)
    every = np.concatenate(tris)
    lo, hi = every.reshape(-1, 3).min(0), every.reshape(-1, 3).max(0)
    across = float(max(hi[0] - lo[0], hi[2] - lo[2]))

    # the style: the kind's defaults, the size class's, the group's own
    style = chosen.get('style') or ('small' if crater and across < recipe['small_crater_under'] else 'standard')
    params = dict(recipe[kind]['standard'])
    params.update(recipe[kind].get(style, {}))
    params.update(chosen.get('params', {}))
    mesh_spec = dict(recipe['mesh'][kind]['standard'])
    mesh_spec.update(recipe['mesh'][kind].get(style, {}))
    mesh_spec.update(chosen.get('mesh', {}))
    cell = mesh_spec['cell']

    # the floors: the reference scene's is where the heights are read from,
    # the lowest of any scene is where the border lies
    for poly in group:
        for s in scenes:
            if abs(facts[s]['floors'][poly] - facts[s]['floors'][group[0]]) > 1e-6:
                raise ValueError(f'{s}: {poly} and {group[0]} stand at different heights')
    floors = [facts[s]['floors'][group[0]] for s in scenes]
    cut_floor = None
    if chosen.get('floor_cut'):
        floors, cut_floor = floor_cut_of(chosen['floor_cut'], scenes, facts, group[0], only_scenes)
    if reference in scenes:
        floor_ref = facts[reference]['floors'][group[0]]
    else:
        # a group the reference scene does not place is seated on the
        # highest floor any scene gives it
        floor_ref = max(floors or [0.0])
    floor_low = min(floors or [0.0])
    if floors and max(floors) > floor_ref + 1e-6:
        # a foot under a scene's plane is a fall at the outline there
        high = [s for s in scenes if facts[s]['floors'][group[0]] > floor_ref + 1e-6]
        raise ValueError(f'{group[0]}: the floor of {high} lies over the reference scene\'s; the outline would be '
                         f'buried there. Seat the group in the scene with the highest floor')
    if height_scale:
        floor_ref, floor_low = floor_ref * height_scale, floor_low * height_scale
    plinth = floor_ref - floor_low
    if chosen.get('stand_on') is not None:
        # (a group's `stand_on`, off unless it names one: spa's crags on the deck's level top, `stand_on_of`)
        floor_ref, floor_low, plinth = stand_on_of(chosen['stand_on'], every, floors)

    margin = 4.0 * cell + 2.0
    if kind == 'canyon':
        # the tableland lies behind the wall, outside the original's box
        margin += Canyon.room(params, float(hi[1] - floor_ref))
    if chosen.get('tableland') is not None:
        margin += tableland_room(float(hi[1] - floor_ref), chosen['tableland'])
    if chosen.get('air') is not None:
        # the band the kind grows over and the back behind it lie past the box
        margin += air_room(float(hi[1] - floor_ref), chosen['air'])
    grid =F.Grid.around((lo[0], lo[2]), (hi[0], hi[2]), cell, margin)
    h0, m0 = F.rasterise(every, grid)
    if crater and params.get('pit'):
        # a crater's pit keeps the original's ground under the floor
        h0 = np.where(m0, h0 - floor_ref, 0.0)
    else:
        h0 = np.where(m0, np.maximum(h0 - floor_ref, 0.0), 0.0)
    member_masks = [F.rasterise(t, grid)[1] for t in tris]
    # pinholes along a seam: where a scene places two sheets of one hill a
    # centimetre apart (sur1scn1's TLBMTNZA and TLBMTNZB), a node on the
    # seam's line lies in neither sheet. Left as a hole it is a piece of
    # outline, and the synthesis digs to the floor there: ten pits along a
    # ridge 360 m up. A hole of a few nodes inside a mountain's footprint
    # is closed with its neighbours' height
    seam_nodes = 0
    if not crater:
        holes = ndimage.binary_fill_holes(m0) & ~m0
        if holes.any():
            lab, n = ndimage.label(holes)
            sizes = np.asarray(ndimage.sum(holes, lab, range(1, n + 1)))
            small = np.isin(lab, 1 + np.nonzero(sizes * cell * cell <= SEAM_HOLE_M2)[0])
            if small.any():
                around = ndimage.grey_dilation(h0, size=(5, 5))
                h0 = np.where(small, around, h0)
                m0 = m0 | small
                seam_nodes = int(small.sum())

    # a group's `lid`: a ring of wall with nothing over its top (sig2scn1's
    # four mesas: from above each is a hollow ring with the floor inside) is
    # read as closed, its inside level ground at the ring's own top, so the
    # group's kind makes a mesa of it. The ground inside the ring is not the
    # original's footprint: the package names that plan as `beyond`
    # (`world-sheet-check`: a corner there may stand over the ground outside
    # the footprints), as a canyon wall names its tableland
    lid = None
    if chosen.get('lid') and not crater:
        closed = lid_of(h0, m0)
        if closed is None:
            raise ValueError(f'{group[0]}: a lid is for a ring, and this footprint has no inside')
        h0, m0, lid = closed
        if len(member_masks) == 1:
            member_masks[0] = member_masks[0] | lid
    # a group's `tableland`: a ring of walls round a basin (sig2scn1's outer
    # ring, four sheets joined end to end, the faces looking in) has nothing
    # behind its faces. It is read with level ground behind it at the walls'
    # top, the kind makes the basin's side of that plateau, and `dive` then
    # ends it in a plain back cliff whose foot lies under the ground (the
    # relief behind is not flat and differs from scene to scene: the mcc
    # canyon walls' answer, terrain-anew.md)
    table = None
    if chosen.get('tableland') is not None and not crater:
        table = tableland_of(h0, m0, cell, chosen['tableland'])
        h0, m0 = table['h0'], table['m0']
    # a group's `air`: a sheet whose borders end in the air (lut3scn1's
    # valley, a cut block: the west side's west border 212 to 355 m up, its
    # ends cut from the floor up) does not come down to the floor there. The
    # kind grows its mass over a band past those borders as if the ground
    # went on, the surface is cut at the original's edge, and a plain back
    # dives from it under the relief (`air_cliff`, after the kind)
    air = None
    if chosen.get('air') is not None and not crater:
        if kind != 'mountain':
            raise ValueError(f'{group[0]}: air is for the mountain kind, and this group is a {kind}')
        air = air_of(h0, m0, grid, every - np.array([0.0, floor_ref, 0.0]), chosen['air'],
                     taken=others_of(group, facts, scenes, export, grid))
    # a group's `seam` and `pit` (off unless it names them): mou1scn1's T_1DSHLD, its table's border held to the
    # archive's dish and its shaft under the station made a pit; each ring's inside is ground for the kind to read
    seam = None
    if chosen.get('seam') is not None and kind == 'mountain':
        seam = seam_of(group, chosen['seam'], facts, reference, export, grid, floor_ref)
        h0, m0 = np.where(seam['inside'], seam['h'], h0), m0 | seam['inside']
    pit = None
    if chosen.get('pit') is not None and kind == 'mountain':
        pit = pit_of(every, chosen['pit'], grid, floor_ref, facts, reference, group, seam)
        h0, m0 = np.where(pit['inside'], pit['plane_h'], h0), m0 | pit['inside']
    rings = [r for r in (seam, pit) if r is not None]

    # what stands on the group: structures hold the original's surface,
    # markers and spawns keep gentle ground
    # a group may open a structure the recipe's `under` holds it over (the
    # owner's checklist 27: med1scn1's road wants "open gaps through ranges G
    # and L"): the mountain is then drawn back from it like any other, by
    # the group's own clearance, and the road runs through on the floor
    opened = {p.upper() for p in chosen.get('open', ())}
    pads, points = [], []
    for s in scenes:
        for poly, off in zip(group, offs):
            if len(facts[s]['structures'][poly]):
                pads.append(facts[s]['structures'][poly] + off)
            for name, samples in facts[s]['under'][poly].items():
                if name in opened and len(samples):
                    pads.append(samples + off)
            if len(facts[s]['over'][poly]):
                points.append(facts[s]['over'][poly] + off)
    # a group's `keep_forms` (lut3scn1's three ring walls) and `meander` (its
    # benches' edges wander): the original read through a slow warp of the
    # plan, still at what stands on it, at the kept forms and at its border
    forms = forms_of(chosen.get('keep_forms'), facts, reference, group) if not crater else None
    if (forms or chosen.get('base') is not None) and kind != 'mountain':
        raise ValueError(f'{group[0]}: base and keep_forms are for the mountain kind, and this group is a {kind}')
    if chosen.get('meander') is not None and not crater:
        still = np.concatenate(pads + points) if pads or points else None
        h0, _, report_meander = meander_of(h0, m0, grid, chosen['meander'], still,
                                           F.seed_of(f"{recipe['seed']} {group[0]}", 'meander'), forms)
    # a group's `ramp`: a way up cut into the original's heights before its
    # kind reads them (`ramp.py`: wol1scn1's slabs have none of their own),
    # clear of every marker, spawn and structure over the group
    made_ramp = None
    if chosen.get('ramp') is not None and not crater:
        h0, made_ramp = Ramp.cut(h0, m0, grid, chosen['ramp'], avoid=np.concatenate(pads + points) if pads or points else None)
    # a structure stands on the floor (every one over these sheets does):
    # a mountain is drawn back from it, so it has flat ground round it; a
    # crater's new surface passes under it as the original's did
    # A group's `hold` says otherwise: its structures stand on its top (mcc2scn1's
    # base on TL1MCCHA, 23 m up), so the ground under them is held at the
    # original's, fading out over `hold_fall` metres, and nothing is drawn back
    keep = None
    clear = None
    if pads and chosen.get('hold'):
        keep = disc_weight(np.concatenate(pads), grid, chosen.get('clear', recipe['structures']['clear']),
                           chosen.get('hold_fall', 8.0))
    elif pads and not crater and chosen.get('under') is None and chosen.get('table') is None:
        # (a group's `table` holds what stands on it as the original's: nothing is drawn back)
        w = disc_weight(np.concatenate(pads), grid, chosen.get('clear', recipe['structures']['clear']), 1.0)
        clear = w > 0.0 if w is not None else None
    # and `hold_above`: the group's top, its ground at or over that share of
    # its height, is held whole (a flat top a base stands on is not a summit
    # for the mountain's blur to round), eased in over `hold_fall` metres
    if chosen.get('hold_above') is not None and not crater:
        top = np.where(m0, h0, 0.0) >= chosen['hold_above'] * float(h0[m0].max())
        # `hold_inset`: its edge drawn in (`held_inset`); off unless a group names it
        if chosen.get('hold_inset'):
            top = held_inset(top, cell, chosen['hold_inset'])
        reach = ndimage.distance_transform_edt(~top) * cell - ndimage.distance_transform_edt(top) * cell
        # its edge wanders by `hold_wander` metres either way (the original's
        # top is a polygon of a few facets; held as it is, its edge reads)
        if chosen.get('hold_wander'):
            gx, gz = grid.xz()
            reach = reach + chosen['hold_wander'] * F.fbm(gx, gz, F.seed_of(f"{recipe['seed']} {group[0]}", 'hold'), 45.0, 3)
        held_top = 1.0 - F.smootherstep(0.0, chosen.get('hold_fall', 8.0), reach)
        keep = held_top if keep is None else np.maximum(keep, held_top)
    if chosen.get('hold_benches') is not None and not crater:
        # (a group's `hold_benches`, off unless it names them: spa's crag D's two benches, `benches_held`)
        keep = np.maximum(keep if keep is not None else 0.0, benches_held(h0, m0, grid, chosen['hold_benches'])[0])
    # and `hold_level`: round what stands on the original's level ground (a
    # town on a plateau), its ground held whole far wider than `clear`
    held_level_samples = None
    if pads and chosen.get('hold_level') is not None and not crater:
        wide, held_level_samples = held_level(np.concatenate(pads), h0, m0, grid, chosen['hold_level'])
        if wide is not None:
            keep = wide if keep is None else np.maximum(keep, wide)
    gentle = None
    if chosen.get('ledge') and points:
        points = [apart_from(q, chosen['ledge']['at']) for q in points]
    if points:
        w = disc_weight(np.concatenate(points), grid, recipe['markers']['inner'], recipe['markers']['fall'])
        if w is not None:
            gentle = 90.0 - (90.0 - recipe['markers']['slope']) * w

    seed = f"{recipe['seed']} {group[0]}"
    held_table = None
    if chosen.get('table') is not None and kind == 'mountain':
        held_table, report_table = table_of(every - np.array([0.0, floor_ref, 0.0]), m0, h0, grid, chosen['table'],
                                            rings, pads, seed, way=params.get('way'))
    # a group's `terrace` and `crater_top` (off unless it names them: gra1scn1's TL1GRAVA): the kind reads the
    # original with the body sunk by its wall near the walls, and with the summit's pit filled
    kind_h0 = h0
    terrace = None
    if chosen.get('terrace') is not None and kind == 'mountain':
        kind_h0, terrace = terrace_input(kind_h0, m0, grid, chosen['terrace'])
    summit_pit = None
    if chosen.get('crater_top') is not None and kind == 'mountain':
        kind_h0, summit_pit = crater_top_input(kind_h0, m0, grid, chosen['crater_top'])
        if summit_pit['keep'] is not None:
            # (a crater's `hold`: the filled summit kept by the kind round the crest)
            keep = summit_pit['keep'] if keep is None else np.maximum(keep, summit_pit['keep'])
    # a group's `seat` (off unless it names one: iva3scn1's TL1IVAME): the mesa reads its plateau cut down to the level
    # and handed to it by name, and the hills on it are made after (`seat_of`); `under` with `calm`: its rim held plain
    seat = None
    if chosen.get('seat') is not None and kind == 'mesa':
        kind_h0, _, seat = seat_input(kind_h0, m0, grid, chosen['seat'])
        if seat['closed'] is not None:
            # (its `close`: a crack across the plateau closed at the level; `seat_closed`)
            m0, h0 = m0 | seat['closed'], np.where(seat['closed'], seat['level'], h0)
    calm = None
    if chosen.get('under') is not None and chosen['under'].get('calm') and pads and kind == 'mesa':
        calm = under_calm_of(np.concatenate(pads), grid, chosen['under'])
    if chosen.get('hold_floor') is not None and chosen['hold_floor'].get('calm') and kind == 'mesa':
        held_floor = floor_calm_of(h0, m0, grid, chosen['hold_floor'])
        calm = held_floor if calm is None else calm if held_floor is None else np.maximum(calm, held_floor)
    caps = []
    if crater:
        if len(tris) > 1:
            rim = B.border_edges(tris[1]).reshape(-1, 3)
            centre = (float(rim[:, 0].mean()), float(rim[:, 2].mean()))
        else:
            # a ring of one sheet: the middle of its high ground (its rim)
            gx, gz = grid.xz()
            high = m0 & (h0 >= 0.6 * float(h0[m0].max()))
            centre = (float(gx[high].mean()), float(gz[high].mean()))
        h, m1, report = C.synthesise(h0, m0, grid, centre, seed, params, keep=keep)
    elif kind == 'mesa':
        named = None
        if chosen.get('plateau_above') is not None:
            named = plateau_above_of(h0, m0, chosen['plateau_above'], cell, params)
        if seat is not None:
            named = seat['body']
        h, m1, report = Mesa.synthesise(kind_h0, m0, grid, seed, params, keep=keep, gentle=gentle, clear=clear,
                                        **({'plateau': table['plateau']} if table is not None else
                                           {'plateau': named} if named is not None else {}),
                                        **({'calm': calm} if calm is not None else {}))
        report.pop('parts', None)
        if chosen.get('hold_kept') and keep is not None:
            # (a group's `hold_kept`, off unless named: buz1scn1's mesa, `held_kept`)
            h, report['held_kept'] = held_kept(h, h0, m0, m1, keep)
    elif kind == 'butte':
        h, m1, report = Butte.synthesise(h0, m0, grid, seed, params, keep=keep, gentle=gentle, clear=clear)
        parts = report.pop('parts', None)
        if parts:
            (Path(out) / 'fields').mkdir(exist_ok=True)
            np.savez_compressed(Path(out) / 'fields' / f'{group[0].lower()}-parts.npz', **parts)
    elif kind == 'dune':
        h, m1, report = Dune.synthesise(h0, m0, grid, seed, params, keep=keep, gentle=gentle, clear=clear)
    elif kind == 'boulder':
        h, m1, report = Boulder.synthesise(h0, m0, grid, seed, params, keep=keep, gentle=gentle, clear=clear)
    elif kind == 'canyon':
        if len(group) != 1 or pads or (points and not chosen.get('cave')):
            raise ValueError(f'{group[0]}: a canyon wall is one sheet with nothing standing on it')
        wishes = {k: chosen[k] for k in ('join_foot', 'cave') if k in chosen}
        play = [facts[s]['every'][group[0]] for s in scenes if len(facts[s]['every'][group[0]])]
        every_floor = every - np.array([0.0, floor_ref, 0.0])
        h, m1, report = Canyon.synthesise(every_floor, 0.0, h0, m0, grid, seed, params, mesh=mesh_spec,
                                               play=np.concatenate(play) if play else None, **({'extra': wishes} if wishes else {}))
        canyon = report.pop('_mesh')
        if canyon.get('cave') is not None:
            canyon['cave']['work'] = str(Path(out) / 'cave' / group[0].lower())
        parts = report.pop('parts', None)
        if parts:
            (Path(out) / 'fields').mkdir(exist_ok=True)
            np.savez_compressed(Path(out) / 'fields' / f'{group[0].lower()}-parts.npz', **parts)
    elif kind == 'pillar':
        h, m1, report = Pillar.synthesise(h0, m0, grid, seed, params, keep=keep, gentle=gentle, clear=clear)
    elif kind == 'spire':
        # the shelves (rog1scn1's five ledges on each spire): each named
        # sheet's own footprint, in the spire's frame, and the height of its
        # top over the floor. The ledges are what stands on the spire, so
        # the structures' clearance is not taken from it: they are part of
        # the rock here, not something it is drawn back from
        names = [p.upper() for p in chosen.get('shelves', ())]
        shelves = []
        if names:
            offsets = offsets_of([group[0]] + names, facts, scenes, export)[1:]
            for name, off in zip(names, offsets):
                for s in scenes:
                    if abs(facts[s]['floors'][name] - facts[s]['floors'][group[0]]) > 1e-6:
                        raise ValueError(f'{s}: {name} and {group[0]} stand at different heights')
                t = export.triangles(name).copy()
                if height_scale:
                    t = scaled_up(t, height_scale)
                t[:, :, 0] += off[0]
                t[:, :, 2] += off[1]
                shelves.append((name, F.rasterise(t, grid)[1], float(t[:, :, 1].max()) - floor_ref))
        h, m1, report = Spire.synthesise(h0, m0, grid, seed, params, keep=keep, gentle=gentle,
                                         clear=None if names else clear, shelves=shelves)
        levels = report.pop('shelf_levels')
        caps = [(name, off, level, height) for (name, level, height), off in
                zip(sorted(levels, key=lambda row: names.index(row[0])), offsets)] if names else []
    else:
        h, m1, report = M.synthesise(kind_h0, m0, grid, seed, params, keep=keep, gentle=gentle, clear=clear,
                                     **({'air': air['band']} if air is not None else {}),
                                     **({'base': chosen['base']} if chosen.get('base') is not None else {}),
                                     **({'forms': forms} if forms else {}),
                                     **({'table_hold': held_table} if held_table is not None else {}))
    if held_table is not None:
        report['table'] = report_table
    if seat is not None:
        h, report['seat'] = seat_of(h, m1, grid, seat, recipe, seed, points)
    if rings:
        # the held rings' insides are no ground of the group's: the dish's own, the pit's floor
        m1 = m1 & ~np.logical_or.reduce([r['inside'] for r in rings])
    if chosen.get('meander') is not None and not crater:
        report['meander'] = report_meander
    if chosen.get('hold_floor') is not None and not crater:
        h, report['hold_floor'] = hold_floor_of(h, m1, h0, m0, cell, chosen['hold_floor'])
    if chosen.get('ledge') and not crater:
        h, report['ledges'] = ledges_of(h, m1, h0, grid, chosen['ledge'], params, seed)
    if terrace is not None:
        h, m1, report['terrace'] = terrace_of(h, m1, grid, terrace, seed, pads, points)
    if summit_pit is not None:
        cut = summit_pit
        if summit_pit['spec'].get('cone') is not None:
            # (a crater's `cone`: the original's own cone, smoothed, the kind's detail on it; the crater cut in that)
            h, cut, report['crater_cone'] = crater_cone_of(h, m1, h0, m0, grid, summit_pit,
                                                           summit_pit['spec']['cone'], seed)
        h, report['crater_top'] = crater_top_of(h, m1, grid, cut, seed)
    if made_ramp is not None:
        report['made_ramp'] = made_ramp
    if held_level_samples is not None:
        report['hold_level_samples'] = held_level_samples
    behind = None
    if table is not None:
        h, m1, behind, border_field = dive(h, m1, table)
        report['tableland'] = {'back_m': float(table['spec']['back']), 'back_run_m': float(table['run']),
                               'depth_m': float(table['spec']['depth']), 'gap_nodes_closed': table['closed_nodes'],
                               'behind_m2': float(behind.sum() * cell * cell)}
    if air is not None:
        crease_pts = air_crease(h, air, grid)
        h, m1, behind, border_field, report['air'] = air_cliff(h, m1, m0, air, grid)
        if crease_pts is not None:
            # (only those well inside the sheet: where an open edge comes down
            # to the floor, the seated foot's outline lies inside it)
            deep = F.distance_inside(m1, cell) >= 2.0 * cell
            i = np.clip(np.round((crease_pts[:, 0] - grid.x0) / cell).astype(int), 0, grid.nx - 1)
            j = np.clip(np.round((crease_pts[:, 1] - grid.z0) / cell).astype(int), 0, grid.nz - 1)
            crease_pts = crease_pts[deep[j, i]]
            report['air']['crease_points'] = int(len(crease_pts))
    # a group's `under`: where a structure stands over the group its new
    # ground lies `drop` under the original's or lower (never over it: a
    # structure is not buried deeper than it was), within `clear` metres of
    # its footprint and easing out over `fall` (lut1scn1's small rings, a
    # ruin a third over a rim 1 m high: holding the original's facets there
    # took 6,000 triangles of a ring 25 m across; lut2scn1's scar, the aircraft's
    # body at its point: the ridges run up under it instead of stopping 6 m short)
    under_fine = None
    if chosen.get('under') is not None and pads:
        spec = chosen['under']
        w = disc_weight(np.concatenate(pads), grid, spec.get('clear', 1.0), spec.get('fall', 2.0))
        under_fine = under_fine_of(w, mesh_spec)
        if w is not None:
            ground0 = np.where(m0, h0, 0.0)
            if spec.get('reach'):
                # `reach`: the original's ground is read as the lowest within
                # this many metres (sig2scn1's wreck lies against faces of 85
                # degrees in the furrow's crook: a node half a metre from such
                # a face's foot stands metres up it, and the mesh between the
                # two would rise over the original at the foot)
                r = max(1, int(round(spec['reach'] / cell)))
                jj, ii = np.ogrid[-r:r + 1, -r:r + 1]
                ground0 = ndimage.minimum_filter(ground0, footprint=(jj * jj + ii * ii) <= r * r, mode='nearest')
            lowered = np.minimum(h, np.maximum(ground0 - spec.get('drop', 0.06), 0.0))
            report['under_lowered_most_m'] = float(((h - lowered) * w).max())
            h = h * (1.0 - w) + lowered * w

    # the seat: the outline lies exactly on the reference scene's floor and
    # the surface rises from there, so in the out maps no part of a sheet is
    # under the ground (a Mech's feet take the sheet wherever one lies under
    # them, and a foot 0.28 m under the plane was a fall at every outline)
    if cut_floor is not None:
        h, m1 = cut_at(h, m1, cut_floor - floor_ref, cell)
        report['floor_cut'] = {'at_m': cut_floor, 'over_reference_m': cut_floor - floor_ref,
                               'footprint_m2': float(m1.sum() * cell * cell)}
        floor_ref = floor_low = cut_floor
        plinth = 0.0
    total = h
    # a group's `road` (off unless it names one: iva3scn1's TL1IVAME; `road.py`): the original's road band held
    band = Road.hold(h, m1, grid, chosen['road'], group, offs, export, floor_ref, every, height_scale,
                     spacing=mesh_spec['spacing']) if chosen.get('road') else None
    if band is not None:
        total, h, m1, report['road'] = band['h'], band['h'], band['m1'], band['report']

    mesh_report = {}
    most = mesh_spec['max_points'] * (len(group) if mesh_spec.get('per_sheet') else 1)
    if kind == 'canyon':
        pts, heights, simplices = Canyon.triangulate(total, m1, grid, {**mesh_spec, 'max_points': most}, canyon,
                                                     report=mesh_report)
    else:
        # a group's `hold_tolerance` (its mesh): the ground it holds whole for
        # its structures followed to that, nodes `hold_separation` apart
        # (dow2scn1's berm, its wreck on the flank); without it, as before
        fine = None
        creases = None
        if keep is not None and mesh_spec.get('hold_tolerance') is not None:
            fine = keep >= 0.999
            # the original's creases there, as points on its triangles' edges
            # with its own heights, half a cell apart: the new facets then
            # meet where the original's do (a node snapped to the grid leaves
            # the facet across a crease up to 3 cm proud: dow2's berm). Only
            # those held whole and a metre or more inside the footprint, where
            # no border edge is near
            edges = every[:, [[0, 1], [1, 2], [2, 0]]].reshape(-1, 2, 3)
            longest = float(np.linalg.norm(edges[:, 1, [0, 2]] - edges[:, 0, [0, 2]], axis=1).max())
            steps = np.linspace(0.0, 1.0, 1 + int(np.ceil(2.0 * longest / grid.cell)))
            along = (edges[:, None, 0, :] + steps[None, :, None] * (edges[:, None, 1, :] - edges[:, None, 0, :])).reshape(-1, 3)
            i = np.round((along[:, 0] - grid.x0) / grid.cell).astype(int)
            j = np.round((along[:, 2] - grid.z0) / grid.cell).astype(int)
            ok = (i >= 0) & (j >= 0) & (i < grid.nx) & (j < grid.nz)
            along, i, j = along[ok], i[ok], j[ok]
            deep = ndimage.distance_transform_edt(m1) * grid.cell >= 1.0
            on = fine[j, i] & deep[j, i] & (along[:, 1] > 0.0)
            creases = np.unique(np.round(along[on][:, [0, 2, 1]], 4), axis=0)
        fine_tolerance = mesh_spec.get('hold_tolerance')
        if under_fine is not None:
            fine, fine_tolerance = under_fine if fine is None else fine | under_fine, mesh_spec['under_tolerance']
        if mesh_spec.get('way_tolerance') is not None and params.get('way'):
            # a group's `way` with the mesh's `way_tolerance` (off unless named): the way's ground followed to it
            # first, so a mesh short of points does not stand faces past the walk on the way
            way_fine = (M.way_sector(grid, params['way']) > 0.5) & m1
            fine, fine_tolerance = way_fine if fine is None else fine | way_fine, mesh_spec['way_tolerance']
        if mesh_spec.get('pit_reach') is not None and pit is not None:
            fine, fine_tolerance = pit_fine(fine, fine_tolerance, pit, m1, grid, mesh_spec)
        mesh_args = dict(coarse=mesh_spec.get('coarse', 24.0), fine=fine, fine_tolerance=fine_tolerance,
                         fine_separation=mesh_spec.get('hold_separation', 2.0 * grid.cell),
                         extra=creases if air is None or crease_pts is None else
                         (crease_pts if creases is None else np.concatenate([creases, crease_pts])),
                         **({'border_field': border_field} if table is not None or air is not None else {}),
                         **({'held': [r['ring'] for r in rings]} if rings else {}))
        base = None
        if band is not None and band.get('first') is not None:
            # a road's `curve` (off unless a group's road names it): the mesh first as it is without (its rounds and
            # budget move with the road's own points, and ground held far from the road followed or not by them),
            # then again over that one's nodes, new ones only within `near` metres of the road's lines, old or new
            first_report = {'_nodes': None}
            first_pts, first_heights, first_simplices = Mesh.triangulate(
                total, m1, grid, mesh_spec['spacing'], mesh_spec['tolerance'], most, report=first_report,
                kept=band['first'], **mesh_args)
            marks = np.zeros(m1.shape, dtype=bool)
            for e in (band['first']['edges'], band['kept']['edges']):
                q = np.concatenate([np.linspace(a[:2], b[:2], max(2, int(np.ceil(np.hypot(*(b[:2] - a[:2])) / (0.25 * grid.cell))) + 1))
                                    for a, b in np.asarray(e, dtype=np.float64)])
                i = np.clip(np.round((q[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)
                j = np.clip(np.round((q[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1)
                marks[j, i] = True
            near_m = float(chosen['road'].get('near', 12.0))
            near = ndimage.distance_transform_edt(~marks) * grid.cell <= near_m
            # the places kept exactly as flown (the bridge's ends, the ramps with their feet and tops; wr8-roadgeo3):
            # no new node there, the first pass's nodes standing and its points along the road's lines, the rows at
            # the first pass's surface (`road_curve.as_flown`)
            keep = band.get('keep')
            kept_second = band['kept']
            as_flown = None
            if keep is not None and keep.any():
                from matplotlib.tri import LinearTriInterpolator, Triangulation
                surface = LinearTriInterpolator(Triangulation(first_pts[:, 0], first_pts[:, 1], first_simplices),
                                                first_heights)
                # the dips: the first pass's border points within 3 m of a ramp's edge (a sloped line of the road's)
                # and more than a centimetre off its height there (the sheet's outline cutting the ramp's foot)
                fe = np.asarray(band['first']['edges'], dtype=np.float64)
                fe = fe[np.abs(fe[:, 1, 2] - fe[:, 0, 2]) > 0.5]
                nb = int(first_report['border_points'])
                dips = np.zeros((0, 2))
                if len(fe):
                    bd, bw, bt = RoadCurve._seg_distance(first_pts[:nb], fe[:, 0, :2], fe[:, 1, :2])
                    along = fe[bw, 0, 2] + bt * (fe[bw, 1, 2] - fe[bw, 0, 2])
                    dips = first_pts[:nb][(bd < 3.0) & (np.abs(first_heights[:nb] - along) > 0.01)]
                kept_second, as_flown = RoadCurve.as_flown(band['kept'], band['first'], keep, grid, surface, dips=dips)
                near = near & ~keep
            base = {'nodes': first_report.pop('_nodes'), 'error': first_report.pop('_error'), 'pts': first_pts,
                    'simplices': first_simplices, 'near': near}
            mesh_report['first_pass'] = {k: first_report.get(k) for k in (
                'points', 'triangles', 'rounds', 'worst_error_m', 'fine_worst_error_m', 'kept_points')}
            mesh_report['first_pass']['near_m'] = near_m
            if as_flown is not None:
                mesh_report['first_pass']['as_flown'] = {**as_flown, 'keep_m2': float(keep.sum() * grid.cell ** 2)}
        pts, heights, simplices = Mesh.triangulate(total, m1, grid, mesh_spec['spacing'], mesh_spec['tolerance'],
                                                   most, report=mesh_report,
                                                   **mesh_args,
                                                   **({'kept': band['kept'] if base is None else kept_second}
                                                      if band is not None else {}),
                                                   **({'base': base} if base is not None else {}))
        if rings and mesh_report['held_edges_missing']:
            raise ValueError(f"{group[0]}: {mesh_report['held_edges_missing']} segments of a held ring are no edge of the mesh")
        if table is not None:
            # every border point the mesh put under the floor is in the plan
            # the package names: the nodes round it, and one more each way
            # (the smooth outline stands up to a node off the footprint's
            # own in a corner, and `dive` names two from it: a point 0.9 m
            # down at the north tip lay just outside)
            under = pts[:mesh_report['border_points']][heights[:mesh_report['border_points']] < 0.0]
            if len(under):
                marks = np.zeros_like(m1)
                i = np.clip(np.floor((under[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 2)
                j = np.clip(np.floor((under[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 2)
                for dj in (0, 1):
                    for di in (0, 1):
                        marks[j + dj, i + di] = True
                behind = behind | ndimage.binary_dilation(marks, structure=np.ones((3, 3), dtype=bool))
        if air is not None:
            behind = air_marks(behind, pts, heights, mesh_report['border_points'], grid, m1)
    # the faces as the simulation will meet them: the AI walks one under 40
    # degrees, a Mech's feet hold to 45
    corners = np.stack([pts[simplices][:, :, 0], heights[simplices], pts[simplices][:, :, 1]], axis=-1)
    face_n = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    face_area = np.linalg.norm(face_n, axis=1) / 2.0
    face_slope = np.degrees(np.arccos(np.clip(np.abs(face_n[:, 1]) / np.maximum(2.0 * face_area, 1e-12), 0.0, 1.0)))
    plan_area = np.abs(face_n[:, 1]) / 2.0
    mid = pts[simplices].mean(axis=1)
    mesh_report['faces_under_40_share'] = float(plan_area[face_slope < 40.0].sum() / plan_area.sum())
    mesh_report['faces_40_to_45_share'] = float(plan_area[(face_slope >= 40.0) & (face_slope < 45.0)].sum() / plan_area.sum())
    mesh_report['faces_past_45_share'] = float(plan_area[face_slope >= 45.0].sum() / plan_area.sum())
    mesh_report['face_steepest_deg'] = float(face_slope.max())
    walk0 = report.pop('walk0', None)
    if walk0 is not None:
        was = grid.sample(walk0.astype(np.float64), mid[:, 0], mid[:, 1]) > 0.5
        mesh_report['walkable_original_lost_share'] = float(plan_area[was & (face_slope >= 40.0)].sum() / max(plan_area[was].sum(), 1e-9))
        mesh_report['walkable_original_past_45_share'] = float(plan_area[was & (face_slope >= 45.0)].sum() / max(plan_area[was].sum(), 1e-9))
    pit_normals, pit_depth = None, None
    if pit is not None:
        # a group's `pit` (off unless it names one): its floor and walls, after the faces' figures above
        first, count = mesh_report['held_starts'][len(rings) - 1]
        pts, heights, simplices, pit_normals, pit_depth, mesh_report['pit'] = pit_closed(
            pts, heights, simplices, first, count, pit['floor'], pit['spacing'])
        mesh_report['triangles'], mesh_report['points'] = int(len(simplices)), int(len(pts))
    nrm = Mesh.normals(total, grid, pts)
    # the outline's corners: the plane's normal where the foot is gentle, the
    # faces' own where it is steep (Mesh.outline_normals says why)
    lift = mesh_spec.get('outline_normals', (15.0, 30.0))
    nrm = Mesh.outline_normals(nrm, pts, heights, simplices, lift[0], lift[1])
    if mesh_spec.get('flat_normals') is not None:
        # a recipe's mesh `flat_normals` [parallel, off, flat] (off unless named; Mesh.flat_normals says why)
        nrm, taken = Mesh.flat_normals(nrm, pts, heights, simplices, *mesh_spec['flat_normals'])
        mesh_report['flat_normals_degrees'] = [float(v) for v in mesh_spec['flat_normals']]
        mesh_report['flat_normals_taken'] = taken
    if kind == 'canyon' and canyon.get('normals') is not None:
        # a cave's own corners keep the normals its cut gave them
        nrm[canyon['normals'][0]] = canyon['normals'][1]
    if pit_normals is not None:
        for k, v in pit_normals:
            nrm[k] = v
    if mesh_spec.get('foot_normals') is not None:
        # a recipe's mesh `foot_normals` (metres; off unless named; Mesh.foot_normals says why): spa's crags
        nrm, eased = Mesh.foot_normals(nrm, heights, float(mesh_spec['foot_normals']))
        mesh_report['foot_normals_m'] = float(mesh_spec['foot_normals'])
        mesh_report['foot_normals_eased'] = eased
    mesh_report['outline_normals_degrees'] = [float(lift[0]), float(lift[1])]
    mesh_report['outline_corners'] = int((heights <= 0.0).sum())
    mesh_report['outline_corners_straight_up'] = int(((nrm[:, 0] == 0.0) & (nrm[:, 2] == 0.0) & (heights <= 0.0)).sum())
    label = Mesh.labels_of(member_masks, m1)
    lines = mesh_report.pop('_lines')

    # a bore (the owner's checklists 27 and 29: "a tunnel through range A
    # for the road", "I'd like to make the tunnel real"): the mountain as
    # meshed above, closed into a solid, with the bore and a cutting at each
    # portal taken out of it (`bore.py`). From here on the mesh is no longer
    # one height over each point: `pts` and `heights` are its vertices'
    # plan and height, with a vertex for each side of a crease
    bored = chosen.get('bore')
    if bored:
        spec = dict(Bore.DEFAULTS)
        spec.update({k: v for k, v in bored.items() if k != 'structure'})
        name = bored['structure'].upper()
        road = [facts[s]['under'][poly][name] + off for s in scenes for poly, off in zip(group, offs)
                if len(facts[s]['under'][poly].get(name, ()))]
        if not road:
            raise ValueError(f'{group[0]}: no scene lays {name} under it; a bore follows a structure the recipe\'s '
                             f'`structures.under` holds the group over')
        where = Bore.plan(total, grid, np.concatenate(road), spec)
        cv, cf, cp, cut_report = Bore.cut(pts, heights, simplices, where, spec, keep=Path(out) / 'bore' / group[0].lower())
        field_nrm = nrm
        cv, nrm, simplices, part = Bore.shaded(cv, cf, cp, lambda q: Mesh.normals(total, grid, q))
        pts, heights = cv[:, [0, 2]], cv[:, 1]
        # the outline's rule over again, on the surface's own corners; the
        # other parts' corners on the floor keep their faces' normals
        top = part == Bore.TOP
        lifted = Mesh.outline_normals(nrm, pts, heights, simplices[cp == Bore.TOP], lift[0], lift[1])
        nrm[top] = lifted[top]
        mesh_report['bore'] = {'spec': spec, 'where': where, 'cut': cut_report,
                               'surface_points_before': int(len(field_nrm))}
        mesh_report['triangles'] = int(len(simplices))
        mesh_report['points'] = int(len(pts))
    owner = Mesh.split(pts, simplices, label, grid, member_masks)
    surface = simplices

    # the skirt: where another scene's floor lies lower than the reference's,
    # a wall straight down from the outline to the lowest floor, so there
    # the foot is closed and stands on the ground. A wall has no area in
    # plan, so nothing ever stands on it, and in the out maps it is wholly
    # under the ground
    skirt_triangles = 0
    if plinth > 0.005 and bored:
        # the same wall under every open edge on the floor: the outline's,
        # the bore's walls' and the cuttings' sides'
        cv, nrm, wall, over = Bore.skirt(np.stack([pts[:, 0], heights, pts[:, 1]], axis=1), nrm, simplices, plinth)
        pts, heights = cv[:, [0, 2]], cv[:, 1]
        simplices = np.concatenate([simplices, wall])
        owner = np.concatenate([owner, owner[over]])
        skirt_triangles = int(len(wall))
    elif plinth > 0.005:
        n_border = mesh_report['border_points']
        seg = []
        start = 0
        for line in lines:
            idx = np.arange(start, start + len(line))
            seg.append(np.stack([idx, np.roll(idx, -1)], axis=1))
            start += len(line)
        seg = np.concatenate(seg)
        a, b = pts[seg[:, 0]], pts[seg[:, 1]]
        along = b - a
        side = np.stack([along[:, 1], -along[:, 0]], axis=1)
        side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
        mid = (a + b) / 2.0
        out_side = np.where(Mesh.inside_outlines(mid + side * 0.5, lines)[:, None], -side, side)
        # each border point's own outward bearing, for the wall's shading
        point_out = np.zeros((n_border, 2))
        np.add.at(point_out, seg[:, 0], out_side)
        np.add.at(point_out, seg[:, 1], out_side)
        point_out /= np.maximum(np.linalg.norm(point_out, axis=1, keepdims=True), 1e-9)
        low = len(pts) + np.arange(n_border)
        pts = np.concatenate([pts, pts[:n_border]])
        heights = np.concatenate([heights, np.full(n_border, -plinth)])
        nrm = np.concatenate([nrm, np.stack([point_out[:, 0], np.zeros(n_border), point_out[:, 1]], axis=1)])
        # (top a, top b, low b) faces `side`; turned where outward is the other way
        t1 = np.stack([seg[:, 0], seg[:, 1], low[seg[:, 1]]], axis=1)
        t2 = np.stack([seg[:, 0], low[seg[:, 1]], low[seg[:, 0]]], axis=1)
        flip = (out_side * side).sum(axis=1) < 0
        t1[flip] = t1[flip][:, [0, 2, 1]]
        t2[flip] = t2[flip][:, [0, 2, 1]]
        inner = mid - out_side * 0.5
        i = np.clip(np.round((inner[:, 0] - grid.x0) / grid.cell).astype(int), 0, grid.nx - 1)
        j = np.clip(np.round((inner[:, 1] - grid.z0) / grid.cell).astype(int), 0, grid.nz - 1)
        seg_owner = label[j, i]
        simplices = np.concatenate([simplices, t1, t2])
        owner = np.concatenate([owner, seg_owner, seg_owner])
        skirt_triangles = int(2 * len(seg))
    mesh_report['skirt_triangles'] = skirt_triangles

    # markers and spawns over the group: where they stand now
    marker_rows = []
    if points:
        slope = F.slope_degrees(total, cell)
        for q in np.concatenate(points):
            marker_rows.append({'x': float(q[0]), 'z': float(q[1]),
                                'original_m': float(grid.sample(h0, q[0], q[1])),
                                'height_m': float(grid.sample(h, q[0], q[1])),
                                'slope_deg': float(grid.sample(slope, q[0], q[1]))})

    packages = []
    for k, (poly, off) in enumerate(zip(group, offs)):
        mine = simplices[owner == k]
        if len(mine) == 0:
            raise ValueError(f'{poly}: no triangle of the group fell to it')
        used = np.unique(mine)
        remap = np.full(len(pts), -1)
        remap[used] = np.arange(len(used))
        x = pts[used, 0] - off[0]
        z = pts[used, 1] - off[1]
        y = floor_ref + heights[used]
        pos = np.round(np.stack([x, y, z], axis=1) * 100.0)
        normals = nrm[used]
        if height_scale:
            pos[:, 1], normals = scaled_down(y, normals, height_scale)
        tile = recipe.get('uv_tile_m', 16.0)
        # the skirt's lower corners stand under its upper ones: their height
        # is carried into v, so the wall has an area in the mapping too
        uv = np.stack([x / tile, (z - np.minimum(heights[used], 0.0)) / tile], axis=1)
        more = (Canyon.manifest(canyon, off) if kind == 'canyon' else
                lid_manifest(lid, grid, off, chosen.get('dressing')) if lid is not None else
                region_manifest(behind, grid, off, chosen.get('dressing')) if behind is not None else
                dressing_manifest(chosen['dressing']) if chosen.get('dressing') else None)
        held_stats = {}
        if rings:
            # the held rings (a group's `seam` and `pit`): the pit's walls carry their depth in v; the package
            # names the pit's plan `filled` (world-sheet-check: ground there up to a structure's lowest corner
            # buries nothing, the original having none) and every held corner (the levels of detail keep them)
            uv, more, held_stats = held_manifest(rings, pit, pit_depth, len(pts), used, uv, tile, off, floor_ref, more)
        stats = {'group': group, 'style': style, 'scenes': scenes, 'floor_reference_m': floor_ref,
                 'floor_lowest_m': floor_low, 'triangles': int(len(mine)), 'vertices': int(len(used)),
                 'group_report': {k2: v for k2, v in report.items() if k2 != 'params'}, 'mesh': mesh_report,
                 'markers_over': marker_rows, 'structure_samples': int(sum(len(q) for q in pads)),
                 **({'seam_nodes_closed': seam_nodes} if seam_nodes else {}),
                 'cleared_nodes': int(clear.sum()) if clear is not None else 0, **held_stats}
        folder = P.write(out, export, poly, pos, normals, uv, remap[mine],
                         {'kind': kind, 'style': style, 'seed': seed, 'params': params, 'mesh': mesh_spec,
                          **({'build_scale': [1.0, height_scale, 1.0]} if height_scale else {})},
                         stats, provenance, slope_band=recipe[kind].get('slope_band_degrees'),
                         only_scenes=only_scenes, material=recipe.get('material'),
                         **({'more': more} if more is not None else {}),
                         **({'road': chosen['road']['image']} if band is not None else {}),
                         **({'road_uv': chosen['road']['uv']} if band is not None and 'uv' in chosen['road'] else {}),
                         **({'road_fill': chosen['road']['fill']} if band is not None and 'fill' in chosen['road'] else {}),
                         **({'road_flat': mesh_spec['flat_normals']} if band is not None and mesh_spec.get('flat_normals') is not None else {}),
                         **({'road_curve': RoadCurve.shifted(band['curve'], off)} if band is not None and band.get('curve') is not None else {}))
        packages.append({'poly': poly, 'package': folder.name, 'triangles': int(len(mine))})

    # a spire's shelves: each ledge's own sheet, a cap of rock lying in its
    # bench's level top (`spire.py` says why it is a slab of its own)
    spec = {'thickness': 0.8, 'bevel': 0.6, 'inset': 1.0, 'spacing': 1.5, 'tolerance': 0.05, 'max_points': 1500,
            'coarse': 3.0}
    spec.update(recipe.get('cap', {}))
    for name, off, level, height in caps:
        inner = F.distance_inside(level, cell) > spec['inset']
        lab, n = ndimage.label(inner)
        if n == 0:
            raise ValueError(f'{name}: its bench has no level top to lay a cap in')
        sizes = np.asarray(ndimage.sum(inner, lab, range(1, n + 1)))
        inner = lab == 1 + int(np.argmax(sizes))
        slab = spec['thickness'] * np.clip(F.distance_inside(inner, cell) / spec['bevel'], 0.0, 1.0)
        cap_report = {}
        cp, ch, cs = Mesh.triangulate(slab, inner, grid, spec['spacing'], spec['tolerance'], spec['max_points'],
                                      coarse=spec['coarse'], report=cap_report)
        cap_report.pop('_lines', None)
        cn = Mesh.normals(slab, grid, cp)
        x = cp[:, 0] - off[0]
        z = cp[:, 1] - off[1]
        y = floor_ref + height - spec['thickness'] + ch
        pos = np.round(np.stack([x, y, z], axis=1) * 100.0)
        if height_scale:
            pos[:, 1], cn = scaled_down(y, cn, height_scale)
        tile = recipe.get('uv_tile_m', 16.0)
        uv = np.stack([x / tile, z / tile], axis=1)
        stats = {'group': group, 'style': style, 'scenes': scenes, 'floor_reference_m': floor_ref,
                 'triangles': int(len(cs)), 'vertices': int(len(cp)), 'cap_of': group[0],
                 'top_m': float(height), 'level_m2': float(inner.sum() * cell * cell), 'mesh': cap_report}
        folder = P.write(out, export, name, pos, cn, uv, cs,
                         {'kind': 'spire-cap', 'style': style, 'seed': seed, 'params': spec,
                          **({'build_scale': [1.0, height_scale, 1.0]} if height_scale else {})},
                         stats, provenance, slope_band=recipe[kind].get('slope_band_degrees'),
                         only_scenes=only_scenes, material=recipe.get('material'))
        packages.append({'poly': name, 'package': folder.name, 'triangles': int(len(cs))})

    fields = Path(out) / 'fields'
    fields.mkdir(exist_ok=True)
    verts = np.stack([pts[:, 0], heights, pts[:, 1]], axis=1)
    np.savez_compressed(fields / f'{group[0].lower()}.npz', h=total.astype(np.float32), h0=h0.astype(np.float32),
                        mask=m1, mask0=m0, grid=np.array([grid.x0, grid.z0, grid.cell, grid.nx, grid.nz]),
                        verts=verts, faces=surface, owner=owner[:len(surface)],
                        original=every - np.array([0.0, floor_ref, 0.0]), plinth=plinth)
    return {'group': group, 'kind': kind, 'style': style, 'across_m': across, 'skirt_m': plinth,
            'packages': packages, 'triangles': int(len(surface)), 'report': report, 'mesh': mesh_report,
            'markers_over': marker_rows}


def main(argv):
    only = None
    if '--only' in argv:
        i = argv.index('--only')
        only = {p.strip().upper() for p in argv[i + 1].split(',')}
        del argv[i:i + 2]
    variant = None
    if '--variant' in argv:
        i = argv.index('--variant')
        variant = argv[i + 1]
        del argv[i:i + 2]
    recipe_path, export_dir, markers_dir, out = (Path(a) for a in argv)
    if out.exists():
        print(f'{out} exists; this writes into a new folder')
        return 2
    recipe = json.loads(recipe_path.read_text(encoding='utf-8'))
    only_scenes = None
    if variant is not None:
        chosen = recipe.get('variants', {}).get(variant)
        if chosen is None:
            print(f'the recipe has no variant {variant}: {sorted(recipe.get("variants", {}))}')
            return 2
        only_scenes = list(chosen['scenes'])
        if any(s not in recipe['scenes'] for s in only_scenes):
            print(f'variant {variant} is for {only_scenes}, not all among the recipe\'s scenes')
            return 2
        groups = recipe.setdefault('groups', {})
        for first, more in chosen['groups'].items():
            merged = dict(groups.get(first, {}))
            for k, value in more.items():
                merged[k] = {**merged.get(k, {}), **value} if k in ('params', 'mesh') else value
            groups[first] = merged
        if only is None:
            only = {first.upper() for first in chosen['groups']}
    out.mkdir(parents=True)
    export = B.Export(export_dir)
    facts = scene_facts(markers_dir, recipe['scenes'], recipe.get('structures', {}).get('under', ()))
    here = Path(__file__).resolve().parent
    provenance = {
        'recipe_sha256': sha256(recipe_path),
        'scripts_sha256': {p.name: sha256(p) for p in sorted(here.glob('*.py'))},
        'export': str(export_dir),
        'export_sha256': sha256(Path(export_dir) / 'export.json'),
        'markers_sha256': {s: facts[s]['sha256'] for s in recipe['scenes']},
        'numpy': np.__version__,
        **({'variant': variant} if variant is not None else {}),
    }
    groups = find_groups(export, facts, recipe['reference_scene'], recipe['scenes'], recipe.get('join', ()))
    if recipe.get('alone'):
        groups = alone_groups(groups, recipe['alone'])
    summary = {'provenance': provenance, 'groups': []}
    failed = 0
    counts = defaultdict(int)
    for group in groups:
        if only is not None and not (set(group) & only):
            continue
        t0 = time.time()
        try:
            row = build_group(group, recipe, export, facts, out, provenance, only_scenes)
        except Exception as e:  # one group's failure is reported, the rest are still built
            import traceback
            traceback.print_exc()
            print(f'{group}: FAILED ({e})')
            failed += 1
            continue
        summary['groups'].append(row)
        r, m = row['report'], row['mesh']
        counts[row['kind']] += row['triangles']
        if row['kind'] == 'canyon':
            note = (f"top {r['summit_m']:.1f} m (original {r['summit_original_m']:.1f}), footprint "
                    f"{r['footprint_m2'] / r['footprint_original_m2']:.1f}x; the rim {r['rim_behind_foot_m'][2]:.0f} m "
                    f"behind the foot line (median), the talus to {r['talus_top_m'][1]:.0f} m up (median), "
                    f"{r['pinnacles']} pinnacles, steepest face {m['face_steepest_deg']:.1f} deg, "
                    f"{m['toe_points']} toe points of {m['border_points']} on the border")
        elif row['kind'] in ('mountain', 'mesa', 'pillar', 'spire', 'dune', 'butte', 'boulder'):
            note = (f"summit {r['summit_m']:.1f} m (original {r['summit_original_m']:.1f}), footprint "
                    f"{r['footprint_m2'] / r['footprint_original_m2']:.2f}x, volume "
                    f"{r['volume_m3'] / r['volume_original_m3']:.2f}x; faces under 40 deg "
                    f"{m['faces_under_40_share']:.3f} (original's ground {r['walkable_original_share']:.3f}), of "
                    f"the original's walkable ground {m['walkable_original_lost_share']:.3f} now past 40 and "
                    f"{m['walkable_original_past_45_share']:.3f} past 45, steepest face {m['face_steepest_deg']:.1f} deg; "
                    f"walked to from the floor: {r['reach_top_m']:.0f} m up (original {r['reach_top_original_m']:.0f})")
        else:
            note = (f"across {r['across_m']:.0f} m (original {r['across_original_m']:.0f}), crest "
                    f"{r['crest_m']:.1f} m (original mean {r['crest_original_m']:.1f}, max "
                    f"{r['crest_original_max_m']:.1f}), steepest {r['slope_max_deg']:.1f} deg")
        print(f"{'+'.join(row['group'])} [{row['style']}]: {note}; {m['triangles']} triangles, worst "
              f"{m['worst_error_m']:.2f} m off the field, {m['border_edges_off_the_outline']} border edges off "
              f"the outline; {time.time() - t0:.0f} s")
        sys.stdout.flush()
    (out / 'summary.json').write_text(json.dumps(summary, indent=1, default=str), encoding='utf-8')
    print(f"terrain synth: {len(summary['groups'])} groups built, {failed} failed; triangles {dict(counts)}")
    return 1 if failed else 0
