#!/usr/bin/env python3
"""A pass-through between one Wayland program and the desktop that asks the
program "are you alive" (xdg_wm_base.ping) on a fixed beat and times each
answer. A desktop puts up "not responding" when an answer takes about five
seconds; this shows how long a program leaves the question open, with nobody
at the desk to click on its window.

    linux-ping.py [--every 0.5] [--report FILE] -- program arguments...

The program is started with WAYLAND_DISPLAY naming the pass-through. Every
message is forwarded both ways as it is; the injected pings' answers are the
only thing held back from the desktop. The desktop's own pings pass through.
"""
import os
import socket
import struct
import subprocess
import sys
import threading
import time

BASE = 0x7F000000  # serials the desktop will not be using


class Link:
    def __init__(self, client, server):
        self.client, self.server = client, server
        self.to_client = threading.Lock()
        self.wm_bases = []
        self.sent = {}  # serial -> time sent
        self.answers = []  # (time sent, seconds to answer)
        self.next = BASE
        self.open = True

    @staticmethod
    def send(sock, data, fds):
        if fds:
            done = socket.send_fds(sock, [data], fds)
            for fd in fds:
                os.close(fd)
            data = data[done:]
        if data:
            sock.sendall(data)

    @staticmethod
    def messages(buffer):
        """Split whole messages off the front of buffer."""
        out, at = [], 0
        while len(buffer) - at >= 8:
            obj, word = struct.unpack_from("<II", buffer, at)
            size = word >> 16
            if size < 8 or len(buffer) - at < size:
                break
            out.append((obj, word & 0xFFFF, bytes(buffer[at : at + size])))
            at += size
        del buffer[:at]
        return out

    def from_client(self):
        buffer, held = bytearray(), []
        try:
            while True:
                data, fds, _, _ = socket.recv_fds(self.client, 65536, 64)
                if not data:
                    break
                buffer += data
                held += fds
                forward = bytearray()
                for obj, opcode, raw in self.messages(buffer):
                    # wl_registry.bind(name, "xdg_wm_base", version, new id)
                    if opcode == 0 and len(raw) == 36 and raw[16:28] == b"xdg_wm_base\0":
                        self.wm_bases.append(struct.unpack_from("<I", raw, 32)[0])
                    if obj in self.wm_bases and opcode == 3 and len(raw) == 12:
                        serial = struct.unpack_from("<I", raw, 8)[0]
                        began = self.sent.pop(serial, None)
                        if began is not None:
                            self.answers.append((began, time.monotonic() - began))
                            continue  # ours: the desktop never asked
                    forward += raw
                if forward:
                    self.send(self.server, bytes(forward), held)
                    held = []
        except OSError:
            pass
        self.close()

    def from_server(self):
        buffer, held = bytearray(), []
        try:
            while True:
                data, fds, _, _ = socket.recv_fds(self.server, 65536, 64)
                if not data:
                    break
                buffer += data
                held += fds
                forward = b"".join(raw for _, _, raw in self.messages(buffer))
                if forward:
                    with self.to_client:
                        self.send(self.client, forward, held)
                    held = []
        except OSError:
            pass
        self.close()

    def ping(self):
        if not self.open or not self.wm_bases:
            return
        serial, self.next = self.next, self.next + 1
        message = struct.pack("<III", self.wm_bases[-1], (12 << 16) | 0, serial)
        try:
            with self.to_client:
                self.sent[serial] = time.monotonic()
                self.client.sendall(message)
        except OSError:
            self.sent.pop(serial, None)

    def close(self):
        self.open = False
        for sock in (self.client, self.server):
            try:
                sock.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass


def main():
    arguments = sys.argv[1:]
    every, report = 0.5, None
    while arguments and arguments[0] != "--":
        if arguments[0] == "--every":
            every = float(arguments[1])
        elif arguments[0] == "--report":
            report = arguments[1]
        else:
            sys.exit(__doc__)
        arguments = arguments[2:]
    command = arguments[1:]
    if not command:
        sys.exit(__doc__)
    runtime = os.environ["XDG_RUNTIME_DIR"]
    real = os.path.join(runtime, os.environ.get("WAYLAND_DISPLAY", "wayland-0"))
    name = f"wayland-ping-{os.getpid()}"
    path = os.path.join(runtime, name)
    listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    listener.bind(path)
    listener.listen(8)
    links, start = [], time.monotonic()

    def accept():
        while True:
            try:
                client, _ = listener.accept()
            except OSError:
                return
            server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            server.connect(real)
            link = Link(client, server)
            links.append(link)
            threading.Thread(target=link.from_client, daemon=True).start()
            threading.Thread(target=link.from_server, daemon=True).start()

    def beat():
        while True:
            time.sleep(every)
            for link in list(links):
                link.ping()

    threading.Thread(target=accept, daemon=True).start()
    threading.Thread(target=beat, daemon=True).start()
    child = subprocess.Popen(command, env=dict(os.environ, WAYLAND_DISPLAY=name))
    code = child.wait()
    end = time.monotonic()
    listener.close()
    os.unlink(path)

    lines = [f"program exit {code} after {end - start:.1f} s; a ping every {every} s"]
    for n, link in enumerate(links):
        answers = sorted(link.answers)
        open_ones = sorted(link.sent.values())
        if not answers and not open_ones:
            lines.append(f"connection {n}: no shell bound, no pings")
            continue
        worst = max((took for _, took in answers), default=0.0)
        late = [(began, took) for began, took in answers if took >= 1.0]
        lines.append(
            f"connection {n}: {len(answers)} pings answered, the slowest in {worst:.3f} s; "
            f"{sum(1 for _, t in answers if t >= 5.0)} took 5 s or more; "
            f"{len(open_ones)} never answered"
        )
        # One line a silent spell: the first ping of a run of late ones waited longest.
        spell = None
        for began, took in late:
            if spell and began - spell[1] <= every * 1.5:
                spell = (spell[0], began, max(spell[2], took), spell[3] + 1)
            else:
                if spell:
                    lines.append(
                        f"  silent from {spell[0] - start:.1f} s for {spell[2]:.1f} s ({spell[3]} pings waited)"
                    )
                spell = (began, began, took, 1)
        if spell:
            lines.append(
                f"  silent from {spell[0] - start:.1f} s for {spell[2]:.1f} s ({spell[3]} pings waited)"
            )
        for began in open_ones[:1]:
            lines.append(f"  unanswered from {began - start:.1f} s to the end, {end - began:.1f} s")
    text = "\n".join(lines)
    print(text)
    if report:
        with open(report, "w") as out:
            out.write(text + "\n")
    sys.exit(code)


if __name__ == "__main__":
    main()
