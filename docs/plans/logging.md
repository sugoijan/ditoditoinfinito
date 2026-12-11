# Logging (round LG-1, 2026-12-07)

The first steps of the game's logging, as the maintainer decided on
2026-12-07 after the research note (`docs/research/logging.md`, round
LG): the `tracing` facade at the call sites, spans included, a subscriber
of our own (never `tracing-subscriber`, `tracing-appender` or
`tracing-web`), a log file on desktop, and the switches. No record ever
leaves the device: there is no remote sink, and no seam for one.

## The decisions (2026-12-07)

1. `tracing`, not `log`, at the call sites.
2. Spans now.
3. Our own subscriber, in `crates/log` (`ddi-log`).
4. Desktop writes a log file by default: the player's own window run
   alone, at `info`, one file a run, five runs kept, 4 MiB a file at
   most, in the cache folder's `logs/`. No file for a utility run, a test,
   an example or a `--seconds` run.
5. No remote sink at all.
6. Five levels:
   - `error`: something failed and the player sees it or data was lost;
   - `warn`: something went wrong and was handled;
   - `info`: a fact of the run (what started, what was chosen, what was
     found);
   - `debug`: turned on for one area to find out what it does;
   - `trace`: per frame or per message, never in a release build.
7. The switches: `DDI_LOG` (desktop), `log=` (the web's address), and the
   experimental settings screen (the level; desktop's file on or off and
   its folder opened; the web's last lines copied). Nothing in Settings'
   Basic or Advanced rows.
8. A release build's ceiling is `info` (`release_max_level_info`, for
   `tracing` and `log` both).
9. The deterministic crates never log: chart, engine, room, battle-plan,
   msd, rating, share-protocol, source-protocol, importer-protocol,
   dance-mat. Session, shell, ui, library and noteskin may later, at their
   edges; this round adds none there.

## What was built

### `crates/log` (`ddi-log`)

- The facade re-exported (`ddi_log::info!`, `warn_span!`, …): a call site
  names its target, `ddi::<area>` (`ddi::room`, `ddi::skin`); one without
  a target is its module's (`ddi_desktop::cache`), which the filter also
  counts as the game's.
- The subscriber (`lib.rs`): events with their fields, spans with theirs
  (recorded at their opening or later), entered and left per thread, a
  span's record made at its close with how long it was open, on the clock
  the shell installs (`Clock`: desktop's is the start timeline's origin,
  the web's `performance.now()`). One global dispatcher
  (`set_global_default`), installed once a process (`install`). A
  callsite's interest is decided by the filter and made again when it
  changes (`set_filter`), so a record left out costs a load and a compare
  at the call site (see "Measurements").
- The filter (`filter.rs`), one string, our own reader:
  `DDI_LOG=info,ddi::room=debug,wgpu=warn`. A bare level is the game's
  (`ddi`, `ddi::…` and the crates `ddi_…` alike); the dependencies stay
  at `warn` unless named (`wgpu=info`) or `*=LEVEL`; an item covers a
  target by whole segments (`ddi::room` covers `ddi::room::live`, never
  `ddi::room_store`; a name of one segment also its family's crates,
  `wgpu` covering `wgpu_core`, `filter::target_covers`, code review 3),
  the longest deciding; `off` turns one off; a bare path (`ddi::chat`) is
  that target at `trace`. Parts not understood (a bare word that is no
  level, `debgu`, among them) are left out and said once. The
  dependencies whose records name a file's path, or what is unique to one
  unit of a device, or whose warnings are about harmless content (a
  song's tags, round QL), are quiet unless named (`filter::QUIET`,
  `*=LEVEL` leaving them; see "What a record carries").
- The records (`record.rs`): see "What a record carries".
- The writers (`Writer`): `Stderr` (desktop; up to a level of its own and
  but the targets another writer shows), the browser's console by level
  (the web shell's), `Ring` (the last 512 records or 256 KiB, for the
  experimental screen and `__DDI_DEBUG.log`), the file (`file.rs`,
  desktop's), and the tests' capture (`testing.rs`: a thread's records
  for that thread's test alone, on a fake clock, `capture("info")`,
  `advance`).
- The dependencies' `log` records (`bridge.rs`): our own `log::Log`,
  through the same filter (the dependencies at `warn`).

### The file (desktop)

`ddi_log::file`: a thread of its own (`ddi-log-file`) fed by a bounded
channel (1024 records); a full channel drops the record and counts it,
never blocking the thread that logs, and the file says how many were left
out; a flush (the game quitting, the switch turned off) gives up within
half a second rather than wait for room. One run is one file,
`ddi-<YYYYMMDD>-<HHMMSS>-<process>.001.log` (UTC), continued in
`.002.log` and on past 4 MiB (a part takes one line at least); a part
that cannot be made is tried again every 5 s, its number kept, the lines
meanwhile counted and said in it. The five newest files are kept (20 MiB
at most), the oldest first by their run's second, then by when each run
was made; only names of exactly that shape are ours, nothing else in the
folder touched. The folder must be a real folder (never a link) and each
file is made new (never one there before, never through a link). A
line's control characters are escaped (`\n`, `\u{1b}`), and since round
LG3 the characters that turn a line's direction or break it where a
reader does (U+202A to U+202E, U+2066 to U+2069, the marks U+200E,
U+200F and U+061C, U+2028 and U+2029; `record::hidden`): no record
writes a line of its own, nor shows its words in another order. Its first lines: the app's version, the system
and architecture, the build's profile.

Where: `paths::logs_dir()`, the cache folder's `logs/`. The cache's cap
knows the name (`cache::plan::LOGS`) and neither counts nor removes it,
Clear now included: the logs are kept by their own rotation alone, so a
cap that is full of songs never takes the log that would say why.

Who writes one (`logging::file_wanted`): the player's own run
(`paths::is_players_run`), opening the window, holding the data folder's
lock (`instance::held`: a run that could not take it writes none), not a
`--seconds` run, and with the experimental settings' "Write a log file"
on (the default). A test, an example or a tool never writes one (they are
never the player's run); a utility run never holds the lock.

As JSON lines (round LG3): the experimental settings' "Log file as JSON
lines" (`log.json`, Off by default, `Settings::log_json`) or
`DDI_LOG_FORMAT=json` for one run writes each record as one JSON object
on a line (`ddi_log::json`: `time` in seconds since the run's start,
`level` in lower case, `target`, `spans` where any, `message`, `fields`
an object of numbers, yes or no and texts, a span's `took_ms`, `thread`
where named), the header `{"header":"…"}` and the writer's own lines
`{"note":"…"}`, in files ending `.jsonl` (`ddi-…-<process>.001.jsonl`),
counted with the plain ones among the five kept. The same records
redacted the same way, the same thread, queue, parts and rotation;
switching the form closes the file and opens a new one in the other. A
small writer of ours (`serde_json` is in desktop's tree, by the game's
settings and the room's protocol, never in `ddi-log`'s): every string
escaped as JSON says, the hidden characters above as `\u` escapes, a
number that is not finite as a text.

### Desktop (`crates/desktop/src/logging.rs`)

Installed first in `run()` (after `paths::players_run`, before
`start_log::init`): the filter `info`, `DDI_LOG` over it; stderr shows
`warn` and above (everything kept where `DDI_LOG` is set), so the
terminal is as quiet as before (the dependencies' warnings excepted,
which reached nobody before: winit's and wgpu's among them); the ring;
the timeline. gilrs is at the dependencies' `warn` but for gilrs-core's
devices' module, which is off (`ddi_log::filter::QUIET`; see "What a
record carries"). The places the ring
and the file write by their names are set (`logging::name_places`: the
cache, data and configuration folders, the home folder). Once the
settings are read (`logging::settings_read`) their level is followed
(unless `DDI_LOG` is set), the file opened where the run writes one, and
one info record says the run started (version, system, architecture,
build, video). The window's graphics adapter is one info record
(`ddi::gpu`: backend, the adapter's model, its kind, the driver's
version). A controller connected or gone is one info record each
(`ddi::pads`, `pads::tell_connected`, `tell_gone`) and the sound device
opened one (`ddi::audio`, `audio::tell_opened`; a device that will not
open a warning once, not every second it is tried again; a stream the
system moved to another device one more info record) (round DL, the
rule of 2026-12-08). `logging::flush` as the game quits.

The terminal's colors (round DL, the maintainer's wish of 2026-12-08):
where stderr is a terminal, `NO_COLOR` is unset or empty and `TERM` is
not `dumb` (`ddi_log::terminal::colors_wanted`, a pure function the
tests give its arguments), stderr's lines are colored
(`ddi_log::Stderr::colored`, `terminal::colored_line`): the time dim,
the level in its color (error red, warn yellow, info green, debug blue,
trace dim), the target and the spans dim, the message plain, each
field's name dim and its value plain, the thread dim; the columns where
the plain line has them, and the plain line byte for byte otherwise. On
Windows the console is asked to take escape codes first
(`ENABLE_VIRTUAL_TERMINAL_PROCESSING` through `windows-sys`, already a
dependency); where it will not, the lines stay plain. No crate: std's
`IsTerminal` and SGR codes (anstream would have added seven crates to
the desktop binary for what is forty lines here). The ring and the file
are always plain; the start timeline keeps its own lines.

The start's timeline (`start_log`, `DDI_START_LOG=1`) is now records:
a step an info event at `ddi::start`, a timed step (`start_log::span`) a
span with its `step`, written to stderr exactly as before
(`[start   412.3 ms] window made: 38.2 ms (thread)`) by
`logging::Timeline`; `ddi::start` is off unless `DDI_START_LOG=1`, and
each call still checks `start_log::on()` first.

### The web (`crates/web/src/logging.rs`)

Installed first in `start`: the filter `info`, the address's `log=` over
it (on any route of the page's first address, kept in `sessionStorage`'s
`ddi.log` for the tab's session; `log=` alone or `log=0` forgets it);
the settings' level followed once read. The records go to the console
by level (`console.error`, `.warn`, `.info`, `.debug`), to the ring
(`__DDI_DEBUG.log`: `filter`, `given`, `records`, `dropped`, `lines`)
and, only where `log=` was given, each span to the Performance panel's
timeline as a `performance.measure` from its opening to its close
(`<target> <name>`). The boot's preload makes two spans,
`ddi::boot song manifest` and `ddi::boot skins' index`.

### The experimental settings

Two entries in `experimental.toml`'s new group LOGGING: `log.level`
(kind `level`: error, warn, info, debug or trace; info by default; both
shells; the web's action "Copy the last lines", the ring's text on the
clipboard in the press) and `log.file` (desktop's "Write a log file", On
by default, stored as `Settings::log_file_off`; its action "Open the log
folder"); `Settings::log_level`; since round LG3 `log.json` (desktop's
"Log file as JSON lines", Off by default, `Settings::log_json`). The
screen shows the run's own switch
where it goes over the level (`DDI_LOG=…`, `log=…`) and the file written
now (`cache:logs/…`). The words are English data, as the screen's others.

### Call sites moved

One area a shell, each its own commit: desktop's cache folder's lines
(`cache: …`, `eprintln!` to `ddi_log::warn!`/`info!` at `ddi::cache`)
and the web's graphics lines (`web/screen.rs`: no graphics, wgpu's
uncaptured errors, a lost device, no text, a texture that did not decode;
`console::warn_1`/`error_1` to `ddi_log` at `ddi::screen`). The instance
refusal's line and every line a test or a tool reads stay as they were.

Round DL moved the rest of desktop's direct prints: 241 sites sorted
(the list, each site's kind, level and target, in the round's notes),
113 now records (81 warn, 13 error, 16 info, 3 debug: a target
`ddi::<area>` each, their facts as fields; paths through
`logging::relative`, songs by their library id, a share's failure
through `logging::share_said` (no title, path or address), an error's
web addresses cut to their host, `logging::without_addresses`, an API
request's path as its fixed words, `online::path_shape`), 127 program
output that stays a print (the `--…` reports and progress, usage and
argument refusals, `[ddi-chat]` lines, the instance refusal, test and
benchmark code) and one dropped: the battle's commitment lines, which
name players, are no longer echoed on stderr (since round QL a record
each naming no one, "an attack committed", below). The web's controllers and sound output are
records too (`ddi::pads`, `ddi::audio`, each said once).

### A quiet terminal for a player's run (round QL, 2026-12-11)

The maintainer's run as a player (his own window, no `--seconds`) ended
by printing the report the timed runs are read by: what it drew, the
theme, the input, the library, the sound, each preview decoded, each
menu line spoken, each play's announcer, movies and results. Two kinds
of line were in it, and each now has one place (the maintainer's
decision of 2026-12-11):

- **What happened during the run** (a moment: a preview decoded, a menu
  line spoken, a play's announcer and its lines' ends, its movies'
  counts, a play finished with its tiers and score, the results' line, a
  calibration measured, a replay checked, a battle's attacks) is a
  record, written where and when it happens, at `debug` in the area it
  is of, and printed by no run, `--seconds` included. Its one source is
  the record: a run that wants them passes `DDI_LOG`, as
  `DDI_LOG=ddi::play=debug,ddi::announcer=debug` (a play's judgments and
  what the announcer said), or the whole set,
  `DDI_LOG=ddi::play=debug,ddi::announcer=debug,ddi::audio=debug,ddi::video=debug,ddi::room=debug,ddi::history=debug,ddi::replay=debug`,
  or `DDI_LOG=debug` for everything of the game's. The play host keeps
  no list of lines any more (its `log` went; the pacing table's label is
  the last play finished, `Host::last_played`); the desktop's tests read
  the records through the logging's capture (`tests/common/said.rs` over
  `ddi_log::testing::capture`, which since finds no capture, rather
  than a destroyed one, for a record a thread-local's destructor makes
  as its thread ends: a GPU device's, as such a test ends).
- **The state the run ended in** (a snapshot: frames, theme, layers,
  input, library, announcers, audio, devices, the clock's samples, the
  pacing table) stays a print, byte for byte as before, and only for
  the runs that measure or test (`ddi_desktop::args::REPORTS`:
  `--seconds`, `--pacing-report`, `--fake-pad`, `--lose-device-after`,
  `--load-ms`; and `DDI_START_LOG=1`). A player's run prints none of it,
  and quits the same way (`Shell::on_exit` runs for every run). Its
  `theme:` line names the song shown, which a print may and a record
  never does.

No new area: `ddi::history` and `ddi::replay` were the play history's
and the replays' already, `ddi::room` the battle's.

| Record | Area | Level | Fields |
|---|---|---|---|
| song select's preview music decoded | `ddi::audio` | debug | `song` (`said::song`), `took_ms` |
| song select's preview music was not decoded | `ddi::audio` | warn | `error` (`said::other`), as the web's |
| song select's line said | `ddi::announcer` | debug | `line` |
| the announcer's sample said (Settings' sample) | `ddi::announcer` | debug | `line` |
| the announcer's sample was not played | `ddi::announcer` | warn | the web's, `kind` (`no sound`, `not read`, `not decoded`) |
| a play's line said | `ddi::announcer` | debug | `line`, `at_s`, `voiced_s`, `end_s` (context seconds) |
| the play's announcer | `ddi::announcer` | debug | `said` (a count), `dropped`, `not_decoded`, `not_in_the_pack` (lines) |
| a battle's moment told | `ddi::announcer` | debug | `moment` (its line), `how` (said, shown, not said), `said` (the line said for it), `at_s` |
| an attack's moment told | `ddi::announcer` | debug | `moment`, `how` (said, shown), `at_s` |
| the results' line said | `ddi::announcer` | debug | `lines` |
| the play's movies | `ddi::video` | debug | `decoded`, `shown`, `dropped`, `late`, `seeks` |
| the play's judgments | `ddi::play` | debug | `song`, `chart`, `tiers` (the six tap tiers' counts), `score` (as the results show it), `failed` |
| a calibration measured | `ddi::play` | debug | `mode`, `offset_ms`, `rounds`, `hits`, `misses`, `converged`, `applied` |
| a kept play's results shown | `ddi::history` | debug | `play`, `tiers`, `score` |
| the replay matches its play | `ddi::replay` | debug | `play`, `with_record` |
| an attack committed | `ddi::room` | debug | `from`, `to` (`you`, `a cpu` or `a person`, never a name), `at_s`, `shocks`, `first_s`, `delivered` |
| an attack on a CPU came after its song time | `ddi::room` | debug | `attack` |
| a stage's live part began | `ddi::room` | debug | `stage`, `streams`, `plan`, `reading_s`, `cpus` |
| the song clock and the room's disagree | `ddi::room` | debug | `gap_ms`, `within_ms` |
| the song clock is in step with the room's again | `ddi::room` | debug | `correction_ms`, `gap_ms` |
| the room lost the stage's live part | `ddi::room` | debug | |
| the room refused this play's stream | `ddi::room` | debug | |
| the seat watching the stage ended | `ddi::room` | debug | `end` (its kind) |
| an attack against this play refused | `ddi::room` | debug | `attack`, `fate`, `came_s`, `due_s`, `first_s` |
| an attack against this play taken | `ddi::room` | debug | `attack`, `shocks`, `spare_s`, `first_s` |

A line is said by the game's own name for it (`said::line`, `said::lines`:
`gameplay 100 combo`; StepMania's alias by the game's name; any other
folder, a sound's file or a person's words `another line`). Already
records before, and not said twice: a play restarted, quit or
interrupted (the session's "play ended", `outcome`), the movies turned
off for a play (its warning), a replay that differs (its warning), a
stage's outcome (the room's "the run reported"). Never records: a
stage's lines naming its players (the battle's development lines,
`Battle::take_log`, which the window now drops unread; the bots' own
live lines, `LivePlay::take_log`, stay `--mp-bots`'s program output, a
development tool's), and
calibration's settled line, the screen's words (its offset is the
record's `applied`).

### A play's records (round LP, 2026-12-09)

A play tells its story at `info`, a handful of records a play and never
one a frame, the same records from both shells through the same calls:
the session's at the play's edges (`ddi_session::play::records`: its
start and its end, made in `PlaySession::start` and in the tick that
ends it, nothing else in its tick), the shells' through
`ddi_shell::play_log` (a load watched part by part, `Load`; the frames
the play's view drew, counted in its draw and said once,
`PlayView::over`). A song is named by its library id
(`SessionConfig::song_id`, set by each shell), a chart by its index; never a
file's path, a title or a device's name. Times are host milliseconds
since the play was asked for (`at_ms`) and a part's own time where the
shell measured it (`took_ms`: desktop's load thread; the web's parts
come as messages, so it has `at_ms` alone).

| Record (target) | Level | Fields |
|---|---|---|
| chart read (`ddi::play`) | info | song, chart, layout, at_ms, took_ms |
| music decoded | info | length_s, rate_hz, at_ms, took_ms |
| skin ready | info | skin (a bundled skin's key, else `imported`), from (`load`, `built-in`, `stand-in`), at_ms |
| scripts ready | info | scripts (any that load), at_ms |
| pictures ready | info | shown, missing, at_ms |
| announcer ready | info | sounds (desktop: all of them; the web: those decoded by the play's start, the rest coming on behind it), at_ms |
| play loaded | info | song, chart, took_ms, not_read (the parts kept from the play before or with nothing to read) |
| a part of the play was given up | warn | part, kind (`stand-in`, `not loaded`, `not read`) |
| play started | info | song, chart, layout, ruleset, purpose (`play`, `autoplay`, `replay`, `calibration`, `stage`, `watch`, `scene`, `cpu`, `seat`, `playtest`), restart, rate, sample_rate, running, latency_ms, audio_offset_ms, visual_offset_ms, audio_calibrated and display_calibrated (where a device profile is known), pads, from_s, length_s |
| play ended | info | song, chart, outcome (`finished`, `failed`, `quit`, `restarted`, `interrupted`, `scene over`), watched, ran_s, song_s, clock_jumps (the audio clock re-anchored: the music stalled or skipped), latency_min_ms, latency_max_ms, inputs (kinds alone: keyboard, touch, pad) |
| play over | info | song, chart, frames, late_frames (an interval over 1.5 refreshes, `ddi_session::stutter`'s), worst_frame_ms, hand (its state where it played), hand_steps (`hand_load`'s), xruns (desktop's sound dropouts) |
| the dancing hand gave up | warn | kind (`stopped`, `unsupported`) |
| play kept (`ddi::history`) | info | play (its id) |
| the replay differs (`ddi::replay`) | warn | play, with_record, problems (`inputs`, `timing`, `score`, `not compared`) |
| frames paced (desktop, at the window) | info | pacing, in_flight, display_link |
| a movie gave way to the song's background (`ddi::video`) | warn | kind (`VideoError`'s, in a word or two; never what a decoder said) |
| the movies were turned off for this play | warn | reason (`dropped frames`, `decoder behind`) |
| a movie fell back to the software decoder (desktop) | warn | movie, from, kind |
| its Lua stopped (`ddi::skin`) | warn | skin (a bundled skin's key, else `imported`), cause (`clock`, `skin`), why (an imported skin's folders written `imported`) |
| its Lua rests for this play (`ddi::skin`) | warn | skin, cuts |
| the announcer's sounds were not read (`ddi::announcer`) | warn | kind (`not found`, `not opened`, `not read`, `not decoded`); on the web also announcer (ours by its key, else `imported`) and, for ours alone, file (`ddi_session::announcer::not_read`, round BT2) |
| the announcer's sample was not played (`ddi::announcer`, the web's Settings) | warn | announcer, kind (`no sound`, `not opened`, `no sounds`, `not read`, `not decoded`, `not played`, `left`) |
| its script stopped: its folders speak (`ddi::announcer`) | warn | announcer (ours by its key, else `imported`; `ddi_session::announcer::script_stopped`, both shells), stop |
| a sound was not read (`ddi::scripts`) | warn | kind (`not read`, `not decoded`) |
| the song's scripts stopped (`ddi::scripts`) | warn | why (the song's folder written `song:`) |
| a background is larger than the GPU allows: not shown (`ddi::play`) | warn | width, height, limit |
| a file was not read (`ddi::scripts`, the web: one its scripts name) | warn | what (`file`, `picture`, `movie`), kind (`not read`, `not decoded`) |
| the lyrics were not read (desktop) | warn | none |
| song select's preview movie failed (`ddi::video`, desktop) | warn | kind |

The movies' two lines were free sentences naming the movie's file
(`MovieShell::warn`, gone); they are records of the shared slots now,
the file and what a decoder said left out (`VideoError::kind`). The
announcer's, the scripts' sounds' and the lyrics' failures carried what
was said of the file, which names it (`gameplay ready/said.ogg: …`);
they say its kind alone now (a test: `play/voice.rs`, an announcer
whose sounds do not decode). Left as they were: a song's scripts' Lua
errors and notes (`ddi::scripts`, `why`, `note`: the Lua's own words,
its chunks named by their place in the song's folder, `song:BG/x.lua`
since round LG2, the pack's and the song's folders' names left out), the
video decoder's lines (said since round VF, `said::decoder_line`; since
round FU each written by the helper as FFmpeg's format alone, after its
component's name, the values a movie gave never in it: at the errors'
level demuxers still interpolate a file's own text, an `ffmetadata`
line, a Matroska mapping's name, an MCC time code rate,
`video/helper/src/log.rs`), its crash's
cause and its fall back's reason (the helper is given a movie as
`<id>.<extension>` and its bytes, never a path; the OS decoders' words
name none), the sound device's errors (the device's name, which a
record may carry). The shared play view's three warnings, once free
lines through each shell (`PlayHost::warn`, gone in round LG2), are
records of its own (the rows above). The web's replay check,
once `console.error`, is the shared record. A sample, one play run
headless on desktop (`crates/desktop/tests/play_log.rs`, its records
printed with `DDI_LP_SAMPLE=1`), its time column the capture's fake
clock:

```
INFO  ddi::play: chart read song=u-29982ce7a132caf9 chart=1 layout=dance-single at_ms=689.3 took_ms=1
INFO  ddi::play: music decoded length_s=108.4812 rate_hz=48000 at_ms=689.3 took_ms=673.4
INFO  ddi::play: scripts ready scripts=false at_ms=689.4
INFO  ddi::play: play loaded song=u-29982ce7a132caf9 chart=1 took_ms=698.7 not_read=skin,pictures,announcer
INFO  ddi::play: play started song=u-29982ce7a132caf9 chart=1 layout=dance-single ruleset=ddi purpose=autoplay restart=false rate=1 sample_rate=48000 running=true latency_ms=0 audio_offset_ms=0 visual_offset_ms=0 pads=0 from_s=0 length_s=108.48
INFO  ddi::play: play ended song=u-29982ce7a132caf9 chart=1 outcome=finished watched=false ran_s=104.1 song_s=103.3 clock_jumps=0 latency_min_ms=0 latency_max_ms=0
INFO  ddi::history: play kept play=001796826859926-673d5c0c
INFO  ddi::play: play over song=u-29982ce7a132caf9 chart=1 frames=0 late_frames=0 worst_frame_ms=0 xruns=0
```

(Headless, no view: no skin, pictures or frames.) The same play on the
web, a release bundle in headless Chrome opened on song select with
`log=info` (`__DDI_DEBUG.log`'s lines; 2026-12-09):

```
INFO  ddi::play: chart read song=beatucada chart=4 layout=dance-single at_ms=41
INFO  ddi::play: scripts ready scripts=false at_ms=52.1
INFO  ddi::play: pictures ready shown=1 missing=0 at_ms=116
INFO  ddi::play: skin ready skin=bundled:dance/infinito from=load at_ms=754.6
INFO  ddi::play: music decoded length_s=108.4747 rate_hz=48000 at_ms=1110.1
INFO  ddi::play: announcer ready sounds=47 at_ms=1113.4
INFO  ddi::play: play loaded song=beatucada chart=4 took_ms=1113.5
INFO  ddi::play: play started song=beatucada chart=4 layout=dance-single ruleset=ddi purpose=autoplay restart=false rate=1 sample_rate=48000 running=true latency_ms=37.3 audio_offset_ms=0 visual_offset_ms=0 audio_calibrated=false display_calibrated=false pads=0 from_s=0 length_s=108.47
INFO  ddi::play: play ended song=beatucada chart=4 outcome=finished watched=false ran_s=106.54 song_s=105.26 clock_jumps=2 latency_min_ms=5.3 latency_max_ms=173.3
INFO  ddi::play: play over song=beatucada chart=4 frames=6299 late_frames=57 worst_frame_ms=66.8 hand=active hand_steps=lighter
INFO  ddi::history: play kept play=001796831118169-dc96cec5
```

(The machine was busy with a build: the late frames, the clock's jumps
and the hand stepping lighter are that.) A quit says `outcome=quit`
and is kept; R twice says `outcome=restarted`, a "play over", and a
second "play started" with `restart=true`, without a load. The tests: the
session's start and end and each outcome (`play/tests.rs`), the shell's
parts (`play_log.rs`), the movies' warning (`movies/tests.rs`), the Lua's
cause (desktop's `library/noteskins.rs`), and a song read from a folder
of the test's own, its title a marker, played through desktop's host:
no record names a path, the home's folder or the title.

### The web's console lines (round LG2, 2026-12-10)

The web's last direct `web_sys::console` calls outside the logging's own
writer, 132 by round BT2's count (141 counted again, 17 of them the
skins' of Part A): 118 now records and one the shared play view's (`ddi_shell::play_view`), 21 kept as program output, 1
removed. Kept: what a testing parameter prints on purpose (`perf=1`'s
report; the fake room's and fake seat's lines; `mpfakechat`'s lines, its
`[ddi-chat]` ones and the global-emotes demo's; `lang=`'s refusal). Removed:
a stage's attack commitments on the console (`debug`), which name the
players, as desktop's round DL. The records follow their area's target;
two new ones, `ddi::library` (the song library's storage: another tab
holding it, a folder picked not kept) and `ddi::ui` (the UI core's
history entries). Each says what failed by its kind
(`ddi_session::said`), never a song's or a person's file (a movie's, a
script sound's, the lyrics', a take's, a zip's), a share's id or an
address's path. Said once where they could repeat: a script's sound
that would not play (a play), images decoded with the browser's default
colors (a page). Chatter is `debug` (an MP3's decode aligned, as for every sound of an announcer; a movie's probe, the choosers'
music analyzed, a ghost not found, the music not decoded ahead).

### Rooms, imports and what the review found (round LG3, 2026-12-10)

**Plugins' folders.** A folder in `plugins/` that is no plugin is said
as "a folder" (`ddi::sources`, "a folder in plugins/ is no plugin",
`problem` its kind alone): the maintainer's decision of 2026-12-10; an
installed plugin keeps its manifest's id. A plugin's refusal, failure
and stop are said by their kind and code (`sources::said`), never the
text the plugin wrote.

**A room** (`ddi::room`, `ddi_ui::state::room::records`), the same for
both shells and the bots (the room's client writes them):

| Record | Level | Fields |
|---|---|---|
| the room's link (a change of `LinkState`), the room's link ended | info | `state`, `from`, `close` (a socket's code), `how` |
| a ticket asked, a ticket had, a ticket refused | info | `audience`, `problem` (its kind) |
| the server asks for a newer game, the server is behind this game | warn | `status` |
| a command was refused | info | `refusal` (the rejection's kind), `why` |
| the match started | info | `players`, `cpus`, `stages` |
| a stage's song chosen, a stage's song | info | `stage`, `status` (its content's) |
| the stage loaded, the stage did not load, the stage's song tried again | info, warn, info | `stage`, `problem` |
| ready, entered the stage late | info | `stage`, `ready` |
| the start committed | info | `stage`, `players`, `sat_out`, `playing`, `why_not`, `lead_ms` (where the room's clock is known), `song_zero_ms` |
| the start canceled, the run reported, the stage's song ended, the stage confirmed | info | `stage`, `run` (its kind), `starters` |
| out for the match, the match interrupted (warn), the match closed, the pick changed hands, the room closed, removed from the room | info | `reason`, `ending` (kinds), `mine` |
| the stage forfeited, the stage's prompt left | info | `stage` |
| an upload's grant asked again, an upload started, an upload done | info | `upload` (stage, entry or spotlight), `n` |
| an upload's grant refused, an upload failed | warn | `upload`, `n`, `problem` |
| a song ahead: started, done, not done | debug | `entry` (the list's number), `listing`, `bytes`, `ms`, `problem` |
| the audience seat | info | `state`, `why`, `attempt`, `wait_ms` |

Never a person's name, login or id, a member's id, chat, an invite, a
room's or a share's id, a ticket, a grant, a session, a song's title,
file or key, nor an address's path beyond `said::api_path`. Nothing per
frame: a link's state where it changed, the room's events as they come.
Both shells' records of a stage's load say the song by `said::song` and
its failure by `said::load_failure`, a refusal by `refusal_words`.

**An import** (`ddi::import`, `ddi_ui::import_records`), written where
the report is received: the web's import of files or a folder
(`from=files|folder`), desktop's library scan (`from=library`) and its
URL import (`from=url`):

| Record | Level | Fields |
|---|---|---|
| an import finished | info | `from`, `songs`, `passed_over`, `problems`, `skins`, `announcers`, `removed`, `ms` |
| an import found | warn | `from`, `section` (passed over, with a problem, went wrong), `kind` (a finding's kind in words), `count` |
| an import found (desktop's library scan, `from=library`) | info | the same |
| an import found (the report's notes, `section="a detail"`) | debug | the same |
| an import failed | warn | `from`, `kind` |
| an import canceled | info | `from` |

A finding is said by its kind alone (`no music`, `refresh:
catalog_unreadable`: an importer's code where it is a plain word), one
record a kind with its count; never a pack's, song's or file's name.
What a routine scan finds is `info` and what an import the player started
finds a warning (round QL, `import_records::level`): desktop's library is
scanned at every start, nobody having asked, and finds the same each time
(a song without music, a folder not read), while files, a folder or an
address the player imports are said once, as they asked. The web has no
routine scan (its imports are all the player's, `from=files|folder`), so
its console shows no such line at every load, as before.

**What the review of the logging found** (the code review of
2026-12-10, its findings checked against this tree and fixed):

- A shared or room song's library id held its share's id
  (`shared:<share>:<n>`): every record says a song through
  `ddi_ui::said::Song` (`said::song(id)`), whose writing keeps
  `shared:<n>`, and the play's records take one where they took the id
  as text (`play_log::Load::new`, `Over::song`, the session's
  `records::Start` and `End`), so an id written raw there does not
  compile; a fetched song's `src:<16 hex>:<n>` is kept (a hash of a
  source's and an item's ids, which opens nothing). The ring and the
  file write any `shared:<share>:<n>` left `shared:<n>`
  (`ddi_log::redact`, the last net; nothing else of that shape).
- A share's failure named the title, file and folder it failed on:
  `said::share_error` says its doing and the error's name
  (`said::other`: the words before the first colon where they are a
  plain phrase, else "failed"), and an answer that did not read without
  serde's quote of it. The screen's words are unchanged.
- The web's IndexedDB read named its key: it says its store.
- Desktop named files and folders the web named none of (a room's
  song, the editor, a new song, its store's folders, a room's and a
  share's id): said as the web says them, a store's folder `cache:rooms/…`.
- `said::js_error` let out what followed an unbalanced `)`: a
  `JsValue("…")` ends at its closing quote, any other at the text's end.
- A failing script sound was said each frame on desktop: once a play,
  with a count, as the web.
- Desktop's "the play was not kept" and "a play was not removed" wrote
  the store's error whole: said through `said::other`, which keeps an
  I/O error's own words (`Permission denied (os error 13)`) and nothing
  before them that is no plain phrase.
- An imported announcer in a folder named `bundled:…` passed for ours:
  its key's prefix is made `bundled_`.
- `skin_text` rewrote a skin's name only before a `/`: also at the end
  and before other characters.
- Direction controls in a record: escaped (above).

Left as they are, and noted: `redact` matches a Windows path only as
the shell wrote it (another case or separator is not matched), and a log
file's name is reused where the switch is turned off and on within one
second (the second open fails, `create_new`, and the run writes no file
until the next change).

### Who may say what (round S6C, 2026-12-10)

**The census.** `crates/log/tests/census.rs` reads every `ddi_log::` call
under `crates/desktop/src` and `crates/web/src` as text, and each value
it writes by `%`, `?` or `{}`: a value is a `said` function's result (a
function of a module named `said`, a `said()` method, desktop's
`logging::relative`, the web's `logging::js`), or it is listed there
with why it may be written as it is (a number, a kind, a device's words,
a test's own), or it is text no `said` function says yet. A value of
none of these fails the test, and so does a listed one no longer
written. The count when it was made (2026-12-10, at `39f3c2717`): 261
values, 127 said; of the 134 others 12 numbers, 36 kinds, 30 a device's
or a driver's words, 2 a test's own and 54 text.

**One word for what is said.** Every `said` function (`ddi_noteskin`'s,
`ddi_ui`'s, `ddi_session`'s, one module re-exporting the one before)
returns one type, `ddi_noteskin::said::Said`: words a record may carry,
opaque, written by `%`. Who makes one of words decides what a record
says, so `Said::decided` is made in the `said` modules alone and in the
two shells' `logging` (desktop's `relative`, a path by its place in the
game's folders; the web's `js`, a browser's value by its error's name);
the census fails a `Said::decided` anywhere else. `Said::ours` takes the
game's own fixed words (`"built-in"`, `"nothing found"`) and anyone may.
Nothing a record said changed with it.

**Written once.** A record both shells write is written by one function
both call: a skin's, a song's scripts', a chat's emotes', the choosers'
music's in `ddi_shell::records`, the play history's beside the play's in
`ddi_shell::play_log`, a room's in `ddi_ui::state::room::records` (a
refused stage outcome or forfeit and a lost prompt said by
`ddi_session::battle`'s one report). What a shell alone knows comes in
said (its error by its own `said` function). Where the two copies had
drifted apart, the one record takes the level these rules give and the
fields of the copy that said less: a play not kept and the history not
read are `error` on the web too (data lost, the player sees it); a
script's sound not played no longer says desktop's count; desktop's
errors for those, the choosers' music and a stage's song not prepared
are said by `ddi_session::said` (`other`, `without_addresses`) as the
web's are by `js_error`. Left as two on purpose: a controller's
connection (desktop says what its reader knows of a pad, the web the
browser's id), a movie's fall back to software (desktop names the
movie of several and its OS decoder, the web the browser), the room
songs deleted (desktop's one cache folder, the web's rooms counted in
its store) and `wgpu` (each shell's graphics target, `ddi::gpu` and
`ddi::screen`). The census reads `ddi_shell::records` with the shells.

### The last unsaid words (round LW, 2026-12-10)

The census' text went to zero (at `871ae82d1`: 220 values, 117 said;
of the others 7 numbers, 27 kinds, 30 a device's words, 2 a test's and
37 text; after: 156 said, 7 numbers, 27 kinds, 28 a device's, 2 a
test's, no text). `no_value_is_text_any_more` holds it there: a new
value is said through a `said` function, never listed as text. New
words:

- `said::io` (`ddi_ui::said`, re-exported by `ddi_session::said`): an
  I/O error by the system's own words and number where the system made
  it, else its kind in the standard library's words; never what a
  program wrapped in it. A thread not started, a file not written, the
  plays not moved, the instance lock, the session not kept.
- `said::json`: a JSON reader's error by its kind and place (`not JSON
  at line 3 column 9`), never what it quoted (desktop's settings file
  unreadable).
- `ddi_noteskin::said::file` (also `ddi_ui::said::file`): a file someone
  named by its kind alone (`a .png file`, `a part of a .svg file`); and
  `said::skin_file`: a skin's file by its path in the game's own skins'
  folders, an imported skin's (or a path that leaves its folder) by its
  kind. The three records of a skin's files (`ddi_shell::records`'
  `skin_parts_unread`, `skin_too_large`, `skin_image_unread`) take the
  skin's key and say the skin, the file and the reader's words
  (`skin_text`) themselves; their error was a `&dyn Display` the census
  took for said.
- Written as what they are: an emote sample left out says why by a
  kind of `ddi_chat::picture`'s own (`Left`, its word no longer in it)
  and its file by its kind; the web's movie trial lines are
  `&'static str`.
- Through the words that were there: the shells' own errors by
  `said::other` (the editor, the history's store, the window's state,
  the studio's draft, the browser or the log folder not opened, the
  imported skins not read on the web, a texture not decoded), the
  bundled skins' fetches by `js_error`, the choosers' music's song by
  `said::song`.

Values that changed (target, level, message and field names as they
were): every one above; the ones whose words could name a file or a
person were the skins' files (an imported skin's file names and any
path out of its folder), a web texture's (`no file <stored path>`),
desktop's settings file's JSON error, the emote samples' word, and the
shells' wrapped errors. The device values were read once more by the
rule of 2026-12-08, each kept with its reason beside it in the census;
desktop's thread not started was an I/O error (said), the web's texture
error was a stored file's path (said), the web's movie lines the game's
own words (a kind), and desktop's GPU device not made after a loss is
wgpu's words (a device's, as the others).

Noted then, done in round VF: the census counts a value given bare
(`n = count`) as it counts one written by `%`, `?` and `{}`, each read
and listed with why (numbers and yes or no, the game's own fixed words,
a device's and the build's facts, a test's own); desktop's "the decoder
said" writes the video helper's FFmpeg lines through
`ddi_session::said::decoder_line`: FFmpeg's own words kept, a path or a
file's name left out with the words about it back to FFmpeg's
`[component @ 0x…]` and on to the `:` that ends the name, quoted spans
and words beyond printable ASCII left out, 200 characters at most.

### The targets

| Target | Area |
|---|---|
| `ddi::play` | a play's load, outcome and pictures; the prompt and the results made |
| `ddi::history` | the play history: kept, judged again, removed, a ghost |
| `ddi::replay` | a replay compared with its play |
| `ddi::skin` | skins: their load, Lua, images, the SVG workers |
| `ddi::scripts` | a song's scripted backgrounds |
| `ddi::video` | movies and their decoders |
| `ddi::audio` | sound devices, decoding, previews and samples |
| `ddi::screen` | graphics, the canvas, faces and text |
| `ddi::announcer` | announcers and their scripts |
| `ddi::studio` | the announcer studio |
| `ddi::editor` | the chart editor and new songs |
| `ddi::library` | the song library's storage (the web) |
| `ddi::share` | songs shared by link |
| `ddi::room` | rooms: their link, refusals, tickets, stages, uploads, songs ahead and the audience seat |
| `ddi::import` | imports: the web's, desktop's library scan and its URL import |
| `ddi::online` | the server's HTTP and sockets |
| `ddi::chat` | the chat behind a play and its emotes |
| `ddi::chooser_music` | the choosers' music |
| `ddi::ui` | the UI core (the web's history entries) |
| `ddi::pads` | controllers |
| `ddi::cache` | desktop's cache folder |
| `ddi::sources` | song source plugins |
| `ddi::boot`, `ddi::start` | the web's loader, desktop's start |
| `ddi::gpu`, `ddi::window`, `ddi::pacing`, `ddi::instance`, `ddi::log`, `ddi::ratings`, `ddi::settings`, `ddi::shell`, `ddi::thread` | desktop's window, frames and run |

## What a record carries

`Record` (`crates/log/src/record.rs`): `time` (since the run's clock's
origin), `level`, `target`, `spans` (the names of the spans around it,
the outermost first), `message`, `fields` (each a name and a value: a
signed or unsigned whole number, a number, a yes or no, or a text),
`kind` (an event, or a span with how long it was open) and `thread` (a
thread's name where it is not the main one). The file's and stderr's
line: `  12.345 INFO  ddi::room>stage: joined n=4 took=1.2ms (thread)`.

What a record must never carry, at any level: a person's name, account,
session, token or sign-in code; a room's invite; chat text; what is
unique to one unit of a device (a serial number, a Bluetooth or other
hardware address); a home folder or any path outside the game's own
folders (desktop writes a path relative to its cache, data or
configuration folder, `cache:logs/…`, through `logging::relative`, and
nothing at all of one outside them); a song's file path (a library id
instead); the name a person gave a thing they imported (round LG2, the
maintainer's decision of 2026-12-09): an imported skin or announcer is
`imported` in every record, the game's own by its key, through one
helper a kind (`ddi_noteskin::said::skin`, `said::skin_text` for what
its Lua or its load said, `said::load_error`;
`ddi_session::announcer::said_announcer`), and a song's scripts' words
name its folder `song:` (`said::song_text`). What failed is worded
for both shells by `ddi_session::said` (round LG2): an error's web
addresses cut to their host (`without_addresses`), a browser's error
value (`JsValue`) by its error's name alone, never its message or stack,
which may name a person's file or carry an address (`js_error`; the web's
`logging::js` for a value), a share's failure by its kind
(`share_error`), an API request's path as its fixed words (`api_path`),
a song's load by its kind, never the file or folder (`load_failure`; the
web's `LoadError::said`), a replay's refusal with no imported skin and no
file (`refusal`). Since round LG3 that module is `ddi_ui::said`
(`ddi_session::said` re-exports it, so the room's client says the same):
a song's library id without a share's id (`song`), any other failure by
its plain context and its error's name (`other`); since round LW an I/O
error by the system's words or its kind (`io`), a JSON error by its kind
and place (`json`), a file someone named by its kind (`file`; a skin's,
`ddi_noteskin::said::skin_file`).

Devices (the maintainer's decision, 2026-12-08, revising the rule of
round LG-1): a record may carry a device's product name, its kind, its
vendor and product numbers and its settings (a controller's name, a
sound device's name, rate and latency, a graphics adapter's model and
driver). A device's name may happen to hold a first name ("Jan's
AirPods"): that is accepted, and the experimental settings say so to
the player beside "Write a log file" (and, on the web, once "Copy the
last lines" is done): the log names your devices, read it before
sending it to someone.

What the records carry: the app's version, system, architecture, build
profile and video feature; the graphics backend, adapter model, device
kind and driver version; a controller connected or gone (`ddi::pads`:
its slot, its name as the system gives it, its vendor and product
numbers, where its mapping comes from and its numbering; the web: the
browser's `id` of it), never gilrs's uuid; the sound device opened
(`ddi::audio`: desktop's host, device name, rate, channels, buffer, how
the clock reads it and its nominal latency; the web's rate and two
latencies where they change); the log file's path in the cache folder;
`DDI_LOG`'s parts not understood; the start timeline's steps (as before,
stderr; an image decoded named by `images::shown`: the game's own by
name, a file by its place in the game's folders, a zip's entry or a
fetched song's file by its kind alone); the cache's counts and sizes and
the kind of an I/O error; the web's graphics failures as wgpu and the
browser word them.

The dependencies' records are nobody's call sites (code review 3, their
log sites read in their sources): fontdb, cosmic-text and
fontconfig-parser warn with a font file's or a configuration's whole
path, usvg with an image's address; resvg's warnings name none, but its
errors and theirs neither, so the five are kept to their errors
(`filter::QUIET`, unless named). rfd's errors name a picked file's
address: off unless named. gilrs's and gilrs-core's sites were read again
for the revised rule (gilrs 0.11.2, gilrs-core 0.6.8): gilrs's warnings
name a mapping's SDL id (the bus, vendor and product numbers and the
version: one model's, never a unit's), a mapping's name and the platform,
so gilrs is at `warn` as the other dependencies; gilrs-core's module that
reads the devices, `gilrs_core::platform::platform::gamepad` (one path on
every system), prints on macOS the system's whole description of a
device (`{device:?}`) and its location id, which for a Bluetooth
controller is made from its hardware address, and on Linux a device
node's path; it stays off unless named, as does its force feedback's
module (`gilrs_core::platform::platform::ff`: on Linux its errors print
the device node's file, a path; the game asks for no force feedback).
gilrs-core's other lines (Windows' gamepads) name a slot's number and an
error.
Symphonia's were read for round QL (0.6.1, every crate the game links):
`symphonia_metadata` warns of a music file's tags alone (an ID3v2 frame
skipped or its padding, a malformed Vorbis comment, a FLAC cuesheet
clamped) and `symphonia_core::formats::probe` of trailing tags skipped
for an error and of junk skipped before the stream; the sound is as it
should be, and a player's terminal said it at every such song. Both are
kept to their errors (`filter::QUIET`, unless named: the probe's errors,
a file it could not read, still show). Its formats' and codecs' crates
stay at `warn`: an Ogg page's checksum or a discontinuity, an MP3
frame's header or its main data, a FLAC frame lost say the sound may be
wrong (the MP3 reader's "unexpected Xing tag" is harmless but beside
them, in the same module, so left). symphonia-format-riff, the Vorbis
and PCM codecs and symphonia-common log nothing to quiet, nor do the
other decoders the game links (rubato without its `log` feature,
rusty-opus, ogg).
wgpu, naga, winit, the rest of symphonia, ureq and tungstenite stay at
`warn`.

The backstop for what nobody read (`ddi_log::redact`): the ring and the
file keep a record with the game's folders written `cache:`, `data:` and
`config:` (as `logging::relative` writes them) and the home folder `~`,
in its message and its text values, a dependency's record or ours, a
place matched by whole names (`/Users/jan` is not `/Users/janet`);
stderr shows the record as made, as a developer's terminal always did.
The web has no folders to name; its ring takes the same path.

## Measurements

Taken 2026-12-07 on the maintainer's Mac (Apple silicon), the machine
shared with other builds.

The web's release bundle (`trunk build --release`, the app's wasm):

| | raw | brotli -q 11 |
|---|---:|---:|
| before (19abd1c43) | 16,554,739 | 5,227,096 |
| with the logging, ceiling `info` | 16,636,302 (+81,563, +0.49%) | 5,251,304 (+24,208, +0.46%) |
| the same, ceiling `warn` | 16,632,407 (+77,668) | 5,245,849 (+18,753) |

So the subscriber, the filter, the writers and the bridge are about
80 KB raw and 19 KB compressed; the `info` records kept in a release
build (ours and the dependencies') about 4 KB more raw, 5 KB compressed.
`check-boot` passes: index.html 12,425 bytes gzipped of 12,552.

Round LP's records (2026-12-09, the same build, the app's wasm, gzip -9
as the page is served without brotli):

| | raw | gzip -9 | brotli -q 11 |
|---|---:|---:|---:|
| before (633e5634b) | 16,755,187 | 6,971,268 | 5,286,494 |
| with a play's records | 16,767,295 (+12,108, +0.07%) | 6,976,208 (+4,940) | 5,291,239 (+4,745) |

`check-boot` passes: index.html 12,416 bytes gzipped of 12,552.

A call (release, best of five runs of 2,000,000 or 200,000; a writer
that does nothing):

| | native (aarch64) | wasm32 (Node's WASI) |
|---|---:|---:|
| an empty loop's turn | 0.38 ns | 1.11 ns |
| `info!` left out by the filter | 0.38 ns | 2.14 ns |
| `debug!` compiled out | 0.33 ns | 0.41 ns |
| a dependency's `log::info!` left out | 0.50 ns | 2.12 ns |
| `info_span!` left out | 1.46 ns | 4.30 ns |
| `warn!` kept, two fields, to a writer | 121 ns | 167 ns |
| a dependency's `log::warn!` kept | 139 ns | 171 ns |
| `warn_span!` opened, entered, closed | 208 ns | 295 ns |

A record left out costs nothing measurable; one kept costs a tenth to a
third of a microsecond before the writers, which is why the hot paths
never log.

Build times (desktop's `cargo check`, then `cargo build`, then the web's
release build, each cold in a target folder of its own): 456 s, 1,946 s
and 1,974 s before, 151 s, 288 s and 465 s after; the load average was
130 to 140 during the first and 11 to 40 during the second, so the two
say nothing about the logging's own cost, which is two small crates.

## Later rounds

Rounds LG2 (the web's console lines, imported things by no name) and
LG3 (rooms and imports as records, the review's findings, the file as
JSON lines) are done. Next in the maintainer's order: the web's error
reports fed from `error` records rather than their own calls, and spans
over a room's stage. Noted for then: `redact`'s matching of a Windows
path in another case, and a file name reused within a second.

The privacy note says the log file since 2026-12-08 (its "Playing
alone" part, the page and the Credits' fold, English and Japanese, the
maintainer's approved wording): keep it in step if the file's place or
its five runs change.
