# Sample emotes

Drawings of our own that Settings' pictures of a room's chat show, before
the emoji, where real emotes are not to be had (`ddi_chat::picture`).
Drop files here and run `cargo run -p xtask -- gen-emotes` (every build
runs it); no code changes.

- A file is an emote; its name without the extension is its word, as
  typed in a chat: 1 to 32 letters, digits or `_` (`ddiWave.png` is
  `ddiWave`). At most 24 are read, by name.
- PNG, APNG, GIF, WebP (still or animated) or JPEG; up to 2 MiB and
  1024 pixels a side. Drawn 64 pixels tall, as wide as the drawing's
  proportion allows up to four times its height (a wide emote). Animated
  ones keep up to the frames `ddi_chat::anim` allows; draw them square,
  about 112 pixels for a sharp picture at twice the size.
- Record each in `PROVENANCE.toml` (copy `PROVENANCE.template.toml`)
  with its licence, and give `REUSE.toml` and `credits/THIRD_PARTY.toml`
  their lines where it is not our own MIT work.
