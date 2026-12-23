"""Place markings on a baked Mech: stencils, a data plate, warning signs,
hazard bands at the joints, and the slots its unit number is drawn in.

    blender -b --factory-startup --python tools/remake/markings.py -- \
        <baked-dir> <zones.png> <decals-dir> <output-dir> [--seed 3] [--insignia-forward 0]
        [--lens x,y,z ...] [--lens-at x,y,z ...] [--unpaired-plates] [--check-number-pairs]
        [--mirror-exact] [--number-under-insignia]

Reads `bake.py`'s `baked.blend`, `zones.py`'s `zones.png` and the kit
`decals.py` draws, and writes, in the bake's UV atlas:

- `markings.png` (sRGB, RGBA, straight alpha): the markings' colour, and how
  much of the texel they cover. `material.py` paints them over the paint and
  under the weather, so they chip, scratch and gather dust as the paint does,
  and takes them out of the paint mask, so camouflage does not tint them.
- `number.png` (non-colour): the unit number's slots. Red and green are the
  texel's place across and down the slot, 0 to 1; blue is 1 inside a slot.
  The number is not baked: each actor's own is drawn by the shader from the
  kit's digit strip, so a lance is not four Mechs numbered alike.
  `camo_preview.py --number` draws it as the shader will.
- `insignia.png` (non-colour, RGBA, channel-packed): the team's insignia's
  slots, the armour under each insignia plate (the `DECL` parts). Red and
  green are the texel's place across and up the plate, 0 to 1, laid out in
  `atlas.insignia_frame`; blue is 1 inside. Alpha is the insignia's own wear:
  a rank of flaking noise, so a shader cutting it at c flakes 1 - c of the
  insignia, and scratches at 0.99, which every cut shows. The insignia is not
  baked: each actor's team's is drawn by the shader, under the paint mask
  and shaded by the paint, so it wears with the paint and then some.
  `camo_preview.py --insignia` draws it as the shader will.
- `lens.png` (non-colour), with `--lens`: lenses the concept draws that the
  model has no part for, the Catapult's red targeting lens in each launcher's
  empty tube cell. Red is how much of the texel is lens; green and blue its
  place across and up the lens as seen from outside, 0 to 1 over its
  diameter (the plates' frame, so a glint sits alike on both sides).
  `material.py --lens` paints it
  after the weather, so it is glass: glossy, unworn and never camouflaged.
  Each is given by hand on one side (a point near the surface) and mirrored.
- `markings.json`: every placement, for checking and for the engine.

Placement is a rule, so every chassis is marked without work of its own:

1. The plates are `atlas.py`'s. A plate can carry a marking if it is armour
   (ARMOUR of its texels), flat (FLAT), not facing up or down (UPRIGHT), and
   large enough for the marking with a MARGIN all round.
2. Each plate is laid out in its own frame, seen from outside and upright:
   across runs to the viewer's right, up runs up. So text reads the right
   way on both sides of the Mech.
3. A marking goes where it fits entirely inside the plate's outline, eroded
   by the margin, clear of any marking already there and of the insignia on
   the armour under the insignia plates (the `DECL` parts), and **not where
   the Mech stands in front of it** within COVER_REACH (COVERED): a face
   against another part, like the Catapult's pod arms against its body, is
   one nobody sees.
4. Whatever is placed on a plate is placed on its mirror across the Mech's
   centre, when it has one (the legs are exactly mirrored): markings come in
   pairs, as a real paint shop applies them. A hazard band goes on both or
   neither, and alone only where the Mech is not symmetric.
5. What goes where. The number's slots first: on a mirrored pair of plates
   facing outward to the sides, the largest that fits both (NUMBER high,
   shrinking to fit); failing a pair, each side's own largest (arms and
   torsos are not mirrored); failing both, the front. Outward, because the
   first rule put it inside a thigh. Then hazard bands along the top of the
   plate hung just below each joint (the rig's node empties with a part),
   knees first, HAZARD_BANDS at most, each blended over a texel at its
   stripes and edge so it does not step; then the data plate and the
   warning signs, each at most once to a plate, and STENCILS stencils
   on the rest, largest plates first, one stencil to a plate: FIRST_STENCIL first,
   then the rest of the kit in a shuffled order, **each at most once** (a
   pair where mirrored), and **none within INSIGNIA_CLEAR of an insignia
   plate**, where the thigh already carries the insignia and the hazard band.
   (The owner's notes, 2026-09-26: the knee rebuild reshuffled the stencils,
   put AMMO FEED on five plates and COOLANT off the thigh; the thighs are
   busy, so it goes elsewhere.)

A slot's place runs SLOT_PAD texels past its edge, with blue 0 there: a
sample blending across the edge then reads a true place, where (0, 0) drew a
faint line of the number's or the insignia's middle round the slot.

The insignia is painted on, not drawn on the plate card, on the owner's
choice (2026-09-26): the armour under the plate carries the paint's shading,
chips and scratches, and on the Commando's thighs that paint is 98.6% intact
(no dust at that height, no edges on a flat plate), so the insignia's own
wear (INSIGNIA_CHIP, INSIGNIA_SCRATCH) is what makes it look used. The card
is not drawn. It is laid out on the armour under the card, not on the card
(`card_depth`): the cards are where the fit left the original's, on the
Catapult 24 to 70 units off its nose, where the card's own plane caught a
quarter of the square. Where the original's place straddles a fold of the
new model, `--insignia-forward` moves the cards toward the nose by hand (and
`--insignia-aside` toward the Mech's left, the Summoner's one card onto the
flat of its chest plate, 2026-12-23): the
Catapult's straddled a step between two nose panels, and the whole insignia
lands on the forward one from 40 units on; it takes 60 (the owner's call,
2026-09-27, to settle it on that panel).

Every size is a share of the Mech's height, as in `material.py`. The markings
are drawn at the atlas's resolution: a stencil at STENCIL of a 934-unit Mech
is about eight texels high, legible close up and texture from afar.

`--number-beyond X` (opt-in) keeps the unit number off side plates whose middle
stands nearer the centre line than X units: the Flashman's largest was the hub
on its hip block's side, inside the leg's pod, where nobody would read it.

`--check-number-pairs` requires a paired number to be placed successfully on
both sides before accepting it. A plate can pass the initial size check but
be covered by another part; without the check, a failed placement can stop
the search and leave an empty number map, as on the Jenner. With the option,
the search continues to other plates and smaller sizes, then the usual
independent-side fallback. It is opt-in to preserve approved older markings.
`--mirror-exact` puts a marking's twin on the mirror plate where the free
spot is nearest the marking's own place reflected across the centre line.
Without it the twin is fitted afresh, nearest the plate's middle with a
little randomness, which pairs only by chance: on the Atlas's shins the data
plate took the middle, the warning sign had equal room above and below it,
and the randomness put it above on one shin and below on the other. The
twin draws nothing random, so a layout is not the one made without the
option: the stencils are chosen and spread afresh.
"""
import json
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from atlas import bake_geometry, insignia_frame, plates  # noqa: E402

