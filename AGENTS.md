# Working on Dito Dito Infinito

Orientation for coding agents (and humans) on this repository.

## What this is

A dance rhythm game that plays StepMania simfiles; in genre terms a 4K VSRG
(four-key vertical scrolling rhythm game), which is the vocabulary to use when
researching comparable games or writing public copy. Written in Rust and shipped
as a static web app (wasm via Trunk, deployed to GitHub Pages) and as a
desktop app (`cargo run`), the same game: what a play does is shared code
both shells run.

Public copy (page title, descriptions, README lead, landing-page entry) says
"dance rhythm game"; the descriptions and the README's lead also say the
multiplayer battle mode in plain words (everyone plays the same song at
once and sends attacks until one player is left), naming no other game
for it and claiming nothing more. Other games may be named to explain supported file
formats, layouts, rulesets or accurate gameplay comparisons (StepMania
simfiles, Pump It Up-style five-panel charts, the DDR A ruleset); do not
imply official affiliation, bundled commercial song catalogs or exact
emulation. Keep the title focused on this game's own name and genre.
Rust and the browser are implementation details, not advertised features.

## The private documents

The maintainers keep the plans, research notes and the full orientation
for this code in a private repository. Where it is checked out as
`ddi-internal-docs` beside the main checkout of this repository (from a
Git worktree: beside the checkout that owns it, found with `git rev-parse
--path-format=absolute --git-common-dir`), read its `AGENTS.md` before
changing anything, and resolve "plan `name`", "research note `name`" and
"the main plan" in comments there. Without it, the comments' plan names
are labels only.

## Layout

- `crates/app/` the game (`ddi`, the workspace's default member): the web
  shell (`crates/web/`) on wasm, the desktop shell (`crates/desktop/`)
  everywhere else.
- `crates/chart/` the chart model and importers, 48 ticks per beat, exact
  StepMania timing semantics, and the `.ssc`/`.sm` writer. Pure.
- `crates/engine/` deterministic gameplay: clock, judge, rulesets, scoring,
  gauges, scroll, calibration maths, CPU opponents. No I/O.
- `crates/session/` one play session for both shells; `crates/shell/` what
  both shells do between the settings and `render`; `crates/render/` the
  wgpu scene and the 2D pass the menus are drawn by. No platform code.
- `crates/ui/` the UI core, the theme's screens and the state they read;
  `crates/theme/` our theme, `Infinito`; `crates/actor/` StepMania's actor
  model; `crates/l10n/` the UI's languages (Fluent messages in `locales/`).
- `crates/library/` song library logic shared by the app and xtask;
  `crates/noteskin/` StepMania noteskins; `crates/lua/` StepMania's Lua for
  skins, sandboxed; `crates/platform/` traits and plain data the shells
  implement, and audio decoding; `crates/log/` the game's logging (the
  deterministic crates never log).
- `crates/room/` the multiplayer room, match and stage model;
  `crates/battle-plan/` a multiplayer stage's battle plan from its chart;
  `crates/chat/` a room host's Twitch chat behind the play.
- `crates/msd/` MSD, Etterna's chart difficulty calculator; `crates/rating/`
  the game's own estimate of a chart's difficulty.
- `crates/dance-mat/`, `crates/character/`, `crates/hand-plan/` and
  `crates/hand-pose/` the dancing hand.
- `crates/opus-worker/`, `crates/svg-worker/`, `crates/msd-worker/` the
  web's workers (the Ogg Opus fallback, skins' SVG images, chart ratings);
  `crates/share-protocol/`, `crates/source-protocol/` wire contracts;
  `crates/source-host/` the
  desktop's host for song source plugins; `crates/source-sdk/` the kit
  for writing one, and `crates/source-test-plugins/` the synthetic ones
  the host's tests run (neither packaged); `crates/voice-director/` the
  announcer director's core, `crates/director-study/` its scenarios and
  their golden traces (tests only); `crates/icon/` the brand icon's
  compositor.
