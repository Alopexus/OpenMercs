"""Compare what the vJoy feeder sent with what the census saw.

    python check_trial.py <sent-script> <census-report>

Both files are OpenMercs input scripts (the census report's comment block
is skipped). For each device the feeder drove, the census device with the
same vendor and product whose recording matches it best is taken (every
vJoy device has one vendor and product, so with several the movements tell
them apart, and which census identity each vJoy device got is printed;
when several match equally, as a device whose controls are a superset of
another's does, the timing decides: see `pick_twins`), and for every
control the feeder moved: whether the census saw the same sequence of
values, in order (axes to within 0.002), how far off the values were, and
how late (each matched change's delay, less the smallest, so the two
programs' clocks need not agree). Controls the census saw that the feeder
never moved are listed too. Exit 0 when every sent control was seen.
"""

import sys

TOLERANCE = 0.002
# How much sooner than the typical delay a change may come and still be the
# sent one (seconds).
EARLY = 0.1


def parse(path):
    devices, order, events = {}, [], []
    with open(path, encoding="utf-8") as f:
        for raw in f:
            line = raw.strip()
            if line.startswith("device "):
                head, _, name = line.partition(' name="')
                words = head.split()
                attrs = {"name": name.rstrip('"')}
                for word in words[2:]:
                    k, _, v = word.partition("=")
                    attrs[k] = v
                devices[words[1]] = attrs
                order.append(words[1])
                continue
            line = line.split("#", 1)[0].strip()
            if not line:
                continue
            w = line.split()
            events.append((float(w[0]), w[1], w[2], w[3:]))
    return devices, order, events


def sequences(events, key):
    """{(kind, index): [(t, value)]}, consecutive repeats dropped."""
    out = {}
    for t, op, k, args in events:
        if k != key or op not in ("axis", "button", "hat"):
            continue
        index = int(args[0])
        value = args[1] if op == "hat" else float(args[1])
        seq = out.setdefault((op, index), [])
        if seq and seq[-1][1] == value:
            continue
        seq.append((t, value))
    return out


def same(a, b):
    if isinstance(a, str) or isinstance(b, str):
        return a == b
    return abs(a - b) <= TOLERANCE


def match(sent, seen, earliest=None):
    """Sent values found in order in seen: [(sent t, seen t, error)]. With
    `earliest`, a seen change counts only if it came at least that long
    after the sent one (in the census's clock less the feeder's), so a value
    the device passed through before the sweep (the feeder's reset puts
    every axis at -1 for a moment) is not taken for the sweep's."""
    pairs, j = [], 0
    for t, v in sent:
        while j < len(seen) and (
            not same(v, seen[j][1]) or (earliest is not None and seen[j][0] - t < earliest)
        ):
            j += 1
        if j == len(seen):
            break
        error = 0.0 if isinstance(v, str) else abs(v - seen[j][1])
        pairs.append((t, seen[j][0], error))
        j += 1
    return pairs


