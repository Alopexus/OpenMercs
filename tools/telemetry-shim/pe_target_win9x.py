"""Retarget a freestanding PE32 DLL at Windows 95/98.

The available MSVC linker refuses a subsystem version below 5.01 (LNK4010) and
silently substitutes a modern one. Windows 98's loader checks those fields and
declines anything newer, so the linker's output cannot load on the guest as
built.

Everything that has to change lives in the optional header and is a fixed-width
integer. This rewrites those fields in place and reports every change, so the
retarget is visible rather than implied.

Usage:  python pe_target_win9x.py <file.dll> [--check]

--check reports without writing, and exits non-zero if the file still needs
retargeting.
"""
import struct
import sys

# DllCharacteristics bits a Windows 9x loader predates. Cleared so an old
# loader is never asked to interpret a flag defined after it shipped.
DLL_DYNAMIC_BASE = 0x0040
DLL_NX_COMPAT = 0x0100
DLL_NO_SEH = 0x0400
DLL_TERMINAL_SERVER_AWARE = 0x8000
CLEAR_MASK = (DLL_DYNAMIC_BASE | DLL_NX_COMPAT | DLL_NO_SEH
              | DLL_TERMINAL_SERVER_AWARE)


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    check_only = "--check" in sys.argv
    if len(args) != 1:
        print(__doc__)
        return 2

    path = args[0]
    with open(path, "rb") as handle:
        blob = bytearray(handle.read())

    if blob[:2] != b"MZ":
        print(f"{path}: not a PE image")
        return 2
    pe = struct.unpack_from("<I", blob, 0x3C)[0]
    if blob[pe:pe + 4] != b"PE\0\0":
        print(f"{path}: no PE signature")
        return 2
    opt = pe + 24
    magic = struct.unpack_from("<H", blob, opt)[0]
    if magic != 0x10B:
        print(f"{path}: not PE32; magic 0x{magic:04X}")
        return 2

    # (offset from the optional header, width, name, required value)
    fields = [
        (40, "H", "MajorOperatingSystemVersion", 4),
        (42, "H", "MinorOperatingSystemVersion", 0),
        (48, "H", "MajorSubsystemVersion", 4),
        (50, "H", "MinorSubsystemVersion", 0),
    ]

    changes = []
    for delta, fmt, name, want in fields:
        have = struct.unpack_from("<" + fmt, blob, opt + delta)[0]
        if have != want:
            changes.append((opt + delta, fmt, name, have, want))

    dllchar_off = opt + 70
    dllchar = struct.unpack_from("<H", blob, dllchar_off)[0]
    wanted_char = dllchar & ~CLEAR_MASK
    if wanted_char != dllchar:
        changes.append((dllchar_off, "H", "DllCharacteristics",
                        dllchar, wanted_char))

    subsystem = struct.unpack_from("<H", blob, opt + 68)[0]
    print(f"{path}")
    print(f"  subsystem            {subsystem} "
          f"({'GUI' if subsystem == 2 else 'other'})")
    for delta, fmt, name, _ in fields:
        print(f"  {name:<28} "
              f"{struct.unpack_from('<' + fmt, blob, opt + delta)[0]}")
    print(f"  DllCharacteristics           0x{dllchar:04X}")

    if not changes:
        print("  already targets Windows 9x; nothing to do")
        return 0

    if check_only:
        print(f"  NEEDS RETARGET: {len(changes)} field(s)")
        return 1

    for off, fmt, name, have, want in changes:
        struct.pack_into("<" + fmt, blob, off, want)
        print(f"  set {name}: {have} -> {want}")

    with open(path, "wb") as handle:
        handle.write(blob)
    print(f"  retargeted {len(changes)} field(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