- `crates/achievements/` the achievements' goals, who may earn them and
  progress toward them, pure (`crates/ui/src/state/achievements.rs` asks
  as a Freeplay play ends and as a Battle stage's result is confirmed,
  and keeps what was awarded; nothing shows it);
  `crates/services-abi/` the versioned C table between the game and a
  platform services adapter, `crates/services-host/` the desktop's host
  that loads one from the package's folder alone (not linked into the
  game yet), and `crates/services-fake-adapter/` the fake adapter its
  tests load (never packaged).
- `xtask/` generators and build steps; `tools/` some bundled assets'
  recipes and build tools, `tools/package/` the desktop's packaging; `video/` the software
  video decoder (FFmpeg, never linked into the game). The Dancing☆Onigiri
  URL importer is no longer here: it is the song source plugin `danoni`,
  built from a repository of its own against this checkout beside it.
- `assets/` bundled songs, noteskins, fonts, announcers and emotes, each
  with its `PROVENANCE.toml`; `credits/` the credits and their records;
  `site/` the web page; `docs/` the README's pictures and
  `docs/announcer-lines.md`, for people who make announcer packs.

## Commands

- `cargo build` builds the game. The songs the game's former built-in
  URL importer kept (the data folder's `danoni/`) are left as they are
  and listed by the plugin `danoni`, which the game gives that store.
- `cargo run` opens the desktop app on our theme's silent start menu
  (`--profile desktop` for smooth frames: `release` is the wasm bundle's,
  tuned for size and aborting on panics). **Agents' runs of the app set
  `DDI_HOME=$PWD/target/scratch/<name>/home`** (never the maintainer's
  folders), use `--volume 0.005` or `--silent`, and run under
  `target/scratch/wd.sh`; prefer offscreen tests: a window takes the
  Mac's focus. Two runs that open the window cannot share a home: the
  second ends with status 3 and a line on stderr, so runs at the same
  time take a home each.
- `just dev` dev server (auto-reloads on every rebuild; unsuitable for long
  runtime tests). `just dev 0.0.0.0` serves the local network, but a LAN
  address over HTTP is not a secure context (no gamepads, no WebGPU); from
  another machine, tunnel instead (`ssh -N -L 8080:127.0.0.1:8080 <host>`,
  then open `http://localhost:8080`).
- `just build` release build with the production public URL; `just check`
  native checks, wasm check, SEO regen, REUSE lint; `just test` native
  tests (the web shell has only its routes': verify the web in a browser);
  `just package` packages for this system into `target/dist/`;
  `just l10n-check` checks every language has every English message.
- `cargo run -p xtask -- gen-songs` / `gen-noteskins` / `gen-announcers` /
  `gen-emotes` / `gen-credits` regenerate the bundled content's indexes and
  the credits (Trunk runs them before every build; CI checks the credits
  are fresh).
- Runtime checks: `.claude/skills/verify/SKILL.md` has the full recipe for
  driving the web build in headless browsers. Start media from user
  gestures synchronously: create the `AudioContext` and call `play()`
  inside the click or key handler, with no `await` (storage read, fetch)
  in between. Safari refuses once the gesture is over, and the headless
  runs (launched with an autoplay override) cannot catch it.

## Timing model (do not break)

- The audio clock is authoritative. Inputs carry browser timestamps and are
  judged against heard time: context time minus total output latency minus
  the user's audio offset. The visual offset moves only what is drawn.
- `getOutputTimestamp` already includes the latency in Chrome (Firefox's has
  it in both of its times, where it cancels and is never taken off: a known
  fault); the web backend adds it back so the engine subtracts it exactly
  once.
- Offsets are stored per device profile (audio path fingerprint from sample
  rate and latencies; display fingerprint from screen size and scale, with the
  refresh rate deliberately excluded because variable-rate panels change it).
- Calibration converges on the real gameplay path with a non-periodic chart;
  the measurable range is ±250 ms by design. Changing the chart pattern or the
  window must keep every gap wider than twice the window.
- MP3s are heard where StepMania 5.1's reader has them (no delay trimmed, an
  `Info` tag frame played as silence; main plan decision 46): the web moves
  each browser's decode to one of the lags the first frame allows, the one
  a wasm decode of the song's start agrees on, else the one measured for
  that browser (`ddi_platform::mp3::align`; `window.__DDI_MP3` says which
  and by how much), kept as the buffer's lead; desktop decodes that way.
  The shift is the song's audio start, never an offset. A
  Dancing☆Onigiri work's music goes where Chrome's decode has it
  instead (danoniplus plays the browser's own decode, and works are
  synced in Chrome): the lead less Chrome's expected lag
  (`mp3::Target::Chromium`, `ddi_session::music_target`).

## Licensing and attribution

- Code is MIT. Every file is covered by `REUSE.toml`; `just check` runs
  `reuse lint`. Full licence texts live in `LICENSES/`.
- Bundled songs: only works whose music, charts and graphics each carry an
  explicit free licence in the upstream files (CC BY, or CC BY-SA as a second
  tier). Never NC, ND, undeclared, or licensed only on a web page.
- Bundled noteskins: art under CC BY, CC BY-SA, Apache-2.0, the Unlicense
  or CC0, declared in the upstream files; code we may not take (Lua derived
  from unlicensed skins) is replaced by our own and listed as a
  modification.
- Bundled announcers: our own alone (no other pack, ever), made by
  `tools/announcer-design/kokoro.py` with Kokoro-82M and released as CC0;
  a voice that learned from CC BY recordings is credited from its
  `PROVENANCE.toml`'s `[[trained_on]]`, which kokoro.py writes.
- Bundled fonts: OFL-1.1 (as the HUD's and the theme's Iosevka subsets
  and the credits' Dosis cut, `assets/fonts/`; menus load files, while
  play embeds ExtraBold judgments and SemiBold numbers) or
  the licences above, declared upstream; subsetting is a modification.
- A brand's mark (Twitch's Glitch beside Settings' Twitch access,
  `assets/ui/twitch-glitch.svg`, round TL): only on the maintainer's
  decision, only as its owner's own guidelines allow, read first; its
  owner's own file, never altered in what it draws (a change our SVG
  reader needs recorded with its command and checked pixel for pixel),
  never faded, recolored or struck with a card's state; never filed under
  a free licence: a licence reference of its own
  (`LicenseRef-Twitch-Brand`, its text in `LICENSES/` saying whose mark it
  is, under which guidelines, and that the game's licence does not cover
  it) and the owner's trademark line in the credits. Not in marketing
  material (the README, screenshots, store pages) unless its guidelines
  allow that too.
