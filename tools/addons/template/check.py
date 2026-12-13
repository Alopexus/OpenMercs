"""Rehearse a tagged release in a fresh profile without hosting or credentials."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import zipfile


def check(ok, error):
    if not ok:
        sys.exit(error)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


root = Path(__file__).resolve().parent
exe, tag, *deps = sys.argv[1:]
sdk = Path(exe).resolve()
pin = json.loads((root / "sdk-pin.json").read_bytes())
check(sha(sdk) == pin["sha256"], "SDK digest mismatch")
check(subprocess.check_output([sdk, "--version"], text=True).strip() == pin["version"], "SDK version mismatch")
with TemporaryDirectory() as tmp:
    work = Path(tmp)
    store = work / "store"
    env = dict(os.environ, MERCS_ADDONS_ROOT=str(store), MERCS_ADDONS_PROFILE="trial", MERCS_ADDONS_SAFE="0")

    def run(*args):
        return json.loads(subprocess.check_output([sdk, *args], env=env, timeout=30))

    package = root / "package"
    info = run("validate", package)
    check(tag == "v" + info["version"], "Tag must match manifest version")
    packed = work / "candidate.zip"
    other = work / "repeat.zip"
    for dest in (packed, other):
        check(run("pack", package, dest) == info == run("inspect", dest), "Package changed")
    check(packed.read_bytes() == other.read_bytes(), "Non-repeatable ZIP")
    with zipfile.ZipFile(packed) as z:
        expected = {"addon.json"} | {entry["path"] for entry in info["manifest"]["entries"]}
        check(z.testzip() is None and set(z.namelist()) == expected, "Unexpected ZIP contents")
    stock = run("snapshot")
    run("install", store, packed)
    check(run("snapshot") == stock, "Install changed activation")
    active = run("activate", store, "trial", *deps, packed)
    check(active == run("snapshot"), "Snapshot mismatch")
    check(run("rollback", store, "trial") == stock, "Rollback mismatch")
    out = root / "dist"
    out.mkdir(exist_ok=True)
    name = info["id"] + "-" + tag + ".zip"
    record = dict(id=info["id"], version=info["version"], tag=tag, digest=info["digest"],
                  sha256=sha(packed), size=packed.stat().st_size, name=name)
    for path, data in [(out / name, packed.read_bytes()), (out / (name + ".json"), json.dumps(record, sort_keys=True).encode())]:
        if path.exists():
            check(path.read_bytes() == data, "Changed release bytes. Increment the version.")
        else:
            with path.open("xb") as file:
                file.write(data)
    print(json.dumps(record, sort_keys=True))
