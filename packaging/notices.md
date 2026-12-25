# Third-party notices

Unmuze is under the [MIT licence](LICENSE). Its packages also hold the work of others. This page
names it and passes on the licences. `cargo xtask notices` writes it: the first part from
`packaging/notices.md`, the rest from the dependencies themselves.

yt-dlp and FFmpeg are not in any package. The app downloads them from their own projects when you
ask it to, and they keep their own licences: yt-dlp is under the
[Unlicense](https://github.com/yt-dlp/yt-dlp/blob/master/LICENSE), and
[FFmpeg](https://ffmpeg.org/legal.html) is under the LGPL or the GPL, depending on the build.

## Icons and the font

- The icons in `crates/unmuze/src/icons.rs` are from [Lucide](https://lucide.dev) 1.96, Copyright (c)
  2026 Lucide Icons and Contributors, under the ISC License, and some of them from Feather, under
  the MIT licence. The text is below.
- The typeface is [Google Sans Flex](https://github.com/googlefonts/googlesans-flex), Copyright 2015
  The Google Sans Flex Authors, under the SIL Open Font License 1.1. The text is below. The file in
  `crates/unmuze/assets/fonts` holds its Latin letters, signs and digits, the weights from 400 to
  700 and the optical sizes from 14 to 24.

## Fonts, pictures and code inside Rune

- The Inter typeface, Copyright 2020 The Inter Project Authors
  (<https://github.com/rsms/inter>), under the SIL Open Font License 1.1. The text is below.
- Mouse pointers from Chromium, Copyright 2015 The Chromium Authors, under a BSD licence with
  three clauses. The text is below.
- Bindings for Windows from [windows-rs](https://github.com/microsoft/windows-rs), Copyright (c)
  Microsoft Corporation, under the MIT licence.

## Colours inside Rusty Glass

Two files of Rusty Glass follow
[material-color-utilities](https://github.com/material-foundation/material-color-utilities),
Copyright 2021 to 2025 Google LLC, under the Apache License 2.0. They are written anew in Rust, with
other names and another structure. The text is below.

## The core

`unmuze-core` is compiled by [Blood](https://github.com/anomalyco/blood), Copyright (c) 2026 Anomaly,
and holds parts of its standard library, under the MIT licence. Those parts follow, among others:

- [Unicode](https://www.unicode.org/license.txt) character data, Copyright 1991 to 2026 Unicode,
  Inc., under the Unicode License V3. The text is below.
- [Żmij](https://github.com/vitaut/zmij), Copyright (c) 2025 Victor Zverovich, under the MIT licence
- [Dragonbox](https://github.com/jk-jeon/dragonbox), Copyright 2020 to 2025 Junekey Jeon, under the
  Apache License 2.0 with LLVM Exceptions

## The Windows packages

`vcruntime140.dll` is the Microsoft Visual C++ runtime, Copyright (c) Microsoft Corporation. It is
passed on unchanged under the
[terms for redistributable code](https://learn.microsoft.com/visualstudio/releases/2022/redistribution)
of Visual Studio.

## The AppImage

The AppImage starts with the
[type 2 runtime](https://github.com/AppImage/type2-runtime), Copyright (c) 2004 to 2024 Simon Peter
and contributors, under the MIT licence. It holds
[libfuse](https://github.com/libfuse/libfuse) under the LGPL 2.1,
[squashfuse](https://github.com/vasi/squashfuse) under a BSD licence with two clauses,
[Zstandard](https://github.com/facebook/zstd) under a BSD licence,
[musl](https://musl.libc.org) under the MIT licence and
[mimalloc](https://github.com/microsoft/mimalloc) under the MIT licence. Their sources are at those
addresses; `packaging/linux/appimage-runtime.sh` says which build this is.
