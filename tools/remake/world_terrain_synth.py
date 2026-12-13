"""The world's hand-built terrain made anew (out1-world): the launcher.

    python tools/remake/world_terrain_synth.py blocks  <export dir> <markers dir> <scene>[,...]
    python tools/remake/world_terrain_synth.py concept <export dir> <markers dir> <terrain-1 packages> <new out dir>
    python tools/remake/world_terrain_synth.py build   <recipe.json> <export dir> <markers dir> <new out dir> [--only <poly>,...]
    python tools/remake/world_terrain_synth.py clay-jobs <build dir> <new out dir> [--only <first poly>,...]

Plain Python (numpy, scipy, numba, Pillow), no Blender: the fields are
grown here and Blender only packages and renders them. The parts are in
`tools/remake/terrain_synth/`; docs/world-assets/terrain-anew.md is the
account.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    command, rest = sys.argv[1], sys.argv[2:]
    if command == 'blocks':
        from terrain_synth import blocks
        sys.argv = [sys.argv[0]] + rest
        return blocks.main()
    if command == 'concept':
        from terrain_synth import concept
        return concept.main(rest)
    if command == 'build':
        from terrain_synth import build
        return build.main(rest)
    if command == 'clay-jobs':
        from terrain_synth import review
        return review.main(rest)
    print(__doc__)
    return 2


if __name__ == '__main__':
    sys.exit(main() or 0)
