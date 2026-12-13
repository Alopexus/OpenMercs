#!/bin/sh
# trace-replay.sh <flight.json> <out dir> <name> <from s> <seconds> [KEY=VALUE ...]
# A Metal System Trace of a recorded flight's replay (replay.sh's run) over
# one window of it: the replay is launched at the fly-mac settings and its
# levers, and xctrace attaches once the profiler has passed <from s>, for
# <seconds>. GPU time is summed by pass and channel as trace.sh does
# (gpu_join.py), and per frame by the mean of the profile rows (10 s each)
# the window touches. Needs Xcode; the trace is deleted after.
# A fight's trace grows by about 100 MB a second: a 40 s window filled the
# M2's disk. TRACE_DIR puts the trace and its exports elsewhere (a
# network share's Temp); without it, keep windows to about 8 s. Stops if
# the trace's disk has under 2 GB free. The staging file Instruments leaves
# in $TMPDIR (instruments*.ktrace) is deleted with the trace.
#   sh tools/perf/mac/trace-replay.sh out/flights/1793117806-bet1scn1.flight.json out/perf fight 90 8
set -u
. "$(dirname "$0")/env.sh"
flight=$1; out=$2; name=$3; from=$4; secs=$5; shift 5; mkdir -p "$out"
here="$root/tools/perf/mac"
tdir=${TRACE_DIR:-$out}; mkdir -p "$tdir"
export DEVELOPER_DIR=${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}
free_mb=$(df -m "$tdir" | awk 'NR==2 { print $4 }')
if [ "$free_mb" -lt 2048 ]; then echo "trace-replay: only $free_mb MB free in $tdir, not tracing" >&2; exit 1; fi
env MERCS_SELFTEST_PROFILE=1 MERCS_SELFTEST_PROFILE_GPU=off MERCS_SELFTEST_PROFILE_HOLD=0 "$@" \
    "$client" --selftest --replay "$flight" > "$out/$name.txt" 2>&1 &
pid=$!
# The profile lines come every 10 s of flight; attach on the one at <from s>.
while kill -0 $pid 2>/dev/null && ! grep -q "^profile: t=${from}s" "$out/$name.txt"; do sleep 0.2; done
trace="$tdir/$name.trace"
rm -rf "$trace"
staged="$out/$name.staged"; : > "$staged"
xcrun xctrace record --template 'Metal System Trace' --output "$trace" --time-limit "${secs}s" \
    --attach $pid >/dev/null 2>&1
wait $pid
to=$((from + secs))
frame=$(grep '^profile: t=' "$out/$name.txt" \
    | sed -E 's/^profile: t=([0-9]+)s.*frames: frame ([0-9.]+) ms.*/\1 \2/' \
    | awk -v a="$from" -v b="$to" '$1 > a && $1 - 10 < b { s += $2; n++ } END { if (n) printf "%.1f", s / n }')
xcrun xctrace export --input "$trace" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-gpu-intervals"]' > "$tdir/$name-gpu.xml" 2>/dev/null
xcrun xctrace export --input "$trace" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-application-encoders-list"]' > "$tdir/$name-enc.xml" 2>/dev/null
echo "== $name: t=${from}-${to}s, mean frame $frame ms"
python3 -I "$here/gpu_join.py" "$tdir/$name-gpu.xml" "$tdir/$name-enc.xml" $((secs - 2)) | awk -v m="$frame" '
  /ms per second/ { printf "%s   (%.2f ms a frame)\n", $0, $2 * m / 1000; next }
  /^ +[0-9.]+ +[0-9]+x/ { printf "%s   (%.2f ms a frame)\n", $0, $1 * m / 1000; next }
  { print }'
rm -rf "$trace" "$tdir/$name-gpu.xml" "$tdir/$name-enc.xml"
find "${TMPDIR:-/tmp}" -maxdepth 1 -name 'instruments*.ktrace' -newer "$staged" -delete 2>/dev/null
rm -f "$staged"
