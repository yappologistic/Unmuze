# Releasing

1. Set the version in `Cargo.toml` and in `core/package.blood`.
2. Add `## <version>` to `CHANGELOG.md`, written for the people who use Unmuze. The app shows this text
   with the update, and it becomes the release page.
3. Add `<release version="..." date="...">` to `packaging/linux/metainfo.xml`.
4. Run `cargo xtask check`. It fails when one of these is missing, but does not know a wrong date.
5. Merge, and wait for CI on `main`.
6. Tag that commit `v<version>` and push the tag.

The [release workflow](../.github/workflows/release.yml) then builds on all systems, puts the packages
together, signs them, installs and starts each, and publishes when all of it worked. The deb goes over
0.5.3, the rpm over 0.6.0, the setup and the MSI over both. The AppImage and the Mac app are only
started, so try those updates by hand.

Started by hand from the Actions page it does the same without publishing: a rehearsal.

## The key

Installed apps accept an update only if it is signed with the key whose public half is in
`crates/unmuze-host/src/sign.rs`. The secret half is in two secrets of the repository:

- `TAURI_SIGNING_PRIVATE_KEY`, the key file in base64
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`

The names come from version 0.5, and so does the key. Without it, `cargo xtask release` says so and
leaves the packages unsigned, and a tag is not published. If the key is lost, no installed copy can
ever update again, so keep it somewhere else as well.

## What the updater relies on

Every copy since 0.5 fetches `latest.json` from the newest release. These must not change:

- the file names of the packages, and the keys in `latest.json`
- the ids: `Unmuze` as the NSIS name, the MSI upgrade code, the package name `unmuze`,
  `app.unmuze.local` for the Mac app and the data folder
- the switches that the updater of 0.5 passes to the setup and the MSI

Tests in `xtask/src/release.rs` hold the keys and the file names, and `packaging/<system>/test` tries
the ids and the switches on Linux and Windows.
