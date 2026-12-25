#!/bin/sh
# Installs the three Linux packages in containers, on the oldest system the README names and on a
# new one, and starts each. The deb goes over an installed 0.5.3, as the updater of 0.5 does it.
set -eu

dir=$(cd "$1" && pwd)
old=https://github.com/yappologistic/Unmuze/releases/download/v0.5.3/Unmuze_0.5.3_amd64.deb
old_sha256=83c23f9549185a6e71da66d0eacd0d0039872f52e241c78a3f7dbbe35f4534a2

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl --fail --silent --show-error --location --proto '=https' --retry 3 --output "$work/old.deb" "$old"
echo "$old_sha256  $work/old.deb" | sha256sum --check --quiet

echo "== deb, over 0.5.3, on Ubuntu 22.04"
docker run --rm -v "$dir:/packages:ro" -v "$work:/old:ro" ubuntu:22.04 sh -euc '
  # Only what 0.5.3 brings along is there when the new one arrives.
  apt-get -q update > /dev/null
  apt-get -q install --yes --no-install-recommends libxkbcommon0 libwayland-client0 libgcc-s1 > /dev/null
  dpkg --force-depends -i /old/old.deb > /dev/null 2>&1
  dpkg -i /packages/*.deb
  test "$(cat /usr/lib/unmuze/install-kind)" = deb
  unmuze --self-test
  dpkg --remove unmuze
  test ! -e /usr/lib/unmuze && test ! -e /usr/bin/unmuze'

echo "== rpm, on Fedora"
docker run --rm -v "$dir:/packages:ro" fedora:43 sh -euc '
  dnf --quiet --assumeyes install /packages/*.rpm
  test "$(cat /usr/lib/unmuze/install-kind)" = rpm
  unmuze --self-test
  dnf --quiet --assumeyes remove unmuze
  test ! -e /usr/lib/unmuze && test ! -e /usr/bin/unmuze'

echo "== AppImage, on Debian 12"
docker run --rm -v "$dir:/packages:ro" debian:12-slim sh -euc '
  cp /packages/*.AppImage /tmp/unmuze && chmod +x /tmp/unmuze
  # A container has no FUSE, so this one unpacks itself first.
  /tmp/unmuze --appimage-extract-and-run --self-test'