ARMOUR = 0.9          # share of a plate's texels that must be armour
FLAT = 0.97           # mean agreement of a plate's normals with their average
UPRIGHT = 0.6         # |normal.z| at most: markings go on the sides, not the tops
MARGIN = 0.005        # clear space round a marking, of the Mech's height
NUMBER = (0.075, 0.028)  # the number's height, and the least it may shrink to
STENCIL = 0.012       # a line of stencil text
PLATE = 0.024         # the data plate
SIGN = 0.022          # a warning sign
HAZARD = 0.018        # a hazard band's height; its stripes are HAZARD wide
HAZARD_LENGTH = 0.13  # longest a band runs
HAZARD_REACH = 0.15   # a joint's plate is within this of it
HAZARD_BANDS = 4      # two mirrored pairs, the knees': the owner took off the third,
                      # under the hips, on 2026-09-26
STENCILS = 12         # stencil placements, before mirroring
FIRST_STENCIL = "stencil-coolant"  # placed before the rest, so it is never left out
NUMBER_UNDER = 0.4     # the number under the insignia, of the insignia's size
NUMBER_UNDER_GAP = 0.006  # between the insignia's foot and the number, of the Mech's height
INSIGNIA_CLEAR = 0.15  # no stencil on a plate this near an insignia plate, of the Mech's height
MIRROR = 0.012        # how far a mirror plate's centre may be from the reflection
MIRROR_SEARCH = 0.04  # how far from x = 0 the centre line is looked for, of the Mech's height
DECL_REACH = 0.03     # how far the insignia runs in depth either side of the armour
                      # under its plate
CARD_GRID = 24        # rays a side over an insignia plate, finding the armour under it
COVER_REACH = 0.08    # a marking's face is covered where the Mech stands this near
COVERED = 0.5         # in front of this share of it, of the Mech's height: the
                      # Catapult's pod arms face its body across 1 to 7 units, the
                      # Commando's CAUTION pair faced its own armour at 50 (0.054)
INSIGNIA_FACING = 0.5  # a texel under a plate must face its way this much: where
                       # the armour turns away, the insignia stops, as paint would
INSIGNIA_CHIP = 0.015  # the insignia's flakes: the noise's largest, of the Mech's height
INSIGNIA_SCRATCH = 0.012  # a scratch's half-width in its noise, which is material.py's
                          # (stretched along the vertical); about 5% of the insignia
SLOT_PAD = 2          # texels past a slot's edge that carry their place
LENS = 0.037          # a lens's diameter, its ring included, of the Mech's height:
                      # 40 units on the Catapult, the red 28 of them, a tube's mouth
                      # being 34 as the original draws the lens (0.024 read small
                      # beside the tubes); the ring is the owner's (2026-09-27)
LENS_FACING = 0.7     # a texel is lens only where it faces the lens's way this much
CELL = 2.0            # a plate's layout grid, in texels: the atlas's density
                      # varies between islands, and at one texel a coarser
                      # island's texels leave holes no rectangle fits across
LIGHT = (222, 218, 204)   # stencil paints, sRGB
DARK = (24, 24, 24)
YELLOW = (226, 172, 22)


def options():
    args = sys.argv[sys.argv.index("--") + 1:]
    parsed = {"seed": 3, "insignia-forward": 0.0, "insignia-aside": 0.0, "lens": [], "lens-at": [], "unpaired-plates": False,
              "check-number-pairs": False, "mirror-exact": False, "number-under-insignia": False,
              "number-beyond": 0.0}
    positional = []
    it = iter(args)
    for arg in it:
        if arg == "--unpaired-plates":
            parsed["unpaired-plates"] = True
        elif arg == "--mirror-exact":
            parsed["mirror-exact"] = True
        elif arg == "--check-number-pairs":
            parsed["check-number-pairs"] = True
        elif arg == "--number-under-insignia":
            parsed["number-under-insignia"] = True
        elif arg == "--number-beyond":
            parsed["number-beyond"] = float(next(it))
        elif arg == "--seed":
            parsed["seed"] = int(next(it))
        elif arg == "--insignia-forward":
            parsed["insignia-forward"] = float(next(it))
        elif arg == "--insignia-aside":
            parsed["insignia-aside"] = float(next(it))
        elif arg == "--lens":
            parsed["lens"].append(tuple(float(v) for v in next(it).split(",")))
        elif arg == "--lens-at":
            parsed["lens-at"].append(tuple(float(v) for v in next(it).split(",")))
        else:
            positional.append(arg)
    parsed["baked"], parsed["zones"], parsed["decals"], parsed["out"] = (Path(p).resolve() for p in positional)
    return parsed


def load_mask(path):
    """A decal's channels, top row first, 0 to 1."""
    img = bpy.data.images.load(str(path))
    w, h = img.size
    a = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)[::-1]
    bpy.data.images.remove(img)
    return a


