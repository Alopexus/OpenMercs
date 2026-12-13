"""Summarise a VR frame trace (MERCS_VR_TRACE, crates/mercs-client/src/vr_trace.rs).

Usage: python vr_trace_report.py <trace.csv> [--json <out.json>] [--skip <frames>]

It answers, from one flight's trace, the four questions N07 asks of a
tracked view that looks jittery:

1. Pacing: did the runtime's predicted display time advance by one period
   every frame, or by two or more (a frame shown twice, reprojected)? How
   long did each frame's work take against the period?
2. Simulation-rate sampling: did the head's pose change on frames that ran
   no simulation step, and how did the steps fall?
3. Rounding: at each stage of the client's path (raw metres, against the
   reference, world-unit offsets, absolute f32 and f64 eyes, the view
   matrix's translation, the relief ground's rebasing), how finely does the
   head's motion survive? A stage that holds still while the raw pose moves,
   or whose residual against the exact f64 value is large, quantises.
4. The runtime's own poses: how smooth are they (second differences), and
   did their tracked/valid flags drop?

And one N06 asks: 5. The status HUD: where did its middle fall in each eye,
frame by frame, and how far did it and the aim move? A HUD that follows the
head holds still in the eye while the aim moves with the head.

And one N08 asks: 6. The frame budget ("frame_budget"): the CPU's phases
between the trace's moments, and, where the flight ran its GPU timers
(MERCS_GPU_TIMERS=parts), the GPU's busy time per frame and each row's
share, each eye's where a stereo frame split it.

Every figure is a count or a size in the trace's own units; the pacing
times are the trace's wall clock, labelled as such. Nothing here is a
performance claim about a machine other than the one the trace came from.
"""

import argparse
import csv
import json
import math
import sys

MM_PER_UNIT = 10.0  # 100 world units to the metre
MM_PER_METRE = 1000.0

FLAG_ORIENTATION_VALID = 0x1
FLAG_POSITION_VALID = 0x2
FLAG_ORIENTATION_TRACKED = 0x4
FLAG_POSITION_TRACKED = 0x8


def number(row, key):
    value = row.get(key, "")
    if value == "":
        return None
    try:
        return float(value)
    except ValueError:
        return None


def vec(row, prefix, names=("x", "y", "z")):
    values = [number(row, prefix + n) for n in names]
    return None if any(v is None for v in values) else values


def percentiles(values, points=(50, 95, 99, 100)):
    if not values:
        return {}
    ordered = sorted(values)
    out = {}
    for p in points:
        index = min(len(ordered) - 1, max(0, math.ceil(p / 100 * len(ordered)) - 1))
        out["p%d" % p] = ordered[index]
    return out


def histogram(values):
    out = {}
    for v in values:
        out[v] = out.get(v, 0) + 1
    return dict(sorted(out.items(), key=lambda kv: (str(type(kv[0])), kv[0])))


def length(v):
    return math.sqrt(sum(c * c for c in v))


def sub(a, b):
    return [x - y for x, y in zip(a, b)]


def add(a, b):
    return [x + y for x, y in zip(a, b)]


def scale(a, k):
    return [x * k for x in a]


def mid(a, b):
    return [(x + y) / 2 for x, y in zip(a, b)]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def normalised(a):
    n = length(a)
    return [c / n for c in a] if n > 0 else a


def yaw_degrees(q):
    """The heading of -Z rotated by q (x, y, z, w), positive left."""
    x, y, z, w = q
    # forward = q * (0, 0, -1) * q^-1
    fx = -(2 * (x * z + w * y))
    fz = -(1 - 2 * (x * x + y * y))
    return math.degrees(math.atan2(-fx, -fz))


def motion_stage(name, series, raw_moved, unit_mm):
    """How finely a stage's per-frame value follows the raw motion.

    series: per frame, a vector or None. raw_moved: per frame transition,
    whether the raw head moved. unit_mm: millimetres per unit of the stage.
    """
    steps = []
    frozen = 0
    moved_frames = 0
    for k in range(1, len(series)):
        a, b = series[k - 1], series[k]
        if a is None or b is None or raw_moved[k] is None:
            continue
        step = length(sub(b, a)) * unit_mm
        if raw_moved[k]:
            moved_frames += 1
            if step == 0.0:
                frozen += 1
        if step > 0.0:
            steps.append(step)
    distinct = len(set(round(s, 9) for s in steps))
    return {
        "stage": name,
        "transitions_raw_moved": moved_frames,
        "held_still_while_raw_moved": frozen,
        "smallest_step_mm": min(steps) if steps else None,
        "distinct_steps": distinct,
    }


