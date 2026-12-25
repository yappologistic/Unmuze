# Security

Please report a problem through
[private vulnerability reporting](https://github.com/yappologistic/Unmuze/security/advisories/new),
not in a public issue. Only the newest release gets fixes.

## What Unmuze has to withstand

Links, answers from servers, the output of yt-dlp, file names and saved files are all untrusted.
Worth a report is anything that makes Unmuze

- write or delete a file outside the folders it was given
- run a program or pass an option that a link, a title or a saved file chose
- install a tool or an update that is not the expected one
- send anything about you, or a link, to somebody who has no business with it

## What it does about that

- The core, which handles all of this, declares its rights, and the compiler refuses anything beyond
  them. The network is not among them.
- Only links of known sites in known shapes are accepted, by the core and not just by the window.
- Programs get their arguments as a list, never through a shell, and a link can never pass as an
  option. yt-dlp ignores configuration files and reads no cookies.
- yt-dlp and FFmpeg come from fixed addresses with fixed checksums. Updates must carry a valid
  signature.
- The window speaks HTTPS only and stops at a size limit.
- Names from the network are cleaned before they become file names, and no file is overwritten.
- Nothing secret is ever stored, because Unmuze never asks for anything secret.
