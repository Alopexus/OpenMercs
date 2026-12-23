"""A chassis's cockpit, fitted round its eye from the kit and a layout file.

    blender -b --factory-startup --python tools/remake/cockpit_layout.py -- \\
        <chassis dir> <layout.json> <out dir> [--no-render] [--samples 64] [--step 1]

ADR 0044 and `docs/PLAN_COCKPIT_INTERIOR.md`, step 3. `<chassis dir>` is the
Mech's pipeline folder (`imports/remake/<chassis>/`): its `parts.json` gives
the eye, and the layout names the model to fit to (the painted blend, in
Blender's axes: the Mech faces -y, its own left is +x, z up; the archive's
(x, y, z) is Blender's (x, -z, y)).

**What the pilot's view draws decides the build.** From the cockpit the game
draws the player's own Mech less its head and its glass (ADR 0044, step 3),
so from the eye the head is not there: anything the pilot sees below the
canopy must be the interior's. So the interior is:

- **the tub**: walls hung from the sill, the line where the canopy's glass
  shows above the hull, down to a floor, so every direction below the
  canopy meets it by construction;
- **the canopy's frame**: a coaming along the sill, bows across the glass at
  the layout's planes, and an inner glass over the exposed panes (the
  glass is drawn from inside as glass, ADR 0044 decision 2);
- **the kit's pieces**, placed by the layout round the eye (`cockpit_kit.py`,
  imported, its designed grips included).

**The sill is found, not drawn**: a glass face is exposed when a ray out
along its normal meets nothing of the head, buried when it meets the hull
(the Catapult's bubble is sunk into its head behind and below); the sill is
the loop between the two, smoothed.

**The coverage check** (the requirement VR sets): rays from the eye over
the whole sphere, against what the pilot's view draws (the interior, its
inner glass, the rest of the Mech). A ray passes when it meets the interior
or leaves through the inner glass; it fails when it escapes, or meets the
Mech's body outside first, which means it left through a gap. Writes
`coverage.png` (the sphere unrolled, yaw across from behind through ahead,
pitch up; interior shaded by distance, glass blue, failures red) and
`coverage.json`, and prints the verdict. `--step` is the rays' spacing in
degrees (1 by default; a sliver thinner than it can pass unseen, so check a
finished layout at 0.5).

**The layout file** (`tools/remake/cockpits/<chassis>.json`) holds every
number: the parts to fit to, the floor, the frame, and a placement per
piece, each `at` a point relative to the eye in the Mech's frame (x its
left, -y ahead, z up), with a `turn` (degrees about x, y, z, after
`face_eye`), `scale`, and `args` for the piece's builder; `face_eye` turns a
panel's face (its -y) toward the eye, its z kept up; `face` turns it along
a given normal instead, to sit flush on a surface; `wall` sets it on the
tub's wall nearest its `at` in plan, at its `at`'s height, `offset` in from
the wall along the wall's own normal (clear of the ribs and stringers at 4.5),
its face turned inward. **The clearance check** lists every two pieces whose
surfaces cross (`clearances.json`), except a piece and what it is mounted
on, and every piece sunk into a solid mount (a box, a prism, the tub)
deeper than SUNK; `into` names a mount a piece is built into on purpose
(the dash spanning wall to wall). `on` names the mounts (a label: a piece's name, `#2` for its second
placement, or `tub`, which a piece on a wall may always touch; the tub's
ribs, stringers and bows are `frames`). `box` entries place a bevelled block of a kit surface
(consoles, pedestals); `prism` entries sweep a profile in (y, z) across x
(the dash and its glare shield); `mesh` entries place a solid as the owner
modelled it, his `verts` about the placement and his `faces` (the Crab's
reshaped dash). `glow` (a factor) dims a placement's plain lit
faces, its segments and ticks (the Panther's dials and bar gauges). `as` names an instrument's placement, which
the runtime drives by it (`instance`): its channels become `<as>/<the
kit's>` and its screen `SCREEN_<as>`.

For a canopy laid over a whole hull (the Timber Wolf's, 1.5 proud of a torso
whole beneath it), `fit.over_hull` reads a glass face as canopy where nothing
of the head lies beyond it, the head between the eye and the glass ignored as
the cockpit view hides it; a number in place of `true` is the reach past the
glass within which the head hides it (the Crab's 30: its cupola stands on a
hull that is the same head part, and with no reach the panes the pilot sees
the deck through were walled); `fit.not_drawn` names parts the package draws
nothing of (its insignia cards, left floating once the head is hidden);
`room.solver` sets the window cut's boolean (EXACT unless named: on the Timber
Wolf's open glass sheets EXACT left nothing of the cabin) and
`room.glass_cuts` the glass's subdivision when it is laid into the walls (3
unless named; its 2,610 faces need none); `room.glass_creases` cuts the glass
along the cabin's creases first, so no face of it spans two walls (the Kit
Fox's, whose window bends round a leaning front wall's corners).
`eye_raise` (archive units up) fits the cockpit about an eye that far over
the archive's and the bake writes it into `cockpit.json`, where the runtime
raises the cockpit view's camera by it (the Timber Wolf's 50, the owner,
2026-10-30: a level view out under its high canopy).
`eye_offset` (archive units to the Mech's left, up and ahead, in place of
`eye_raise`) fits it about an eye moved any way from the archive's, written
and followed the same way (the Panther's eye back and down behind its visor,
the Atlas's down and across to its left eye; the owner, 2026-11-22).
`target_on_hud` says the layout's target display (`dash_left`) stands aside
from the view ahead (the Jenner's, on its left wall): the bake writes it, and
the runtime keeps the target's panel on the HUD and starts that display on
the mission's objectives.
`fit.pane` (`"left"` or `"right"`, or `side` with the outline's `points` and
`smoothing`) makes the window the whole of one pane of
a glass of several, the faces with the head beyond them too (the Atlas's left
eye slit; the owner, 2026-11-23), its outline as the eye sees it; the room's
`near` and `far` are then of a sheet 30 from the eye.
`fit.clean_window` (a room's; `true`, or `points` and `smoothing`) cuts the
window to one smooth outline of the exposed glass from the eye, which the
wall's cut, the glass laid into it and the frame all follow (the Panther's;
the owner, 2026-11-24); the room's `near` and `far` are then of a sheet 30
from the eye. Its `flat_front` (degrees each side of ahead, `flat_blend`
beyond) makes the front's top and foot straight, and `median` (bearings each
side) takes each bearing's reach as its neighbours' median, so a notch in the
exposed panes is no spike in the outline (the Crab's, the owner, 2026-12-02:
"symmetrical smooth and flat along the top and bottom of the cut on the front
facing cut"; with `fit.symmetric`). Neither is applied unless named.
**A room writes `cabin.json`** as a vault does (its closed prism and the
footwell's), so the export's `--cockpit-cut` keeps the head drawn from the
seat less the cabin (the Crab's head part is its whole hull and nose).
`drop_no_area` has the bake leave out faces of no area (the Panther's window
cut leaves slivers the atlas cannot place); the cockpits before it name none
and bake as they did.
`weapons_low_left` says the layout's displays stand in the view's top right
(the Atlas's column): the bake writes it, and the runtime draws the Active
mode's weapons table at the HUD's bottom left; Quiet's stays at its own place.
`display` names a Clan cockpit's display where it is not the Timber Wolf's
band (the Kit Fox's `"brow"`, the kit's `clan brow`: a strip a third as high,
its three screens under the band's names); the bake writes it, and the
runtime lays its three dash pages out for it.
`hidden_from_seat` names parts of the Mech the cockpit's view leaves out
(the Kit Fox's two hip housings: they ride the legs beside the body, 9 under
the eye, and from a torso twist of 25 degrees pass through the cabin); the
bake writes it, and the runtime hides them while the interior is drawn.
`style` names the cockpit's family where its pages are not the Inner
Sphere's (the Timber Wolf's `"clan"`, the owner, 2026-10-31: the band's own
pages behind the Clan switch); the bake writes it into `cockpit.json` where
it is named, and `remake_cockpit::load` reads it, the Inner Sphere's pages
where none is named.

Writes `cockpit.blend`, the coverage, and renders from the eye (`eye-*.png`,
the game's 90-degree view at 16:10: ahead, glanced left and right, looking
down) and from outside (`cutaway-*.png`, the head hidden), with `sheet.png`.
"""
import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

sys.stdout.reconfigure(line_buffering=True)
sys.path.insert(0, str(Path(__file__).resolve().parent))
import cockpit_kit as kit  # noqa: E402

VIEWS = [  # (file, yaw, pitch): yaw + toward the Mech's left, pitch + up
    ("eye-ahead", 0, 0), ("eye-glance-left", 90, 0), ("eye-glance-right", -90, 0), ("eye-down", 0, -60),
    ("eye-up", 0, 60),
]


def options():
    args = sys.argv[sys.argv.index("--") + 1:]
    chassis, layout, out = (Path(a).resolve() for a in args[:3])
    samples = int(args[args.index("--samples") + 1]) if "--samples" in args else 64
    step = float(args[args.index("--step") + 1]) if "--step" in args else 1.0
    return chassis, json.loads(layout.read_text(encoding="utf-8")), out, "--no-render" in args, samples, step


def archive_to_blender(p):
    return Vector((p[0], -p[2], p[1]))


# ------------------------------------------------------------------ the sill

def exposed_faces(glass, head, eye, lip=None, over_hull=False):
    """The glass's faces that are canopy: those the pilot sees out of. From
    the eye, through the face (its centre and near its corners), a ray
    that meets nothing of the head, by a majority. Everything else is hull:
    glass buried in the head (the ray enters the head first), glass lying on
    it (the Catapult's bubble's floor on its deck), and glass through which
    the pilot would see the head's own cheeks across its recess. From the
    cockpit the head is not drawn, so beyond hull glass there would be
    nothing: the tub walls it over. (Tests on the glass alone, inside the
    head's volume or facing it along the face's normal, were tried on the
    Catapult: they walled over glass at its step through which the pilot
    sees sky, and the view leaked there. Drawing the head from the cockpit
    instead, cut open over the tub, changed 0.6% of the view and let shards
    of the cut hull into it.)"""
    depsgraph = bpy.context.evaluated_depsgraph_get()
    head_eval = head.evaluated_get(depsgraph)
    inverse = head_eval.matrix_world.inverted()
    start = inverse @ eye
    shown = set()
    for poly in glass.data.polygons:
        centre = glass.matrix_world @ poly.center
        corners = [glass.matrix_world @ glass.data.vertices[i].co for i in poly.vertices]
        samples = [centre] + [c.lerp(centre, 0.3) for c in corners]
        if over_hull:
            # **Glass laid over a whole hull** (the Timber Wolf's: its canopy
            # stands 1.5 proud of a torso that is whole beneath it, so every
            # ray from the eye meets the torso first). The cockpit view hides
            # the head, so what lies between the eye and the glass is not
            # seen: the ray is cast on from just past the glass, and a face
            # is canopy where it meets nothing of the head beyond.
            # **A distance** (the Crab's cupola, 2026-12-02): the head hides
            # the pane only within that reach past it. The cupola stands on a
            # hull that is the same head part, its deck 60 and more beyond the
            # glass's foot and its nose 868 ahead: with no reach the panes the
            # pilot looks over the deck through were walled, the window's foot
            # 12 degrees under level right of the middle where the glass's is 25.
            reach = 5000 if over_hull is True else float(over_hull)
            blocked = 0
            for q in samples:
                d = (q - eye).normalized()
                blocked += head_eval.ray_cast(inverse @ (q + d * 0.5), inverse.to_3x3() @ d, distance=reach)[0]
        elif lip is None:
            blocked = sum(head_eval.ray_cast(start, (inverse.to_3x3() @ (q - eye)).normalized(), distance=5000)[0]
                          for q in samples)
        else:
            # The head's own surround standing within `lip` past the glass
            # does not hide it (the Commando's: its visor's foot sits in a lip
            # of the head 4 to 11 past the glass, which by a unit of the
            # model's asymmetry walled the right side's wrap and not the left;
            # the owner wants it seen out of on both sides, 2026-10-30).
            blocked = 0
            for q in samples:
                hit, loc, *_ = head_eval.ray_cast(start, (inverse.to_3x3() @ (q - eye)).normalized(), distance=5000)
                blocked += hit and (head_eval.matrix_world @ loc - eye).length > (q - eye).length + lip
        if blocked * 2 <= len(samples):
            shown.add(poly.index)
    # Keep the head's side one region: a small island of hull inside the
    # canopy would get neither a wall (the sill is the main loop) nor inner
    # glass, and the view would leak through it.
    # Neighbours by shared edges, the vertices matched by position (the
    # glass's seams split them).
    key = [tuple(round(c, 2) for c in v.co) for v in glass.data.vertices]
    by_edge = {}
    for poly in glass.data.polygons:
        vs = [key[i] for i in poly.vertices]
        for a, b in zip(vs, vs[1:] + vs[:1]):
            by_edge.setdefault(frozenset((a, b)), []).append(poly.index)
    neighbours = {i: set() for i in range(len(glass.data.polygons))}
    for faces in by_edge.values():
        for i in faces:
            neighbours[i].update(f for f in faces if f != i)
    hull = set(neighbours) - shown
    regions = []
    seen = set()
    for start in hull:
        if start in seen:
            continue
        region, stack = set(), [start]
        while stack:
            i = stack.pop()
            if i in seen:
                continue
            seen.add(i)
            region.add(i)
            stack.extend(f for f in neighbours[i] if f in hull and f not in seen)
        regions.append(region)
    regions.sort(key=len, reverse=True)
    for island in regions[1:]:
        shown |= island
    if len(regions) > 1:
        print(f"cockpit: {len(regions) - 1} islands of hull in the canopy ({sum(map(len, regions[1:]))} faces) "
              f"given back to it")
    return shown


def whole_pane(glass, side, middle):
    """**The whole of one pane of a glass of several** (`fit.pane`, `"left"`
    or `"right"`; the Atlas's, whose glass is its skull's two eye slits, the
    pilot behind the left one; the owner, 2026-11-23: "the window opened
    over the whole pane"): the glass's faces joined edge to edge are a pane
    (vertices matched by position, its seams split them); the largest pane
    whose middle lies to that side of the Mech's middle (`middle`, the
    archive's eye's x) is the window, every face of it, those with the head
    beyond them too. The cockpit view does not draw the head, so through
    such a face the pilot sees the world where the head's own surround
    would stand (the Atlas's nose and socket wall, about 6 degrees of view
    to the right that `exposed_faces` walls over)."""
    key = [tuple(round(c, 2) for c in v.co) for v in glass.data.vertices]
    by_edge = {}
    for poly in glass.data.polygons:
        vs = [key[i] for i in poly.vertices]
        for a, b in zip(vs, vs[1:] + vs[:1]):
            by_edge.setdefault(frozenset((a, b)), []).append(poly.index)
    neighbours = {i: set() for i in range(len(glass.data.polygons))}
    for faces in by_edge.values():
        for i in faces:
            neighbours[i].update(f for f in faces if f != i)
    panes, seen = [], set()
    for start in neighbours:
        if start in seen:
            continue
        pane, stack = set(), [start]
        while stack:
            i = stack.pop()
            if i in seen:
                continue
            seen.add(i)
            pane.add(i)
            stack.extend(neighbours[i] - seen)
        panes.append(pane)
    sign = {"left": 1.0, "right": -1.0}[side]

    def across(pane):
        area = sum(glass.data.polygons[i].area for i in pane)
        return sum((glass.matrix_world @ glass.data.polygons[i].center).x * glass.data.polygons[i].area for i in pane) / area

    sided = [pane for pane in panes if (across(pane) - middle) * sign > 0]
    if not sided:
        raise SystemExit(f"cockpit: `fit.pane` {side}: none of the glass's {len(panes)} panes lies to that side")
    chosen = max(sided, key=len)
    print(f"cockpit: the glass's panes {sorted((len(q) for q in panes), reverse=True)} faces; the window is the whole "
          f"{side} pane, {len(chosen)} faces, its middle {across(chosen) - middle:.0f} to the left of the Mech's")
    return chosen


