#!/usr/bin/env bash
# Copy the project's own run-time folders (bundled.rs's six: the remade Mechs,
# the shell's rooms, the shell music, the mission soundtrack, the sounds, the
# remade world packages) into the Android client's internal storage, under
# files/bundled/ with the names a copied desktop build carries beside its exe
# (tools/package-client.ps1). On Android the client looks for each there in
# place of beside the executable (bundled::beside_base); a lever still wins.
#
#   tools/android/push-bundled.sh <assets folder> <world-packages folder> [extra world root ...]
#
# <assets folder> is a tree's assets/ (remake, shell-environments, shell-music,
# soundtrack, sounds; of the rooms only each runtime/ goes). <world-packages
# folder> is a package's numbered roots (for example
# <flight-package>/world-packages), or "-" for none; each extra
# root is added after them, numbered on, named as package-client.ps1 names it.
# ONLY="remake sounds" pushes just those folders, keeping the others.
# ASTC=<folder> also pushes an ASTC bake (`mercs-client --probe astc-bake`, phase
# D) as texture-cache-astc: its .astcz maps and traced.json, not its manifest/;
# ONLY=texture-cache-astc ASTC=<folder> pushes it alone.
# ROOMS_ASTC=<folder> also pushes the rooms' ASTC maps (`room_astc_bake`, phase D3:
# <room>/runtime/<map>.astcz) into files/bundled/shell-environments beside the
# rooms' own maps, which stay; ONLY=rooms-astc ROOMS_ASTC=<folder> pushes them alone.
#
# Pushed to /data/local/tmp/mercs-bundled, copied in with `run-as` (the APK is
# debuggable), the staging copy removed. The owner's word (2026-11-29, the
# android lane's session 7): about 2.4 GB in the test app's own storage.
set -eu
export MSYS_NO_PATHCONV=1
ASSETS=$1; WORLD=$2; shift 2
PKG=${PKG:-com.openmercs.client}
SERIAL=${ANDROID_SERIAL:-$(adb get-serialno 2>/dev/null)}
ASTC=${ASTC:-}
ROOMS_ASTC=${ROOMS_ASTC:-}
ONLY=${ONLY:-remake shell-environments shell-music soundtrack sounds world-packages${ASTC:+ texture-cache-astc}${ROOMS_ASTC:+ rooms-astc}}
adb() { command adb -s "$SERIAL" "$@"; }
STAGE=/data/local/tmp/mercs-bundled
wanted() { case " $ONLY " in *" $1 "*) return 0 ;; *) return 1 ;; esac; }

adb shell rm -rf "$STAGE"
adb shell mkdir -p "$STAGE"
for name in remake shell-music soundtrack sounds; do
  wanted "$name" || continue
  [ -d "$ASSETS/$name" ] || { echo "no $ASSETS/$name" >&2; exit 1; }
  echo "push $name"
  adb push "$(cygpath -w "$ASSETS/$name")" "$STAGE/$name" | tail -1
done
if wanted shell-environments; then
  rooms=0
  for room in "$ASSETS"/shell-environments/*/; do
    room=$(basename "$room")
    [ -f "$ASSETS/shell-environments/$room/runtime/scene.json" ] || continue
    echo "push shell-environments/$room/runtime"
    adb shell mkdir -p "$STAGE/shell-environments/$room"
    adb push "$(cygpath -w "$ASSETS/shell-environments/$room/runtime")" \
      "$STAGE/shell-environments/$room/runtime" | tail -1
    rooms=$((rooms + 1))
  done
  [ "$rooms" -ge 4 ] || { echo "expected the four rooms, found $rooms" >&2; exit 1; }
fi
if wanted world-packages; then
  adb shell mkdir -p "$STAGE/world-packages"
  n=0
  if [ "$WORLD" != "-" ]; then
    for root in "$WORLD"/*/; do
      root=$(basename "$root")
      echo "push world-packages/$root"
      adb push "$(cygpath -w "$WORLD/$root")" "$STAGE/world-packages/$root" | tail -1
      n=$((n + 1))
    done
  fi
  for extra in "$@"; do
    n=$((n + 1))
    leaf=$(basename "$extra")
    [ "$leaf" = packages ] && leaf=$(basename "$(dirname "$extra")")
    leaf=$(printf '%02d-%s' "$n" "$(echo "$leaf" | sed 's/[^A-Za-z0-9_.-]/-/g')")
    echo "push world-packages/$leaf"
    adb push "$(cygpath -w "$extra")" "$STAGE/world-packages/$leaf" | tail -1
  done
fi
if wanted texture-cache-astc; then
  [ -n "$ASTC" ] && [ -f "$ASTC/traced.json" ] || { echo "ASTC names no sealed bake" >&2; exit 1; }
  echo "push texture-cache-astc ($(ls "$ASTC" | grep -c '\.astcz$') maps)"
  adb push "$(cygpath -w "$ASTC")" "$STAGE/texture-cache-astc" | tail -1
  adb shell rm -rf "$STAGE/texture-cache-astc/manifest"
fi
if wanted rooms-astc; then
  [ -n "$ROOMS_ASTC" ] && [ -d "$ROOMS_ASTC" ] || { echo "ROOMS_ASTC names no folder" >&2; exit 1; }
  echo "push rooms-astc ($(find "$ROOMS_ASTC" -name '*.astcz' | wc -l) maps)"
  adb push "$(cygpath -w "$ROOMS_ASTC")" "$STAGE/rooms-astc" | tail -1
fi
adb shell chmod -R a+rX "$STAGE"
adb shell run-as "$PKG" mkdir -p files/bundled
for name in $ONLY; do
  adb shell "[ -e '$STAGE/$name' ]" || continue
  if [ "$name" = rooms-astc ]; then
    # Merged beside the rooms' own maps, which stay.
    adb shell "run-as $PKG sh -c 'mkdir -p files/bundled/shell-environments && cp -r $STAGE/rooms-astc/. files/bundled/shell-environments/'"
    continue
  fi
  adb shell run-as "$PKG" rm -rf "files/bundled/$name"
  adb shell "run-as $PKG cp -r '$STAGE/$name' files/bundled/"
done
adb shell rm -rf "$STAGE"
adb shell "run-as $PKG sh -c 'du -sh files/bundled/*'"
