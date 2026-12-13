"""Stand in for OpenTrack's "UDP over network" output (ADR 0170).

Sends six little-endian doubles a packet, x, y, z (cm), yaw, pitch, roll
(degrees), as OpenTrack does, to 127.0.0.1:4242 by default. The client reads
them with MERCS_OPENTRACK=on (or the Controls page's head tracking row).
The signs are OpenTrack's (ADR 0170, *The axes' signs*): yaw + head turned
right, pitch + chin up, roll + tipped onto the left shoulder, x + moved
left, y + up, z + back. To move a head by hand, or tour each axis named,
use opentrack_head.py beside this.

    python opentrack_sender.py --yaw 30 --pitch -10 --seconds 3
    python opentrack_sender.py --sweep --seconds 6      # yaw swings +-40
    python opentrack_sender.py --yaw 25 --seconds 1 --garbage

It sends only to the loopback unless --to names another address; for a
loopback target it binds 127.0.0.1's ephemeral port and nothing else.
"""

import argparse
import math
import socket
import struct
import time


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--to", default="127.0.0.1:4242")
    parser.add_argument("--rate", type=float, default=120.0, help="packets a second")
    parser.add_argument("--seconds", type=float, default=3.0)
    parser.add_argument("--delay", type=float, default=0.0, help="seconds before the first packet")
    for axis in ("x", "y", "z", "yaw", "pitch", "roll"):
        parser.add_argument("--" + axis, type=float, default=0.0)
    parser.add_argument("--sweep", action="store_true", help="swing the yaw +-40 at 0.25 Hz")
    parser.add_argument("--garbage", action="store_true", help="send a short packet among the good")
    args = parser.parse_args()

    host, port = args.to.rsplit(":", 1)
    to = (host, int(port))
    sender = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    if host.startswith("127.") or host == "localhost":
        sender.bind(("127.0.0.1", 0))
    time.sleep(args.delay)
    start = time.monotonic()
    sent = 0
    while True:
        now = time.monotonic() - start
        if now >= args.seconds:
            break
        yaw = args.yaw + (40.0 * math.sin(2.0 * math.pi * 0.25 * now) if args.sweep else 0.0)
        packet = struct.pack("<6d", args.x, args.y, args.z, yaw, args.pitch, args.roll)
        sender.sendto(packet, to)
        if args.garbage and sent % 50 == 0:
            sender.sendto(b"not a pose", to)
        sent += 1
        time.sleep(1.0 / args.rate)
    print(f"opentrack_sender: {sent} packets to {args.to} over {args.seconds:.1f} s")


if __name__ == "__main__":
    main()