def pick_twins(sent_order, sent_devices, sent_events, seen_order, seen_devices, seen_events):
    """{sent key: census key or None}. The census device whose recording
    matches the most sent values; when several match as many (a device
    whose controls are a superset of another's, all swept alike: the 2026-11-06
    rig's HOSAS sticks match the single stick's sweep too), the one whose
    changes came at the clock offset the unambiguous devices show, since the
    two programs' clocks differ by one offset for every device. Returns the
    picks and that offset (the census's clock less the feeder's, plus the
    typical delay)."""
    best = {}
    for key in sent_order:
        d = sent_devices[key]
        twins = [
            k
            for k in seen_order
            if seen_devices[k].get("vendor") == d.get("vendor")
            and seen_devices[k].get("product") == d.get("product")
        ]
        sent_seq = sequences(sent_events, key)
        rows = []
        for k in twins:
            seen = sequences(seen_events, k)
            pairs = [p for c, v in sent_seq.items() for p in match(v, seen.get(c, []))]
            delays = sorted(b - a for a, b, _ in pairs)
            rows.append((len(pairs), delays[len(delays) // 2] if delays else 0.0, k))
        top = max((r[0] for r in rows), default=0)
        best[key] = [(m, k) for n, m, k in rows if n == top]
    unique = sorted(c[0][0] for c in best.values() if len(c) == 1)
    if unique:
        offset = unique[len(unique) // 2]
    else:
        offset = min((m for c in best.values() for m, _ in c if m >= 0), default=0.0)
    picks = {
        key: (min(c, key=lambda r: abs(r[0] - offset))[1] if c else None)
        for key, c in best.items()
    }
    return picks, offset


def main(sent_path, seen_path):
    sent_devices, sent_order, sent_events = parse(sent_path)
    seen_devices, seen_order, seen_events = parse(seen_path)
    print(f"sent: {sent_path}\nseen: {seen_path}\n")
    all_ok = True
    picked, offset = pick_twins(
        sent_order, sent_devices, sent_events, seen_order, seen_devices, seen_events
    )
    # A change seen sooner than this after it was sent is an earlier pass
    # through the same value, not the sent change (a sweep holds 0.15 s).
    earliest = offset - EARLY
    taken = [k for k in picked.values() if k is not None]
    if len(set(taken)) != len(taken):
        print(f"two sent devices were matched to one census device: {picked}\n")
        all_ok = False
    for key in sent_order:
        d = sent_devices[key]
        twins = [
            k
            for k in seen_order
            if seen_devices[k].get("vendor") == d.get("vendor")
            and seen_devices[k].get("product") == d.get("product")
        ]
        if not twins:
            print(f"{key}: no census device with vendor {d.get('vendor')} product {d.get('product')}")
            all_ok = False
            continue
        sent_seq = sequences(sent_events, key)
        other = picked[key]
        s = seen_devices[other]
        print(
            f"{key} (vJoy {d.get('vjoy')}: {d['axes']} axes, {d['buttons']} buttons, {d['hats']} hats) "
            f"-> census {other} {s['name']!r} identity {s.get('identity', other)}: "
            f"{s['axes']} axes, {s['buttons']} buttons, {s['hats']} hats seen"
        )
        if len(twins) > 1:
            print(f"  {len(twins)} census devices share its vendor and product: {twins}")
        seen_seq = sequences(seen_events, other)
        delays, worst = [], 0.0
        rows = []
        for control in sorted(sent_seq):
            want = sent_seq[control]
            got = seen_seq.get(control, [])
            pairs = match(want, got, earliest)
            ok = len(pairs) == len(want)
            all_ok &= ok
            delays += [b - a for a, b, _ in pairs]
            err = max((e for _, _, e in pairs), default=0.0)
            worst = max(worst, err)
            rows.append(
                f"  {control[0]} {control[1]}: {len(pairs)}/{len(want)} sent values seen in order"
                + (f", worst error {err:.5f}" if control[0] == "axis" else "")
                + ("" if ok else f"  MISSED (seen: {[v for _, v in got][:12]})")
            )
        print("\n".join(rows))
        extra = sorted(set(seen_seq) - set(sent_seq))
        for control in extra:
            values = [v for _, v in seen_seq[control]]
            print(f"  {control[0]} {control[1]}: seen but never sent, values {values[:6]}")
        if delays:
            base = min(delays)
            rel = sorted(1000 * (x - base) for x in delays)
            print(
                f"  {len(delays)} changes matched; delay beyond the quickest: "
                f"median {rel[len(rel) // 2]:.1f} ms, worst {rel[-1]:.1f} ms; worst axis error {worst:.5f}"
            )
        print()
    print("trial: every sent control was seen" if all_ok else "trial: some sent controls were NOT seen")
    return 0 if all_ok else 1


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sys.exit(main(sys.argv[1], sys.argv[2]))
