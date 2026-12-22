#!/usr/bin/env bash
# Private, ad-hoc development bundle only. Issuer signing and notarization are separate gates.
set -euo pipefail
[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]]
runtime=$1
out=$2
version=$3
revision=$4
[[ ! -e "$out" && $revision =~ ^[a-f0-9]{40}$ && $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$ ]]
# Review CI keeps its original isolated identifier. The optional local
# candidate path is ad-hoc only and requires the complete desktop inputs.
identity=com.openmercs.review
sequence=$(python3 tools/release/settings.py get sequence)
[[ $version == "$(python3 tools/release/settings.py get version)" ]]
case "${5:-}" in
    '') ;;
    --local-candidate)
        [[ "$#" == 5 ]]
        identity=com.openmercs.game
        python3 - "$runtime" <<'PY'
import hashlib,pathlib,sys
sys.path.insert(0,'tools/release')
from world_payload import check_release
root=pathlib.Path(sys.argv[1])
entries=[]
for p in root.rglob('*'):
    if p.is_symlink(): raise ValueError('runtime contains a link')
    if p.is_file():
        entries.append({'path':p.relative_to(root).as_posix(),'sha256':hashlib.sha256(p.read_bytes()).hexdigest()})
check_release(entries)
PY
        ;;
    *) echo 'Unknown Mac packaging mode' >&2; exit 1 ;;
esac
app="$out/image/OpenMercs.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$out/AppIcon.iconset"
for bin in mercs-client mercs-server mercs-bot mercs-launcher mercs-smacker mercs-addons mercs-update; do
    lipo "$runtime/$bin" -verify_arch arm64
    install -m 755 "$runtime/$bin" "$app/Contents/MacOS/$bin"
done
for dir in remake shell-environments shell-music soundtrack sounds licences ia-sheets world-packages texture-cache-bc7; do
    if [[ -d "$runtime/$dir" ]]; then
        ditto "$runtime/$dir" "$app/Contents/Resources/$dir"
        ln -s "../Resources/$dir" "$app/Contents/MacOS/$dir"
    fi
done
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/OpenMercs_Icon_64.png --out "$out/AppIcon.iconset/icon_"$size"x"$size".png" >/dev/null
    sips -z "$((2*size))" "$((2*size))" assets/OpenMercs_Icon_64.png --out "$out/AppIcon.iconset/icon_"$size"x"$size"@2x.png" >/dev/null
done
iconutil -c icns "$out/AppIcon.iconset" -o "$app/Contents/Resources/AppIcon.icns"
python3 - "$app" "$version" "$revision" "$identity" "$sequence" <<'PY'
import plistlib,sys,pathlib
app,version,rev,identity,sequence=sys.argv[1:]
info=dict(CFBundleName='OpenMercs',CFBundleDisplayName='OpenMercs',CFBundleIdentifier=identity,
          CFBundleExecutable='mercs-launcher',CFBundlePackageType='APPL',CFBundleShortVersionString=version.split('-')[0],
          CFBundleVersion=sequence,CFBundleIconFile='AppIcon',NSHighResolutionCapable=True,OpenMercsRevision=rev)
(pathlib.Path(app)/'Contents/Info.plist').write_bytes(plistlib.dumps(info))
PY
plutil -lint "$app/Contents/Info.plist"
for bin in "$app"/Contents/MacOS/mercs-*; do codesign --force --sign - "$bin"; done
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
# Only pack the exact bytes that survived final app signing.
if [[ "${5:-}" == --local-candidate ]]; then
    for bin in "$app"/Contents/MacOS/mercs-*; do
        install -m 755 "$bin" "$runtime/$(basename "$bin")"
        cmp "$bin" "$runtime/$(basename "$bin")"
    done
fi
ln -s /Applications "$out/image/Applications"
dmg="$out/OpenMercs-$version-macos-arm64.dmg"
hdiutil create -format UDZO -volname "OpenMercs" -srcfolder "$out/image" "$dmg"
hdiutil verify "$dmg"
shasum -a 256 "$dmg"
