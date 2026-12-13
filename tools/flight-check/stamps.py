"""Read the build id a program of the game carries (mercs_net::BUILD, "openmercs <version> <commit>[-dirty]").

    python -I stamps.py <exe> [<exe> ...]

Prints one line a program: "<name> <id>" ("none" when no stamp is in it, "several: a,b" when two differ), and
exits 0 when every program names one id and they are all the same, 1 otherwise.  A program given as
name=path is printed under that name.
"""

import os
import re
import sys

PATTERN = re.compile(rb"openmercs [0-9]+\.[0-9]+\.[0-9]+ (?:[0-9a-f]{7,10}(?:-dirty)?|nogit)")


def stamp_of(path):
    with open(path, "rb") as handle:
        found = sorted({m.decode() for m in PATTERN.findall(handle.read())})
    return found


def main(arguments):
    if not arguments:
        print(__doc__)
        return 2
    ids = []
    for argument in arguments:
        name, _, path = argument.partition("=") if "=" in argument else (None, None, argument)
        name = name or os.path.basename(path)
        found = stamp_of(path)
        if len(found) == 1:
            print(f"{name} {found[0]}")
            ids.append(found[0])
        else:
            print(f"{name} " + ("none" if not found else "several: " + ", ".join(found)))
            ids.append(None)
    return 0 if ids and None not in ids and len(set(ids)) == 1 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
