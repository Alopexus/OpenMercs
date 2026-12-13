#!/bin/sh
# ia_capture2.sh <out dir> <"ia" or client args> [KEY=VALUE ...]: the client,
# and once its flight prints its first frame-rate line (at most 120 s), the
# mouse swung left and right for 20 s while the screen is captured about
# four times a second; then stopped (SIGTERM, then SIGKILL).
out=$1; mode=$2; shift 2
rm -rf "$out"; mkdir -p "$out/screen"
cd "$(dirname "$0")/../../../.." || exit 1
sh tools/perf/mac/drive/build.sh || exit 1
if [ "$mode" = ia ]; then
  env MERCS_SHELL_PAD_SCRIPT="${PAD_SCRIPT:-40:Down,70:Down,100:Down,130:Down,170:Accept}" "$@" ./target/release/mercs-client > "$out/console.txt" 2>&1 &
else
  env "$@" ./target/release/mercs-client $mode > "$out/console.txt" 2>&1 &
fi
pid=$!
i=0
while [ $i -lt 240 ] && kill -0 $pid 2>/dev/null && ! grep -q "^frame: [0-9]* a second" "$out/console.txt"; do
  perl -e 'select(undef,undef,undef,0.5)'; i=$((i+1))
done
here=tools/perf/mac/drive
"$here/bin/mover" 20 25 1.5 >/dev/null &
mv=$!
n=0
while [ $n -lt 80 ] && kill -0 $pid 2>/dev/null; do
  screencapture -x -t jpg "$out/screen/s$(printf %03d $n).jpg"; n=$((n+1))
  perl -e 'select(undef,undef,undef,0.15)'
done
wait $mv 2>/dev/null
kill -TERM $pid 2>/dev/null; perl -e 'select(undef,undef,undef,4)'; kill -KILL $pid 2>/dev/null
wait $pid 2>/dev/null
echo "$out: waited $((i/2)) s for the flight, $n captures"
