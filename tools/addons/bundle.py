"""Stage only the allowlisted SDK files and test the extracted kit offline."""
from pathlib import Path
from tempfile import TemporaryDirectory
import hashlib
import re
import json
import subprocess
import sys
import zipfile

tools = Path(__file__).resolve().parent
docs = tools.parents[1] / "docs/addons"
exe, output = (Path(path).resolve() for path in sys.argv[1:])
if exe.name not in ("mercs-addons.exe", "mercs-addons"):
    raise SystemExit("pass the built release CLI and a new output ZIP")
version = subprocess.check_output([exe, "--version"], text=True).strip()
manifest = (tools.parents[1] / "crates/mercs-addons/Cargo.toml").read_text(encoding="utf-8")
declared = re.search(r'^version\s*=\s*"([^"]+)"', manifest, re.MULTILINE)
if not declared or version != "mercs-addons " + declared[1]:
    raise SystemExit("unexpected version " + version)
files = {p.name: p for p in (exe, tools / "smoke.py", tools / "golden.json", tools / "offline_plugin.py",
                            docs / "README.md", docs / "plugin-api.md")}
for name in ("samples/keel", "samples/prism", "samples/crosswind", "samples/wordmark", "samples/aurora", "samples/chirp", "samples/endurance", "samples/ridge",
             "failures/unsupported", "schemas"):
    for item in sorted((tools / name).iterdir()):
        if item.is_symlink() or item.suffix not in (".wav", ".json"):
            raise SystemExit("unexpected SDK file " + str(item))
        files[item.relative_to(tools).as_posix()] = item
for name in ("creator.py", "template/check.py", "template/workflow.yml.example"):
    files[name] = tools / name
with zipfile.ZipFile(output, "x", zipfile.ZIP_DEFLATED) as z:
    z.writestr("sdk-pin.json", json.dumps({"version": version, "sha256": hashlib.sha256(exe.read_bytes()).hexdigest()}))
    for name, item in files.items():
        z.write(item, name)
with TemporaryDirectory(prefix="openmercs-kit-") as tmp:
    with zipfile.ZipFile(output) as z:
        z.extractall(tmp)
    (Path(tmp) / exe.name).chmod(0o755)
    subprocess.run([sys.executable, "smoke.py"], cwd=tmp, check=True)
    project = Path(tmp) / "trial"
    subprocess.run([sys.executable, "creator.py", "trial.tint", project], cwd=tmp, check=True)
    for _ in range(2):
        subprocess.run([sys.executable, project / "check.py", Path(tmp) / exe.name, "v1.0.0"], cwd=tmp, check=True)
    subprocess.run([sys.executable, "offline_plugin.py", "--enable-offline-preview"], cwd=tmp, check=True)
print(output, hashlib.sha256(output.read_bytes()).hexdigest())
