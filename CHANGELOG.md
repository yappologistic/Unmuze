# Changelog

What changed for the people who use Unmuze. The newest version comes first.

## 0.6.1

- The dialog that chooses a folder for your downloads opens. In 0.6.0 there was only a message that
  the system did not open it.
- A part of a stream that could not be loaded no longer leaves a gap without a word. It is loaded
  again, and if the source itself lacks the part, the row says it. Only a part that a site sends
  damaged, as if it were whole, goes unnoticed.
- Unmuze goes on with the queue when it is opened again. Before, closing it lost what still ran or
  waited, without a word. After a crash or a power cut it comes back too, but for the last seconds.
  With the library turned off, nothing of the queue is kept.
- Downloads wait, and say so, while their folder or a tool is missing, and go on by themselves.
- A file that is shorter than the site said is asked for once more, and never just called saved.
- Ready sooner: Unmuze's own tools are known a few hundredths of a second after the start instead of
  after some seconds, a download begins with what the look-up already found, and streams load four
  pieces at once.
- The app and its packages are smaller, by about a sixth on Linux.
- Stopped look-ups and downloads leave nothing behind. Each one left up to 90 MB in the temporary
  folder.
- When the connection is lost, the row says that it waits for it. A full disk, a refused proxy and a
  missing part are called by their names.
- Where a network offers IPv6 that leads nowhere, tools, covers and updates no longer wait ten seconds
  for each connection.
- 720p and the other presets work where the source does not tell its height.
- A picture or subtitles that could not be fetched no longer cost the whole download.
- One window for each data folder. A second start brings the first one to the front, or says that the
  folder is taken when that one hangs. Before, two windows wrote over each other's settings and
  library.
- In a narrow window a playlist shows its items first, and format and folder fold away.
- **Cancel all** asks first. After a reset, the menu of the settings has the way back until you change
  something else.
- **Up next** shows first what starts first, not a playlist upside down.
- A link pasted while another one is in the field takes its place.
- An Opus file can be split by chapters, which always failed when it was to have a picture.
- Figures stand still while they count, and nothing long is cut off beside them.
- The keyboard is never lost when a page, a menu or a question closes, and Return in the search takes
  the row that is marked.
- A new version that is found at the start is told of, and only a newer version can be installed.

## 0.6.0

Unmuze is written anew: a native app instead of a web page in a window.

- A new icon: a U of dark glass with coloured light in it.
- New design, light and dark: the page is one quiet sheet, with the pages at its side. The side folds
  to its signs, and in a small window the pages move to a bar of glass at the foot.
- The title bar is Unmuze's own. Its field, or Ctrl+K, finds pages, actions and saved files, and
  takes a link.
- A page for the queue, for single items and playlists alike, with what runs now at the top. A line
  at the foot of the window says on every page how far the downloads are.
- The library shows its records as a list or as tiles. Arrow keys, Return and Delete work in it.
- Subtitles for video from every site, not only YouTube.
- Many more settings: accent colour, contrast, size, spacing, motion, glass, where the pages stand,
  file names and what is written into a file. Each part can be reset by itself.
- At the first start Unmuze offers to fetch yt-dlp and FFmpeg.
- The signature of an update now covers its version, so nobody can offer an old one as new.
- Your settings, your library and the tools you already downloaded are taken over from 0.5.
- yt-dlp is 2026.12.12. The one you have from 0.5 goes on working, and one press on **Update**
  replaces it.
- An update from 0.5 works from inside the app, as before.
- The portable version for Windows is a ZIP file now. Unpack the whole folder and start
  `unmuze.exe`; it needs the files beside it.
- macOS 14.4 or newer is required.

## 0.5.3

- Single public posts from Instagram, X and Pinterest.
- Clearer messages when a link needs an account, is protected or has nothing to download.

## 0.5.2

- Editing a link clears what was found for the old one.
- Playlist items that wait can be removed.
- Damaged settings or library files are backed up and reported instead of silently replaced.
- Better labels and contrast for screen readers and the light theme.

## 0.5.1

- History became the library, with search, filters, pictures and missing files marked.
- Own defaults for YouTube, SoundCloud and TikTok.
- A folder for each playlist.
- Open a finished download, or show it in its folder.

## 0.5.0

- New layout with a sidebar.
- FFmpeg is found on Windows again.

## 0.4.0

- Choose one exact source format after a link was checked.
- Late progress messages no longer change a finished download.
