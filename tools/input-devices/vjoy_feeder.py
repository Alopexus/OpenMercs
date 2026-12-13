"""vJoy feeder: moves virtual joysticks the operating system sees.

The second layer of PLAN_FLIGHT_DEVICES.md's *Testing without sticks*: vJoy
(https://github.com/jshafer817/vJoy, v2.2.x) is a virtual HID joystick driver;
this script drives its devices through `vJoyInterface.dll` so the client's
device backend (and the census, `--probe input-census`) can be tried end to
end without a stick.

    python vjoy_feeder.py info
        Each vJoy device 1..16: whether it exists, its status, its axes,
        buttons and hats.
    python vjoy_feeder.py play <script> [--speed <x>]
        Plays an OpenMercs input script (the format MERCS_INPUT_SCRIPT and
        the census report share; see `crates/mercs-client/src/devices/
        script.rs`) on the vJoy devices its `device` lines name with
        `vjoy=<n>`. Devices without `vjoy=` are skipped.
    python vjoy_feeder.py trial <out-script> [--devices 1,2] [--hold <s>]
        Writes the trial's script for the named vJoy devices (every axis
        swept to -1, 0, +1 and back to centre, every button pressed and
        released, every hat round its eight directions), then plays it.
        The census run beside it records what the backend saw; the trial
        report compares the two (`check_trial.py`).
    python vjoy_feeder.py centre [--devices 1,2]
        Every axis centred, every button up, every hat centred.

The DLL: `C:\\Program Files\\vJoy\\x64\\vJoyInterface.dll` (installed with
the driver, so it matches it), else `VJOY_DLL=<path>` (the SDK's, from
`third_party/vJoy_SDK.zip`; never committed).

Axis values in a script run -1..1 and map onto vJoy's 1..0x8000; a hat is
c, n, ne, e, se, s, sw, w or nw (a discrete hat has only the four
cardinal directions, so a diagonal sent to one is sent as its first
letter's direction).
"""

import ctypes
import os
import sys
import time

AXES = [  # vJoy's eight axes, in its own (HID usage) order
    ("X", 0x30),
    ("Y", 0x31),
    ("Z", 0x32),
    ("Rx", 0x33),
    ("Ry", 0x34),
    ("Rz", 0x35),
    ("Slider", 0x36),
    ("Dial", 0x37),
]
HAT_DEGREES = {
    "c": None,
    "n": 0,
    "ne": 45,
    "e": 90,
    "se": 135,
    "s": 180,
    "sw": 225,
    "w": 270,
    "nw": 315,
}
DISCRETE = {"n": 0, "e": 1, "s": 2, "w": 3}
STATUS = ["own", "free", "busy", "missing", "unknown"]


def load():
    path = os.environ.get("VJOY_DLL") or r"C:\Program Files\vJoy\x64\vJoyInterface.dll"
    try:
        dll = ctypes.CDLL(path)
    except OSError as error:
        sys.exit(f"vjoy_feeder: cannot load {path}: {error} (set VJOY_DLL)")
    dll.GetVJDAxisMax.argtypes = [ctypes.c_uint, ctypes.c_uint, ctypes.POINTER(ctypes.c_long)]
    dll.GetVJDAxisMin.argtypes = [ctypes.c_uint, ctypes.c_uint, ctypes.POINTER(ctypes.c_long)]
    dll.SetAxis.argtypes = [ctypes.c_long, ctypes.c_uint, ctypes.c_uint]
    dll.SetBtn.argtypes = [ctypes.c_int, ctypes.c_uint, ctypes.c_ubyte]
    dll.SetContPov.argtypes = [ctypes.c_ulong, ctypes.c_uint, ctypes.c_ubyte]
    dll.SetDiscPov.argtypes = [ctypes.c_int, ctypes.c_uint, ctypes.c_ubyte]
    if not dll.vJoyEnabled():
        sys.exit("vjoy_feeder: vJoy is not enabled (driver missing or disabled)")
    return dll


