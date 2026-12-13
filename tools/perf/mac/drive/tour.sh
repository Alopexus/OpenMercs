#!/bin/sh
# tour.sh <out dir> <scene> [KEY=VALUE ...]: a scene's frame cost at the
# owner's settings (graphics.json as he left it). The standard run's script
# (standard_run.rs: a walk, turns, the torso swept, three weapons fired; 70 s)
# is recorded on the scene with no window, under the levers given, so the
# recording names the sheets it collides with as a played flight does. It is
# then replayed in the window, fullscreen as he flies, with MERCS_FRAME_LOG
# and MERCS_REPLAY_CLOSE=1 (it closes itself; a timer stops it with SIGTERM,
# then SIGKILL, if it does not). Prints frames.py's line for the frame log.
#   sh tools/perf/mac/drive/tour.sh out/perf/tour/sig2-remade sig2scn1
#   sh tools/perf/mac/drive/tour.sh out/perf/tour/sig2-orig sig2scn1 MERCS_WORLD_ASSETS=original
# REPLAY_ONLY=1 replays the out dir's recording again.
out=$1; scene=$2; shift 2
mkdir -p "$out"
cd "$(dirname "$0")/../../../.." || exit 1
if [ "${REPLAY_ONLY:-0}" != 1 ] || [ ! -s "$out/run.flight.json" ]; then
  rm -f "$out/run.flight.json"
  env MERCS_STANDARD_RUN_SCENE="$scene" "$@" ./target/release/mercs-client \
    --record-standard-run "$out/run.flight.json" > "$out/record.txt" 2>&1
  [ -s "$out/run.flight.json" ] || { echo "$out: no recording"; tail -5 "$out/record.txt"; exit 1; }
fi
rm -f "$out/frames.csv"
env MERCS_FRAME_LOG="$out/frames.csv" MERCS_REPLAY_CLOSE=1 "$@" \
  ./target/release/mercs-client --replay "$out/run.flight.json" > "$out/console.txt" 2>&1 &
pid=$!
i=0
while [ $i -lt 480 ] && kill -0 $pid 2>/dev/null; do
  perl -e 'select(undef,undef,undef,0.5)'; i=$((i+1))
done
if kill -0 $pid 2>/dev/null; then
  echo "$out: still running after $((i/2)) s, stopped"
  kill -TERM $pid 2>/dev/null; perl -e 'select(undef,undef,undef,4)'; kill -KILL $pid 2>/dev/null
fi
wait $pid 2>/dev/null
if [ -s "$out/frames.csv" ]; then
  python3 tools/perf/mac/drive/frames.py "$out/frames.csv" "$(basename "$out")"
else
  echo "$out: no frame log"; tail -5 "$out/console.txt"
fi