def outline_window(meets, eye, name, points=240, smoothing=6, rings=12, radius=30.0, mirror=False, flat=None,
                   median=0, bridge=1.5):
    """**A window as one smooth outline about the eye**: a clean sheet whose
    edge is the outline, from the eye, of the directions `meets` says pass
    through the glass. The outline is found by rays: from the middle of
    those directions, out along 1,440 bearings to the last that passes (the
    outline is taken to be star-shaped about its middle; the directions that
    pass and lie outside it are counted and printed), then laid out as
    `points` points evenly along it and smoothed `smoothing` times round the
    loop; with `mirror`, each point and its opposite across the eye's plane
    are made exact mirror images. The sheet is `rings` rings of that outline
    about its middle, `radius` from the eye, which the window's cutter, the
    glass laid into the walls and the frame take as they take a canopy's
    exposed faces: so the cut in the wall, the glass and the frame's line
    are one curve. Returns it as an object of its own (in no collection) and
    all its faces."""
    # The middle: of a coarse sweep of the sphere, the directions that pass,
    # summed.
    through = []
    for az in range(-180, 180, 2):
        for el in range(-88, 90, 2):
            a, e = math.radians(az), math.radians(el)
            d = Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))
            if meets(d):
                through.append(d)
    if not through:
        raise SystemExit(f"cockpit: {name}: no ray from the eye passes through the glass")
    middle = sum(through, Vector())
    if mirror:
        middle.x = 0.0
    middle.normalize()
    if not meets(middle):
        # A window bent round its middle (the Panther's chevron, its brow
        # dipping into it): of the sweep's directions near the middle (in the
        # eye's plane for a mirrored one), the one deepest in the glass, by
        # how many of the sweep's directions through it lie within 8 degrees.
        near = [d for d in through if d.angle(middle) < math.radians(25) and (not mirror or abs(d.x) < 1e-6)]
        if not near:
            raise SystemExit(f"cockpit: {name}: no direction through the glass within 25 degrees of its middle")
        middle = max(near, key=lambda d: sum(1 for e in through if e.angle(d) < math.radians(8)))
        print(f"cockpit: {name}: the middle of its directions is not through the glass; taken at the deepest nearby")
    across = middle.cross(Vector((0, 0, 1))).normalized()
    up = across.cross(middle)

    def toward(bearing, angle):
        side = across * math.cos(bearing) + up * math.sin(bearing)
        return middle * math.cos(angle) + side * math.sin(angle)

    step, sectors = math.radians(0.5), 1440
    dense = []
    for k in range(sectors):
        bearing = math.tau * k / sectors
        lo = 0.0
        while lo < math.radians(170):
            # On to the last direction that passes: a miss with glass within
            # 1.5 degrees beyond it is a seam between faces, not the edge.
            # (`clean_window.bridge`, degrees, the Hunchback's: a post between two panes is not the edge either.)
            ahead = next((n for n in range(1, int(round(bridge * 2)) + 1) if meets(toward(bearing, lo + n * step))), None)
            if ahead is None:
                break
            lo += ahead * step
        hi = lo + step
        for _ in range(12):
            mid = (lo + hi) / 2
            lo, hi = (mid, hi) if meets(toward(bearing, mid)) else (lo, mid)
        dense.append((bearing, lo))
    if median:
        # **A notch in the glass is not the outline** (`clean_window.median`,
        # bearings each side; the Crab's, 2026-12-02): each bearing's reach
        # the median of its neighbours'. Its panes under the hatch's lip,
        # dropped as hull at the top's middle, left a notch the first
        # bearing ran into, a spike from the outline to the window's middle
        # that left the window's cutter open and pulled a flat top to level.
        reach = [r for _, r in dense]
        dense = [(bearing, sorted(reach[(k + j) % sectors] for j in range(-median, median + 1))[median])
                 for k, (bearing, _) in enumerate(dense)]
    # A check on the star shape: the sweep's directions outside the outline.
    outside = 0
    for d in through:
        k = (math.atan2(d.dot(up), d.dot(across)) % math.tau) / math.tau * sectors
        r0, r1 = dense[int(k) % sectors][1], dense[(int(k) + 1) % sectors][1]
        outside += middle.angle(d) > r0 + (r1 - r0) * (k - int(k)) + math.radians(1.0)
    # Evenly along the outline (from straight over the middle, so a mirrored
    # outline's points pair off), then smoothed round the loop.
    start = sectors // 4
    loop = [toward(*dense[(start + k) % sectors]) for k in range(sectors)]
    lengths = [0.0]
    for a, b in zip(loop, loop[1:] + loop[:1]):
        lengths.append(lengths[-1] + a.angle(b))
    edge, k = [], 0
    for i in range(points):
        target = lengths[-1] * i / points
        while lengths[k + 1] < target:
            k += 1
        a, b = loop[k], loop[(k + 1) % sectors]
        edge.append(a.lerp(b, (target - lengths[k]) / max(lengths[k + 1] - lengths[k], 1e-12)).normalized())
    for _ in range(smoothing):
        edge = [(edge[i - 1] + edge[i] * 2 + edge[(i + 1) % points]).normalized() for i in range(points)]
    if mirror:
        flip = lambda d: Vector((-d.x, d.y, d.z))
        edge = [((edge[i] + flip(edge[-i % points])) / 2).normalized() for i in range(points)]
    if flat:
        # **The front's top and bottom straight** (`clean_window.flat_front`,
        # degrees each side of ahead, and `flat_blend` beyond it; the Crab's,
        # the owner, 2026-12-02: the cut "symmetrical smooth and flat along
        # the top and bottom of the cut on the front facing cut"): each edge
        # point there, seen on a plane square ahead of the eye, is brought to
        # one height, the lowest of the top's or the highest of the foot's
        # (so the window stays inside the glass), and eased back to its own
        # over the blend. A level line on a wall ahead is straight in view.
        front, blend, most = flat
        heading = lambda d: math.degrees(math.atan2(d.x, -d.y))
        upper = lambda d: d.z / max(-d.y, 1e-6) > middle.z / max(-middle.y, 1e-6)
        ahead = [d for d in edge if -d.y > 0 and abs(heading(d)) <= front]
        if ahead:
            top = min(d.z / -d.y for d in ahead if upper(d))
            if most is not None:
                # `flat_top` (the Warhawk's, 2026-12-22): no higher than this, for a display over the window where
                # the Mech's own roof hides what the pilot would see there.
                top = min(top, math.tan(math.radians(most)))
            foot = max(d.z / -d.y for d in ahead if not upper(d))
            eased = []
            for d in edge:
                w = 0.0 if -d.y <= 0 else max(0.0, min(1.0, (front + blend - abs(heading(d))) / max(blend, 1e-6)))
                if w > 0:
                    t = d / -d.y
                    z = t.z + ((top if upper(d) else foot) - t.z) * w
                    d = Vector((t.x, -1.0, z)).normalized()
                eased.append(d)
            edge = eased
            print(f"cockpit: {name}: its front flat within {front:g} degrees, the top {math.degrees(math.atan(top)):.1f} "
                  f"and the foot {math.degrees(math.atan(foot)):.1f} degrees from level")
    out = bmesh.new()
    centre = out.verts.new(eye + middle * radius)
    ring_verts = [[out.verts.new(eye + middle.slerp(d, r / rings) * radius) for d in edge] for r in range(1, rings + 1)]
    for k in range(points):
        out.faces.new((centre, ring_verts[0][k], ring_verts[0][(k + 1) % points]))
        for r in range(rings - 1):
            out.faces.new((ring_verts[r][k], ring_verts[r + 1][k], ring_verts[r + 1][(k + 1) % points],
                           ring_verts[r][(k + 1) % points]))
    bmesh.ops.recalc_face_normals(out, faces=out.faces)
    mesh = bpy.data.meshes.new(name)
    out.to_mesh(mesh)
    out.free()
    sheet = bpy.data.objects.new(name, mesh)
    az = lambda d: math.degrees(math.atan2(d.x, -d.y))
    el = lambda d: math.degrees(math.asin(max(-1.0, min(1.0, d.z))))
    level = [az(d) for d, e in zip(edge, edge[1:] + edge[:1]) if (d.z > 0) != (e.z > 0)]
    print(f"cockpit: {name} from the eye: its middle {az(middle):.0f} to the left and {el(middle):.0f} up; "
          f"{min(az(d) for d in edge):.0f} to {max(az(d) for d in edge):.0f} to the left, {min(el(d) for d in edge):.0f} to "
          f"{max(el(d) for d in edge):.0f} up; at the eye's level {', '.join(f'{a:.0f}' for a in sorted(level))} to the left; "
          f"{outside} of the sweep's {len(through)} directions through the glass lie outside its outline")
    return sheet, set(range(len(mesh.polygons)))


def pane_window(glass, pane, eye, spec):
    """**A pane's window as the eye sees it** (`outline_window`): every
    direction inside its outline one whose ray meets the pane. The Atlas's
    eye is a lens, a closed solid with a front and a back, 15 from the pilot
    at its near end and running away to 115: its near side bulges past its
    own rim from there, so the pane's faces made a window whose frame, laid
    along the rim, crossed it (round 3), and its cut edge was the lens's
    facets."""
    from mathutils.bvhtree import BVHTree
    bm = bmesh.new()
    bm.from_mesh(glass.data)
    bm.transform(glass.matrix_world)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index not in pane], context="FACES")
    tree = BVHTree.FromBMesh(bm)
    bm.free()
    near = tree.find_nearest(eye)
    print(f"cockpit: the pane passes {near[3]:.1f} from the eye, at "
          f"({near[0].x - eye.x:.0f}, {near[0].y - eye.y:.0f}, {near[0].z - eye.z:.0f}) from it (left, behind, up)")
    return outline_window(lambda d: tree.ray_cast(eye, d, 5000.0)[0] is not None, eye, "the pane's window",
                          points=spec.get("points", 240), smoothing=spec.get("smoothing", 6))


def clean_window(glass, shown, eye, spec):
    """**A room's window cut to one smooth outline** (`fit.clean_window`;
    the Panther's, the owner, 2026-11-24, of its lip: "smooth it out a bit
    more as well to remove some of the bumps present (mostly along the
    bottom lip) also there's still a tiny bit of the outside world visible
    through the corner ... out to the top left and top right extreme
    corners of the lip"). The window was the exposed glass's own faces, cut
    through the wall along their ragged edge, with the frame a smoothed line
    laid over that cut: where the line was smoothed away from the cut, the
    cut showed (its bumps under the lip's foot, and the corner of each
    squared rear tip past the lip's rounded one). Here the outline of the
    exposed glass from the eye (made symmetric and trimmed as the layout
    asks, `exposed_glass`) is smoothed once and the wall's cut, the glass
    laid into it and the frame all follow it (`outline_window`). `points`
    along it (240) and `smoothing` passes (6) may be named."""
    from mathutils.bvhtree import BVHTree
    bm = exposed_glass(glass, shown)
    tree = BVHTree.FromBMesh(bm)
    bm.free()
    spec = spec if isinstance(spec, dict) else {}
    # `right` (the Hunchback's, 2026-12-23): the window goes no further to the Mech's right than this, degrees from
    # ahead: past it the pilot would look into the gun box beside the cab, cut open by the cabin.
    right = math.radians(-spec.get("right", 180.0))
    # `top_level` (the Hunchback's): [height, ahead, side]: no higher than this over the eye on walls that far ahead and
    # to the side, so the top runs level round the corner between two panes of different heights.
    level = spec.get("top_level")

    def under(d):
        if not level:
            return True
        reach = min(level[1] / max(-d.y, 1e-6), level[2] / max(abs(d.x), 1e-6))
        return d.z * reach <= level[0]
    # `sides` (the Flashman's, 2026-12-23): the window goes no further round than this, degrees from ahead, where
    # the glass is flat and near the eye and its ends would be cut through the side walls, into the hull there.
    most = math.radians(spec.get("sides", 180.0))

    # `within` (the Assassin's, 2026-12-23): the window goes no further than this, degrees [round each side, under level,
    # over level], the last two on a plane square ahead of the eye so that both edges are straight in view. Its glass is a
    # strip that runs on over the pilot's head and down behind the dash: brought to a height after the outline was found
    # (`flat_top`), the outline of all of it folded over its own middle.
    def framed(d):
        if "within" not in spec:
            return True
        side, below, over = (math.radians(v) for v in spec["within"])
        return d.y < 0 and abs(math.atan2(d.x, -d.y)) <= side and -math.tan(below) <= d.z / -d.y <= math.tan(over)
    return outline_window(lambda d: math.atan2(d.x, -d.y) >= right and abs(math.atan2(d.x, -d.y)) <= most and under(d)
                          and framed(d) and tree.ray_cast(eye, d, 5000.0)[0] is not None,
                          eye, "the clean window",
                          points=spec.get("points", 240), smoothing=spec.get("smoothing", 6), mirror=_mirror is not None,
                          flat=(spec["flat_front"], spec.get("flat_blend", 12.0), spec.get("flat_top")) if "flat_front" in spec else None,
                          median=spec.get("median", 0), bridge=spec.get("bridge", 1.5))


def sill_loop(glass, shown, samples=96, smoothing=3):
    """The loop between the glass's exposed and buried faces, in world
    space, resampled evenly and smoothed."""
    bm = bmesh.new()
    bm.from_mesh(glass.data)
    bm.transform(glass.matrix_world)
    bm.faces.ensure_lookup_table()
    edges = [e for e in bm.edges if len(e.link_faces) == 2
             and (e.link_faces[0].index in shown) != (e.link_faces[1].index in shown)]
    # Chain the edges into the longest loop.
    links = {}
    for e in edges:
        a, b = (v.index for v in e.verts)
        links.setdefault(a, []).append(b)
        links.setdefault(b, []).append(a)
    co = {v.index: v.co.copy() for v in bm.verts}
    bm.free()
    best = []
    seen = set()
    for start in links:
        if start in seen:
            continue
        chain, prev, cur = [start], None, start
        seen.add(start)
        while True:
            nxt = [n for n in links[cur] if n != prev and n not in seen]
            if not nxt:
                break
            prev, cur = cur, nxt[0]
            seen.add(cur)
            chain.append(cur)
        if len(chain) > len(best):
            best = chain
    points = [co[i] for i in best]
    # Resample by arc length, then smooth round the loop.
    lengths = [0.0]
    for a, b in zip(points, points[1:] + points[:1]):
        lengths.append(lengths[-1] + (b - a).length)
    total = lengths[-1]
    even = []
    k = 0
    for i in range(samples):
        target = total * i / samples
        while lengths[k + 1] < target:
            k += 1
        a, b = points[k], points[(k + 1) % len(points)]
        t = (target - lengths[k]) / max(lengths[k + 1] - lengths[k], 1e-9)
        even.append(a.lerp(b, t))
    for _ in range(smoothing):
        even = [(even[i - 1] + even[i] * 2 + even[(i + 1) % len(even)]) / 4 for i in range(len(even))]
    return even, total


# ------------------------------------------------------- an enclosed head
#
# **The Commando's eye is enclosed by its head**, behind a visor that wraps
# part way round both sides (the owner, 2026-10-30), where the Catapult's
# sits in a glass bubble on a deck. Its glass borders the head, not buried
# glass, so there is no sill to hang a tub from: the interior is a whole
# room (`fit.room`), a cabin shell round the eye with the window cut through
# it along the rays out through the exposed glass, so every direction from
# the eye meets the cabin or leaves through the visor by construction.


_mirror = None  # `fit.symmetric`: (the plane's x, +1 to keep the Mech's left half or -1 its right)
_trim = None    # `fit.trim_behind`: the y past which the exposed glass is cut off (its tips squared)