- Each song or skin directory keeps the upstream files byte-identical plus
  `PROVENANCE.toml` (source URL, pinned commit, retrieval date, licences per
  part, exclusions, modifications; a part's `url` is its licence's own
  page, and `declared` the page where its source declares that licence,
  as OutFox Serenity's guidelines do for its charts; `xtask gen-credits`
  refuses a key it does not know). In that file, `excluded` and
  `modifications` must sit above the `[source]`/`[[licenses]]` tables: TOML
  attaches keys after a table header to that table, and the generator rejects
  unknown keys there.
- Any modification of an asset (resizing, cropping, transcoding) is recorded
  as a modification with the exact command.
- Code or data copied from another project (StepMania's noteskin metrics,
  danoniplus's key tables) keeps its upstream form where possible, gets a
  `REUSE.toml` annotation and a `credits/THIRD_PARTY.toml` entry (the credits ship
  its notice; `commit` a Git commit, `version` anything else, `platforms`
  the builds it is in where not both; `kind`, `group`, `project` and a
  mark's `trademark` for the Credits screen's roll,
  plan `credits`, 4.4). The people the roll names under "Made
  by", and the spellings that are one person, are `credits/people.toml`;
  "Special thanks", the maintainer's words alone, `credits/thanks.toml`;
  the tools whose output ships and the coding assistants
  `credits/tools.toml`. Copy only from permissive sources: never from ITGmania
  (GPLv3 since 2024-09-20; StepMania 5.1 has the same older files under its
  MIT-style licence). Reading GPL code to learn behaviour is fine;
  transcribing it is not.

Third-party Rust dependencies keep their own licences (e.g. Symphonia is
MPL-2.0, file-level copyleft, fine to link from MIT code). Only bundled
assets and copied code are tracked in `REUSE.toml`. Their notices ship
with the game: `gen-credits` lists every crate in the web build (the app
and its Opus and SVG workers) and in the desktop binary (`cargo tree`, normal
dependencies without proc macros, Linux, macOS and Windows together) with
its licence texts from the crate's files, deduplicated, into
`credits/THIRD_PARTY_RUST.md` and the Credits' libraries' pop-up
(`xtask/src/rust_credits.rs`), and Rust's standard library with the
notices the installed toolchain ships (`share/doc/rust/`, read by
`xtask/src/credits/roll.rs`, no network); a licence outside its allowlist (MIT,
Apache-2.0, BSD, ISC, Zlib, 0BSD, Unicode, MPL-2.0, CC0, Unlicense,
BSL-1.0, the LLVM exception) fails the generator, so check a new
dependency's licence before adding it.

## Conventions

- Use American English in first-party identifiers, comments, UI text and
  documentation (`color`, for example). Preserve copied upstream text and
  names required by external APIs or file formats.
- Logical file paths use `ddi_library::path::{RelPath, RelPathBuf}`; convert to OS paths only with `to_path(base)`, never by joining their text onto a `PathBuf`.
- Commit messages: imperative summary line, body explaining why.
- The full orientation and the plans are kept current in the private
  repository by the maintainers.
- UI text avoids jargon from specific games except where naming a ruleset
  or a layout by StepMania's own name for its game ("Pump single", from
  StepMania's `pump` game, plan `pump`). At the Basic level it
  uses no term of the genre's community or of other games (X-mod,
  Sudden+, MSD, jacks, Boos, offset) and no technical number; such terms
  are the Advanced level's: on a row shown at Advanced only, or as a
  message's `.advanced` wording (`locales/README.md`, "Two wordings").
