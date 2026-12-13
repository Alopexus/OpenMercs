#!/bin/sh
# sweep.sh <out dir> <name> [KEY=VALUE ...] [-- <name> [KEY=VALUE ...] ...]
# The profiled self-test (sig2scn1, the Catapult, 15 s; MERCS_SELFTEST_SECONDS
# overrides) at the fly-mac settings, one run a name, each with its own
# levers; GPU queries off and no hold, so `device` is the wait for the GPU.
# Appends "name median p95 device" to <out dir>/summary.txt. Keep the
# machine idle; run a baseline first and last, the spread is 1-2 ms.
#   sh tools/perf/mac/sweep.sh out/perf base -- noshadows MERCS_SHADOWS=off
set -u
. "$(dirname "$0")/env.sh"
out=$1; shift; mkdir -p "$out"
export MERCS_SELFTEST_PROFILE=1 MERCS_SELFTEST_LOCK=scanned MERCS_SELFTEST_PROFILE_GPU=off \
    MERCS_SELFTEST_PROFILE_HOLD=0 MERCS_SELFTEST_SECONDS="${MERCS_SELFTEST_SECONDS:-15}"
run() {
    name=$1; shift
    env "$@" "$client" --selftest sig2scn1 --mech catapult > "$out/$name.txt" 2>&1
    median=$(grep -m1 'profile: whole frames' "$out/$name.txt" | sed -E 's/.*median ([0-9.]+) ms, p95 ([0-9.]+).*/\1 \2/')
    device=$(grep -m1 'profile: total steps' "$out/$name.txt" | sed -E 's/.*device ([0-9.]+).*/\1/')
    printf '%-20s median %s p95 %s  device %s\n' "$name" ${median:-? ?} "${device:-?}" | tee -a "$out/summary.txt"
}
while [ $# -gt 0 ]; do
    name=$1; shift; levers=""
    set -f
    while [ $# -gt 0 ] && [ "$1" != "--" ]; do levers="$levers $1"; shift; done
    [ $# -gt 0 ] && shift
    run "$name" $levers
    set +f
done