def exposed_glass(glass, shown):
    """The exposed faces alone, in world space, welded across the glass's
    seams (which split its vertices), each face's index kept in `source`.

    **Made symmetric where the layout asks** (`fit.symmetric`, `"left"` or
    `"right"`; the Panther's, the owner, 2026-11-23: "the view through the
    cockpit glass on the panther is not symmetrical. It needs to be, and so
    should the rest of the interior containing shape of the cockpit"): the
    named half of the sheet, cut cleanly at the eye's plane, and its mirror
    image about that plane, welded along the cut. The window, its frame and
    the glass laid into the walls all come from this sheet, so all are
    symmetric with it.

    **Its tips trimmed where the layout asks** (`fit.trim_behind`, a
    distance behind the eye, negative ahead of it): the sheet cut off past
    that plane. A visor that ends in a point round each side (the
    Panther's) leaves the point's last unit beyond the end of a frame laid
    along its smoothed rim, a sliver of window in each rear corner (the
    owner, 2026-11-23: "a gap in the corner of the cockpit glass relief on
    both sides"); cut square, the frame closes over it."""
    bm = bmesh.new()
    bm.from_mesh(glass.data)
    bm.transform(glass.matrix_world)
    source = bm.faces.layers.int.new("source")
    for f in bm.faces:
        f[source] = f.index
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index not in shown], context="FACES")
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.01)
    if _trim is not None:
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=Vector((0, _trim, 0)),
                               plane_no=Vector((0, 1, 0)), clear_outer=True)
    if _mirror is not None:
        x, side = _mirror
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=Vector((x, 0, 0)),
                               plane_no=Vector((-side, 0, 0)), clear_outer=True)
        half = bm.verts[:] + bm.edges[:] + bm.faces[:]
        copy = bmesh.ops.duplicate(bm, geom=half)["geom"]
        for v in (g for g in copy if isinstance(g, bmesh.types.BMVert)):
            v.co.x = 2 * x - v.co.x
        bmesh.ops.reverse_faces(bm, faces=[g for g in copy if isinstance(g, bmesh.types.BMFace)])
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.01)
    return bm


def rim_loop(glass, shown, samples=96, smoothing=3):
    """The visor's rim: the boundary of the exposed glass, in world space,
    resampled evenly and smoothed as the sill is."""
    bm = exposed_glass(glass, shown)
    links = {}
    for e in bm.edges:
        if len(e.link_faces) == 1:
            a, b = (v.index for v in e.verts)
            links.setdefault(a, []).append(b)
            links.setdefault(b, []).append(a)
    co = {v.index: v.co.copy() for v in bm.verts}
    bm.free()
    best, seen = [], set()
    for start in links:
        if start in seen:
            continue
        chain, prev, cur = [start], None, start
        seen.add(start)
        while True:
            nxt = [n for n in links[cur] if n != prev and n not in seen]
            if not nxt:
                break
            prev, cur = cur, nxt[0]
            seen.add(cur)
            chain.append(cur)
        if len(chain) > len(best):
            best = chain
    points = [co[i] for i in best]
    lengths = [0.0]
    for a, b in zip(points, points[1:] + points[:1]):
        lengths.append(lengths[-1] + (b - a).length)
    total = lengths[-1]
    even, k = [], 0
    for i in range(samples):
        target = total * i / samples
        while lengths[k + 1] < target:
            k += 1
        a, b = points[k], points[(k + 1) % len(points)]
        even.append(a.lerp(b, (target - lengths[k]) / max(lengths[k + 1] - lengths[k], 1e-9)))
    for _ in range(smoothing):
        even = [(even[i - 1] + even[i] * 2 + even[(i + 1) % len(even)]) / 4 for i in range(len(even))]
    return even, total


def window_cutter(glass, shown, eye, near=0.85, far=3.0):
    """The window's solid: every point on a ray from the eye through the
    exposed glass between `near` and `far` times the glass's distance. The
    cabin's walls stand beyond the glass, so it cuts them exactly where the
    pilot sees out."""
    bm = exposed_glass(glass, shown)
    out = bmesh.new()
    inner = {v: out.verts.new(eye + (v.co - eye) * near) for v in bm.verts}
    outer = {v: out.verts.new(eye + (v.co - eye) * far) for v in bm.verts}
    for f in bm.faces:
        out.faces.new([outer[v] for v in f.verts])
        out.faces.new([inner[v] for v in reversed(f.verts)])
    for e in bm.edges:
        if len(e.link_faces) == 1:
            a, b = e.verts
            out.faces.new([inner[a], inner[b], outer[b], outer[a]])
    bm.free()
    bmesh.ops.recalc_face_normals(out, faces=out.faces)
    mesh = bpy.data.meshes.new("window")
    out.to_mesh(mesh)
    out.free()
    cutter = bpy.data.objects.new("CUT_window", mesh)
    cutters().objects.link(cutter)
    cutter.display_type = "WIRE"
    cutter.hide_render = True
    cutter.hide_set(True)
    return cutter


def crossings(profile, y):
    """Where a vertical line at `y` crosses a closed (y, z) profile."""
    zs = []
    for (y0, z0), (y1, z1) in zip(profile, profile[1:] + profile[:1]):
        if (y0 <= y <= y1 or y1 <= y <= y0) and y0 != y1:
            zs.append(z0 + (z1 - z0) * (y - y0) / (y1 - y0))
    return zs


_cabin = {}  # the room: its inside (a BVH), its walls' depth, its profile and half-width, the window (a BVH)


def into_walls(p, eye, depth):
    """`p` moved along its ray from the eye to the cabin's inside, and
    `depth` on into its wall; `p` itself where the ray meets no wall."""
    d = (p - eye).normalized()
    hit, *_ = _cabin["inside"].ray_cast(eye, d)
    return p if hit is None else hit + d * depth


def glass_in_walls(glass, shown, eye, cuts=3, creases=False):
    """**The inner glass laid into the cabin's walls** (the owner,
    2026-10-30: the head's own visor, copied, sat inside the window's
    opening, up to 8 units short of the walls, so any move of the head
    showed the gap and the glass looked small in its frame): the exposed
    glass, subdivided so it follows the walls round their corners, each
    vertex moved along its ray from the eye to the middle of the wall's
    depth. From the eye it covers what the head's glass covers.

    `creases` (`room.glass_creases`, the Kit Fox's): the glass is first cut
    along each of the cabin's creases the window crosses, by the plane
    through the eye and the crease, so no face spans two walls. Without it
    a face across the corner between a leaning front wall and an upright
    side one stood as a chord inside the cabin, and a row of them up the
    corner caught the light as a pleated streak (seen at `glass_cuts` 0 and
    1; cut along the creases the glass needs no subdivision: 7,112 triangles
    for the 88,320 of `glass_cuts` 3)."""
    bm = exposed_glass(glass, shown)
    if creases:
        profile, half, window = _cabin["profile"], _cabin["half"], _cabin["window"]
        n, lines = len(profile), []
        for i, (y, z) in enumerate(profile):
            y1, z1 = profile[(i + 1) % n]
            lines.append((Vector((eye.x - half, y, z)), Vector((eye.x + half, y, z))))
            lines += [(Vector((eye.x + s * half, y, z)), Vector((eye.x + s * half, y1, z1))) for s in (1, -1)]
        cut = 0
        for a, b in lines:
            seen = any(window.ray_cast(eye, (q - eye).normalized(), (q - eye).length * 1.2)[0] is not None
                       for q in (a.lerp(b, k / 40) for k in range(41)))
            normal = (a - eye).cross(b - eye)
            if seen and normal.length > 1e-6:
                bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=eye,
                                       plane_no=normal.normalized(), dist=1e-4)
                cut += 1
        print(f"cockpit: the glass cut along {cut} of the cabin's {len(lines)} creases")
    bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=cuts, use_grid_fill=True)
    for v in bm.verts:
        v.co = into_walls(v.co, eye, _cabin["thick"] / 2)
    bm.normal_update()
    if sum(1 for f in bm.faces if f.normal.dot(eye - f.calc_center_median()) > 0) < len(bm.faces) / 2:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new("inner glass")
    bm.to_mesh(mesh)
    bm.free()
    o = kit._object("inner glass", mesh, (0, 0, 0), kit.glass())
    o["inner_glass"] = True
    return o


def struts(eye, spec):
    """**The struts where the glass bends** (the owner, 2026-10-30: inside,
    up the seams to the front left and front right; then: "they terminate
    strangely half way down and don't conform with the curve of the
    glass", standing straight up at the corner's place at the eye's height
    where the front wall leans): a bar along each of the cabin's front
    corners as it runs, for as long as the window does there and `over`
    past each end, `inset` in front of it toward the eye. The glass laid
    into the walls bends exactly there."""
    profile, half, window = _cabin["profile"], _cabin["half"], _cabin["window"]
    over = spec.get("over", 3.0)
    for side in (1, -1):
        x = eye.x + side * half
        # The side's outline, walked round in steps of a unit.
        walk = []
        for (y0, z0), (y1, z1) in zip(profile, profile[1:] + profile[:1]):
            a, b = Vector((x, y0, z0)), Vector((x, y1, z1))
            steps = max(1, int((b - a).length))
            walk += [a.lerp(b, k / steps) for k in range(steps)]
        seen = [window.ray_cast(eye, (q - eye).normalized(), (q - eye).length)[0] is not None for q in walk]
        if not any(seen):
            print(f"cockpit: no window on the {'left' if side > 0 else 'right'} side's outline, no strut")
            continue
        # The longest run in the window, round the loop, and `over` beyond.
        n, best, run = len(walk), (0, 0), None
        for k in range(2 * n):
            if seen[k % n]:
                run = k if run is None else run
                if k - run + 1 > best[1] - best[0] and k - run < n:
                    best = (run, k + 1)
            else:
                run = None
        reach = int(over)
        points = [walk[k % n] for k in range(best[0] - reach, best[1] + reach)]
        frame_along("strut", points[::3] + [points[-1]], eye, spec.get("width", 6), spec.get("thick", 5),
                    spec.get("inset", 2.5), "hull")
        top, foot = max(points, key=lambda q: q.z), min(points, key=lambda q: q.z)
        print(f"cockpit: a strut along the {'left' if side > 0 else 'right'} front corner, from "
              f"({foot.y - eye.y:.0f}, {foot.z - eye.z:.0f}) to ({top.y - eye.y:.0f}, {top.z - eye.z:.0f}) "
              f"(y, z) from the eye")


def coaming_outside(rim, eye, width):
    """**The coaming kept off the glass** (the owner, 2026-10-30: it ate too
    far into the visor): each point of the rim moved half the coaming's
    width out across the wall, away from the window, and back onto the
    wall, so the coaming's inner edge meets the glass's edge and covers
    none of it."""
    window = _cabin["window"]
    out = []
    n = len(rim)
    for k, p in enumerate(rim):
        t = (rim[(k + 1) % n] - rim[k - 1]).normalized()
        s = t.cross((eye - p).normalized()).normalized()
        q = p + s * (width / 2)
        if window.ray_cast(eye, (q - eye).normalized(), (q - eye).length)[0] is not None:
            q = p - s * (width / 2)
        out.append(into_walls(q, eye, 0.0))
    return out


def footwell(cabin, spec, eye):
    """**The footwell, a tunnel under the dash** (`room.footwell`): its own
    profile in (y, z) about the eye swept its own `width` across x, a shell
    as the cabin's, open on the profile's last edge (the one back to its
    first), where the cabin's front wall is cut away to meet it. Swept the
    cabin's whole width, its roof stood out under the visor's lower corners
    and showed through the glass (the Commando's, 2026-10-30)."""
    fw = spec["footwell"]
    profile = [(eye.y + y, eye.z + z) for y, z in fw["profile"]]
    half, m = fw["width"] / 2, len(profile)
    verts = [(eye.x + x, y, z) for x in (-half, half) for (y, z) in profile]
    faces = [tuple(reversed(range(m))), tuple(range(m, 2 * m))]
    faces += [(i, (i + 1) % m, m + (i + 1) % m, m + i) for i in range(m - 1)]  # the last edge left open
    mesh = bpy.data.meshes.new("footwell")
    mesh.from_pydata(verts, [], faces)
    mesh.validate()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.normal_update()
    inside = Vector((eye.x, sum(y for y, _ in profile) / m, sum(z for _, z in profile) / m))
    bmesh.ops.reverse_faces(bm, faces=[f for f in bm.faces
                                       if f.normal.dot(inside - f.calc_center_median()) < 0])
    bm.to_mesh(mesh)
    bm.free()
    o = kit._object("footwell", mesh, (0, 0, 0), spec.get("mat", "panel"))
    shell = o.modifiers.new("shell", "SOLIDIFY")
    shell.thickness, shell.offset, shell.use_even_offset = spec.get("thick", 4.0), -1.0, True
    kit._finish(o, spec.get("chamfer", 0.8), 1)
    mark(o)
    # The cabin's front wall opened onto it: a box over the open edge, short
    # of the cabin's floor.
    (y0, z0), (y1, z1) = profile[-1], profile[0]
    lo = Vector((eye.x - half, min(y0, y1) - 2 * spec.get("thick", 4.0) - 2, min(z0, z1) + 1.0))
    hi = Vector((eye.x + half, max(y0, y1) + 2, max(z0, z1)))
    cutter = bpy.data.objects.new("CUT_footwell", bpy.data.meshes.new("cutter"))
    cutter.data.from_pydata([(x, y, z) for x in (lo.x, hi.x) for y in (lo.y, hi.y) for z in (lo.z, hi.z)], [],
                            [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)])
    cutters().objects.link(cutter)
    cutter.display_type = "WIRE"
    cutter.hide_render = True
    cutter.hide_set(True)
    opening = cabin.modifiers.new("cut footwell", "BOOLEAN")
    opening.operation, opening.solver, opening.object = "DIFFERENCE", "EXACT", cutter
    return o


