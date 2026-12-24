#!/usr/bin/env bash
# OpenMercs setup for Linux on x86_64. It installs for the current user alone:
# no root, no package manager, nothing outside your home folder.
#
#   bash OpenMercs-Setup-linux-x64.sh              install into ~/.local/share/OpenMercs
#   bash OpenMercs-Setup-linux-x64.sh --download   fetch the latest release and install it, no questions
#   bash OpenMercs-Setup-linux-x64.sh --forget     delete a download that was not finished
#   bash OpenMercs-Setup-linux-x64.sh --dest DIR   install into another folder
#   bash OpenMercs-Setup-linux-x64.sh --no-menu    add no application menu entry
#   bash OpenMercs-Setup-linux-x64.sh --repair     restore the installed version (--download: from GitHub)
#   bash OpenMercs-Setup-linux-x64.sh --remove     remove the program; careers and settings stay
#   ... --package DIR                              the signed package is in DIR, not beside this script
#
# This file alone is enough: it asks before it downloads the latest release
# from GitHub. With the signed package beside it (linux-x64.json, linux-x64.sig
# and every linux-x64-NNNN.pack) it installs from that and uses no network.
# The verifier, mercs-update, does the download, checks the signature and every
# file, and is the only program that writes the game's files. This script adds
# a menu entry and its icon, and nothing else.
#
# tools/release/linux.sh appends the icon and the verifier, as blocks the shell
# reads past, when it builds the setup that ships; this file alone adds no menu
# entry and needs mercs-update-linux-x64 in the package.
set -euo pipefail
umask 022

product=OpenMercs
entry=openmercs
setup=OpenMercs-Setup-linux-x64.sh
page=https://github.com/Alopexus/OpenMercs/releases
self=${BASH_SOURCE[0]}
here=$(cd -- "$(dirname -- "$self")" && pwd -P)
data=${XDG_DATA_HOME:-$HOME/.local/share}
apps=$data/applications
icons=$data/icons/hicolor/scalable/apps
dest=$data/$product
package=$here
action=install
menu=yes
from=
named=no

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
            if [ "$1" = --dest ]; then dest=$2; else package=$2 named=yes; fi
            shift
            ;;
        --no-menu) menu=no ;;
        --download) from=github ;;
        --forget) action=forget ;;
        --repair) action=repair ;;
        --remove) action=remove ;;
        -h | --help)
            sed -n '2,12p' "$self" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *) fail "unknown option $1 (--help lists them)" ;;
    esac
    shift
done

