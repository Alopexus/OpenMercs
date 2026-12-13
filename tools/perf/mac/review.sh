#!/bin/sh
# review.sh <out dir> [KEY=VALUE ...]: the shading review's fixed views
# (`--probe shading-review`) of sig2scn1's remade world at the fly-mac
# settings, as PNGs, for `cmp` against another run's: a change meant to keep
# the pixels keeps the bytes. The remade terrain's materials are on screen
# here, as they are not in stills.sh's Commando. SCENE overrides sig2scn1.
#   sh tools/perf/mac/review.sh out/perf/review-base
set -u
. "$(dirname "$0")/env.sh"
out=$1; shift; mkdir -p "$out"
env MERCS_RENDER_OUT="$out" "$@" "$client" --probe shading-review "${SCENE:-sig2scn1}" > "$out.log" 2>&1
echo "review $out: exit $?, $(ls "$out" | wc -l | tr -d ' ') pictures"
