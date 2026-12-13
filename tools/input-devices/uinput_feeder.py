"""uinput feeder: virtual joysticks on Linux, for the device trial.

**Written but not yet run** (2026-10-31: no Linux machine on the night it
was written). The Linux twin of vjoy_feeder.py: every `device` line of an
OpenMercs input script becomes a uinput device of that shape (its axes as
ABS_X.., its buttons from BTN_TRIGGER on, its hats as ABS_HAT0X/Y..), with
the line's vendor and product, and the script's timed lines are played on
them, `plug` and `unplug` creating and destroying the device, so a replug
and two identical devices can be tried for real.

    python3 uinput_feeder.py play <script>
    python3 uinput_feeder.py trial <out-script> [--devices <spec>] [--hold <s>]

`trial` writes and plays the same sweep as vjoy_feeder.py's on devices
shaped by `--devices` (default `8x32x1,8x32x1`: two identical sticks of 8
axes, 32 buttons and a hat). Needs `python-evdev` (`pip install evdev`) and
write access to /dev/uinput (the `input` group, or a udev rule).
"""

import sys
import time

try:
    import evdev
    from evdev import ecodes as e
except ImportError:  # pragma: no cover - checked at run time
    evdev = None

AXES = ["ABS_X", "ABS_Y", "ABS_Z", "ABS_RX", "ABS_RY", "ABS_RZ", "ABS_THROTTLE", "ABS_RUDDER"]
HATS = [("ABS_HAT0X", "ABS_HAT0Y"), ("ABS_HAT1X", "ABS_HAT1Y"), ("ABS_HAT2X", "ABS_HAT2Y"), ("ABS_HAT3X", "ABS_HAT3Y")]
HAT_XY = {"c": (0, 0), "n": (0, -1), "ne": (1, -1), "e": (1, 0), "se": (1, 1), "s": (0, 1), "sw": (-1, 1), "w": (-1, 0), "nw": (-1, -1)}
RANGE = 32767


def button_codes(n):
    """BTN_TRIGGER.. (16 joystick buttons), then BTN_TRIGGER_HAPPY1.. (40)."""
    codes = list(range(e.BTN_TRIGGER, e.BTN_TRIGGER + 16)) + list(
        range(e.BTN_TRIGGER_HAPPY1, e.BTN_TRIGGER_HAPPY1 + 40)
    )
    if n > len(codes):
        sys.exit(f"uinput_feeder: at most {len(codes)} buttons")
    return codes[:n]


class Virtual:
    def __init__(self, key, attrs):
        self.key = key
        self.name = attrs.get("name", key)
        self.axes = [getattr(e, a) for a in AXES[: int(attrs.get("axes", 0))]]
        self.buttons = button_codes(int(attrs.get("buttons", 0)))
        self.hats = [(getattr(e, x), getattr(e, y)) for x, y in HATS[: int(attrs.get("hats", 0))]]
        self.vendor = int(attrs.get("vendor", "1234"), 16)
        self.product = int(attrs.get("product", "bead"), 16)
        self.device = None

    def plug(self):
        if self.device:
            return
        absinfo = [(a, evdev.AbsInfo(0, -RANGE, RANGE, 0, 0, 0)) for a in self.axes]
        for x, y in self.hats:
            absinfo += [(x, evdev.AbsInfo(0, -1, 1, 0, 0, 0)), (y, evdev.AbsInfo(0, -1, 1, 0, 0, 0))]
        caps = {e.EV_KEY: self.buttons, e.EV_ABS: absinfo}
        self.device = evdev.UInput(caps, name=self.name, vendor=self.vendor, product=self.product)

    def unplug(self):
        if self.device:
            self.device.close()
            self.device = None

    def write(self, kind, index, value):
        if not self.device:
            return
        if kind == "axis":
            self.device.write(e.EV_ABS, self.axes[index], int(round(float(value) * RANGE)))
        elif kind == "button":
            self.device.write(e.EV_KEY, self.buttons[index], int(value))
        elif kind == "hat":
            x, y = HAT_XY[value]
            self.device.write(e.EV_ABS, self.hats[index][0], x)
            self.device.write(e.EV_ABS, self.hats[index][1], y)
        self.device.syn()


