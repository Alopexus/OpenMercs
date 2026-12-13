"""Decode and validate a telemetry capture.

Reports the checks from docs/telemetry-record-format.md before anything else,
because a capture that fails them should not be interpreted at all. The most
load-bearing is the mission-second identity: it validates the address map and
the clock model at once, on every record.

Usage:  python decode.py <capture.bin> [--csv <out.csv>] [--records N]
"""
import collections
import struct
import sys

HEADER = "<8sIIiIIIf"
HEADER_SIZE = struct.calcsize(HEADER)

# Version 1 carried the clock, the boost timer and heat. Version 2 adds the
# position triple and both velocity triples. Both are decodable, because the
# first capture is version 1 and remains the only dynamic evidence for the
# clock model and the jump-fuel result.
RECORDS = {
    1: "<IIiiiiiBBHfff",
    2: "<IIiiiiiBBHffffffffffff",
    3: "<IIiiiiiBBH" + "f" * 12 + "ii" + "f" * 24,
    4: "<IIiiiiiBBH" + "f" * 12 + "iii" + "f" * 24,
    5: "<IIiiiiiBBH" + "f" * 12 + "iii" + "f" + "f" * 24,
    # Version 6 appends the reverse chain and changes nothing before it, so it
    # is version 5 plus a tail and every index below is shared. Versions 4 and
    # 5 both inserted, which is why the code below still branches on them.
    6: "<IIiiiiiBBH" + "f" * 12 + "iii" + "f" + "f" * 24
       + "iiii" + "BBBB" + "ffff" + "i" + "ffff" + "ii",
}

# Field indices into a version 6 record's appended tail.
V6 = {"raw_class": 50, "actor_flags": 51, "reverse_mode": 52,
      "reverse_state": 53, "reverse_direction": 54, "shortcut_forward": 55,
      "shortcut_reverse": 56, "reserved2": 57, "throttle_axis": 58,
      "throttle_axis_scale": 59, "commanded_target": 60,
      "commanded_current": 61, "speed_last_tick": 62, "speed_target": 63,
      "speed_current": 64, "speed_duration": 65, "top_speed_scale": 66,
      "ai_max_lifecycle_state": 67, "ai_state2_samples": 68}

# The control update's own constants, so the decoder can report the commanded
# value the way the original computes it rather than as a raw float.
THROTTLE_NEUTRAL = 0.015625          # 0x10087F48
THROTTLE_DEAD_ZONE = 0.00048828125   # 0x10087F3C, and it is one-sided

TICK_HZ = 1000000.0 / 5494.0        # 182.0167...
MISSION_DIVISOR = 181

REASONS = {0: "heartbeat", 1: "boost-charge", 2: "boost-control", 3: "heat",
           4: "mission-second", 5: "frame-delta", 6: "operator",
           7: "damage", 8: "reverse", 9: "speed-sign"}
STATUS = {0x1: "hooked", 0x2: "buffer", 0x4: "base-resolved", 0x8: "OVERFLOW"}

PREFERRED_BASE = 0x10000000


