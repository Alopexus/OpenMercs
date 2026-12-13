#!/bin/sh
# pace_check.sh <out dir> <client args or "ia"> [KEY=VALUE ...]: the client
# run until its flight has printed three frame-rate lines (at most 120 s),
# then stopped; says whether the pacing guard engaged (the display not
# pacing the flight) and the frame-rate lines. Each run its own folder.
out=$1; mode=$2; shift 2
mkdir -p "$out"
cd "$(dirname "$0")/../../../.." || exit 1
sh tools/perf/mac/drive/build.sh || exit 1
if [ "$mode" = ia ]; then
  env MERCS_SHELL_PAD_SCRIPT="40:Down,70:Down,100:Down,130:Down,170:Accept" "$@" ./target/release/mercs-client > "$out/console.txt" 2>&1 &
else
  env "$@" ./target/release/mercs-client $mode > "$out/console.txt" 2>&1 &
fi
pid=$!
i=0
while [ $i -lt 240 ] && kill -0 $pid 2>/dev/null && [ "$(grep -c '^frame: [0-9]* a second' "$out/console.txt")" -lt 3 ]; do
  perl -e 'select(undef,undef,undef,0.5)'; i=$((i+1))
done
kill -TERM $pid 2>/dev/null; perl -e 'select(undef,undef,undef,3)'; kill -KILL $pid 2>/dev/null
wait $pid 2>/dev/null
g=$(grep -c "frame limit" "$out/console.txt")
r=$(grep "^frame: [0-9]* a second" "$out/console.txt" | sed -E 's/^frame: ([0-9]+) a second.*/\1/' | tr '\n' ' ')
if [ "$g" -gt 0 ]; then state=UNPACED; else state=paced; fi
echo "$(basename "$out"): $state fps [$r] $(grep -m1 '^experiment' "$out/console.txt")"