def parse(text):
    declared, order, events = {}, [], []
    for raw in text.splitlines():
        line = raw.strip()
        if line.startswith("device "):
            head, _, name = line.partition(' name="')
            words = head.split()
            attrs = {"name": name.rstrip('"')}
            for w in words[2:]:
                k, _, v = w.partition("=")
                attrs[k] = v
            declared[words[1]] = attrs
            order.append(words[1])
            continue
        line = line.split("#", 1)[0].strip()
        if line:
            w = line.split()
            events.append((float(w[0]), w[1], w[2], w[3:]))
    events.sort(key=lambda x: x[0])
    return declared, order, events


def play(text):
    declared, order, events = parse(text)
    devices = {k: Virtual(k, declared[k]) for k in order}
    start = time.perf_counter()
    for t, op, key, args in events:
        wait = start + t - time.perf_counter()
        if wait > 0:
            time.sleep(wait)
        d = devices[key]
        if op == "plug":
            d.plug()
        elif op == "unplug":
            d.unplug()
        else:
            d.write(op, int(args[0]), args[1])
    time.sleep(0.5)
    for d in devices.values():
        d.unplug()
    print(f"uinput_feeder: played {len(events)} events on {len(devices)} devices")


def trial_script(spec, hold):
    lines = ["# uinput_feeder trial: every axis swept, every button, every hat round"]
    shapes = [tuple(int(n) for n in s.split("x")) for s in spec.split(",")]
    for n, (axes, buttons, hats) in enumerate(shapes):
        lines.append(
            f"device u{n} kind=stick axes={axes} buttons={buttons} hats={hats} "
            f'vendor=1234 product=bead name="OpenMercs Virtual Stick"'
        )
    t = 1.0
    for n in range(len(shapes)):
        lines.append(f"0.000 plug u{n}")
    for n, (axes, buttons, hats) in enumerate(shapes):
        for i in range(axes):
            for v in (-1.0, -0.5, 0.0, 0.5, 1.0, 0.0):
                lines.append(f"{t:.3f} axis u{n} {i} {v}")
                t += hold
        for i in range(buttons):
            lines.append(f"{t:.3f} button u{n} {i} 1")
            t += hold
            lines.append(f"{t:.3f} button u{n} {i} 0")
            t += hold
        for i in range(hats):
            for d in ("n", "ne", "e", "se", "s", "sw", "w", "nw", "c"):
                lines.append(f"{t:.3f} hat u{n} {i} {d}")
                t += hold
    # A replug of the last device, to see its identity come back.
    last = len(shapes) - 1
    lines.append(f"{t + 0.5:.3f} unplug u{last}")
    lines.append(f"{t + 2.0:.3f} plug u{last}")
    lines.append(f"{t + 2.5:.3f} button u{last} 0 1")
    lines.append(f"{t + 2.7:.3f} button u{last} 0 0")
    return "\n".join(lines) + "\n"


def main(args):
    if not args or args[0] in ("-h", "--help"):
        print(__doc__)
        return
    if evdev is None:
        sys.exit("uinput_feeder: needs python-evdev (pip install evdev)")
    if args[0] == "play":
        with open(args[1], encoding="utf-8") as f:
            play(f.read())
    elif args[0] == "trial":
        spec = args[args.index("--devices") + 1] if "--devices" in args else "8x32x1,8x32x1"
        hold = float(args[args.index("--hold") + 1]) if "--hold" in args else 0.15
        text = trial_script(spec, hold)
        with open(args[1], "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        play(text)
    else:
        sys.exit(f"uinput_feeder: unknown command {args[0]!r}")


if __name__ == "__main__":
    main(sys.argv[1:])
