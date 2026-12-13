"""Add native libraries to an APK, stored (not deflated), as NativeActivity loads them.

    python -I add_lib.py <apk> <abi> <lib.so> [<lib.so> ...]

Each library goes in at lib/<abi>/<its file name>. The APK is changed in place;
zipalign runs after this, apksigner after that.
"""

import os
import sys
import zipfile


def main() -> int:
    if len(sys.argv) < 4:
        print(__doc__)
        return 2
    apk, abi, libs = sys.argv[1], sys.argv[2], sys.argv[3:]
    with zipfile.ZipFile(apk, "a") as archive:
        names = set(archive.namelist())
        for lib in libs:
            name = f"lib/{abi}/{os.path.basename(lib)}"
            if name in names:
                print(f"{name} is already in {apk}")
                return 1
            archive.write(lib, name, compress_type=zipfile.ZIP_STORED)
            print(f"added {name} ({os.path.getsize(lib)} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
