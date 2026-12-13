#!/bin/bash
# cockpit_rebake.sh <chassis dir> <layout.json> <out dir> <package dir>
#
# A chassis's cockpit laid out (`cockpit_layout.py`) and baked
# (`cockpit_bake.py`) headless, without renders, into `<out dir>/layout` and
# `<out dir>/bake`, then each of the package's four cockpit files compared
# byte for byte with the rebake's. The proof a change to the layout, the kit
# or the bake is a diffable step (docs/PLAN_ENHANCED_WORLD_AND_VR.md, B2):
# run it at the commit before the change and expect four "identical".
#
#     tools/remake/cockpit_rebake.sh <imports>/remake/catapult \
#         tools/remake/cockpits/catapult.json <fresh folder> assets/remake/catapult
#
# Blender is `$BLENDER`, else Blender 5.2's default install. Blender exits 0
# when a script raises, so a traceback in either log fails the run. Exits 1
# when anything differs or failed.
set -u
if [ $# -ne 4 ]; then
  echo "usage: $0 <chassis dir> <layout.json> <out dir> <package dir>" >&2
  exit 2
fi
chassis="$1"; layout_json="$2"; out="$3"; package="$4"
B="${BLENDER:-/c/Program Files/Blender Foundation/Blender 5.2/blender.exe}"
T="$(cd "$(dirname "$0")" && pwd -W)"
# The kit reads the designed grips from the checkout's own
# `imports/remake/cockpit-assets/` and, without them, builds plain grips and
# says nothing (a worktree has no `imports/`: copy the two files in).
for grip in Stick_meshy.glb Throttle_meshy.glb; do
  if [ ! -f "$T/../../imports/remake/cockpit-assets/$grip" ]; then
    echo "imports/remake/cockpit-assets/$grip is missing beside the tools" >&2
    exit 2
  fi
done
if [ -e "$out" ]; then
  echo "$out exists: give a fresh folder" >&2
  exit 2
fi
mkdir -p "$out"
L="$out/layout"; K="$out/bake"
status=0
"$B" -b --factory-startup --python "$T/cockpit_layout.py" -- \
  "$chassis" "$layout_json" "$L" --no-render > "$out/layout.log" 2>&1
n=$(grep -c Traceback "$out/layout.log")
echo "layout: $n tracebacks"
[ "$n" -eq 0 ] || status=1
"$B" -b --factory-startup --python "$T/cockpit_bake.py" -- \
  "$L" "$K" --no-render > "$out/bake.log" 2>&1
n=$(grep -c Traceback "$out/bake.log")
echo "bake: $n tracebacks"
[ "$n" -eq 0 ] || status=1
for f in cockpit.glb cockpit-ao.png cockpit-decals.png cockpit.json; do
  if [ ! -f "$K/$f" ]; then
    echo "$f: MISSING from the rebake"; status=1
  elif cmp -s "$package/$f" "$K/$f"; then
    echo "$f: identical"
  else
    echo "$f: DIFFERS"; status=1
  fi
done
exit $status
