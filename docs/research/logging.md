# Logging: what we have, what to use, where logs go (2026-12-05)

Round LG, research only: nothing in the game changes with this note. The
maintainer asked for "better levels, a bit of structure, and the writer
decoupled from the log site, so an app could write logs to different
places (a logging service or a file or stderr, etc), without disrupting
the code too much", possibly with `tracing`. This note takes stock of
what the code says today and to whom (section 1), weighs the candidates
(2), measures them in scratch prototypes (3), designs where logs would
go (4) and what a logging service would mean (5), shows the migration on
five real call sites (6), and recommends (7), leaving the decisions that
are the maintainer's in section 8. What was not checked is in section 9.

Versions are crates.io's on 2026-12-05. Counts are of the tree at
`3d570dec7`.

**In short.** Use the `log` crate (0.4.35, with its `kv` feature) as the
facade, with a backend of our own in a small crate (`ddi-log`): a filter
of levels by target read from `DDI_LOG` and a setting, writers the
shells plug in (stderr, a rotating file on desktop, the console and a
ring in memory on the web, a capture for tests), plain lines for people
and JSON lines with a flag. `log` is already compiled into both builds
(wgpu, naga, cosmic-text, symphonia, tungstenite and ureq use it), so it
adds no crate to either; the dependencies' own records, which nobody
receives today, join ours with one `set_logger`. Its disabled call is
one relaxed atomic load and a compare, measured at the cost of an empty
loop. The runner-up is `tracing` with a subscriber of our own (not
`tracing-subscriber`): it gives spans and winit's events, at about 4.9
KB more brotli on the web for the core alone and a second facade to
bridge. The pure crates keep returning their notes as values, as they do
now, and the shells log them. No record leaves the device: a remote sink
is the maintainer's decision and a change to the privacy note, and this
note recommends none.

## 1. What we have today

### 1.1 The call sites, by kind and crate

Counted over `crates/`, `tools/`, `xtask/` and `video/` (`.rs` files; a
call in a file under `tests/`, `examples/` or `benches/`, a file named
`tests.rs` or `*_tests.rs`, or after a `#[cfg(test)] mod` counts as a
test's; the studies declared `#[cfg(test)] mod …_study;` too).

| Where | Production | Tests and studies |
|---|---|---|
| `crates/desktop` | 169 `eprintln!`, 32 `println!` | 217 `eprintln!`, 74 `println!` |
| `crates/web` | 158 `web_sys::console` calls: 131 `warn_1`, 20 `info_1`, 4 `log_1`, 2 `error_1`, 1 `debug_1` | none (wasm only) |
| `crates/app` | 4 `println!`, all `cargo:` lines of `build.rs` | |
| `l10n`, `theme`, `ui` build scripts | 4 `println!`, `cargo:` lines | |
| every other crate under `crates/` (chart, engine, room, session, shell, ui, library, render, noteskin, lua, msd, rating, chat, platform, battle-plan…) | **0** | about 100 `eprintln!` and 230 `println!` (studies' tables, skipped tests' notes) |
| `video/helper` (the sandboxed decoder) | 1 `writeln!(stderr)` (its fatal line), 2 `println!` (its `--sandbox-check`) | |
| `tools/source-sdk`, `source-test-plugins` | 2 `eprintln!`, 1 `stderr` write | |
| `tools/danoni-dump`, `danoni-importer`, `keycap-design` | 7 | 72 |
| `xtask` | 10 `eprintln!`, 21 `println!`, 1 `print!` | 2 |
| `log::` or `tracing::` macros in our code | **0** (the only use is the generated Ruffle worker's own `tracing` audit layer, `tools/danoni-dump/ruffle`, a separate workspace) | |

About 360 production print calls are in the two shells (of desktop's
201, about 30 `println!`s and 25 `eprintln!`s are output and
command-line complaints, section 1.2); the other crates say nothing
themselves. Nobody installs a `log` logger or a `tracing` subscriber
anywhere; the only global hook is the web's panic hook
(`crates/web/src/crash.rs`, `console_error_panic_hook`, then the error
report and the crash page).

The desktop's lines already carry an informal target as their first
word: `room:` (20), `noteskin …:` (10), `bots:` (8), `[video]` (6),
`editor:` (6), `sources:` (5), `share:` (5), `scripted backgrounds:`,
`announcer`, `history:`, `cache:`, `chat …`, `[start …]`, `[window …]`.
The web's the same (`room:`, `noteskin`, `editor:`, `play`, `studio`,
`fake room`). These become targets with no thought.

### 1.2 Who each line is for

Three kinds, and only the first is logging:

1. **For a developer or an operator**: nearly all of the desktop's
   `eprintln!`s and the web's `console` calls. A failure handled
   (`noteskin X: path left out: its images are too large together`,
   `room: downloading the room's song …: e`, `history: e`,
   `cache: keeping …`), a state change worth knowing
   (`the window was hidden for 2.31 s: the stage played on`), a
   helper's own messages (`[video] …`), a fallback taken
   (`late pacing kept missing refreshes …: blocking frames`).
2. **For the player**: never `eprintln!`. The player's messages are UI
   messages in `locales/` (`ddi_l10n`), and what the library, the
   importers and the shells report reaches the screens as values worded
   there (`ddi_library::report::Finding`, `screens::failures`). They stay
   UI. One line is for a person at a terminal and a test at once: the
   instance lock's refusal (`instance.rs`, "already running", exit
   status 3), which `crates/desktop/tests/instance.rs` reads from
   stderr.
3. **Output a person or a machine reads, which must not be swept into
   a logger**: `--seconds`' report (`lib.rs`, about 30 `println!`s:
   the library, the clock's latency and jitter, the devices, the plays),
   `--source-check`'s JSON on stdout, `--video-check`'s frame lines,
   `--share` printing the link, `--shares`, the bots' timeline on
   stdout (`bots.rs`, `{clock} {name} {text}`), `--pacing-report`'s
   tables, the screenshot example's frame hash, xtask's lines, the
   command line's own complaints (`--pacing takes block or late`, the
   bots' usage), and the `cargo:` lines of build scripts. These keep
   `println!`/`eprintln!`; section 6.4 says how a lint tells them from
   logs.

### 1.3 The switches that turn lines on