def shrink(a, factor):
    """Box-filter a decal down by a whole factor, so sampling it at the
    atlas's resolution averages rather than aliases."""
    k = int(factor)
    if k < 2:
        return a
    h, w = (a.shape[0] // k) * k, (a.shape[1] // k) * k
    return a[:h, :w].reshape(h // k, k, w // k, k, -1).mean(axis=(1, 3))


def bilinear(a, x, y):
    """Sample `a` (rows, cols, channels) at fractional pixel positions."""
    h, w = a.shape[:2]
    x = np.clip(x, 0, w - 1.001)
    y = np.clip(y, 0, h - 1.001)
    x0, y0 = x.astype(int), y.astype(int)
    fx, fy = (x - x0)[:, None], (y - y0)[:, None]
    return (a[y0, x0] * (1 - fx) * (1 - fy) + a[y0, x0 + 1] * fx * (1 - fy)
            + a[y0 + 1, x0] * (1 - fx) * fy + a[y0 + 1, x0 + 1] * fx * fy)


class Plate:
    """A plate's texels in its own frame, and the room left on it."""

    def __init__(self, index, texels, p, n, cell):
        self.index, self.texels = index, texels
        self.normal = n
        self.centre = p.mean(axis=0)
        forward = -n
        up = np.array([0.0, 0.0, 1.0])
        across = np.cross(forward, up)
        self.across = across / np.linalg.norm(across)
        self.up = np.cross(self.across, forward)
        d = p - self.centre
        self.s, self.t = d @ self.across, d @ self.up
        self.cell = cell
        self.origin = np.array([self.s.min(), self.t.min()])
        cols = int((self.s.max() - self.origin[0]) / cell) + 1
        rows = int((self.t.max() - self.origin[1]) / cell) + 1
        self.free = np.zeros((rows, cols), dtype=bool)
        self.free[((self.t - self.origin[1]) / cell).astype(int), ((self.s - self.origin[0]) / cell).astype(int)] = True
        # Close pinholes between texel centres, then keep only what is inside.
        grown = self.free.copy()
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            grown |= np.roll(np.roll(self.free, dy, 0), dx, 1)
        inside = grown.copy()
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            inside &= np.roll(np.roll(grown, dy, 0), dx, 1)
        self.free = inside

    def fit(self, w, h, margin, prefer=(0.0, 0.0), rng=None, near=None):
        """Where a w by h rectangle fits, clear by `margin`: its lower-left
        corner in the plate's frame, or None. Nearest the plate's middle,
        moved toward `prefer` (a direction in the frame), with a little
        randomness so a plate's markings are not all dead centre; or, given
        `near` (a point in the frame), the fit whose middle is nearest it."""
        m = int(np.ceil(margin / self.cell))
        rw, rh = int(np.ceil(w / self.cell)) + 2 * m, int(np.ceil(h / self.cell)) + 2 * m
        rows, cols = self.free.shape
        if rw > cols or rh > rows:
            return None
        c = np.pad(self.free.astype(np.int32).cumsum(0).cumsum(1), ((1, 0), (1, 0)))
        sums = c[rh:, rw:] - c[:-rh, rw:] - c[rh:, :-rw] + c[:-rh, :-rw]
        ok = np.argwhere(sums == rw * rh)
        if not len(ok):
            return None
        corner = (ok[:, [1, 0]] + m) * self.cell + self.origin
        middle = corner + np.array([w, h]) / 2
        if near is not None:
            return corner[np.argmin(np.linalg.norm(middle - np.asarray(near), axis=1))]
        score = -np.linalg.norm(middle, axis=1) + 4 * self.cell * (middle @ np.array(prefer))
        if rng is not None:
            score += rng.random(len(score)) * 3 * self.cell
        return corner[np.argmax(score)]

    def block(self, hit):
        """Mark the cells of the texels in `hit` (a mask over this plate's
        texels) as taken."""
        rows = ((self.t[hit] - self.origin[1]) / self.cell).astype(int)
        cols = ((self.s[hit] - self.origin[0]) / self.cell).astype(int)
        self.free[rows, cols] = False

    def take(self, corner, w, h, margin):
        m = margin
        c0 = ((corner - m - self.origin) / self.cell).astype(int)
        c1 = np.ceil((corner + np.array([w, h]) + m - self.origin) / self.cell).astype(int)
        self.free[max(c0[1], 0):c1[1], max(c0[0], 0):c1[0]] = False

    def slot(self, corner, w, h, pad):
        """As `inside`, over the rectangle grown by `pad` all round: the
        texels, their places (running past 0 and 1 outside), and which are
        inside."""
        x = (self.s - corner[0]) / w
        y = 1 - (self.t - corner[1]) / h
        near = (x >= -pad / w) & (x <= 1 + pad / w) & (y >= -pad / h) & (y <= 1 + pad / h)
        x, y = x[near], y[near]
        return self.texels[near], x, y, (x >= 0) & (x <= 1) & (y >= 0) & (y <= 1)

    def inside(self, corner, w, h):
        """This plate's texels inside the rectangle, and where in it (0 to 1
        across, 0 to 1 down from the top)."""
        x = (self.s - corner[0]) / w
        y = 1 - (self.t - corner[1]) / h
        hit = (x >= 0) & (x <= 1) & (y >= 0) & (y <= 1)
        return self.texels[hit], x[hit], y[hit]


def value_noise(q, seed):
    """Smooth value noise on the integer lattice, 0 to 1."""
    i = np.floor(q).astype(np.int64)
    f = q - i
    f = f * f * (3 - 2 * f)

    def corner(dx, dy, dz):
        k = (i[:, 0] + dx) * 73856093 ^ (i[:, 1] + dy) * 19349663 ^ (i[:, 2] + dz) * 83492791 ^ seed
        k = (k ^ (k >> 13)) * 1274126177
        return ((k ^ (k >> 16)) & 0xFFFFFF) / float(0xFFFFFF)
    out = np.zeros(len(q))
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = ((f[:, 0] if dx else 1 - f[:, 0]) * (f[:, 1] if dy else 1 - f[:, 1])
                     * (f[:, 2] if dz else 1 - f[:, 2]))
                out += w * corner(dx, dy, dz)
    return out


def fbm(q, seed, octaves):
    total, amp, norm = np.zeros(len(q)), 1.0, 0.0
    for octave in range(octaves):
        total += amp * value_noise(q * (2 ** octave), seed + octave * 101)
        norm += amp
        amp *= 0.55
    return total / norm


def card_depth(ob, tree, height):
    """How far the armour lies under an insignia plate, along its facing
    (negative: behind it), the median over a grid of rays cast from the
    plate onto armour that faces its way. The plates are the original's,
    where the fit left them: on the Commando they lie on the armour (about 5
    units off, moved by hand), on the Catapult they stand 24 to 70 units off
    the nose, and measured from the plate the insignia covered a quarter of
    its square."""
    centre, across, up, facing, size = insignia_frame(ob)
    depths = []
    for i in range(CARD_GRID):
        for j in range(CARD_GRID):
            q = (centre + across * size * ((i + 0.5) / CARD_GRID - 0.5)
                 + up * size * ((j + 0.5) / CARD_GRID - 0.5))
            hit, hit_normal, _, _ = tree.ray_cast(Vector(q + facing * 0.3 * height), Vector(-facing), 0.8 * height)
            if hit is not None and np.dot(np.array(hit_normal), facing) >= INSIGNIA_FACING:
                depths.append(float(np.dot(np.array(hit) - centre, facing)))
    return float(np.median(depths)) if depths else 0.0


def insignia_slots(decls, depths, position, normal, covered, height, texel):
    """`insignia.png`'s channels over the atlas, and each plate's texels. The
    insignia is laid out in its plate's frame, on the armour under it: the
    plate moved along its facing by its `card_depth`."""
    p = position.reshape(-1, 3)
    n = normal.reshape(-1, 3) / np.maximum(np.linalg.norm(normal.reshape(-1, 3), axis=1, keepdims=True), 1e-6)
    ok = covered.ravel()
    slots = np.zeros((len(p), 4), dtype=np.float32)
    counts = {}
    for ob in decls:
        centre, across, up, facing, size = insignia_frame(ob)
        d = p - (centre + facing * depths[ob.name])
        u, v = 0.5 + d @ across / size, 0.5 + d @ up / size
        pad = SLOT_PAD * texel / size
        near = (ok & (np.abs(d @ facing) <= 2 * DECL_REACH * height) & (n @ facing >= 0)
                & (u >= -pad) & (u <= 1 + pad) & (v >= -pad) & (v <= 1 + pad))
        inside = (near & (np.abs(d @ facing) <= DECL_REACH * height) & (n @ facing >= INSIGNIA_FACING)
                  & (u >= 0) & (u <= 1) & (v >= 0) & (v <= 1))
        slots[near, 0], slots[near, 1] = u[near], v[near]
        slots[inside, 2] = 1
        counts[ob.name] = int(inside.sum())
    under = slots[:, 2] > 0.5
    q = p[under]
    chips = fbm(q / (INSIGNIA_CHIP * height), 7, 4)
    rank = np.empty(len(chips))
    rank[np.argsort(chips)] = np.linspace(0, 1, len(chips))
    lines = fbm(q * np.array([0.02, 0.02, 0.5]), 11, 2)
    scratch = np.clip(1 - (np.abs(lines - 0.5) - INSIGNIA_SCRATCH * 0.35) / (INSIGNIA_SCRATCH * 0.65), 0, 1)
    slots[under, 3] = np.maximum(rank, 0.99 * scratch)
    return slots, counts


def main():
    o = options()
    out = o["out"]
    out.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(o["seed"])
    bpy.ops.wm.open_mainfile(filepath=str(o["baked"] / "baked.blend"))
    for lc in bpy.context.view_layer.layer_collection.children:
        lc.exclude = lc.name == "high"
    bpy.context.view_layer.update()
    low = bpy.data.collections["low"].objects
    # The insignia plates moved toward the nose by hand, where the original's
    # place straddles a fold of the new model (the Catapult's nose, 60 units:
    # the owner's call, 2026-09-27). Everything below reads the moved plates.
    for ob in low:
        if ob.type == "MESH" and "DEC" in ob.name and (o["insignia-forward"] or o["insignia-aside"]):
            moved = ob.matrix_world.copy()
            moved.translation.y -= o["insignia-forward"]
            moved.translation.x += o["insignia-aside"]
            ob.matrix_world = moved
    bpy.context.view_layer.update()
    parts = [ob for ob in low if ob.type == "MESH" and ob.data.uv_layers
             and not ob.name.endswith("WINSH") and "DEC" not in ob.name]
    height = max((ob.matrix_world @ v.co).z for ob in parts for v in ob.data.vertices)
    labels, _ = plates(parts)
    size = bpy.data.images.load(str(o["baked"] / "ao.png")).size[0]
    position, normal, covered, face = bake_geometry(parts, size)
    covered &= face >= 0
    zones_img = bpy.data.images.load(str(o["zones"]))
    zones_img.colorspace_settings.name = "Non-Color"
    armour = np.array(zones_img.pixels[:], dtype=np.float32).reshape(size, size, 4)[..., 0] > 0.5

    flat = np.flatnonzero(covered.ravel())
    p = position.reshape(-1, 3)[flat]
    n = normal.reshape(-1, 3)[flat]
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-6)
    plate_of = labels[face.ravel()[flat]]
    # The atlas's resolution: the distance between neighbouring texels of a face.
    right = np.roll(face, -1, axis=1)
    same = covered & (right == face) & np.roll(covered, -1, axis=1)
    step = np.linalg.norm(np.roll(position, -1, axis=1)[same] - position[same], axis=1)
    texel = float(np.median(step))
    print(f"markings: a texel is {texel:.2f} units on a Mech {height:.0f} tall")

    count = np.bincount(plate_of)
    arm = np.bincount(plate_of, weights=armour.ravel()[flat].astype(float), minlength=len(count))
    total_n = np.stack([np.bincount(plate_of, weights=n[:, k], minlength=len(count)) for k in range(3)], 1)
    mean_n = total_n / np.maximum(np.linalg.norm(total_n, axis=1, keepdims=True), 1e-9)
    agree = np.bincount(plate_of, weights=(n * mean_n[plate_of]).sum(1), minlength=len(count)) / np.maximum(count, 1)
    candidate = ((count >= 40) & (arm >= ARMOUR * count) & (agree >= FLAT)
                 & (np.abs(mean_n[:, 2]) <= UPRIGHT))
    order = np.argsort(plate_of, kind="stable")
    bounds = np.concatenate([[0], np.cumsum(count)])
    board = {}
    for k in np.flatnonzero(candidate):
        texels = order[bounds[k]:bounds[k + 1]]
        board[k] = Plate(k, flat[texels], p[texels], mean_n[k], CELL * texel)
    p_of = {k: p[order[bounds[k]:bounds[k + 1]]] for k in board}
    print(f"markings: {len(board)} plates can carry a marking")

    # The drawn surface, for rays: every part but the insignia plates, which
    # are never drawn.
    solid = bmesh.new()
    for ob in low:
        if ob.type == "MESH" and "DEC" not in ob.name:
            mesh = ob.data.copy()
            mesh.transform(ob.matrix_world)
            solid.from_mesh(mesh)
            bpy.data.meshes.remove(mesh)
    tree = BVHTree.FromBMesh(solid)
    decls = [ob for ob in low if ob.type == "MESH" and "DEC" in ob.name]
    depths = {ob.name: card_depth(ob, tree, height) for ob in decls}
    print("markings: the armour under the insignia plates",
          ", ".join(f"{k} {v:+.0f} units" for k, v in depths.items()))

    # Keep clear of the insignia: every texel within DECL_REACH of the armour
    # under a plate and inside its outline, grown by the margin.
    decl_centres = []
    for ob in decls:
        verts = np.array([(ob.matrix_world @ v.co)[:] for v in ob.data.vertices])
        u, sv, vt = np.linalg.svd(verts - verts.mean(axis=0))
        centre = verts.mean(axis=0) + insignia_frame(ob)[3] * depths[ob.name]
        decl_centres.append(centre)
        axes, normal_d = vt[:2], vt[2]
        extent = np.abs((verts - centre) @ axes.T).max(axis=0) + MARGIN * height
        for b in board.values():
            d = p_of[b.index] - centre
            hit = ((np.abs(d @ normal_d) <= DECL_REACH * height)
                   & np.all(np.abs(d @ axes.T) <= extent, axis=1))
            if hit.any():
                b.block(hit)
    centres = {k: b.centre for k, b in board.items()}
    keys = list(board)
    cs = np.array([centres[k] for k in keys])

    def mirrors_about(x0):
        found = {}
        for k in keys:
            want = centres[k] * np.array([-1, 1, 1]) + np.array([2 * x0, 0, 0])
            d = np.linalg.norm(cs - want, axis=1)
            j = int(np.argmin(d))
            if d[j] <= MIRROR * height and keys[j] != k and board[keys[j]].normal[0] * board[k].normal[0] <= 0:
                found[k] = keys[j]
        return found

    # The Mech's centre line is the plane that pairs the most plates. It is
    # not always x = 0: the Timber Wolf's original stands about 11 units to
    # its left of it (hip pivots at +155 and -132), and at 0 not one plate
    # paired, so nothing came in mirrored pairs.
    steps = int(MIRROR_SEARCH * height / 0.5)
    best = float(max(np.arange(-steps, steps + 1) * 0.5,  # through 0 exactly
                     key=lambda x0: (len(mirrors_about(x0)), -abs(x0))))
    mirror = mirrors_about(best)
    print(f"markings: the centre line at x = {best:+.1f}, {len(mirror)} plates paired "
          f"({len(mirrors_about(0.0))} about x = 0)")

    kit = json.loads((o["decals"] / "decals.json").read_text())["decals"]
    masks = {d["name"]: load_mask(o["decals"] / d["file"]) for d in kit}
    colour = np.zeros((size * size, 3), dtype=np.float32)
    cover = np.zeros(size * size, dtype=np.float32)
    number = np.zeros((size * size, 3), dtype=np.float32)
    placements = []
    margin = MARGIN * height

    def paint(texels, rgb, alpha):
        a = np.clip(alpha, 0, 1)
        # One colour, or one a texel.
        colour[texels] = colour[texels] * (1 - a[:, None]) + np.asarray(rgb, dtype=np.float32) / 255 * a[:, None]
        cover[texels] = cover[texels] + a * (1 - cover[texels])

    points = position.reshape(-1, 3)

    def covered_at(k, corner, w, h):
        """Whether the Mech stands in front of a marking on plate k, within
        COVER_REACH, over more than COVERED of it: a face against another
        part, where nobody sees it."""
        texels, _, _ = board[k].inside(corner, w, h)
        if not len(texels):
            return False
        pick = texels[np.linspace(0, len(texels) - 1, min(16, len(texels))).astype(int)]
        out = Vector(board[k].normal)
        blocked = sum(tree.ray_cast(Vector(q) + out * texel, out, COVER_REACH * height)[0] is not None
                      for q in points[pick])
        return blocked > COVERED * len(pick)

    def place(k, w, h, draw, what, prefer=(0.0, 0.0), pair=True, both=False):
        """Fit a marking on plate k and, if it has one, its mirror, where
        neither is covered; draw it on each with draw(plate, corner). With
        `both`, on the two or on neither. True if it went on k."""
        corner = board[k].fit(w, h, margin, prefer, rng)
        if corner is None or covered_at(k, corner, w, h):
            return False
        targets = [(k, corner)]
        if pair and k in mirror:
            if o["mirror-exact"]:
                # The twin nearest the marking's own place reflected across
                # the centre line, in the mirror plate's frame.
                a, b = board[k], board[mirror[k]]
                middle = a.centre + (corner[0] + w / 2) * a.across + (corner[1] + h / 2) * a.up
                d = middle * np.array([-1.0, 1.0, 1.0]) + np.array([2 * best, 0.0, 0.0]) - b.centre
                c2 = b.fit(w, h, margin, near=(d @ b.across, d @ b.up))
            else:
                c2 = board[mirror[k]].fit(w, h, margin, prefer, rng)
            if c2 is not None and not covered_at(mirror[k], c2, w, h):
                targets.append((mirror[k], c2))
            elif both:
                return False
        for j, c in targets:
            board[j].take(c, w, h, margin)
            draw(board[j], c)
            placements.append({"what": what, "plate": int(j), "corner": [round(float(x), 1) for x in c],
                               "size": [round(w, 1), round(h, 1)],
                               "centre": [round(float(x), 1) for x in board[j].centre],
                               "normal": [round(float(x), 3) for x in board[j].normal]})
        return True

    def decal(name, rgb, h):
        d = next(x for x in kit if x["name"] == name)
        w = h * d["aspect"]
        mask = shrink(masks[name], masks[name].shape[0] / (h / texel) / 2)

        def draw(plate, corner):
            texels, x, y = plate.inside(corner, w, h)
            a = bilinear(mask, x * (mask.shape[1] - 1), y * (mask.shape[0] - 1))[:, 0]
            paint(texels, rgb, a)
        return w, h, draw

    # The unit number: the largest plate facing outward to a side that takes
    # it, or failing that (the Commando's outer thighs carry the insignia),
    # the largest facing forward.
    digits = next(x for x in kit if x["kind"] == "digits")
    sides = sorted((k for k in board if abs(board[k].normal[0]) >= 0.75
                    and board[k].normal[0] * board[k].centre[0] > 0
                    and abs(board[k].centre[0]) >= o["number-beyond"]), key=lambda k: -count[k])
    fronts = sorted((k for k in board if board[k].normal[1] <= -0.75), key=lambda k: -count[k])
    # Each side takes its own, the largest that fits there: arms and torsos
    # are not mirrored, so a mirror plate may not exist. The front takes one
    # only if neither side can.
    def number_on(group):
        number_h = NUMBER[0] * height
        while number_h >= NUMBER[1] * height:
            w = number_h * 2 * digits["cell_aspect"]
            for k in group:
                def slot(plate, corner, w=w, h=number_h):
                    texels, x, y, inside = plate.slot(corner, w, h, SLOT_PAD * texel)
                    number[texels, :2] = np.stack([x, y], 1)
                    number[texels[inside], 2] = 1
                if place(k, w, number_h, slot, "number", pair=False):
                    return number_h
            number_h *= 0.9
        return None
    def pair_on(group):
        """A number on both of a mirrored pair, the largest that fits both."""
        number_h = NUMBER[0] * height
        while number_h >= NUMBER[1] * height:
            w = number_h * 2 * digits["cell_aspect"]
            for k in group:
                if (k not in mirror or board[k].fit(w, number_h, margin) is None
                        or board[mirror[k]].fit(w, number_h, margin) is None):
                    continue

                def slot(plate, corner, w=w, h=number_h):
                    texels, x, y, inside = plate.slot(corner, w, h, SLOT_PAD * texel)
                    number[texels, :2] = np.stack([x, y], 1)
                    number[texels[inside], 2] = 1
                if o["check-number-pairs"]:
                    if place(k, w, number_h, slot, "number", both=True):
                        return number_h
                else:
                    place(k, w, number_h, slot, "number")
                    return number_h
            number_h *= 0.9
        return None
    paired = pair_on([k for k in sides if board[k].normal[0] > 0])
    if paired:
        numbers = {"left": paired, "right": paired}
    else:
        numbers = {side: number_on([k for k in sides if np.sign(board[k].normal[0]) == sign])
                   for side, sign in (("left", 1), ("right", -1))}
    if not any(numbers.values()):
        numbers["front"] = number_on(fronts)
    # **The number under the insignia** (`--number-under-insignia`; the
    # Centurion's, the owner, 2026-12-04: "Perhaps directly under the
    # Emblem", where no plate large and flat enough took it): its slot laid out
    # in each insignia plate's own frame (`atlas.insignia_frame`), on the armour
    # under the plate as the insignia is, centred under it NUMBER_UNDER_GAP
    # below its foot, NUMBER_UNDER of its size high (NUMBER at most), two
    # digits wide; where the armour turns away from the plate's facing the
    # slot stops, as the insignia does. The plates' search above runs as ever
    # (its draws place every marking after it), and whatever it placed is
    # taken back: the number goes only here.
    if o["number-under-insignia"]:
        number[:] = 0
        placements[:] = [q for q in placements if q["what"] != "number"]
        p_all = points
        n_all = normal.reshape(-1, 3) / np.maximum(np.linalg.norm(normal.reshape(-1, 3), axis=1, keepdims=True), 1e-6)
        ok = covered.ravel()
        under = 0.0
        for ob in decls:
            centre, across, up, facing, isize = insignia_frame(ob)
            h = min(NUMBER[0] * height, NUMBER_UNDER * isize)
            w = h * 2 * digits["cell_aspect"]
            middle = centre + facing * depths[ob.name] - up * (isize / 2 + NUMBER_UNDER_GAP * height + h / 2)
            d = p_all - middle
            x, y = 0.5 + d @ across / w, 0.5 - d @ up / h
            px, py = SLOT_PAD * texel / w, SLOT_PAD * texel / h
            near = (ok & (np.abs(d @ facing) <= 2 * DECL_REACH * height) & (n_all @ facing >= 0)
                    & (x >= -px) & (x <= 1 + px) & (y >= -py) & (y <= 1 + py))
            inside = (near & (np.abs(d @ facing) <= DECL_REACH * height) & (n_all @ facing >= INSIGNIA_FACING)
                      & (x >= 0) & (x <= 1) & (y >= 0) & (y <= 1))
            number[near, 0], number[near, 1] = x[near], y[near]
            number[inside, 2] = 1
            share = inside.sum() * texel * texel / (w * h)
            print(f"markings: the number under {ob.name}, {h:.0f} units high and {w:.0f} wide, "
                  f"{int(inside.sum())} texels inside ({share:.0%} of its rectangle)")
            placements.append({"what": "number", "under": ob.name, "size": [round(w, 1), round(h, 1)],
                               "centre": [round(float(v), 1) for v in middle]})
            under = max(under, h)
        numbers = {"under the insignia": under or None}
    print("markings: the number", ", ".join(f"{side} {h:.0f} units high" if h else f"{side} none"
                                            for side, h in numbers.items()))
    # Hazard bands: along the top of the plate hung just below each joint.
    joints = [e for e in bpy.data.objects if e.type == "EMPTY"
              and any(c.type == "MESH" and c in parts for c in e.children)]
    joints = [np.array(e.matrix_world.translation) for e in joints]
    joints.sort(key=lambda j: abs(j[2] - 0.33 * height))
    print(f"markings: {len(joints)} joints for hazard bands")
    bands = 0
    for joint in joints:
        if bands >= HAZARD_BANDS:
            break
        near = [k for k in board if board[k].centre[2] < joint[2]
                and np.linalg.norm(board[k].centre - joint) <= HAZARD_REACH * height]
        h = HAZARD * height
        placed = False
        for k in sorted(near, key=lambda k: np.linalg.norm(board[k].centre - joint)):
            # A pair on a plate with a mirror, and never past HAZARD_BANDS;
            # alone only where the Mech is not symmetric. The Catapult's first
            # markings put one band on one calf (its mirror did not fit) and
            # then a pair past the limit, five in all.
            if bands + (2 if k in mirror else 1) > HAZARD_BANDS:
                continue
            if k not in mirror and abs(board[k].centre[0] - best) > MIRROR * height:
                opposite = Vector(board[k].centre * np.array([-1.0, 1.0, 1.0])
                                  + np.array([2 * best, 0.0, 0.0]))
                if tree.find_nearest(opposite)[3] <= MIRROR * height:
                    continue
            # As long as the plate allows, shortening until it fits: a plate
            # with cut corners is narrower than its extent near the top.
            w = min(HAZARD_LENGTH * height, (board[k].s.max() - board[k].s.min()) - 2 * margin)
            while w >= 3 * h and not placed:
                def band(plate, corner, w=w, h=h):
                    # Covered per texel, not in or out: the stripes and the
                    # band's edge blend over a texel, as the stencils'
                    # filtered masks do, so they do not step where the
                    # atlas's grid runs across them.
                    texels, x, y, _ = plate.slot(corner, w, h, texel)
                    across, up = x * w, (1 - y) * h
                    edge = (np.clip(0.5 + np.minimum(across, w - across) / texel, 0, 1)
                            * np.clip(0.5 + np.minimum(up, h - up) / texel, 0, 1))
                    q = np.mod(across + up, 2 * h)
                    # How far into the yellow, across the stripes at 45 degrees.
                    into = np.where(q < h, np.minimum(q, h - q), -np.minimum(q - h, 2 * h - q)) / np.sqrt(2)
                    yellow = np.clip(0.5 + into / texel, 0, 1)[:, None]
                    paint(texels, np.array(DARK, dtype=np.float32) * (1 - yellow)
                          + np.array(YELLOW, dtype=np.float32) * yellow, edge)
                placed = place(k, w, h, band, "hazard", prefer=(0.0, 1.0), both=True)
                w *= 0.85
            if placed:
                # The bands actually placed: a mirror plate the band did not
                # fit carries none, and counting it anyway stopped the
                # Commando's rebuilt atlas at two bands.
                bands = sum(1 for pl in placements if pl["what"] == "hazard")
                break
        print(f"markings: joint at {tuple(round(float(v)) for v in joint)}: {len(near)} plates below it"
              + (f", a band on plate {k}" if placed else ", no band fits"))
    # The data plate, the signs, then stencils, largest plates first; each
    # at most once to a plate, where the Catapult's pod sides took both
    # warning signs.
    rest = sorted(board, key=lambda k: -count[k])
    for name, h, rgb, many in (("plate-data", PLATE, LIGHT, 1), ("sign-warning", SIGN, YELLOW, 2)):
        done = 0
        carrying = set()
        for k in rest:
            if done >= many:
                break
            if k in carrying:
                continue
            w, hh, draw = decal(name, rgb, h * height)
            if place(k, w, hh, draw, name):
                carrying.update({k, mirror.get(k)})  # only `k in carrying` is asked: None harms nothing
                done += 1
    stencils = [d["name"] for d in kit if d["kind"] == "stencil" and d["name"] != FIRST_STENCIL]
    stencils = [FIRST_STENCIL] * any(d["name"] == FIRST_STENCIL for d in kit) + list(rng.permutation(stencils))
    busy = {k for k in rest if any(np.linalg.norm(board[k].centre - c) <= INSIGNIA_CLEAR * height
                                   for c in decl_centres)}
    open_plates = [k for k in rest if k not in busy]
    stencilled = set()
    done = 0
    for name in stencils:
        if done >= STENCILS:
            break
        lines = next(d["lines"] for d in kit if d["name"] == name)
        rgb = LIGHT if rng.random() < 0.7 else DARK
        w, h, draw = decal(name, rgb, STENCIL * height * lines)
        # The largest open plate it fits, skipping some so they spread.
        for k in open_plates:
            if k in stencilled or mirror.get(k) in stencilled:
                continue
            if name != FIRST_STENCIL and rng.random() < 0.35:
                continue
            if place(k, w, h, draw, name, prefer=tuple(rng.choice([-1.0, 1.0], 2))):
                # Its mirror only where it has one: adding None closed every
                # unpaired plate after the first stencil on one (the Timber
                # Wolf's whole torso and pods, one stencil placed). Behind
                # --unpaired-plates, since the Catapult's approved markings
                # were placed with it closed (21 stencils; 20 without).
                if o["unpaired-plates"]:
                    stencilled.update({k, mirror[k]} if k in mirror else {k})
                else:
                    stencilled.update({k, mirror.get(k)})
                done += 1
                break

    insignia, insignia_texels = insignia_slots(decls, depths, position, normal, covered, height, texel)
    print("markings: the insignia", ", ".join(f"{k} {v} texels" for k, v in insignia_texels.items()))

    # Lenses: each given point, and its mirror, put on the surface; a disc of
    # LENS about it on the texels facing its way, its edge blended over a texel.
    lens = np.zeros((size * size, 3), dtype=np.float32)
    lenses = []
    n_all = normal.reshape(-1, 3) / np.maximum(np.linalg.norm(normal.reshape(-1, 3), axis=1, keepdims=True), 1e-6)
    # Mirrored across the centre line found above, not x = 0: the Timber
    # Wolf's would have landed 22 units off its cell. `--lens-at` is one lens,
    # not mirrored: the Timber Wolf's pods are not mirror images about the
    # line its legs are (their lens cells at +187 and -172), and a mirrored
    # lens fell 7 units off the other cell.
    given_points = ([np.array(g) for g in o["lens-at"]]
                    + [q for g in o["lens"] for q in (np.array(g), np.array(g) * np.array([-1.0, 1.0, 1.0])
                                                      + np.array([2 * best, 0.0, 0.0]))])
    for point in given_points:
        where, facing, _, _ = tree.find_nearest(Vector(point))
        centre, facing = np.array(where), np.array(facing)
        radius = LENS * height / 2
        d = points - centre
        across = np.linalg.norm(d - np.outer(d @ facing, facing), axis=1)
        near = (covered.ravel() & (across <= radius + texel) & (np.abs(d @ facing) <= radius / 2)
                & (n_all @ facing >= LENS_FACING))
        lens[near, 0] = np.maximum(lens[near, 0], np.clip((radius - across[near]) / texel + 0.5, 0, 1))
        side = np.cross(-facing, [0.0, 0.0, 1.0])
        side /= np.linalg.norm(side)
        rise = np.cross(side, -facing)
        lens[near, 1] = np.clip(0.5 + 0.5 * (d[near] @ side) / radius, 0, 1)
        lens[near, 2] = np.clip(0.5 + 0.5 * (d[near] @ rise) / radius, 0, 1)
        lenses.append({"centre": [round(float(v), 1) for v in centre],
                       "normal": [round(float(v), 3) for v in facing], "texels": int((lens[near, 0] > 0.5).sum())})
    if lenses:
        print("markings: lenses", ", ".join(f"at {tuple(round(v) for v in x['centre'])} {x['texels']} texels"
                                            for x in lenses))

    # Bleed into the gaps between islands, as the bake does, so a sample at
    # an island's edge does not pick up nothing.
    mask2d = covered.copy()
    colour2d, cover2d, number2d = colour.reshape(size, size, 3), cover.reshape(size, size), number.reshape(size, size, 3)
    insignia2d = insignia.reshape(size, size, 4)
    lens2d = lens.reshape(size, size, 3)
    for _ in range(2):
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            src = np.roll(np.roll(mask2d, dy, 0), dx, 1) & ~mask2d
            colour2d[src] = np.roll(np.roll(colour2d, dy, 0), dx, 1)[src]
            cover2d[src] = np.roll(np.roll(cover2d, dy, 0), dx, 1)[src]
            number2d[src] = np.roll(np.roll(number2d, dy, 0), dx, 1)[src]
            insignia2d[src] = np.roll(np.roll(insignia2d, dy, 0), dx, 1)[src]
            lens2d[src] = np.roll(np.roll(lens2d, dy, 0), dx, 1)[src]
            mask2d |= src

    img = bpy.data.images.new("markings", size, size, alpha=True)
    img.alpha_mode = "STRAIGHT"
    img.pixels.foreach_set(np.dstack([colour2d, cover2d]).ravel())
    img.filepath_raw = str(out / "markings.png")
    img.file_format = "PNG"
    img.save()
    if lenses:
        img = bpy.data.images.new("lens", size, size, alpha=False)
        img.colorspace_settings.name = "Non-Color"
        img.pixels.foreach_set(np.dstack([lens2d, np.ones((size, size), dtype=np.float32)]).ravel())
        img.filepath_raw = str(out / "lens.png")
        img.file_format = "PNG"
        img.save()
    img = bpy.data.images.new("number", size, size, alpha=False)
    img.colorspace_settings.name = "Non-Color"
    img.pixels.foreach_set(np.dstack([number2d, np.ones((size, size), dtype=np.float32)]).ravel())
    img.filepath_raw = str(out / "number.png")
    img.file_format = "PNG"
    img.save()
    # Channel-packed: the wear in alpha must not premultiply the places.
    img = bpy.data.images.new("insignia", size, size, alpha=True)
    img.colorspace_settings.name = "Non-Color"
    img.alpha_mode = "CHANNEL_PACKED"
    img.pixels.foreach_set(insignia2d.ravel())
    img.filepath_raw = str(out / "insignia.png")
    img.file_format = "PNG"
    img.save()
    kinds = {}
    for pl in placements:
        key = pl["what"].split("-")[0]
        kinds[key] = kinds.get(key, 0) + 1
    (out / "markings.json").write_text(json.dumps({
        "height": round(height, 1), "texel": round(texel, 3), "seed": o["seed"],
        "plates_that_can_carry": len(board), "counts": kinds, "insignia_texels": insignia_texels,
        "insignia_forward": o["insignia-forward"], "lenses": lenses,
        "placements": placements}, indent=1))
    print("markings: placed", ", ".join(f"{v} {k}" for k, v in sorted(kinds.items())))


main()
