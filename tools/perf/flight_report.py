"""A flight's frames from its frame log (`MERCS_FRAME_LOG`): how fast, and where it hitched.

    python -I tools/perf/flight_report.py [--from S] [--to S] [--hitches N] <frames.csv or run folder>...

One line a run: frames a second, the interval's median, 95th, 99th and worst,
the CPU's work (the frame's composing less its wait for the window's image)
and the GPU's busy time. Then the run's hitches: a frame that took at least
twice the median of the frames round it and at least `FLOOR` ms, with what
the frame's own figures say it was spent on. A mean hides these: one frame of
200 ms in a minute moves it by 0.05 ms.

Times are the flight's own, from its first logged frame. The first `SKIP`
seconds are left out (the loading's last uploads and the opening fade).
"""
import argparse
import csv
import statistics as st
from pathlib import Path

SKIP = 2.0
# A frame shorter than this is no hitch, whatever its neighbours took.
FLOOR = 25.0
# The frames each side a frame is judged against.
ROUND = 15


def number(row, key):
    try:
        return float(row.get(key) or 0.0)
    except ValueError:
        return 0.0


def read(path):
    path = path / "frames.csv" if path.is_dir() else path
    with path.open(encoding="utf-8", errors="replace", newline="") as f:
        rows = list(csv.DictReader(f))
    first = number(rows[0], "seconds") if rows else 0.0
    for r in rows:
        r["t"] = number(r, "seconds") - first
    return rows


def rank(values, share):
    values = sorted(values)
    return values[min(len(values) - 1, int(share * len(values)))]


def hitches(rows):
    """Each frame at least twice the median of its neighbours and `FLOOR` ms."""
    intervals = [number(r, "interval_ms") for r in rows]
    out = []
    for i, took in enumerate(intervals):
        near = intervals[max(0, i - ROUND):i] + intervals[i + 1:i + 1 + ROUND]
        if near and took >= FLOOR and took >= 2.0 * st.median(near):
            out.append((rows[i], took, st.median(near)))
    return out


def spent(row, took):
    """The largest of the frame's own parts, as "steps 143.0, draw 9.1"."""
    wait = number(row, "acquire_ms")
    parts = {
        "steps": number(row, "steps_ms"), "sound": number(row, "sound_ms"), "predraw": number(row, "predraw_ms"),
        "draw": number(row, "draw_ms") - wait, "image wait": wait, "present": number(row, "present_ms"),
        "GPU": number(row, "gpu_busy_ms"),
    }
    parts["outside the frame"] = took - number(row, "compose_ms") - parts["present"]
    top = sorted(parts.items(), key=lambda kv: -kv[1])[:3]
    return ", ".join(f"{k} {v:.1f}" for k, v in top if v > 0.5) + f"; {int(number(row, 'steps'))} ticks"


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from", dest="start", type=float, default=SKIP)
    p.add_argument("--to", dest="end", type=float, default=1e9)
    p.add_argument("--hitches", type=int, default=8, help="how many of a run's longest to list")
    p.add_argument("runs", nargs="+", type=Path)
    a = p.parse_args()
    for run in a.runs:
        if not (run / "frames.csv" if run.is_dir() else run).is_file():
            print(f"{run}: no frame log")
            continue
        rows = [r for r in read(run) if a.start <= r["t"] <= a.end]
        if len(rows) < 2:
            print(f"{run}: no frames")
            continue
        took = [number(r, "interval_ms") for r in rows]
        work = [number(r, "compose_ms") - number(r, "acquire_ms") for r in rows]
        gpu = [number(r, "gpu_busy_ms") for r in rows if r.get("gpu_busy_ms")]
        found = hitches(rows)
        name = run.name if run.is_dir() else f"{run.parent.name}/{run.name}"
        print(f"{name}: {len(rows)} frames, {1000 / st.mean(took):.1f} fps; interval median {st.median(took):.1f}, "
              f"p95 {rank(took, .95):.1f}, p99 {rank(took, .99):.1f}, worst {max(took):.1f} ms; CPU work {st.median(work):.1f}; GPU "
              + (f"{st.mean(gpu):.1f} (p95 {rank(gpu, .95):.1f})" if gpu else "not timed")
              + f"; {len(found)} hitches")
        for row, ms, near in sorted(found, key=lambda h: -h[1])[:a.hitches]:
            print(f"    at {row['t']:5.1f} s: {ms:6.1f} ms among {near:.1f} ({spent(row, ms)})")


if __name__ == "__main__":
    main()
