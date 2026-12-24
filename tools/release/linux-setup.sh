#!/usr/bin/env bash
# OpenMercs setup for Linux on x86_64. It installs for the current user alone:
# no root, no package manager, nothing outside your home folder.
#
#   bash OpenMercs-Setup-linux-x64.sh              install into ~/.local/share/OpenMercs
#   bash OpenMercs-Setup-linux-x64.sh --dest DIR   install into another folder
#   bash OpenMercs-Setup-linux-x64.sh --no-menu    add no application menu entry
#   bash OpenMercs-Setup-linux-x64.sh --repair     restore the installed version from the package
#   bash OpenMercs-Setup-linux-x64.sh --remove     remove the program; careers and settings stay
#   ... --package DIR                              the signed package is in DIR, not beside this script
#
# The signed package is linux-x64.json, linux-x64.sig, every linux-x64-NNNN.pack
# and mercs-update-linux-x64, together in one folder. The verifier,
# mercs-update, checks the signature and every file, and it is the only
# program that writes the game's files. This script adds a menu entry and its
# icon, and nothing else.
#
# tools/release/linux.sh appends the icon, as a block the shell reads past,
# when it builds the setup that ships; this file alone adds no menu entry.
set -euo pipefail
umask 022

product=OpenMercs
entry=openmercs
setup=OpenMercs-Setup-linux-x64.sh
self=${BASH_SOURCE[0]}
here=$(cd -- "$(dirname -- "$self")" && pwd -P)
data=${XDG_DATA_HOME:-$HOME/.local/share}
apps=$data/applications
icons=$data/icons/hicolor/scalable/apps
dest=$data/$product
package=$here
action=install
menu=yes

say() { printf '%s\n' "$*"; }
note() { printf '  note: %s\n' "$*"; }
fail() {
    printf '%s setup: %s\n' "$product" "$*" >&2
    exit 1
}

while [ $# -gt 0 ]; do
    case $1 in
        --dest | --package)
            [ $# -ge 2 ] || fail "$1 needs a folder"
            if [ "$1" = --dest ]; then dest=$2; else package=$2; fi
            shift
            ;;
        --no-menu) menu=no ;;
        --repair) action=repair ;;
        --remove) action=remove ;;
        -h | --help)
            sed -n '2,10p' "$self" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *) fail "unknown option $1 (--help lists them)" ;;
    esac
    shift
done

[ "$(id -u)" -ne 0 ] || fail "run this as yourself, not as root: it installs for one user"
case $dest in /*) ;; *) dest=$PWD/$dest ;; esac
case $package in /*) ;; *) package=$PWD/$package ;; esac
# The menu entry quotes the folder. Keep to names it can carry unescaped.
case $dest in
    *[\"\`\$\\%]* | *'
'*) fail "choose a folder whose name has none of \" \` \$ \\ %" ;;
esac

# What the programs were built against, and what they load when they start.
platform() {
    [ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] ||
        fail "this package is for Linux on x86_64; this is $(uname -s) on $(uname -m)"
    local libc version major minor
    libc=$(getconf GNU_LIBC_VERSION 2>/dev/null || true)
    version=${libc#glibc }
    case $version in
        [0-9]*.[0-9]*) ;;
        *) fail "the programs need the GNU C library, 2.35 or later, and this system reports none" ;;
    esac
    major=${version%%.*}
    minor=${version#*.}
    minor=${minor%%.*}
    if [ "$major" -lt 2 ] || { [ "$major" -eq 2 ] && [ "$minor" -lt 35 ]; }; then
        fail "the programs need glibc 2.35 or later; this system has $version"
    fi
}

# Libraries the game loads. A missing one never stops the installation: it
# is named, with the package that usually carries it.
libraries() {
    local libs
    libs=$(ldconfig -p 2>/dev/null || /sbin/ldconfig -p 2>/dev/null || true)
    [ -n "$libs" ] || return 0
    has() {
        case $libs in *"$1"*) return 0 ;; esac
        return 1
    }
    has libasound.so.2 ||
        note "the game will not start without ALSA's library (libasound2 on Debian and Ubuntu, alsa-lib on Fedora and Arch)"
    has libudev.so.1 ||
        note "the game will not start without libudev (libudev1 on Debian and Ubuntu, systemd-libs on Fedora and Arch)"
    has libvulkan.so.1 ||
        note "no Vulkan loader found: missions need a Vulkan graphics driver (libvulkan1 or vulkan-icd-loader, and your GPU's driver)"
    if ! has libwayland-client.so.0 && ! has libX11.so.6; then
        note "neither the Wayland nor the X11 client library was found: no window can open"
    elif has libX11.so.6 && ! has libxkbcommon-x11.so.0; then
        note "on an X11 desktop the windows need libxkbcommon-x11 (libxkbcommon-x11-0 on Debian and Ubuntu)"
    fi
    [ -x /usr/bin/curl ] || note "updates are fetched with /usr/bin/curl, which is missing"
    command -v zenity >/dev/null 2>&1 || command -v kdialog >/dev/null 2>&1 ||
        note "FIND MY GAME and BROWSE need zenity or kdialog; dropping a file or folder on the window, or pasting its path, works without them"
}

# A private, runnable copy of the verifier: a download keeps no executable
# bit, and the folder it sits in may not allow programs to run.
bootstrap() {
    local name
    for name in linux-x64.json linux-x64.sig mercs-update-linux-x64; do
        [ -f "$package/$name" ] && [ ! -L "$package/$name" ] ||
            fail "$name is missing from $package: put every file listed for Linux in one folder"
    done
    ls "$package"/linux-x64-[0-9][0-9][0-9][0-9].pack >/dev/null 2>&1 ||
        fail "no linux-x64 data packs in $package"
    work=$(mktemp -d "${TMPDIR:-/tmp}/openmercs-setup.XXXXXX")
    trap 'rm -rf -- "$work"' EXIT
    cp -- "$package/mercs-update-linux-x64" "$work/mercs-update"
    chmod 700 "$work/mercs-update"
    "$work/mercs-update" --build-id >/dev/null 2>&1 ||
        fail "the verifier cannot run from ${TMPDIR:-/tmp}: set TMPDIR to a folder that allows programs"
}

menu_entry() {
    mkdir -p -- "$apps" "$icons"
    sed -e "1,/^: <<'__OPENMERCS_ICON__'\$/d" -e '/^__OPENMERCS_ICON__$/,$d' "$self" >"$icons/$entry.svg"
    if [ ! -s "$icons/$entry.svg" ]; then
        rm -f -- "$icons/$entry.svg"
        note "this copy of the setup carries no icon, so no menu entry was added"
        return 0
    fi
    cat >"$apps/$entry.desktop" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=$product
Comment=MechWarrior 2: Mercenaries, rebuilt. Needs your own copy of the game.
Exec="$dest/mercs-update" start
Path=$dest
Icon=$entry
Terminal=false
Categories=Game;ActionGame;Simulation;
StartupWMClass=$entry
X-OpenMercs-Root=$dest
EOF
    chmod 644 "$apps/$entry.desktop" "$icons/$entry.svg"
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$apps" >/dev/null 2>&1 || true
    fi
}

# What a removal leaves, and nothing more: its marker, and no entry but the
# marker, the setup, the verifier and a writer lock, each a plain file. No
# current.json and no version folder: no installation lives there.
removed_state() {
    local item
    [ -d "$dest" ] && [ ! -L "$dest" ] || return 1
    [ -f "$dest/.openmercs-removed" ] && [ ! -L "$dest/.openmercs-removed" ] || return 1
    # The marker's exact bytes: the x keeps a trailing newline from being dropped.
    [ "$(cat -- "$dest/.openmercs-removed"; printf x)" = 'OpenMercs review 1x' ] || return 1
    for item in "$dest"/* "$dest"/.[!.]* "$dest"/..?*; do
        [ -e "$item" ] || [ -L "$item" ] || continue
        case ${item##*/} in
            .openmercs-removed | mercs-update | "$setup" | writer.lock) ;;
            *) return 1 ;;
        esac
        [ -f "$item" ] && [ ! -L "$item" ] || return 1
    done
}

