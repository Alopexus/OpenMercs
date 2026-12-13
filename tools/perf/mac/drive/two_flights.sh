#!/bin/sh
# two_flights.sh <out dir> [menu keys...]: Instant Action through the menus
# (the pad script), then, once the flight has drawn for 6 s, the mission menu
# opened and left by the given keys (default: esc down down down return
# return), the shell's pad script taking it to Instant Action again; the
# screen captured once a second throughout; stopped once the second flight
# has printed three frame-rate lines (at most 150 s).
out=$1; shift
keys=${*:-esc down down down return return}
mkdir -p "$out/screen"
cd "$(dirname "$0")/../../../.." || exit 1
sh tools/perf/mac/drive/build.sh || exit 1
here=tools/perf/mac/drive
env MERCS_SHELL_PAD_SCRIPT="40:Down,70:Down,100:Down,130:Down,170:Accept" MERCS_INPUT_LOG=1 "${EXTRA:-MERCS_X=}" \
    ./target/release/mercs-client > "$out/console.txt" 2>&1 &
pid=$!
flights() { grep -c "taken up\|^renderer: hardware, Metal" "$out/console.txt"; }
rates() { grep -c "^frame: [0-9]* a second" "$out/console.txt"; }
i=0; sent=0
while [ $i -lt 150 ] && kill -0 $pid 2>/dev/null; do
  screencapture -x -t jpg "$out/screen/s$(printf %03d $i).jpg"
  perl -e 'select(undef,undef,undef,1)'; i=$((i+1))
  if [ $sent -eq 0 ] && [ "$(rates)" -ge 1 ]; then
    perl -e 'select(undef,undef,undef,6)'; i=$((i+6))
    "$here/bin/keys" $keys > /dev/null; sent=1; mark=$(rates)
    echo "keys sent at ${i}s"
  fi
  if [ $sent -eq 1 ] && [ "$(grep -c 'last flight left' "$out/console.txt")" -ge 1 ]; then
    if [ -z "${back:-}" ]; then back=$i; fi
    if [ $((i - back)) -ge 10 ] && [ ! -f "$out/sample.txt" ]; then
      sample $pid 3 -file "$out/sample.txt" > /dev/null 2>&1; echo "sampled the shell at ${i}s"
    fi
    if [ "$(grep -c 'taken up' "$out/console.txt")" -ge 2 ]; then
      if [ -z "${second:-}" ]; then second=$i; fi
      if [ $((i - second)) -ge 20 ]; then break; fi
    elif [ $((i - back)) -ge 60 ]; then break; fi
  fi
done
kill -TERM $pid 2>/dev/null; perl -e 'select(undef,undef,undef,3)'; kill -KILL $pid 2>/dev/null
wait $pid 2>/dev/null
echo "$out: ${i}s"
