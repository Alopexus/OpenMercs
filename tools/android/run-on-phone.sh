#!/usr/bin/env bash
# Install an APK on the owner's phone (plugged into this PC), push a test
# file into the app's external files folder, launch it, and collect logcat
# and a screenshot. Run from Git Bash on this PC:
#
#   tools/android/run-on-phone.sh <apk> <package> <log tag> <out dir> [seconds]
#
# Only the given package is touched. The serial is pinned: an offline
# emulator also shows in `adb devices`.
set -u
export MSYS_NO_PATHCONV=1   # MSYS would rewrite /sdcard/... into a Windows path
APK=$1; PKG=$2; TAG=$3; OUT=$4; WAIT=${5:-12}
SERIAL=${ANDROID_SERIAL:-$(adb get-serialno 2>/dev/null)}
adb() { command adb -s "$SERIAL" "$@"; }
mkdir -p "$OUT"
stamp() { date '+%H:%M:%S'; }
# adb.exe is a Windows program: with the rewriting off, local paths go as
# Windows paths.
win() { cygpath -w "$1"; }

echo "[$(stamp)] install $APK"
adb install -r -g "$(win "$APK")" 2>&1 | tail -2
FILES=/sdcard/Android/data/$PKG/files
adb shell mkdir -p "$FILES"
printf 'pushed by run-on-phone.sh at %s\n' "$(date '+%F %T')" > "$OUT/probe.txt"
adb push "$(win "$OUT/probe.txt")" "$FILES/probe.txt" 2>&1 | tail -1

echo "[$(stamp)] launch"
adb shell input keyevent KEYCODE_WAKEUP
adb logcat -c
adb shell am force-stop "$PKG"
adb shell am start -W -n "$PKG/android.app.NativeActivity" 2>&1 | tr -d '\r'
sleep "$WAIT"
echo "[$(stamp)] screenshot and log"
adb exec-out screencap -p > "$OUT/screen.png"
adb logcat -d -v time > "$OUT/logcat-all.txt"
grep -E "$TAG|AndroidRuntime|DEBUG|libc |FATAL|vulkan|Vulkan|mali|Mali" "$OUT/logcat-all.txt" | grep -v -E 'NotificationService|BatteryService' > "$OUT/logcat.txt"
adb shell pidof "$PKG" > "$OUT/pid.txt" 2>&1 || true
echo "pid: $(tr -d '\r' < "$OUT/pid.txt")"
echo "[$(stamp)] the app's own lines:"
grep -E "$TAG" "$OUT/logcat.txt" | sed -e 's/^/  /' | cut -c1-400
echo "[$(stamp)] crashes:"
grep -E 'FATAL|AndroidRuntime|DEBUG   :|Abort message' "$OUT/logcat.txt" | head -30 | sed -e 's/^/  /'