def room(spec, eye, glass, shown):
    """An enclosed head's cabin: the layout's profile in (y, z) about the
    eye (its inside, a closed polygon, its back vertical) swept `width`
    across x, a shell `thick` deep outward from it with its faces toward
    the eye, the window cut through it (`window_cutter`), chamfered as the
    dash is. Returns the shell, the floor's height by y, and its plan
    outline as a loop round the walls for the wall pieces and the frames,
    each point's z where the wall stops under the window or meets the
    ceiling."""
    profile = [(eye.y + y, eye.z + z) for y, z in spec["profile"]]
    half = spec["width"] / 2
    n = len(profile)
    verts = [(eye.x + x, y, z) for x in (-half, half) for (y, z) in profile]
    faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
    faces += [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    mesh = bpy.data.meshes.new("tub")
    mesh.from_pydata(verts, [], faces)
    mesh.validate()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.reverse_faces(bm, faces=bm.faces)  # seen from inside
    bm.to_mesh(mesh)
    bm.free()
    # The cabin's inside, uncut, for laying the glass into its walls.
    from mathutils.bvhtree import BVHTree
    inside = BVHTree.FromPolygons([Vector(v) for v in verts], faces)
    o = kit._object("tub", mesh, (0, 0, 0), spec.get("mat", "panel"))
    _cabin.update(inside=inside, thick=spec.get("thick", 4.0), profile=profile, half=half)
    shell = o.modifiers.new("shell", "SOLIDIFY")
    shell.thickness, shell.offset, shell.use_even_offset = spec.get("thick", 4.0), -1.0, True
    kit._finish(o, spec.get("chamfer", 0.8), 1)
    cut = o.modifiers.new("cut window", "BOOLEAN")
    # `solver` FLOAT for the Timber Wolf's canopy: its window's solid, from
    # 2,610 faces of open glass sheets, left EXACT nothing of the cabin.
    cut.operation, cut.solver = "DIFFERENCE", spec.get("solver", "EXACT")
    cut.object = window_cutter(glass, shown, eye, spec.get("near", 0.85), spec.get("far", 3.0))
    mark(o)
    if "footwell" in spec:
        footwell(o, spec, eye)
    # **The cabin for the export's cut** (`cabin.json`, as a vault writes
    # it): the room's closed inner surface, uncut, and its flat faces'
    # planes, with the footwell's as a second closed prism beside it. The
    # Crab's (2026-12-02): its cupola is a band of glass round the front and
    # sides, a room's window, set on a hull that is all one head part with
    # the nose 868 ahead; without the cut the pilot sees none of it.
    prisms = [(verts, faces)]
    if "footwell" in spec:
        fw = spec["footwell"]
        fp = [(eye.y + y, eye.z + z) for y, z in fw["profile"]]
        m, fh = len(fp), fw["width"] / 2
        prisms.append(([(eye.x + x, y, z) for x in (-fh, fh) for (y, z) in fp],
                       [tuple(reversed(range(m))), tuple(range(m, 2 * m))]
                       + [(i, (i + 1) % m, m + (i + 1) % m, m + i) for i in range(m)]))
    planes, surface = [], []
    for pv, pf in prisms:
        cb = bmesh.new()
        made = [cb.verts.new(v) for v in pv]
        for f in pf:
            cb.faces.new([made[i] for i in f])
        cb.normal_update()
        for f in cb.faces:
            corners = [v.co for v in f.verts]
            planes.append({"co": list(f.calc_center_median()), "no": list(f.normal),
                           "lo": [min(c[i] for c in corners) for i in range(3)],
                           "hi": [max(c[i] for c in corners) for i in range(3)]})
        surface += [[list(loop.vert.co) for loop in tri] for tri in cb.calc_loop_triangles()]
        cb.free()
    _cabin["cut"] = {"planes": planes, "surface": surface}

    def floor_at(y):
        zs = crossings(profile, y)
        return min(zs) if zs else eye.z + min(z for _, z in spec["profile"])

    def ceiling_at(y):
        zs = crossings(profile, y)
        return max(zs) if zs else eye.z + max(z for _, z in spec["profile"])

    # The plan outline: the side walls and the back, round from the front
    # left, resampled evenly.
    ys = [y for y, _ in profile]
    front, back = min(ys), max(ys)
    corners = [Vector((eye.x + half, front, 0)), Vector((eye.x + half, back, 0)),
               Vector((eye.x - half, back, 0)), Vector((eye.x - half, front, 0))]
    perimeter = sum((b - a).length for a, b in zip(corners, corners[1:] + corners[:1]))
    count = spec.get("samples", 96)
    plan = []
    for i in range(count):
        d = perimeter * i / count
        for a, b in zip(corners, corners[1:] + corners[:1]):
            if d <= (b - a).length:
                plan.append(a.lerp(b, d / (b - a).length))
                break
            d -= (b - a).length
    # Each point's height: up the wall from the floor until the window
    # (a ray from the eye to the point crossing the exposed glass).
    bm = exposed_glass(glass, shown)
    from mathutils.bvhtree import BVHTree
    window = BVHTree.FromBMesh(bm)
    _cabin["window"] = window
    bm.free()
    loop = []
    for p in plan:
        bottom, top = floor_at(p.y), ceiling_at(p.y)
        z = bottom
        while z < top:
            q = Vector((p.x, p.y, z))
            if window.ray_cast(eye, (q - eye).normalized(), (q - eye).length)[0] is not None:
                break
            z += 1.0
        loop.append(Vector((p.x, p.y, min(z, top) - 1.0)))
    return o, floor_at, loop


def roughness(pts):
    """How smooth a closed loop of points is: its sharpest turn between
    neighbouring segments, and the most a point stands off the middle of
    its two neighbours."""
    n = len(pts)
    turns = [math.degrees((pts[i] - pts[i - 1]).angle(pts[(i + 1) % n] - pts[i], 0.0)) for i in range(n)]
    off = [(pts[i] - (pts[i - 1] + pts[(i + 1) % n]) / 2).length for i in range(n)]
    return f"sharpest turn {max(turns):.1f} degrees, a point at most {max(off):.2f} off its neighbours' middle"


def clean_rim(rim, eye, glass, shown, smoothing=20, margin=1.5):
    """**The window's edge, symmetric and smooth** (the owner, 2026-10-30:
    the Timber Wolf's cut-out was not quite symmetric nor smooth along its
    edges; then, its first pass "substantially rougher": each pair pulled in
    by its own amount stepped, and points taken off the glass's bumpy
    surface jittered toward and from the eye). Worked as directions from the
    eye and distances along them. The directions: the rim, started at its
    foot's middle, paired with its mirror about the eye's plane (point i
    with point -i) and averaged, smoothed `smoothing` times; then turned
    toward the window's middle by a share that varies smoothly round the
    loop, an envelope over what each pair needs for both, and both `margin`
    units further out, to meet the glass. The distances: where those
    directions meet the glass, averaged between partners and smoothed."""
    n = len(rim)
    start = min(range(n), key=lambda i: abs(rim[i].x - eye.x) + (0 if rim[i].z < eye.z else 1e6))
    mirror = lambda d: Vector((-d.x, d.y, d.z))
    dirs = [(p - eye).normalized() for p in rim[start:] + rim[:start]]
    pair = lambda ds: [(ds[i] + mirror(ds[-i % n])).normalized() for i in range(n)]
    dirs = pair(dirs)
    for _ in range(smoothing):
        dirs = [(dirs[i - 1] + dirs[i] * 2 + dirs[(i + 1) % n]).normalized() for i in range(n)]
    dirs = pair(dirs)
    bm = exposed_glass(glass, shown)
    from mathutils.bvhtree import BVHTree
    tree = BVHTree.FromBMesh(bm)
    middle = sum(((f.calc_center_median() - eye) * f.calc_area() for f in bm.faces), Vector())
    middle = Vector((0, middle.y, middle.z)).normalized()   # in the eye's plane, so partners turn alike
    bm.free()
    hit = lambda d: tree.ray_cast(eye, d)[0]
    turned = lambda d, t: (d * (1 - t) + middle * t).normalized()

    def clear(d):
        """The direction meets the glass, and does `margin` further out."""
        at = hit(d)
        if at is None:
            return False
        out = (at - (middle - d * d.dot(middle)).normalized() * margin - eye).normalized()
        return hit(out) is not None

    need = [0.0] * n
    for i in range(n // 2 + 1):
        j = -i % n
        t = 0.0
        while t < 0.5 and not (clear(turned(dirs[i], t)) and clear(turned(dirs[j], t))):
            t += 0.0025
        need[i] = need[j] = t
    # Round the loop, the share varies smoothly and never falls short: the
    # widest need over a span of neighbours, then smoothed within it.
    span = 8
    share = [max(need[(i + k) % n] for k in range(-span, span + 1)) for i in range(n)]
    for _ in range(span * 3):
        share = [(share[i - 1] + share[i] * 2 + share[(i + 1) % n]) / 4 for i in range(n)]
    dirs = [turned(d, max(t, need[i])) for i, (d, t) in enumerate(zip(dirs, share))]
    reach = [(hit(d) - eye).length if hit(d) is not None else None for d in dirs]
    known = [r for r in reach if r is not None]
    reach = [r if r is not None else sum(known) / len(known) for r in reach]
    reach = [(reach[i] + reach[-i % n]) / 2 for i in range(n)]
    for _ in range(30):
        reach = [(reach[i - 1] + reach[i] * 2 + reach[(i + 1) % n]) / 4 for i in range(n)]
    pts = [eye + d * r for d, r in zip(dirs, reach)]
    worst = max((p - Vector((2 * eye.x - pts[-i % n].x, pts[-i % n].y, pts[-i % n].z))).length
                for i, p in enumerate(pts))
    off = sum(1 for d in dirs if hit(d) is None)
    print(f"cockpit: the rim made symmetric (worst pair {worst:.3f} apart) and smooth; {off} of {n} "
          f"directions off the glass; the share turned in {min(share):.3f}..{max(share):.3f}")
    return pts


def clipped_glass(glass, shown, eye, plan, inset=0.6):
    """The exposed glass cut cleanly along the window's edge: split along the
    vertical plane through each segment of `plan` (the rim seen from above),
    and what then lies outside it left out; moved `inset` toward the eye and
    faced toward it, as `inner_glass`'s. Returns its bmesh, in world space."""
    bm = exposed_glass(glass, shown)
    m = len(plan)
    for k in range(m):
        a, b = plan[k], plan[(k + 1) % m]
        along = Vector((b.x - a.x, b.y - a.y, 0))
        if along.length < 1e-6:
            continue
        no = Vector((along.y, -along.x, 0)).normalized()
        lo = Vector((min(a.x, b.x) - 1, min(a.y, b.y) - 1, -1e9))
        hi = Vector((max(a.x, b.x) + 1, max(a.y, b.y) + 1, 1e9))
        meets = [f for f in bm.faces
                 if all(min(v.co[i] for v in f.verts) <= hi[i] and max(v.co[i] for v in f.verts) >= lo[i]
                        for i in range(2))]
        if meets:
            geom = meets + list({e for f in meets for e in f.edges}) + list({v for f in meets for v in f.verts})
            bmesh.ops.bisect_plane(bm, geom=geom, plane_co=Vector((a.x, a.y, 0)), plane_no=no)
    xs, ys = [p.x for p in plan], [p.y for p in plan]

    def inside(p):
        hit = False
        for k in range(m):
            (x0, y0), (x1, y1) = (xs[k], ys[k]), (xs[(k + 1) % m], ys[(k + 1) % m])
            if (y0 > p.y) != (y1 > p.y) and p.x < x0 + (x1 - x0) * (p.y - y0) / (y1 - y0):
                hit = not hit
        return hit

    bmesh.ops.delete(bm, geom=[f for f in bm.faces if not inside(f.calc_center_median())], context="FACES")
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    return bm


def vault(spec, eye, glass, shown, rim):
    """**A cabin under its own glass** (the Timber Wolf's: a long canopy over
    a torso whole beneath it; the owner, 2026-10-30, a leaning head in VR
    should see out wherever the glass is): the canopy itself the window, at
    its own place; walls hung straight down from its sill (the rim's run
    along the sides and the foot) to a floor `floor` under the eye; and where
    the rim runs across over the head (its run round the topmost point that
    goes across more than along), a ceiling swept straight back from it to a
    rear wall at `back`, side walls under its ends. Every face shares its
    edges, so the shell is closed but for the rim, which the glass fills; it
    is `thick` deep outward, chamfered as the room is. Returns the shell, the
    floor's height by y, the walls' plan outline (the sill, then round the
    back) with each point's z where the wall stops, and the cabin's closed
    inner surface and flat faces for the export's cut (`cabin.json`)."""
    n = len(rim)
    top = max(range(n), key=lambda i: rim[i].z)
    across = lambda a, b: abs(b.y - a.y) < max(abs(b.x - a.x), abs(b.z - a.z))
    lo = top
    while across(rim[(lo - 1) % n], rim[lo]):
        lo = (lo - 1) % n
    hi = top
    while across(rim[hi], rim[(hi + 1) % n]):
        hi = (hi + 1) % n
    arc = [rim[(lo + k) % n] for k in range((hi - lo) % n + 1)]     # lo, over the top, to hi
    sill = [rim[(hi + k) % n] for k in range((lo - hi) % n + 1)]    # hi, round the front, to lo
    floor, back = eye.z + spec["floor"], eye.y + spec["back"]
    print(f"cockpit: the vault's sill {len(sill)} points, its overhead edge {len(arc)} from "
          f"({arc[0].x - eye.x:.0f},{arc[0].y - eye.y:.0f},{arc[0].z - eye.z:.0f}) to "
          f"({arc[-1].x - eye.x:.0f},{arc[-1].y - eye.y:.0f},{arc[-1].z - eye.z:.0f})")
    bm = bmesh.new()
    s = [bm.verts.new(p) for p in sill]
    shoulders = None
    if spec.get("shoulders"):
        # **The cabin as wide behind the glass as under it** (the Jenner's;
        # the owner, 2026-11-23, of walls hung from the window's upper side
        # edges, which stood 49 from the eye either side of the seat: "far
        # far too close ... They obstruct part of the player's view of the
        # left side panels and out the window, they're far too close and
        # would prevent the pilot's arms from properly reaching the
        # controls"). Where the glass leans in toward its head, its upper
        # side edges are no place to hang walls from: the walls hang from
        # the sill's foot alone, and the cabin runs back from the glass's
        # rear edges at the width the glass has there (below).
        # The sill's foot ends, each side, at the rim's outermost point: the
        # glass's lower rear corner.
        half = len(sill) // 2
        out_from = lambda i: (abs(sill[i].x - eye.x), sill[i].y)
        first = max(range(half), key=out_from)
        last = max(range(half, len(sill)), key=out_from)
        top = max(p.z for p in sill + arc)
        head_hi = max(i for i in range(first + 1) if sill[i].z >= top - 1.5)      # the rear edge's head, that side
        head_lo = min(i for i in range(last, len(sill)) if sill[i].z >= top - 1.5)
        sf = {i: bm.verts.new((sill[i].x, sill[i].y, floor)) for i in range(first, last + 1)}
        # **The side walls carry the glass's lean back** (the owner,
        # 2026-11-23, of the first `shoulders`, upright walls at the sill's
        # width: "What are these sections overlapping the cockpit glass on
        # the extreme right and left ... can we get rid of them?"). The
        # glass leans in toward its head, so an upright wall further out
        # than its upper rear corner stands, from the eye, behind that
        # corner and shows through it. Each side wall is the glass's rear
        # edge drawn straight back, from the sill's end up to the window's
        # head, upright under the sill's end: the window ends edge to edge
        # with it, and nothing of the shell lies beyond the glass.
        sb = {i: bm.verts.new((sill[i].x, back, sill[i].z))
              for i in list(range(head_hi, first + 1)) + list(range(last, head_lo + 1))}
        hi_floor, lo_floor = bm.verts.new((sill[first].x, back, floor)), bm.verts.new((sill[last].x, back, floor))
        a = [s[-1]] + [bm.verts.new(p) for p in arc[1:-1]] + [s[0]]
        faces = [(s[i], s[i + 1], sf[i + 1], sf[i]) for i in range(first, last)]                    # the walls
        faces += [(s[first], sf[first], hi_floor, sb[first]), (s[last], sb[last], lo_floor, sf[last])]  # under the sill's ends
        faces += [(s[i], s[i + 1], sb[i + 1], sb[i]) for i in range(head_hi, first)]                # the leaning side walls
        faces += [(s[i], s[i + 1], sb[i + 1], sb[i]) for i in range(last, head_lo)]
        faces += [a + [s[i] for i in range(1, head_hi + 1)] + [sb[head_hi], sb[head_lo]]
                  + [s[i] for i in range(head_lo, len(s) - 1)]]                                     # the ceiling
        faces += [[lo_floor, hi_floor] + [sb[i] for i in range(first, head_hi - 1, -1)]
                  + [sb[i] for i in range(head_lo, last - 1, -1)]]                                  # the rear wall
        faces += [[sf[i] for i in range(first, last + 1)] + [lo_floor, hi_floor]]                   # the floor
        lean = sorted((abs(sill[i].x - eye.x), sill[i].z) for i in range(last, head_lo + 1))
        shoulders = (first, last, top, lean)
        print(f"cockpit: the vault's walls from the sill's foot ({last - first + 1} points), its side walls from "
              f"{abs(sill[last].x - eye.x):.0f} out at the sill ({sill[last].z - eye.z:.0f}) leaning in to "
              f"{abs(sill[head_lo].x - eye.x):.0f} at the ceiling ({top - eye.z:.0f} over the eye), from "
              f"{sill[last].y - eye.y:.0f}..{sill[head_lo].y - eye.y:.0f} behind the eye back")
    else:
        sf = [bm.verts.new((p.x, p.y, floor)) for p in sill]
        a = [s[-1]] + [bm.verts.new(p) for p in arc[1:-1]] + [s[0]]
        ab = [bm.verts.new((p.x, back, p.z)) for p in arc]
        lo_floor, hi_floor = bm.verts.new((arc[0].x, back, floor)), bm.verts.new((arc[-1].x, back, floor))
        faces = [(s[i], s[i + 1], sf[i + 1], sf[i]) for i in range(len(s) - 1)]           # the walls
        faces += [(a[j], a[j + 1], ab[j + 1], ab[j]) for j in range(len(a) - 1)]          # the ceiling
        faces += [(s[-1], ab[0], lo_floor, sf[-1]), (s[0], sf[0], hi_floor, ab[-1])]       # its side walls
        faces += [[lo_floor] + ab + [hi_floor]]                                             # the rear wall
        faces += [sf + [lo_floor, hi_floor]]                                                # the floor
    for f in faces:
        bm.faces.new(f)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    if sum(f.normal.dot(eye - f.calc_center_median()) for f in bm.faces) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    # The cabin for the cut: its flat faces' planes, and its closed inner
    # surface (the shell's faces and the glass over the rim).
    planes = []
    for f in bm.faces:
        corners = [v.co for v in f.verts]
        planes.append({"co": list(f.calc_center_median()), "no": list(f.normal),
                       "lo": [min(c[i] for c in corners) for i in range(3)],
                       "hi": [max(c[i] for c in corners) for i in range(3)]})
    surface = []
    for tri in bm.calc_loop_triangles():
        surface.append([list(loop.vert.co) for loop in tri])
    # The glass cut cleanly to the rim, seen from above: the cabin's cap, and
    # from inside its inner glass.
    cap = clipped_glass(glass, shown, eye, sill + arc[1:-1])
    for tri in cap.calc_loop_triangles():
        surface.append([list(loop.vert.co) for loop in tri])
    for v in cap.verts:
        v.co += (eye - v.co).normalized() * 0.6
    cap.normal_update()
    if sum(1 for f in cap.faces if f.normal.dot(eye - f.calc_center_median()) > 0) < len(cap.faces) / 2:
        bmesh.ops.reverse_faces(cap, faces=cap.faces)
    inner = bpy.data.meshes.new("inner glass")
    cap.to_mesh(inner)
    cap.free()
    kit._object("inner glass", inner, (0, 0, 0), kit.glass())["inner_glass"] = True
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    mesh = bpy.data.meshes.new("tub")
    bm.to_mesh(mesh)
    bm.free()
    o = kit._object("tub", mesh, (0, 0, 0), spec.get("mat", "panel"))
    shell = o.modifiers.new("shell", "SOLIDIFY")
    # Its thickness even, but not with `shoulders`: an even offset throws the
    # outer skin far where faces meet at a sharp angle beside the glass (15
    # forward over the glass's last stretch once, a pale slab seen through
    # the window, found by rays from the eye).
    shell.thickness, shell.offset, shell.use_even_offset = spec.get("thick", 4.0), -1.0, not shoulders
    kit._finish(o, spec.get("chamfer", 0.8), 1)
    mark(o)

    def floor_at(y):
        return floor

    # The plan outline round the walls, each point where its wall stops: the
    # sill under the glass, round the back under the ceiling.
    if shoulders:
        # The side walls' upright part stops at the sill's end's height, where
        # they begin to lean; the rear wall under the lean's line.
        first, last, top, lean = shoulders
        a_, b_ = sill[last], sill[first]
        under = lambda x: float(np.interp(abs(x - eye.x), *zip(*lean), left=top))
        loop = [Vector((p.x, p.y, p.z - 1.0)) for p in sill[first:last + 1]]
        for t in np.linspace(0, 1, 6)[1:]:
            loop.append(Vector((a_.x, a_.y + (back - a_.y) * t, a_.z - 1.0)))
        for t in np.linspace(0, 1, 12)[1:-1]:
            x = a_.x + (b_.x - a_.x) * t
            loop.append(Vector((x, back, under(x) - 1.0)))
        for t in np.linspace(0, 1, 6)[:-1]:
            loop.append(Vector((b_.x, back + (b_.y - back) * t, b_.z - 1.0)))
        return o, floor_at, loop, {"planes": planes, "surface": surface}
    ceiling = lambda x: float(np.interp(x, *zip(*sorted((p.x, p.z) for p in arc))))
    loop = [Vector((p.x, p.y, p.z - 1.0)) for p in sill]
    for t in np.linspace(0, 1, 6)[1:]:
        loop.append(Vector((arc[0].x, arc[0].y + (back - arc[0].y) * t, arc[0].z - 1.0)))
    for t in np.linspace(0, 1, 12)[1:-1]:
        x = arc[0].x + (arc[-1].x - arc[0].x) * t
        loop.append(Vector((x, back, ceiling(x) - 1.0)))
    for t in np.linspace(0, 1, 6)[:-1]:
        loop.append(Vector((arc[-1].x, back + (arc[-1].y - back) * t, arc[-1].z - 1.0)))
    return o, floor_at, loop, {"planes": planes, "surface": surface}


# --------------------------------------------------------------- the fitting

def mark(o):
    o["interior"] = True
    return o


def tub(loop, eye, floor, overlap, mat, glass, reach=25.0):
    """Walls hung from the sill loop down to the floor (`floor`: (y, z)
    pairs relative to the eye, interpolated along y), and the floor closing
    them. Each wall top is raised `overlap` onto the glass, or up to the
    glass above it when that is within `reach`: the smoothed sill cuts the
    corners of a steep step, and the wall must still meet the glass there."""
    ys = [p[0] for p in floor]
    zs = [p[1] for p in floor]

    def floor_at(y):
        return eye.z + float(np.interp(y - eye.y, ys, zs))

    glass_eval = glass.evaluated_get(bpy.context.evaluated_depsgraph_get())
    inverse = glass_eval.matrix_world.inverted()
    up = (inverse.to_3x3() @ Vector((0, 0, 1))).normalized()
    top = []
    for p in loop:
        hit, loc, *_ = glass_eval.ray_cast(inverse @ p, up, distance=reach)
        z = (glass_eval.matrix_world @ loc).z + 2.0 if hit else p.z
        top.append(Vector((p.x, p.y, max(z, p.z + overlap))))
    bottom = [Vector((p.x, p.y, floor_at(p.y))) for p in loop]
    n = len(loop)
    verts = [tuple(v) for v in top + bottom]
    faces = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    faces.append(tuple(range(2 * n - 1, n - 1, -1)))
    mesh = bpy.data.meshes.new("tub")
    mesh.from_pydata(verts, [], faces)
    mesh.validate()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    # The floor's polygon is concave: triangulate it, then turn every face
    # toward the eye's side (the tub is seen from inside).
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    # Each face toward the inside on its own terms (the tub is open, so a
    # consistent orientation can leave faces flipped): the floor up, the
    # walls toward the eye across.
    bm.normal_update()
    flip = []
    for f in bm.faces:
        if abs(f.normal.z) > 0.7:
            if f.normal.z < 0:
                flip.append(f)
        else:
            c = f.calc_center_median()
            if Vector((f.normal.x, f.normal.y)).dot(Vector((eye.x - c.x, eye.y - c.y))) < 0:
                flip.append(f)
    bmesh.ops.reverse_faces(bm, faces=flip)
    bm.to_mesh(mesh)
    bm.free()
    o = kit._object("tub", mesh, (0, 0, 0), mat)
    return mark(o), floor_at


def inward(p, eye):
    """The horizontal direction from a point on the wall toward the eye."""
    d = Vector((eye.x - p.x, eye.y - p.y, 0))
    return d.normalized() if d.length > 1e-6 else Vector((0, 1, 0))


def bounds_of(mount, margin=0.0):
    """A placed piece's world bounds, grown by `margin`."""
    depsgraph = bpy.context.evaluated_depsgraph_get()
    lo, hi = Vector((math.inf,) * 3), Vector((-math.inf,) * 3)
    for o in [mount] + list(mount.children_recursive):
        if o.type in {"MESH", "CURVE"}:
            ev = o.evaluated_get(depsgraph)
            for corner in ev.bound_box:
                w = ev.matrix_world @ Vector(corner)
                lo, hi = Vector(map(min, lo, w)), Vector(map(max, hi, w))
    pad = Vector((margin,) * 3)
    return lo - pad, hi + pad


def covered(p, covers):
    return any(all(lo[k] <= p[k] <= hi[k] for k in range(3)) for lo, hi in covers)


def structure(loop, eye, floor_at, overlap, spec, covers=()):
    """The tub's frames: ribs up the walls every few sill samples, from the
    floor to the sill (under the coaming), and stringers round the walls at
    the layout's heights, wherever the wall is there; both stop behind the
    pieces set on the walls (`covers`, their bounds), which cover the
    framing as equipment mounted on a wall does (the owner pressed them
    closer to the walls than the frames are deep, 2026-09-28)."""
    n = len(loop)
    for i in range(0, n, spec.get("every", 2)):
        p = loop[i]
        # Up to the sill, under the coaming (the owner lowered the ones that
        # stood above it, 2026-09-28).
        top, bottom = p.z + spec.get("above_sill", 1.5), floor_at(p.y)
        if top - bottom < 6:
            continue
        into = inward(p, eye)
        at = Vector((p.x, p.y, 0)) + into * spec.get("inset", 1.6)
        # The rib's run, less what the wall pieces cover.
        spans = [(bottom, top)]
        for lo, hi in covers:
            if lo.x - 2 <= at.x <= hi.x + 2 and lo.y - 2 <= at.y <= hi.y + 2:
                spans = [piece for a, b in spans for piece in ((a, min(b, lo.z)), (max(a, hi.z), b)) if piece[1] > piece[0]]
        for a, b in spans:
            if b - a < 6:
                continue
            rib = kit.box("wall rib", Vector((at.x, at.y, (a + b) / 2)), (spec.get("width", 3.2), spec.get("depth", 2.6),
                                                                          b - a), "hull", 0.3)
            rib.rotation_euler = (0, 0, math.atan2(-into.x, into.y))
            mark(rib)
    for h in spec.get("stringers", []):
        z = eye.z + h
        run = []
        runs = []
        for i in range(n + 1):
            p = loop[i % n]
            q = Vector((p.x, p.y, z)) + inward(p, eye) * (spec.get("inset", 1.6) + 1.2)
            if p.z + overlap > z + 4 and floor_at(p.y) < z - 2 and not covered(q, covers):
                run.append(q)
            elif run:
                runs.append(run)
                run = []
        if run:
            runs.append(run)
        for run in runs:
            if len(run) > 2:
                mark(kit.strap("wall stringer", [tuple(q) for q in run], [tuple(inward(q, eye)) for q in run],
                               spec.get("stringer_width", 3.0), 2.0, "hull", steps=2))


def wall_point(loop, eye, hint):
    """The point on the tub's wall nearest `hint` in plan (the walls stand
    straight up from the sill), and the wall's inward normal there."""
    best = None
    for a, b in zip(loop, loop[1:] + loop[:1]):
        ab = Vector((b.x - a.x, b.y - a.y))
        t = 0.0 if ab.length < 1e-6 else max(0.0, min(1.0, Vector((hint.x - a.x, hint.y - a.y)).dot(ab) / ab.length_squared))
        q = Vector((a.x, a.y)) + ab * t
        d = (q - Vector((hint.x, hint.y))).length
        if best is None or d < best[0]:
            best = (d, q, ab)
    _, q, ab = best
    normal = Vector((-ab.y, ab.x, 0)).normalized()
    if normal.dot(Vector((eye.x - q.x, eye.y - q.y, 0))) < 0:
        normal = -normal
    return Vector((q.x, q.y, hint.z)), normal


def frame_along(name, points, eye, width, thick, inset, mat, closed=False):
    """A flat bar along `points` on the glass's inside: its face toward the
    eye, `inset` off the glass."""
    pts = [p + (eye - p).normalized() * inset for p in points]
    if closed:
        pts = pts + pts[:2]
    facing = [tuple((eye - p).normalized()) for p in pts]
    return mark(kit.strap(name, [tuple(p) for p in pts], facing, width, thick, mat, steps=2))


def frame_light(rim, eye, coaming, spec):
    """**A line of light along the frame's inner edge** (the Timber Wolf's
    glass cockpit: "a slim black frame, a blue line inside it"): on the
    frame's face, `in` short of its edge toward the window's middle."""
    middle = sum(((p - eye).normalized() for p in rim), Vector()).normalized()
    reach = sum((p - eye).length for p in rim) / len(rim)
    centre = eye + middle * reach
    lift = coaming["inset"] + coaming["thick"] / 2 + spec.get("r", 0.22)
    pts = []
    for p in rim:
        facing = (eye - p).normalized()
        inward = centre - p
        inward = (inward - inward.dot(facing) * facing).normalized()
        pts.append(tuple(p + facing * lift + inward * (coaming["width"] / 2 - spec.get("in", 1.2))))
    return mark(kit.curve("frame light", pts + pts[:1], spec.get("r", 0.22), kit.glow("edge blue", kit.EDGE_LIGHT),
                          smooth=False))


def wall_light(spec, eye):
    """**A line of edge light low along each side wall** (the Timber Wolf's
    glass cockpit, from its design board): from `from` to `to` (y from the
    eye, every `step`), `z` from the eye, cast straight out from the eye's
    plane onto the cabin's wall and `inset` in from it."""
    tub = bpy.data.objects["tub"]
    bpy.context.view_layer.update()
    ev = tub.evaluated_get(bpy.context.evaluated_depsgraph_get())
    inverse = tub.matrix_world.inverted()
    for side in (1, -1):
        pts = []
        for y in np.arange(spec["from"], spec["to"] + 0.01, spec.get("step", 6)):
            origin = eye + Vector((0, y, spec["z"]))
            hit, loc, _, _ = ev.ray_cast(inverse @ origin, inverse.to_3x3() @ Vector((side, 0, 0)))
            if hit:
                pts.append(tuple(tub.matrix_world @ loc - Vector((side * spec.get("inset", 0.8), 0, 0))))
        if len(pts) > 2:
            mark(kit.curve(f"wall light {side}", pts, spec.get("r", 0.3), kit.glow("edge blue", kit.EDGE_LIGHT),
                           smooth=False))


def bow(glass, shown, plane_co, plane_no, eye):
    """Where a plane cuts the exposed glass, as a chain of points."""
    bm = bmesh.new()
    bm.from_mesh(glass.data)
    bm.transform(glass.matrix_world)
    bm.faces.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index not in shown], context="FACES")
    cut = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=plane_co,
                                 plane_no=plane_no, dist=1e-4)
    segs = [(e.verts[0].co.copy(), e.verts[1].co.copy()) for e in cut["geom_cut"]
            if isinstance(e, bmesh.types.BMEdge)]
    bm.free()
    points = [p for s in segs for p in s]
    if not points:
        return []
    # Order across the canopy: by the angle about the eye in the plane.
    no = Vector(plane_no).normalized()
    u = Vector((0, 0, 1)).cross(no).normalized() if abs(no.z) < 0.9 else Vector((1, 0, 0))
    v = no.cross(u)
    points.sort(key=lambda p: math.atan2((p - eye).dot(v), (p - eye).dot(u)))
    thinned = [points[0]]
    for p in points[1:]:
        if (p - thinned[-1]).length > 4:
            thinned.append(p)
    return thinned


