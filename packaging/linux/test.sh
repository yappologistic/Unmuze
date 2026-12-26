#!/bin/sh
# Installs the three Linux packages in containers, on the oldest system the README names and on a
# new one, and starts each. The deb goes over an installed 0.5.3 and the rpm over 0.6.0, as their
# updaters do it. The deb is then installed once more in the way of today's updater.
set -eu

dir=$(cd "$1" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# fetch <version> <file> <sha256> <name>
fetch() {
  curl --fail --silent --show-error --location --proto '=https' --retry 3 --output "$work/$4" \
    "https://github.com/yappologistic/Unmuze/releases/download/v$1/$2"
  echo "$3  $work/$4" | sha256sum --check --quiet
}
fetch 0.5.3 Unmuze_0.5.3_amd64.deb \
  83c23f9549185a6e71da66d0eacd0d0039872f52e241c78a3f7dbbe35f4534a2 old.deb
fetch 0.6.0 Unmuze-0.6.0-1.x86_64.rpm \
  f49957cd93b964262ca9cb4f026f90a59828e8ab816ac0a09226eae03ae75cbf old.rpm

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
  test ! -e /usr/lib/unmuze && test ! -e /usr/bin/unmuze
  # The arguments of crates/unmuze-host/src/update.rs.
  DEBIAN_FRONTEND=noninteractive apt-get install --yes --no-remove --no-install-recommends \
    --option=DPkg::Lock::Timeout=60 /packages/*.deb
  unmuze --self-test
  dpkg --remove unmuze'

echo "== rpm, over 0.6.0, on Fedora"
docker run --rm -v "$dir:/packages:ro" -v "$work:/old:ro" fedora:43 sh -euc '
  dnf --quiet --assumeyes install /old/old.rpm
  # A rehearsal may carry the number that is installed already.
  rpm -U --replacepkgs --oldpackage /packages/*.rpm
  test "$(cat /usr/lib/unmuze/install-kind)" = rpm
  unmuze --self-test
  dnf --quiet --assumeyes remove unmuze
  test ! -e /usr/lib/unmuze && test ! -e /usr/bin/unmuze'

echo "== AppImage, on Debian 12"
docker run --rm -v "$dir:/packages:ro" debian:12-slim sh -euc '
  cp /packages/*.AppImage /tmp/unmuze && chmod +x /tmp/unmuze
  # A container has no FUSE, so this one unpacks itself first.
  /tmp/unmuze --appimage-extract-and-run --self-test'
