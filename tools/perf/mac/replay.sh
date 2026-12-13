#!/bin/sh
# replay.sh <flight.json> <out dir> <name> [KEY=VALUE ...]
# A recorded flight (fly-mac.sh -R, out/flights) replayed under the profiler
# at the fly-mac settings and its levers; MERCS_SELFTEST_SECONDS cuts it
# short. Prints the 10-second profile lines as "t frame device" rows into
# <out dir>/<name>.rows, the time series a fight's dips show in.
#   sh tools/perf/mac/replay.sh out/flights/1793117806-bet1scn1.flight.json out/perf base
set -u
. "$(dirname "$0")/env.sh"
flight=$1; out=$2; name=$3; shift 3; mkdir -p "$out"
env MERCS_SELFTEST_PROFILE=1 MERCS_SELFTEST_PROFILE_GPU=off MERCS_SELFTEST_PROFILE_HOLD=0 "$@" \
    "$client" --selftest --replay "$flight" > "$out/$name.txt" 2>&1
grep '^profile: t=' "$out/$name.txt" \
    | sed -E 's/^profile: t=([0-9]+)s.*frames: frame ([0-9.]+) ms.*device ([0-9.]+).*/\1 \2 \3/' > "$out/$name.rows"
echo "$name: $(grep -m1 'profile: whole frames' "$out/$name.txt" | cut -c1-120)"
