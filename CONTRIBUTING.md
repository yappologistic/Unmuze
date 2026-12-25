# Contributing

Bug reports and small fixes are welcome. For anything larger, open an issue first, so that nobody
works for nothing. [Development](docs/development.md) has the setup, and
[ARCHITECTURE.md](ARCHITECTURE.md) the map.

## What will not be merged

- Anything that gets around DRM, paywalls, sign-ins, region locks or other protection
- Accounts, analytics, or a server of our own
- Network access for the core

## A good change

- does one thing, and says why in the commit message
- passes `cargo xtask check`
- has a test that fails without it
- puts rules and words into the core, and only drawing into the window
- shows no control that does nothing, and leaves no unfinished note behind
- comes with a picture before and after, if it changes how something looks

Text in the app, the code and the docs is plain and short.

Security problems do not belong in a public issue. See [SECURITY.md](SECURITY.md).
