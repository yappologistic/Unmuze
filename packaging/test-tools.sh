#!/usr/bin/env bash
# Lets the built app fetch the real yt-dlp and FFmpeg, then has them save and convert a sound. It is the only test of the addresses and checksums in
# core/tool_rules.blood, so it needs a network and runs with the packages, not with every change.
#
#   packaging/test-tools.sh target/release/unmuze
set -euo pipefail

app=$1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# A data folder of its own, by the rules of each system.
case "$(uname -s)" in
  Linux) export XDG_DATA_HOME=$work; tools=$work/app.unmuze.local/tools ;;
  Darwin) export HOME=$work; tools="$work/Library/Application Support/app.unmuze.local/tools" ;;
  *) APPDATA=$(cygpath -w "$work"); export APPDATA; tools=$work/app.unmuze.local/tools ;;
esac

"$app" --self-test tools

find_tool() {
  find "$tools/$1" -type f \( -name "$1" -o -name "$1.exe" \) | head -n 1
}
yt_dlp=$(find_tool yt-dlp)
ffmpeg=$(find_tool ffmpeg)
[ -n "$yt_dlp" ] && [ -n "$ffmpeg" ]

mkdir "$work/in" "$work/out"
"$ffmpeg" -loglevel error -f lavfi -i "sine=duration=2" "$work/in/tone.wav"
page=$work/in/tone.wav
command -v cygpath > /dev/null && page=/$(cygpath -m "$page")
"$yt_dlp" --ignore-config --no-progress --enable-file-urls --extract-audio --audio-format mp3 \
  --ffmpeg-location "$ffmpeg" --output "$work/out/%(title)s.%(ext)s" "file://$page"
test -s "$work/out/tone.mp3"
echo "both tools were installed and work"
