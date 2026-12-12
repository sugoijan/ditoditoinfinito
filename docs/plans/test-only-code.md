# What only tests use, in the builds players get (2026-12-12)

A survey and a proposal, nothing built (round TO). Every statement about
today was read in the code at `dev`'s commit `209a16891` (2026-12-12);
the web's sizes were measured on it the same day, the desktop's only
estimated (section 4).

## 1. The request

Until 2026-12-12 a `--screen` name desktop did not know opened the
developer screen. That is fixed: `--screen` now refuses a name it does
not know (`crates/desktop/src/args.rs`, `screen`). The maintainer's
words that day: "I think we shouldn't include that screen", and then "Oh, I do
think release builds could leave out the widgets screen, and possibly a
lot more stuff that's only used for tests, maybe it's worth doing that as
a clean up of its own."

Nothing is decided beyond that. This document lists what there is, what
leaving each part out would save and break, and proposes how. Section 9
asks what only the maintainer can answer.

"The builds players get" are two:

- the web bundle deployed to GitHub Pages: `trunk build --release` in
  `.github/workflows/deploy.yml`'s `build` job (profile `release`,
  `opt-level = "z"`, fat LTO, wasm-opt `-Oz` on the app);
- the desktop packages: `cargo build --locked -p ddi --profile desktop`
  with the default features (`video`, `danoni-importer`), in `just
  package` and `.github/workflows/release.yml` (profile `desktop`,
  `opt-level = 3`, fat LTO, inherited from `release`).

## 2. How code leaves a build today

Four ways are already in use.

- `#[cfg(test)]`: unit tests and the studies run as ignored tests. The
  studies are all in such modules: `ddi_session`'s `battle::study`,
  `combo_study`, `adaptive_study` (`crates/session/src/battle.rs`),
  `ddi_library`'s tidy study, zip fuzzing and encoding corpus
  (`announcer/tidy.rs`, `zip.rs`, `legacy.rs`), and the corpus tests
  under each crate's `tests/`. None of them ships.
- Dev-dependencies and a feature turned on by a crate's dependency on
  itself: desktop's `sim` (the pacing's simulated display,
  `crates/desktop/src/pacing/mod.rs`, `#[cfg(any(test, feature =
  "sim"))]`), which only `crates/desktop/Cargo.toml`'s
  `[dev-dependencies] ddi-desktop = { path = ".", features = ["sim"] }`
  turns on. This is the pattern section 7 proposes to extend.
- `cfg(debug_assertions)`: the web's `__DDI_TEST_PANIC()`
  (`crates/web/src/crash.rs`) and the UI's check that a screen said its
  contents moved (`crates/ui/src/ui.rs`). Both are out of every release
  build.
- The linker. Code that nothing in a shipped binary calls is dropped by
  the release profiles' fat LTO. The measurement confirms it:
  `ddi_ui::testing`, the headless harness (`pub mod testing`, not behind
  any `cfg`), has no function in the web's wasm (section 4.2). So a
  test-only function in a shared crate costs nothing as long as no entry
  point a player's build keeps reaches it.

Crates no shipped binary links at all: `xtask`, `ddi-source-sdk`,
`ddi-source-test-plugins`, the tools under `tools/`, and the desktop's
examples (`crates/desktop/examples/`: `screenshot`, `start_timeline`,
`chat_images`, the cost and reference examples).

What ships is therefore what an entry point a player's build keeps can
reach: a command-line flag, an environment variable, an address, a route
or a `window` global, and everything behind it.

## 3. The inventory

