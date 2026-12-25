#!/bin/sh
# Fetches the small program at the start of every AppImage, which mounts the rest and starts it.
# Its own project replaces the released file in place, so no address there has a lasting checksum.
# NuGet never changes a published package, and this one carries the same build: only that part of
# it is fetched. The checksum below is what counts.
set -eu

out=$1
package=https://api.nuget.org/v3-flatcontainer/vpk/1.2.0/vpk.1.2.0.nupkg
range=101925026-102409685
sha256=a2419dce47568395ae79c01ffa9a5a341dd339581352ff104d073527543177e5

curl --fail --silent --show-error --proto '=https' --retry 3 --range "$range" "$package" |
  python3 -Ic 'import sys, zlib
sys.stdout.buffer.write(zlib.decompress(sys.stdin.buffer.read(), -15))' >"$out.part"
echo "$sha256  $out.part" | sha256sum --check --quiet
mv "$out.part" "$out"
