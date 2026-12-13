#!/usr/bin/env bash
# The lifecycle on the phone: the client launched (already installed, its
# data pushed), a screenshot after it settles, then home and back, then the
# screen off and on, a screenshot after each; logcat kept. Run from Git Bash:
#
#   tools/android/lifecycle-test.sh <out dir> [settle seconds] [package]
#
# What to look for: `lifecycle:` lines in logcat-client.txt, the same pid
# throughout (pid-*.txt), and screens 1 to 3 showing the game, not black.
set -u
export MSYS_NO_PATHCONV=1
OUT=$1; SETTLE=${2:-20}; PKG=${3:-com.openmercs.client}
SERIAL=${ANDROID_SERIAL:-$(adb get-serialno 2>/dev/null)}
adb() { command adb -s "$SERIAL" "$@"; }
mkdir -p "$OUT"
stamp() { date '+%H:%M:%S'; }
shot() {
    adb exec-out screencap -p > "$OUT/screen-$1.png"
    adb shell pidof "$PKG" | tr -d '\r' > "$OUT/pid-$1.txt"
    echo "[$(stamp)] screen-$1.png, pid $(cat "$OUT/pid-$1.txt")"
}

adb shell input keyevent KEYCODE_WAKEUP
adb logcat -c
adb shell am force-stop "$PKG"
echo "[$(stamp)] launch"
adb shell am start -W -n "$PKG/android.app.NativeActivity" 2>&1 | tr -d '\r' | grep -E 'Status|TotalTime'
sleep "$SETTLE"
shot 0-first

echo "[$(stamp)] home"
adb shell input keyevent KEYCODE_HOME
sleep 4
shot 1a-home
echo "[$(stamp)] back to the app"
adb shell am start -n "$PKG/android.app.NativeActivity" 2>&1 | tr -d '\r' | grep -v '^Starting'
sleep 5
shot 1b-back

echo "[$(stamp)] screen off"
adb shell input keyevent KEYCODE_SLEEP
sleep 4
echo "[$(stamp)] screen on"
adb shell input keyevent KEYCODE_WAKEUP
sleep 1
adb shell wm dismiss-keyguard
sleep 4
shot 2-wake

echo "[$(stamp)] home and back again"
adb shell input keyevent KEYCODE_HOME
sleep 2
adb shell am start -n "$PKG/android.app.NativeActivity" 2>&1 | tr -d '\r' | grep -v '^Starting'
sleep 5
shot 3-again

adb logcat -d -v time > "$OUT/logcat-all.txt"
grep -E 'mercs-client|AndroidRuntime|DEBUG   :|FATAL|Abort message' "$OUT/logcat-all.txt" > "$OUT/logcat-client.txt"
echo "[$(stamp)] lifecycle lines:"
grep -E 'lifecycle:|surface|panicked|FATAL' "$OUT/logcat-client.txt" | cut -c1-300 | sed -e 's/^/  /'