def report_reverse_chain(recs, check):
    """Walk the chain from the operator's input to the signed speed.

    The question is where a reverse acquires its sign. The original computes,
    in the control update at 0x1003A449:

        centred = movement->[0x4C] - 0.015625
        if centred < 1/2048:  centred = 0            # one-sided; kills negatives
        target  = centred * movement->[0xDB8]        # -> movement->[0x28]
        if actor->[0x84] == 2:                       # class 4 only, 0x10028BCE
            target = target / 2.0 * -1.0

    On those rules a Mech reaches no negative speed at all, and the project
    owner reports that one visibly reverses. So this report names the link that
    carries the sign rather than assuming any of them does. See
    docs/reference-runs/0005-the-reverse-capture.md.
    """
    g = V6
    print("\nreverse chain")

    classes = collections.Counter(r[g["raw_class"]] for r in recs)
    print(f"  actor raw class {dict(classes)}")
    check(set(classes) == {1},
          "the player Mech is raw class 1 throughout",
          f"  saw {sorted(classes)}")
    if 4 in classes:
        print("  FINDING: raw class 4 observed on a Mech. That alone explains")
        print("           reverse, because 0x10028BCE copies the reverse state")
        print("           into +0x84 for exactly that class.")

    flags = collections.Counter(r[g["actor_flags"]] & 0x1 for r in recs)
    print(f"  actor +0x14 bit 0x1 {dict(flags)}  (0 lets the drive block run)")

    for name in ("reverse_direction", "reverse_state", "reverse_mode"):
        vals = collections.Counter(r[g[name]] for r in recs)
        print(f"  {name:<18} {dict(sorted(vals.items()))}")

    reversing = [r for r in recs if r[g["reverse_direction"]]]
    print(f"  records with REVERSE_DIRECTION set: {len(reversing)} of {len(recs)}")

    mode2 = [r for r in recs if r[g["reverse_mode"]] == 2]
    if mode2:
        print(f"  FINDING: +0x84 reached 2 on {len(mode2)} record(s). The"
              " halve-and-negate")
        print("           is live for this Mech, and the class-4 line is"
              " reachable.")
    else:
        print("  +0x84 never reached 2, so the module's only negation never ran.")

    negative = [r for r in recs if r[g["speed_current"]] < 0.0]
    print(f"  records with a negative signed speed: {len(negative)}"
          f" of {len(recs)}")
    if negative:
        worst = min(r[g["speed_current"]] for r in negative)
        print(f"  most negative signed speed {worst:.6f}")
        # Which link already carries the sign at that moment.
        r = min(negative, key=lambda x: x[g["speed_current"]])
        centred = r[g["commanded_current"]] - THROTTLE_NEUTRAL
        print("  at that record:")
        print(f"    throttle axis        {r[g['throttle_axis']]:+.8f}")
        print(f"    axis scale           {r[g['throttle_axis_scale']]:+.8f}")
        print(f"    commanded target     {r[g['commanded_target']]:+.8f}")
        print(f"    commanded current    {r[g['commanded_current']]:+.8f}"
              f"   centred {centred:+.8f}")
        print(f"    dead zone would clamp centred to zero: "
              f"{centred < THROTTLE_DEAD_ZONE}")
        print(f"    top speed scale      {r[g['top_speed_scale']]:+.8f}")
        print(f"    speed target  +0x28  {r[g['speed_target']]:+.8f}")
        print(f"    speed current +0x2C  {r[g['speed_current']]:+.8f}")
        print(f"    REVERSE_DIRECTION    {r[g['reverse_direction']]}")
        print(f"    reverse state +0x88  {r[g['reverse_state']]}")
        print(f"    reverse mode  +0x84  {r[g['reverse_mode']]}")
        print("  the first link above that is already negative is where the")
        print("  sign enters; if none is, +0x2C has a writer outside this chain.")
    else:
        print("  no negative signed speed in this capture. If the operator did")
        print("  reverse during it, the reverse is not reaching +0x2C at all and")
        print("  the search moves to what the HUD reads instead.")

    # The centred throttle going negative is NOT by itself a finding: the
    # dead zone at 0x1003AFB4 is one-sided precisely so that it clamps those to
    # zero, and an idle throttle sits fractionally below neutral for long
    # stretches. What would be a finding is the clamp failing to catch one --
    # a negative centred value that still reached a negative speed target.
    below = [r for r in recs
             if r[g["commanded_current"]] - THROTTLE_NEUTRAL < 0.0]
    escaped = [r for r in below if r[g["speed_target"]] < 0.0]
    print(f"  records with the commanded throttle below neutral: {len(below)}"
          f", of which the dead zone failed to clamp: {len(escaped)}")
    if escaped:
        print("  FINDING: a negative centred throttle reached a negative speed")
        print("           target, so the dead zone at 0x1003AFB4 is not"
              " one-sided")
        print("           in the shipped build.")
    elif below:
        print("  (the one-sided dead zone clamped every one of them to exactly")
        print("   zero, which is the documented behaviour working)")

    # The non-player census. 0xDD4 is written only by the control update's
    # eight-way dispatch, and only mode 1's case writes 2, so a non-player
    # object observed there demonstrates the dispatch ran for it.
    ai_max = recs[-1][g["ai_max_lifecycle_state"]]
    ai_hits = recs[-1][g["ai_state2_samples"]]
    print(f"\n  non-player actors: highest lifecycle state {ai_max},"
          f" samples at state 2: {ai_hits}")
    if ai_hits:
        print("  the control update demonstrably runs for AI actors, which had")
        print("  only ever been the natural reading of an indirectly-reached")
        print("  function.")
    elif ai_max == 0:
        print("  no non-player actor left state 0. Either none was alive, or the")
        print("  control update does NOT run for them - which would be a finding")
        print("  against the reading in docs/behavior/mech-movement.md.")

    latched = sum(1 for r in recs
                  if r[g["shortcut_forward"]] or r[g["shortcut_reverse"]])
    print(f"  shortcut latches still set at physical-update entry: {latched}")
    print("  (a nonzero count means the control update had not yet consumed"
          " them,")
    print("   which is itself the update-ordering answer)")


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if not args:
        print(__doc__)
        return 2
    csv_path = None
    if "--csv" in sys.argv:
        csv_path = sys.argv[sys.argv.index("--csv") + 1]
    limit = None
    if "--records" in sys.argv:
        limit = int(sys.argv[sys.argv.index("--records") + 1])

    blob = open(args[0], "rb").read()
    if len(blob) < HEADER_SIZE:
        print("file is shorter than one header")
        return 1
    (magic, version, base, delta, recsize, status, start_tick,
     gravity) = struct.unpack_from(HEADER, blob, 0)
    magic = magic.rstrip(b"\0").decode("ascii", "replace")

    print("header")
    print(f"  magic              {magic}")
    print(f"  version            {version}")
    print(f"  module base        0x{base:08X}")
    print(f"  base delta         {delta:+d} (0x{delta & 0xFFFFFFFF:08X})")
    print(f"  implied preferred  0x{(base - delta) & 0xFFFFFFFF:08X}")
    print(f"  record size        {recsize}")
    print(f"  status             0x{status:04X} "
          f"[{', '.join(n for b, n in STATUS.items() if status & b) or 'none'}]")
    print(f"  start tick         {start_tick}")
    print(f"  per-map gravity    {gravity:.8f}")
    if gravity:
        print(f"  gravity multiplier {gravity / 0.0296:.3f}")

    ok = True

    def check(good, label, detail=""):
        nonlocal ok
        print(f"  [{'ok ' if good else 'FAIL'}] {label}{detail}")
        if not good:
            ok = False

    print("\nvalidation")
    check(magic == "M2MTLM", "magic recognised", f"  got {magic!r}")
    known = version in RECORDS
    check(known, "record version is known", f"  version {version}")
    if not known:
        return 1
    RECORD = RECORDS[version]
    RECORD_SIZE = struct.calcsize(RECORD)
    check(recsize == RECORD_SIZE, "record size agrees",
          f"  header {recsize}, decoder {RECORD_SIZE}")
    check(bool(status & 0x1), "hook installed")
    check(bool(status & 0x2), "buffer allocated")
    check(bool(status & 0x4), "module base resolved")
    check(not status & 0x8, "no buffer overflow")
    check((base - delta) & 0xFFFFFFFF == PREFERRED_BASE,
          "delta is against the documented preferred base")

    body = blob[HEADER_SIZE:]
    count = len(body) // RECORD_SIZE
    residue = len(body) - count * RECORD_SIZE
    check(residue == 0, "payload is a whole number of records",
          f"  {residue} trailing byte(s)")
    print(f"\n{count} records")
    if count == 0:
        return 0 if ok else 1

    recs = [struct.unpack_from(RECORD, body, i * RECORD_SIZE)
            for i in range(count)]

    # The single most load-bearing check: it validates the address map and the
    # clock model simultaneously, on every record.
    # The instrument samples from the per-Mech update, which the main loop runs
    # *before* the mission update recomputes mission_seconds. A record taken in
    # the frame where the tick count crosses a 181 boundary therefore carries
    # the previous frame's value. One behind is correct; anything else is not.
    exact = sum(1 for r in recs if r[4] == r[2] // MISSION_DIVISOR)
    lagged = sum(1 for r in recs if r[4] == r[2] // MISSION_DIVISOR - 1)
    check(exact + lagged == count,
          f"mission_seconds == adjusted_ticks // {MISSION_DIVISOR}, "
          "allowing one frame of lag",
          f"  {exact} exact, {lagged} lagged, "
          f"{count - exact - lagged} neither")

    mono = all(recs[i][0] <= recs[i + 1][0] for i in range(count - 1))
    check(mono, "raw tick counter is monotonic")

    span_ticks = recs[-1][0] - recs[0][0]
    span_missions = recs[-1][4] - recs[0][4]
    print("\nclock")
    print(f"  raw ticks spanned    {span_ticks}")
    print(f"  mission seconds      {span_missions}")
    print(f"  implied wall seconds {span_ticks / TICK_HZ:.3f}")
    if span_missions:
        ratio = span_ticks / span_missions
        print(f"  ticks per mission second  {ratio:.3f}  "
              f"(authored divisor {MISSION_DIVISOR})")
        drift = (TICK_HZ / MISSION_DIVISOR - 1.0) * 100.0
        print(f"  predicted mission clock drift {drift:+.3f}% vs wall clock")

    print("\nrecord reasons")
    for reason, n in sorted(collections.Counter(r[8] for r in recs).items()):
        print(f"  {REASONS.get(reason, reason):<16} {n}")

    print("\nboost charge")
    charges = [r[5] for r in recs]
    print(f"  range {min(charges)} .. {max(charges)}")
    rising = sum(1 for i in range(count - 1) if charges[i + 1] > charges[i])
    falling = sum(1 for i in range(count - 1) if charges[i + 1] < charges[i])
    print(f"  rising transitions {rising}, falling {falling}")
    if rising == 0 and falling > 0:
        print("  NOTE: charge never rose. Expected under a renderer whose frame")
        print("        deltas are mostly below four, since the recovery arm")
        print("        truncates `delta / 4` and the drain does not. Measured")
        print("        at 3.9% of nominal under DirectDraw and 61.3% under")
        print("        Glide; see docs/behavior/boost-timer.md.")
    # Not a boost mode. The field is the actor's lifecycle state, and a capture
    # should read 0 for the first six to eight seconds and 2 thereafter.
    modes = collections.Counter(r[6] for r in recs)
    print(f"  lifecycle state values {dict(modes)}")
    if modes and set(modes) - {0, 1, 2, 3, 4}:
        print("  NOTE: a state outside 0..4 was observed; the state machine in")
        print("        docs/behavior/boost-timer.md does not account for it.")
    ctrl = collections.Counter(r[7] for r in recs)
    print(f"  control byte values {dict(ctrl)}")

    print("\nheat")
    heats = [r[10] for r in recs]
    print(f"  range {min(heats):.3f} .. {max(heats):.3f}")
    diss = {round(r[12], 6) for r in recs}
    print(f"  dissipation per tick {sorted(diss)[:4]}")

    if version >= 2:
        print("\nposition")
        for axis, i in (("x", 13), ("y", 14), ("z", 15)):
            vals = [r[i] for r in recs]
            print(f"  {axis}  {min(vals):14.3f} .. {max(vals):14.3f}")
        print("velocity, as read by the update")
        for axis, i in (("x", 16), ("y", 17), ("z", 18)):
            vals = [r[i] for r in recs]
            print(f"  {axis}  {min(vals):14.6f} .. {max(vals):14.6f}")
        print("velocity, as written back")
        for axis, i in (("x", 19), ("y", 20), ("z", 21)):
            vals = [r[i] for r in recs]
            print(f"  {axis}  {min(vals):14.6f} .. {max(vals):14.6f}")
        same = sum(1 for r in recs
                   if r[16] == r[19] and r[17] == r[20] and r[18] == r[21])
        print(f"  the two triples agree on {same} of {count} records")

    if version >= 3:
        print("\nweapon")
        sel = collections.Counter(r[22] for r in recs)
        print(f"  selected slot values {dict(sorted(sel.items())[:8])}")
        # Version 4 inserted the weapon table index ahead of the accumulator.
        ri = 24 if version >= 4 else 23
        if version >= 4:
            wt = collections.Counter(x[23] for x in recs if x[23] >= 0)
            print(f"  weapon table index {dict(sorted(wt.items())[:8])}")
        cyc = [x[ri] for x in recs if x[ri] >= 0]
        if cyc:
            print(f"  recycle accumulator {min(cyc)} .. {max(cyc)}")
            resets = sum(1 for i in range(1, len(recs))
                         if recs[i][ri] >= 0 and recs[i - 1][ri] >= 0
                         and recs[i][ri] < recs[i - 1][ri])
            print(f"  accumulator resets (a shot fired) {resets}")
        else:
            print("  no weapon selected during the capture")

        print("\ndamage, per location 1..8")
        print(f"  {'loc':>4} {'armour front':>14} {'armour rear':>13} "
              f"{'internal':>12}")
        if version >= 5:
            print("\ngravity, sampled per record")
            g = collections.Counter(round(x[25], 8) for x in recs)
            for v, k in sorted(g.items()):
                print(f"  {v:.8f}  multiplier {v / 0.0296:.3f}  "
                      f"on {k} records")
            # Free fall measures it directly: with no thrust, vertical velocity
            # should lose exactly one gravity per tick.
            # Only unthrusted descent counts. The boost control byte being zero
            # excludes frames where jump thrust is commanded, which would
            # otherwise be differenced as if they were free fall.
            #
            # The divisor is the PREVIOUS record's frame delta, not the
            # difference of the tick counters. The instrument samples at the
            # per-Mech update's entry, so the velocity change observed between
            # records i-1 and i was produced by the integration in frame i-1 and
            # therefore used frame i-1's delta. Records are logged mostly
            # *because* the delta changed, so the two are unequal on almost
            # every pair, and dividing by the counter difference biases the
            # result upward — by 9 percent on the first Glide capture, while
            # staying invisible on the earlier DirectDraw ones whose deltas were
            # small and uniform.
            #
            # Adjacency is tested against the CURRENT record's delta, because
            # the counter advances by the delta the main loop computed for the
            # frame being entered. So `gap == delta[i]` means no frame went
            # unlogged between the two samples, while `delta[i-1]` is the value
            # the integration actually used. The two differ on nearly every
            # pair, which is exactly why the naive form is biased.
            #
            # With both applied the ratio is 1.0000 and every surviving sample
            # lands within three percent; the naive form put none of them there.
            falls, held = [], []
            for i in range(1, count):
                dt = recs[i - 1][3]
                dv = recs[i][17] - recs[i - 1][17]
                if dt <= 0 or recs[i][2] - recs[i - 1][2] != recs[i][3]:
                    continue
                if recs[i][17] >= -0.5 or recs[i - 1][17] >= -0.5:
                    continue
                (falls if recs[i][7] == 0 else held).append(-dv / dt)
            if falls:
                falls.sort()
                mid = falls[len(falls) // 2]
                logged = recs[0][25]
                print(f"  measured from free fall: {mid:.8f} per tick "
                      f"over {len(falls)} samples")
                if logged:
                    print(f"  ratio to the value the engine holds: "
                          f"{mid / logged:.4f}")
                # A descent that does not accelerate is the documented
                # directional branch, where vertical acceleration is zeroed
                # while falling with a direction selected.
                flat = sum(1 for f in falls if abs(f) < 1e-6)
                print(f"  descent samples with no acceleration at all: "
                      f"{flat} of {len(falls)}")
            else:
                print("  no unthrusted descent samples; nothing to measure")
            if held:
                print(f"  ({len(held)} descent samples discarded as thrusted)")

        d0 = 26 if version >= 5 else 25 if version >= 4 else 24
        for i in range(8):
            fa = [x[d0 + i] for x in recs]
            ra = [x[d0 + 8 + i] for x in recs]
            it = [x[d0 + 16 + i] for x in recs]
            print(f"  {i + 1:>4} {fa[0]:7.1f} ->{fa[-1]:6.1f} "
                  f"{ra[0]:6.1f} ->{ra[-1]:5.1f} "
                  f"{it[0]:6.1f} ->{it[-1]:5.1f}")
        total0 = sum(recs[0][d0 + i] + recs[0][d0 + 8 + i]
                     + recs[0][d0 + 16 + i] for i in range(8))
        total1 = sum(recs[-1][d0 + i] + recs[-1][d0 + 8 + i]
                     + recs[-1][d0 + 16 + i] for i in range(8))
        print(f"  total structure {total0:.1f} -> {total1:.1f} "
              f"(lost {total0 - total1:.1f})")

    if version >= 6:
        report_reverse_chain(recs, check)

    if csv_path:
        with open(csv_path, "w", newline="") as fh:
            fh.write("raw_a,raw_b,adj_ticks,frame_delta,mission_s,"
                     "boost_charge,boost_mode,control,reason,"
                     "heat,heat_in,dissipation\n")
            for r in recs[:limit] if limit else recs:
                fh.write(f"{r[0]},{r[1]},{r[2]},{r[3]},{r[4]},{r[5]},{r[6]},"
                         f"{r[7]},{REASONS.get(r[8], r[8])},"
                         f"{r[10]:.6f},{r[11]:.6f},{r[12]:.6f}\n")
        print(f"\nwrote {csv_path}")

    print()
    print("capture is usable" if ok else "CAPTURE FAILED VALIDATION")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
