"""A remake's gates: the faults the owner caught by eye on the Kit Fox, measured.

    blender -b --python-exit-code 1 <file.blend> --python gates.py -- <gate> [arguments] [--json <file>]

Each gate prints `GATE <name>: PASS|FAIL|LOOK: <what it measured>`, after a
FAIL or a LOOK a `GATE <name>: FIX: <what mends it>`, and at the end
`GATES: <n> failed, <k> to look at, of <m>`. A LOOK is a finding for the
owner's eye that fails no run (a neck may be the model's own). The run exits
1 when any failed (run Blender with `--python-exit-code 1`, or
it exits 0 over a traceback). `--json` writes the same as a list.

The Kit Fox (2026-11-30 and 12-01) was the first chassis taken through the
pipeline with an agent between the owner's gates. He stepped in a dozen
times; these are the times a measurement would have done, each with the
artifact it failed on then and passes on now (`tools/remake/README.md`,
*Gates and standing rules*, has the list and the rules that are not
measurements). A new fault class a later chassis turns up belongs here too.

On an image model, before the Blender pass (no .blend: the gate reads the
model into an empty scene, `blender -b --factory-startup --python gates.py
-- boxes ...`):

    boxes <model.glb> <parts.json> <votes-split.json | piece-map.json> [--over 100] [--look 80] [--body-look 40]
        **No piece carries a form the archive puts elsewhere.** The model
        placed as the fit places it (the original's height, the boxes
        centred, the feet down), each piece's box against the box of the
        archive parts it stands for: the fit's votes on Meshy's split (each
        part's winners), or a piece map on a regrouped model (a piece's
        name, its parts); a piece of glass alone is left out. What is
        measured is how much further it reaches past that box on one side
        than on the opposite: a piece grown all round is a fuller form (the
        Kit Fox's hip housings, 108 ahead and 116 behind, passed and
        flown), one reaching one way carries something. A FAIL over
        `--over`, a LOOK over `--look`. The Crab's body reached 139 further
        below than above (the owner: "a pair of lasers appended to the
        underside of the centre torso", 2026-12-01: its far arm's claw, which
        the original's side views show below the body); the Kit Fox's raw
        split fails on its left arm carrying the right's barrel (160 ahead)
        and a piece the votes gave the right hip housing and the glass
        (267). The Kit Fox's `regrouped17` passes, at most 77 (the right
        arm, behind). **The body has its own look**, `--body-look` (40; the
        body is the piece standing for the eye's part): the lobe the Crab's
        chin cut left reached 46 below (`regrouped9`, a sawtooth over the hip
        block the owner saw on his board), under the arms' look of 80, and
        the Kit Fox's sound body reaches 29. `regrouped9` is a LOOK there,
        `regrouped13` (the lobe cut) passes at 16.

    surface <model.glb> <parts.json> <votes-split.json | piece-map.json> [--over-pair 8] [--over-median 6]
            [--radius 6] [--sample 40000]
        **No piece is scuffed** (a LOOK, not a FAIL). Each piece's wavy
        share: of a sample of its faces by area, those whose normal stands 3
        to 20 degrees off the mean normal within `--radius` archive units (a
        machined surface is flat under 3 or creased over 20; a dented, lumpy
        one between). A LOOK where a piece of 3% of the model's area or more
        reads `--over-median` points over the large pieces' median and, where
        it has an opposite side's piece (its parts' twins, as `pairs` finds
        them), `--over-pair` over that too. The owner, of the Crab's raw right
        arm (2026-12-01): "looking a bit scuffed": 39.5% against its left
        arm's 25.6% and the median's 30.8%, twins within 3 of each other; a
        LOOK, the only one. The
        Crab's `regrouped13` (its arm kept, the crooked barrel replaced: 35.5)
        and the Kit Fox's split and `regrouped17` pass (at most 6.0 over an
        opposite, 2.3 over a median).

On a fitted or painted chassis (`fitted.blend`, `painted.blend`: every part
an object under its archive name, archive units, x the Mech's left, -y
ahead, z up):

    pairs <parts.json> [--control-copy <from> <to>] [--accept-pairs <pairs.json>]
        **The two sides differ as the archive's do.** For every left and
        right pair of parts, each axis's size ratio: where the archive's
        pair differs by a fifth or more the remade must differ the same way
        by at least half as much (the Kit Fox's left arm is a short pod, 0.59
        of the right arm's barrel; Meshy gave both the barrel, since the
        concept's left view shows the far arm's past the near pod), and
        where the archive's are twins the remade must be within 15%.
        `--control-copy` gives one object the other's mesh first: the fault
        made on purpose, to see the gate fail.

    muzzles <parts.json> [--bore <part>:<x>:<z>:<radius>[:..] ...] [--drawn <remake.json>]
            [--drawn-muzzle <authored key>=<x>,<y>,<z> ...] [--limit 185] [--look 80] [--off 10]
        **Each shot leaves from its drawn bore.** Each `--bore` (the
        chain's own `low_bores.py` entries, x and z in the fitted frame):
        its mouth, the front of the drawn game mesh within the bore's rim
        (the radius and a ring of 0.6 of it, 6 at least, round the axis),
        against the fire origin whose shot rides that part (the nearest,
        where several do). A FAIL over `--limit` (the client refuses a
        drawn muzzle further off, ADR 0043); else a FAIL over `--off` (the
        owner's 10) unless a drawn muzzle is given for that origin, from a
        package (`--drawn`) or as `export.py` takes it, within `--off` of
        the mouth. The FIX names the export's flag. The owner, flying the
        Crab (`crab1-f4d058a2`, 2026-12-01): "Remade crab will need to have
        muzzle positions adjusted": its claw's mouth 43.9 behind its origin,
        the tube's lip 46.1, the nose's 21.3, and the first version of this
        gate, the nearest drawn point to each arm's origin, passed them (41).
        An arm's origin with no bore given keeps that first measure: the
        nearest point of the arm's drawn mesh (its high mesh where the file
        has one), a FAIL over `--limit`, a LOOK over `--look`. Only the
        arms there: the archive gives every location an origin, and the Kit
        Fox's legs' stand 123 from anything drawn, passed and flown. The
        Crab's claw arm, drawn short by Meshy, stood 284 off
        (`fit-preview3`); lengthened 244 at its block (`regrouped8`), 42.
        The Kit Fox's final reads 71 and 74.

    necks <parts.json> [--off 2] [--cell <height / 140>] [--body 0.04] [--part <name> ...]
        **No part hangs by a thread** (a LOOK, not a FAIL). Each part made
        of cells (`--cell` units, the Kit Fox's 5.9) and `--off` cells taken
        off every face: a part that falls into two or more bodies, each
        `--body` of it or more, is joined by a neck thinner than twice what
        was taken (24 on the Kit Fox). A barrel or a toe's tip only
        vanishes, and is no fault. **It is a partial instrument**: on the
        Kit Fox it finds the left wrist before its plug and not after, and
        each foot's heel (the model's own, never faulted); it misses the
        right wrist, whose knuckle was thicker, and deeper cuts (`--off` 3
        and 4) find other necks and lose these. The Kit Fox's
        arms were a weapon housing and a wrist block joined by a knuckle 23
        by 31 (the owner: "very little material holding the wrists ... a
        noticable big gap"). The mend is his: a tapered, rounded plug about
        58% of the housing's end, fused by a boolean union (*A thin neck
        between two bodies*). The first version, a part's slices along its
        length by their boxes, failed the barrel and the toes and passed the
        wrists.

    cabin-sweep <parts.json> <layout.json> [--twist 120]
        **Nothing of the Mech passes through the cabin.** The cabin is the
        layout's room about its eye. A part under the torso's node stands
        still against it and must stand outside it; every other part turns
        under it with the torso's twist, about the torso node's upright, and
        must stay outside through `--twist` degrees each way, or be named in
        the layout's `hidden_from_seat`. The Kit Fox's hip housings ride the
        legs 9 under the eye and enter the cabin from 25 degrees (the owner:
        "partially visible inside of the cockpit while looking to the sides
        and turning").

On a fitted chassis with its rig (`fit_parts.py`'s `fitted.blend`: the parts
under `node_<key>` empties, one an archive node):

    walk <walk-ticks.txt> [<run-ticks.txt> ...] [--reach 55] [--on-disc 3] [--seat 8] [--look 16] [--every 1]
         [--accept <joints.json>] [--write-accept <joints.json>] [--pending <joints.json>]
        **Every joint turns on its round form, and stays seated through the
        archive's walk.** The file is the archive's own walk, a `TRACK`
        line a channel and a `TICK` line a tick (`imports/remake/
        review-scripts/meshy-replay/walk_ticks.py` writes it from the
        client's animation code). For each animated node that carries a
        part:

        *Its round form.* The fit's own detector (`fit_parts.round_joint`:
        seen along the hinge's axis a disc puts many vertices at a few
        radii) looks within `--reach` of the hinge in the part and in the
        part it rests against, their high-detail meshes where the file has
        them. Where it finds one the joint is a socket, and the hinge must
        stand within `--on-disc` of its centre: **a failure** otherwise.
        The Kit Fox's knees had Meshy's knee piece joined to the thigh and
        the hinge 37 off the disc, and the shins left the knees (the owner:
        "that circular section at the knees is the pivot point"). A hinge
        already moved to the fit's cap toward a disc further off is a LOOK:
        past the cap is the owner's call.

        *Its seat.* The part's points within `--seat` of the part it rests
        against, at rest (the part its channel does not move that it
        touches most), measured from that part's surface again at every
        tick: the seat's ninth decile at the worst tick. A socket on its
        hinge slides in place (the Kit Fox's knees 8); off it, it swings
        out (84 with the knee piece on the thigh, 40 with the hinge off).
        For a joint with no round form this is all there is to go by, and
        it is a LOOK over `--look`, never a failure: a toe under a foot or
        a housing beside a body slides, and reads 15 to 53 on the Kit Fox
        as the owner passed it. The first version failed on this number
        alone, past a threshold of 36 that only that chassis set.

        *What the owner has passed.* The detector takes any round form
        within its reach, and some joints he passes off theirs (the Kit
        Fox's upper legs turn about their top blocks, their discs 64 off;
        its hip housings and toes stand 55 and 30 from a round form).
        `--write-accept` writes every joint that does not pass, with its
        readings; once he has passed the posed model each is given its why
        there, and `--accept` then passes a joint at those readings or
        better and fails one that has got worse.

        *What is put to him and not yet passed.* `--pending` (the same
        form, in the chassis's folder, never `accepted/`) makes such a joint
        a LOOK at those readings or better, a FAIL if worse: the chain then
        runs on to the camouflage sheets his posed gate judges it on. The
        Crab's hips, rear toes and torso (2026-12-01) were the owner's at a
        gate he sees the finish at, and the chain stopped short of it.

On a cockpit layout's `cockpit.blend` (`cockpit_layout.py`'s):

    window-trim [--step 0.25]
        **No glass shows past the trim.** Every direction from the eye is
        cast and named by what it meets first; the glass reached from the
        window's middle without crossing the trim or a wall is the window,
        and any other glass is an island past the trim. The Kit Fox's rim,
        smooth already from `clean_window`, was smoothed six times more and
        cut 1.5 degrees inside each rear tip, leaving half a degree of glass
        beyond it (the owner: the cut-out "isn't fully concealed by the
        trim"). `fit.smoothing` 0 lays the trim on the outline.

    window-fold [--limit 1]
        **The window's glass does not fold.** Each face of the inner glass
        turned from the eye that the eye meets first (a ray to its centre
        meets it there), sized as seen: its area over its distance squared,
        in square degrees. A FAIL over `--limit`, a LOOK above none. The
        clean window is a fan from its middle to its outline, and
        `flat_front`'s ease back over `flat_blend` crossed neighbouring
        outline points at the corners and flipped each sector (the owner,
        at the Centurion's seat gate, 2026-12-04: "a little bit of material
        sticking out from each of the four corners"): its rounds 1, 3, 5 and
        8 fail (60 to 80 faces in diagonals from the window's middle to its
        corners, 10.8 to 17.4 square degrees), round 9 on (36/16) passes.
        Every flown cockpit passes but the Kit Fox's, a LOOK of 4 faces at
        the window's foot (0.15 square degrees); the Catapult's 20 turned
        away are all behind something nearer.

    hud-clear [<layout.json>]
        **The HUD draws over no display.** Rays through the Enhanced HUD's
        compass strip, heading box and speed and heat boxes in the level
        view (16:9, 60 degrees high; their places measured off a still of
        the client, `HUD` below: measured, not derived from its code) must
        meet no screen, display glass or housing first. The Timber Wolf's
        band lifted over the Kit Fox's window stood under all four. With the
        layout, the weapons table's corner too, where the layout does not
        move it (`weapons_low_left`): the Warhawk's first overhead displays
        reached under it.

    mounts <layout.json> [--margin 3]
        **A piece built about the eye does not run past what it stands
        on.** For each of the layout's pieces at the eye's own place with
        mounts (`on`) built the same way, its reach to each side in azimuth
        against its widest mount's. The Timber Wolf's key rail runs to 50
        degrees as the shelf its band's wings stand on; on the Kit Fox's
        blade (35) with no wings it stood out 15 each side (the owner: "trim
        those edges out to either side").

Not here yet, and still the owner's eye or a script on the share
(`imports/remake/review-scripts/meshy-replay/`): a muzzle's cavity
(`probe_front.py`), and the glass, which he paints. The Crab (2026-12-01)
added `boxes` and `muzzles`, and `walk --pending`.
"""
import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

