#!/bin/sh
# Takes the app out of the disk image and out of the updater's archive, checks its signature, and
# starts it.
set -eu

dir=$(cd "$1" && pwd)
work=$(mktemp -d)
volume=$work/volume
trap 'hdiutil detach -quiet "$volume" 2> /dev/null || true; rm -rf "$work"' EXIT

try() {
  codesign --verify --deep --strict "$1"
  plutil -lint -s "$1/Contents/Info.plist"
  test "$(lipo -archs "$1/Contents/MacOS/unmuze")" = arm64
  "$1/Contents/MacOS/unmuze" --self-test
}

echo "== disk image"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$volume" "$dir"/Unmuze_*_aarch64.dmg
test "$(readlink "$volume/Applications")" = /Applications
cp -R "$volume/Unmuze.app" "$work/from-image.app"
try "$work/from-image.app"

echo "== archive for the updater"
mkdir "$work/archive"
tar -xzf "$dir/Unmuze_aarch64.app.tar.gz" -C "$work/archive"
test "$(ls -A "$work/archive")" = Unmuze.app
try "$work/archive/Unmuze.app"