class Device:
    """One vJoy device's shape, read from the driver."""

    def __init__(self, dll, rid):
        self.rid = rid
        self.exists = bool(dll.isVJDExists(rid))
        self.status = STATUS[min(dll.GetVJDStatus(rid), 4)]
        self.axes = []  # (name, usage, min, max)
        for name, usage in AXES:
            # 1 when present; an absent axis returns a negative error
            # (-10 on vJoy 2.2.2), which is not false.
            if dll.GetVJDAxisExist(rid, usage) > 0:
                lo, hi = ctypes.c_long(0), ctypes.c_long(0)
                dll.GetVJDAxisMin(rid, usage, ctypes.byref(lo))
                dll.GetVJDAxisMax(rid, usage, ctypes.byref(hi))
                self.axes.append((name, usage, lo.value, hi.value))
        self.buttons = max(dll.GetVJDButtonNumber(rid), 0)
        self.cont_hats = max(dll.GetVJDContPovNumber(rid), 0)
        self.disc_hats = max(dll.GetVJDDiscPovNumber(rid), 0)
        self.owner = dll.GetOwnerPid(rid) if self.exists else 0

    @property
    def hats(self):
        return self.cont_hats or self.disc_hats

    def describe(self):
        axes = ", ".join(f"{n}({lo}..{hi})" for n, _, lo, hi in self.axes) or "none"
        kind = "continuous" if self.cont_hats else "discrete" if self.disc_hats else "-"
        return (
            f"vJoy {self.rid}: {self.status}, owner pid {self.owner}; "
            f"{len(self.axes)} axes [{axes}]; {self.buttons} buttons; "
            f"{self.hats} hats ({kind})"
        )


def devices(dll):
    found = []
    for rid in range(1, 17):
        if dll.isVJDExists(rid):
            found.append(Device(dll, rid))
    return found


def acquire(dll, device):
    if device.status == "busy":
        sys.exit(f"vjoy_feeder: vJoy {device.rid} is owned by pid {device.owner}")
    if not dll.AcquireVJD(device.rid):
        sys.exit(f"vjoy_feeder: could not acquire vJoy {device.rid}")
    dll.ResetVJD(device.rid)


def set_axis(dll, device, index, value):
    if index >= len(device.axes):
        return False
    _, usage, lo, hi = device.axes[index]
    value = max(-1.0, min(1.0, value))
    raw = int(round(lo + (value + 1.0) / 2.0 * (hi - lo)))
    return bool(dll.SetAxis(raw, device.rid, usage))


def set_button(dll, device, index, down):
    if index >= device.buttons:
        return False
    return bool(dll.SetBtn(1 if down else 0, device.rid, index + 1))


def set_hat(dll, device, index, direction):
    if index >= device.hats:
        return False
    if device.cont_hats:
        degrees = HAT_DEGREES[direction]
        raw = 0xFFFFFFFF if degrees is None else degrees * 100
        return bool(dll.SetContPov(raw, device.rid, index + 1))
    raw = -1 if direction == "c" else DISCRETE[direction[0]]
    return bool(dll.SetDiscPov(raw, device.rid, index + 1))


def centre(dll, device):
    for index in range(len(device.axes)):
        set_axis(dll, device, index, 0.0)
    for index in range(device.buttons):
        set_button(dll, device, index, False)
    for index in range(device.hats):
        set_hat(dll, device, index, "c")


# ---- the script format (crates/mercs-client/src/devices/script.rs) ----


def parse_script(text):
    """(devices: {key: {attrs}}, events: [(t, op, key, args)])."""
    declared, events = {}, []
    for number, raw in enumerate(text.splitlines(), 1):
        line = raw.split("#", 1)[0].strip() if not raw.lstrip().startswith("device") else raw.strip()
        if not line:
            continue
        if line.startswith("device "):
            head, _, name = line.partition(' name="')
            words = head.split()
            attrs = {"name": name.rstrip('"')}
            for word in words[2:]:
                key, _, value = word.partition("=")
                attrs[key] = value
            declared[words[1]] = attrs
            continue
        words = line.split()
        try:
            t = float(words[0])
        except ValueError:
            sys.exit(f"vjoy_feeder: line {number}: no time: {raw!r}")
        events.append((t, words[1], words[2], words[3:]))
    events.sort(key=lambda e: e[0])
    return declared, events