RESULTS = []


def report(gate, ok, what, fix="", look=False):
    """A gate's finding. `look`: one that does not pass is for the owner's eye (LOOK), and fails no run."""
    word = "PASS" if ok else "LOOK" if look else "FAIL"
    print(f"GATE {gate}: {word}: {what}")
    if not ok and fix:
        print(f"GATE {gate}: FIX: {fix}")
    RESULTS.append({"gate": gate, "result": word, "what": what, "fix": "" if ok else fix})


def take(args, flag, default=None, count=1):
    """An option's value(s), removed from `args`."""
    if flag not in args:
        return default
    at = args.index(flag)
    values = args[at + 1:at + 1 + count]
    del args[at:at + 1 + count]
    return values[0] if count == 1 else values


def points(o):
    return [o.matrix_world @ v.co for v in o.data.vertices]


def box(pts):
    return ([min(p[i] for p in pts) for i in range(3)], [max(p[i] for p in pts) for i in range(3)])


def fit_box(report_json):
    """The archive box a generated model is aligned on, as `fit_parts.py`'s step 1: `fit_bounds` where
    `fit_bounds.py` wrote one (the Centurion's whip left out), else `bounds`."""
    return report_json.get("fit_bounds") or report_json["bounds"]


def from_archive(p):
    """An archive point (x left, y up, z ahead) in the blend's axes."""
    return Vector((p[0], -p[2], p[1]))


AXES = ("across", "along", "up")   # the blend's x, y, z, as a part's sizes are named


def archive_size(part):
    lo, hi = part["bounds"]["min"], part["bounds"]["max"]
    return [hi[0] - lo[0], hi[2] - lo[2], hi[1] - lo[1]]


def drawn(parts):
    """The archive's parts that are objects here, by name."""
    return {p["name"]: p for p in parts["parts"] if p["name"] in bpy.data.objects
            and bpy.data.objects[p["name"]].type == "MESH" and len(bpy.data.objects[p["name"]].data.vertices) > 8}


# ---------------------------------------------------------------- the chassis

