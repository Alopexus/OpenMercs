#!/bin/sh
# stills.sh <out dir> [KEY=VALUE ...]: the Commando's death on bet1scn1,
# frames at 0.5, 1, 1.5 and 2.5 s, for a look and for `cmp` against
# another run's (a change meant to keep the pixels keeps the bytes).
# STILLS_MECH=catapult flies that Mech, whose remade cockpit the
# interior's shader draws; unset, the scene's own (bet1scn1's Timber
# Wolf, the original's cockpit).
set -u
. "$(dirname "$0")/env.sh"
out=$1; shift; mkdir -p "$out"
env MERCS_DEBRIS_REVIEW_TARGET=mech MERCS_DEBRIS_REVIEW_CHASSIS=commando MERCS_DEBRIS_REVIEW_KILL=1 \
    MERCS_DEBRIS_REVIEW_AT=0.5,1,1.5,2.5 MERCS_RENDER_OUT="$out" "$@" \
    "$client" --probe debris-review bet1scn1 ${STILLS_MECH:+--mech "$STILLS_MECH"} > "$out.log" 2>&1
echo "stills $out: exit $?"