def play(dll, text, speed=1.0):
    declared, events = parse_script(text)
    targets = {}
    for key, attrs in declared.items():
        if "vjoy" in attrs:
            device = Device(dll, int(attrs["vjoy"]))
            if not device.exists:
                sys.exit(f"vjoy_feeder: {key} names vJoy {device.rid}, which does not exist")
            acquire(dll, device)
            centre(dll, device)
            targets[key] = device
    if not targets:
        sys.exit("vjoy_feeder: no device in the script names a vJoy device (vjoy=<n>)")
    start = time.perf_counter()
    missed = 0
    for t, op, key, args in events:
        device = targets.get(key)
        if device is None:
            continue
        wait = start + t / speed - time.perf_counter()
        if wait > 0:
            time.sleep(wait)
        if op == "axis":
            ok = set_axis(dll, device, int(args[0]), float(args[1]))
        elif op == "button":
            ok = set_button(dll, device, int(args[0]), args[1] == "1")
        elif op == "hat":
            ok = set_hat(dll, device, int(args[0]), args[1])
        elif op in ("plug", "unplug"):
            ok = True  # a vJoy device cannot be unplugged from here
        else:
            sys.exit(f"vjoy_feeder: unknown op {op!r}")
        missed += 0 if ok else 1
    for device in targets.values():
        centre(dll, device)
        dll.RelinquishVJD(device.rid)
    print(f"vjoy_feeder: played {len(events)} events on {len(targets)} devices, {missed} refused")


def trial_script(found, hold):
    """Every control of each device moved in turn, `hold` seconds a step."""
    lines = ["# vjoy_feeder trial: every axis swept, every button, every hat round"]
    for device in found:
        lines.append(
            f"device vjoy{device.rid} kind=unknown axes={len(device.axes)} "
            f"buttons={device.buttons} hats={device.hats} vendor=1234 product=bead "
            f'vjoy={device.rid} name="vJoy Device"'
        )
    t = 0.5
    for device in found:
        key = f"vjoy{device.rid}"
        lines.append(f"{t:.3f} plug {key}")
        for index in range(len(device.axes)):
            for value in (-1.0, -0.5, 0.0, 0.5, 1.0, 0.0):
                lines.append(f"{t:.3f} axis {key} {index} {value}")
                t += hold
        for index in range(device.buttons):
            lines.append(f"{t:.3f} button {key} {index} 1")
            t += hold
            lines.append(f"{t:.3f} button {key} {index} 0")
            t += hold
        for index in range(device.hats):
            for direction in ("n", "ne", "e", "se", "s", "sw", "w", "nw", "c"):
                lines.append(f"{t:.3f} hat {key} {index} {direction}")
                t += hold
    lines.append(f"{t + 0.5:.3f} button vjoy{found[0].rid} 0 0")
    return "\n".join(lines) + "\n"


def option(args, name, default):
    if name in args:
        return args[args.index(name) + 1]
    return default


def chosen(dll, args):
    found = devices(dll)
    wanted = option(args, "--devices", None)
    if wanted:
        ids = {int(x) for x in wanted.split(",")}
        found = [d for d in found if d.rid in ids]
    if not found:
        sys.exit("vjoy_feeder: no vJoy device (configure one in vJoyConf)")
    return found


def main(args):
    if not args or args[0] in ("-h", "--help"):
        print(__doc__)
        return
    dll = load()
    command = args[0]
    if command == "info":
        n = ctypes.c_int(0)
        dll.GetNumberExistingVJD(ctypes.byref(n))
        print(f"vJoy version {dll.GetvJoyVersion():#x}, {n.value} devices")
        for device in devices(dll):
            print(device.describe())
    elif command == "centre":
        for device in chosen(dll, args):
            acquire(dll, device)
            centre(dll, device)
            dll.RelinquishVJD(device.rid)
    elif command == "play":
        with open(args[1], encoding="utf-8") as f:
            play(dll, f.read(), float(option(args, "--speed", "1")))
    elif command == "trial":
        found = chosen(dll, args)
        text = trial_script(found, float(option(args, "--hold", "0.15")))
        with open(args[1], "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        print(f"vjoy_feeder: trial script {args[1]}")
        play(dll, text)
    else:
        sys.exit(f"vjoy_feeder: unknown command {command!r}")


if __name__ == "__main__":
    main(sys.argv[1:])