"Ships" says whether the code is in the build players get today.
"Reach" says whether a player could get there: "by accident" (a typo, a
stranger's link), "on purpose" (knowing the flag or address), or "no".

### 3.1 Desktop: screens and flags

All flags are read in `crates/desktop/src/lib.rs` (`run`) through
`crates/desktop/src/args.rs`.

| What | Where | Reached by | Used by | Ships | Reach |
|---|---|---|---|---|---|
| The developer screen (every UI primitive) | `crates/ui/src/dev.rs`, `Shell::named_with`'s last branch | `--dev`; before 2026-12-12 any unknown `--screen` name | the maintainer by hand; desktop's tests `offscreen.rs` and `widgets_offscreen.rs` build the screen themselves, not through the flag | yes | on purpose (by accident until 2026-12-12) |
| The widget screen (ten thousand songs, panels) | `crates/ui/src/dev_widgets.rs` (whose `FoldFn` type the real screens also use) | `--widgets` | the maintainer by hand; tests `widgets_offscreen.rs` and `banners.rs` build it themselves | yes | on purpose |
| The sample-data screens | `crates/ui/src/screens/sample.rs`, `shell::theme_ui_with` | `--sample`; and `--screen results`, `credits` and `calibration` without it (they are not in `LIBRARY_SCREENS`, so they open over sample data) | tests, the maintainer; `results` shows a made-up ITG play | yes | on purpose |
| `--seconds N` (quits, prints the run's snapshot) | `Shell::quit_after`, `args::REPORTS` | flag | agents' runs (AGENTS.md), the maintainer's scripts under `target/scratch/` | yes | on purpose |
| `--pacing-report`, `--pacing`, `--in-flight` | `crates/desktop/src/pacing/` | flags | measuring frame pacing (`docs/plans/desktop.md`, "Frame pacing") | yes | on purpose |
| `--fake-pad SCRIPT` | `pads.rs`, `input.rs` | flag | scripted controller tests | yes | on purpose |
| `--lose-device-after S` | `Shell::lose_device_after` | flag | the lost-device path checked by hand | yes | on purpose |
| `--load-ms N` | `play::host::Host::load_ms` | flag | the dancing hand's test under load, as AGENTS.md describes it | yes | on purpose |
| `--mp-bots` and its own flags | `crates/desktop/src/bots.rs` (3,374 lines) | flag | the maintainer's room testing, a DEVELOPMENT TOOL by its own words; needs an admin share token | yes | on purpose, and useless without the token |
| `--mp-dev-cpus N`, `--mp-dev-mines BEAT` | `room::develop`, `ddi_ui::state::room::Development` | flags | DEVELOPMENT ONLY by their comments | yes | on purpose |
| `--mp-attacks`, `--mp-dev-attacks` | `lib.rs` | flags | nothing now: the Attacks rule is On by default; kept so old commands work | yes | on purpose, harmless |
| `--mp-dev-chat FILE\|NAME\|live\|live:LOGIN\|global`, `--mp-dev-chat-socket`, `--mp-dev-chat-at`, `--mp-dev-chat-record`, `--mp-dev-chat-look` | `crates/desktop/src/chat.rs`, `ddi_session::chat`, `ddi_chat::script`, `ddi_chat::global` | flags | TESTING ONLY by their comments; the chat's tests and the maintainer's checks | yes | on purpose |
| `--video-check FILE` (with `--reference`, `--frames`, `--decoder`) | `lib.rs`'s `video_check`, `video.rs` (feature `video`) | flag | checking the decoders on a file (`docs/plans/native-video.md`); `video/check-windows.ps1` is a separate path | yes | on purpose |
| `--multiplayer on\|off` | `lib.rs` | flag | nothing: says it does nothing | yes | harmless |
| Environment: `DDI_HOLD`, `DDI_LOADER_AHEAD` | `boot.rs` | variable | `tests/opening.rs` and the opening's measurements | yes | on purpose |
| `DDI_WINDOW_PLAIN`, `DDI_WINDOW_LOG`, `DDI_WINDOW_RESTORE`, `DDI_WINDOW_EARLY`, `DDI_WINDOW_ZOOM` | `shell.rs`, `window_state.rs`, `window_state/restore.rs` | variable | the window's opening, checked by hand (TESTING ONLY in AGENTS.md) | yes | on purpose |
| `DDI_START_LOG` (the start as a timeline on stderr), `DDI_START_UNFOCUSED`, `DDI_START_LOG_SECONDS` | `start_log.rs` | variable | the opening's measurements (`docs/plans/desktop.md`, "The app's opening") | yes | on purpose |
| `DDI_SYSTEM_LANGUAGES`, `DDI_SYSTEM_REDUCED_MOTION` | `shell.rs` | variable | tests standing in for the system (TESTING in AGENTS.md) | yes | on purpose |
| `DDI_TOUCH_LOOK` | `play/host.rs` | variable | the touch controls' look study | yes | on purpose |
| `DDI_SKIN_DELAY_MS` | `play/skins.rs` | variable | the prompt's skin wait, tested | yes | on purpose |
| `DDI_PICTURE_EMOTES_AT`, `_DELAY_MS`, `_SIGNED_IN` | `chat/picture.rs` | variable | Settings' chat pictures' tests | yes | on purpose |
| `DDI_NO_GPU` | `gpu.rs` | variable | CI's desktop job; in a player's run it leaves the game without a GPU | yes | on purpose |
| `DDI_ASSETS` | `images.rs` | variable | running from somewhere other than the checkout or package | yes | on purpose |
| `DDI_VIDEO_DECODER`, `DDI_VIDEO_THREADS` | `video.rs`, `video/helper.rs` | variable | decoder comparisons, troubleshooting | yes | on purpose |
| Offscreen and headless entry points: `Shell::offscreen`, `offscreen_frame`, `offscreen_key`, `play::host::Host::headless`, `step_play`, the `seat` fields (TESTS AND TOOLS ONLY), `room::seed_for_tests`, `clock_for_tests`, the many `TESTS ONLY` seams (`boot::hold`, `history`, `fonts`, `video::deadlines::lift`, …) | `crates/desktop/src/` | only tests and examples call them | tests, `just screenshot` | dropped by the linker where nothing calls them; see 4.3 | no |

The `DDI_*` variables read only inside `#[cfg(test)]` modules
(`DDI_AUDIO_DEVICE_TESTS`, `DDI_VOICE_TAILS`, `DDI_FIELDS_TABLE`,
`DDI_COUNTDOWN_SHARES`, `DDI_PIN_TEXT`, `DDI_ZIP_FUZZ`,
`DDI_ENCODING_CORPUS`, `DDI_MOVIES`, `DDI_TIDY_STUDY`, the studies'
`DDI_ATTACK_*`, `DDI_COMBO_*`, `DDI_LEVELS_*`, `DDI_STEP_*`,
`DDI_WINDOW_CORPUS` and the like, and those of the dancing hand's own
tests) do not ship.

### 3.2 Web: routes, addresses and globals

Routes are parsed in `crates/web/src/route.rs` and mounted in
`crates/web/src/app.rs`. The address parameters are listed with what a
stranger's link does in `.claude/skills/verify/SKILL.md`, "What an
address can carry" (round HY, 2026-11-25); this table does not repeat
that audit.

| What | Where | Reached by | Used by | Ships | Reach |
|---|---|---|---|---|---|
| `#/ui-dev` (the developer screen, the widget screen, every screen on sample data: `screen=start\|select\|results\|options\|credits\|calibration\|prompt\|…`) | `components/ui_dev.rs`, `ddi_ui::dev`, `dev_widgets`, `screens::sample` | address | the verify skill, `tools/controller-design/README.md`'s captures | yes | on purpose |
| `#/ui-test` (the 2D pass's test scene) | `components/ui_test.rs` | address | the verify skill | yes | on purpose |
| `#/skin-preview` (a skin's elements alone) | `components/skin_preview.rs`, `docs/plans/skin-preview.md` | address | skin checks against reference renders | yes | on purpose |
| `#/video-check` (the decoder on picked movies) | `components/video_check.rs` | address | the decoder's browser checks (`docs/plans/video-backgrounds.md`) | yes | on purpose |
| The fake room in the page (`mpfakeroom`, `mpfakeready`, `mpfakelive`, `mpfakefail`, `mpfakeslow`, `mpfakeelsewhere`, `mpfakeremove`) | `crates/web/src/fake_room.rs`, `ddi_room::fake::FakeServer` | address | the verify skill's room checks | yes | on purpose; only room `Room000001` |
| The fake seat (`mpfakeseat`, `mpfakeend`, `mpfakematch`) | `crates/web/src/fake_seat.rs`, `ddi_room::fake` | address | the audience's checks | yes | on purpose |
| The scripted chat and the global-emotes demo (`mpfakechat=<script\|rate\|global\|live\|live:LOGIN\|0>`, `mpfakechatimg`, `mpfakechaturl`, `mpfakechatlook`, `mpfakechatrules`) | `crates/web/src/chat.rs`, `router.rs`, `ddi_chat::script`, `ddi_chat::global` | address, kept for the tab | the chat's checks | yes | on purpose; with Twitch chat in rooms on |
| `mpcpus=N`, `mpdevmines=BEAT` | `router.rs`, `room::develop` | address | DEVELOPMENT ONLY | yes | on purpose |
| `mpattacks=0\|1` | `router.rs` | address | tests and screenshots | yes | on purpose, visible |
| `gfx=gl`, `auto=1\|pad`, `bias=MS`, `slow=1` (`router::TESTING_KEYS`) | `route.rs`, `router.rs` | address | the verify skill, the maintainer | yes | on purpose |
| `perf=1` (the frame recorder), `load=MS`, `msdslow=MS`, `touchlook=…` | `crates/web/src/perf.rs` | address, kept for the tab | the maintainer; `perf.rs` says the recorder is "for finding what a stutter on a player's own machine was made of" | yes | on purpose |
| `lang=TAG`, the pseudo-languages `qps-ploc` and `qps-wide` | `router.rs`, `ddi_l10n` | address; Settings offers the pseudo-languages with the debug overlay on | tests, the maintainer | yes | on purpose |
| `window.__DDI_DEBUG` (engine, UI and feature state, about 28 files publish into it) | `ui_host.rs`, `game_loop.rs`, `components/*.rs`, … | always written: every 10 frames under automation (`navigator.webdriver`) or with the debug overlay, else once a second | the verify skill throughout, every browser check | yes | no harm; readable in any console |
| `window.__DDI_FAKE_PAD` | `play.rs`, `route.rs` (`auto=pad`) | set by `.claude/skills/verify/fake-gamepad.js` | the verify skill | yes (the reader) | no |
| Script-only switches: `__DDI_FORCE_WASM_ENCODE`, `__DDI_FORCE_WASM_DECODE`, `__DDI_SVG_BROWSER`, `__DDI_TEXTURE_DELAY_MS`, `__DDI_SKIN_DELAY_MS`, `__DDI_LUA_CLOCK_SCALE`, `__DDI_FAKE_RGB`, `__DDI_VIDEO_DECODER`, `__DDI_ROOM_QUOTA_BYTES`, `__DDI_PREVIEW_BEAT`; probes `__DDI_LOSE_DEVICE()`, `__DDI_SVG_PIXELS()` | `web/audio.rs`, `web/opus.rs`, `noteskins.rs`, `web/textures.rs`, `components/game_canvas.rs`, `web/webcodecs.rs`, `room_store.rs`, `web/screen.rs`, `web/svg.rs` | an init script | the verify skill | yes | no (a console only) |
| `__DDI_TEST_ERROR()` | `errors.rs` | only under `navigator.webdriver` | the verify skill | yes, gated at run time | no |
| `__DDI_TEST_PANIC()` | `crash.rs` | `cfg(debug_assertions)` | by hand | no | no |

### 3.3 Shared crates

| What | Where | Reached from a shipped binary by | Ships |
|---|---|---|---|
| `FakeServer`, the fake room's server | `crates/room/src/fake.rs`, `fake/` | the web's fake room and fake seat only | on the web, yes (section 4.2); desktop: see 4.3 |
| The room's server side: `live::server::LiveServer`, `audience::hub`, `audience::relay` | `crates/room/src/live/server.rs`, `audience/` | `FakeServer` only; the private server builds them itself | on the web, mostly through the fakes |
| Development room policies: `RoomPolicy::development`, `DevelopmentLinearV0` | `crates/room/src/rules.rs`, `awards.rs` | `--mp-dev-cpus`, `mpcpus` | yes. The variant is part of the room model that every peer and the server read, so it stays; only the flags that choose it are test-only |
| The scripted chat (`ddi_chat::script`) | `crates/chat/src/script.rs` | also Settings' chat pictures (`ddi_shell::chat_scene`) and the play's chat tests | yes, and not test-only: the pictures need it. Only its testing entries (the built-in scripts by name, `global`, the development live chat) are |
| The global-emotes demo (`ddi_chat::global`'s demo) | `crates/chat/src/global.rs` | `mpfakechat=global`, `--mp-dev-chat global`; `GlobalSets` itself is Settings' | the demo part only |
| `ddi_ui::testing` (the headless harness) | `crates/ui/src/testing.rs` | nothing | no (measured: no function in the wasm) |
| `ddi_log::testing` (a thread's records captured) | `crates/log/src/testing.rs` | the dispatcher asks it on every record (`testing::allows`, `capturing`, `take`, `fake_now` in `crates/log/src/lib.rs` and `bridge.rs`) | yes: three small functions in the web's module (172 bytes of code before optimization), the capture itself not; a hook on the logging's path, not an entry point |
| `ddi_session` staging (`play/staging.rs`) | the announcer studio's scenes | a player's studio | yes, and not test-only |
| `SessionConfig::seat` (TESTS AND TOOLS ONLY) | `crates/session/src/play.rs` | a field, `None` in every player's run | the field and its branch, a few bytes |
| Studies' and tests' hooks marked TESTS ONLY across `ddi_ui`, `ddi_shell`, `ddi_session` (counters, `study_room_balance`, `hand_scene`'s failure injection, `sound_preview::hold_at`, …) | many files | tests only | small; dropped where nothing calls them |

### 3.4 Not test-only, though they look it

These ship on purpose and this document proposes no change to them:
the experimental settings (`#/experimental`, `--screen experimental`;
`docs/plans/ui-levels.md`, stage 4); the debug overlay, a setting, and
the pseudo-languages it offers; the logging's `DDI_LOG`, `DDI_LOG_FORMAT`
and `log=` (`docs/plans/logging.md`, decision 7); `DDI_HOME` (a second
app on one machine, a second player for a room); the packaging's checks
on the shipped binary, `--danoni-bundle-info` and
`--danoni-importer-check` (`tools/package/package.py` and
`danoni.yml` run them; `package.py` also reads the icon variant from
the first); `--source-check` (song source plugins); the sharing
uploader's `--sharing`, `--share`, `--shares`, `--delete-share`,
`DDI_SHARE_TOKEN` and the web's `share=1` (the maintainer's, behind an
admin token); the hidden options `--mp-rules-first`, `--mp-watch-link`,
`mprules`, `mpwatchlink`; the command-line conveniences that open a
play, a replay, the editor or calibration (`--play`, `--chart`, `--auto`,
`--start`, `--replay`, `--edit`, `--calibrate`, `--bias`, `--cpu`,
`--volume`, `--silent`, `--lang`); the web's `cpu=` CPU player on
`#/play`; `signin=canceled`.

Which of these the maintainer would rather leave out is question 4.

### 3.5 Where a document and the code disagree

Listed, not decided:

- `crates/theme/src/song_cover.rs` calls itself a "TESTING AID (the
  select-layout study, 2026-11-19)" that "the default layout never asks
  for". The `SelectLayout` it names no longer exists, and the song side
  every player sees draws `SongCover` (`crates/ui/src/screens/select_side.rs`).
  The code ships it as a production part; its module comment is stale.
- `crates/ui/src/screens/sample.rs` says its data is "for the developer
  routes". Production code also reads it: `sample::bundled()` in
  `crates/desktop/src/chooser_music.rs` and `options.rs`, and
  `sample::room_screen` as `crates/desktop/src/room.rs`'s fallback where
  a room has no library. Leaving the sample screens out needs those
  moved first.
- The verify skill's address table says "Options → Multiplayer" for the
  Twitch chat row, which is Settings → Battle since round ST1.

## 4. What it costs today

### 4.1 Method

The web bundle was built as the deploy builds it, offline, into a
scratch folder: `trunk build --release --offline` with `DDI_NO_VIDEO=1`
and a loopback `DDI_API_URL`. Trunk 0.22.1 found only wasm-bindgen
0.2.126 on the path and would not download 0.2.130 offline, so its own
cached 0.2.130 was put first on the path; wasm-opt was the installed
version 133 (the deploy's Trunk downloads its own, so its bytes may
differ slightly). The final module has no name section, so wasm-opt ran.

To size a candidate, its entry points were stubbed in the worktree's
files (a route's arm replaced by a panic, a switch made constant
`false`), the bundle built again, and the files restored and checked by
SHA-1. Each figure is the difference against the baseline. gzip is
`gzip -9`, brotli `brotli -q 11`. GitHub Pages serves gzip.

The function names in the wasm before wasm-bindgen (v0-mangled, in its
name section) were summed by module path to see what each stub took
out. That attribution is crude (inlining moves code into callers), so
only the built differences are quoted as savings.

### 4.2 The web bundle

The baseline: the app's module is 17,007,507 bytes (7,074,899 gzip,
5,361,011 brotli); its code section is 13.1 MB and its data 3.8 MB. The
three workers (MSD, Opus, SVG) are 0.58, 0.68 and 0.85 MB and have no
test-only parts.

| Left out | Raw | gzip | brotli |
|---|---|---|---|
| The four test routes (`#/ui-dev`, `#/ui-test`, `#/skin-preview`, `#/video-check`) | −134,217 (−0.8%) | −58,481 | −41,548 |
| The fake room and fake seat (`mpfake*` but the chat) | −494,535 (−2.9%) | −181,006 | −120,237 |
| The scripted chat's testing entry (`mpfakechat`) | −17,546 (−0.1%) | −5,595 | −3,242 |
| All three together | −648,163 (−3.8%) | −245,409 (−3.5%) | −169,089 (−3.2%) |

The fakes cost more than their own files: with them gone, `ddi_room::fake`,
`audience::hub` and `audience::relay` leave the module entirely and
`live::server` falls from 55 KB to 13 KB of code before optimization,
along with the serde code only the server side used. The test routes
take `ddi_ui::dev`, `dev_widgets` and almost all of `screens::sample`
with them.

Not measured: `window.__DDI_DEBUG` and the testing parameters. They are
spread over about 28 files and are written in the same functions as
what players use, so a stub would have meant editing many functions;
by the attribution their own code is small next to the fakes (the frame
recorder, `crate::perf`, is 3.7 KB of code before optimization).

### 4.3 The desktop binary

Not measured as a built difference. A desktop-profile build of the
current commit (fat LTO) did not finish under this round's memory
watchdog of 6,000 MB: it was stopped once while compiling at four jobs
and once in the final link at two. Turning LTO off
(`CARGO_PROFILE_DESKTOP_LTO=false`, as AGENTS.md does for benchmarks)
would have rebuilt every dependency and given other sizes, so it was
not tried.

An estimate instead, from a desktop-profile binary left in the
worktree's `target/desktop/` from 2026-12-11 (its commit and features
not recorded; it holds the `video` feature's code). Its `__text`
is 27.5 MB (the file 47.0 MB). Summing each function's extent between
its symbol and the next, by module (symbols are kept: the profile
strips debug information only):

| Module | Code |
|---|---|
| `ddi_desktop::bots` (`--mp-bots`) | about 105 KB |
| `ddi_ui::dev_widgets` (`--widgets`) | about 41 KB |
| `ddi_ui::screens::sample` (`--sample` and the screens opened over it) | about 28 KB |
| `ddi_ui::dev` (`--dev`) | about 19 KB |
| `ddi_desktop::pacing::report` (`--pacing-report`) | about 15 KB |
| `ddi_desktop::start_log` | about 13 KB |
| `ddi_chat::script` (also Settings' chat pictures) | about 63 KB |

So the desktop's testing parts are under 1% of its code, and less of
the package. On desktop the reason to leave them out is that a player
can reach them, not their size. The same binary confirms that the
offscreen and headless entry points (`Shell::offscreen`,
`Host::headless`) and `ddi_ui::testing` are not in it: the linker
dropped them.

## 5. Who would break

Leaving a part out of the shipped builds breaks whatever reaches it in
those builds. Tests and tools that build their own configuration are
not affected, provided the configuration they build keeps it.

- **The verify skill** builds a release bundle (`trunk build --release
  --public-url / --dist <dir>`) and reads `__DDI_DEBUG`, sets
  `__DDI_FAKE_PAD` and the script switches, and uses the fake room, the
  fake seat, the scripted chat, `#/ui-dev`, `#/ui-test`,
  `#/skin-preview`, `#/video-check` and every testing parameter. It
  would have to build with the testing parts in (section 7). Its
  release builds are separate from the deploy's, so nothing it checks
  changes, but it would no longer be checking the exact bytes the
  deploy ships.
- **Desktop's tests** (`cargo test -p ddi-desktop`, debug profile) call
  the offscreen and headless entry points, the `TESTS ONLY` seams, the
  `boot::hold` variables and the sample screens. With the feature
  turned on by the crate's dependency on itself, as `sim` is, they keep
  everything.
- **`just screenshot`** runs the desktop example `screenshot`, which
  gets the crate's dev-dependencies: it keeps everything too.
- **CI**: `deploy.yml`'s `test` and `desktop` jobs run tests (kept as
  above); its `build` job builds the shipped web bundle, which is meant
  to lose the parts. `release.yml` builds the shipped desktop binary and
  runs `package.py`'s headless checks (`--danoni-bundle-info`,
  `--danoni-importer-check`, the helper's `--sandbox-check`), which
  must stay in the shipped build. No CI job runs `--seconds`,
  `--fake-pad`, `--mp-bots` or `--video-check` on a built binary.
- **Agents' and the maintainer's runs of the app** (`cargo run --
  --seconds N`, `--fake-pad`, `--load-ms`, `--pacing-report`,
  `--mp-bots`, `DDI_HOLD`, with or without `--profile desktop`): a
  plain `cargo run` builds no dev-dependencies, so these runs would need the feature
  named (`cargo run --features dev-tools -- …`) or a shorter way to say
  it (a `just` recipe, a Cargo alias). AGENTS.md's "Commands" would say
  so.
- **`just dev`** (Trunk's dev server, a debug build) serves pages the
  maintainer and the tools capture (`tools/controller-design/README.md`
  uses `#/ui-dev?screen=select`): it would pass the feature too.
- **The maintainer on the published site.** He tests Safari there after
  a push. Parameters plausible for him to want on the live site:
  `auto=1` (autoplay), `lang=` (a language without changing his
  settings), `log=` (the logging; not test-only, kept), `gfx=gl` (the
  WebGL2 fallback), `perf=1` (the frame recorder, made for a player's
  own machine), and reading `__DDI_DEBUG` from Safari's console.
  Whether he does is question 2.

## 6. What a mistaken flag or address does in the shipped build

Today `--screen` refuses an unknown name with a line on stderr and
status 2. The proposal keeps that rule for everything it leaves out:

- a desktop flag left out is refused the same way, by name: "`--dev` is
  a development tool and this build leaves it out" (the wording a
  message in `shell.ftl` or a plain English line, as the run's other
  refusals are English today), status 2, never a silent fallback to
  another screen;
- a `DDI_*` testing variable cannot be refused (the environment is not
  the person's typing), so the shipped build ignores it and says so
  once on stderr at the start, naming it;
- a web route left out shows the existing not-found page
  (`Route::NotFound`, `ddi_l10n::msg::shell::not_found`) with a line
  saying the page is in development builds only; the route table keeps
  parsing it, so its native tests do not change;
- a testing parameter left out is ignored, with one console line naming
  it.

## 7. The mechanism

### 7.1 The options

1. **A Cargo feature, off by default** (proposed name `dev-tools`), on
   the two shells only, `ddi-desktop` and `ddi-web`, forwarded by the
   app crate `ddi` (`dev-tools = ["ddi-desktop/dev-tools",
   "ddi-web/dev-tools"]`, each behind its target as the app's
   dependencies are). The shared crates carry no feature: section 2
   shows the linker drops their test-only code once no shell entry
   point reaches it. Turned on by each shell's dev-dependency on itself
   (desktop's existing line gains it beside `sim`; `ddi-web` gets one),
   so every test and example keeps everything; by the verify skill's
   build (`trunk build --release --features dev-tools …`); by `just
   dev`; and by the maintainer's and agents' `cargo run --features
   dev-tools`. The deploy's and the release's commands do not change, so
   a forgotten flag ships less, never more.
2. **The same feature, on by default**, the deploy and the packages
   turning it off. The shipping commands change (`--no-default-features`
   on the desktop also drops `video` and `danoni-importer`, which then
   have to be named again), and a forgotten flag ships the tools.
3. **`cfg(debug_assertions)`**. No new switch, but every check that
   needs the tools in an optimized build loses them: the verify skill's
   release bundle, and the desktop's measurements run with `--profile
   desktop` (`--pacing-report`, `--seconds`, `--load-ms`). Debug
   builds (tests, `just screenshot`, `just dev`) would keep them. Not recommended, beyond the two places that use it
   already.
4. **A separate harness crate** holding the developer screens, the
   fakes and the bots. The shells' flags and routes are what reach
   them, so the shells would still need a switch to depend on it: it
   is the feature again with code moved. Worth it later for large
   parts (`bots.rs`, `fake_room.rs`, `fake_seat.rs`) if the maintainer
   wants them out of the shells' source too.
5. **Run-time gating only** (today). Nothing to change in the builds;
   every byte ships, and an entry point is one typo or one link away,
   as the developer screen was until 2026-12-12.

### 7.2 Recommended

Option 1. It extends a pattern already here (`sim`), it fails safe, and
it touches two crates' manifests and the entry points' `cfg`s, not the
shared crates.

Two details to settle when it is built:

- Trunk's `--features` is an option of the build, not of one
  `data-trunk rel="rust"` link, so it is expected to reach the three
  workers too, and Cargo refuses a feature a package does not declare.
  Each worker would then declare an empty `dev-tools = []`; or the
  page's links would carry it (`data-cargo-features`, fixed in
  `site/index.html`, so a second page for the verify skill); or the
  web's switch would come from an environment variable read by
  `ddi-web`'s build script. Not tried in this round.
- Where a `cfg` goes. Only at the entry points: the flag's or route's
  arm, the parameter's reader, the `window` global's installer. The
  code behind them stays as it is, unconditioned, so a test build and a
  shipped build run the same code wherever both reach it.

### 7.3 The shipped configuration tested

The shipped web bundle is built on every push by `deploy.yml`'s `build`
job, which already fails on a page that breaks the boot rules
(`xtask check-boot`); nothing in CI starts its wasm, today or under
this proposal. The shipped desktop binary is built only by
`release.yml`, on a tag. The smallest addition inside existing jobs: in
`deploy.yml`'s `desktop` job, `cargo check -p ddi` after the tests (no
dev-dependencies, so the feature is off), which compiles the desktop
shell once more in check mode against dependencies already built. Not
measured; it adds one crate's check per system. Starting the shipped
desktop binary in CI would need `--danoni-bundle-info`'s kind of run,
which the release already does; nothing more is proposed.

Locally, the verify skill would build without the feature once per tier
and load `#/` and one play, to see the shipped configuration start.

## 8. Tiers

Each tier ships alone, smallest and safest first. Each needs the feature
of section 7 (the first tier brings it in).

1. **Desktop's developer, widget and sample screens.** `--dev`,
   `--widgets` and `--sample` refused in the shipped build; `--screen
   results|credits|calibration` either refused there too or opened over
   the library as the other screens are (question 5). Moves
   `sample::bundled()` and the room fallback off the sample module first
   (3.5). The maintainer loses nothing on the live site. Saves on the
   desktop about 60 KB of code for the two developer screens and some of
   the sample screens' 28 KB (4.3, estimated); on the web nothing, the
   web's `#/ui-dev` being tier 2.
2. **The web's four test routes.** `#/ui-dev`, `#/ui-test`,
   `#/skin-preview`, `#/video-check` show the not-found page in the
   shipped bundle. The verify skill and `just dev` build with the
   feature. The maintainer loses these pages on the published site.
   Saves 134 KB raw, 58 KB gzip, 42 KB brotli.
3. **The fakes and the development rooms and chat.** The web's
   `mpfake*` (room, seat, chat), `mpcpus`, `mpdevmines`, `mpattacks`;
   desktop's `--mp-dev-*`, `--mp-attacks`, `--multiplayer`. Saves on the
   web 512 KB raw, 187 KB gzip, 123 KB brotli (the fakes and the chat's
   testing entry measured apart, 4.2). The maintainer loses the fake
   rooms on the published site (they need no server, so they work
   there today).
4. **Desktop's testing flags, variables and the bots.** `--seconds`,
   `--fake-pad`, `--lose-device-after`, `--load-ms`, `--pacing-report`,
   `--pacing`, `--in-flight`, `--mp-bots`, `--video-check`, and the
   `DDI_*` variables of 3.1 but those question 3 keeps. Saves about
   105 KB of code for the bots and some tens of KB for the rest (4.3,
   estimated). Agents' and the maintainer's runs name the feature from
   then on.
5. **The web's testing parameters, script switches and `__DDI_DEBUG`.**
   The largest change for the verify skill, the least saved in bytes,
   and the one where the maintainer's own use of the live site decides
   (question 2): perhaps `slow`, `load`, `msdslow`, `touchlook`, `bias`
   and the script switches out, `auto`, `lang`, `gfx` and `perf` kept,
   and `__DDI_DEBUG` written only where the feature is on. Not measured
   (4.2).

## 9. Questions for the maintainer

1. **The mechanism.** A Cargo feature `dev-tools`, off by default, on the
   two shells, turned on by tests, the verify skill, `just dev` and
   `cargo run --features dev-tools`; the deploy and release commands
   unchanged? Recommended: yes (section 7).
2. **The live site.** Which of `auto=1`, `lang=`, `gfx=gl`, `perf=1` and
   reading `__DDI_DEBUG` in Safari's console do you use on the published
   site? Recommended: keep those you use in the shipped bundle (they are
   small), and leave the rest of tier 5 out.
3. **Desktop variables for players' troubleshooting.** Keep
   `DDI_VIDEO_DECODER=software` (forcing the software decoder) and
   `DDI_START_LOG=1` (the start's timeline) in the shipped desktop build,
   as ways to ask a player for a report? Recommended: keep both; leave
   the other variables of 3.1 out.
4. **Section 3.4.** Is anything there you would rather leave out of the
   builds players get too (the sharing uploader's flags, the hidden
   options' flags, the command-line conveniences)? Recommended: leave
   them in; they are not tests, and several are how you run the game.
5. **`--screen` in the shipped desktop build.** Keep it, opening every
   screen over the library (results, credits and calibration open over
   sample data today), or leave it out with the screens it can open on
   sample data? Recommended: keep it for the library's screens and
   refuse `results` there, since a made-up play's results mean nothing
   to a player.
6. **The bots.** Do you ever run `--mp-bots` from a packaged build, say
   against the production server from a machine without a checkout?
   Recommended: no, so they go with tier 4.

## 10. Not measured or verified

- No desktop build of the current commit was measured (4.3): the
  fat-LTO build passed the 6,000 MB watchdog. The desktop figures are
  estimates from symbols in an older binary of 2026-12-11, not built
  differences.
- The web's tier 5 (`__DDI_DEBUG`, the testing parameters, the script
  switches) was not measured.
- wasm-opt was the installed version 133, not the one the deploy's
  Trunk downloads; Trunk used its cached wasm-bindgen 0.2.130 because it
  would not download offline.
- Whether Trunk's `--features` reaches the workers as section 7.2
  expects was not tried.
- The cost of `cargo check -p ddi` in CI's desktop job was not
  measured.
