# Development

## What you need

- **Rust**, through [rustup](https://rustup.rs). `rust-toolchain.toml` picks the version.
- **Blood 0.0.22**, from its
  [installer](https://github.com/anomalyco/blood/tree/v0.0.22/tools/install).
- **A C compiler with Clang 16 or newer**, which Blood uses to link:

| System | |
|---|---|
| Debian 12 | `apt install clang-16 lld-16`, with `/usr/lib/llvm-16/bin` on the `PATH` |
| Ubuntu 24.04 | `apt install clang` |
| Fedora | `dnf install clang` |
| macOS | `xcode-select --install`, on Apple silicon |
| Windows | Visual Studio Build Tools with C++, and LLVM with `clang` and `lld-link` on the `PATH` |

## Everyday

```sh
cargo xtask run          # build both programs and start the app
cargo xtask check        # what a change must pass: `lint`, then `test`
cargo xtask core         # only the core, put beside the app in target/debug
cargo xtask              # all tasks
```

The app looks for the core beside itself, so `cargo run` alone works once `cargo xtask core` has run.
Set `XDG_DATA_HOME` on Linux, or `APPDATA` on Windows, to another folder to keep your real settings out
of it. Without that, and with an installed Unmuze open, only that one comes to the front.

In `core/`, Blood's own commands work as usual: `blood check`, `blood lint`, `blood test`. Some of the
core's tests start the built program with a stand-in for yt-dlp and FFmpeg; `cargo xtask test` builds
both first.

## Look at it

The app can draw any of its states into a file, with made-up content and without a display:

```sh
cargo run -p unmuze --features snap -- --list-scenes
cargo run -p unmuze --features snap -- --snap out.png --scene settings --theme dark --scale 2
```

`unmuze --self-test` is the other half: the real app with the real core, once through every page.

## Packages

`cargo xtask package` builds the packages for the system it runs on into `target/dist`. On Linux it
needs `dpkg-deb`, `rpmbuild`, `mksquashfs`, `objdump`, `curl` and `python3`. On Windows it only builds
the two programs. The setup, the MSI and the ZIP are put together from them on Linux, with
`makensis`, `wixl`, `msibuild` and `zip`:

```sh
cargo xtask package windows-installers <folder with both programs>
```

`packaging/<system>/test` installs the finished packages, over older versions on Linux and Windows,
and starts the app.
[Releasing](releasing.md) has the rest.

## Dependencies

Each one needs a reason, and only the features that are used. Versions live in the root `Cargo.toml`.
Rune and Rusty Glass are pinned to a commit. Rusty Glass names the same Rune commit, so the two move
together. Rune has its own manifest, `crates/rune/Cargo.toml`, with the list of its parts that the app
uses. A part that is missing there often still compiles and then does nothing, so try what needs it.
Rune's own debug checks need its developer tools, so those are in a debug build and in no package.

After a change, `cargo xtask notices` writes `THIRD_PARTY_NOTICES.md` again.

yt-dlp and FFmpeg are pinned in `core/tool_rules.blood`, with a size and a SHA-256 for each system.
