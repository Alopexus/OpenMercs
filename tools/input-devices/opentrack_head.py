"""A head moved by hand, in place of OpenTrack and a tracker (ADR 0170).

Sends what OpenTrack's "UDP over network" output sends, so the game's head
tracking can be seen with no tracker: six little-endian doubles a packet,
x, y, z (centimetres) and yaw, pitch, roll (degrees), with OpenTrack's own
signs (read from its source; ADR 0170, *The axes' signs*):

    yaw   +  head turned right        x  +  head moved left
    pitch +  chin up                  y  +  head moved up
    roll  +  head tipped onto the     z  +  head moved back, away from
             left shoulder                  the screen

to 127.0.0.1:4242 (OpenTrack's default port; its default address is
192.168.0.2, set to 127.0.0.1 for this game), 120 packets a second
(OpenTrack 2026.1.0 sends 250, measured 2026-11-08). Python's
standard library only (tkinter for the window). Run the game with head
tracking on (Controls > "Head tracking", or MERCS_OPENTRACK=on), then:

    python opentrack_head.py            # the window: move the head by hand
    python opentrack_head.py --tour     # each axis in turn, both ways, named

**The window.** Drag on the pad with the left mouse button: left and right
turn the head, up and down tip the chin (the dot is where the head looks).
The wheel, or Q and E, tips the head onto a shoulder. The arrow keys lean
it (left, right, forward, back), Page Up and Page Down raise and lower it.
Space, the right button or Home brings the head back ahead. P pauses the
packets (the game eases home after half a second) and resumes them.
Closing the window, or Escape, stops the packets for good: the game eases
the view home.

**The tour** plays each axis to one side, holds it, comes back, then the
other side, naming each on the console as it starts, and what the game
should show; last it turns the head right, up and onto the left shoulder,
holds it, and stops sending there, as a tracker lost mid-turn: the game
holds the view half a second, then eases it home. --hold sets the
seconds held (3), --axes a few of yaw, pitch, roll, x, y, z, --delay the
seconds before it starts, --loop plays it until Ctrl+C.

It sends to the loopback only unless --to names another address, and binds
nothing but 127.0.0.1's ephemeral port for a loopback target (no firewall
prompt).
"""

import argparse
import math
import socket
import struct
import sys
import time

# OpenTrack's order in a packet.
AXES = ("x", "y", "z", "yaw", "pitch", "roll")

# What each axis's sign means as a player says it, and what the game shows.
SAID = {
    "yaw": (("turned RIGHT", "the view turns right"),
            ("turned LEFT", "the view turns left")),
    "pitch": (("chin UP", "the view looks up"),
              ("chin DOWN", "the view looks down")),
    "roll": (("tipped onto the LEFT shoulder",
              "cockpit and world tip clockwise (the horizon falls to the right); the HUD stays level"),
             ("tipped onto the RIGHT shoulder",
              "cockpit and world tip anticlockwise (the horizon falls to the left); the HUD stays level")),
    "x": (("moved LEFT", "the eye moves left: the cockpit's frame slides right across the view"),
          ("moved RIGHT", "the eye moves right: the cockpit's frame slides left")),
    "y": (("moved UP", "the eye rises: the dash drops in the view"),
          ("moved DOWN", "the eye sinks: the dash rises in the view")),
    "z": (("moved BACK", "the eye moves back: the cockpit's frame closes in round the view"),
          ("moved FORWARD", "the eye moves forward, towards the glass")),
}
UNITS = {"yaw": "degrees", "pitch": "degrees", "roll": "degrees", "x": "cm", "y": "cm", "z": "cm"}

# The tour's extremes: well inside the game's limits (135 to a side, 60 up,
# 50 down, 45 of roll, 30 cm of reach) and plain to see.
TOUR_EXTENT = {"yaw": 40.0, "pitch": 25.0, "roll": 20.0, "x": 15.0, "y": 10.0, "z": 15.0}
TOUR_ORDER = ("yaw", "pitch", "roll", "x", "y", "z")
# The tour's last pose, held when the packets stop (OpenTrack's signs:
# turned right, chin up, tipped onto the left shoulder).
LAST_POSE = {"yaw": 30.0, "pitch": 10.0, "roll": 10.0}


