#!/usr/bin/env bash
# Mali's counters beside a census run: the counter producer started (from
# /data/local/tmp, whose linker namespace may load the vendor's library),
# a Perfetto trace of gpu.counters in the background, then the runner's
# block, then the trace stopped and pulled into the block's folder.
#   counters-run.sh <tag> <runner arguments...>
set -u
export MSYS_NO_PATHCONV=1
S=${ANDROID_SERIAL:-$(adb get-serialno 2>/dev/null)}
OUT=${MERCS_CENSUS_OUT:-census-phone-out}   # census_phone.py --out's default
mkdir -p "$OUT"
tag=${1:?tag}; shift
HERE=$(cd "$(dirname "$0")" && pwd)
adb -s $S push "$(cygpath -w $HERE/gpu-counters.pbtxt)" /data/local/tmp/omc-counters.pbtxt > /dev/null
adb -s $S shell '[ -x /data/local/tmp/omc_gpu_producer ] || cp /system/bin/gpu_counter_producer /data/local/tmp/omc_gpu_producer; chmod 755 /data/local/tmp/omc_gpu_producer; pidof omc_gpu_producer > /dev/null || (LD_LIBRARY_PATH=/vendor/lib64/mt6993:/vendor/lib64 nohup /data/local/tmp/omc_gpu_producer -f > /dev/null 2>&1 &); sleep 2; pidof omc_gpu_producer'
adb -s $S shell 'rm -f /data/misc/perfetto-traces/omc-counters.pftrace; cat /data/local/tmp/omc-counters.pbtxt | perfetto --background --txt -c - -o /data/misc/perfetto-traces/omc-counters.pftrace' > "$OUT/perfetto-$tag.pid"
echo "perfetto pid $(cat "$OUT/perfetto-$tag.pid")"
cd "$HERE" || exit 1
python -I census_phone.py run --tag "$tag" "$@"
rc=$?
adb -s $S shell "kill -INT $(tr -d '\r\n' < "$OUT/perfetto-$tag.pid"); sleep 3; ls -l /data/misc/perfetto-traces/omc-counters.pftrace"
out=$(ls -d "$OUT"/*-"$tag" | tail -1)
adb -s $S pull /data/misc/perfetto-traces/omc-counters.pftrace "$(cygpath -w "$out")\\counters.pftrace"
echo "runner exit $rc; trace in $out"
