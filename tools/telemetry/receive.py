"""Receive and decode OpenMercs motion telemetry (ADR 0202, docs/telemetry.md).

A reader of both formats the game sends: its own OpenMercs packet (magic
"OMTL") and SimHub's external sim feed, laid out by a SimHub definition
(tools/simhub/OpenMercs.simdef by default). It binds 127.0.0.1 unless told
otherwise, prints a summary when the packets stop, and can write every
packet to a CSV file.

    python -I tools/telemetry/receive.py --port 47160 --csv out.csv
    python -I tools/telemetry/receive.py --simdef path/to/OpenMercs.simdef

Standard library only.
"""
import argparse
import csv
import json
import os
import socket
import struct
import sys
import time

MAGIC = b"OMTL"
OPENMERCS = struct.Struct("<4sHHQdII21fBBBB5If")
OPENMERCS_FIELDS = (
    "magic version length sequence time tick flags "
    "yaw pitch roll yaw_rate pitch_rate roll_rate surge sway heave "
    "forward right up speed hud_kph throttle legs_heading torso_twist heat jump_fuel tons damage "
    "hit_side footfalls hits landings "
    "footfalls_total hits_total landings_total falls_total shots_total nearest_blast"
).split()
FLAGS = ("running", "on_ground", "jets", "falling", "shut_down", "destroyed", "cockpit", "reverse", "has_jets")

SIMHUB_HEADER = struct.Struct("<IIHHQBQBBQBBBBdI")
# SimHub's own names (its ExternalSims.Fields.TelemetryHeader, SimHub 9.13.5; ADR 0202).
SIMHUB_HEADER_FIELDS = ("game_signature telemetry_signature major minor emitter packet_id counter "
                        "session_running session_paused session is_replay user_in_control "
                        "ai_in_control is_spectator session_seconds discontinuities").split()
FLOAT32 = {"YawRateDegreesPerSecond", "PitchRateDegreesPerSecond", "RollRateDegreesPerSecond",
           "LocalSurgeMs2", "LocalSwayMs2", "LocalHeaveMs2", "LocalVelocityForwardMps",
           "LocalVelocityLateralMps", "LocalVelocityUpMps", "SpeedKmh", "GroundSpeedKmh", "EngineRpm",
           "EngineMaxRpm", "Throttle"} | {"SuspensionVelocity%sMps" % c for c in
                                          ("FrontLeft", "FrontRight", "RearLeft", "RearRight")}
BYTE = {"EngineStarted", "EngineIgnitionOn", "FlightIsOnGround"}
UINT16 = {"TyreContactSurface%s" % c for c in ("FrontLeft", "FrontRight", "RearLeft", "RearRight")}


def simhub_layout(path):
    with open(path, encoding="utf-8-sig") as fh:
        definition = json.load(fh)
    names = [f["FieldType"] for f in definition["TelemetryDefinition"]["Fields"]]
    codes = ""
    for name in names:
        codes += "f" if name in FLOAT32 else "B" if name in BYTE else "H" if name in UINT16 else "?"
    if "?" in codes:
        sys.exit("%s: a field this reader does not know" % path)
    return names, struct.Struct("<" + SIMHUB_HEADER.format[1:] + codes)


def decode_openmercs(data):
    if len(data) < OPENMERCS.size or data[:4] != MAGIC:
        return None
    values = dict(zip(OPENMERCS_FIELDS, OPENMERCS.unpack_from(data)))
    if values["version"] != 1 or values["length"] != OPENMERCS.size:
        return None
    del values["magic"]
    for bit, name in enumerate(FLAGS):
        values[name] = (values["flags"] >> bit) & 1
    return values


def decode_simhub(data, names, layout):
    if len(data) != layout.size:
        return None
    values = layout.unpack(data)
    out = dict(zip(SIMHUB_HEADER_FIELDS, values[:len(SIMHUB_HEADER_FIELDS)]))
    out.update(zip(names, values[len(SIMHUB_HEADER_FIELDS):]))
    return out


def main(argv):
    here = os.path.dirname(os.path.abspath(__file__))
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bind", default="127.0.0.1", help="the address to listen on (127.0.0.1)")
    parser.add_argument("--port", type=int, default=47160)
    parser.add_argument("--format", choices=("auto", "openmercs", "simhub"), default="auto")
    parser.add_argument("--simdef", default=os.path.join(here, "..", "simhub", "OpenMercs.simdef"))
    parser.add_argument("--csv", help="write every packet here")
    parser.add_argument("--idle", type=float, default=10.0,
                        help="stop this many seconds after the last packet (10)")
    parser.add_argument("--wait", type=float, default=600.0,
                        help="stop if no packet comes in this many seconds (600)")
    parser.add_argument("--ready", help="write this file once listening")
    args = parser.parse_args(argv)

    names, layout = simhub_layout(args.simdef)
    sock = socket.socket(socket.AF_INET6 if ":" in args.bind else socket.AF_INET, socket.SOCK_DGRAM)
    sock.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4 << 20)
    sock.bind((args.bind, args.port))
    sock.settimeout(0.5)
    print("receive: listening on %s:%d" % (args.bind, args.port), flush=True)
    if args.ready:
        open(args.ready, "w").write("listening\n")

    packets, rejected, gaps = [], 0, 0
    last_sequence = None
    started = time.monotonic()
    last_at = None
    while True:
        now = time.monotonic()
        if last_at is None and now - started > args.wait:
            break
        if last_at is not None and now - last_at > args.idle:
            break
        try:
            data, _ = sock.recvfrom(65536)
        except socket.timeout:
            continue
        except ConnectionResetError:
            continue
        last_at = time.monotonic()
        decoded = None
        if args.format in ("auto", "openmercs"):
            decoded = decode_openmercs(data)
        if decoded is None and args.format in ("auto", "simhub"):
            decoded = decode_simhub(data, names, layout)
        if decoded is None:
            rejected += 1
            continue
        sequence = decoded.get("sequence", decoded.get("counter"))
        if last_sequence is not None and sequence != last_sequence + 1:
            gaps += 1
        last_sequence = sequence
        decoded["received"] = last_at - started
        packets.append(decoded)
    sock.close()

    print("receive: %d packets decoded, %d rejected, %d sequence gaps" % (len(packets), rejected, gaps))
    if not packets:
        return 1
    if args.csv:
        with open(args.csv, "w", newline="", encoding="utf-8") as fh:
            writer = csv.DictWriter(fh, fieldnames=list(packets[0].keys()))
            writer.writeheader()
            writer.writerows(packets)
    keys = [k for k, v in packets[0].items() if isinstance(v, (int, float)) and k != "received"]
    for key in keys:
        column = [p[key] for p in packets]
        changes = sum(1 for a, b in zip(column, column[1:]) if a != b)
        print("  %-32s min %12.4f  max %12.4f  changes %6d" % (key, min(column), max(column), changes))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