def inner_glass(glass, shown, eye, inset=0.6):
    """The exposed panes, from inside: a copy moved `inset` toward the eye,
    faced toward it, in the kit's glass."""
    bm = bmesh.new()
    bm.from_mesh(glass.data)
    bm.transform(glass.matrix_world)
    bm.faces.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index not in shown], context="FACES")
    for v in bm.verts:
        v.co += (eye - v.co).normalized() * inset
    bm.normal_update()
    if sum(1 for f in bm.faces if f.normal.dot(eye - f.calc_center_median()) > 0) < len(bm.faces) / 2:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new("inner glass")
    bm.to_mesh(mesh)
    bm.free()
    o = kit._object("inner glass", mesh, (0, 0, 0), kit.glass())
    o["inner_glass"] = True
    return o


# -------------------------------------------------------------- the placing

def face_eye_matrix(position, eye):
    """A turn taking a panel's face (-y) toward the eye, its z kept up."""
    f = (eye - position).normalized()
    y = -f
    z = Vector((0, 0, 1))
    z = (z - z.dot(f) * f).normalized()
    x = y.cross(z)
    return Matrix((x, y, z)).transposed().to_4x4()


def cutters():
    """The hidden boxes the solids are cut with, in their own collection."""
    if "cutters" not in bpy.data.collections:
        bpy.context.scene.collection.children.link(bpy.data.collections.new("cutters"))
    return bpy.data.collections["cutters"]


def instance(name, objects):
    """**A placed instrument's own names** (the plan's step 5): each channel
    `<name>/<the kit's>` and its screen `SCREEN_<name>`, the screen and each
    lit lens with a material and an image of its own, so the runtime drives
    two of a piece apart and writes each lamp's legend. Placed twice under
    the kit's names, both medium displays shared one channel and one
    rectangle of the decals, both gauges one arc, and both annunciator
    panels one set of legends."""
    for o in objects:
        own = None
        if "instrument" in o:
            o["instrument"] = f"{name}/{o['instrument']}"
            own = f"legend {o['instrument']}"
        if o.name.startswith("SCREEN_"):
            o.name = f"SCREEN_{name}"
            own = f"screen {name}"
        if own is None:
            continue
        for slot in o.material_slots:
            tree = slot.material.node_tree if slot.material is not None else None
            if tree is None or not any(n.type == "TEX_IMAGE" for n in tree.nodes):
                continue
            m = slot.material.copy()
            m.name = f"kit::{own}"
            for node in m.node_tree.nodes:
                if node.type == "TEX_IMAGE" and node.image is not None:
                    old = node.image
                    pixels = np.empty(len(old.pixels), dtype=np.float32)
                    old.pixels.foreach_get(pixels)
                    img = bpy.data.images.new(own, *old.size, alpha=True)
                    img.pixels.foreach_set(pixels)
                    img.pack()
                    node.image = img
            slot.material = m


