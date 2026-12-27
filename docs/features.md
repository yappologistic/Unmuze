# Features and limits

## Links

| Site | Works | Does not |
|---|---|---|
| YouTube | videos and public playlists | mixes, Watch later, Liked videos |
| SoundCloud | tracks and public sets, audio only | |
| TikTok | single videos | profiles, playlists |
| Instagram | posts, reels and TV | profiles, stories, hashtags, searches |
| Twitter/X | single posts with media | profiles, lists, searches, timelines |
| Pinterest | video pins, also as `pin.it` links | boards, profiles, searches |
| Spotify and others | | nothing |

A YouTube link with both a video and a playlist in it opens the playlist, with only that video chosen.
Of a mix, Watch later or Liked videos it opens the video alone. A playlist is read up to its 5000th
item. A live stream can be saved once it has ended and its recording is public.

Everything has to be public. Unmuze has no sign-in, does not read cookies from your browser and does
not get around DRM, paywalls, age checks, region locks or private links. That is on purpose and will
stay so.

## Formats

| Audio | |
|---|---|
| Best, MP3 | MP3 in the highest quality |
| Balanced, M4A | smaller, plays nearly everywhere |
| Opus | the smallest for the same sound |
| WAV | uncompressed, large |

| Video | |
|---|---|
| Best, MP4 best | MP4 in the best quality there is |
| MP4 1080p | MP4 of at most that size, or the next larger one where there is no other |
| Balanced, MP4 720p | the same with 720p |

After a link was looked up, **More options** has the exact formats of the source, with resolution,
codecs and size. One of them replaces what the quality would take: sound is still converted to the
kind of file you chose, and a picture without sound gets the best sound there is. A playlist has no such
list, since each item offers different formats.

## Extras

- **Title, creator and picture** are written into the file where the format can hold them.
- **Chapters** can become files of their own beside the whole one, if the source has any.
- **Subtitles** are saved as an SRT file beside a video, in the language you choose, if the source has
  any. That includes those a site makes by itself.
- **File names** are yours to change before a single download starts. No file is ever overwritten: a
  name that is taken gets a number.

## The queue

One to three downloads run at once, single items and playlist items alike. The page shows what runs
now, how far it is and how long it will take, then what waits and what is finished. Each download can
be stopped and tried again. The line at the foot of the window says on every page how far everything
is; press it to get to the queue.

What is not finished when Unmuze closes starts again, from its beginning, when Unmuze is opened the
next time. After a crash or a power cut too, but for what changed in the last five seconds or so. In the
first five seconds after a start that is the whole queue. What failed because the site could not be
reached or the disk was full comes back as well.

While yt-dlp or FFmpeg is missing, or the folder is on a disk that is not there, downloads wait and
go on by themselves later. Each says what it waits for.

A site can send less than it said. Unmuze then asks once more, and if that is no better, it saves
what there is and says so.

With **Keep a library of what was saved** off, no link is written down, so the queue is not
kept either.

## The library

The last 100 downloads, on this computer only, as a list or as tiles. Search them, filter them, open
them, show them in their folder or get them again. Removing a record leaves the file alone. It can be
turned off in the [settings](settings.md); what was in it before stays until you clear it.

## Keys

`Ctrl` is Command on a Mac.

| Key | |
|---|---|
| Ctrl+V | look up the copied link, on any page |
| Ctrl+K | paste a link, or search pages, commands and saved files |
| Ctrl+L | go to the link field |
| Ctrl+F | search the library |
| Ctrl+1 to Ctrl+5 | open a page |
| Ctrl+, | open Settings |
| Ctrl+B | fold or unfold the sidebar |
| Ctrl+A | in a playlist: choose all items |
| Shift+Click | in a playlist: choose all between two items |
| Arrows, Return, Delete | in the library: choose a record, open it, remove it |
| Tab | go to the next control |
| Esc | close what is open |
