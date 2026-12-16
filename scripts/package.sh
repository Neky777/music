#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .work dist
# Keep local Cargo and source paths out of release panic strings.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=/build"
export CXXFLAGS="${CXXFLAGS:-} -ffile-prefix-map=$HOME=/build"
cargo build --release --locked -j "${CARGO_BUILD_JOBS:-6}"
app="dist/BETWEEN Music.app"
bin="$app/Contents/MacOS"
res="$app/Contents/Resources"
mkdir -p "$bin" "$res" .work/AppIcon.iconset
cp assets/Info.plist "$app/Contents/"
cp assets/yamu-LICENSE.txt "$res/"
if [[ ! -f "$res/AppIcon.icns" || assets/Icon.png -nt "$res/AppIcon.icns" ]];then
  for d in 16 32 128 256 512; do
    sips -z $d $d assets/Icon.png --out ".work/AppIcon.iconset/icon_${d}x${d}.png" >/dev/null
    sips -z $((2*d)) $((2*d)) assets/Icon.png --out ".work/AppIcon.iconset/icon_${d}x${d}@2x.png" >/dev/null
  done
  iconutil -c icns .work/AppIcon.iconset -o "$res/AppIcon.icns"
fi
cp target/release/between-music "$bin/between-music.new"
mv "$bin/between-music.new" "$bin/between-music"
codesign --force --sign - --identifier art.madebybetween.music "$app"
codesign --verify --strict --verbose=2 "$app"
file "$bin/between-music"
if [[ "${1:-}" == "--app" ]]; then exit; fi
stage=$(mktemp -d "$PWD/.work/stage.XXXXXX")
trap 'rm -rf "$stage"' EXIT
ditto "$app" "$stage/BETWEEN Music.app"
ln -s /Applications "$stage/Applications"
hdiutil create -volname 'BETWEEN Music' -srcfolder "$stage" -format UDZO -ov 'dist/BETWEEN Music.dmg'
hdiutil verify 'dist/BETWEEN Music.dmg'
(cd dist && shasum -a 256 'BETWEEN Music.dmg' > SHA256SUMS)
