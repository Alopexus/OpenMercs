#!/bin/sh
# A flight on the Mac with the remade world, as Launch-WorldReview.ps1 sets
# it up on Windows: the remade world packages (read from the network share,
# the same three roots as Run-DebrisReview.ps1), the remade textures and the
# dressing, each of which is off when its lever is unset. Any lever already
# set in the environment wins over these.
#
#   fly-mac.sh                          the title screen and the campaign
#   fly-mac.sh bet1scn1                 one mission, its authored Mech
#   fly-mac.sh -m catapult bet1scn1     one mission in the player's Mech of choice
#   fly-mac.sh -l                       the Mechs -m takes (the client's --mechs)
#   fly-mac.sh -f -r 1920x1200          fullscreen, drawn at 1920x1200 and scaled up
#   fly-mac.sh -R -m catapult sig2scn1  a flight recorded to out/flights for the profiler
#
# -m takes a configuration (cat00std) or a chassis (catapult), as the
# client's --mech does, and needs a scene: the campaign flies the career's
# Mech. A configuration no spawn flies (stk01std, the NARC Stalker) stands
# on the chassis its first three letters name. Under Enhanced a chassis with
# a package in assets/remake (catapult, commando) is drawn remade. Anything
# after the options goes to the client as it is.
#
# -r draws every frame at that size whatever the window is, and the hardware
# renderer scales it to fill the window, its aspect kept
# (MERCS_RENDER_SIZE); without it a Retina screen in fullscreen draws all its
# pixels. -f opens fullscreen (MERCS_FULLSCREEN=1; Alt+Enter still toggles).
#
# Shadows run at the client's own settings (800 m, three cascades, the last
# redrawn every 2nd frame); set MERCS_SHADOW_DISTANCE, _CASCADES or _REFRESH
# to override.
# The trails' puffs are spaced by distance (MERCS_TRAIL_SPACING=0.75) and
# the plumes drawn at half resolution (MERCS_PLUMES_HALF=on). The cockpit
# takes only the point lights that can reach it (MERCS_COCKPIT_LIGHT_CULL=on),
# the shadows' receivers read their terms in place (MERCS_SHADOW_TERMS=inplace),
# each kind of world face has its own build of the shader (MERCS_WORLD_SPLIT=on),
# faces past the fog's end are drawn as the fog unlit (MERCS_WORLD_FOG_EXIT=on),
# and the remade sheets past it give way to the originals (MERCS_SHEET_HORIZON=on).
#
# -R records every mission flown into out/flights (MERCS_RECORD_FLIGHTS),
# so a fight can be replayed under the profiler, exactly as it was flown.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
share=${MERCS_SHARE:?set MERCS_SHARE to the remade world folder (<share>/imports/remake/world)}

mech=
list=
while getopts m:r:flRh option; do
    case $option in
        m) mech=$OPTARG ;;
        r) MERCS_RENDER_SIZE=$OPTARG; export MERCS_RENDER_SIZE ;;
        f) MERCS_FULLSCREEN=1; export MERCS_FULLSCREEN ;;
        R) MERCS_RECORD_FLIGHTS="$root/out/flights"; export MERCS_RECORD_FLIGHTS
           mkdir -p "$MERCS_RECORD_FLIGHTS" ;;
        l) list=1 ;;
        h) sed -n '2,35s/^# \{0,1\}//p' "$0"; exit 0 ;;
        *) exit 2 ;;
    esac
done
shift $((OPTIND - 1))

: "${MERCS_PRJ:?set MERCS_PRJ to your Titanium MW2.PRJ}"
export MERCS_PRJ
cd "$root"
if [ -n "$list" ]; then
    exec ./target/release/mercs-client --mechs
fi
if [ -n "$mech" ] && [ $# -eq 0 ]; then
    echo "fly-mac: -m $mech needs a scene (fly-mac.sh -m $mech bet1scn1)" >&2
    exit 2
fi

: "${MERCS_WORLD_ASSETS:=remade}"
: "${MERCS_WORLD_ASSETS_DIR:=$share/l12/lods-sig2-20261021/packages;$share/l12/lods-20261021/packages;$share/l11/lods-2026-10-25b/packages}"
: "${MERCS_TEXTURES:=remade}"
: "${MERCS_TEXTURES_WAIT:=1}"
: "${MERCS_DRESSING:=on}"
: "${MERCS_DRESSING_WAIT:=1}"
: "${MERCS_WORLD_RENDERER:=gpu}"
# The shadows at the client's own settings again (the owner, 2026-10-28):
# with their terms read in place (below) the 400 m, two cascades and every
# 4th frame he had chosen saved about 1 ms of the self-test, not the 7 they
# saved before, and 0.35 of his recorded fight.
# The trails' puffs spaced by the way their source has gone, at 0.75 of a
# new puff's width (the owner, 2026-10-28, after flying it: "still looks
# completely fine to my eyes"): about 6 ms off a heavy fight's 46 at
# 1920x1200, 10 off its worst frames.
: "${MERCS_TRAIL_SPACING:=0.75}"
# The plumes at half resolution (the owner, 2026-10-28, after flying it:
# "that still looked good to me"): about 12 ms off a heavy fight's 42.
: "${MERCS_PLUMES_HALF:=on}"
# The cockpit's lights only where they can reach it (2026-10-28): the same
# pixels to the byte, about 0.4 ms off the owner's recorded fight.
: "${MERCS_COCKPIT_LIGHT_CULL:=on}"
# The shadows' receivers read the frame's terms in place rather than a copy
# (2026-10-28): the same pixels to the byte, about 9.4 ms off the owner's
# recorded fight (31.1 to 21.7) and 3.3 off its quiet flight.
: "${MERCS_SHADOW_TERMS:=inplace}"
# Each kind of world face by its own build of the world's shader
# (2026-10-29): about 3.8 ms off the GPU's heaviest views of sig2scn1, 4.7
# off the p95 frame; of the shading review's 20 views one differs, in 3
# pixels by one level.
: "${MERCS_WORLD_SPLIT:=on}"
# The world's faces past the fog's end drawn as the fog without lighting
# them (2026-10-29): the same to the byte, about 0.8 ms off sig2scn1's
# heaviest views, where its far terrain is all under the fog.
: "${MERCS_WORLD_FOG_EXIT:=on}"
# The remade sheets' cells past the fog's end left out, the original
# sheets drawn there in the fog's colour (the owner's choice, 2026-10-29):
# about 2.8 ms off sig2scn1's heaviest views; only far outlines change.
: "${MERCS_SHEET_HORIZON:=on}"
export MERCS_WORLD_ASSETS MERCS_WORLD_ASSETS_DIR MERCS_TEXTURES \
    MERCS_TEXTURES_WAIT MERCS_DRESSING MERCS_DRESSING_WAIT MERCS_WORLD_RENDERER \
    MERCS_TRAIL_SPACING MERCS_PLUMES_HALF MERCS_COCKPIT_LIGHT_CULL MERCS_SHADOW_TERMS \
    MERCS_WORLD_SPLIT MERCS_WORLD_FOG_EXIT MERCS_SHEET_HORIZON

if [ ! -d "$share" ]; then
    echo "fly-mac: $share is not there; mount the share or set MERCS_SHARE" >&2
    exit 1
fi
if [ -n "$mech" ]; then
    exec ./target/release/mercs-client "$@" --mech "$mech"
fi
exec ./target/release/mercs-client "$@"