# Only the entry this installation wrote: another installation's stays.
forget_menu_entry() {
    if [ -f "$apps/$entry.desktop" ] && grep -qxF "X-OpenMercs-Root=$dest" "$apps/$entry.desktop"; then
        rm -f -- "$apps/$entry.desktop" "$icons/$entry.svg"
    fi
}

case $action in
    install)
        platform
        [ ! -e "$dest/current.json" ] ||
            fail "$product is already in $dest. Its Updates page installs new versions; --repair restores it and --remove takes it away."
        bootstrap
        # Removal leaves its setup and verifier behind. A setup of another
        # build puts its own in their place; the verifier writes the new one.
        # While a writer lock stands nothing changes, and the verifier refuses.
        if [ -e "$dest/mercs-update" ] && ! cmp -s -- "$work/mercs-update" "$dest/mercs-update"; then
            if removed_state; then
                [ -e "$dest/writer.lock" ] || rm -f -- "$dest/mercs-update"
            elif [ -e "$dest/.openmercs-removed" ]; then
                fail "$dest holds files the removal kept: move out what you want to keep and delete the folder, or install into another with --dest"
            fi
        fi
        mkdir -p -- "$(dirname -- "$dest")"
        say "Verifying the signed package and installing into $dest"
        "$work/mercs-update" install "$package" "$dest"
        "$dest/mercs-update" verify
        if [ ! "$self" -ef "$dest/$setup" ]; then
            cp -- "$self" "$dest/$setup"
        fi
        [ "$menu" = no ] || menu_entry
        libraries
        say
        say "Start it from the application menu, or with:"
        say "  \"$dest/mercs-update\" start"
        say "In Steam: Add a Non-Steam Game, choose that program, and set its launch options to: start"
        say "On first start the launcher asks for your MechWarrior 2: Mercenaries folder."
        say "To remove it later: bash \"$dest/$setup\" --remove"
        ;;
    repair)
        [ -e "$dest/current.json" ] || fail "no $product installation in $dest"
        bootstrap
        say "Verifying the signed package and restoring $dest"
        "$dest/mercs-update" repair "$package"
        "$dest/mercs-update" verify
        ;;
    remove)
        if [ -e "$dest/current.json" ]; then
            "$dest/mercs-update" remove
        elif [ -e "$dest/.openmercs-removed" ]; then
            say "The program files in $dest were already removed."
        else
            fail "no $product installation in $dest"
        fi
        forget_menu_entry
        say "Careers and settings are untouched in $data/Mercs."
        say "What is left in $dest is this setup, the verifier and any program file that was changed; delete the folder to finish."
        ;;
esac
exit 0
