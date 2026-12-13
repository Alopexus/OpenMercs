#!/usr/bin/env bash
# Copy the player's install tree (the folder holding MW2.PRJ) into the
# Android client's internal storage, where the app owns every file: pushed
# to /data/local/tmp, copied in with `run-as` (the APK is debuggable), the
# staging copy removed. A folder pushed straight into
# /sdcard/Android/data/<package>/files belongs to the shell user and the app
# was not let into it (LineageOS 23.2, 2026-11-26).
#
#   tools/android/push-game-data.sh "<install tree folder>" [package]
#
# The owner's word (2026-11-26): his MW2.PRJ tree may go into the test app's
# own storage; it goes when the app is uninstalled.
set -eu
export MSYS_NO_PATHCONV=1
TREE=$1; PKG=${2:-com.openmercs.client}
SERIAL=${ANDROID_SERIAL:-$(adb get-serialno 2>/dev/null)}
adb() { command adb -s "$SERIAL" "$@"; }
NAME=$(basename "$TREE")
STAGE=/data/local/tmp/mercs-install
adb shell rm -rf "$STAGE"
adb shell mkdir -p "$STAGE"
adb push "$(cygpath -w "$TREE")" "$STAGE/" | tail -1
adb shell chmod -R a+rX "$STAGE"
adb shell run-as "$PKG" rm -rf "files/install"
adb shell run-as "$PKG" mkdir -p "files/install"
adb shell "run-as $PKG cp -r '$STAGE/$NAME' files/install/"
adb shell rm -rf "$STAGE"
adb shell "run-as $PKG ls -la 'files/install/$NAME/MW2.PRJ'"
adb shell "run-as $PKG du -sh files/install"
