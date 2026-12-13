#!/bin/sh
# debris-cost.sh <out dir> <name> [KEY=VALUE ...]
# The debris review's cost run (item 13) on bet1scn1 at the fly-mac
# settings: three Mechs killed 30 m ahead, missile salvos and every reworked
# weapon's volleys; 360 frames timed. MERCS_DEBRIS=cards is the original's
# for a control; MERCS_DEBRIS_COST_OFF=trails|blasts|fires|... leaves a kind out.
set -u
. "$(dirname "$0")/env.sh"
out=$1; name=$2; shift 2; mkdir -p "$out/$name"
env MERCS_DEBRIS_REVIEW_COST=1 MERCS_DEBRIS_REVIEW_COST_FIRE=1 MERCS_RENDER_OUT="$out/$name" "$@" \
    "$client" --probe debris-review bet1scn1 > "$out/$name.txt" 2>&1
printf '%-20s %s\n' "$name" "$(grep -m1 'debris cost: [0-9]* frames' "$out/$name.txt" | cut -c14-300)" | tee -a "$out/summary.txt"
