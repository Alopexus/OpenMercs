#!/bin/sh
# trace.sh <out dir> <name> [KEY=VALUE ...]
# A Metal System Trace of the profiled self-test (sig2scn1, the Catapult,
# 10 s) at the fly-mac settings, its GPU time summed by pass and by the
# vertex and fragment channels over the last 9 s (gpu_join.py), and per
# frame by the run's median. The in-game GPU timers record nothing on Apple
# silicon (wgpu 26 has no timestamps there); this is how a pass is timed.
# Needs Xcode (not only the command-line tools); the trace is deleted after,
# and the staging file Instruments leaves in $TMPDIR (instruments*.ktrace,
# gigabytes a run: 21 GB of them filled the M2's disk). Stops if the disk
# has under 10 GB free: it records from launch, the world's load included.
set -u
. "$(dirname "$0")/env.sh"
out=$1; name=$2; shift 2; mkdir -p "$out"
here="$root/tools/perf/mac"
export DEVELOPER_DIR=${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}
export MERCS_SELFTEST_PROFILE=1 MERCS_SELFTEST_LOCK=scanned MERCS_SELFTEST_SECONDS=10 \
    MERCS_SELFTEST_PROFILE_GPU=off MERCS_SELFTEST_PROFILE_HOLD=0
for kv in "$@"; do export "$kv"; done
set --
for kv in $(env | grep '^MERCS_' | sed 's/ /%20/g'); do set -- "$@" --env "$(echo "$kv" | sed 's/%20/ /g')"; done
trace="$out/$name.trace"
rm -rf "$trace"
free_mb=$(df -m "$out" | awk 'NR==2 { print $4 }')
if [ "$free_mb" -lt 10240 ]; then echo "trace: only $free_mb MB free, not tracing" >&2; exit 1; fi
staged="$out/$name.staged"; : > "$staged"
xcrun xctrace record --template 'Metal System Trace' --output "$trace" --time-limit 150s "$@" \
    --target-stdout "$out/$name.out" --launch -- "$client" --selftest sig2scn1 --mech catapult >/dev/null 2>&1
median=$(grep -m1 'profile: whole frames' "$out/$name.out" | sed -E 's/.*median ([0-9.]+) ms.*/\1/')
xcrun xctrace export --input "$trace" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-gpu-intervals"]' > "$out/$name-gpu.xml" 2>/dev/null
xcrun xctrace export --input "$trace" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-application-encoders-list"]' > "$out/$name-enc.xml" 2>/dev/null
echo "== $name: median frame $median ms"
python3 -I "$here/gpu_join.py" "$out/$name-gpu.xml" "$out/$name-enc.xml" 9 | awk -v m="$median" '
  /ms per second/ { printf "%s   (%.2f ms a frame)\n", $0, $2 * m / 1000; next }
  /^ +[0-9.]+ +[0-9]+x/ { printf "%s   (%.2f ms a frame)\n", $0, $1 * m / 1000; next }
  { print }'
rm -rf "$trace" "$out/$name-gpu.xml" "$out/$name-enc.xml"
find "${TMPDIR:-/tmp}" -maxdepth 1 -name 'instruments*.ktrace' -newer "$staged" -delete 2>/dev/null
rm -f "$staged"