class Sender:
    """A UDP socket that sends OpenTrack's packet."""

    def __init__(self, to):
        host, port = to.rsplit(":", 1)
        self.to = (host, int(port))
        self.socket = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        if host.startswith("127.") or host == "localhost":
            self.socket.bind(("127.0.0.1", 0))
        self.sent = 0

    def send(self, pose):
        packet = struct.pack("<6d", *(float(pose[axis]) for axis in AXES))
        self.socket.sendto(packet, self.to)
        self.sent += 1

    def close(self):
        self.socket.close()


def centre():
    return {axis: 0.0 for axis in AXES}


def words(pose):
    """The pose as a player says it."""
    said = []
    for axis in AXES[3:] + AXES[:3]:
        value = pose[axis]
        if abs(value) < 0.5:
            continue
        name = SAID[axis][0 if value > 0 else 1][0]
        said.append(f"{name} {abs(value):.0f}{'' if UNITS[axis] == 'degrees' else ' cm'}")
    return ", ".join(said) if said else "ahead"


def ease(t):
    """Smoothstep, 0 to 1."""
    t = min(max(t, 0.0), 1.0)
    return t * t * (3.0 - 2.0 * t)


def tour_steps(axes, hold):
    """The tour as (axis, value, ramp, hold, ramp back, rest) steps."""
    for axis in axes:
        for sign in (1.0, -1.0):
            yield axis, sign * TOUR_EXTENT[axis], 0.6, hold, 0.6, 0.8


def play_tour(sender, axes, hold, rate, loop):
    step_seconds = 1.0 / rate
    print(f"opentrack_head: the tour, to {sender.to[0]}:{sender.to[1]}, {rate:.0f} packets a second; "
          "OpenTrack's signs (yaw + right, pitch + up, roll + left shoulder, x + left, y + up, z + back)")
    sys.stdout.flush()
    # A second ahead first, so the game sees a tracker before anything moves.
    _hold(sender, centre(), 1.0, step_seconds)
    number = 0
    while True:
        for number, (axis, value, ramp, held, back, rest) in enumerate(tour_steps(axes, hold), 1):
            name, shows = SAID[axis][0 if value > 0 else 1]
            unit = UNITS[axis]
            print(f"  {number:2}. {axis:5} {value:+5.0f} {unit:7}  {name} {abs(value):.0f} {unit}: {shows}")
            sys.stdout.flush()
            _ramp(sender, axis, 0.0, value, ramp, step_seconds)
            _hold(sender, {**centre(), axis: value}, held, step_seconds)
            _ramp(sender, axis, value, 0.0, back, step_seconds)
            _hold(sender, centre(), rest, step_seconds)
        if not loop:
            break
    # Last, a pose held off centre and the packets stopped there, as a
    # tracker lost mid-turn: the game holds it half a second, then eases home.
    final = {**centre(), **LAST_POSE}
    print(f"  {number + 1:2}. last  {words(final)}, held; then the packets stop here: "
          "the view holds it half a second, then eases home over about a second")
    sys.stdout.flush()
    _ramp_to(sender, centre(), final, 0.6, step_seconds)
    _hold(sender, final, hold, step_seconds)
    print("opentrack_head: the tour is over and the packets stop")
    print(f"opentrack_head: {sender.sent} packets sent")
    sys.stdout.flush()


def _ramp(sender, axis, start, end, seconds, step_seconds):
    _ramp_to(sender, {**centre(), axis: start}, {**centre(), axis: end}, seconds, step_seconds)


def _ramp_to(sender, start, end, seconds, step_seconds):
    began = time.monotonic()
    while True:
        t = (time.monotonic() - began) / seconds if seconds > 0 else 1.0
        k = ease(t)
        sender.send({axis: start[axis] + (end[axis] - start[axis]) * k for axis in AXES})
        if t >= 1.0:
            return
        time.sleep(step_seconds)


