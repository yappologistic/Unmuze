# Packs files that are already built. `cargo xtask package` defines version and tree.
Name: unmuze
Version: %{version}
Release: 1
Summary: Save permitted audio and video from a link
License: MIT
URL: https://github.com/yappologistic/Unmuze

# Loaded when the app starts, so rpm cannot find them in the program by itself. Sonames, since
# the distributions name the packages differently.
Requires: libxkbcommon.so.0()(64bit)
Requires: libwayland-client.so.0()(64bit)
Recommends: libxkbcommon-x11.so.0()(64bit)
Recommends: libvulkan.so.1()(64bit)
Recommends: xdg-utils
Recommends: xdg-desktop-portal
Recommends: ca-certificates
Recommends: /usr/bin/pkexec

%global debug_package %{nil}
%global __strip /bin/true
%global _build_id_links none
# The times in the package are those of the commit, and nothing names the computer that packed it.
%global use_source_date_epoch_as_buildtime 1
%global clamp_mtime_to_source_date_epoch 1
%global _buildhost localhost

%description
Paste the link of a public video, track or playlist, choose a format, and keep a copy on your own
computer. There is no account, no server and no tracking.

%install
cp -a %{tree}/. %{buildroot}

%files
/usr/bin/unmuze
/usr/lib/unmuze
/usr/share/applications/Unmuze.desktop
/usr/share/doc/unmuze
/usr/share/icons/hicolor/*/apps/unmuze.png
/usr/share/metainfo/io.github.yappologistic.Unmuze.metainfo.xml
