#!/usr/bin/env bash
# The library trial on vJoy (PLAN_FLIGHT_DEVICES phase 0), Windows, Git Bash.
#
#   MERCS_PRJ=.../MW2.PRJ tools/input-devices/run_trial.sh <mercs-client.exe> <out-dir> [feeder trial options]
#
# Starts the census (`--probe input-census`) recording, waits for it to say
# so, plays the feeder's trial on every vJoy device (or `--devices 1,2`),
# waits for the census to end, then compares what was sent with what was
# seen (check_trial.py). Everything lands in <out-dir>: the census's log and
# report, the trial's script, the feeder's log and trial-result.txt.
# MERCS_CENSUS_SECONDS (default 30) must outlast the trial.
set -u
exe=${1:?the mercs-client executable}
out=${2:?an output folder}
shift 2
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"
export MERCS_CENSUS_OUT="$out/input-census.txt"
export MERCS_CENSUS_SECONDS=${MERCS_CENSUS_SECONDS:-30}
"$exe" --probe input-census > "$out/census.log" 2>&1 &
census=$!
for _ in $(seq 1 1200); do
  grep -q "census: recording" "$out/census.log" 2>/dev/null && break
  kill -0 $census 2>/dev/null || { echo "run_trial: the census ended early:"; tail -5 "$out/census.log"; exit 2; }
  sleep 0.5
done
python -I "$here/vjoy_feeder.py" trial "$out/trial-sent.txt" "$@" > "$out/feeder.log" 2>&1
feeder=$?
cat "$out/feeder.log"
wait $census
echo "run_trial: census exit $?, feeder exit $feeder"
grep -E "PASS|FAIL" "$out/census.log"
python -I "$here/check_trial.py" "$out/trial-sent.txt" "$out/input-census.txt" | tee "$out/trial-result.txt"
exit "${PIPESTATUS[0]}"