def gate_pairs(args):
    parts = json.loads(Path(args[0]).read_text())
    control = take(args, "--control-copy", count=2)
    # A pair the owner passed with its reading (the Centurion's hand, 2026-12-03): a fault on that axis passes while
    # the remade ratio is no further from the archive's than the one he passed (0.02 in the log for the reduction's
    # noise); further, it fails as before. `{"<left>/<right>": {"axis": "along", "made": 0.95, "why": ".."}}`.
    accept_pairs = take(args, "--accept-pairs")
    passed = json.loads(Path(accept_pairs).read_text(encoding="utf-8")) if accept_pairs else {}
    if control:
        bpy.data.objects[control[1]].data = bpy.data.objects[control[0]].data.copy()
        print(f"gates: CONTROL: {control[1]} given {control[0]}'s mesh")
    here = drawn(parts)
    pairs = []
    for name, part in here.items():
        if part.get("side_by_position") != "left":
            continue
        twins = [n for n in here if len(n) == len(name) and here[n].get("side_by_position") == "right"
                 and sum(a != b for a, b in zip(n, name)) == 1
                 and all(a == b or (a, b) == ("L", "R") for a, b in zip(name, n))]
        if len(twins) == 1:
            pairs.append((name, twins[0]))
    if not pairs:
        report("pairs", False, "no left and right pair of parts found", "check the parts' names against parts.json")
    for left, right in pairs:
        lo, hi = box(points(bpy.data.objects[left]))
        made_left = [hi[i] - lo[i] for i in range(3)]
        lo, hi = box(points(bpy.data.objects[right]))
        made_right = [hi[i] - lo[i] for i in range(3)]
        wanted_left, wanted_right = archive_size(here[left]), archive_size(here[right])
        faults, said, kept = [], [], []
        his = passed.get(f"{left}/{right}", {})
        for i, axis in enumerate(AXES):
            if min(wanted_left[i], wanted_right[i], made_left[i], made_right[i]) <= 0:
                continue
            want, made = math.log(wanted_left[i] / wanted_right[i]), math.log(made_left[i] / made_right[i])
            said.append(f"{axis} {math.exp(want):.2f} against {math.exp(made):.2f}")
            if abs(want) >= math.log(1.2):
                if made * want <= 0 or abs(made) < 0.5 * abs(want):
                    fault = (f"{axis}: the archive's left is {math.exp(want):.2f} of its right, the remade "
                             f"{math.exp(made):.2f}")
                    if his.get("axis") == axis and abs(made - want) <= abs(math.log(his["made"]) - want) + 0.02:
                        kept.append(f"{fault}, passed by the owner at {his['made']:.2f} ({his.get('why', '')})")
                    else:
                        faults.append(fault)
            elif abs(want) <= math.log(1.1) and abs(made) > math.log(1.15):
                faults.append(f"{axis}: the archive's are twins, the remade's left is {math.exp(made):.2f} of its right")
        report(f"pairs {left}/{right}", not faults,
               "; ".join(faults) if faults else "; ".join(kept + ["left over right, the archive's against the remade's: "
                                                                    + ", ".join(said)]),
               "where the archive's sides differ and the remade's do not, the image model gave one side the "
               "other's form (a barrel on the arm that carries a pod): cut it back in Blender and bore the stub "
               "(README, *A thin neck between two bodies*, the barrel on the wrong arm); where an arm is shorter "
               "than the archive's against its twin (the Crab's claw arm, 1.64 of the other along against the "
               "archive's twins), the image model drew it short: lengthen its forearm where its section is a plain "
               "prism (`crab\\session-scripts\\stretch_arm.py`) and check its fire origin (`muzzles`); where twins "
               "differ, mirror one side about the body's own plane (the symmetry pass)")


SIDES = ("right", "left", "ahead", "behind", "below", "above")   # past the box's min and max x, y, z


