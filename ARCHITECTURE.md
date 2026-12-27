# Architecture

Unmuze is two programs that talk over a pipe.

```mermaid
flowchart LR
  person([You]) --> window
  subgraph window["unmuze: the window, in Rust"]
    pages[pages and widgets] --- bridge
    host["host: network, signatures, system"] --- bridge
  end
  bridge -- "messages, one JSON line each" --> core
  core -- "events, one JSON line each" --> bridge
  subgraph core["unmuze-core, in Blood"]
    engine --- jobs
  end
  jobs --> tools[yt-dlp, FFmpeg]
  jobs --> files[(settings, library, downloads)]
```

**The core decides, the window shows.** Which links are fine, what a file is called, what an error
says, what runs next: all of it is the core's. The window draws what it was told last and sends back
what a person did. So the rules can be tested without a window, and the window without a network.

**The core has no network.** `core/package.blood` lists what the program may use, and the compiler
refuses the rest. When the core needs a tool, the list of releases, or the target of a short link, it
asks the window. The window fetches exactly that over HTTPS; the core or the signature check says
whether what came is what was wanted. By itself the window only fetches the covers it shows.

yt-dlp does reach the network, since that is its work. It is a program of its own, started by the core
with a fixed set of arguments.

## The map

| Folder | What it is |
|---|---|
| `core/` | the core |
| `core/fixtures/` | one line for every message and event; the tests of both sides read them |
| `core/fake/` | a stand-in for yt-dlp and FFmpeg, for tests |
| `crates/unmuze/` | the window: pages, widgets, theme, keys |
| `crates/unmuze-link/` | the protocol's types, and the core as a child process |
| `crates/unmuze-host/` | what only the window may do: HTTPS, signatures, updates, the system |
| `crates/rune/` | the list of what the app uses of Rune, the framework under the window |
| `xtask/` | the repository's own tasks: checks, packages, releases |
| `packaging/` | what the packages are made from, and tests that install them |

## The protocol

`crates/unmuze-link/src/protocol.rs` is where the messages are described; `core/protocol.blood` has the
same types in the same order, and `core/wire.blood` reads the messages. The window opens with `Hello`,
which says where the folders are and how this copy was installed. The core answers `Ready` and then
sends each section of its state, whole, whenever it changed: `Draft` (the link and how to save it),
`Queue`, `Library`, `Settings`, `Tools` and `Update`. Only the steps of a running download travel
alone, as `Progress`, and what a person should hear of once, as `Notice`.

`Host` goes both ways. The core asks the window for something with a number, and the answer carries
that number.

A line that is not in the protocol is skipped and noted, never guessed at.

## Inside the core

`engine.blood` holds all state in one place. A message or the end of a job goes in, a list of effects
comes out: say this, run that, stop this one. The engine neither waits nor touches the system, so its
tests need neither time nor files.

`main.blood` does what the engine wants. One thread reads input, one runs the engine, and six work:
one for files, one for looking up links, three for downloads and one for tools. Work is stopped by a
flag that each job looks at many times a second; the program it runs is ended with everything it
started.

A download of one item starts from what its look-up found, so the site is asked once. When that has
expired, it starts from the link. Each program gets a folder of its own for temporary files, which
only this person can read and which goes with it. What the look-up found lies in there.

Rules without side effects are in files of their own: `links`, `draft`, `media`, `formats`, `quality`,
`names`, `words`, `ytdlp`, `settings`, `history`, `queue_rules`, `tool_rules` and `update_rules`, each
with its tests beside it. `queue`, `tools`, `update` and `host` are parts of the engine; `disk` and
`process` are what the jobs use.

## Inside the window

`app.rs` has the state: the last section of each kind from the core, and what is only the window's,
such as the open page. `bridge.rs` puts events from the core's reader thread into an inbox and wakes the
window. Rune then builds the page again from the state and paints what differs. Progress skips that
step and goes straight to the bars, since it comes many times a second.

The window is a grey desk with one sheet on it, and each page is written on that sheet. The places, the
menus and the dialogs are opaque and follow Material 3. Only what floats over something that scrolls is
glass from Rusty Glass: the bar that holds the places in a small window. The colours are made in
`theme.rs`: greys, and an accent for what is on, how far something is and what the keyboard is at. A
person can choose more colour in the settings.

If the core dies, the window says so, shows its last words and offers to start it again.

There is one window for each data folder: a second start brings the first window to the front. When
the window closes it hides at once, and ends when its core has written everything. No core starts
without the lock on the file `in-use` in that folder. When the first window hangs, the second one says
that the folder is taken, and can try again.

## Files

The core keeps everything in one folder, whose place and content
[depend on the system](docs/troubleshooting.md#the-data-folder). The window keeps one small file by
itself, with the place and size it had.

Files are written beside the old one and then moved over it, so a crash leaves one or the other, never
half of both. A damaged file is set aside, and a missing or strange value gets its default.
`queue.json`, the downloads that did not finish, is written five seconds after they change and on the
way out. The next run removes it before it starts the first of them, so that one that brings the core
down does it once. Without a library it is not written, and nothing is added to
`history.json`.

Downloads are made in a hidden folder inside the target folder and moved out when they are complete. A
name that is taken gets a number.

## Updates

The core reads `latest.json` and picks the file for this copy. How a copy was installed is known from
`install-kind`, a file with one word that the Linux packages, the setup and the MSI put beside the
programs. A Mac app is known by its folder. Any other copy never updates itself. The window downloads the file, checks its signature, and hands it to the system's
installer or puts it in place.

## Sizes that are bounded

Whatever comes from outside or adds up has a limit in the code beside it: the length of a line, a link
and a name, the number of formats, records and finished downloads, the pictures in memory, and the time
that a program may take.