def _hold(sender, pose, seconds, step_seconds):
    began = time.monotonic()
    while time.monotonic() - began < seconds:
        sender.send(pose)
        time.sleep(step_seconds)


class Window:
    """The pad: the head moved by hand."""

    PAD = 360          # the pad's side, pixels
    YAW_SPAN = 90.0    # degrees to either side at the pad's edge
    PITCH_SPAN = 60.0  # degrees up or down at its top and bottom
    ROLL_STEP = 2.0    # degrees a wheel notch or key press
    MOVE_STEP = 1.0    # centimetres a key press

    def __init__(self, sender, rate, topmost):
        import tkinter as tk

        self.tk = tk
        self.sender = sender
        self.interval = max(1, int(round(1000.0 / rate)))
        self.pose = centre()
        self.paused = False
        self.closed = False
        self.root = tk.Tk()
        self.root.title("OpenTrack stand-in: head")
        self.root.attributes("-topmost", bool(topmost))
        self.root.resizable(False, False)
        self.canvas = tk.Canvas(self.root, width=self.PAD, height=self.PAD,
                                background="#10161c", highlightthickness=0)
        self.canvas.pack()
        self.status = tk.Label(self.root, anchor="w", justify="left", font=("Consolas", 9),
                               wraplength=self.PAD)
        self.status.pack(fill="x")
        help_text = ("drag: turn and tip the chin   wheel, Q/E: tip onto a shoulder\n"
                     "arrows: lean   PgUp/PgDn: up and down   Space/right button: ahead\n"
                     "P: pause the packets   Esc or close: stop (the game eases home)")
        tk.Label(self.root, text=help_text, anchor="w", justify="left",
                 font=("Consolas", 8), foreground="#555").pack(fill="x")
        self.canvas.bind("<B1-Motion>", self.drag)
        self.canvas.bind("<Button-1>", self.drag)
        self.canvas.bind("<Button-3>", lambda _e: self.recentre())
        self.root.bind("<MouseWheel>", self.wheel)
        for key, action in {
            "<KeyPress-q>": lambda: self.nudge("roll", self.ROLL_STEP),
            "<KeyPress-e>": lambda: self.nudge("roll", -self.ROLL_STEP),
            "<Left>": lambda: self.nudge("x", self.MOVE_STEP),
            "<Right>": lambda: self.nudge("x", -self.MOVE_STEP),
            "<Up>": lambda: self.nudge("z", -self.MOVE_STEP),
            "<Down>": lambda: self.nudge("z", self.MOVE_STEP),
            "<Prior>": lambda: self.nudge("y", self.MOVE_STEP),
            "<Next>": lambda: self.nudge("y", -self.MOVE_STEP),
            "<space>": self.recentre,
            "<Home>": self.recentre,
            "<KeyPress-p>": self.pause,
            "<Escape>": self.close,
        }.items():
            self.root.bind(key, lambda _e, action=action: action())
        self.root.protocol("WM_DELETE_WINDOW", self.close)
        self.draw()

    # --- the head moved -------------------------------------------------

    def drag(self, event):
        half = self.PAD / 2.0
        across = min(max((event.x - half) / half, -1.0), 1.0)
        down = min(max((event.y - half) / half, -1.0), 1.0)
        self.pose["yaw"] = round(across * self.YAW_SPAN, 1)       # right of centre: turned right
        self.pose["pitch"] = round(-down * self.PITCH_SPAN, 1)    # above centre: chin up
        self.draw()

    def wheel(self, event):
        # Wheel up tips the head onto the left shoulder (OpenTrack's +roll).
        self.nudge("roll", self.ROLL_STEP if event.delta > 0 else -self.ROLL_STEP)

    def nudge(self, axis, by):
        limit = 45.0 if axis == "roll" else 30.0
        self.pose[axis] = min(max(self.pose[axis] + by, -limit), limit)
        self.draw()

    def recentre(self):
        self.pose = centre()
        self.draw()

    def pause(self):
        self.paused = not self.paused
        self.draw()

    def close(self):
        self.closed = True
        self.root.destroy()

    # --- drawn and sent -------------------------------------------------

    def draw(self):
        c = self.canvas
        c.delete("all")
        side = self.PAD
        half = side / 2.0
        for i in range(1, 6):
            at = side * i / 6.0
            c.create_line(at, 0, at, side, fill="#1e2a33")
            c.create_line(0, at, side, at, fill="#1e2a33")
        c.create_line(half, 0, half, side, fill="#35505f")
        c.create_line(0, half, side, half, fill="#35505f")
        c.create_text(side - 4, half - 8, text="turn right", anchor="e", fill="#5d7f90", font=("Segoe UI", 8))
        c.create_text(4, half - 8, text="turn left", anchor="w", fill="#5d7f90", font=("Segoe UI", 8))
        c.create_text(half + 4, 4, text="chin up", anchor="nw", fill="#5d7f90", font=("Segoe UI", 8))
        c.create_text(half + 4, side - 4, text="chin down", anchor="sw", fill="#5d7f90", font=("Segoe UI", 8))
        x = half + self.pose["yaw"] / self.YAW_SPAN * half
        y = half - self.pose["pitch"] / self.PITCH_SPAN * half
        # The head's level through the dot: tipped onto the left shoulder,
        # the line's left end drops (the head's own left-right line).
        roll = math.radians(self.pose["roll"])
        dx, dy = 40 * math.cos(roll), 40 * math.sin(roll)
        colour = "#7a7a7a" if self.paused else "#5fd38a"
        c.create_line(x - dx, y + dy, x + dx, y - dy, fill=colour, width=3)
        c.create_oval(x - 6, y - 6, x + 6, y + 6, outline=colour, width=2)
        state = "PAUSED (no packets)" if self.paused else f"sending to {self.sender.to[0]}:{self.sender.to[1]}"
        numbers = "  ".join(f"{axis} {self.pose[axis]:+.1f}" for axis in AXES)
        self.status.configure(text=f"{state}\n{numbers}\nhead: {words(self.pose)}")

    def tick(self):
        if self.closed:
            return
        if not self.paused:
            self.sender.send(self.pose)
        self.root.after(self.interval, self.tick)

    def run(self):
        self.root.after(0, self.tick)
        self.root.mainloop()
        print(f"opentrack_head: the window closed and the packets stopped ({self.sender.sent} sent); "
              "the game eases the view home")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--to", default="127.0.0.1:4242")
    parser.add_argument("--rate", type=float, default=120.0, help="packets a second")
    parser.add_argument("--tour", action="store_true", help="each axis in turn, both ways, named")
    parser.add_argument("--hold", type=float, default=3.0, help="the tour's seconds at each extreme")
    parser.add_argument("--axes", default=",".join(TOUR_ORDER), help="the tour's axes, in order")
    parser.add_argument("--delay", type=float, default=0.0, help="seconds before the tour starts")
    parser.add_argument("--loop", action="store_true", help="play the tour until Ctrl+C")
    parser.add_argument("--not-on-top", action="store_true", help="the window may go behind the game")
    args = parser.parse_args()

    sender = Sender(args.to)
    try:
        if args.tour:
            axes = [a.strip().lower() for a in args.axes.split(",") if a.strip()]
            unknown = [a for a in axes if a not in TOUR_EXTENT]
            if unknown:
                parser.error(f"unknown axes {unknown}: name any of {', '.join(TOUR_ORDER)}")
            time.sleep(max(args.delay, 0.0))
            try:
                play_tour(sender, axes, max(args.hold, 0.1), args.rate, args.loop)
            except KeyboardInterrupt:
                print("opentrack_head: stopped; the game eases the view home")
        else:
            Window(sender, args.rate, not args.not_on_top).run()
    finally:
        sender.close()


if __name__ == "__main__":
    main()