GPU_PARTS = (
    "shadow_map",
    "interior_shadows", "interior_opaque", "interior_glass", "interior_glow",
    "dash_uploads", "dash_canvas", "dash_dolls", "dash_levels", "dash_feed",
    "world_uploads", "world", "remade", "panes", "post", "hud_uploads", "hud",
    "panel", "window", "eye_copy", "between", "other",
)
EYE_PARTS = (
    "interior_shadows", "interior_opaque", "interior_glass", "interior_glow",
    "world", "remade", "panes",
)


def frame_budget(rows):
    """6 (N08). Where each frame's time went: the CPU's phases on the trace's
    wall clock, and the GPU's rows where the flight ran its timers
    (MERCS_GPU_TIMERS). Engineering figures of the machine and load the trace
    came from; nothing here is a quiet or acceptance figure."""
    out = {}
    cpu = {
        "wait_return_to_stepped": ("wait_end_ns", "stepped_ns"),
        "stepped_to_located": ("stepped_ns", "located_ns"),
        "located_to_compose": ("located_ns", "compose_ns"),
        "compose_to_composed": ("compose_ns", "composed_ns"),
        "composed_to_presented": ("composed_ns", "presented_ns"),
        "presented_to_handed_back": ("presented_ns", "end_start_ns"),
        "handing_back": ("end_start_ns", "end_done_ns"),
        "wait_return_to_handed_back": ("wait_end_ns", "end_done_ns"),
        "wait": ("wait_start_ns", "wait_end_ns"),
    }
    phases = {}
    for name, (a, b) in cpu.items():
        values = []
        for row in rows:
            x, y = number(row, a), number(row, b)
            if x is not None and y is not None:
                values.append((y - x) / 1e6)
        if values:
            phases[name] = dict(percentiles(values), mean=sum(values) / len(values))
    out["cpu_wall_clock_ms"] = phases
    composition = {}
    for key in (rows[0].keys() if rows else []):
        if key.startswith("cpu_") and key.endswith("_ms"):
            values = [number(r, key) for r in rows]
            values = [v for v in values if v is not None]
            if values and sum(values) > 0:
                composition[key[4:-3]] = dict(percentiles(values), mean=sum(values) / len(values))
    out["cpu_composition_ms"] = dict(sorted(composition.items(), key=lambda kv: -kv[1]["mean"]))
    passes = [number(r, "cpu_passes") for r in rows if number(r, "cpu_passes") is not None]
    if passes:
        out["device_passes_a_frame"] = histogram([int(p) for p in passes])
    timed =[r for r in rows if number(r, "gpu_busy_ms") is not None]
    out["gpu_frames_timed"] = len(timed)
    out["gpu_frames_not_timed"] = len(rows) - len(timed)
    if not timed:
        return out
    period = [number(r, "period_ns") for r in timed if number(r, "period_ns")]
    period_ms = (sum(period) / len(period) / 1e6) if period else None
    busy = [number(r, "gpu_busy_ms") for r in timed]
    span = [number(r, "gpu_span_ms") for r in timed]
    out["gpu_busy_ms"] = dict(percentiles(busy), mean=sum(busy) / len(busy))
    out["gpu_span_ms"] = dict(percentiles(span), mean=sum(span) / len(span))
    work = [number(r, "gpu_work_span_ms") for r in timed if number(r, "gpu_work_span_ms") is not None]
    if work:
        out["gpu_work_span_ms"] = dict(percentiles(work), mean=sum(work) / len(work))
    if period_ms:
        out["period_ms"] = period_ms
        out["gpu_frames_busy_over_the_period"] = sum(1 for b in busy if b > period_ms)
        out["gpu_frames_busy_over_9ms"] = sum(1 for b in busy if b > 9.0)
    rows_ms = {}
    for part in GPU_PARTS:
        values = [number(r, "gpu_" + part) or 0.0 for r in timed]
        mean = sum(values) / len(values)
        if mean <= 0.0:
            continue
        entry = dict(mean=mean, p95=percentiles(values)["p95"])
        if part in EYE_PARTS:
            for eye in (0, 1):
                ev = [number(r, "gpu_e%d_%s" % (eye, part)) or 0.0 for r in timed]
                entry["eye%d_mean" % eye] = sum(ev) / len(ev)
        rows_ms[part] = entry
    out["gpu_rows_ms"] = dict(sorted(rows_ms.items(), key=lambda kv: -kv[1]["mean"]))
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("trace")
    parser.add_argument("--json")
    parser.add_argument("--skip", type=int, default=0, help="frames to leave out at the start")
    args = parser.parse_args()

    with open(args.trace, newline="") as handle:
        rows = list(csv.DictReader(handle))
    rows = rows[args.skip:]
    if not rows:
        print("no frames in the trace")
        return 1

    report = {"trace": args.trace, "frames": len(rows)}

    # 1. Pacing.
    periods = []
    advance = []
    work = []
    waited = []
    located_after = []
    handing = []
    over_period = 0
    for row in rows:
        period = number(row, "period_ns")
        delta = number(row, "display_delta_ns")
        if period and delta is not None:
            periods.append(period)
            advance.append(int(round(delta / period)))
        start, end = number(row, "wait_start_ns"), number(row, "wait_end_ns")
        done, handed = number(row, "end_done_ns"), number(row, "end_start_ns")
        located = number(row, "located_ns")
        if start is not None and end is not None:
            waited.append((end - start) / 1e6)
        if end is not None and done is not None:
            work.append((done - end) / 1e6)
            if period and done - end > period:
                over_period += 1
        if end is not None and located is not None:
            located_after.append((located - end) / 1e6)
        if handed is not None and done is not None:
            handing.append((done - handed) / 1e6)
    report["pacing"] = {
        "display_advance_in_periods": histogram(advance),
        "frames_after_a_skipped_period": sum(1 for a in advance if a >= 2),
        "frames_repeating_a_display_time": sum(1 for a in advance if a <= 0),
        "period_ms": (sum(periods) / len(periods) / 1e6) if periods else None,
        "wall_clock_ms_wait": percentiles(waited),
        "wall_clock_ms_wait_return_to_frame_handed_back": percentiles(work),
        "wall_clock_ms_wait_return_to_views_located": percentiles(located_after),
        "wall_clock_ms_handing_back": percentiles(handing),
        "frames_whose_work_exceeded_the_period": over_period,
        "should_render_false": sum(1 for r in rows if r.get("should_render") == "0"),
        "not_accepted": sum(1 for r in rows if r.get("accepted") == "0"),
        "eyes_without_the_world": sum(1 for r in rows if r.get("world") == "0"),
    }

    # 4 (flags first, they qualify the poses).
    flags = [int(r["view_flags"]) for r in rows if r.get("view_flags")]
    report["view_flags"] = {
        "histogram": histogram(flags),
        "frames_position_not_tracked": sum(1 for f in flags if not f & FLAG_POSITION_TRACKED),
        "frames_position_not_valid": sum(1 for f in flags if not f & FLAG_POSITION_VALID),
        "frames_orientation_not_tracked": sum(1 for f in flags if not f & FLAG_ORIENTATION_TRACKED),
        "frames_without_flags": len(rows) - len(flags),
    }

    # The head: the eyes' middle, per stage.
    def head(row, prefix_names):
        a = vec(row, "e0_" + prefix_names[0], prefix_names[1])
        b = vec(row, "e1_" + prefix_names[0], prefix_names[1])
        return None if a is None or b is None else mid(a, b)

    raw = [head(r, ("raw_p", ("x", "y", "z"))) for r in rows]
    place = [head(r, ("place_", ("x", "y", "z"))) for r in rows]
    offset = [head(r, ("off_", ("x", "y", "z"))) for r in rows]
    eye32 = [head(r, ("eye_", ("x", "y", "z"))) for r in rows]
    eye64 = [head(r, ("eye64_", ("x", "y", "z"))) for r in rows]
    viewt = [head(r, ("viewt_", ("x", "y", "z"))) for r in rows]
    raw_moved = [None]
    for k in range(1, len(raw)):
        a, b = raw[k - 1], raw[k]
        raw_moved.append(None if a is None or b is None else a != b)

    # 2. Simulation-rate sampling.
    steps = [int(r["steps"]) for r in rows if r.get("steps")]
    moved_without_step = 0
    moved_with_step = 0
    held_with_step = 0
    for k in range(1, len(rows)):
        s = rows[k].get("steps")
        if not s or raw_moved[k] is None:
            continue
        if raw_moved[k]:
            if int(s) == 0:
                moved_without_step += 1
            else:
                moved_with_step += 1
        elif int(s) > 0:
            held_with_step += 1
    # Offsets that moved while the raw head held still: something other
    # than the head (a jolt, the bob, the reference) moved the eye.
    offset_moved_alone = 0
    for k in range(1, len(rows)):
        if raw_moved[k] is False and offset[k] and offset[k - 1] and offset[k] != offset[k - 1]:
            offset_moved_alone += 1
    report["simulation"] = {
        "steps_per_frame": histogram(steps),
        "head_moved_on_a_frame_with_no_step": moved_without_step,
        "head_moved_on_a_frame_that_stepped": moved_with_step,
        "head_held_on_a_frame_that_stepped": held_with_step,
        "offset_moved_while_head_held": offset_moved_alone,
        "recentres": [(r["frame"], r["recentred"]) for r in rows if r.get("recentred")],
    }

    # 3. Rounding, stage by stage.
    stages = [
        motion_stage("raw head (metres)", raw, raw_moved, MM_PER_METRE),
        motion_stage("against the reference (metres)", place, raw_moved, MM_PER_METRE),
        motion_stage("offset from the frame's eye (world units)", offset, raw_moved, MM_PER_UNIT),
        motion_stage("absolute eye, f32 (world units)", eye32, raw_moved, MM_PER_UNIT),
        motion_stage("absolute eye, f64 (world units)", eye64, raw_moved, MM_PER_UNIT),
        motion_stage("view matrix translation, f32 (world units)", viewt, raw_moved, MM_PER_UNIT),
    ]
    # Residuals against the exact value: the anchor plus the offset in f64.
    residual32, residual64, residual_view, residual_ground = [], [], [], []
    anchor_magnitude = []
    for r in rows:
        anchor = vec(r, "anchor_")
        if anchor is None:
            continue
        anchor_magnitude.append(max(abs(c) for c in anchor))
        for e in ("e0_", "e1_"):
            off = vec(r, e + "off_")
            exact = None if off is None else add(anchor, off)
            got32, got64 = vec(r, e + "eye_"), vec(r, e + "eye64_")
            if exact is None or got32 is None or got64 is None:
                continue
            residual32.append(length(sub(got32, exact)) * MM_PER_UNIT)
            residual64.append(length(sub(got64, exact)) * MM_PER_UNIT)
            fwd, up, t = vec(r, e + "fwd_"), vec(r, e + "up_"), vec(r, e + "viewt_")
            if fwd and up and t:
                f = normalised(fwd)
                right = normalised(cross(f, up))
                true_up = cross(right, f)
                want = [-dot(right, exact), -dot(true_up, exact), dot(f, exact)]
                residual_view.append(length(sub(t, want)) * MM_PER_UNIT)
            ga_x, ga_z = number(r, e + "ground_anchor_x"), number(r, e + "ground_anchor_z")
            ge = vec(r, e + "ground_eye_")
            if ga_x is not None and ga_z is not None and ge:
                rebuilt = [ga_x + ge[0], ge[1], ga_z + ge[2]]
                residual_ground.append(length(sub(rebuilt, exact)) * MM_PER_UNIT)
    report["rounding"] = {
        "stages": stages,
        "anchor_largest_coordinate_units": percentiles(anchor_magnitude, (0, 50, 100)),
        "f32_eye_residual_mm": percentiles(residual32),
        "f64_eye_residual_mm": percentiles(residual64),
        "view_translation_residual_mm": percentiles(residual_view),
        "relief_ground_rebased_eye_residual_mm": percentiles(residual_ground),
    }

    # 4. The runtime's own poses: second differences of the head.
    accel_mm = []
    accel_by_steps = {}
    yaw = []
    for r in rows:
        q = vec(r, "e0_raw_q", ("x", "y", "z", "w"))
        yaw.append(None if q is None else yaw_degrees(q))
    yaw_accel = []
    for k in range(2, len(raw)):
        a, b, c = raw[k - 2], raw[k - 1], raw[k]
        if a and b and c:
            second = length(add(sub(c, b), sub(a, b))) * MM_PER_METRE
            accel_mm.append(second)
            # Grouped by the steps the middle frame ran: a pose sampled at
            # the simulation's rate jumps on the frames that ran more steps.
            s = rows[k - 1].get("steps")
            if s:
                accel_by_steps.setdefault(int(s), []).append(second)
        ya, yb, yc = yaw[k - 2], yaw[k - 1], yaw[k]
        if ya is not None and yb is not None and yc is not None:
            yaw_accel.append(abs(yc - 2 * yb + ya))
    # Eye consistency: the eyes' distance in metres and in the composition.
    ipd_raw, ipd_composed = [], []
    for r in rows:
        a, b = vec(r, "e0_raw_p"), vec(r, "e1_raw_p")
        oa, ob = vec(r, "e0_off_"), vec(r, "e1_off_")
        if a and b:
            ipd_raw.append(length(sub(b, a)) * MM_PER_METRE)
        if oa and ob:
            ipd_composed.append(length(sub(ob, oa)) * MM_PER_UNIT)
    report["runtime_poses"] = {
        "head_second_difference_mm": percentiles(accel_mm),
        "head_second_difference_mm_by_steps_of_the_middle_frame": {
            steps: dict(percentiles(values, (50, 99)), frames=len(values))
            for steps, values in sorted(accel_by_steps.items())
        },
        "yaw_second_difference_degrees": percentiles(yaw_accel),
        "eye_distance_raw_mm": percentiles(ipd_raw, (0, 50, 100)),
        "eye_distance_composed_mm": percentiles(ipd_composed, (0, 50, 100)),
    }

    # 5. The status HUD's placement (N06): its spread in each eye.
    hud = {"frames": 0, "anchors": {}, "eyes": {}}
    for r in rows:
        anchor = r.get("hud_anchor", "")
        if not anchor:
            continue
        hud["frames"] += 1
        hud["anchors"][anchor] = hud["anchors"].get(anchor, 0) + 1
    for e in ("e0_", "e1_"):
        pixel = [vec(r, e + "hud_p", ("x", "y")) for r in rows]
        pixel = [p for p in pixel if p]
        centre = [vec(r, e + "hud_") for r in rows]
        centre = [c for c in centre if c]
        aim = [vec(r, e + "aim_p", ("x", "y")) for r in rows]
        aim = [a for a in aim if a]

        def spread(points):
            if not points:
                return None
            return [max(p[i] for p in points) - min(p[i] for p in points) for i in range(len(points[0]))]

        hud["eyes"][e.rstrip("_")] = {
            "hud_pixel_frames": len(pixel),
            "hud_pixel_first": pixel[0] if pixel else None,
            "hud_pixel_spread_px": spread(pixel),
            "hud_centre_in_eye_m_first": centre[0] if centre else None,
            "hud_centre_in_eye_spread_mm": None
            if not centre
            else [s * MM_PER_METRE for s in spread(centre)],
            "aim_pixel_frames": len(aim),
            "aim_pixel_spread_px": spread(aim),
        }
    # The glance (N15): how often the option was on, the head's pitch below
    # the cockpit's level, and the hide's weight; the largest step of the
    # weight between two traced frames says whether it ever popped.
    glance = {"on": 0, "off": 0}
    pitch, hide = [], []
    for r in rows:
        word = r.get("hud_dash_hide", "")
        if word in glance:
            glance[word] += 1
        for name, out in (("hud_pitch_down_deg", pitch), ("hud_hide", hide)):
            try:
                out.append(float(r.get(name, "")))
            except ValueError:
                pass
    steps = [abs(b - a) for a, b in zip(hide, hide[1:])]
    # B5: the gaze against the dash's edge where it looks, and where each
    # fade began (the gaze's yaw and depth, and the thresholds there).
    began = {"out": [], "in": []}
    last = None
    for r in rows:
        try:
            h = float(r.get("hud_hide", ""))
        except ValueError:
            continue
        if last is not None and (last == 0.0 < h or last == 1.0 > h):
            which = "out" if last == 0.0 else "in"
            began[which].append(
                {
                    k: r.get(k, "")
                    for k in (
                        "frame",
                        "hud_gaze_yaw_deg",
                        "hud_gaze_below_deg",
                        "hud_dash_edge_deg",
                        "hud_hide_below_deg",
                        "hud_show_above_deg",
                    )
                }
            )
        last = h
    scopes = sorted({r.get("hud_hide_scope", "") for r in rows} - {""})
    hud["glance"] = {
        "frames_on": glance["on"],
        "frames_off": glance["off"],
        "pitch_down_deg": percentiles(pitch, (0, 50, 100)) if pitch else None,
        "frames_hidden": sum(1 for h in hide if h >= 1.0),
        "frames_fading": sum(1 for h in hide if 0.0 < h < 1.0),
        "largest_hide_step": max(steps) if steps else None,
        "scope": scopes,
        "fade_out_began": began["out"][:8],
        "fade_in_began": began["in"][:8],
        "frames_map_on_display": sum(1 for r in rows if r.get("map_on_display") == "1"),
    }
    report["status_hud"] = hud

    report["frame_budget"] = frame_budget(rows)

    print(json.dumps(report, indent=2, default=str))
    if args.json:
        with open(args.json, "w", newline="\n") as out:
            json.dump(report, out, indent=2, default=str)
    return 0


if __name__ == "__main__":
    sys.exit(main())
