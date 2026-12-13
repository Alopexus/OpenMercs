#!/bin/sh
# Copy the remade world packages onto the Mac, into the repository's
# imports/remake/world/packages, where a plain ./target/release/mercs-client
# finds them with no lever (world_assets::roots; the owner's word,
# 2026-11-30). imports/ is ignored by git; nothing here is committed.
#
#   copy-world-packages.sh <world-packages folder or -> [extra root ...]
#
# <world-packages folder> is a packaged build's numbered roots, copied as
# they are (the set the PC and the phone fly: a flight package's
# world-packages folder); "-" for none. Each
# extra root (a folder holding packages, usually .../<run>/packages) is
# added after them, numbered on and named by its run, as package-client.ps1
# and tools/android/push-bundled.sh name it. The phone's set:
#
#   copy-world-packages.sh <share>/.../<flight-package>/world-packages \
#     <share>/imports/remake/world/world-remake/wol-anew/lods-5/packages
#
# fly-mac.sh's three, with no package at hand:
#
#   s=<share>/imports/remake/world
#   copy-world-packages.sh - $s/l12/lods-sig2-20261021/packages \
#     $s/l12/lods-20261021/packages $s/l11/lods-2026-10-25b/packages
#
# The roots' order is their precedence: the first package of a name and key
# wins. An existing copy is refused unless REPLACE=1.
set -eu
[ $# -ge 1 ] || { sed -n '2,25p' "$0"; exit 2; }
root=$(cd "$(dirname "$0")/../../.." && pwd)
dest=$root/imports/remake/world/packages
world=$1; shift
if [ -e "$dest" ] && [ -n "$(ls -A "$dest" 2>/dev/null)" ]; then
  [ "${REPLACE:-}" = 1 ] || { echo "$dest is not empty; REPLACE=1 replaces it" >&2; exit 1; }
  rm -rf "$dest"
fi
mkdir -p "$dest"
n=0
if [ "$world" != - ]; then
  [ -d "$world" ] || { echo "no $world" >&2; exit 1; }
  for from in "$world"/*/; do
    name=$(basename "$from")
    echo "copy $name"
    rsync -a "$from" "$dest/$name/"
    n=$((n + 1))
  done
fi
for extra in "$@"; do
  [ -d "$extra" ] || { echo "no $extra" >&2; exit 1; }
  n=$((n + 1))
  leaf=$(basename "$extra")
  # Named by its lane and run (mcc-anew-lods-1), since many runs share a name.
  [ "$leaf" = packages ] && leaf=$(basename "$(dirname "$(dirname "$extra")")")-$(basename "$(dirname "$extra")")
  leaf=$(printf '%02d-%s' "$n" "$(echo "$leaf" | sed 's/[^A-Za-z0-9_.-]/-/g')")
  echo "copy $leaf"
  rsync -a "$extra/" "$dest/$leaf/"
done
echo "$n roots in $dest, $(du -sh "$dest" | cut -f1)"
echo "packages: $(find "$dest" -name model.glb | wc -l | tr -d ' ')"