[ "$(id -u)" -ne 0 ] || fail "run this as yourself, not as root: it installs for one user"
case $dest in /*) ;; *) dest=$PWD/$dest ;; esac
case $package in /*) ;; *) package=$PWD/$package ;; esac
[ "$from" != github ] || [ "$named" = no ] || fail "choose --download or --package, not both"
# Where the verifier keeps a download until all of it is installed.
kept=$(dirname -- "$dest")/.$(basename -- "$dest")-download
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
    [ -x /usr/bin/curl ] || note "downloads and updates are fetched with /usr/bin/curl, which is missing"
    command -v zenity >/dev/null 2>&1 || command -v kdialog >/dev/null 2>&1 ||
        note "FIND MY GAME and BROWSE need zenity or kdialog; dropping a file or folder on the window, or pasting its path, works without them"
}

plain() { [ -f "$1" ] && [ ! -L "$1" ]; }
amount() {
    LC_ALL=C awk -v n="$1" 'BEGIN { if (n < 1e9) printf "%.1f MB", n / 1e6; else printf "%.2f GB", n / 1e9 }'
}

# A private, runnable copy of the verifier this setup carries, held to the
# digest written with it: a download that was cut off is found here. A script
# without one uses the package's.
bootstrap() {
    work=$(mktemp -d "${TMPDIR:-/tmp}/openmercs-setup.XXXXXX")
    trap 'rm -rf -- "$work"' EXIT
    sed -e "1,/^: <<'__OPENMERCS_VERIFIER__'\$/d" -e '/^__OPENMERCS_VERIFIER__$/,$d' "$self" >"$work/block"
    if [ -s "$work/block" ]; then
        if ! sed 1d "$work/block" | base64 -d >"$work/mercs-update" 2>/dev/null ||
            [ "$(sha256sum <"$work/mercs-update")" != "$(head -n 1 "$work/block")  -" ]; then
            fail "this setup did not arrive whole. Download it again: $page"
        fi
        rm -f -- "$work/block"
    elif plain "$package/mercs-update-linux-x64"; then
        cp -- "$package/mercs-update-linux-x64" "$work/mercs-update"
    else
        fail "this copy of the setup carries no verifier, or did not arrive whole. Download it again: $page"
    fi
    chmod 700 "$work/mercs-update"
    "$work/mercs-update" --build-id >/dev/null 2>&1 ||
        fail "the verifier cannot run from ${TMPDIR:-/tmp}: set TMPDIR to a folder that allows programs"
}

# Nothing of a package is in the folder: the setup was downloaded by itself.
alone() {
    local item
    for item in "$package"/linux-x64.json "$package"/linux-x64.sig "$package"/linux-x64-*.pack; do
        [ ! -e "$item" ] || return 1
    done
}
# What of the package is not in its folder, by its own list, one a line.
gaps() {
    local name size parts
    for name in linux-x64.json linux-x64.sig; do
        plain "$package/$name" || say "  $name"
    done
    parts=$(grep -aoE '"name": ?"linux-x64-[0-9]{4,6}\.pack"[^{}]*"size": ?[0-9]+' "$package/linux-x64.json" 2>/dev/null |
        sed -E 's/^"name": ?"([^"]*)".*[^0-9]([0-9]+)$/\1 \2/' || true)
    if [ -z "$parts" ]; then
        say "  every file named linux-x64- and a number, ending in .pack"
        return 0
    fi
    while read -r name size; do
        if ! plain "$package/$name"; then
            say "  $name"
        elif [ "$(stat -c %s -- "$package/$name")" != "$size" ]; then
            say "  $name (not complete, or of another version)"
        fi
    done <<<"$parts"
}

# Where the release comes from: the package, when it is whole; else GitHub,
# asked for with --download or agreed to here. Nobody to ask is a refusal.
choose() {
    local missing='' answer latest version size id here parent needed free
    if [ "$from" != github ]; then
        missing=$(gaps)
        if [ -z "$missing" ]; then
            from=package
            return 0
        fi
        if alone && [ "$named" = no ]; then
            missing=
        else
            say "These files are missing from $package:"
            say "$missing"
        fi
        [ "$named" = no ] || fail "put every file listed for Linux in that folder, or use --download"
        if [ ! -t 0 ] || [ ! -t 1 ]; then
            fail "run this again with --download to fetch the latest release, or put every file listed for Linux beside this setup: $page"
        fi
    fi
    say "Asking GitHub for the latest release"
    latest=$("$work/mercs-update" latest) || exit 1
    read -r answer version size id <<<"$latest"
    [ "$answer" = LATEST ] || fail "GitHub's answer could not be read. Try again later."
    here=0
    [ ! -d "$kept/$id" ] || here=$(find "$kept/$id" -maxdepth 1 -type f -name '*.pack' -printf '%s\n' | awk '{ n += $1 } END { printf "%d", n }')
    parent=$(dirname -- "$dest")
    while [ ! -d "$parent" ]; do parent=$(dirname -- "$parent"); done
    # The packs and the unpacked files are on the drive together at the end.
    needed=$((size * 2 - here + 67108864))
    free=$(($(df -Pk -- "$parent" | awk 'NR == 2 { print $4 }') * 1024))
    say "OpenMercs $version: $(amount "$size") to download$([ "$here" = 0 ] || printf ', %s of it already here' "$(amount "$here")")."
    say "Installing needs $(amount "$needed") free in $parent, which has $(amount "$free")."
    [ "$free" -ge "$needed" ] ||
        fail "not enough room there. Make room, or choose a folder on another drive with --dest. Nothing was downloaded."
    if [ "$from" != github ]; then
        read -r -p "Download and install it into $dest? [Y/n] " answer || answer=n
        case $answer in
            '' | [Yy] | [Yy][Ee][Ss]) ;;
            *)
                say "Nothing was changed."
                exit 0
                ;;
        esac
    fi
    from=github
}
# The verifier at work on a download. Ctrl-C ends it too; this script then
# says what is left.
download() {
    local ended=0 broke=no
    trap 'broke=yes' INT
    "$@" || ended=$?
    trap - INT
    [ "$ended" != 0 ] || return 0
    [ "$broke" = no ] || say
    if [ -d "$kept" ]; then
        say "What has arrived is kept in $kept. Run this setup again to carry on where it stopped, or with --forget to delete it."
    fi
    exit 1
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
        if [ -e "$dest" ] && ! removed_state && [ ! -e "$dest/.openmercs-removed" ]; then
            fail "$dest is already there and is no $product folder: choose a new one with --dest"
        fi
        choose
        # Removal leaves its setup and verifier behind. A setup of another
        # build puts its own in their place; the verifier writes the new one.
        # While a writer lock stands nothing changes, and the verifier refuses.
        # A downloaded release brings its own, whichever that is.
        if [ "$from" = github ] && [ -e "$dest" ]; then
            removed_state ||
                fail "$dest holds files the removal kept: move out what you want to keep and delete the folder, or install into another with --dest"
            [ -e "$dest/writer.lock" ] || rm -f -- "$dest/mercs-update"
        elif [ -e "$dest/mercs-update" ] && ! cmp -s -- "$work/mercs-update" "$dest/mercs-update"; then
            if removed_state; then
                [ -e "$dest/writer.lock" ] || rm -f -- "$dest/mercs-update"
            elif [ -e "$dest/.openmercs-removed" ]; then
                fail "$dest holds files the removal kept: move out what you want to keep and delete the folder, or install into another with --dest"
            fi
        fi
        mkdir -p -- "$(dirname -- "$dest")"
        if [ "$from" = github ]; then
            download "$work/mercs-update" fetch "$dest" --words
        else
            say "Verifying the signed package and installing into $dest"
            "$work/mercs-update" install "$package" "$dest"
        fi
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
        choose
        if [ "$from" = package ]; then
            say "Verifying the signed package and restoring $dest"
            "$dest/mercs-update" repair "$package"
        elif cmp -s -- "$work/mercs-update" "$dest/mercs-update"; then
            download "$dest/mercs-update" repair --words
        else
            say "Downloading, checking and restoring $dest. This says nothing until it is done."
            download "$dest/mercs-update" repair
        fi
        "$dest/mercs-update" verify
        ;;
    forget)
        bootstrap
        [ -d "$kept" ] || fail "there is no unfinished download for $dest"
        "$work/mercs-update" forget "$dest"
        say "The unfinished download for $dest was deleted."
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
