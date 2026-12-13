#!/usr/bin/env bash
# Keys on the title: the client launched with no mission (env.txt emptied,
# or the given lines), its log captured live, then each key event given
# pressed in turn with a screenshot after it. Run from Git Bash:
#
#   tools/android/keys-test.sh <out dir> <settle seconds> <keycode>... [-- <env line>...]
#
# Keycodes as `input keyevent` takes them (DPAD_DOWN, ENTER, 20, ...).
set -u
export MSYS_NO_PATHCONV=1
OUT=$1; SETTLE=$2; shift 2
KEYS=(); ENV_LINES=()
while [ $# -gt 0 ] && [ "$1" != "--" ]; do KEYS+=("$1"); shift; done
[ $# -gt 0 ] && shift
ENV_LINES=("$@")
PKG=com.openmercs.client
SERIAL=${ANDROID_SERIAL:-$(adb get-serialno 2>/dev/null)}
adb() { command adb -s "$SERIAL" "$@"; }
mkdir -p "$OUT"
stamp() { date '+%H:%M:%S'; }
: > "$OUT/env.txt"
for line in "${ENV_LINES[@]}"; do printf '%s\n' "$line" >> "$OUT/env.txt"; done
adb push "$(cygpath -w "$OUT/env.txt")" "/sdcard/Android/data/$PKG/files/env.txt" | tail -1
adb shell input keyevent KEYCODE_WAKEUP
adb shell am force-stop "$PKG"
adb logcat -c
# adb.exe itself in the background (not the wrapper function), so `kill`
# stops it and it does not hold the caller's pipe open.
command adb -s "$SERIAL" logcat -v time -s mercs-client:I AndroidRuntime:E DEBUG:E libc:F > "$OUT/logcat-live.txt" &
LOGCAT=$!
echo "[$(stamp)] launch"
adb shell am start -W -n "$PKG/android.app.NativeActivity" | tr -d '\r' | grep TotalTime
sleep "$SETTLE"
adb exec-out screencap -p > "$OUT/screen-0.png"
n=0
for key in "${KEYS[@]}"; do
    n=$((n + 1))
    echo "[$(stamp)] key $key"
    adb shell input keyevent "$key"
    sleep 1.5
    adb exec-out screencap -p > "$OUT/screen-$n-$key.png"
done
sleep 1
kill "$LOGCAT" 2>/dev/null
wait "$LOGCAT" 2>/dev/null
echo "[$(stamp)] pid $(adb shell pidof "$PKG" | tr -d '\r'); the client's last lines:"
tail -15 "$OUT/logcat-live.txt" | cut -c1-240 | sed -e 's/^/  /'
