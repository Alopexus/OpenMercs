# Sourced by the scripts beside it: the fly-mac settings (the remade world
# from the network share, the remade textures and dressing, the trails by
# distance, the plumes at half resolution, the cockpit's lights culled, the
# shadow terms read in place, the world's shader split by kind of face, the
# faces past the fog's end unlit and the original sheets as the horizon;
# the shadows at the client's own settings) and the archive. Any variable
# already set wins.
root=$(cd "$(dirname "$0")/../../.." && pwd)
share=${MERCS_SHARE:?set MERCS_SHARE to the remade world folder (<share>/imports/remake/world)}
: "${MERCS_PRJ:?set MERCS_PRJ to your Titanium MW2.PRJ}"
: "${MERCS_WORLD_ASSETS:=remade}"
: "${MERCS_WORLD_ASSETS_DIR:=$share/l12/lods-sig2-20261021/packages;$share/l12/lods-20261021/packages;$share/l11/lods-2026-10-25b/packages}"
: "${MERCS_TEXTURES:=remade}" "${MERCS_TEXTURES_WAIT:=1}" "${MERCS_DRESSING:=on}" "${MERCS_DRESSING_WAIT:=1}"
: "${MERCS_WORLD_RENDERER:=gpu}" "${MERCS_RENDERER:=hardware}" "${MERCS_TEXTURE_FILTER:=linear}" "${MERCS_ENHANCED_HUD:=1}"
: "${MERCS_RESOLUTION:=1920x1200}"
: "${MERCS_TRAIL_SPACING:=0.75}" "${MERCS_PLUMES_HALF:=on}" "${MERCS_COCKPIT_LIGHT_CULL:=on}" "${MERCS_SHADOW_TERMS:=inplace}"
: "${MERCS_WORLD_SPLIT:=on}" "${MERCS_WORLD_FOG_EXIT:=on}" "${MERCS_SHEET_HORIZON:=on}"
export MERCS_PRJ MERCS_WORLD_ASSETS MERCS_WORLD_ASSETS_DIR MERCS_TEXTURES MERCS_TEXTURES_WAIT \
    MERCS_DRESSING MERCS_DRESSING_WAIT MERCS_WORLD_RENDERER MERCS_RENDERER MERCS_TEXTURE_FILTER \
    MERCS_ENHANCED_HUD MERCS_RESOLUTION \
    MERCS_TRAIL_SPACING MERCS_PLUMES_HALF MERCS_COCKPIT_LIGHT_CULL MERCS_SHADOW_TERMS MERCS_WORLD_SPLIT \
    MERCS_WORLD_FOG_EXIT MERCS_SHEET_HORIZON
client=${CLIENT:-$root/target/release/mercs-client}
cd "$root"