def loft(name, rings, mat="hull", chamfer=kit.CHAMFER):
    """A solid lofted through closed `rings` of points (each the same count,
    in order across), capped at both ends, chamfered as the kit's are."""
    n = len(rings[0])
    verts = [tuple(p) for ring in rings for p in ring]
    faces = [tuple(reversed(range(n))), tuple(range((len(rings) - 1) * n, len(rings) * n))]
    for r in range(len(rings) - 1):
        faces += [(r * n + i, r * n + (i + 1) % n, (r + 1) * n + (i + 1) % n, (r + 1) * n + i) for i in range(n)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.validate()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    return kit._finish(kit._object(name, mesh, (0, 0, 0), mat), chamfer, 1)


def owner_mesh(name, verts, faces, mat="hull", chamfer=kit.CHAMFER):
    """**A solid as the owner modelled it** (the Crab's dash and the side panel
    he copied from it, 2026-12-02): his vertices about the placement and his
    faces, read back from his edit of the saved file, chamfered as the kit's
    are. Where a reshaped solid's vertex count changed, no vertex edit can
    carry it."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(p) for p in verts], [], [tuple(f) for f in faces])
    mesh.validate()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    return kit._finish(kit._object(name, mesh, (0, 0, 0), mat), chamfer, 1)


def hand_edits(interior, eye, edits):
    """**The owner's own hand, read back** (the Commando's cleanup,
    2026-10-30, as the Catapult's was with `adjust`), on what the rules
    built, each object found by its name and where it stands, so a layout
    that renumbers its parts cannot misapply one: `vertices`, pairs of a
    vertex's place and where he put it (about the eye, in the Mech's frame);
    `remove`, the object centred at `at`; `move`, the object standing at
    `at` moved by `move`. An edit that finds nothing, or more than one, is
    said so and left."""
    def named(base):
        return [o for o in interior.all_objects if o.type == "MESH" and o.name.split(".")[0] == base]

    for e in edits:
        found = []
        for o in named(e["object"]):
            world = [o.matrix_world @ v.co - eye for v in o.data.vertices]
            if "vertices" in e:
                index = []
                for before, _ in e["vertices"]:
                    # The nearest not already taken: a strap's end cap has
                    # several vertices at one place.
                    near = min((i for i in range(len(world)) if i not in index),
                               key=lambda i: (world[i] - Vector(before)).length)
                    if (world[near] - Vector(before)).length > 0.05:
                        break
                    index.append(near)
                else:
                    found.append((o, index))
            elif "remove" in e:
                if (sum(world, Vector()) / len(world) - Vector(e["at"])).length < 0.5:
                    found.append((o, None))
            elif (o.matrix_world.translation - eye - Vector(e["at"])).length < 0.05:
                found.append((o, None))
        if len(found) != 1:
            print(f"cockpit: a hand edit of {e['object']} found {len(found)} objects, left")
            continue
        o, index = found[0]
        if "vertices" in e:
            inverse = o.matrix_world.inverted()
            for i, (_, after) in zip(index, e["vertices"]):
                o.data.vertices[i].co = inverse @ (eye + Vector(after))
            o.data.update()
        elif "remove" in e:
            bpy.data.objects.remove(o)
        else:
            o.matrix_world.translation += Vector(e["move"])
    print(f"cockpit: {len(edits)} hand edits read back")


_to_the_glass = None  # an enclosed head's cutter for the solids' `{"window": true}` cuts, from the glass out


def hose_run(spec):
    """A chassis's own hose run (the layout's `hoses`; the owner wants one per
    chassis, 2026-10-30): hoses side by side along `path` (points about the
    placement), `spacing` apart across the run, lying `standoff` off the
    surface whose normal `normals` gives at each point (one for all, or one
    a point), each sunk at both ends into a steel fitting on a manifold
    block, held down by a clamp at each of `clamps` (indices into the
    path)."""
    path = [Vector(p) for p in spec["path"]]
    normals = spec["normals"] if hasattr(spec["normals"][0], "__len__") else [spec["normals"]] * len(path)
    normals = [Vector(n).normalized() for n in normals]
    mats = spec.get("mats", ["hose_red", "hose_blue", "hose_grey", "rubber"])
    radii = spec.get("radii", [1.2, 1.0, 1.3, 1.0])
    spacing, standoff = spec.get("spacing", 3.2), spec.get("standoff", 1.0)
    frames = []
    for i, (p, n) in enumerate(zip(path, normals)):
        t = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
        s = t.cross(n).normalized()
        frames.append((p, s, t, s.cross(t).normalized()))
    width = spacing * len(mats)
    lift = max(radii) + standoff
    for k, (mat, r) in enumerate(zip(mats, radii)):
        off = (k - (len(mats) - 1) / 2) * spacing
        kit.curve(f"hose {k}", [tuple(p + s * off + n * lift) for p, s, _, n in frames], r, mat)
        for end, sign in ((frames[0], -1), (frames[-1], 1)):
            p, s, t, n = end
            c = p + s * off + n * lift
            kit.cyl(f"hose fitting {k}", c - t * sign * 1.5, c + t * sign * 2.5, r * 1.35, "steel", 12, True)
    for (p, s, t, n), sign in ((frames[0], -1), (frames[-1], 1)):
        turn = Matrix((s, t, n)).transposed().to_euler()
        kit.box("hose manifold", p + t * sign * 4.5 + n * lift, (width + 3, 4, 2 * lift), "hull", 0.4, turn)
    for i in spec.get("clamps", []):
        p, s, t, n = frames[i]
        turn = Matrix((s, t, n)).transposed().to_euler()
        kit.box("hose clamp bar", p + n * (2 * lift + 0.8), (width + 2, 2.4, 1.6), "hull", 0.3, turn)
        for side in (-1, 1):
            kit.box("hose clamp foot", p + s * side * (width / 2 + 1.8) + n * (lift + 0.8), (1.6, 2.4, 2 * lift + 1.6),
                    "hull", 0.2, turn)


def dim(objects, factor):
    """**A placed piece's plain lit faces dimmed** (a placement's `glow`,
    a factor; the Panther's dials and bar gauges, the owner, 2026-11-24:
    "extremely bright within the cockpit and need to have their respective
    brightnesses reduced significantly"): each of its glow materials (a
    segment, a tick, a legend's dash; not a screen's or a lens's picture) a
    copy with its strength times `factor`. The bake reads a face's glow from
    its material, so its light and its glow card dim with it."""
    copies = {}
    for o in objects:
        for slot in getattr(o, "material_slots", []):
            m = slot.material
            if m is None or not m.name.split("::", 1)[-1].startswith("glow "):
                continue
            if m.name not in copies:
                c = m.copy()
                bsdf = next(n for n in c.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
                bsdf.inputs["Emission Strength"].default_value *= factor
                copies[m.name] = c
            slot.material = copies[m.name]


def adjusted(placed_at, a):
    """A hand adjustment after the rule placed it (the owner's, read back
    from his edit of the saved file): moved, then turned and scaled about
    its own mounting point, in the Mech's frame. `matrix` (three rows), in
    place of `turn` and `scale`, is a turn with a scale along one of the
    piece's own axes (the Catapult's console keys, 2026-11-30: tipped toward
    the pilot and pressed thinner)."""
    if "matrix" in a:
        about = Matrix(a["matrix"])
    else:
        about = Euler(tuple(math.radians(v) for v in a.get("turn", (0, 0, 0)))).to_matrix() * a.get("scale", 1.0)
    return Matrix.Translation(placed_at.translation + Vector(a.get("move", (0, 0, 0)))) @ \
        (about @ placed_at.to_3x3()).to_4x4()


def place(entry, eye, builders, loop):
    at = eye + Vector(entry["at"])
    turn = Matrix.Identity(4)
    if "wall" in entry:
        # On the tub's wall nearest `at`, `offset` in from it along the
        # wall's own normal, its face (-y) turned inward, z kept up.
        on_wall, normal = wall_point(loop, eye, at)
        at = on_wall + normal * entry["wall"].get("offset", 4.5)
        y_axis, z_axis = -normal, Vector((0, 0, 1))
        turn = Matrix((y_axis.cross(z_axis), y_axis, z_axis)).transposed().to_4x4()
    elif "face" in entry:
        # Flush on a surface: its face (-y) along the surface's normal.
        turn = face_eye_matrix(at, at + Vector(entry["face"]))
    elif entry.get("face_eye"):
        turn = face_eye_matrix(at, eye)
    turn = turn @ Euler(tuple(math.radians(a) for a in entry.get("turn", (0, 0, 0)))).to_matrix().to_4x4()
    scale = entry.get("scale", 1.0)
    before = set(kit._group.objects)
    if "box" in entry:
        b = entry["box"]
        solid = kit.box(entry.get("name", "box"), (0, 0, 0), b["size"], b.get("mat", "hull"),
                        b.get("chamfer", kit.CHAMFER))
    elif "prism" in entry:
        # A profile in (y, z) relative to the eye, swept `width` across x.
        b = entry["prism"]
        solid = kit.prism(entry.get("name", "prism"), [tuple(q) for q in b["profile"]], b["width"],
                          b.get("mat", "hull"), b.get("chamfer", kit.CHAMFER))
    elif "loft" in entry:
        # The owner's remodelled solid (the Commando's dash, 2026-10-30):
        # closed rings of points about the placement, in order across, lofted
        # and capped.
        b = entry["loft"]
        solid = loft(entry.get("name", "loft"), b["rings"], b.get("mat", "hull"), b.get("chamfer", kit.CHAMFER))
    elif "mesh" in entry:
        # The owner's own solid (`owner_mesh`): his vertices and faces.
        b = entry["mesh"]
        solid = owner_mesh(entry.get("name", "mesh"), b["verts"], b["faces"], b.get("mat", "hull"),
                           b.get("chamfer", kit.CHAMFER))
    elif "hoses" in entry:
        hose_run(entry["hoses"])
    else:
        builders[entry["piece"]](**entry.get("args", {}))
    if "glow" in entry:
        dim(set(kit._group.objects) - before, entry["glow"])
    mount = bpy.data.objects.new(f"PLACED_{entry.get('name', entry.get('piece', 'box'))}", None)
    kit._group.objects.link(mount)
    for o in set(kit._group.objects) - before - {mount}:
        if o.parent is None:
            o.parent = mount
        mark(o)
    if "as" in entry:
        instance(entry["as"], set(kit._group.objects) - before - {mount})
    placed_at = Matrix.Translation(at) @ turn @ Matrix.Scale(scale, 4)
    mount["rule"] = [v for row in placed_at for v in row]  # where the rule put it, before any hand's move
    if "adjust" in entry:
        placed_at = adjusted(placed_at, entry["adjust"])
    mount.matrix_world = placed_at
    for cut in entry.get("cuts", []):
        if cut.get("window"):
            # Trimmed to the glass (an enclosed head's visor sweeps back at
            # its corners, past where a profile can follow): what stands
            # beyond the exposed glass is taken away.
            boolean = solid.modifiers.new("cut to the glass", "BOOLEAN")
            boolean.operation, boolean.solver, boolean.object = "DIFFERENCE", "EXACT", _to_the_glass
            continue
        # A box taken out of a solid (the owner's: a leg well under the dash,
        # its glare shield lowered over the side displays), by an exact
        # boolean against a hidden cutter.
        cutter =bpy.data.objects.new(f"CUT_{entry.get('name', 'solid')}", bpy.data.meshes.new("cutter"))
        half = [v / 2 for v in cut["size"]]
        cutter.data.from_pydata([(x * half[0], y * half[1], z * half[2]) for x in (-1, 1) for y in (-1, 1)
                                 for z in (-1, 1)], [], [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6),
                                                         (0, 2, 6, 4), (1, 5, 7, 3)])
        cutters().objects.link(cutter)
        cutter.matrix_world = Matrix.Translation(eye + Vector(cut["at"])) @             Euler(tuple(math.radians(v) for v in cut.get("turn", (0, 0, 0)))).to_matrix().to_4x4()
        cutter.display_type = "WIRE"
        cutter.hide_render = True
        cutter.hide_set(True)
        boolean = solid.modifiers.new(f"cut {cut.get('why', '')}".strip(), "BOOLEAN")
        boolean.operation, boolean.solver, boolean.object = "DIFFERENCE", "EXACT", cutter
    mount["on"] = list(entry.get("on", [])) + (["tub"] if "wall" in entry else [])
    mount["solid"] = "box" in entry or "prism" in entry or "loft" in entry
    mount["into"] = list(entry.get("into", []))
    return mount


# -------------------------------------------------------------- clearances

def group_of(o):
    """What an interior object belongs to, for the clearance check: its
    placement's label, or the fitted part's."""
    while o.parent is not None:
        o = o.parent
    if "label" in o:
        return o["label"]
    name = o.name.split(".")[0]
    if name in ("tub", "coaming", "footwell"):
        return "tub"
    if name.startswith(("wall rib", "wall stringer", "bow", "strut")):
        return "frames"
    return name


SUNK = 1.0  # how far a piece may sit into what it is mounted on (a pressed-in plate's back corners)


def clearances(interior, out):
    """Every pair of placed pieces and fitted parts whose surfaces cross,
    except a piece and what the layout says it is mounted on (`on`; a piece
    on a wall may touch the tub's skin, not its frames); and every piece
    sunk into a solid mount (a box, a prism, the tub) deeper than SUNK. A
    piece's own parts may cross each other."""
    from mathutils.bvhtree import BVHTree
    depsgraph = bpy.context.evaluated_depsgraph_get()
    allowed = {"frames": {"tub"}}
    into = {"frames": {"tub"}}
    for o in interior.objects:
        if o.parent is None and "label" in o:
            allowed[o["label"]] = set(o.get("on", [])) | set(o.get("into", []))
            into[o["label"]] = set(o.get("into", []))
    objects = [o for o in interior.all_objects if o.type in {"MESH", "CURVE"} and not o.get("inner_glass")]
    trees, boxes = {}, {}
    for o in objects:
        ev = o.evaluated_get(depsgraph)
        mesh = ev.to_mesh()
        bm = bmesh.new()
        bm.from_mesh(mesh)
        ev.to_mesh_clear()
        bm.transform(o.matrix_world)
        if not bm.verts:
            bm.free()
            continue
        co = [v.co for v in bm.verts]
        boxes[o] = (Vector(map(min, *co)) if len(co) > 1 else co[0].copy(),
                    Vector(map(max, *co)) if len(co) > 1 else co[0].copy())
        trees[o] = BVHTree.FromBMesh(bm)
        bm.free()
    found = {}
    listed = list(trees)
    for i, a in enumerate(listed):
        ga = group_of(a)
        for b in listed[i + 1:]:
            gb = group_of(b)
            if ga == gb or gb in allowed.get(ga, ()) or ga in allowed.get(gb, ()):
                continue
            (alo, ahi), (blo, bhi) = boxes[a], boxes[b]
            if any(alo[k] > bhi[k] or blo[k] > ahi[k] for k in range(3)):
                continue
            crossing = len(trees[a].overlap(trees[b]))
            if crossing:
                key = tuple(sorted((ga, gb)))
                n, parts = found.get(key, (0, set()))
                found[key] = (n + crossing, parts | {a.name.split(".")[0], b.name.split(".")[0]})
    # A piece may touch what it is mounted on, not sink into it: its
    # vertices more than SUNK behind the nearest face of a solid mount (a
    # box, a prism, or the tub, whose faces look inward) are sunk.
    solid = {o["label"] for o in interior.objects if o.parent is None and o.get("solid")} | {"tub"}
    by_group = {}
    for o in trees:
        by_group.setdefault(group_of(o), []).append(o)
    for piece_label, mounts in allowed.items():
        for mount_label in (mounts & solid) - into.get(piece_label, set()):
            mount_trees = [trees[o] for o in by_group.get(mount_label, [])]
            if not mount_trees:
                continue
            sunk, deepest, where = 0, 0.0, set()
            for o in by_group.get(piece_label, []):
                ev = o.evaluated_get(depsgraph)
                mesh = ev.to_mesh()
                for v in mesh.vertices:
                    co = o.matrix_world @ v.co
                    near = [t.find_nearest(co) for t in mount_trees]
                    near = [n for n in near if n[0] is not None]
                    if not near:
                        continue
                    loc, normal, _, dist = min(near, key=lambda n: n[3])
                    depth = -(co - loc).dot(normal)
                    if depth > SUNK:
                        # **Where the nearest point is an edge that juts into
                        # the cabin** (the Jenner's pillars under its window's
                        # upper corners, two walls meeting in a point toward
                        # the pilot), one of its faces alone says nothing: a
                        # vertex is behind the mount only when it is behind
                        # every face that near. (The seat's belts, 25 from the
                        # pillar's edge in the open cabin, read 3.7 sunk by the
                        # one wall the search happened to name.)
                        tied = [n for t in mount_trees for n in t.find_nearest_range(co, dist + 0.01)]
                        depth = min([depth] + [-(co - at).dot(no) for at, no, _, _ in tied])
                    if depth > SUNK:
                        sunk += 1
                        deepest = max(deepest, depth)
                        where.add(o.name.split(".")[0])
                ev.to_mesh_clear()
            if sunk:
                key = tuple(sorted((piece_label, mount_label)))
                n, parts = found.get(key, (0, set()))
                found[key] = (n + sunk, parts | {f"sunk {deepest:.1f} into {mount_label}"} | where)
    report = [{"a": a, "b": b, "crossing_triangles": n, "parts": sorted(parts)}
              for (a, b), (n, parts) in sorted(found.items(), key=lambda kv: -kv[1][0])]
    (out / "clearances.json").write_text(json.dumps(report, indent=1))
    print(f"cockpit: {len(report)} pairs cross" + (": " + "; ".join(f"{r['a']} x {r['b']} ({r['crossing_triangles']}: "
                                                               f"{', '.join(r['parts'])})"
                                                               for r in report) if report else ""))
    return report


SWEEPS = {
    # The runtime's reach (`cockpit_instruments.rs`): the stick leans 12 to
    # the side about the chassis's forward axis and 10 fore and aft about
    # its own; the throttle's lever turns from 5 less its reverse (-30) to 5
    # less its full (30) about its own.
    "STICK_grip": [((0, -1, 0), side, tilt) for side in (-12, 0, 12) for tilt in (-10, 0, 10)],
    "THROTTLE_lever": [(None, 0, a) for a in (-25, -10, 5, 20, 35)],
}


def sweeps(interior, out):
    """**The controls' room** (the owner, 2026-10-30: the Commando's stick
    had nearly no room to move): each mover turned through the runtime's
    reach (SWEEPS) about its pivot, and the nearest any of its vertices
    comes to anything outside its own piece. Writes `sweeps.json`."""
    from mathutils.bvhtree import BVHTree
    depsgraph = bpy.context.evaluated_depsgraph_get()

    def top(o):
        while o.parent is not None:
            o = o.parent
        return o

    report = {}
    for name, poses in SWEEPS.items():
        mover = bpy.data.objects.get(name)
        if mover is None:
            continue
        own = top(mover)
        mounts = set(own.get("on", []))
        moving = [o for o in mover.children_recursive if o.type in {"MESH", "CURVE"}]
        others = []
        for o in interior.all_objects:
            if o.type not in {"MESH", "CURVE"} or o.get("inner_glass") or top(o) is own:
                continue
            ev = o.evaluated_get(depsgraph)
            mesh = ev.to_mesh()
            bm = bmesh.new()
            bm.from_mesh(mesh)
            ev.to_mesh_clear()
            bm.transform(o.matrix_world)
            if bm.verts:
                others.append((group_of(o), BVHTree.FromBMesh(bm)))
            bm.free()
        points = []
        for o in moving:
            ev = o.evaluated_get(depsgraph)
            mesh = ev.to_mesh()
            points += [o.matrix_world @ v.co for v in mesh.vertices]
            ev.to_mesh_clear()
        pivot = mover.matrix_world.translation
        own_axis = (mover.matrix_world.to_3x3() @ Vector((1, 0, 0))).normalized()
        nearest = {False: (math.inf, None, None), True: (math.inf, None, None)}  # by: on its mount
        for side_axis, side, turn in poses:
            r = Matrix.Rotation(math.radians(turn), 3, own_axis)
            if side_axis is not None:
                r = Matrix.Rotation(math.radians(side), 3, Vector(side_axis)) @ r
            for p in points[::2]:
                q = pivot + r @ (p - pivot)
                for label, tree in others:
                    key = label in mounts
                    hit = tree.find_nearest(q, nearest[key][0])
                    if hit[0] is not None and hit[3] < nearest[key][0]:
                        nearest[key] = (hit[3], label, (side, turn))
        # The headline is the nearest piece it is not mounted on (its own
        # console's top is by design under it).
        free, mount = nearest[False], nearest[True]
        report[name] = {"nearest": round(free[0], 2), "piece": free[1], "at": free[2],
                        "mount": round(mount[0], 2), "mount_piece": mount[1]}
        print(f"cockpit: {name} sweeps to within {free[0]:.1f} of {free[1]} (at {free[2]}); "
              f"{mount[0]:.1f} of its mount {mount[1]}")
    (out / "sweeps.json").write_text(json.dumps(report, indent=1))
    return report


# ---------------------------------------------------------------- coverage

def sight(interior, eye, out):
    """**Every lit element in clear sight** (the owner, 2026-10-30, on the
    Timber Wolf's first pass: "several of the items placed so far are behind
    other items"; the design board's check, `board.py`): rays from the eye to
    each lit element's corners and middle (its vertices, 40 at most, drawn 8%
    toward their middle), through glass, and what stands in front where one
    does not, a piece's own parts hiding its far side counted apart. A lit
    element is a screen or a channel's face, by its channel. Those more than
    120 degrees off ahead are behind the seated pilot (seen turning round,
    in VR) and reported apart. Writes `sight.json`."""
    depsgraph = bpy.context.evaluated_depsgraph_get()
    scene = bpy.context.scene

    def top(o):
        while o.parent is not None:
            o = o.parent
        return o

    groups = {}
    for o in interior.all_objects:
        if o.type == "MESH" and (o.name.startswith("SCREEN_") or "instrument" in o):
            groups.setdefault(o.get("instrument", o.name), []).append(o)
    report, ahead, blocked, behind = {}, 0, [], 0
    for name, objs in sorted(groups.items()):
        pts = []
        for o in objs:
            ev = o.evaluated_get(depsgraph)
            pts += [o.matrix_world @ v.co for v in ev.to_mesh().vertices]
            ev.to_mesh_clear()
        if not pts:
            continue
        pts = pts[:: max(1, len(pts) // 40)]
        centre = sum(pts, Vector()) / len(pts)
        pts = [p.lerp(centre, 0.08) for p in pts] + [centre]
        mine = {o.name for o in objs}
        own = {o.name for o in top(objs[0]).children_recursive}
        clear, hidden, blockers = 0, 0, set()
        for p in pts:
            d, origin = p - eye, eye
            for _ in range(8):
                hit, loc, _, _, obj, _ = scene.ray_cast(depsgraph, origin, d.normalized(),
                                                        distance=(p - origin).length + 0.5)
                if not hit or obj.name in mine or (loc - eye).length >= d.length - 0.15:
                    clear += 1
                elif obj.get("inner_glass") or "glass" in obj.name.lower():
                    origin = loc + d.normalized() * 0.01
                    continue
                elif obj.name in own:
                    hidden += 1
                else:
                    blockers.add(group_of(obj))
                break
        rel = centre - eye
        az = math.degrees(math.atan2(rel.x, -rel.y))
        el = math.degrees(math.atan2(rel.z, math.hypot(rel.x, rel.y)))
        back = abs(az) > 120
        behind += back
        ahead += not back
        if blockers and not back:
            blocked.append(name)
        report[name] = {"clear": clear, "of": len(pts), "own": hidden, "blockers": sorted(blockers),
                        "azimuth": round(az, 1), "elevation": round(el, 1), "behind": back}
    (out / "sight.json").write_text(json.dumps(report, indent=1))
    print(f"cockpit: sight, {ahead} lit elements before the pilot, {len(blocked)} with another piece in front"
          + (f" ({', '.join(blocked)})" if blocked else "") + f"; {behind} behind the seat")


def coverage(eye, out, step=1.0):
    """Rays from the eye over the sphere, against what the pilot's view
    draws. See the module's head."""
    depsgraph = bpy.context.evaluated_depsgraph_get()
    scene = bpy.context.scene
    width, height = int(360 / step), int(180 / step)
    image = np.zeros((height, width, 4), dtype=np.float32)
    image[..., 3] = 1
    counts = {"interior": 0, "glass": 0, "escaped": 0, "outside": 0}
    # Rays that leave through the glass and then meet the interior: a wall
    # the window was not cut through, or a piece standing outside the glass.
    # They pass (the pilot sees the glass first) but are drawn orange.
    beyond = 0
    beyond_sample = []
    failures = []
    weight_total = weight_fail = 0.0
    for r in range(height):
        pitch = 90 - (r + 0.5) * step
        weight = math.cos(math.radians(pitch))
        for c in range(width):
            yaw = 180 - (c + 0.5) * step  # behind (left edge) .. the Mech's left .. ahead .. right
            y, p = math.radians(yaw), math.radians(pitch)
            d = Vector((math.sin(y) * math.cos(p), -math.cos(y) * math.cos(p), math.sin(p)))
            hit, loc, _, _, ob, _ = scene.ray_cast(depsgraph, eye, d)
            weight_total += weight
            if hit and ob.get("inner_glass"):
                kind, colour = "glass", (0.15, 0.35, 0.9)
                past, _, _, _, ob2, _ = scene.ray_cast(depsgraph, loc + d * 0.05, d)
                if past and not ob2.get("inner_glass") and (ob2.get("interior", False) or (
                        ob2.parent and ob2.parent.get("interior"))):
                    beyond += 1
                    beyond_sample.append((round(yaw), round(pitch), ob2.name))
                    colour = (1.0, 0.55, 0.0)
            elif hit and ob.get("interior", False) or (hit and ob.parent and ob.parent.get("interior")):
                kind = "interior"
                shade = max(0.25, 1 - (loc - eye).length / 250)
                colour = (0.55 * shade, 0.6 * shade, 0.5 * shade)
            else:
                kind = "outside" if hit else "escaped"
                colour = (1.0, 0.1, 0.05)
                weight_fail += weight
                failures.append((round(yaw), round(pitch), ob.name if hit else None))
            counts[kind] += 1
            image[height - 1 - r, c, :3] = colour
    img = bpy.data.images.new("coverage", width, height)
    img.pixels.foreach_set(image.ravel())
    img.filepath_raw = str(out / "coverage.png")
    img.file_format = "PNG"
    img.save()
    share = weight_fail / weight_total
    summary = {"step_degrees": step, "rays": counts, "glass_then_interior": beyond,
               "glass_then_interior_sample": beyond_sample[:60],
               "failing_solid_angle_share": round(share, 5),
               "failures_sample": failures[:60], "verdict": "pass" if not failures else "fail"}
    (out / "coverage.json").write_text(json.dumps(summary, indent=1))
    print(f"coverage: {counts}; {beyond} through the glass then the interior; {100 * share:.2f}% of the sphere "
          f"fails -> {summary['verdict'].upper()}")
    return summary


# ----------------------------------------------------------------- renders

def render_views(eye, out, samples):
    scene = bpy.context.scene
    kit.cycles(scene, samples)
    transforms = [v.identifier for v in type(scene.view_settings).bl_rna.properties["view_transform"].enum_items]
    scene.view_settings.view_transform = "AgX" if "AgX" in transforms else "Filmic"
    world = bpy.data.worlds.new("outside")
    world.use_nodes = True
    sky = world.node_tree.nodes.new("ShaderNodeTexSky")
    world.node_tree.links.new(sky.outputs[0], world.node_tree.nodes["Background"].inputs["Color"])
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.35
    scene.world = world
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.0
    sun.data.angle = math.radians(1)
    sun.rotation_euler = (math.radians(50), 0, math.radians(-35))
    scene.collection.objects.link(sun)
    ground = bpy.data.objects.new("ground", bpy.data.meshes.new("ground"))
    ground.data.from_pydata([(-20000, -20000, 0), (20000, -20000, 0), (20000, 20000, 0), (-20000, 20000, 0)], [],
                            [(0, 1, 2, 3)])
    earth = bpy.data.materials.new("ground")
    earth.use_nodes = True
    earth.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.09, 0.085, 0.06, 1)
    ground.data.materials.append(earth)
    scene.collection.objects.link(ground)
    camera = bpy.data.objects.new("eye camera", bpy.data.cameras.new("eye camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.data.sensor_fit = "HORIZONTAL"
    camera.data.angle = math.radians(90)
    camera.data.clip_start = 1.0
    camera.data.clip_end = 100000
    scene.render.resolution_x, scene.render.resolution_y = 1280, 800
    files = []
    for name, yaw, pitch in VIEWS:
        y, p = math.radians(yaw), math.radians(pitch)
        d = Vector((math.sin(y) * math.cos(p), -math.cos(y) * math.cos(p), math.sin(p)))
        camera.location = eye
        camera.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(out / f"{name}.png")
        bpy.ops.render.render(write_still=True)
        files.append(out / f"{name}.png")
        print("cockpit: rendered", name)
    # From outside, the head hidden: the tub in the Mech.
    camera.data.angle = math.radians(40)
    for name, direction in (("cutaway-left", (1, 0.35, 0.45)), ("cutaway-front", (0.35, -1, 0.7))):
        d = Vector(direction).normalized()
        camera.location = eye + d * 520
        camera.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(out / f"{name}.png")
        bpy.ops.render.render(write_still=True)
        files.append(out / f"{name}.png")
        print("cockpit: rendered", name)
    w, h = 1280, 800
    rows = (len(files) + 1) // 2
    sheet = np.zeros((h * rows, w * 2, 4), dtype=np.float32)
    for index, file in enumerate(files):
        img = bpy.data.images.load(str(file))
        src = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)
        col, row = index % 2, index // 2
        sheet[(rows - 1 - row) * h:(rows - row) * h, col * w:(col + 1) * w] = src
    image = bpy.data.images.new("sheet", w * 2, h * rows)
    image.pixels.foreach_set(sheet.ravel())
    image.filepath_raw = str(out / "sheet.png")
    image.file_format = "PNG"
    image.save()


# -------------------------------------------------------------------- main

def main():
    chassis, layout, out, no_render, samples, step = options()
    out.mkdir(parents=True, exist_ok=True)
    parts = json.loads((chassis / "parts.json").read_text())
    # **The pilot raised** (`eye_raise`, archive units up; the Timber Wolf's
    # 50, the owner, 2026-10-30: a level view out under its high canopy):
    # the cockpit is fitted about the eye that far over the archive's, and
    # the package says so, for the camera to stand there.
    raise_ = layout.get("eye_raise", 0.0)
    x, y, z = parts["eye"]["position"]
    # **The eye placed** (`eye_offset`, archive units in the archive's axes:
    # to the Mech's left, up, ahead; the owner, 2026-11-22): where a remade
    # head leaves the archive's eye outside it or far from its glass (the
    # Panther's a unit ahead of its visor, the Atlas's in its dome's crown
    # over the skull's eyes), the cockpit is fitted about the eye that far
    # from the archive's, and the package says so. One or the other: a
    # layout naming both is refused.
    offset = layout.get("eye_offset")
    if offset is None:
        eye = archive_to_blender([x, y + raise_, z])
    elif "eye_raise" in layout or len(offset) != 3 or max(abs(c) for c in offset) > 150:
        raise SystemExit("cockpit: `eye_offset` is three distances of at most 150 (left, up, ahead), without `eye_raise`")
    else:
        eye = archive_to_blender([x + offset[0], y + offset[1], z + offset[2]])
    bpy.ops.wm.open_mainfile(filepath=str(chassis / layout["model"]))
    bpy.context.scene["cockpit_eye_raise"] = raise_
    if offset is not None:
        bpy.context.scene["cockpit_eye_offset"] = [float(c) for c in offset]
    # **The target stays on the HUD** (`target_on_hud`; the Jenner's, the
    # owner, 2026-11-23): the layout's target display stands aside from the
    # view ahead, and the package says so, for the runtime to leave the
    # target's panel on the HUD and give that display the mission's pages.
    if layout.get("target_on_hud"):
        bpy.context.scene["cockpit_target_on_hud"] = True
    # **The weapons table at the HUD's bottom left** (`weapons_low_left`; the
    # Atlas's, the owner, 2026-11-24): the layout's displays stand in the
    # view's top right, where the Active mode draws the HUD's weapons table,
    # and the package says so, for the runtime to draw it at the bottom left.
    if layout.get("weapons_low_left"):
        bpy.context.scene["cockpit_weapons_low_left"] = True
    # **The radio's readout dimmed** (`comms_level`, more than 0 and at most
    # 1; the Centurion's, hung overhead under the HUD's weapons table, the
    # owner, 2026-12-04: "dim the display of the radio a bit"): the package
    # says so, for the runtime to draw that screen at the level.
    if "comms_level" in layout:
        level = float(layout["comms_level"])
        if not 0.0 < level <= 1.0:
            raise SystemExit("cockpit: `comms_level` is more than 0 and at most 1")
        bpy.context.scene["cockpit_comms_level"] = level
    # **Parts of the own Mech hidden from the seat** (`hidden_from_seat`; the
    # Kit Fox's hip housings, the owner, 2026-12-01): parts on the legs that
    # the torso's twist carries through the cabin, and the package says so,
    # for the runtime to leave them out of the cockpit's view.
    if layout.get("hidden_from_seat"):
        bpy.context.scene["cockpit_hidden_from_seat"] = json.dumps(list(layout["hidden_from_seat"]))
    # **Which display a Clan cockpit's dash screens are** (`display`; the Kit
    # Fox's `"brow"`): the package says so, for the runtime's pages.
    if layout.get("display"):
        bpy.context.scene["cockpit_display"] = str(layout["display"])
    # **The displays over the window** (`overhead`, a design of the kit's
    # `clan overhead`; the Warhawk's `"keystone"`), for the runtime's pages.
    if layout.get("overhead"):
        assert layout["overhead"] in kit.OVERHEAD, layout["overhead"]
        bpy.context.scene["cockpit_overhead"] = str(layout["overhead"])
    # **Faces of no area left out of the bake** (`drop_no_area`; the
    # Panther's): only where the layout names it, so the others bake as they
    # did.
    if layout.get("drop_no_area"):
        bpy.context.scene["cockpit_drop_no_area"] = True
    # **The cockpit's family** (`style`): the bake writes it where it is
    # named, so a layout naming none bakes as it did.
    if layout.get("style"):
        bpy.context.scene["cockpit_style"] = layout["style"]
    for lc in bpy.context.view_layer.layer_collection.children:
        lc.exclude = lc.name != "low"
    bpy.context.view_layer.update()
    low = bpy.data.collections["low"]
    head = next(o for o in low.objects if o.type == "MESH" and o.name.endswith(layout["head"]))
    glass = next(o for o in low.objects if o.type == "MESH" and o.name.endswith(layout["glass"]))
    fit = layout["fit"]
    shown = exposed_faces(glass, head, eye, fit.get("lip"), fit.get("over_hull", False))
    # **The hull behind the glass** (`fit.clear_behind_glass`, archive units; the Warhawk's, 2026-12-22): its pane
    # leans out from 45 ahead of the eye at its foot to 160 at its top, past any cabin's front, and Meshy's surface
    # 3.5 behind it, whole, stood across the pilot's view. The export's cut takes what lies that near it, along it.
    behind = {}
    if fit.get("clear_behind_glass"):
        glass.data.calc_loop_triangles()
        # Along it: within 42 degrees. At 45 (0.707) it took the roof's underside with it, two triangles meeting the
        # pane's top edge at 0.707 and 0.715, and the pilot looked through the hole at the inside of the roof's top,
        # a dark wedge under the ceiling (the owner, 2026-12-22: "an odd polygon"). What follows the pane starts at 0.747.
        behind = {"behind_glass": {"within": float(fit["clear_behind_glass"]), "agree": round(math.cos(math.radians(42)), 4), "glass": [
            [list(glass.matrix_world @ glass.data.vertices[i].co) for i in t.vertices] for t in glass.data.loop_triangles]}}
    if "pane" in fit:
        # The window the whole of one pane (`whole_pane`), whatever of it
        # the head stands beyond, as the eye sees it (`pane_window`).
        if "room" not in fit:
            raise SystemExit("cockpit: `fit.pane` is a room's (`fit.room`)")
        own_glass = glass   # the Mech's own, set aside from the pilot's view below
        pane = fit["pane"] if isinstance(fit["pane"], dict) else {"side": fit["pane"]}
        glass, shown = pane_window(glass, whole_pane(glass, pane["side"], x), eye, pane)
    else:
        own_glass = glass
    if fit.get("symmetric"):
        # The window from one half of the glass and its mirror image about
        # the eye's plane (`exposed_glass`).
        global _mirror
        _mirror = (eye.x, {"left": 1.0, "right": -1.0}[fit["symmetric"]])
    if "trim_behind" in fit:
        global _trim
        _trim = eye.y + fit["trim_behind"]
    if fit.get("clean_window"):
        # The window one smooth outline (`clean_window`): the exposed glass's
        # own, symmetric and trimmed as asked, which its sheet then is.
        if "room" not in fit or "pane" in fit:
            raise SystemExit("cockpit: `fit.clean_window` is a room's (`fit.room`), without `fit.pane`")
        glass, shown = clean_window(glass, shown, eye, fit["clean_window"])
        _mirror = _trim = None
    enclosed = "room" in fit or "vault" in fit
    if enclosed:
        # An enclosed head: the frame follows the visor's rim, the walls are
        # the cabin's (`room`).
        rim, length = rim_loop(glass, shown, samples=fit.get("sill_samples", 96), smoothing=fit.get("smoothing", 3))
        print(f"cockpit: eye {tuple(round(c, 1) for c in eye)}; {len(shown)} of {len(glass.data.polygons)} glass "
              f"faces exposed; the visor's rim {length:.0f} long, z from the eye "
              f"{min(p.z for p in rim) - eye.z:.0f}..{max(p.z for p in rim) - eye.z:.0f}")
        print("cockpit: the rim, (x, y, z) from the eye:",
              " ".join(f"({q.x:.0f},{q.y:.0f},{q.z:.0f})" for q in (p - eye for p in rim[::4])))
    else:
        loop, length = sill_loop(glass, shown, samples=fit.get("sill_samples", 96),
                                 smoothing=fit.get("smoothing", 8))
        print(f"cockpit: eye {tuple(round(c, 1) for c in eye)}; {len(shown)} of {len(glass.data.polygons)} glass "
              f"faces exposed; the sill {length:.0f} long, z {min(p.z for p in loop):.0f}..{max(p.z for p in loop):.0f}")
        left = sorted((p - eye for p in loop if p.x > 0), key=lambda q: q.y)
        print("cockpit: the sill on the left, (y, x, z) from the eye:",
              " ".join(f"({q.y:.0f},{q.x:.0f},{q.z:.0f})" for q in left[::3]))

    interior = bpy.data.collections.new("interior")
    bpy.context.scene.collection.children.link(interior)
    kit._group = interior
    coaming = fit.get("coaming", {"width": 9, "thick": 3, "inset": 2.5})
    walled = False
    if "vault" in fit:
        # A cabin under its own glass: the glass at its place, the walls
        # from its sill, the frame round it; the cabin for the export's cut.
        print("cockpit: the glass's own rim:", roughness(rim))
        rim = clean_rim(rim, eye, glass, shown, fit["vault"].get("smoothing", 20))
        print("cockpit: the clean rim:", roughness(rim))
        _, floor_at, loop, cabin = vault(fit["vault"], eye, glass, shown, rim)
        walled = True   # its own inner glass, cut to the rim
        (out / "cabin.json").write_text(json.dumps({"head": layout["head"], **cabin, **behind}))
        global _to_the_glass
        _to_the_glass = window_cutter(glass, shown, eye, 0.98, 3.0)
        if coaming["width"] > 0:
            frame = frame_along("coaming", rim, eye, coaming["width"], coaming["thick"], coaming["inset"],
                                coaming.get("mat", "hull"), closed=True)
            if "light" in coaming:
                frame_light(rim, eye, coaming, coaming["light"]).parent = frame   # the frame's own, not a crossing
        for spec in fit.get("wall_lights", []):
            wall_light(spec, eye)
    elif enclosed:
        _, floor_at, loop = room(fit["room"], eye, glass, shown)
        (out / "cabin.json").write_text(json.dumps({"head": layout["head"], **_cabin["cut"], **behind}))
        _to_the_glass = window_cutter(glass, shown, eye, 0.98, 3.0)
        print("cockpit: the walls' tops, (x, y, z) from the eye:",
              " ".join(f"({q.x:.0f},{q.y:.0f},{q.z:.0f})" for q in (p - eye for p in loop[::3])))
        walled = fit["room"].get("glass_in_walls", False)
        if walled:
            # The glass laid into the walls, the coaming round the opening
            # it fills, the struts up its bends.
            rim = [into_walls(p, eye, 0.0) for p in rim]
            glass_in_walls(glass, shown, eye, fit["room"].get("glass_cuts", 3),
                           fit["room"].get("glass_creases", False))
            if "struts" in fit:
                struts(eye, fit["struts"])
            if coaming.get("outside"):
                rim = coaming_outside(rim, eye, coaming["width"])
        if coaming["width"] > 0:
            frame_along("coaming", rim, eye, coaming["width"], coaming["thick"], coaming["inset"], "hull",
                        closed=True)
    else:
        _, floor_at = tub(loop, eye, fit["floor"], fit.get("overlap", 2.0), fit.get("tub_mat", "panel"), glass)
        frame_along("coaming", loop, eye, coaming["width"], coaming["thick"], coaming["inset"], "hull", closed=True)
    for plane in fit.get("bows", []):
        chain = bow(glass, shown, eye + Vector(plane["at"]), plane["normal"], eye)
        if len(chain) > 2:
            # End it on the coaming each side: the sill's point nearest the
            # plane on each side, so a bow never stops in the air.
            no = Vector(plane["normal"]).normalized()
            at = eye + Vector(plane["at"])
            ends = []
            for sign in (1, -1):
                side = [q for q in (rim if enclosed else loop) if (q.x - eye.x) * sign > 0]
                ends.append(min(side, key=lambda q: abs((q - at).dot(no))))
            chain = sorted(chain, key=lambda q: q.x)
            chain = [ends[1]] + [q for q in chain if q.z > ends[1].z + 4 or q.x > ends[1].x + 4] + [ends[0]]
            chain = [q for i, q in enumerate(chain) if i in (0, len(chain) - 1) or ends[1].x + 2 < q.x < ends[0].x - 2]
            made = frame_along("bow", chain, eye, plane.get("width", 7), plane.get("thick", 4), plane.get("inset", 2.5),
                               "hull")
            if plane.get("mirror"):
                # One half kept and mirrored across the Mech's centre (the
                # owner's: the left half ended short of the coaming).
                mirror = made.modifiers.new("mirror", "MIRROR")
                mirror.use_axis = (True, False, False)
                mirror.use_bisect_axis = (True, False, False)
                mirror.use_bisect_flip_axis = (plane["mirror"] == "right", False, False)
                mirror.use_mirror_merge = True
            crown = max(chain, key=lambda q: q.z) - eye
            print(f"cockpit: a bow at y {plane['at'][1]}, its crown at ({crown.x:.0f}, {crown.y:.0f}, {crown.z:.0f}) "
                  f"from the eye")
    if not (enclosed and walled):
        inner_glass(glass, shown, eye)
    builders = {name: builder for name, builder in kit.PIECES}
    labels = {}
    covers = []  # the wall pieces' bounds: the frames stop behind them
    for entry in layout["pieces"]:
        mount = place(entry, eye, builders, loop)
        name = entry.get("name", entry.get("piece", "box"))
        labels[name] = labels.get(name, 0) + 1
        mount["label"] = name if labels[name] == 1 else f"{name} #{labels[name]}"
        if "wall" in entry:
            by_rule = fit.get("structure", {}).get("covers") == "by rule" and "adjust" in entry
            if by_rule or "covers_adjust" in entry:
                # Where the rule put it (the owner's hand edits of the frames
                # were made round the pieces before he moved them), or where
                # an earlier hand had (`covers_adjust`, the adjustment the
                # piece had when he edited the frames round it).
                moved = mount.matrix_world.copy()
                rule = Matrix([mount["rule"][k:k + 4] for k in range(0, 16, 4)])
                mount.matrix_world = rule if by_rule else adjusted(rule, entry["covers_adjust"])
                bpy.context.view_layer.update()
                covers.append(bounds_of(mount, margin=1.0))
                mount.matrix_world = moved
                bpy.context.view_layer.update()
            else:
                covers.append(bounds_of(mount, margin=1.0))
    if "structure" in fit:
        structure(loop, eye, floor_at, fit.get("overlap", 2.0), fit["structure"], covers)
    if "edits" in layout:
        bpy.context.view_layer.update()
        hand_edits(interior, eye, layout["edits"])

    # What the pilot's view draws: the Mech less its head and glass.
    set_aside = bpy.data.collections.new("not drawn from the cockpit")
    bpy.context.scene.collection.children.link(set_aside)
    # `not_drawn` names parts the package leaves out too (the Timber Wolf's
    # insignia cards hang off its head's node and draw nothing, `drawn`
    # false in its `remake.json`; here they would float in the glances).
    unseen = [o for o in low.objects if o.type == "MESH" and any(o.name.endswith(n) for n in fit.get("not_drawn", []))]
    for o in (head, own_glass, *unseen):
        low.objects.unlink(o)
        set_aside.objects.link(o)
    for lc in bpy.context.view_layer.layer_collection.children:
        if lc.collection is set_aside:
            lc.exclude = True
    bpy.context.view_layer.update()
    triangles = 0
    depsgraph = bpy.context.evaluated_depsgraph_get()
    for o in interior.all_objects:
        if o.type in {"MESH", "CURVE"}:
            ev = o.evaluated_get(depsgraph)
            mesh = ev.to_mesh()
            triangles += sum(len(p.vertices) - 2 for p in mesh.polygons)
            ev.to_mesh_clear()
    print(f"cockpit: {len(interior.all_objects)} objects, {triangles} triangles (the review's, before any bake)")
    heaviest = []
    for mount in [o for o in interior.objects if o.parent is None]:
        count = 0
        for o in [mount] + list(mount.children_recursive):
            if o.type in {"MESH", "CURVE"}:
                ev = o.evaluated_get(depsgraph)
                mesh = ev.to_mesh()
                count += sum(len(p.vertices) - 2 for p in mesh.polygons)
                ev.to_mesh_clear()
        heaviest.append((count, mount.name))
    by_name = {}
    for count, name in heaviest:
        key = name.split(".")[0]
        by_name[key] = by_name.get(key, 0) + count
    print("cockpit: triangles by piece:", ", ".join(f"{name} {count}" for name, count in
                                                 sorted(by_name.items(), key=lambda kv: -kv[1])[:12]))
    clearances(interior, out)
    sweeps(interior, out)
    sight(interior, eye, out)
    # The pilot's eye, to look from while editing the saved file: the game's
    # view, 90 degrees across at 16:10, looking ahead.
    camera = bpy.data.objects.new("EYE camera", bpy.data.cameras.new("EYE camera"))
    bpy.context.scene.collection.objects.link(camera)
    camera.data.sensor_fit = "HORIZONTAL"
    camera.data.angle = math.radians(90)
    camera.data.clip_start = 1.0
    camera.data.clip_end = 100000
    camera.location = eye
    camera.rotation_euler = Vector((0, -1, 0)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.camera = camera
    bpy.context.scene.render.resolution_x, bpy.context.scene.render.resolution_y = 1280, 800
    # The layout's own lights (the footwell's), for the bake to write into the
    # package: each placed as a piece is, about the eye in the Mech's frame.
    bpy.context.scene["cockpit_lights"] = json.dumps(layout.get("lights", []))
    bpy.ops.wm.save_as_mainfile(filepath=str(out / "cockpit.blend"))
    summary = coverage(eye, out, step)
    summary["triangles"] = triangles
    (out / "coverage.json").write_text(json.dumps(summary, indent=1))
    if not no_render:
        render_views(eye, out, samples)
    print(f"cockpit: done to {out}")


if __name__ == "__main__":
    main()
