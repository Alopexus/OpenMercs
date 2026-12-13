"""B7's stall census: a VR trace's frame intervals split by phase.

Usage:
  python vr_stalls.py <vr-trace.csv> [--over 100] [--out <json>]

Reads the stall instrument's columns (`interval_ms`, `stall_phase`,
`window_events`, `device_events`, `page_faults`, `working_set_mb`,
`committed_mb` and each `split_<phase>_ms`, `vr_stall::PHASES`) from a trace
written by a build with the instrument (`MERCS_VR_TRACE`), and says, for the
frames whose interval passes `--over` milliseconds (the client's own stall
line takes 100): each one's frame, tick, interval, the phase that took the
most of it and its share, and the page faults over it; then, over every
frame, each phase's median and 99th percentile and its largest, and the page
faults' median and largest. A trace from before the instrument has none of
these columns and is said so. Nothing here takes a timing of its own.

B10 adds the tail's split where the trace has it (`tail_<phase>_ms`,
`vr_stall::TAIL_PHASES`, with `tail_phase`, `tail_kernel_ms`,
`tail_user_ms`, `available_physical_mb` and `commit_left_mb`): for a stall
in `tail`, its largest tail phase and the thread's time over the tail (a
tail the thread spent off the processor is a wait), the machine's memory,
and whether the simulation was held (the tick unchanged, no steps: paused).
"""

import argparse
import csv
import json
import sys
from pathlib import Path


TAIL_PHASES = ["memory", "row", "end_rest", "timer_submit", "timer_poll", "timer_harvest", "trace_gpu", "rest"]


def number(value):
    try:
        return float(value)
    except (TypeError, ValueError):
        return None


def percentile(values, share):
    ordered = sorted(values)
    if not ordered:
        return None
    return ordered[min(len(ordered) - 1, int(len(ordered) * share))]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--over", type=float, default=100.0)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    with args.trace.open(newline="", encoding="utf-8") as handle:
        reader = csv.DictReader(handle)
        columns = reader.fieldnames or []
        rows = list(reader)
    phases = [c[len("split_") : -len("_ms")] for c in columns if c.startswith("split_") and c.endswith("_ms")]
    if "interval_ms" not in columns or not phases:
        print(f"{args.trace}: no stall columns (a trace from before B7's instrument)")
        return 1
    tails = [p for p in TAIL_PHASES if f"tail_{p}_ms" in columns]
    stalls = []
    every = {p: [] for p in phases}
    every_tail = {p: [] for p in tails}
    faults = []
    last_tick = None
    for row in rows:
        tick = row.get("tick", "")
        held = tick != "" and tick == last_tick and number(row.get("steps")) in (0.0, None)
        last_tick = tick
        for p in tails:
            v = number(row.get(f"tail_{p}_ms"))
            if v is not None:
                every_tail[p].append(v)
        for p in phases:
            v = number(row.get(f"split_{p}_ms"))
            if v is not None:
                every[p].append(v)
        f = number(row.get("page_faults"))
        if f is not None:
            faults.append(f)
        interval = number(row.get("interval_ms"))
        if interval is None or interval <= args.over:
            continue
        split = {p: number(row.get(f"split_{p}_ms")) for p in phases}
        largest = max(((v, p) for p, v in split.items() if v is not None), default=(None, None))
        stalls.append(
            {
                "frame": int(row["frame"]),
                "tick": row.get("tick", ""),
                "interval_ms": interval,
                "phase": largest[1],
                "phase_ms": largest[0],
                "share": (largest[0] / interval) if largest[0] is not None and interval else None,
                "client_named": row.get("stall_phase", ""),
                "window_events": row.get("window_events", ""),
                "device_events": row.get("device_events", ""),
                "page_faults": f,
                "working_set_mb": number(row.get("working_set_mb")),
                "committed_mb": number(row.get("committed_mb")),
                "split": split,
                "held": held,
                "tail": {p: number(row.get(f"tail_{p}_ms")) for p in tails},
                "tail_phase": row.get("tail_phase", "") if tails else None,
                "tail_kernel_ms": number(row.get("tail_kernel_ms")),
                "tail_user_ms": number(row.get("tail_user_ms")),
                "available_physical_mb": number(row.get("available_physical_mb")),
                "commit_left_mb": number(row.get("commit_left_mb")),
            }
        )
    summary = {
        "trace": str(args.trace),
        "frames": len(rows),
        "over_ms": args.over,
        "stalls": stalls,
        "phases": {
            p: {"p50": percentile(v, 0.5), "p99": percentile(v, 0.99), "max": max(v) if v else None}
            for p, v in every.items()
        },
        "tail_phases": {
            p: {"p50": percentile(v, 0.5), "p99": percentile(v, 0.99), "max": max(v) if v else None}
            for p, v in every_tail.items()
        },
        "page_faults": {"p50": percentile(faults, 0.5), "max": max(faults) if faults else None},
    }
    print(f"{args.trace}: {len(rows)} frames, {len(stalls)} over {args.over:g} ms")
    for s in stalls:
        print(
            f"  frame {s['frame']} tick {s['tick']}: {s['interval_ms']:.1f} ms, most in {s['phase']} "
            f"({s['phase_ms']:.1f} ms, {100 * (s['share'] or 0):.0f}%), {s['window_events']} window and "
            f"{s['device_events']} device events, {s['page_faults']} page faults"
            + (", the simulation held" if s["held"] else "")
        )
        if s["tail_phase"]:
            t = s["tail"].get(s["tail_phase"])
            cpu = (
                f"; the thread ran {s['tail_kernel_ms'] + s['tail_user_ms']:.1f} ms of the tail "
                f"({s['tail_kernel_ms']:.1f} in the kernel)"
                if s["tail_kernel_ms"] is not None and s["tail_user_ms"] is not None
                else ""
            )
            memory = (
                f"; the machine {s['available_physical_mb']:.0f} MB free, {s['commit_left_mb']:.0f} MB of commit left"
                if s["available_physical_mb"] is not None and s["commit_left_mb"] is not None
                else ""
            )
            print(f"    tail: most in {s['tail_phase']} ({t if t is None else round(t, 1)} ms){cpu}{memory}")
    for p, q in summary["phases"].items():
        if q["max"] is not None:
            print(f"  {p:<14} p50 {q['p50']:8.3f}  p99 {q['p99']:8.3f}  max {q['max']:8.3f} ms")
    for p, q in summary["tail_phases"].items():
        if q["max"] is not None:
            print(f"  tail {p:<13} p50 {q['p50']:8.3f}  p99 {q['p99']:8.3f}  max {q['max']:8.3f} ms")
    print(f"  page faults a frame: p50 {summary['page_faults']['p50']}, max {summary['page_faults']['max']}")
    if args.out:
        args.out.write_text(json.dumps(summary, indent=2), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
