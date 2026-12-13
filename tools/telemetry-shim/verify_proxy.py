"""Verify a built proxy against the module it stands in for.

A proxy that loads but forwards incorrectly is worse than one that fails to
load, because the game will start and then misbehave in ways that look like
findings. Every check below has to pass before the DLL goes near the guest.

Usage:  python verify_proxy.py <built-proxy.dll> <original.dll>
"""
import struct
import sys


def parse(path):
    blob = open(path, "rb").read()
    pe = struct.unpack_from("<I", blob, 0x3C)[0]
    nsec = struct.unpack_from("<H", blob, pe + 6)[0]
    optsz = struct.unpack_from("<H", blob, pe + 20)[0]
    opt = pe + 24
    magic = struct.unpack_from("<H", blob, opt)[0]
    info = {
        "blob": blob,
        "base": struct.unpack_from("<I", blob, opt + 28)[0],
        "os": struct.unpack_from("<HH", blob, opt + 40),
        "subsys_ver": struct.unpack_from("<HH", blob, opt + 48),
        "subsystem": struct.unpack_from("<H", blob, opt + 68)[0],
        "dllchar": struct.unpack_from("<H", blob, opt + 70)[0],
    }
    dd = opt + (96 if magic == 0x10B else 112)
    info["exp_rva"], info["exp_size"] = struct.unpack_from("<II", blob, dd)
    secs = []
    s = pe + 24 + optsz
    for i in range(nsec):
        o = s + i * 40
        secs.append((struct.unpack_from("<I", blob, o + 12)[0],
                     struct.unpack_from("<I", blob, o + 8)[0],
                     struct.unpack_from("<I", blob, o + 20)[0]))
    info["secs"] = secs
    return info


def off(info, rva):
    for va, vsz, raw in info["secs"]:
        if va <= rva < va + vsz:
            return raw + (rva - va)
    return None


def exports(info):
    """Return {name: (ordinal, forward_target_or_None, function_rva)}."""
    blob = info["blob"]
    if not info["exp_rva"]:
        return {}
    e = off(info, info["exp_rva"])
    ordbase = struct.unpack_from("<I", blob, e + 16)[0]
    nnam = struct.unpack_from("<I", blob, e + 24)[0]
    afun, anam, aord = struct.unpack_from("<III", blob, e + 28)
    lo, hi = info["exp_rva"], info["exp_rva"] + info["exp_size"]
    out = {}
    for i in range(nnam):
        nrva = struct.unpack_from("<I", blob, off(info, anam) + i * 4)[0]
        o = off(info, nrva)
        name = blob[o:blob.index(b"\0", o)].decode("ascii")
        idx = struct.unpack_from("<H", blob, off(info, aord) + i * 2)[0]
        frva = struct.unpack_from("<I", blob, off(info, afun) + idx * 4)[0]
        target = None
        if lo <= frva < hi:            # inside the export directory: a forwarder
            fo = off(info, frva)
            target = blob[fo:blob.index(b"\0", fo)].decode("ascii")
        out[name] = (idx + ordbase, target, frva)
    return out


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    proxy_path, orig_path = sys.argv[1], sys.argv[2]
    proxy, orig = parse(proxy_path), parse(orig_path)
    pe_, oe_ = exports(proxy), exports(orig)

    failures = []

    def check(ok, label, detail=""):
        print(f"  [{'ok ' if ok else 'FAIL'}] {label}{detail}")
        if not ok:
            failures.append(label)

    print("proxy verification")
    check(proxy["os"] == (4, 0), "OS version 4.0", f"  got {proxy['os']}")
    check(proxy["subsys_ver"] == (4, 0), "subsystem version 4.0",
          f"  got {proxy['subsys_ver']}")
    check(proxy["subsystem"] == orig["subsystem"], "subsystem matches original",
          f"  {proxy['subsystem']} vs {orig['subsystem']}")
    check(proxy["dllchar"] == 0, "DllCharacteristics cleared",
          f"  0x{proxy['dllchar']:04X}")

    # A base collision with a game module would relocate that module and
    # invalidate every hardcoded address the instrument depends on.
    reserved = {0x10000000: "mercsw.dll", 0x20000000: "the original WAIL32"}
    collide = reserved.get(proxy["base"])
    check(collide is None, f"image base 0x{proxy['base']:08X} is unreserved",
          f"  collides with {collide}" if collide else "")

    check(len(pe_) == len(oe_), "export count matches",
          f"  {len(pe_)} vs {len(oe_)}")
    missing = sorted(set(oe_) - set(pe_))
    check(not missing, "every original export is present",
          f"  missing {len(missing)}: {missing[:4]}" if missing else "")
    extra = sorted(set(pe_) - set(oe_))
    check(not extra, "no unexpected exports",
          f"  extra {extra[:4]}" if extra else "")

    # Ordinals are assigned by the linker now that exports come from
    # dllexport rather than a .def. That is acceptable because mercsw.dll
    # imports all 42 of its audio functions by name, never by ordinal.
    bad_ord = [n for n in sorted(set(pe_) & set(oe_)) if pe_[n][0] != oe_[n][0]]
    print(f"  [note] {len(bad_ord)} ordinal(s) differ; imports are by name")

    # Exports must be real code, not loader forwarders. Forwarding was tried
    # first and failed on the guest: the image loaded standalone but the game,
    # which imports 42 names, could not bind. Explicit thunks replaced it, so a
    # forwarder reappearing here means the wrong .def was linked.
    fwd = [n for n, (_, t, _r) in pe_.items() if t is not None]
    check(not fwd, "no export is a loader forwarder",
          f"  {len(fwd)} are: {fwd[:4]}" if fwd else "")

    spans = [(va, vsz) for (va, vsz, _raw) in proxy["secs"]]
    outside = [n for n, (_, t, rva) in pe_.items()
               if t is None
               and not any(va <= rva < va + vsz for va, vsz in spans)]
    check(not outside, "every export resolves inside a section",
          f"  {len(outside)} do not: {outside[:4]}" if outside else "")

    # All thunks are generated into one run of .text, so a scattered set would
    # mean the wrong objects were linked.
    rvas = sorted(rva for _n, (_, t, rva) in pe_.items() if t is None)
    contiguous = bool(rvas) and (rvas[-1] - rvas[0]) < 0x8000
    check(contiguous, "thunks occupy one contiguous run",
          f"  span 0x{rvas[-1] - rvas[0]:X}" if rvas else "  none")

    print()
    if failures:
        print(f"FAILED: {len(failures)} check(s)")
        return 1
    print(f"all checks passed; {len(pe_)} exports backed by explicit thunks")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
