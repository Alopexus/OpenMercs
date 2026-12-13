"""Print a frame window of a flight trace, aggregated per N frames."""
import csv
import sys


def f(v):
    try:
        return float(v)
    except (TypeError, ValueError):
        return 0.0


path, lo, hi, step = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
cols = ["cpu_cockpit_ms", "cpu_hud_ms", "cpu_lit_ms", "cpu_gather_ms", "cpu_particles_ms", "gpu_busy_ms"]
buf = []
t0 = None
print("frame  sec  tick  steps  period  missed  compose " + " ".join(c.replace("cpu_", "").replace("_ms", "") for c in cols) + "  hud_m")
with open(path, newline="") as fh:
    for r in csv.DictReader(fh):
        fr = int(r["frame"])
        if t0 is None:
            t0 = f(r["wait_end_ns"])
        if fr < lo:
            continue
        if fr > hi:
            break
        buf.append(r)
        if len(buf) == step:
            n = len(buf)
            comp = sum(f(x["composed_ns"]) - f(x["compose_ns"]) for x in buf) / n / 1e6
            missed = sum(1 for x in buf if f(x["display_delta_ns"]) > 1.5 * 11111100)
            steps = sum(int(x["steps"] or 0) for x in buf)
            per = max(x["period_ns"] for x in buf)
            avg = [sum(f(x[c]) for x in buf) / n for c in cols]
            print(f"{buf[0]['frame']:>6} {(f(buf[0]['wait_end_ns'])-t0)/1e9:5.1f} {buf[0]['tick']:>6} {steps:5d} {per:>9} {missed:4d} {comp:7.2f} " + " ".join(f"{a:6.2f}" for a in avg) + f"  {buf[0]['hud_distance_m']}")
            buf = []
