# Getting started

## Install

Take the file for your system from the
[latest release](https://github.com/yappologistic/Unmuze/releases/latest).

### Windows

Start `Unmuze_<version>_x64-setup.exe`. It installs for your user only and does not ask for an
administrator.

Unmuze has no paid certificate, so SmartScreen may warn about an unknown publisher. Choose
**More info**, then **Run anyway**. To be sure of the file, compare it with `SHA256SUMS.txt` from the
same release:

```powershell
Get-FileHash .\Unmuze_<version>_x64-setup.exe
```

Two other files are for special cases:

- `x64-portable.zip` runs without installing. Unpack the whole folder and start `unmuze.exe`. It does
  not update itself.
- `x64_en-US.msi` installs for all users and is meant for administrators.

### macOS

You need macOS 14.4 or newer on a Mac with Apple silicon.

Open `Unmuze_<version>_aarch64.dmg` and drag Unmuze into Applications. Apple has not checked the app,
so macOS stops the first start. Open **System Settings**, **Privacy & Security**, and choose
**Open Anyway** near the end of the page.

### Linux

```sh
sudo apt install ./Unmuze_<version>_amd64.deb         # Debian 12, Ubuntu 22.04 or newer
sudo dnf install ./Unmuze-<version>-1.x86_64.rpm      # Fedora
chmod +x Unmuze_<version>_amd64.AppImage              # everything else, then start it
```

## Get the tools

Unmuze needs two programs to work: yt-dlp reads links and downloads, FFmpeg converts. At the first
start press **Install**. Unmuze fetches fixed versions of both, about 70 to 90 MB, and checks them
before it runs them.

If you have them already, Unmuze finds them on your `PATH`.

## Save something

1. Copy the link of a public video, track, post or playlist.
2. Press Ctrl+V anywhere in Unmuze (Command+V on a Mac). It looks up what is behind the link.
3. Choose audio or video and the quality. In a playlist, choose the items as well. [Features and
   limits](features.md) says what each quality is.
4. Press **Download**. The file goes into the folder shown there.

The Queue page shows what runs and what waits. The Library page keeps the last 100 downloads, to
open them, show them in their folder or get them again. What Unmuze starts with, such as the folder and
the quality, is up to you: [Settings](settings.md) has the list. If something fails, see
[Troubleshooting](troubleshooting.md).

## Update

Unmuze looks for a new version when it starts, and tells you. **Settings**, **Updates** installs it.
Settings, library and tools of version 0.5 are kept.

## Remove

Remove Unmuze the way your system removes apps. Your settings and the tools stay in the
[data folder](troubleshooting.md#the-data-folder) until you delete it. Downloads are never touched.
