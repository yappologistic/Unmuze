<p align="center"><img src="assets/icon/256.png" alt="" width="112"></p>

<h1 align="center">Unmuze</h1>

<p align="center">
  Paste a link, choose a format, keep a copy.<br>
  A small desktop app for Linux, Windows and macOS that saves public audio and video you are
  allowed to keep.
</p>

<p align="center">
  <img src="assets/hero.webp" alt="Two windows of Unmuze: a video that is ready to be saved in the light theme, and the library with its covers in the dark theme behind it." width="900">
</p>

## What it does

- Saves single public items from YouTube, SoundCloud, TikTok, Instagram, Twitter/X and Pinterest.
- Opens YouTube playlists and SoundCloud sets, and saves the items you choose.
- Writes MP3, M4A, Opus, WAV or MP4, from the best the source has or from one exact format of it.
- Puts title, creator and picture into the file, splits by chapters, and saves subtitles as SRT.
- Runs one to three downloads at once, and goes on with the rest when it is opened again.
- Keeps a searchable library of the last 100.
- Follows your taste: light or dark, any accent colour, a background from the cover, contrast, size,
  spacing, motion, glass, and the pages at the side or at the bottom.

## What it does not do

It does not sign in anywhere and does not get around DRM, paywalls, region locks or private links.
Spotify and other protected services do not work, and neither do whole profiles, boards or
timelines. [Features and limits](docs/features.md) has the details.

You need the right to save what you download, such as your own work or media whose licence allows
it.

## Install

Get the file for your system from the
[latest release](https://github.com/yappologistic/Unmuze/releases/latest).

| System | File | Needs |
|---|---|---|
| Windows | `x64-setup.exe`, or `x64-portable.zip` without installing | Windows 10 or 11, 64 bit |
| macOS | `aarch64.dmg` | macOS 14.4 or newer, Apple silicon |
| Debian, Ubuntu | `amd64.deb` | Debian 12, Ubuntu 22.04 or newer |
| Fedora, openSUSE | `x86_64.rpm` | Fedora 36, openSUSE Leap 15.6 or newer |
| Other Linux | `amd64.AppImage` | glibc 2.35 or newer |

At the first start, press **Install** to let Unmuze fetch yt-dlp and FFmpeg, which do the actual
work. [Getting started](docs/getting-started.md) walks through it, and explains the warning that
Windows and macOS show for an app without a paid certificate.

[Settings](docs/settings.md) lists all that can be set, and
[Troubleshooting](docs/troubleshooting.md) helps when a download, an update or the start fails.

## Privacy

There is no account, no server and no tracking. Settings, library and tools stay in one folder on
your computer. Unmuze talks to the site of your link, and to GitHub for the tools and for updates.
Tools are checked against fixed checksums and updates against a signature before they are used.

## How it is built

Unmuze is two programs. The window is written in Rust with
[Rune](https://github.com/anomalyco/rune) and
[Rusty Glass](https://github.com/yappologistic/rusty-glass). The rules, the settings, the library, the
downloads and the programs that make them belong to the core, written in
[Blood](https://github.com/anomalyco/blood). The core declares what it may do, and the compiler holds
it to that: it has no access to the network.
[ARCHITECTURE.md](ARCHITECTURE.md) shows how the two work together.

## Development

With Rust and Blood 0.0.22 installed:

```sh
cargo xtask run      # build both programs and start the app
cargo xtask check    # format, lints, rules and tests
```

[Development](docs/development.md) lists what each system needs, and
[CONTRIBUTING.md](CONTRIBUTING.md) what a change should look like.

## Licence

[MIT](LICENSE). The parts made by others are in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
