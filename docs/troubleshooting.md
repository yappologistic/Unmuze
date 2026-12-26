# Troubleshooting

**A link that worked before fails.** Sites change all the time, and yt-dlp follows. Look for a new
version of Unmuze in Settings: it knows a newer yt-dlp. Then press **Update** in Settings, Tools.
A yt-dlp from your system is updated by your system, or press **Install Unmuze's own** there.

**"yt-dlp is missing" or "FFmpeg is missing".** Open Settings, Tools, and press **Install**. If that
fails, check that you can open github.com. You can also install both with your system's package
manager; Unmuze finds them on the `PATH`.

**A tool is damaged.** **Reinstall** in Settings, Tools fetches both anew.

**A tool failed its check.** The download did not match the checksum that Unmuze knows, so it was
thrown away. Try again later. A proxy or a virus scanner that changes files has the same effect.

**Some YouTube formats are missing.** YouTube hides them from a yt-dlp that cannot run JavaScript.
Install [Deno](https://deno.com), Node.js, QuickJS or Bun and look the link up again. Unmuze finds it
on the `PATH`. A yt-dlp of your own must be 2025.11.12 or newer for this, and 2024.04.09 or newer at all.

**"The site asks to sign in, or to wait."** The source is not public, and Unmuze cannot save it. Or the
site has had too many requests from your network: try again later.

**No chapters or subtitles were saved.** The source has none, or did not hand the subtitles out: the
queue says "Saved, without subtitles" then, and a second try later may get them.

**"Saved, but a part is missing at the source".** The site has lost a piece of a stream. Unmuze saved
the rest, with a gap in it. Another format may be whole.

**The app does not start.** Ask it why, in a terminal:

```sh
unmuze --self-test                                              # deb, rpm
./Unmuze_<version>_amd64.AppImage --self-test
/Applications/Unmuze.app/Contents/MacOS/unmuze --self-test
```

Close Unmuze first, since two cannot use the data folder. This starts everything without a window and
says what is wrong. On Linux the window needs a Vulkan driver to be fast (`mesa-vulkan-drivers` on
Debian and Ubuntu, `vulkan-loader` and `mesa-vulkan-drivers` on Fedora). An AppImage uses FUSE to
start. Without it, it unpacks itself each time; if it does not, start it with
`--appimage-extract-and-run`.

**"Another Unmuze is open and works with the same library."** Only one can use the data folder. A
second start normally brings the first window to the front, so that one no longer answers. End it, or
sign out of the computer and in again, and press **Start again**.

**An update does not install.** A deb or rpm asks for an administrator through `pkexec`. The AppImage
replaces itself, so its folder must be one you can write to. So does the Mac app, which asks for an
administrator where it has to; it must have been moved into Applications first. A portable copy does
not update itself. Installing the new version by hand over the old one always works.

## The data folder

| System | Folder |
|---|---|
| Linux | `~/.local/share/app.unmuze.local`, or in `$XDG_DATA_HOME` where that is set |
| Windows | `%APPDATA%\app.unmuze.local` |
| macOS | `~/Library/Application Support/app.unmuze.local` |

| In it | |
|---|---|
| `settings.json` | the settings |
| `history.json` | the library |
| `queue.json` | downloads that did not finish, only while Unmuze is closed |
| `tools/` | yt-dlp and FFmpeg, if Unmuze fetched them |
| `update/` | a new version while it is installed, emptied at the next start |
| `in-use` | empty; it keeps a second Unmuze out |
| `prefs.json` | where the window stood; on Linux in `~/.config/app.unmuze.local` |

With **Keep a library of what was saved** off there is no `queue.json`, and nothing new comes into
`history.json`. A file that cannot be read is kept beside the new one as `<name>.invalid-<number>.bak`.
With Unmuze closed you can delete the whole folder to start fresh.

## Report a problem

Open an [issue](https://github.com/yappologistic/Unmuze/issues) with your system, the version from
the Help page, the site and the message you saw. Leave private links out.
Security problems go [another way](../SECURITY.md).