def gate_boxes(args):
    """Each piece of an image model against the archive's parts it stands for (see the header)."""
    glb, parts_path, map_path = (Path(a) for a in args[:3])
    over = float(take(args, "--over", 100.0))
    look = float(take(args, "--look", 80.0))
    # The body's own look (the Crab, 2026-12-01: the lobe its chin cut left reached 46 below, a sawtooth over the
    # hip block, under the look of 80 that the Kit Fox's arms set; the Kit Fox's sound body reached 29). The body is
    # the piece standing for the eye's part.
    body_look = float(take(args, "--body-look", 40.0))
    report_json = json.loads(parts_path.read_text())
    eye_part = first_part(report_json, {n["key"]: n for n in report_json["nodes"]}, report_json["eye"]["node"])
    parts = {p["name"]: p for p in report_json["parts"]}
    bounds = fit_box(report_json)
    given = json.loads(map_path.read_text())
    if "parts" in given and isinstance(given["parts"], list):     # a fit's votes: the pieces each part chose
        pieces = {}
        for vote in given["parts"]:
            for w in vote["winners"]:
                pieces.setdefault(w, []).append(vote["part"])
    else:                                                         # a piece map: a piece's name, its parts
        pieces = given
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(glb))
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    every = [p for o in meshes for p in points(o)]
    lo, hi = box(every)
    olo, ohi = from_archive(bounds["min"]), from_archive(bounds["max"])
    olo, ohi = Vector([min(olo[i], ohi[i]) for i in range(3)]), Vector([max(olo[i], ohi[i]) for i in range(3)])
    # The fit's own first step (`fit_parts.py`, 1.): the original's height, the boxes centred, the feet down.
    scale = (ohi.z - olo.z) / (hi[2] - lo[2])
    centre, ocentre = Vector(((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, lo[2])), (olo + ohi) / 2
    place = lambda p: Vector((ocentre.x, ocentre.y, olo.z)) + (p - centre) * scale
    by_name = {}
    for o in meshes:
        by_name.setdefault(o.name.split(".")[0], []).append(o)
    for piece, names in sorted(pieces.items()):
        objs = by_name.get(piece)
        wanted = [parts[n] for n in names if n in parts and "WINSH" not in n.upper()]
        if names and all("WINSH" in n.upper() for n in names):
            continue                                              # the glass alone: the owner paints it
        if not objs or not wanted:
            report(f"boxes {piece}", False, f"no object named {piece}, or none of {names} in parts.json",
                   "give the map the model's own piece names")
            continue
        mlo, mhi = box([place(p) for o in objs for p in points(o)])
        corners = [from_archive(c) for w in wanted for c in (w["bounds"]["min"], w["bounds"]["max"])]
        alo, ahi = box(corners)
        past = [alo[0] - mlo[0], mhi[0] - ahi[0], alo[1] - mlo[1], mhi[1] - ahi[1], alo[2] - mlo[2], mhi[2] - ahi[2]]
        # A piece grown all round is a fuller form (the Kit Fox's hip housings, 108 ahead and 116 behind, passed
        # and flown); one reaching one way only carries something (139 below and 0 above). So each side's reach
        # less the opposite side's.
        lopsided = [past[i] - max(past[i ^ 1], 0.0) for i in range(6)]
        worst = max(range(6), key=lambda i: lopsided[i])
        said = ", ".join(f"{SIDES[i]} {past[i]:.0f}" for i in range(6) if past[i] > 0) or "inside it on every side"
        what = (f"against {'+'.join(names)}: past the archive's box {said}; {lopsided[worst]:.0f} further "
                f"{SIDES[worst]} than {SIDES[worst ^ 1]}")
        past = lopsided
        fix = ("a piece reaching well past every archive part it stands for carries a form the archive puts "
               "elsewhere: the Crab's body reached 139 below the archive's body, where its far arm's claw "
               "hangs in the original's side views and the concept drew it as the body's (intervention 1). "
               "Render the piece from the side past which it reaches, name what is there, and cut it in the "
               "Blender pass (`blender_pass.py`'s chin prism), or give it to the part it is")
        mine = body_look if eye_part in names else look
        if eye_part in names:
            what += f" (the body: its look {mine:.0f})"
        report(f"boxes {piece}", past[worst] <= mine if past[worst] <= over else False, what, fix,
               look=past[worst] <= over)


WAVY_LO, WAVY_HI = 3.0, 20.0   # degrees from the neighbourhood's normal: flat under, creased over, wavy between


def gate_surface(args):
    """Each piece's wavy share against its opposite side's and the model's (see the header)."""
    import numpy as np
    from mathutils.kdtree import KDTree
    glb, parts_path, map_path = (Path(a) for a in args[:3])
    over_pair = float(take(args, "--over-pair", 8.0))
    over_median = float(take(args, "--over-median", 6.0))
    radius = float(take(args, "--radius", 6.0))
    sample = int(take(args, "--sample", 40000))
    report_json = json.loads(parts_path.read_text())
    sides = {p["name"]: p.get("side_by_position") for p in report_json["parts"]}
    given = json.loads(map_path.read_text())
    if "parts" in given and isinstance(given["parts"], list):     # a fit's votes
        pieces = {}
        for vote in given["parts"]:
            for w in vote["winners"]:
                pieces.setdefault(w, []).append(vote["part"])
    else:                                                         # a piece map
        pieces = given
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(glb))
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    lo, hi = box([p for o in meshes for p in points(o)])
    bounds = fit_box(report_json)
    unit = (hi[2] - lo[2]) / abs(bounds["max"][1] - bounds["min"][1])   # model units per archive unit, by height
    by_name = {}
    for o in meshes:
        by_name.setdefault(o.name.split(".")[0], []).append(o)
    wavy, area = {}, {}
    for piece, names in pieces.items():
        if not by_name.get(piece) or (names and all("WINSH" in n.upper() for n in names)):
            continue
        centres, normals, areas = [], [], []
        for o in by_name[piece]:
            me = o.data.copy()
            me.transform(o.matrix_world)
            n = len(me.polygons)
            c, nm, a = np.empty(n * 3), np.empty(n * 3), np.empty(n)
            me.polygons.foreach_get("center", c)
            me.polygons.foreach_get("normal", nm)
            me.polygons.foreach_get("area", a)
            centres.append(c.reshape(-1, 3)), normals.append(nm.reshape(-1, 3)), areas.append(a)
        centres, normals, areas = np.concatenate(centres), np.concatenate(normals), np.concatenate(areas)
        tree = KDTree(len(centres))
        for i, c in enumerate(centres):
            tree.insert(c, i)
        tree.balance()
        picks = np.random.default_rng(1).choice(len(centres), size=min(sample, len(centres)), p=areas / areas.sum())
        counted = wavier = 0
        for i in picks:
            near = [j for _, j, _ in tree.find_range(centres[i], radius * unit)]
            m = (normals[near] * areas[near, None]).sum(axis=0)
            if np.linalg.norm(m) == 0:
                continue
            angle = math.degrees(math.acos(max(-1.0, min(1.0, float(np.dot(normals[i], m / np.linalg.norm(m)))))))
            counted += 1
            wavier += WAVY_LO <= angle < WAVY_HI
        wavy[piece], area[piece] = 100.0 * wavier / max(counted, 1), float(areas.sum())
    if not wavy:
        report("surface", False, "no piece of the map found in the model", "give the map the model's own piece names")
        return
    total = sum(area.values())
    large = sorted(wavy[p] for p in wavy if area[p] >= 0.03 * total)
    median = large[len(large) // 2] if large else 0.0

    def side(piece):
        s = {sides.get(n) for n in pieces[piece]}
        return s.pop() if len(s) == 1 else None

    def twin(name):
        """The archive part on the other side whose name differs by one L for R (as `pairs` finds them)."""
        found = [n for n in sides if len(n) == len(name) and sides[n] and sides[n] != sides.get(name)
                 and sum(a != b for a, b in zip(n, name)) == 1
                 and all(a == b or {a, b} == {"L", "R"} for a, b in zip(name, n))]
        return found[0] if len(found) == 1 else None

    def opposite(piece):
        mirrored = {twin(n) for n in pieces[piece]}
        if None in mirrored:
            return None
        return next((o for o in wavy if o != piece and set(pieces[o]) == mirrored), None)

    for piece in sorted(wavy, key=lambda p: -area[p]):
        if area[piece] < 0.03 * total:
            continue
        mate = opposite(piece) if side(piece) else None
        over = wavy[piece] - median
        what = (f"{'+'.join(pieces[piece])}: {wavy[piece]:.1f}% of its surface wavy ({WAVY_LO:.0f} to {WAVY_HI:.0f} "
                f"degrees off its {radius:g}-unit neighbourhood), the large pieces' median {median:.1f}%")
        if mate:
            what += f", its opposite {'+'.join(pieces[mate])} {wavy[mate]:.1f}%"
        scuffed = over >= over_median and (mate is None or wavy[piece] - wavy[mate] >= over_pair)
        report(f"surface {piece}", not scuffed, what,
               "a dented, lumpy surface (the owner, of the Crab's right arm, 2026-12-01: \"looking a bit scuffed\"; "
               "39.4% against its left arm's 25.8% and twins within 3 of each other): look at it close up; mend the "
               "smallest piece at fault and keep Meshy's surface where it is sound (README)", look=True)


def bore_mouth(obj, x, z, radius):
    """A bore's mouth on a drawn part: the front of its surface within the bore's rim (`radius` and a ring of
    `max(0.6 radius, 6)` round its axis, which runs along the Mech's front), on the axis. The rim, not the bore's
    own wall: the Crab's tube has its 25 bore recessed 50 inside a lip whose rim (r 27 to 30) is what is seen."""
    reach = radius + max(0.6 * radius, 6.0)
    near = [p for p in points(obj) if math.hypot(p.x - x, p.z - z) <= reach]
    if not near:
        return None
    return Vector((x, min(p.y for p in near), z))


def drawn_muzzles_given(args, nodes):
    """The drawn muzzles to judge the bores against, by fire origin node: a package's `remake.json`
    (`--drawn`), and `--drawn-muzzle <authored key>=<x>,<y>,<z>` as `export.py` takes it (archive axes). An origin
    may have several, a barrel each."""
    given = {}
    package = take(args, "--drawn")
    if package:
        for key, entry in json.loads(Path(package).read_text()).get("drawn_muzzles", {}).items():
            given[int(key)] = [entry["position"], *entry.get("more", [])]
    while "--drawn-muzzle" in args:
        key, xyz = take(args, "--drawn-muzzle").split("=")
        node = next(k for k, n in nodes.items() if n["authored_key"] == int(key))
        given.setdefault(node, []).append([float(c) for c in xyz.split(",")])
    return given


def first_part(report_json, nodes, key):
    """The first part up a node's chain: the part a shot from it is drawn riding (the client's)."""
    while key is not None:
        names = [p["name"] for p in report_json["parts"] if p["node"] == key]
        if names:
            return names[0]
        key = nodes[key]["parent"]
    return None


def gate_muzzles(args):
    """Each bore's mouth, else each arm's drawn mesh, against its fire origin (see the header)."""
    report_json = json.loads(Path(args[0]).read_text())
    limit = float(take(args, "--limit", 185.0))
    look = float(take(args, "--look", 80.0))
    off = float(take(args, "--off", 10.0))
    nodes = {n["key"]: n for n in report_json["nodes"]}
    bores = []
    while "--bore" in args:
        # `low_bores.py`'s own entries: <part>:<x>:<z>:<radius>[:<depth>...], x and z in the fitted frame.
        part, x, z, radius = take(args, "--bore").split(":")[:4]
        bores.append((part, float(x), float(z), float(radius)))
    given = drawn_muzzles_given(args, nodes)
    bored = set()
    for part, x, z, radius in bores:
        # The drawn mesh, as the package draws it: the game mesh, where the bores were cut.
        obj = bpy.data.objects.get(part)
        mouth = bore_mouth(obj, x, z, radius) if obj is not None and obj.type == "MESH" else None
        if mouth is None:
            report(f"muzzles bore {part}", False, f"no drawn surface round the bore at x {x:.1f}, z {z:.1f}",
                   "the bore given is not on the part's mesh: check the entry against `low_bores.py`'s")
            continue
        # Its fire origin: the nearest of those whose shot is drawn riding this part.
        mine = [(label, fire) for label, fire in report_json["fire_origins"].items()
                if first_part(report_json, nodes, fire["node"]) == part]
        if not mine:
            report(f"muzzles bore {part}", False, "no fire origin's shot rides this part",
                   "a bore with no weapon behind it: take it out of the chain's bores, or name its part right")
            continue
        label, fire = min(mine, key=lambda m: (from_archive(m[1]["position"]) - mouth).length)
        bored.add(label)
        origin = from_archive(fire["position"])
        gap = (mouth - origin).length
        at = [round(c, 1) for c in (mouth.x, mouth.z, -mouth.y)]   # archive axes, as export.py takes them
        key = nodes[fire["node"]]["authored_key"]
        what = (f"{part}'s bore (r {radius:g}) mouth at ({at[0]}, {at[1]}, {at[2]}), {gap:.1f} from the fire "
                f"origin on node {key}, {origin.y - mouth.y:+.1f} ahead of it")
        flag = f"--drawn-muzzle {key}={at[0]},{at[1]},{at[2]}"
        if gap > limit:
            report(f"muzzles {label}", False, what,
                   f"past the client's {limit:.0f} a drawn muzzle is refused: an arm the image model drew short is "
                   "lengthened where its section is a plain prism (`crab\\session-scripts\\stretch_arm.py`: the "
                   "Crab's claw stood 284 off)")
        elif fire["node"] in given:
            miss = min((from_archive(tip) - mouth).length for tip in given[fire["node"]])
            report(f"muzzles {label}", miss <= off, f"{what}; the drawn muzzle {miss:.1f} from the mouth",
                   f"the drawn muzzle is not the bore's mouth: export with `{flag}`")
        else:
            report(f"muzzles {label}", gap <= off, f"{what}; no drawn muzzle for it",
                   f"the shot leaves {gap:.0f} from the bore's mouth (the owner, flying the Crab, 2026-12-01: \"muzzle "
                   f"positions adjusted\"): export with `{flag}` (README, *A barrel that ends away from its fire "
                   "origin*), and give the chain's gates the same")
    for label, fire in sorted(report_json["fire_origins"].items()):
        if label in bored:
            continue
        parent = nodes.get(nodes[fire["node"]]["parent"])
        owners = [p["name"] for p in report_json["parts"] if parent and p["node"] == parent["key"]]
        # The arms only: the archive gives every location an origin, and one in a hull or a leg has no barrel
        # drawn to it (the Kit Fox's legs 123 from anything, passed and flown).
        owners = [n for n in owners if "ARM" in n.upper()]
        objs = [bpy.data.objects.get(n + "_high") or bpy.data.objects.get(n) for n in owners]
        objs = [o for o in objs if o is not None and o.type == "MESH"]
        if not objs:
            continue
        origin = from_archive(fire["position"])
        near = min((p - origin).length for o in objs for p in points(o))
        report(f"muzzles {label}", near <= look,
               f"on {'+'.join(o.name for o in objs)}: the nearest drawn point {near:.0f} from the fire origin "
               "(no bore given for it)",
               f"the shot leaves {near:.0f} from anything drawn. Over {limit:.0f} the client refuses a drawn muzzle: "
               "an arm the image model drew short is lengthened where its section is a plain prism "
               "(`crab\\session-scripts\\stretch_arm.py`: the Crab's claw stood 284 off). Under it, measure the "
               "barrel's tip and export with `--drawn-muzzle` (README, *A barrel that ends away from its fire "
               "origin*)", look=near <= limit)


def gate_necks(args):
    import numpy as np
    from mathutils.bvhtree import BVHTree

    parts = json.loads(Path(args[0]).read_text())
    off = int(take(args, "--off", 2))
    size = float(take(args, "--cell", parts["height"] / 140))
    least = float(take(args, "--body", 0.04))
    only = []
    while "--part" in args:
        only.append(take(args, "--part"))
    for name in sorted(drawn(parts)):
        if (only and name not in only) or name.upper().endswith("WINSH"):
            continue   # the glass is a sheet, not a body
        o = bpy.data.objects[name]
        pts = points(o)
        lo, hi = box(pts)
        # The cells stand about the part's middle, so mirror twins are cut alike.
        count = [int(math.ceil((hi[i] - lo[i]) / size)) for i in range(3)]
        lo = [(lo[i] + hi[i]) / 2 - count[i] * size / 2 for i in range(3)]
        tree = BVHTree.FromPolygons(pts, [tuple(f.vertices) for f in o.data.polygons])
        # The part as cells, a cell's margin all round: a cell is solid where its centre is inside (the
        # crossings of a ray along x through its row, in pairs; the parts are closed).
        shape = [count[i] + 2 for i in range(3)]
        solid = np.zeros(shape, dtype=bool)
        for j in range(shape[1]):
            for k in range(shape[2]):
                y, z = lo[1] + (j - 0.5) * size, lo[2] + (k - 0.5) * size
                at, crossings = Vector((lo[0] - 2 * size, y, z)), []
                while True:
                    hit, _, _, _ = tree.ray_cast(at, Vector((1, 0, 0)))
                    if hit is None:
                        break
                    crossings.append(hit.x)
                    at = hit + Vector((1e-3, 0, 0))
                for a, b in zip(crossings[0::2], crossings[1::2]):
                    i0 = int(math.ceil((a - lo[0]) / size + 0.5))
                    i1 = int(math.floor((b - lo[0]) / size + 0.5))
                    solid[max(i0, 0):min(i1, shape[0] - 1) + 1, j, k] = True
        whole = int(solid.sum())
        if not whole:
            continue
        left = solid.copy()
        for _ in range(off):
            core = (left[1:-1, 1:-1, 1:-1] & left[:-2, 1:-1, 1:-1] & left[2:, 1:-1, 1:-1] & left[1:-1, :-2, 1:-1]
                    & left[1:-1, 2:, 1:-1] & left[1:-1, 1:-1, :-2] & left[1:-1, 1:-1, 2:])
            left = np.zeros(shape, dtype=bool)
            left[1:-1, 1:-1, 1:-1] = core
        # The bodies left: the connected groups of cells, by their share of the whole part.
        seen = np.zeros(shape, dtype=bool)
        bodies = []
        for start in map(tuple, np.argwhere(left)):
            if seen[start]:
                continue
            seen[start] = True
            stack, count = [start], 0
            while stack:
                i, j, k = stack.pop()
                count += 1
                for n in ((i + 1, j, k), (i - 1, j, k), (i, j + 1, k), (i, j - 1, k), (i, j, k + 1), (i, j, k - 1)):
                    if left[n] and not seen[n]:
                        seen[n] = True
                        stack.append(n)
            bodies.append(count / whole)
        large = sorted((b for b in bodies if b >= least), reverse=True)
        report(f"necks {name}", len(large) <= 1,
               (f"with {off * size:.0f} taken off every face it is one body" if len(large) <= 1 else
                f"with {off * size:.0f} taken off every face it falls into {len(large)} bodies ("
                + ", ".join(f"{b:.0%}" for b in large) + f" of it): what joins them is under {2 * off * size:.0f} thick"),
               "fuse a tapered, rounded plug across the neck, about 58% of the larger body's end, by a boolean "
               "union (the owner's own mend of the Kit Fox's wrists; README, *A thin neck between two bodies*: "
               "his cutters are inside out, bake and turn them and use MANIFOLD); a claw's or a piston's neck "
               "is the model's own, so render the part close up and put it to the owner", look=True)


def in_polygon(y, z, polygon):
    inside = False
    for (y0, z0), (y1, z1) in zip(polygon, polygon[1:] + polygon[:1]):
        if (z0 > z) != (z1 > z) and y < y0 + (y1 - y0) * (z - z0) / (z1 - z0):
            inside = not inside
    return inside


def gate_cabin_sweep(args):
    parts = json.loads(Path(args[0]).read_text())
    layout = json.loads(Path(args[1]).read_text())
    twist = int(float(take(args, "--twist", 120)))
    room = layout["fit"].get("room")
    if not room:
        report("cabin-sweep", True, "the layout's cabin is no room (a tub or a vault): not measured")
        return
    offset = layout.get("eye_offset", [0.0, layout.get("eye_raise", 0.0), 0.0])   # left, up, ahead
    eye = from_archive(parts["eye"]["position"]) + Vector((offset[0], -offset[2], offset[1]))
    profile = [(eye.y + y, eye.z + z) for y, z in room["profile"]]
    half = room["width"] / 2

    def inside(p):
        return abs(p.x - eye.x) < half and in_polygon(p.y, p.z, profile)

    nodes = {n["key"]: n for n in parts["nodes"]}
    torso = parts["torso"]["node"]

    def under_torso(key):
        while key is not None:
            if key == torso:
                return True
            key = nodes[key]["parent"]
        return False

    pivot = from_archive(parts["torso"]["pivot"])
    hidden = {name.upper() for name in layout.get("hidden_from_seat", [])}
    skip = {layout["head"].upper(), layout["glass"].upper()} | {n.upper() for n in layout["fit"].get("not_drawn", [])}
    for name, part in sorted(drawn(parts).items()):
        if name.upper() in skip:
            continue
        pts = points(bpy.data.objects[name])
        if under_torso(part["node"]):
            standing = sum(1 for p in pts if inside(p))
            report(f"cabin-sweep {name}", standing == 0,
                   f"rides the torso; {standing} of its {len(pts)} points stand in the cabin",
                   "the cabin is wider or deeper than the body leaves room for there: pull the room's wall in "
                   "(the layout's `fit.room`) clear of the part")
            continue
        worst, first, at_worst = 0, None, 0
        for degrees in sorted(range(-twist, twist + 1, 5), key=abs):
            c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
            n = 0
            for p in pts:
                x, y = p.x - pivot.x, p.y - pivot.y
                if inside(Vector((pivot.x + x * c - y * s, pivot.y + x * s + y * c, p.z))):
                    n += 1
            if n and first is None:
                first = degrees
            if n > worst:
                worst, at_worst = n, degrees
        what = (f"turns under the torso; clear of the cabin through {twist} degrees each way" if not worst else
                f"turns under the torso; in the cabin from {abs(first)} degrees of twist, {worst} of its {len(pts)} "
                f"points at {at_worst}")
        ok = worst == 0 or name.upper() in hidden
        if worst and ok:
            what += "; hidden from the seat by the layout"
        report(f"cabin-sweep {name}", ok, what,
               f"name {name} in the layout's `hidden_from_seat` (the cockpit's view then leaves it out, as it "
               "does the part that carries the eye), or pull the room in clear of its sweep")


_fit = None


def fit_tool():
    """`fit_parts.py`'s own names, for its round-joint detector: the file beside this one, less its last
    statement (it runs the fit)."""
    global _fit
    if _fit is None:
        import ast
        tool = Path(__file__).with_name("fit_parts.py")
        tree = ast.parse(tool.read_text(encoding="utf-8"), filename=str(tool))
        tree.body.pop()
        _fit = {"__file__": str(tool), "__name__": "fit_parts_for_gates"}
        exec(compile(tree, str(tool), "exec"), _fit)
    return _fit


def gate_walk(args):
    import re

    import bmesh

    from mathutils.bvhtree import BVHTree

    seat_depth = float(take(args, "--seat", 8.0))
    look = float(take(args, "--look", 16.0))
    reach = float(take(args, "--reach", 55.0))
    on_disc = float(take(args, "--on-disc", 3.0))
    cap = float(take(args, "--cap", 40.0))
    accept_path, write_path = take(args, "--accept"), take(args, "--write-accept")
    pending_path = take(args, "--pending")
    accepted = json.loads(Path(accept_path).read_text(encoding="utf-8")) if accept_path else {}
    pending = json.loads(Path(pending_path).read_text(encoding="utf-8")) if pending_path else {}
    readings = {}

    def no_worse(was, away, far):
        return far <= was["seat"] + 3.0 and (away is None or was.get("away") is None or away <= was["away"] + 1.0)

    def finding(node, name, ok, what, fix, look, away, far):
        """A joint's finding, passed where the owner has passed the joint at these readings or worse; a LOOK where
        it is put to him and not yet passed (`--pending`), so the chain runs on to the sheets he judges it on."""
        if not ok:
            readings[node] = {"part": name, "away": None if away is None else round(away, 1), "seat": round(far, 1),
                              "why": accepted.get(node, {}).get("why", "")}
            was = accepted.get(node)
            if was and no_worse(was, away, far):
                ok, what = True, what + "; as the owner passed it (" + (was.get("why") or "accepted") + ")"
            elif node in pending and no_worse(pending[node], away, far):
                look, what = True, what + "; pending the owner's posed gate (" + (pending[node].get("why") or "put to him") + ")"
                ok = False
        report(f"walk {name}", ok, what, fix, look=look)
    every = int(take(args, "--every", 1))
    channels, ticks = [], {}
    # Every file given: the walk, the run. Their channels are one rig's, so the first file's stand.
    lines = [(k, line) for k, path in enumerate(args)
             for line in Path(path).read_text(encoding="utf-8", errors="replace").splitlines()]
    for k, line in lines:
        if line.startswith("TRACK ") and k:
            continue
        if line.startswith("TRACK "):
            found = re.match(r"TRACK (\d+) node (-?\d+) kind Some\((\w+)\((\w)\)\) moves \[(.*)\]", line)
            if not found or (found.group(3), found.group(4)) not in (("Rotate", "X"), ("Rotate", "Y"), ("Translate", "Y")):
                report("walk", False, "a channel this gate cannot pose: " + line[:80],
                       "teach `gate_walk` the channel's kind, as `walk_pose.py` would need")
                return
            channels.append(("node_" + found.group(2), (found.group(3), found.group(4)),
                             set(re.findall(r'"([^"]+)"', found.group(5)))))
        elif line.startswith("TICK "):
            words = line.split()
            ticks[(Path(args[k]).stem, int(words[1]))] = [float(x) for x in words[2:]]
    missing = sorted({node for node, _, _ in channels if node not in bpy.data.objects})
    if missing or not ticks:
        report("walk", False, f"the file lacks {missing or 'any tick'}",
               "run it on a fitted chassis (`fitted.blend`, with its `node_<key>` empties) and the archive's ticks")
        return
    solids = [o for o in bpy.data.objects if o.type == "MESH" and not o.name.endswith("_high")
              and "DEC" not in o.name and not o.name.upper().endswith("WINSH") and len(o.data.vertices) > 8]
    trees = {o.name: BVHTree.FromPolygons([v.co.copy() for v in o.data.vertices],
                                          [tuple(f.vertices) for f in o.data.polygons]) for o in solids}

    def off(part, world_points):
        """Each world point's distance from a part's surface, as it is posed now."""
        to_local = part.matrix_world.inverted()
        scale = part.matrix_world.to_scale().x
        return [trees[part.name].find_nearest(to_local @ p)[3] * scale for p in world_points]

    nodes = sorted({node for node, _, _ in channels})
    rest = {n: (bpy.data.objects[n].location.copy(), bpy.data.objects[n].rotation_euler.copy()) for n in nodes}
    for n in nodes:
        bpy.data.objects[n].rotation_mode = "XYZ"
    bpy.context.view_layer.update()
    # Each animated node's own part, the part it rests against, and its seat on it (the part's own points).
    joints = []
    for node in nodes:
        moved = set().union(*(m for n, _, m in channels if n == node))
        for own in [o for o in bpy.data.objects[node].children if o in solids]:
            world = points(own)
            best = None
            for other in solids:
                if other.name in moved or other is own:
                    continue
                near = [i for i, d in enumerate(off(other, world)) if d <= seat_depth]
                if best is None or len(near) > len(best[1]):
                    best = (other, near)
            if best is None or len(best[1]) < 8:
                report(f"walk {own.name}", False,
                       f"on {node}: it touches no part it turns against at rest (within {seat_depth:.0f})",
                       "the part hangs free of its joint: the pieces at the joint are joined to the wrong part, or "
                       "the fit's cut left a gap; render them close up (`closeup_pieces.py`)", look=True)
                continue
            joints.append((node, own, best[0], [own.data.vertices[i].co.copy() for i in best[1]]))
    # Each joint's round form: about its channel's axis, near its hinge, in either of its two parts.
    fit = fit_tool()
    fit["ROUND_REACH"] = reach
    axes = {}
    for n, kind, _ in channels:
        if kind[0] == "Rotate":
            axes.setdefault(n, {"X": 0, "Y": 2}[kind[1]])
    rounds = {}
    for j in joints:
        node, own, against, _ = j
        hinge = bpy.data.objects[node].matrix_world.translation.copy()
        found = None
        if node in axes:
            forms = []
            for part in (own, against):
                source = bpy.data.objects.get(part.name + "_high") or part
                bm = bmesh.new()
                bm.from_mesh(source.data)
                bm.transform(source.matrix_world)
                one = fit["round_joint"](bm, axes[node], hinge)
                bm.free()
                if one:
                    forms.append((part.name, one))
            # A hinge on a round form of either part is on its joint, whichever is stronger: the
            # Crab's knees, moved onto the thigh's disc (3.5 over the median), brought the shin's
            # other round form (4.1) within reach, and the strongest alone failed them 55 off
            # (chain1-gates, 2026-12-01). Off every form, the strongest is the one reported.
            on = [f for f in forms if (f[1][0] - hinge).length <= on_disc]
            if on:
                found = min(on, key=lambda f: (f[1][0] - hinge).length)
            elif forms:
                found = max(forms, key=lambda f: f[1][2])
        if found:
            name, (centre, radius, strength) = found
            rounds[id(j)] = (name, (centre - hinge).length, radius, strength)
    worst = {id(j): (0.0, None) for j in joints}
    for tick in sorted(ticks)[::every]:
        for n, (location, rotation) in rest.items():
            o = bpy.data.objects[n]
            o.location, o.rotation_euler = location.copy(), rotation.copy()
        for (n, kind, _), value in zip(channels, ticks[tick]):
            o = bpy.data.objects[n]
            if kind == ("Rotate", "X"):
                o.rotation_euler[0] += math.radians(value)
            elif kind == ("Rotate", "Y"):
                o.rotation_euler[2] += math.radians(value)
            else:
                o.location.z += value
        bpy.context.view_layer.update()
        for j in joints:
            _, own, against, seat = j
            far = sorted(off(against, [own.matrix_world @ p for p in seat]))
            decile = far[int(len(far) * 0.9)]
            if decile > worst[id(j)][0]:
                worst[id(j)] = (decile, tick)
    for n, (location, rotation) in rest.items():
        o = bpy.data.objects[n]
        o.location, o.rotation_euler = location.copy(), rotation.copy()
    bpy.context.view_layer.update()
    for j in joints:
        node, own, against, seat = j
        far, tick = worst[id(j)]
        seated = (f"its seat on {against.name} ({len(seat)} points within {seat_depth:.0f} at rest) stands "
                  f"{far:.0f} off at its worst (tick {tick})")
        if id(j) not in rounds:
            finding(node, own.name, far <= look,
                    f"on {node}: no round form within {reach:.0f} of its hinge; {seated}; a look over {look:.0f}",
                   "a joint with no round form slides against its neighbour, and how far is the owner's to judge: "
                   "pose it (`walk_pose.py`) and put it to him. If the joint should have a disc, the pieces at it "
                   "are joined to the wrong parts: render them close up, each in a colour (`closeup_pieces.py`)",
                    True, None, far)
            continue
        name, away, radius, strength = rounds[id(j)]
        what = (f"on {node}: a round form on {name} (radius {radius:.0f}, {strength:.1f} over the median) "
                f"{away:.1f} from its hinge; {seated}")
        moved = 0.0
        if "original_pivot" in bpy.data.objects[node]:
            was = json.loads(bpy.data.objects[node]["original_pivot"])
            moved = (bpy.data.objects[node].matrix_world.translation - from_archive(was)).length
        at_cap = away > on_disc and moved >= cap - 0.6
        if at_cap:
            what += f"; the hinge is {moved:.1f} from the archive's, at the cap of {cap:.0f}"
        finding(node, own.name, away <= on_disc, what,
               "the joint's hinge is off its round form. Put it on the disc (`align_joints.py`, within the fit's "
               "cap; a hinge at the cap already is the owner's call). If the disc is on the wrong part (a knee's "
               "inner disc joined to the thigh), render the pieces at the joint close up, each in a colour "
               "(`closeup_pieces.py`): a pair of discs is one part's outer and the other's inner. The detector "
               "takes any round form within its reach: a move that does not bring the seat's reading down by "
               "half or more was not the joint's own disc, and is undone (the Kit Fox's knees 40 to 8; its toes "
               "25 to 19, left), unless the seat already reads under the look: then judge it by a posed close-up "
               "at the deepest bend (the Crab's knees, 10 to 11, right by eye; README, *the halving rule's "
               "exceptions*). What is left is the owner's at the posed gate; once "
               "he passes it, `--write-accept` records it for `--accept`", at_cap, away, far)
    if write_path:
        Path(write_path).write_text(json.dumps(readings, indent=2) + "\n", encoding="utf-8", newline="\n")
        print(f"gates: wrote {len(readings)} joints' readings to {write_path}: give each its why once the owner passes it")


# ---------------------------------------------------------------- the cockpit

def eye_of_cockpit():
    return bpy.data.objects["EYE camera"].matrix_world.to_translation()


_graph = None


def first_hit(eye, direction):
    """The name of what a ray from the eye meets first, or nothing."""
    global _graph
    if _graph is None:
        _graph = bpy.context.evaluated_depsgraph_get()
    hit, _, _, _, obj, _ = bpy.context.scene.ray_cast(_graph, eye, direction)
    return obj.name if hit else ""


def gate_window_trim(args):
    step = float(take(args, "--step", 0.25))
    eye = eye_of_cockpit()
    columns, rows = int(round(360 / step)), int(round(110 / step))
    kinds = bytearray(columns * rows)   # 0 anything else, 1 the window's glass, 2 the trim, 3 a wall
    for j in range(rows):
        pitch = math.radians(-60 + (j + 0.5) * step)
        for i in range(columns):
            yaw = math.radians(-180 + (i + 0.5) * step)
            d = Vector((math.sin(yaw) * math.cos(pitch), -math.cos(yaw) * math.cos(pitch), math.sin(pitch)))
            name = first_hit(eye, d)
            kinds[j * columns + i] = (1 if name.startswith("inner glass") else 2 if name.startswith("coaming")
                                      else 3 if name.startswith(("tub", "footwell")) else 0)
    glass = [k for k, kind in enumerate(kinds) if kind == 1]
    if not glass:
        report("window-trim", False, "no direction from the eye meets the window's glass",
               "the layout names its inner glass `inner glass` and its trim `coaming`: check the file is a "
               "cockpit layout's")
        return
    # The window's middle: the glass cell nearest straight ahead, in its own column's middle row.
    ahead = columns // 2
    column = [j for j in range(rows) if kinds[j * columns + ahead] == 1]
    start = column[len(column) // 2] * columns + ahead if column else glass[len(glass) // 2]
    reached = bytearray(columns * rows)
    reached[start] = 1
    stack = [start]
    while stack:
        k = stack.pop()
        j, i = divmod(k, columns)
        for nj, ni in ((j, (i + 1) % columns), (j, (i - 1) % columns), (j + 1, i), (j - 1, i)):
            if 0 <= nj < rows:
                n = nj * columns + ni
                if not reached[n] and kinds[n] in (0, 1):   # through glass and what crosses it; not trim, not wall
                    reached[n] = 1
                    stack.append(n)
    islands = [k for k in glass if not reached[k]]
    if not islands:
        report("window-trim", True, f"{len(glass)} directions of glass at {step} degrees, all inside the trim")
        return
    spots = {}
    for k in islands:
        j, i = divmod(k, columns)
        yaw, pitch = -180 + (i + 0.5) * step, -60 + (j + 0.5) * step
        spots.setdefault(("left" if yaw > 0 else "right", round(abs(yaw) / 15)), []).append((yaw, pitch))
    said = "; ".join(f"{len(v)} at yaw {sum(a for a, _ in v) / len(v):+.1f}, {sum(b for _, b in v) / len(v):+.1f} up"
                     for _, v in sorted(spots.items()))
    report("window-trim", False, f"{len(islands)} directions of glass past the trim, at {step} degrees: {said}",
           "the trim is off the glass's outline there. With `fit.clean_window` the outline is smooth already: "
           "`fit.smoothing` 0 lays the trim on it (smoothed again, the rim cuts inside a sharp tip). The window "
           "and the wall's cut are the same rays, so the wall is not the fault")


# The Enhanced HUD's top elements in the level view, as boxes on the screen in units of the focal length
# (x to the right, y up): measured off `imports/remake/kitfox/cockpit-ingame1/still-51s.png` (1920 by 1080,
# 60 degrees high). The weapons table is not here: the layout moves it (`weapons_low_left`).
HUD = {
    "compass strip": (-0.50, 0.50, 0.520, 0.565),
    "heading box": (-0.035, 0.035, 0.469, 0.501),
    "speed box": (-0.340, -0.228, 0.174, 0.208),
    "heat box": (0.227, 0.345, 0.174, 0.208),
}
# Active's weapons table, ten rows, at the view's top right: a still of the
# Timber Wolf, 2026-12-22 (1920 by 1080). A layout with `weapons_low_left`
# moves it to the bottom left.
HUD_TABLE = (0.61, 1.0, 0.27, 0.535)


def gate_hud_clear(args):
    eye = eye_of_cockpit()
    places = dict(HUD)
    if args and not json.loads(Path(args[0]).read_text()).get("weapons_low_left"):
        places["weapons table"] = HUD_TABLE

    def display(name):
        low = name.lower()
        return name.startswith("SCREEN_") or "housing" in low or (" glass" in low and not low.startswith("inner glass"))

    for element, (x0, x1, y0, y1) in places.items():
        met = {}
        for a in range(13):
            for b in range(4):
                x, y = x0 + (x1 - x0) * a / 12, y0 + (y1 - y0) * b / 3
                name = first_hit(eye, Vector((-x, -1.0, y)).normalized())
                if display(name):
                    met[name] = met.get(name, 0) + 1
        report(f"hud-clear {element}", not met,
               "over " + ", ".join(f"{name} ({n} of 52 rays)" for name, n in sorted(met.items())) if met
               else "over no display",
               "a display stands where the HUD draws: size or place it clear (the Kit Fox's brow strip stands "
               "between the compass strip and the speed and heat boxes), or give the HUD another place for the "
               "element in this cockpit (`cockpit_modes::Placement`, the owner's call)")


def gate_window_fold(args):
    import bmesh
    limit = float(take(args, "--limit", 1.0))
    eye = eye_of_cockpit()
    graph = bpy.context.evaluated_depsgraph_get()
    glass = [o for o in bpy.data.objects if o.type == "MESH" and o.name.startswith("inner glass")]
    if not glass:
        report("window-fold", False, "no `inner glass` in the file",
               "the layout names its inner glass `inner glass`: check the file is a cockpit layout's")
        return
    averted, seen, size, spots = 0, 0, 0.0, {}
    for o in glass:
        bm = bmesh.new()
        bm.from_object(o, graph)
        bm.transform(o.matrix_world)
        bm.normal_update()
        for f in bm.faces:
            a = f.calc_area()
            c = f.calc_center_median()
            r = c - eye
            if a <= 0 or f.normal.dot(-r) >= 0:
                continue
            averted += 1
            hit, at, _, _, met, _ = bpy.context.scene.ray_cast(graph, eye, r.normalized(), distance=r.length + 1.0)
            if not (hit and met.name == o.name and (at - c).length < 0.5):
                continue   # behind something nearer: not seen from the seat
            seen += 1
            size += math.degrees(math.degrees(a / r.length_squared))
            yaw = math.degrees(math.atan2(r.x, -r.y))
            pitch = math.degrees(math.atan2(r.z, math.hypot(r.x, r.y)))
            spots.setdefault(("left" if yaw > 0 else "right", "up" if pitch > 0 else "down"), []).append((yaw, pitch))
        bm.free()
    hidden = f"; {averted - seen} more turned away behind something nearer" if averted > seen else ""
    if not seen:
        report("window-fold", True, f"every face of the inner glass the eye sees faces it{hidden}")
        return
    said = "; ".join(f"{len(v)} {side} {updown} from yaw {min(a for a, _ in v):+.0f} to {max(a for a, _ in v):+.0f}, "
                     f"{sum(b for _, b in v) / len(v):+.0f} up" for (side, updown), v in sorted(spots.items()))
    report("window-fold", False,
           f"{seen} faces of the inner glass the eye sees are turned from it, {size:.2f} square degrees "
           f"at their distance: {said}{hidden}",
           "the clean window's fan has folded: `fit.flat_front`'s ease back over `fit.flat_blend` crosses "
           "neighbouring outline points at the corners and flips each sector (the owner: \"a little bit of "
           "material sticking out from each of the four corners\"). Ease over more of the window "
           "(the Centurion's 40/12 folded 60 seen faces, 36/16 none) and run the round again",
           look=size <= limit)


def gate_mounts(args):
    layout = json.loads(Path(args[0]).read_text())
    margin = float(take(args, "--margin", 3.0))
    eye = eye_of_cockpit()

    def reach(piece):
        """A placed piece's azimuths from the eye, degrees, + to the Mech's left: its least and most."""
        root = bpy.data.objects.get("PLACED_" + piece)
        if root is None:
            return None
        angles = []
        for o in [root] + list(root.children_recursive):
            if o.type == "MESH":
                for p in points(o):
                    q = p - eye
                    if q.y < 0:   # ahead of the eye: a piece round the pilot
                        angles.append(math.degrees(math.atan2(q.x, -q.y)))
        return (min(angles), max(angles)) if angles else None

    about_eye = {e["name"]: e for e in layout["pieces"] if "name" in e and e.get("at") == [0, 0, 0] and "piece" in e}
    checked = 0
    for name, entry in about_eye.items():
        mounts = [m for m in entry.get("on", []) if m in about_eye]
        own = reach(name)
        spans = [r for r in (reach(m) for m in mounts) if r]
        if not own or not spans:
            continue
        checked += 1
        lo, hi = min(s[0] for s in spans), max(s[1] for s in spans)
        over = max(lo - own[0], own[1] - hi)
        report(f"mounts {name}", over <= margin,
               f"reaches {own[0]:+.0f} to {own[1]:+.0f} degrees on {', '.join(mounts)} ({lo:+.0f} to {hi:+.0f})",
               "the piece runs past what it stands on: give it its mount's reach (the key rail's `span`), or the "
               "mount the piece's")
    if not checked:
        report("mounts", True, "no piece built about the eye stands on another")


GATES = {"boxes": gate_boxes, "surface": gate_surface, "muzzles": gate_muzzles, "pairs": gate_pairs, "necks": gate_necks, "cabin-sweep": gate_cabin_sweep, "walk": gate_walk,
         "window-trim": gate_window_trim, "window-fold": gate_window_fold,
         "hud-clear": gate_hud_clear, "mounts": gate_mounts}

if __name__ == "__main__":
    arguments = sys.argv[sys.argv.index("--") + 1:]
    out = take(arguments, "--json")
    gate = arguments.pop(0)
    GATES[gate](arguments)
    failed = sum(1 for r in RESULTS if r["result"] == "FAIL")
    looks = sum(1 for r in RESULTS if r["result"] == "LOOK")
    if out:
        Path(out).write_text(json.dumps(RESULTS, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(f"GATES: {failed} failed, {looks} to look at, of {len(RESULTS)}")
    sys.exit(1 if failed else 0)
