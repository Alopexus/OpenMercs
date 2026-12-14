"""Check Android libmain.so linkage without executing candidate code."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import zipfile


# Static bionic in a dynamically loaded library lacks process startup state.
# Its private, local symbols need not be present in the dynamic symbol table.
BIONIC = {
    "getauxval", "__libc_globals", "__bionic_clone", "__init_tcb",
    "__stack_chk_fail", "fread", "getaddrinfo",
}
MAIN = "lib/arm64-v8a/libmain.so"


def parse(report):
    if not re.search(rb"^\s*Machine:\s+AArch64\s*$", report, re.M):
        raise ValueError("expected AArch64 ELF")
    needed = set(re.findall(rb"\(NEEDED\)\s+Shared library: \[([^]]+)\]", report))
    tables = {}
    defined = set()
    table = None
    for line in report.splitlines():
        if line.startswith(b"Symbol table "):
            match = re.fullmatch(rb"Symbol table '(\.\w+)' contains (\d+) entries:", line)
            if not match or match[1] in tables:
                raise ValueError("unexpected ELF symbol table")
            table = match[1]
            tables[table] = [int(match[2]), 0]
        elif table and line.lstrip()[:1].isdigit():
            fields = line.split(None, 7)
            if len(fields) < 7 or fields[0] != b"%d:" % tables[table][1]:
                raise ValueError("unexpected ELF symbol row")
            tables[table][1] += 1
            if len(fields) == 8 and fields[6] != b"UND":
                name = fields[7].split(b"@", 1)[0].decode("ascii", errors="replace")
                if name in BIONIC:
                    defined.add(name)
    for name in (b".dynsym", b".symtab"):
        expected, seen = tables.get(name, (0, 0))
        if expected < 2 or seen != expected:
            raise ValueError("full unstripped ELF symbol tables required")
    return {"libc_needed": b"libc.so" in needed, "defined_bionic": sorted(defined)}


def require_dynamic(info):
    if not info["libc_needed"] or info["defined_bionic"]:
        raise ValueError("libmain.so must import libc.so without defining bionic symbols")


def inspect(data, readelf):
    result = subprocess.run(
        [readelf, "-W", "-h", "-d", "-s", "-"], input=data, capture_output=True, timeout=90
    )
    if result.returncode or result.stderr:
        raise ValueError("could not inspect Android ELF with NDK llvm-readelf")
    return parse(result.stdout)


def apk_library(apk):
    with zipfile.ZipFile(apk) as archive:
        if [name for name in archive.namelist() if name.endswith("/libmain.so")] != [MAIN]:
            raise ValueError("expected exactly one arm64 libmain.so")
        return archive.read(MAIN)


def check(apk, source, readelf):
    packed = apk_library(apk)
    if source is not None and packed != source.read_bytes():
        raise ValueError("APK libmain.so differs from build input")
    # Check the identical bytes once. Neither smoke nor release may strip first.
    info = inspect(packed, readelf)
    require_dynamic(info)
    return dict(info, sha256=hashlib.sha256(packed).hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("apk", type=Path)
    parser.add_argument("--source", type=Path, help="require exact unstripped build input")
    parser.add_argument("--readelf", type=Path, required=True)
    args = parser.parse_args()
    print(json.dumps(check(args.apk, args.source, args.readelf), sort_keys=True))
