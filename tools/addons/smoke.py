"""Run inside the SDK, or pass a release executable from a checkout."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import os
import subprocess
import sys
import zipfile

HERE = Path(__file__).resolve().parent
EXE = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else HERE / (
    "mercs-addons.exe" if os.name == "nt" else "mercs-addons"
)
GOLDEN = json.loads((HERE / "golden.json").read_bytes())


def run(*args, reject=False):
    proc = subprocess.run([EXE, *args], env=env, capture_output=True, timeout=20)
    if proc.returncode != (2 if reject else 0):
        raise RuntimeError((args, proc.returncode, proc.stderr))
    if not reject:
        return json.loads(proc.stdout)


if not __debug__:
    raise SystemExit("Run without Python optimization for smoke checks")

with TemporaryDirectory(prefix="openmercs-sdk-") as tmp:
    tmp = Path(tmp)
    root = tmp / "store"
    env = dict(os.environ, MERCS_ADDONS_ROOT=str(root), MERCS_ADDONS_PROFILE="test",
               MERCS_ADDONS_SAFE="0", MERCS_JOYSTICKS="off", MERCS_PAD="off")
    assert run("snapshot")["digest"] == "0" * 64
    run("validate", HERE / "failures/unsupported", reject=True)
    run("scaffold", "example.azure", tmp / "azure")
    run("validate", tmp / "azure")
    cosmetic = HERE / "samples" / "wordmark"
    assert run("validate", cosmetic)["class"] == "cosmetic"
    assert run("activate", root, "test", cosmetic)["digest"] == "0" * 64
    variant = run("activate",root,"beam",HERE / "samples" / "prism")
    assert variant["weapon.beam"]["name"] == "Prism" and variant["digest"] != "0"*64
    run("activate",root,"beam")
    run("forget-previous",root,"beam")
    run("remove",root,variant["packages"][0]["digest"])
    maps = tmp / "crosswind.zip"
    package = run("pack", HERE / "samples" / "crosswind", maps)
    assert package == run("inspect", maps)
    selected = run("activate", root, "test", maps)
    assert selected == run("snapshot")
    assert selected["digest"] == "d9ef7cd47de4d1da2a740ed46dd5a87a5a97431a2b04611559d7c7a3cc4f6cb5"
    assert set(selected["winners"]) == {"map.zcwf", "map.zcwt"}
    run("rollback", root, "test")
    run("forget-previous", root, "test")
    run("remove", root, package["digest"])
    keel = HERE / "samples/keel"
    packed = tmp / "keel.zip"
    assert run("pack", keel, packed)["class"] == "gameplay"
    assert run("activate", root, "test", packed)["winners"]["mech.variant.tbrzkeel"] == "studio.example.keel"
    assert run("snapshot")["digest"] != "0" * 64
    run("activate", root, "test")
    run("forget-previous", root, "test")
    run("remove", root, run("inspect", keel)["digest"])
    archives = []
    for name in ("aurora", "chirp", "endurance", "ridge"):
        folder = HERE / "samples" / name
        package = run("validate", folder)
        archive = tmp / (name + ".zip")
        assert run("pack", folder, archive) == package
        assert run("inspect", archive) == package
        assert run("install", root, archive) == package
        with zipfile.ZipFile(archive) as z:
            assert z.testzip() is None
        compressed = tmp / (name + "-deflate.zip")
        with zipfile.ZipFile(compressed, "x", zipfile.ZIP_DEFLATED) as z:
            for item in sorted(folder.iterdir(), reverse=True):
                z.write(item, item.name)
        assert run("inspect", compressed) == package
        archives.append(archive)
    status = run("activate", root, "test", *archives)
    assert status == GOLDEN == run("snapshot")
    run("activate", root, "test", *archives, archives[0], reject=True)
    assert run("status", root, "test") == status
    run("disable", root, "test", "studio.example.chirp")
    assert run("snapshot")["digest"] != status["digest"]
    assert run("rollback", root, "test") == status
    for bad in ("../x", "x\\y", "/x", "c:escape", "A.json", "aux.bin"):
        with zipfile.ZipFile(tmp / "bad.zip", "w") as z:
            z.writestr(bad, b"invalid")
        run("validate", tmp / "bad.zip", reject=True)
    for reason in ("symlink", "bomb", "case"):
        with zipfile.ZipFile(tmp / "attack.zip", "w", zipfile.ZIP_DEFLATED) as z:
            if reason == "symlink":
                item = zipfile.ZipInfo("link")
                item.create_system = 3
                item.external_attr = 0o120777 << 16
                z.writestr(item, b"secret")
            elif reason == "bomb":
                z.writestr("large", bytes(1024 * 1024))
            else:
                z.writestr("data", b"x")
                z.writestr("Data", b"y")
        run("validate", tmp / "attack.zip", reject=True)
    pin = status["packages"][0]["digest"]
    run("remove", root, pin, reject=True)
    missing = root / (pin + ".zip")
    missing.rename(tmp / "quarantine")
    run("snapshot", reject=True)
    env["MERCS_ADDONS_SAFE"] = "1"
    assert run("snapshot")["packages"] == []
    env["MERCS_ADDONS_SAFE"] = "0"
    run("install", root, archives[0])
    assert run("snapshot") == status
    run("activate", root, "test")
    run("forget-previous", root, "test")
    for package in status["packages"]:
        run("remove", root, package["digest"])
    run("remove", root, run("inspect", cosmetic)["digest"])
    assert not list(root.glob("*.zip"))
    assert run("snapshot")["packages"] == []
    print("SDK OK: eight samples, ZIP interoperability, launch snapshot, rollback, safe mode and removal")
