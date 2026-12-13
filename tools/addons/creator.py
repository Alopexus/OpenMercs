"""Generate a new, offline creator repository from a verified extracted kit."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

here = Path(__file__).resolve().parent
sdk = here / ("mercs-addons.exe" if os.name == "nt" else "mercs-addons")
pin = json.loads((here / "sdk-pin.json").read_bytes())
if hashlib.sha256(sdk.read_bytes()).hexdigest() != pin["sha256"]:
    sys.exit("Use the matching CLI from the verified SDK.")
name, directory = sys.argv[1:]
dest = Path(directory)
dest.mkdir()
subprocess.run([sdk, "scaffold", name, dest / "package"], check=True, stdout=subprocess.DEVNULL)
for source, target in [("template/check.py", "check.py"), ("sdk-pin.json", "sdk-pin.json"),
                       ("template/workflow.yml.example", ".github/workflows/release.yml.example")]:
    out = dest / target
    out.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(here / source, out)
(dest / ".gitignore").write_text("dist/\n*.zip\n*.exe\n__pycache__/\n")
(dest / ".gitattributes").write_text("package/** -text\n")
(dest / "LICENSE.txt").write_text("Original sample only: CC0-1.0. Document rights to each replacement.\n")
(dest / "README.md").write_text(
    "# " + name + "\n\nEdit package/addon.json and the tint. Replace author, attribution and licence. "
    "Recalculate SHA-256 after editing payloads. Keep game and player files outside this repository.\n\n"
    "Run python check.py PATH_TO_SDK_CLI v1.0.0 [DEPENDENCY_ZIP ...] with the verified kit. "
    "Only dist/ contains review outputs. The workflow is an inert draft. Publication is disconnected.\n")
