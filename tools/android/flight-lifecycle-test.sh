#!/usr/bin/env bash
# A mission's lifecycle on the phone: env.txt asks for the mission, the
# client's log captured live from the launch (a busy phone's buffer rolls
# before `logcat -d` reads it), screenshots while flying, after home, and
# back; the mission menu should be up on return. Run from Git Bash:
#
#   tools/android/flight-lifecycle-test.sh <out dir> [mission] [settle seconds]
set -u
export MSYS_NO_PATHCONV=1
OUT=$1; MISSION=${2:-bet1scn1}; SETTLE=${3:-45}; PKG=com.openmercs.client
SERIAL=${ANDROID_SERIAL:-$(adb get-serialno 2>/dev/null)}
adb() { command adb -s "$SERIAL" "$@"; }
mkdir -p "$OUT"
stamp() { date '+%H:%M:%S'; }
shot() {
    adb exec-out screencap -p > "$OUT/screen-$1.png"
    echo "[$(stamp)] screen-$1.png, pid $(adb shell pidof "$PKG" | tr -d '\r')"
}
printf 'MERCS_ARGS=%s\n' "$MISSION" > "$OUT/env.txt"
adb push "$(cygpath -w "$OUT/env.txt")" "/sdcard/Android/data/$PKG/files/env.txt" | tail -1
adb shell input keyevent KEYCODE_WAKEUP
adb shell am force-stop "$PKG"
adb logcat -c
# adb.exe itself in the background (not the wrapper function), so `kill`
# stops it and it does not hold the caller's pipe open.
command adb -s "$SERIAL" logcat -v time -s mercs-client:I AndroidRuntime:E DEBUG:E libc:F > "$OUT/logcat-live.txt" &
LOGCAT=$!
echo "[$(stamp)] launch $MISSION"
adb shell am start -W -n "$PKG/android.app.NativeActivity" | tr -d '\r' | grep TotalTime
sleep "$SETTLE"
shot 0-flying
echo "[$(stamp)] home"
adb shell input keyevent KEYCODE_HOME
sleep 5
shot 1-home
echo "[$(stamp)] back"
adb shell am start -n "$PKG/android.app.NativeActivity" > /dev/null 2>&1
sleep 6
shot 2-back
sleep 4
shot 3-later
kill "$LOGCAT" 2>/dev/null
wait "$LOGCAT" 2>/dev/null
echo "[$(stamp)] the client's lines of note:"
grep -E 'lifecycle:|renderer:|frame:|mission|panicked|FATAL|surface' "$OUT/logcat-live.txt" | cut -c1-260 | tail -30 | sed -e 's/^/  /'
