"""Combat frames (particles CPU above a threshold) against quiet ones, per flight."""
import csv
import sys


def f(v):
    try:
        return float(v)
    except (TypeError, ValueError):
        return 0.0


cols = ["cpu_particles_ms", "cpu_lit_ms", "cpu_cockpit_ms", "cpu_hud_ms", "cpu_gather_ms", "cpu_glows_ms", "gpu_busy_ms"]
for path in sys.argv[1:]:
    groups = {"combat": [], "quiet": []}
    with open(path, newline="") as fh:
        for r in csv.DictReader(fh):
            if int(r["frame"]) < 300 or int(r["steps"] or 0) == 0:
                continue
            g = "combat" if f(r["cpu_particles_ms"]) > 0.5 else "quiet"
            we = f(r["wait_end_ns"])
            groups[g].append((
                (f(r["end_done_ns"]) - we) / 1e6,
                (f(r["stepped_ns"]) - we) / 1e6,
                (f(r["composed_ns"]) - f(r["compose_ns"])) / 1e6,
                f(r["display_delta_ns"]) > 1.5 * 11111100,
                [f(r[c]) for c in cols],
            ))
    print("==", path)
    for g, xs in groups.items():
        n = len(xs)
        if not n:
            continue
        work = sorted(x[0] for x in xs)
        print(f"  {g:6s} frames {n:6d}  missed {100*sum(x[3] for x in xs)/n:5.1f}%  work p50 {work[n//2]:.2f} p95 {work[int(n*.95)]:.2f}"
              f"  step {sum(x[1] for x in xs)/n:.2f}  compose {sum(x[2] for x in xs)/n:.2f}  "
              + " ".join(f"{c.replace('cpu_','').replace('_ms','')} {sum(x[4][i] for x in xs)/n:.2f}" for i, c in enumerate(cols)))
