#!/usr/bin/env bash
# The Linux x64 setup for a prepared runtime: the setup script with the icon it
# places and the verifier it downloads and installs with, and that verifier
# once more as a file of its own, for checking a release. The programs are first held to the baseline, so a
# build made on a newer system cannot ship by accident.
#   linux.sh <runtime> <new-out-folder>
set -euo pipefail
[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]]
runtime=$1
out=$2
[[ -d $runtime && ! -e $out ]]
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)

# glibc 2.35 (Ubuntu 22.04, Debian 12 and everything since). Beyond the C
# library the programs may link only what every desktop has: ALSA and udev.
# Windows, Vulkan and the keyboard map are loaded at run time and are not
# link-time needs.
baseline=2.35
allowed=' libc.so.6 libm.so.6 libgcc_s.so.1 libdl.so.2 libpthread.so.0 librt.so.1 ld-linux-x86-64.so.2 libasound.so.2 libudev.so.1 '
for name in client server bot launcher smacker addons update; do
    program=$runtime/mercs-$name
    [[ -f $program && ! -L $program ]] || { echo "missing mercs-$name" >&2; exit 1; }
    objdump -f "$program" | grep -q 'file format elf64-x86-64' ||
        { echo "mercs-$name is not a Linux x86_64 program" >&2; exit 1; }
    for library in $(objdump -p "$program" | awk '$1 == "NEEDED" { print $2 }'); do
        [[ $allowed == *" $library "* ]] ||
            { echo "mercs-$name links $library, which the baseline does not promise" >&2; exit 1; }
    done
    newest=$(objdump -T "$program" | grep -o 'GLIBC_[0-9.]*' | cut -d_ -f2 | sort -uV | tail -n 1)
    [[ -n $newest && $(printf '%s\n' "$newest" "$baseline" | sort -V | tail -n 1) == "$baseline" ]] ||
        { echo "mercs-$name asks for glibc $newest, newer than $baseline" >&2; exit 1; }
done

mkdir -p -- "$out"
setup=$out/OpenMercs-Setup-linux-x64.sh
icon=$here/../../assets/OpenMercs_Icon.svg
grep -q '^<svg ' "$icon"
[[ $(tail -c 1 "$icon" | od -An -c | tr -d ' ') == '\n' ]]
if grep -q '__OPENMERCS_' "$icon" || grep -q "^: <<'__OPENMERCS_[A-Z]*__'\$" "$here/linux-setup.sh"; then
    echo "a marker is already in the icon or the setup" >&2
    exit 1
fi
# The icon and the verifier ride after the script's end as blocks the shell
# reads past, so the whole file stays a valid script. The verifier's first line
# is its digest: a setup that was cut off must not run a part of it.
{
    cat "$here/linux-setup.sh"
    echo ": <<'__OPENMERCS_ICON__'"
    cat "$icon"
    echo __OPENMERCS_ICON__
    echo ": <<'__OPENMERCS_VERIFIER__'"
    sha256sum <"$runtime/mercs-update" | cut -d' ' -f1
    base64 "$runtime/mercs-update"
    echo __OPENMERCS_VERIFIER__
} >"$setup"
bash -n "$setup"
# The setup must hand the icon back whole, by the command it uses itself.
cmp <(sed -e "1,/^: <<'__OPENMERCS_ICON__'\$/d" -e '/^__OPENMERCS_ICON__$/,$d' "$setup") "$icon"
cmp <(sed -e "1,/^: <<'__OPENMERCS_VERIFIER__'\$/d" -e '/^__OPENMERCS_VERIFIER__$/,$d' "$setup" | sed 1d | base64 -d) "$runtime/mercs-update"
install -m 755 "$runtime/mercs-update" "$out/mercs-update-linux-x64"
cmp "$runtime/mercs-update" "$out/mercs-update-linux-x64"
(cd -- "$out" && sha256sum OpenMercs-Setup-linux-x64.sh mercs-update-linux-x64)