- `DDI_START_LOG=1` (`crates/desktop/src/start_log.rs`, 573 lines, 141
  call sites: `span` 38, `part` 37, `mark` 30, `once` 10, `early` 9):
  the start as a timeline on stderr, `[start   412.3 ms] window made:
  38.2 ms`, with its own home-made spans (`start_log::span(step, f)`
  times `f` and says how long it took), its long frames and gaps
  for the first ten seconds, `DDI_START_LOG_SECONDS`; off, each call is
  the load of a `OnceLock<bool>`.
- `DDI_WINDOW_LOG=1` (`shell.rs`, `window_log`, 19 sites): what the
  window was told and said, `[window 12.345] …`.
- The chat's report (`crates/desktop/src/chat.rs`, `ddi_chat::live`):
  `--mp-dev-chat live`'s lines led by `[ddi-chat]` on stderr and in the
  data folder's `chat-report.txt` (replaced each run, 1 MiB at most,
  `REPORT_MOST`); the pure side keeps them as values
  (`Live::take_lines`, relative times, a timeline of 60), and what it
  did not understand only as its **shape** (`ddi_chat::live::redact`:
  every string longer than 64 characters or under an unknown key
  replaced by `<text N>`, arrays cut at four): "never a token or a
  person's chat". `--mp-dev-chat-record DIR` writes raw frames, and
  says so on stderr, because they do hold people's chat.
- The bots (`--mp-bots`): their own timeline on stdout, problems on
  stderr.
- `--seconds N` and `--pacing-report`: reports at the end of a run.
- The web's testing parameters (`perf=1`: the frame recorder,
  `crates/web/src/perf.rs`, a console line at each play's end and
  `__DDI_PERF.save()`; `msdslow`, `mpfake…`).

Each switch is a boolean read once; each is a target with a level in
waiting (section 6.2).

### 1.4 Seams the pure crates already have

The "No I/O" crates hand lines to the shells as values, and that works:

- `ddi_session::battle::Battle::take_log` and
  `PlaySession::take_battle_log` (each attack's commitment, M8b),
  drained by `play/host.rs` into stderr and the host's log;
- `ddi_noteskin::Skin::warnings`, `lua::Env::warnings`;
- `ddi_session::scripted::Scripted::notes` (scripted backgrounds);
- `ddi_chat::live::Live::take_lines` and `LiveIo::report`;
- `ddi_shell::play_view::PlayHost::warn(&self, line)`, which each shell
  implements with `eprintln!` (desktop) or `console::warn_1` (web);
- `ddi_room::fake::FakeServer::notes`, `ui::state::bind::warnings`,
  `history::replay::notes`.

These are the right shape for deterministic code (tests assert on the
values; nothing global). They stay; the shells give each to the logger
with a target (`ddi::battle`, `ddi::skin`, `ddi::scripted`,
`ddi::chat`).

### 1.5 Dependencies that already log

`cargo tree -i log` and `-i tracing`, normal dependencies:

| Build | Uses `log` 0.4.35 | Uses `tracing` 0.1.44 |
|---|---|---|
| web (`ddi`, wasm32) | wgpu, wgpu-core, wgpu-hal, wgpu-types, naga, cosmic-text, fontdb, symphonia (core, common, metadata, ogg, mp3, vorbis) | none |
| desktop (`ddi-desktop`) | the same, plus gilrs, gilrs-core, rfd, resvg, usvg, tiny-skia, simplecss, symphonia's flac/pcm/riff, tungstenite, ureq, ureq-proto | winit 0.30.13 (132 `tracing::` sites) |
| Opus worker | symphonia | none |
| SVG worker | resvg, usvg, tiny-skia, simplecss | none |
| MSD worker | none | none |

Nothing receives any of it: no logger is set, so `log::max_level()`
stays `Off` and every one of those calls is skipped. On the web this has
a consequence measured in section 3.1: with no `set_logger` and no
`set_max_level` in the program, link-time optimization proves the level
is always `Off` and **removes every dependency's log call and its
strings from the wasm**; installing a logger brings them back. Today,
then, wgpu's warnings on the desktop go nowhere unless they are also
uncaught errors (`shell.rs` prints `wgpu: {error}` from the device's
error callback).

### 1.6 What the web shows instead of a log

- `window.__DDI_DEBUG` (published from 27 files): the engine's and the
  screens' state for tests and by hand. A state, not a history.
- The frame recorder (`perf=1`): per-frame columns in memory, four
  plays, downloaded as JSON by hand.
- The debug overlay (`crates/ui/src/debug_overlay.rs`, the web's
  overlay and Settings' picture of it): live numbers on screen.
- `window.__DDI_MP3`, `__DDI_SKIN_IMAGES`, `__DDI_ART.cost`.

None keeps what happened before a crash; a ring of the last records
would (section 4.2).

### 1.7 Error reports and usage statistics: beside logs, not logs

- **Error reports** (`ddi_room::error_report`, `errors-v1`; the web's
  `crates/web/src/errors.rs`; `site/boot.js` for the loader's): one of
  13 fixed kinds, the route's kind, the client's kind and a message
  scrubbed of paths, addresses, quoted text, ids, long numbers and any
  non-ASCII letter, 300 characters at most, sent by `sendBeacon` to
  `<api>/stats/error`; at most five a session and one a fingerprint;
  none where Settings → General → Send error reports is Off or the
  browser sends Global Privacy Control; the server scrubs again and
  refuses a report its scrub would change. The desktop app sends none.
- **Usage statistics** (`ddi_room::client_stats`, `stats-v1`): one
  report a room socket, every value from a fixed list, no free text,
  behind Send usage statistics.

They share what a logging service would need (a switch, a fixed
vocabulary, a scrub on both sides, bounds a session) and they are the
precedent section 5 builds on. A log record is the opposite of a report:
free text, many a second. Neither should be rebuilt on a logger; a
logger's ring could at most give a report the few lines before it
(section 5).

### 1.8 Helpers, workers and plugins

- **The video helper** (`ddi-video-helper`, sandboxed: Seatbelt,
  seccomp and Landlock, a restricted token): FFmpeg at
  `av_log_set_level(AV_LOG_ERROR)` and its own fatal line, on its
  stderr; the parent reads whole lines and prints them as `[video] …`,
  4,096 bytes a line and 200 lines a process at most
  (`video/helper.rs`, `log_lines`). Its framed pipe protocol carries
  no text.
- **The DanOni importer helper** (`danoni/client.rs`) and **source
  plugins' processes** (`ddi-source-host`, `process.rs`): stderr piped
  into a bounded tail (32 KiB), shown only as a failure's diagnostics
  (`Connection::diagnostics`); a plugin's text is untrusted.
- **The web's workers** (Opus, SVG, MSD, and the video decoder's): no
  console output of their own; failures come back in their replies
  (`{id, error}`) and the page says them.
- **xtask and the tools**: plain terminal output, which stays.

### 1.9 The server

The private Worker (`../ddi-server`, read only for this note) logs with
the `worker` crate's `console_log!` (40 sites), `console_error!` (25)
and `console_warn!` (9), in English lines that name rooms by id and
never a player but an administrator by display name (`admin: {by} closed
room {id}`, `share: purged {n}`, `relay {room}:{k}: restored with N
seats`). `worker/wrangler.toml` has `[observability] enabled = true`, so
those lines and Cloudflare's request logs go to Workers Logs, which the
privacy note says are kept up to seven days ("Server logs"). Beside them
the server keeps its own records in storage: the last 1,000
administrators' changes (`POST /admin/log`), each room's session log
naming seats, never people, the daily usage totals and one example
message an error fingerprint for 30 days. A logging service shared with
the game would sit beside Workers Logs; section 5.

## 2. The candidates

Licences: every candidate below is on the credits generator's allowlist
(MIT, Apache-2.0, Zlib or MPL-2.0 alternatives).

| | Version (released) | Licence | Downloads, last 90 days | New crates, web / desktop | wasm32 / WASI | Disabled call | Spans | A dependency's `log` | Fields at the call site |
|---|---|---|---|---|---|---|---|---|---|
| **`log`** + `kv`, backend of our own | 0.4.35 (2026-10-30) | MIT OR Apache-2.0 | 453 M | **0 / 0** (already in both) | yes / yes | static max (`release_max_level_*`) folds it away; else one relaxed load and a compare | no | is the facade | `warn!(key = v, err:% = e; "text")` |
| `log` + `env_logger` | 0.11.12 (2026-11-20) | MIT OR Apache-2.0 | 109 M | env_logger, env_filter and its terminal-styling crates | stderr or a pipe; not the browser's console | same | no | yes | same |
| `log` + `fern` | 0.7.1 (2024-12-15) | MIT | 12.7 M | fern | builds; writes through `std::io` or a callback | same | no | yes | same |
| `log` + `structured-logger` | 1.0.5 (2025-10-04) | MIT OR Apache-2.0 | 0.16 M | it (serde_json is ours already) | not documented | same | no | yes | same |
| `log` + `logforth` | 0.31.0 (2026-12-03) | Apache-2.0 | 0.24 M | it and its appenders | not documented | same | no (diagnostics only) | yes | same |
| **`tracing`** + subscriber of our own | 0.1.44 (2025-12-18) | MIT | 320 M | tracing, tracing-core (web); none new on desktop (winit has them) | yes / yes | static max folds it; else a relaxed load of `LevelFilter::current()`, then the callsite's cached interest | yes | through a bridge (a `log::Log` of ours, or `tracing-log`) | `warn!(key = v, err = %e, "text")` |
| `tracing` + `tracing-subscriber` (+ `tracing-appender`, `tracing-log`, `tracing-web`) | 0.3.23 (2026-03-13), appender 0.2.5, log 0.2.0 (2023-10-25), web 0.1.4 (2026-10-31) | MIT; tracing-web MIT OR Apache-2.0 | 223 M / 54 M / 192 M / 1 M | web: + tracing, tracing-core, tracing-subscriber, sharded-slab, thread_local, tracing-log, tracing-web; desktop (with `env-filter`, `json`, the appender): 19 more crates to check, section 3.3 | yes (`tracing-web` for the console; `fmt` needs `without_time()` in the browser) | as above | yes, with a registry | `tracing-log`'s `LogTracer` | as above |
| `tracing-wasm` | 0.2.1 (2021-11-07) | MIT OR Apache-2.0 | 3 M | | | | | | last released 2021: no |
| `emit` | 2.25.0 (2026-12-05) | MIT OR Apache-2.0 | 4 k | emit and its emitter crates | `web` feature for wasm32 | not measured | yes | not documented | `info!("text {x}", x)` (templates) |
| `slog` | 2.8.2 (2025-10-11) | MPL-2.0 OR MIT OR Apache-2.0 | 10 M | slog and drains | yes | static levels | no (contexts) | `slog-stdlog` | passes a `Logger` around |
| `defmt` | 1.2.0 (2026-10-15) | MIT OR Apache-2.0 | 105 M (embedded) | | no: needs a host decoder and its linker | | | | embedded targets only |
| our own facade over nothing | | ours | | 0 / 0 | yes | one atomic load | if we write them | no | whatever we write |

Notes on each, against the three goals (levels, structure, writer
decoupled) and our constraints:

**`log` with `kv`.** Five levels and a target (default the module path,
`ddi_desktop::play::skins`), compile-time ceilings per profile
(`max_level_*`, `release_max_level_*`) and a run-time ceiling
(`set_max_level`), key-values since `kv` was stabilized (sigils `:?`,
`:%`, `:err`, `:serde`, `:sval` for how a value is captured; `log::kv`
docs). One global logger, set once, `&'static dyn Log`: the writer is
entirely the backend's, which is the decoupling asked for. No spans. Its
features are global through Cargo's unification: a
`release_max_level_info` set by us applies to wgpu's calls too, which is
mostly what we want (section 3.1) and must be known. It is in every
build already and is the facade every crate we use speaks but winit,
whose `tracing` events arrive as `log` records once `tracing`'s `log`
feature is on (Cargo unifies it from our side; no subscriber is ever
set). Alive: the rust-lang project's own, released 2026-10-30.

**Backends for `log`.** `env_logger` writes to stderr (or a
`Target::Pipe`), filters by `RUST_LOG`-style directives through its
split-out parser `env_filter` (2.1.0, MIT OR Apache-2.0, `regex`
optional); no browser, no file rotation, no ring. `fern` is a
configurable dispatcher (chains, files, a callback), last released
December 2024. `logforth` is current and composable but young (0.31,
Apache-2.0) and its wasm story undocumented. `structured-logger` writes
JSON lines and suits a server more than a game. None gives the web's
console, the ring, the capture for tests and the privacy rules of
section 5 at once; each would be wrapped. A backend of our own is a
`log::Log` impl of a few hundred lines that can reuse `env_filter` for
the directive syntax.

**`tracing`.** Events with fields and **spans** (a duration with fields,
entered and exited, parented), a subscriber chosen at run time
(`set_global_default`), per-callsite interest cached after the first
call, and the same compile-time ceilings as `log`. Its ecosystem
(`tracing-subscriber`'s `Registry` and layers, `fmt`, `EnvFilter`, JSON;
`tracing-appender`'s rolling files with `max_log_files` and a
non-blocking worker thread; `tracing-opentelemetry` for OTLP) is the
richest. On the web, `tracing-web` (alive, 2026-10-31) gives a
`MakeWriter` for the console and a layer that turns spans into
Performance marks (visible in the browser's profiler: that is the one
thing on the web nothing else gives). `tracing-wasm` was last released
in 2021. Costs: it is a second facade beside `log` (our dependencies
speak `log`; winit alone speaks `tracing`), so records from the other
side need a bridge (`tracing-log`'s `LogTracer` turns `log` records into
events; the other way, `tracing`'s `log` feature makes its events `log`
records while no subscriber is set, `log-always` always); the first time
a callsite fires it registers itself (lock-free with one global
dispatcher; an `RwLock` read once scoped dispatchers, as tests use,
exist; and the subscriber's `register_callsite` runs, which in
`EnvFilter` takes a lock and may allocate); `tracing-subscriber` is a
sizeable crate (section 3). tracing 0.2 has been in development for
years and is not released; 0.1 is maintained.

**`emit`.** A well-designed structured diagnostics framework (events,
spans, metrics, templates, OTLP), alive (released today), but with 4
thousand downloads in 90 days it is one person's project and its own
world: our dependencies would still speak `log`. Not measured; not
recommended for a codebase this size to bet on.

**`slog`.** Contextual loggers passed around as values; the right idea
for deterministic code but the opposite of "without disrupting the
code": every function that logs takes a `Logger`. Few new projects
choose it now; `tracing` took its place.

**`defmt`.** Deferred formatting for microcontrollers (strings interned
at link time, a host decoder). Our targets are not embedded; the idea it
embodies (a call site that costs little because the text is not
formatted on the device) is what a disabled `log` call already achieves.

**A thin facade of our own** (macros over `format_args!` and a function
pointer, levels in an atomic): measured below, it costs as little as
`log` (both are one atomic load) and nothing in size, but it does not
receive any dependency's records and would be one more API to teach. Its
only advantage over `log` would be insulation from a later switch to
`tracing`; a mechanical rewrite of the macros does that at the time, and
`tracing-log` bridges `log` callers meanwhile.

**What the pure crates may depend on.** `log` is `no_std`-capable, does
no I/O and touches nothing global unless a logger is set; it builds for
wasm32-unknown-unknown and WASI (it is compiled into the web build and
the WASI-run tests already, through wgpu and symphonia). It would not
break "No I/O". But a log call is a hidden side channel from code whose
results must be the same on every device (the judge, the CPUs' plan, the
battle ledger) and from its hot paths, and the pure crates' value seams
(section 1.4) already do the job with tests that assert on values.
Recommendation: the pure crates stay without logging (no `log` in
`chart`, `engine`, `room`, `battle-plan`, `msd`, `rating`, `actor`);
`session`, `shell`, `ui`, `library` and `noteskin` may use `log` on cold
paths later, each by decision, since they already reach the shells'
state.

## 3. Measurements

Machine: the maintainer's 10-core Mac, shared with other agents' builds
(load average 8 to 18 during these runs: the times below are noisy and
the sizes exact). Everything built under `nice -n 15`,
`CARGO_BUILD_JOBS=4`, the watchdog, `DDI_IMPORTER_TEST_ONLY=1`. The
prototypes lived in `target/scratch/lg/` and uncommitted edits to
`crates/web`, reverted after each build.

### 3.1 The web bundle

`cargo build --release --target wasm32-unknown-unknown -p ddi` (the
release profile: `opt-level = "z"`, fat LTO, one codegen unit,
`+simd128`), then `wasm-bindgen 0.2.130 --target web`, then
`wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int
--enable-simd` (as `site/index.html` asks; Binaryen 133, since the
cached version 116 cannot read the module's opcodes), then `gzip -9`
and `brotli -q 11`. Each variant wires a logger in
`crates/web/src/logging.rs` (the same console writer by level and a
ring of the last 256 lines in every variant), initializes it first
thing in `start()`, and turns the same five call sites into records
with fields (`game_loop.rs`'s `PlayHost::warn`, `noteskins.rs`'s Lua
stop and image report, `chat.rs`'s live report, `room.rs`'s sharing
failure).

| Variant | wasm after wasm-opt | gzip | brotli | brotli vs today |
|---|---|---|---|---|
| today | 16,483,572 | 6,864,669 | 5,211,764 | |
| own facade (no dependency's records) | +755 | +70 | −2,066 (noise) | ≈0 |
| `log` + our backend, compile-time ceiling `release_max_level_warn` | +32,543 | +11,188 | +10,006 | +0.19 % |
| `log` + our backend, `release_max_level_info` | +34,297 | +11,982 | +11,455 | +0.22 % |
| `log` + our backend, no ceiling (every dependency's debug and trace live) | +98,603 | +35,883 | +25,008 | +0.48 % |
| `tracing` + our `Subscriber`, no bridge from `log` | +16,295 | +4,215 | +4,859 | +0.09 % |
| `tracing` + our `Subscriber` + our bridge from `log` (no ceiling) | +110,598 | +38,736 | +27,992 | +0.54 % |
| `tracing` + `tracing-subscriber` (`fmt`, registry) + `tracing-web` + `tracing-log` (no ceiling) | +145,284 | +57,032 | +43,511 | +0.83 % |

What this says:

- Our own code's logging costs nothing measurable; the cost is
  **receiving the dependencies' records**. Today LTO deletes them
  because no logger can ever be set. With a logger, wgpu's and naga's
  debug and trace calls (and their format strings) come back: 64 KB
  of the 98 KB. A compile-time ceiling (`release_max_level_info` or
  `_warn`, a feature of `log` that holds for every crate in the graph)
  takes most of it away again and is what a release build should use.
  What is left at `warn` (32.5 KB) is, by elimination, mostly the
  dependencies' warning and error sites made live: our own formatting
  costs under a kilobyte (the own facade's row).
- `tracing`'s machinery alone is about 16 KB (4.9 KB brotli); with
  `tracing-subscriber`'s `fmt` and the web writer it is 35 KB more again
  (15.5 KB brotli) than our own subscriber.
- The page's first bytes (the inlined loader under the first round
  trip, `xtask check-boot`) are untouched by any variant: only the
  wasm, which is the download behind the bar, grows. The JavaScript
  glue grows by 737 bytes with `tracing-web` alone.

### 3.2 What a call costs

`target/scratch/lg/bench`: one case a process (each sets its global
logger or subscriber once), 20 million iterations for a disabled call
and 2 million for an enabled one, nine runs, the median; a counting
global allocator says the allocations a call. The call is the same
everywhere: `debug!(target: "ddi::play", lane = i, ms = 1.5, "frame
over budget")` in each crate's syntax. "Enabled, nothing done" is a
logger that returns at once (the dispatch's own cost); "enabled,
formatted" formats the line and its fields into a reused thread-local
`String` (what any writer must do before I/O). Native: aarch64-apple-
darwin, release, opt-level 3. Wasm: `wasm32-wasip1`, release, under
Node 26's WASI (V8, as the browser's Chrome; Firefox's engine not
measured).

Nanoseconds a call, the median of nine runs (load average 8 to 15 on the
machine meanwhile; the minimum was within 10 % of the median in every
case).

| Case | Native | Wasm (V8) |
|---|---|---|
| the empty loop (`black_box(i)`), for scale | 0.35 | 1.09 |
| own facade, off (an atomic level) | 0.37 | 2.14 |
| `log`, no logger set | 0.35 | 2.22 |
| `log`, logger set, `debug` filtered out by `set_max_level(Info)` | 0.33 | 2.15 |
| `tracing`, no subscriber | 0.37 | 2.16 |
| `tracing`, registry + a layer filtered at `INFO` (`LevelFilter::current()`) | 0.37 | 2.16 |
| `tracing`, `debug` allowed globally, this target filtered (`Targets`: the callsite's cached interest) | 0.69 | 2.16 |
| any of the above with the level compiled out (`max_level_off` features) | 0.32 to 0.33 | |
| own facade, enabled, nothing done | 2.25 | 7.28 |
| `log`, enabled, nothing done | 4.27 | 8.90 |
| `tracing`, enabled, bare `Subscriber`, nothing done | 4.79 | 10.93 |
| `tracing`, enabled, `Registry` + a layer, nothing done | 6.29 | 11.42 |
| own facade, enabled, formatted | 100 | 238 |
| `log`, enabled, formatted (message and two key-values) | 106 | 226 |
| `tracing`, enabled, formatted (message and two fields) | 125 | 244 |
| `tracing` span entered and exited, no subscriber | 1.49 | 4.15 |
| `tracing` span entered and exited, `Registry` | 55.5 | 61.9 |
| `eprintln!` of the same line to `/dev/null`, for scale | 7,548 | |

Allocations a call: **0 in every case**, enabled ones included (the
formatter reuses a thread-local `String`; `tracing-subscriber`'s
`Registry` takes span slots from a pool that is warm after the first).
What each guarantees and what not:

- A **disabled** call costs nothing measurable natively and about 1 ns
  in wasm with any of the three; none allocates, none locks. Compiled
  out, it is not there at all.
- `log`'s disabled path is guaranteed by its macro: `lvl <=
  STATIC_MAX_LEVEL && lvl <= max_level()` (a relaxed load) before
  anything else. An **enabled** call's cost is the backend's: the
  backend must neither lock nor allocate on a thread where that
  matters, and ours would (a ring under a mutex, a channel to the file
  writer), so the rule is "no records on the hot threads" (6.3), not
  "records are free".
- `tracing`'s disabled path is the same load (`LevelFilter::current()`)
  when the level is filtered globally; when a filter allows the level
  globally but not this target, the call also reads the callsite's
  cached interest (0.3 ns more natively). Its **first** call at each
  callsite registers it: a compare-and-swap and a push onto a lock-free
  list with a single global dispatcher, but an `RwLock` read once any
  scoped dispatcher exists (`with_default`, which tests use), and the
  subscriber's `register_callsite` (allocations in `EnvFilter`). On the
  audio thread that first call is the risk.
- Formatting dominates any enabled call (100 to 240 ns, mostly the
  float), and writing to stderr is 70 times that again: what matters is
  that the hot paths emit nothing, whichever crate.

### 3.3 Compile time

A clean `cargo check -q -p ddi-desktop` (debug, `DDI_NO_VIDEO_HELPER=1`,
`DDI_IMPORTER_TEST_ONLY=1`, four jobs, a fresh target folder each),
with the logging stack added to `crates/desktop/Cargo.toml` and
reverted after. The machine was shared (load average 10 to 22), so the
wall times are within each other's noise: two baseline runs differ by
23 s.

| Check | Crates compiled that the baseline does not | Wall | CPU (user) |
|---|---|---|---|
| baseline, first run | | 98.2 s | 326 s |
| baseline, second run | | 121.3 s | 353 s |
| `log` + `kv` + `env_filter` (no default features) | 1: env_filter | 106.0 s | 318 s |
| `tracing` + `tracing-subscriber` (`env-filter`, `json`, defaults) + `tracing-appender` + `tracing-log` | 19: tracing-subscriber, tracing-appender, tracing-attributes, tracing-log, tracing-serde, sharded-slab, thread_local, matchers, regex-automata, regex-syntax, nu-ansi-term, time, time-core, deranged, num-conv, powerfmt, crossbeam-channel, crossbeam-utils, symlink | 98.8 s | 327 s |

Each stack alone, a clean `cargo check` of an empty crate depending on
it (the same machine, minutes apart): `log` + `kv` + `env_filter` 0.7 s
wall (0.3 s CPU, 3 crates); `tracing` without default features 0.6 s
(0.5 s CPU, 5 crates); the full `tracing` stack above 5.2 s (13.8 s CPU,
49 crates). So the added compile time is under a second for `log` and
for `tracing`'s core, and about 14 s of CPU (a few seconds of wall, in
parallel with the rest) for the full `tracing` stack: none of it
matters beside the desktop's own five minutes of CPU. (The lockfile
already has regex and time for other members; this check of the
desktop alone did not compile them.) On the web, the
full `tracing` stack adds tracing, tracing-core, tracing-subscriber,
sharded-slab, thread_local, tracing-log and tracing-web to the build;
`log` adds none.

## 4. Where logs would go

The design to choose from. One crate, `ddi-log` (platform-free, built
for both targets), holds what both shells share: the `log::Log`
implementation, the filter (a default level, levels by target, from
`DDI_LOG` and a setting), the record as a value (time, level, target,
message, fields), the formatters (a line for a person; JSON lines, one
object a record, with a flag), the ring, the redaction helpers (section
5) and a capturing sink for tests. Each shell installs it at the start
with its writers. A writer is a trait object taking a formatted record;
the call site never knows which writers exist.

### 4.1 Desktop

- **The window run** (the player's, holding the instance lock):
  - stderr as today, by default at `info` for our targets and `warn`
    for the dependencies', which is about what is printed now;
  - a **file**, `<cache folder>/logs/ddi-<start time>-<pid>.log`, one
    a run, at `info`, cut at 4 MiB (past it, one line saying so and
    nothing more: a run that logs more than that is a bug to see on
    stderr), the last 5 runs kept and older ones removed at the start
    (so 20 MiB at most). The cache folder because a log is disposable
    and the cache already has a size rule: `logs` becomes a kind
    `cache/plan.rs` knows by name, the current run's file held
    (`cache::hold`) so the cap never takes it. `DDI_HOME` moves it with
    everything else; tests' process homes get their own and write no
    file unless a test asks. (macOS's own place would be
    `~/Library/Logs/DitoDitoInfinito`, through `paths.rs` alone;
    the cache folder keeps one rule on the three systems.) Written by
    a thread of its own through a bounded channel so the frame never
    waits on the disk; a full channel drops and counts.
  - levels from `DDI_LOG` (`env_filter`'s syntax, as `RUST_LOG`:
    `DDI_LOG=info,ddi::start=debug,wgpu=warn`) and from the
    experimental settings' screen (`state/experimental.toml`: a
    "Log level" row and "Write a log file" switch, and an "Open the
    logs folder" action), never Basic or Advanced Settings: a player
    who never looks has a file they never see.
- **Utility runs** (`--source-check`, `--share`, `--mp-bots`,
  `--video-check`… `instance::utility`): they take no lock and never
  write the settings; they should write **no log file** either (two
  processes would share the folder, and their stderr is already where
  the person running them reads). stderr only, with `DDI_LOG`.
- **The bots and other headless runs**: their timeline stays their
  output on stdout; their logs go to stderr as lines, and with
  `--log-json` as JSON lines, one a record, for a script to read.
- **Tests**: a capturing sink installed per test thread (section 6.3).

### 4.2 The web

- The **console**, by level (`console.error`, `warn`, `info`,
  `debug`): Firefox's and Chrome's own filters then work by level.
- A **ring in memory**: the last 512 records or 256 KiB, whichever
  first, behind `__DDI_DEBUG.log` and a "Copy the log" button on the
  crash page (the person copies it; nothing is sent). Never
  `localStorage`, never IndexedDB: nothing grows without a bound, and
  nothing outlives the tab.
- Levels from the address (`log=debug`, `log=ddi::chat=debug`, read
  on any route as the other testing parameters are) and from the same
  experimental setting.
- The release build's ceiling: `release_max_level_info` for every
  crate (section 3.1), so `debug!` and `trace!` cost no byte in what
  players download; a dev build keeps everything.

### 4.3 Workers and helper processes

- **The web's workers** keep answering with values; a worker that has
  something to log sends `{log: [{level, target, message}]}` in its
  reply and the page logs it with the worker's target
  (`ddi::worker::svg`). They link no logger of their own.
- **The video helper** stays as it is in the sandbox (FFmpeg at
  errors only, its stderr); the parent's `log_lines` becomes
  `log::warn!(target: "ddi::video::helper", …)` with the same bounds.
  The helper links no `log` backend: it has no file system to write to
  and no reason to grow.
- **The DanOni importer helper and source plugins**: their stderr tail
  keeps its bounds and becomes a `warn` record (target
  `ddi::importer`, `ddi::sources::<plugin id>`) when an operation
  fails, its text stripped of control and direction characters
  (`ddi_source_protocol::text` does it for their messages already) and
  cut. A plugin's text is untrusted and never formatted as ours.

## 5. A logging service: what sending logs off the device would mean

This is the sensitive part, and **nothing here is recommended for
building**: any record leaving a device is the maintainer's decision and
a change to `site/privacy.html` (and `site/terms.html` where it touches
them), in English and Japanese, before it ships.

What the game promises today (privacy note): Freeplay sends nothing
about the person or their plays; usage statistics are fixed values from
fixed lists behind a switch; error reports are scrubbed twice, bounded,
behind a switch, honor Global Privacy Control, and the app sends none;
the chat's report holds no token and no person's chat.

What a remote sink would have to honor, whatever it is:

1. **Opt-in, not opt-out**, and a switch of its own, Off by default,
   beside Send error reports. Freeplay must never need the network, and
   nothing may wait on the sink.
2. **What may never be in a record**: tokens, session cookies, grants
   and share tokens (`DDI_SHARE_TOKEN`, `online-session`, the
   `Authorization: Grant` value); any chat text or chatter's name; a
   person's Twitch id, login or display name; file paths under the home
   folder (and the home folder's name, which is often a person's
   name); song titles, artists, packs and file names from the player's
   library (the error reports' scrub already leaves some English words
   through, and says so); device fingerprints (`devices.rs`' ids);
   addresses (IP, invite links, share links, room ids beyond what the
   room's own session log keeps). Today's free-text lines hold several
   of these (`room: reading the room's song {song} ({share})`, `cache:
   keeping {path}`, `noteskin {key}: {path}: …`).
3. **Redaction at the source, not the sink**: fields are typed at the
   call site (`path`, `song`, `share`, `person` as their own kinds), so
   a remote writer drops or hashes them by kind; free text is scrubbed
   by `ddi_room::error_report::scrub`'s rules; the sink scrubs again and
   refuses what its scrub would change, as the error reports' server
   does. Redaction at the sink alone trusts every client.
4. **Sampling and rate limits** on the device (a session at most N
   records, a target at most M a minute) and at the sink (by the daily
   network mark the audience and error reports already use).
5. **Offline**: a bounded queue in memory, dropped on close; never a
   disk queue that grows, never a retry storm.
6. **Retention** written in the privacy note (the error reports' 30
   days and Workers Logs' 7 days are the precedents).

The categories, one or two examples each, named and not contacted:

- **The Worker itself**: a route that takes a scrubbed batch and
  writes it with `console_log!` into **Workers Logs** (already on,
  seven days, the same dashboard as the server's own lines), or with
  **Logpush** to storage of our own, or into a table of the Worker's
  own (as the error reports' examples are). Cheapest, one place, the
  same retention as the server's logs.
- **An OpenTelemetry (OTLP) collector**: self-hosted (OpenObserve,
  SigNoz, Grafana Loki behind a collector) or hosted (Grafana Cloud,
  Honeycomb), fed by `opentelemetry-otlp` from desktop or by the Worker
  forwarding. A vendor in the privacy note.
- **A hosted error and log service** (Sentry, Better Stack): SDKs
  that gather far more than the rules above allow by default (device
  context, breadcrumbs, IP); each default would need turning off and
  checking.

A middle way, if the maintainer wants anything: **a log attached to a
report the person sends by hand** ("Send this to the developer" on the
crash page or in Settings → General → Troubleshooting, showing what will
be sent first), the ring's last records scrubbed by the error reports'
rules. It is still a privacy note change.

## 6. Migration without disruption

### 6.1 Five call sites, before and after

With `log` (the recommendation). Targets are written `ddi::<area>`
rather than the module path so they read as areas and survive moves.

**A start log line** (`crates/desktop/src/songs.rs`, 38 such spans):

```rust
// before
crate::start_log::span("bundled songs' index read", crate::library::bundled)
// after: start_log keeps its API and its own timing; its line becomes a record
crate::start_log::span("bundled songs' index read", crate::library::bundled)
// …inside start_log::took:
log::debug!(target: "ddi::start", step, ms = d.as_secs_f64() * 1000.0; "took");
```

`start_log::on()` becomes `log::log_enabled!(target: "ddi::start",
Level::Debug)`, read once into its `OnceLock` (the filter is fixed at
the start), so the calls stay one load when off; `DDI_START_LOG=1`
stays as an alias the backend reads as `ddi::start=debug`, the
`[start 412.3 ms]` prefix becomes the line formatter's milliseconds
since the start. With `tracing` it would be
`let _s = tracing::debug_span!(target: "ddi::start", "bundled songs' index read").entered();`
and a layer printing a span's duration on close: the one place in the
code where spans already exist by hand.

**A chat line with a redacted shape** (`crates/chat/src/live.rs`,
`sample`, drained by `desktop/src/chat.rs`'s `LiveIo::report`):

```rust
// before (desktop, LiveIo::report)
eprintln!("{LOG_PREFIX} {line}");
report_line(line); // chat-report.txt
// after: the pure crate still keeps lines and samples as values;
// the shell logs each with a target, and the shape as a field
log::info!(target: "ddi::chat", line; "live");
log::debug!(target: "ddi::chat", sample:% = sample; "not understood"); // {why, shape}
```

`chat-report.txt` stays as it is (it is a report the person sends by
hand, worded for that) or becomes a writer that takes `ddi::chat`
records alone; `redact` stays in the pure crate, where the text is.

**An online link's reconnect** (`crates/desktop/src/online.rs`, the
socket's thread):

```rust
// before
eprintln!("{label}: nothing heard for {quiet:?}");
// after
log::warn!(target: "ddi::online", socket = label, quiet_ms = quiet.as_millis() as u64;
           "nothing heard: closing");
```

**A skin's Lua stop** (`crates/desktop/src/library/noteskins.rs` and the
web's `noteskins.rs`, the same rule on both shells):

```rust
// before (desktop) / (web)
eprintln!("noteskin {strike}: {why}");
web_sys::console::warn_1(&format!("noteskin {key}: {why}").into());
// after, both shells
log::warn!(target: "ddi::skin", skin = strike, why; "Lua stopped");
```

**A play's frame over budget** (`start_log`'s gaps, `shell.rs`'s pacing
fallback, the web's `perf.rs` summary):

```rust
// before
eprintln!("late pacing kept missing refreshes with its margin at its cap: \
           blocking frames ({} in flight) until …", self.pacer.in_flight());
// after: decided off the hot path (the pacer counts; the frame's end logs)
log::warn!(target: "ddi::pacing", in_flight = self.pacer.in_flight(); "late pacing falls back to blocking");
// per frame, only where asked (DDI_LOG=ddi::frame=trace), never formatted otherwise
log::trace!(target: "ddi::frame", ms = gap, update, layout, painter, present; "long frame");
```

### 6.2 The switches

`DDI_START_LOG` and `DDI_WINDOW_LOG` become **targets at `debug`**
(`ddi::start`, `ddi::window`), the variables kept as aliases the
backend reads, so the maintainer's habits and the documented recipes
keep working; `DDI_LOG` is the general switch. The chat's live lines
(`--mp-dev-chat live`) become `ddi::chat` at `info` while that flag is
on. Levels for us (a proposal, section 8):

- `error`: something failed that the player sees or that loses data
  (a play not kept, the GPU device lost, the history unreadable).
- `warn`: something went wrong and was handled (an image left out, a
  download retried, a skin's Lua stopped, a fallback taken).
- `info`: a fact of the run worth one line in the file (the run's
  build and devices, a room joined or left, a song shared, a socket
  reopened, the cache trimmed).
- `debug`: what is turned on to look into one area (the start's
  timeline, the window's states, the chat's live lines).
- `trace`: per frame, per message (each socket frame, each long frame,
  each texture uploaded). Never compiled into a release build.

### 6.3 Order of work, each step shippable alone

1. **`ddi-log` and the shells' init**, no call site changed: the backend,
   stderr and the console as writers, the ring, the capture for tests,
   `DDI_LOG` and `log=` read; `release_max_level_info` in the release
   profile. Risk: the dependencies' records appear for the first time
   (wgpu's warnings on desktop's stderr; the web's 11 KB brotli). Start
   them at `warn`, look at what comes, decide per crate.
2. **Desktop's file writer** behind the experimental switch, Off;
   rotation and the cache's kind. Risk: disk use and a thread; bounded
   as in 4.1.
3. **Desktop, one area a commit**: `room`/`online`/`share`, `noteskin`,
   `video`, `history`/`cache`, `start_log` and `window_log` (as
   aliases), `chat`. Each a sed-like change of `eprintln!("area: …")`
   to `log::warn!(target: "ddi::area", …)` with fields where the line
   had values. Risk: a line a test reads from stderr (only the
   instance refusal, which stays an `eprintln!`; checked by
   `tests/instance.rs`).
4. **The web, the same areas**, `console::warn_1` to `log::warn!`.
   Risk: none beyond the console's wording.
5. **The value seams** (1.4) logged by the shells with targets, the
   pure crates unchanged.
6. **The helpers' and plugins' stderr** as records (4.3).
7. **The lint** (6.4) turned on crate by crate as each is done.
8. The pure crates: never, unless a later need is decided.

**Tests**: the capture sink records `(level, target, message, fields)`
in a thread-local `Vec` a test installs and reads; tests assert on
records, never on stderr text, and never on times (the record's time is
the formatter's, not the record's identity; a test sink may leave it
out). A global logger is process-wide while tests run on threads: the
capture is per thread behind the one global logger, so parallel tests do
not see each other's records.

**What must stay out**: the audio callback (desktop's mixer already
keeps counters in atomics, `xruns`, `rerouted`, `failed`, and the main
thread reports them: that is the pattern), the judge and everything it
calls each input, the CPUs' and the battle's per-step code, the
renderer's per-instance loops, the decoders' per-frame paths. A record
there would be a format, a lock in the writer and maybe an allocation
when on; the rule is counters in the hot path, records at its edge. The
backend's own writers lock (the ring, the file channel) and that is fine
only off those threads.

### 6.4 Keeping new `eprintln!`s out

Clippy's `print_stderr` and `print_stdout` restriction lints, with
`allow-print-in-tests = true` in `clippy.toml` (tests' and studies'
prints stay allowed), turned on per crate once it has moved
(`[lints.clippy] print_stderr = "warn"` in that crate's `Cargo.toml`, or
`#![warn(clippy::print_stderr)]`): the output of section 1.2's third
kind then says so where it is written, `#[allow(clippy::print_stdout)]
// output: --seconds' report`, which is documentation in itself.
`disallowed-macros` in `clippy.toml` would do the same but for the whole
workspace at once, with no exemption for tests.

## 7. Recommendation

**`log` 0.4 with `kv`, a backend of our own (`ddi-log`), the release
build capped at `info` (`release_max_level_info`).** Why:

- It meets the three goals: five levels and targets; key-value fields
  at the call site; one global logger with writers the shells choose.
- It disrupts least: no new crate in either build, the macros every
  Rust developer knows, the call sites' change mechanical (6.1), and
  every dependency's records join ours by the same `set_logger`.
- It costs least: a disabled call is a load and a compare (3.2), a
  compiled-out call is nothing; the web grows by 11 KB brotli with the
  dependencies' info and above, about 0.2 %.
- It leaves the door open: if spans are wanted later, `tracing-log`
  turns every `log` record into a `tracing` event without touching a
  call site, and the call sites move to `tracing`'s syntax area by
  area.

**Runner-up: `tracing` with a subscriber of our own** (not
`tracing-subscriber`): spans would serve `start_log`'s 38 hand-made
spans, a room's stage, a play, and on the web the Performance panel
through a small layer of our own; winit's events would arrive. Why not
first: it is a second facade beside the one our dependencies speak, so a
bridge is always needed; its first call at each callsite registers it
(lock-free with one global dispatcher, not otherwise);
`tracing-subscriber`, which most of its comfort lives in, is 35 KB more
wasm than our own subscriber and, with `env-filter`, JSON and the
appender, 19 more crates in the desktop's check; and
nothing today asks for spans that `start_log` does not already give. If
the maintainer wants spans now, this is the choice, with our own
subscriber and `tracing`'s `log` feature off.

## 8. Decisions for the maintainer

Each with the suggested answer.

1. **Which crate?** Suggested: `log` with `kv` and a backend of our
   own; `tracing` if spans are wanted now.
2. **Spans?** Suggested: not now; `start_log` keeps its own. Revisit
   if a play's or a stage's timeline is wanted in the browser's
   profiler.
3. **Log files on desktop on by default?** Suggested: yes for the
   window run, `info`, five runs of 4 MiB in the cache folder's
   `logs/`, so that a player's "it went wrong yesterday" has something
   to look at; no file for utility runs and tests. (Off by default is
   the cautious alternative; it changes nothing the privacy note says,
   since the file stays on the device, but the note's "In the app,
   they stay in the app's folders" could name it.)
4. **Any remote sink at all?** Suggested: **no**. If yes, only a
   person-initiated "send this log with a report", scrubbed as error
   reports are, through the Worker into Workers Logs, Off by default,
   with a privacy note change first.
5. **The levels' names and meanings** (6.2)? Suggested: `log`'s five
   as defined there.
6. **Where does the switch live?** Suggested: `DDI_LOG` and the web's
   `log=` for developers; the experimental settings' screen for a
   player asked to help (level, file, open the folder); nothing in
   Basic or Advanced Settings.
7. **The release ceiling**: `info` (11.5 KB brotli) or `warn`
   (10.0 KB)? Suggested: `info`; the difference is 1.5 KB.
8. **Do the pure crates ever log?** Suggested: never the deterministic
   ones (chart, engine, room, battle-plan, msd, rating); session,
   shell, ui, library and noteskin on cold paths only, decided per
   case.

## 9. Not verified

- Firefox's and Safari's cost of a call (the wasm numbers are V8's,
  under Node's WASI, not the browser's main thread); the web variants
  were built and measured, never run in a browser.
- `emit`, `slog`, `logforth`, `fern` and `structured-logger` were read
  about, not built.
- Windows and Linux builds of any variant; the desktop variants were
  only checked (section 3.3), not run.
- The cost of the backend's file writer, the ring's lock under
  contention, and `env_filter`'s per-target lookup on an enabled call.
- How many records the dependencies emit in a real play once a logger
  is set (wgpu at `warn` should be quiet; not observed).
- No logging service was contacted or tried (by the brief's rule).
