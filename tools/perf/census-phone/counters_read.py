"""Mali's counters from a Perfetto trace, per second, beside the run's
frames. The trace is walked as protobuf wire format (no library): Trace
field 1 is a TracePacket; a packet's field 8 its timestamp (ns, boot
time), field 52 a GpuCounterEvent, whose field 2 is a sample (1 the
counter's id, 2 an integer value, 3 a double). Counter names come from
gpu-counters.txt (gpu_specs.py's list).

The trace's clock and the frame log's are matched by the best lag of the
GPU's active cycles against the frames' GPU busy, a second at a time.
    python -I counters_read.py <block run folder> [names.txt]
Prints a row a second: the frames' GPU busy, then the chosen counters,
summed (counts) or averaged (percentages) over the second."""
import csv
import struct
import sys
from collections import defaultdict
from pathlib import Path


def varint(b, i):
    v = s = 0
    while True:
        c = b[i]
        i += 1
        v |= (c & 0x7F) << s
        s += 7
        if c < 0x80:
            return v, i


def fields(b):
    i = 0
    while i < len(b):
        key, i = varint(b, i)
        f, t = key >> 3, key & 7
        if t == 0:
            v, i = varint(b, i)
        elif t == 1:
            v, i = b[i:i + 8], i + 8
        elif t == 2:
            n, i = varint(b, i)
            v, i = b[i:i + n], i + n
        elif t == 5:
            v, i = b[i:i + 4], i + 4
        else:
            raise ValueError(f"wire type {t}")
        yield f, t, v


def samples(trace):
    for f, t, packet in fields(trace):
        if f != 1 or t != 2:
            continue
        ts, event = None, None
        for pf, pt, pv in fields(packet):
            if pf == 8 and pt == 0:
                ts = pv
            elif pf == 52 and pt == 2:
                event = pv
        if ts is None or event is None:
            continue
        for ef, et, ev in fields(event):
            if ef != 2 or et != 2:
                continue
            cid, value = None, None
            for cf, ct, cv in fields(ev):
                if cf == 1 and ct == 0:
                    cid = cv
                elif cf == 2 and ct == 0:
                    value = float(cv)
                elif cf == 3 and ct == 1:
                    value = struct.unpack("<d", cv)[0]
            if cid is not None and value is not None:
                yield ts, cid, value


def main():
    run = Path(sys.argv[1])
    names_file = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(__file__).with_name("gpu-counters.txt")
    names = {}
    for line in names_file.read_text(encoding="utf-8").splitlines():
        parts = line.split("\t")
        if len(parts) >= 2 and parts[0].isdigit():
            names[int(parts[0])] = parts[1]
    trace = (run.parent / "counters.pftrace").read_bytes()
    per = defaultdict(lambda: defaultdict(list))
    t0 = None
    for ts, cid, value in samples(trace):
        t0 = ts if t0 is None else min(t0, ts)
        per[ts][cid].append(value)
    if not per:
        print("no counter samples")
        return 1
    secs = defaultdict(lambda: defaultdict(list))
    for ts, d in per.items():
        s = (ts - t0) // 1_000_000_000
        for cid, vs in d.items():
            secs[s][cid].extend(vs)
    ids = sorted({c for d in secs.values() for c in d})
    # The frames' GPU busy a second.
    rows = list(csv.DictReader(open(run / "frames.csv", encoding="utf-8")))[30:]
    f0 = float(rows[0]["seconds"])
    busy = defaultdict(list)
    frames = defaultdict(int)
    for r in rows:
        s = int(float(r["seconds"]) - f0)
        frames[s] += 1
        if r["gpu_busy_ms"]:
            busy[s].append(float(r["gpu_busy_ms"]))
    fb = {s: sum(v) / len(v) for s, v in busy.items()}
    # The lag that best matches the main phase's cycles a frame (id 443)
    # to the frames' GPU busy: uncapped, the GPU is busy every second, so
    # only the work a frame follows the frames' cost.
    main_cycles = {s: sum(d.get(443, [0.0])) for s, d in secs.items()}
    best, lag = None, 0
    span = max(secs) + 1
    for k in range(0, span):
        pairs = [(fb[s], main_cycles[s + k] / frames[s]) for s in fb if s + k in main_cycles and frames[s]]
        if len(pairs) < 20:
            continue
        xs, ys = zip(*pairs)
        mx, my = sum(xs) / len(xs), sum(ys) / len(ys)
        cov = sum((x - mx) * (y - my) for x, y in pairs)
        vx = sum((x - mx) ** 2 for x in xs) ** 0.5
        vy = sum((y - my) ** 2 for y in ys) ** 0.5
        r = cov / (vx * vy) if vx and vy else 0.0
        if best is None or r > best:
            best, lag = r, k
    print(f"trace {span} s, frames {len(fb)} s; lag {lag} s (correlation {best:.3f})")
    pct = {c for c in ids if "percentage" in names.get(c, "").lower() or "utilization" in names.get(c, "").lower()
           or names.get(c, "") == "Fragments per pixel"}
    head = ["s", "busy", "frames"] + [names.get(c, str(c))[:22] for c in ids]
    print("\t".join(head))
    out = []
    for s in sorted(fb):
        d = secs.get(s + lag, {})
        row = [str(s), f"{fb[s]:.1f}", str(frames[s])]
        for c in ids:
            vs = d.get(c, [])
            if not vs:
                row.append("")
            elif c in pct:
                row.append(f"{sum(vs) / len(vs):.1f}")
            else:
                # A count: per frame.
                row.append(f"{sum(vs) / max(frames[s], 1):.3g}")
        out.append(row)
        print("\t".join(row))
    with open(run / "counters-by-second.csv", "w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(head)
        w.writerows(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
