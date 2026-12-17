#!/usr/bin/env bash
# Offline proof of the Linux setup, as a player would use it: install the
# delivered folder into a folder with a space in its name, start the launcher
# without a window, refuse a second install, repair a damaged file, remove,
# and install again over what removal left. Home, data, caches and temporary
# files all live under the scratch folder; nothing else is touched.
#   linux-rehearsal.sh <deliver-folder> <new-scratch-folder>
set -euo pipefail
deliver=$(cd -- "$1" && pwd -P)
[[ ! -e $2 ]]
mkdir -p -- "$2/home" "$2/data" "$2/cache" "$2/tmp"
scratch=$(cd -- "$2" && pwd -P)
export HOME=$scratch/home XDG_DATA_HOME=$scratch/data XDG_CACHE_HOME=$scratch/cache TMPDIR=$scratch/tmp
export MERCS_JOYSTICKS=off MERCS_PAD=off
unset DISPLAY WAYLAND_DISPLAY

setup=$deliver/OpenMercs-Setup-linux-x64.sh
dest="$scratch/data/Open Mercs rehearsal"
installed="$dest/OpenMercs-Setup-linux-x64.sh"
entry=$XDG_DATA_HOME/applications/openmercs.desktop
icon=$XDG_DATA_HOME/icons/hicolor/scalable/apps/openmercs.svg
step() { printf '\n== %s\n' "$*"; }
refused() {
    if "$@" >"$scratch/refused.log" 2>&1; then
        echo "expected a refusal: $*" >&2
        exit 1
    fi
}

step "A download keeps no executable bit"
chmod a-x "$deliver/mercs-update-linux-x64" "$setup"

step "Install"
bash "$setup" --dest "$dest"
[[ -f $dest/current.json && -x $dest/mercs-update && -f $installed ]]
grep -qxF "Exec=\"$dest/mercs-update\" start" "$entry"
grep -qxF 'StartupWMClass=openmercs' "$entry"
cmp "$icon" "$(dirname -- "${BASH_SOURCE[0]}")/../../assets/OpenMercs_Icon.svg"
if command -v desktop-file-validate >/dev/null 2>&1; then desktop-file-validate "$entry"; fi

step "The installed launcher answers through the bootstrap"
slot=$(find "$dest" -mindepth 1 -maxdepth 1 -type d -name 'slot-*')
[[ $(wc -l <<<"$slot") == 1 ]]
answer=$("$dest/mercs-update" start --version)
echo "$answer"
[[ $answer == "$(cat "$slot/version.txt") openmercs "* ]]
for program in client server bot launcher update; do [[ -x $slot/mercs-$program ]]; done

step "A second install into the same folder is refused"
refused bash "$setup" --dest "$dest"

step "A damaged file fails verification and repair restores the signed version"
echo damage >>"$slot/licences/COPYING"
refused "$dest/mercs-update" verify
bash "$installed" --dest "$dest" --package "$deliver" --repair

step "Remove leaves no program and no menu entry; the bootstrap and the changed file stay"
bash "$installed" --dest "$dest" --remove
[[ ! -e $dest/current.json && ! -e $entry && ! -e $icon && -f $dest/mercs-update ]]
[[ -z $(find "$dest" -mindepth 2 -name 'mercs-*') ]]
# The verifier removes only what it can prove it installed.
[[ $(find "$dest" -mindepth 2 -type f | wc -l) == 1 ]]
grep -qx damage "$slot/licences/COPYING"
bash "$installed" --dest "$dest" --remove

step "Install again over what removal left, without a menu entry"
bash "$setup" --dest "$dest" --no-menu
[[ -f $dest/current.json && ! -e $entry ]]
"$dest/mercs-update" verify

printf '\nLinux setup rehearsal passed\n'