- UI text is a message (plan `localization`, `locales/README.md`):
  write it in `locales/en/<area>.ftl` with a comment for the translator
  (where it shows, its room, each variable declared `$name (Number|String)`)
  and in every other language listed in `locales/languages.toml` in the
  same commit; use it as `ddi_l10n::msg::<area>::<name>(…)`. A new
  character (a kanji) the language's faces lack fails `just l10n-check`:
  run `cargo run -p xtask -- l10n fonts` and commit the cuts with the
  message. What is not ours to translate is `UiText::data`. Whole sentences only, data where
  nothing agrees with it, capitals written in the message. A translation
  an agent writes is a draft: it stays unverified until a review is
  recorded, and an agent never records a `human` review (an `agent` one
  only in a review pass asked for). Japanese: `locales/ja/GLOSSARY.md`.
  `crates/ui/src/screens/l10n_tests.rs` walks the screens in `qps-ploc`
  and fails on text written in code (a new screen or dialog joins its
  walk); `just l10n-check` on a language missing a message. The areas
  and the rules for a screen's text: `locales/README.md`, "Writing a
  screen's text". What the library, the importers, the session and the
  shells report reaches the screens as values worded there (an import's
  `ddi_library::report::Finding`, `screens::failures`, devices' facts),
  never as English sentences; a system's error goes through
  `screens::errors::error_text`. Logs and terminal output stay English.

## Standing rules

- DDI, our own ruleset, is the default (`Settings::ruleset`,
  `DEFAULT_RULESET`); `Settings::default()` plays DDI. A test about a
  StepMania preset's own behavior names `itg` in its settings.
- Stored settings naming ITG moved to DDI once (`Settings::rules_moved`);
  never move a ruleset again without such a mark.
- The multiplayer rooms play DDI alone: the match's Difficulty and Boos
  are match rules, never the player's own `Settings::ddi`, and never
  Practice.
- The room model's revision (`ROOM_MODEL_REVISION`, `crates/room/`): raise
  it whenever peers must agree on something new. The battle plans are
  pinned by digest over the bundled songs (`crates/battle-plan/`,
  `tests/digests.tsv`): a change that moves one raises the room model's
  revision.
- Real third-party packs on the maintainer's machine may be used for one-off
  local tests only: never copy them into the repository, fixtures or
  published artifacts.
