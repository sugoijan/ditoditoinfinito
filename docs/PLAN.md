# DitoDitoInfinito — research summary and plan

A DDR-style rhythm game (genre term: 4K VSRG, four-key vertical scrolling
rhythm game) written entirely in Rust. Browser first (wasm, Trunk,
GitHub Pages at `https://sugoijan.dev/ditoditoinfinito/`), and a desktop
app built from the same code (from source; no packaged release yet), with
the gameplay core shared unchanged between both.

Status (2026-12-11), phase by phase (the table in section 5):

- Phases 0–7 done: the scaffold, the core, the web platform, the MVP, format breadth,
  import and storage, layouts and Dancing☆Onigiri, input devices.
- Phase 8 (presentation) partial. Open: the generative backgrounds'
  decision and documentation (`plans/phase-8-gaps.md`, step 6; the dusk
  sky their default since 2026-12-05, decision 126);
  StepMania 3.9 formats' movie layers draw nothing; AV1, movie audio and
  MP4 through WebCodecs are not built (known gaps, "Audio and video").
- Phase 9 (UI core and desktop) in progress. Done: the UI core, our
  theme and start menu, desktop parity (steps 7.0–7.9), the OS video
  decoders on macOS and the sandboxed FFmpeg helper, the packaging
  scripts and the release workflow; since 2026-11-25 the desktop window
  opened as it was left (2026-11-28), the cache folder kept to a size
  (2026-11-28), the app opening under a loader as the web's does (round
  DS-A, 2026-12-03 and 12-04, decision 127) and a log file (decision
  119). The workflow has never run (no
  version tag), and the first desktop release is on hold (the
  maintainer, 2026-11-25). Left: the maintainer's hardware checks
  (loopback, key timing, a controller), a whole fullscreen song under
  late pacing again, Windows (Media Foundation's runtime validation, the
  video helper's build, gilrs's 8 ms polling), the instance lock's
  dialog seen on Windows and Linux, the restored window and the opening
  run on Windows and Linux (`plans/desktop.md`, `plans/packaging.md`);
  the Linux package's glibc baseline moved with `ubuntu-latest` (section
  5, "Below these, later").
- Phase 10 (later) partial. Done: replays and the ghost, importing
  plays, FFR levels, more rulesets, a chart editor (two minor items left,
  `plans/editor.md`, "Left"). Left: music rate as a player option (the
  engine's clock and DDI's windows take a rate, `ddi::at_rate`; no
  setting offers one), FFR levels' timing against a real level's music.
- Multiplayer (since 2026-11-10; not one of the original phases): CPU
  practice, private online rooms on the private server, live stages with
  attacks, the audience, the host's Twitch, a room's own songs and
  choosing them as a group, each player's own chart under Adaptive,
  a stage's battle plan made by the server; room model revision 25
  (2026-12-01). Its own section below section 5's table,
  "Multiplayer", and its decisions, 85 onward.
- Beyond the plan's phases: DDI, the game's own ruleset, the default
  (decision 83); the UI in English and Japanese (decision 82; Japanese
  shipped 2026-11-17, reviewed by agents only); announcers, with a
  built-in one on by default (decision 81); chart ratings and a skill
  radar (decision 84); the CPU player; the dancing hand; touch controls;
  favorite songs; controller hints; since 2026-11-25 Settings in place
  of Options, at two levels, Basic and Advanced, with the choices shown
  side by side and an experimental settings screen (decisions 123 and
  124); song sources on desktop, "This computer" and native plugins
  (decision 122); the play history screen; the logging (decision 119).

What comes next is the maintainer's list in section 5, "What comes
next" (2026-11-25), with its status notes as of 2026-12-11.

The paragraphs below are dated records of earlier states, kept as they
were written.

Status (2026-10-21): phases 0–3 done and deployed (scaffold, chart
importers, engine, web platform, renderer, song select, options, credits,
four bundled OutFox Serenity songs), phase 4 (format breadth), phase 5
(import and storage), phase 6 (layouts as data: StepMania `dance-solo`,
`dance-double` and pump's single, half-double and double with ticked
holds; Dancing☆Onigiri works in 5, 7, 9A and 9B keys with their own
rules, colors, speed and lyrics as options) and phase 7 (gamepads,
bindings, touch lanes; WebHID left out) done, phase 8 partial (play
options, note color schemes, song backgrounds, image background changes
on both layers and background videos done; imported StepMania noteskins
with their Lua (on `lunita`, our hardened fork of piccolo), 3D models and
StepMania 3.9 and OpenITG skins, drawing every built-in layout, with a
preview; bundled ones: Infinito, the default SVG skin, Delta, Alpha-Arrows,
Dake, Peter Lawrence's CF_CHROME,
CF_VIBRANT, CF_ALLOY and Peters-DDR (3D arrows and raster center; Vivid / subdivision colors)
and `DanOni`; since 2026-10-25 a skin may draw its elements as components
of its SVG, posed by bindings on the engine's clocks and painted by its own
WGSL materials (decision 65, in progress). Infinito, developed as Spiral Base and then Dito,
uses components for taps, receptors, holds, rolls, lifts and hit effects,
and actors for adjacent-lane mine electricity (`assets/noteskins/dance/Infinito/`);
Dancing☆Onigiri's back and mask layers; StepMania's
named background effects and transitions, and scripted backgrounds'
first slice (`default.lua` folders, foregrounds too) since
2026-10-21; announcer packs since 2026-11-03, decision 81), phase 9 in progress (the
UI core, our theme with a start menu, and the desktop shell at parity
with the web; left: hardware checks, Windows, packaging), phase 10
partial (replays and the ghost, importing plays, FFR levels, more
rulesets, a first chart editor); per-phase status in the roadmap
(section 5). What both shells do lives in shared crates (`session`,
`shell`, `ui`), so a shell keeps only its platform's code.
DanOni URL imports (2026-10-19): the `danoni-importer` feature, on by
default for desktop since 2026-10-21 (never built for the web or
Windows), exposes desktop URL import through a packaged native helper and
framed IPC, with the ordinary SSC/Opus library handoff. The helper and SDK
share the root workspace/lock; the pinned generated Ruffle worker remains
separate. Browser URL import remains separate. See decision 51,
[the build contract](plans/danoni-importer.md) and
[the integration notes](research/danoni-desktop-integration.md).
Background continuity (2026-10-20): song select, pre-start and play share
an encoded Gaussian base. The prompt introduces softly blurred framed
content; Start finishes sharpening it without delaying audio. The play's
base follows current images/videos and layer crossfades. Both shells share
visual geometry/progress, with static filters cached and reduced motion
settled immediately ([theme transition](plans/theme.md#into-the-song-2026-10-20)).
Players import their own simfile packs (folder, zip or drag and drop; `.sm`,
`.ssc`, `.dwi`) into IndexedDB, edit a per-song offset on the results, and
Ogg Vorbis decodes in wasm where the browser cannot. Calibration runs on the real gameplay path (generated 120 BPM chart
with a click per note) and converges: each batch of 8 hits whose mean error
is significant (|mean| > 2σ/√n) is applied as a temporary correction, and the
test ends once 16 residual hits are within noise (`crates/engine/src/calibration.rs`,
`crates/web/src/calibration.rs`). Guided order: arrows only (muted, saves to the
visual offset), sound only (arrows hidden, any key, saves to the audio
offset), then a combined check. The two offsets are separable because the
audio offset moves judging and rendering together. Immediate fail
blanks the field and fades the music. A debug overlay (options) shows backend,
FPS, frame time, output latency, clock drift and timing-error statistics.
Offsets are stored per device profile (`ddi_platform::DeviceFingerprint`:
audio path from sample rate and latencies, display from screen size and DPR;
the measured refresh rate is shown but not part of the key because
variable-rate panels change it); an unknown device prompts to calibrate at
song start, and device changes mid-play are flagged on the results. Receptor
snap draws a note exactly on the receptor in its closest frame.

Options follow-up (2026-10-18): note colors and songs' own colors now
sit under Arrows, shown for Dito and Built-in only. A future noteskin
parameter mechanism should let skins declare controls and defaults,
persist values per skin and share them between preview and play. Dito's
color variants would use it first; retiring the visible Built-in choice
can follow once Dito covers its needs, keeping procedural arrows for
fallbacks. Done 2026-10-21 (decision 56, `docs/plans/skin-parameters.md`):
skins declare parameters in their metrics, kept per skin, read by their
Lua and shown under Arrows for the chosen skin; Dito's colors, songs' own
colors, explosions and a lighter drawing are its parameters, and the
Built-in choice is Dito's lighter drawing. Replaced 2026-10-25:
Infinito is now the SVG skin authored as Spiral Base and then Dito, with onigiri, mine shape,
receptor fill and hit-effect controls. The old Dito art, its color variants
and the Lighter control are retired; procedural arrows remain an internal
fallback (Infinito's shapes made light since decision 80). The new skin offers Vivid (default), Rainbow and Flat through its
own holographic-flow material: song seconds evolve the pattern independently
of its synchronized palette phase. Long-note waves also evolve on seconds,
separately from their palette cycle and roll pulses, with charge stages
independent of the color choice. Saved Dito / Spiral Base selections and controls migrate to Infinito.

Song-list follow-up (2026-10-20): pack covers appear on headers, browsing
expands one pack at a time, and both shells persist the last open pack,
song and chart across launches. Search shows all matching packs and stays
per session without replacing the saved browsing position. Desktop
restores imported songs when its asynchronous library scan supplies them.

Detailed research with sources lives in [`docs/research/`](research/):

- [`multiplayer.md`](research/multiplayer.md) — exploration started 2026-10-26: accuracy-centered survival, battle royale, generated challenges and synchronization tradeoffs; reference comparisons and simulation scenarios. A [provisional battle design](plans/multiplayer.md) began 2026-11-08, including announcer event contexts; balance and implementation remain open.
- [`formats-sm-ssc-dwi.md`](research/formats-sm-ssc-dwi.md) — StepMania `.sm`/`.ssc` and DWI formats, timing semantics, existing parsers, test fixtures.
- [`formats-ffr-danoni.md`](research/formats-ffr-danoni.md) — FlashFlashRevolution (R^3) and Dancing☆Onigiri (danoniplus) chart data, key modes, judgement, gauges.
- [`rules-ddr-itg-dwi.md`](research/rules-ddr-itg-dwi.md) — DDR / StepMania / ITG / DWI timing windows, scoring, gauges, options, note colors.
- [`tech-stack.md`](research/tech-stack.md) — Web Audio clock, input latency, rendering, storage, native parity, build/deploy.
- [`cc-songs.md`](research/cc-songs.md) — freely redistributable simfiles (OutFox Serenity per-song licences, Sockpuppet pack), traps, attribution requirements.
- [`video-backgrounds.md`](research/video-backgrounds.md) — what `#BGCHANGES` movies packs ship (AVI with H.264, Xvid, MPEG-2), what browsers decode, WebCodecs and a cut-down FFmpeg wasm module loaded on demand, StepMania's movie timing, the desktop path.
- [`noteskins.md`](research/noteskins.md) — StepMania's noteskin format (lookup, sprite sheets, beat-locked animation, holds, receptor and explosion commands), the Lua real skins depend on and how to run it in wasm, what players use and what may be bundled.
- [`ui-toolkits.md`](research/ui-toolkits.md) — drawing the menus ourselves: Rust GUI toolkits measured on wasm (egui, iced, fyrox-ui, yakui and others), Masonry checked in depth (builds for wasm on main, paints a renderer-neutral list, no tweens or menu navigation), game UI and other rhythm games (each built its own scene and tween layer), what to reuse.
- [`stepmania-themes.md`](research/stepmania-themes.md) — StepMania and ITGmania themes: the archive by engine, screens and their layers, actors and fallback, Lua per generation, screen ratios, noteskins, licences, support tiers.
- [`lua-sandbox.md`](research/lua-sandbox.md) — running untrusted Lua (noteskins, later backgrounds) with the same guarantees natively and in the browser: where rilua and piccolo fall short, what an in-process sandbox needs in Rust (no catchable panics or allocation failures on the web), why a hardened fork of piccolo, how much skin Lua runs during play, what scripted backgrounds and modfiles use.

Implementation plans for larger steps live in [`docs/plans/`](plans/), indexed with their status in [`docs/plans/README.md`](plans/README.md).

Reference implementations to consult while building: StepMania 5.1 (`5_1-new` branch) for parsing and timing semantics, [Project OutFox](https://projectoutfox.com/) (the actively developed StepMania fork; its [wiki](https://outfox.wiki/) documents formats and mode support and its Serenity packs are CC-BY), ITGmania / Simply Love for ITG rules, danoniplus for Dancing☆Onigiri, rCubed for FFR.

---

CPU player (2026-11-10): a portable analytical CPU for imported/bundled keyboard
4K charts, with five strengths and deterministic seeds on desktop and web.
Tap-only and no fail through the production judge; no personal score records.
Seven pattern skill multipliers are available through web `skills=` and desktop
`--cpu-skills`, with presets and custom vectors. Balanced retains the existing
seeded inputs; these controls are heuristic, not calibrated MSD ratings.
See [CPU player](plans/cpu-player.md) for controls, limits and verification.
Since then (2026-11-12 to 11-17), for multiplayer's opponents: ten levels
on an absolute scale (abilities in real units, the same on every chart;
`cpu-levels-v2` since 2026-11-17, room model revision 14), shown as five
stars, and the whole chart played at a level (holds, rolls, lifts and the
chart's mines, `cpu-play-v1`, 2026-11-14). The solo CPU plays the same
scale (level 5 where none is named; the five strengths are levels 6 to
10); only a prepared profile still plays the tap-only copy. The levels
are measured against charts and the maintainer's kept plays in
aggregate, never against people playing (provisional).

## 1. Goals and non-goals

Goals, in priority order:

1. Accurate, low-latency gameplay in the browser. Audio is the master clock; every input is timestamped and judged against it. This is the one thing a rhythm game cannot get wrong, so it is designed first.
2. A platform-free core. `chart`, `engine` and `render` crates have no web or OS code and are unit-tested natively. The web app and the future desktop app are thin shells.
3. Pluggable everything the brief names: input devices, song sources and formats, note skins and color schemes, background layers, and rulesets (judgement windows, scoring, combo, gauge, fail policy).
4. Eventually the union of DDR, StepMania, DWI, FFR and Dancing☆Onigiri features: holds, rolls, mines, lifts, fakes, shock arrows, speed/scroll changes, warps, arbitrary lane layouts (4-panel, 6-panel solo, 5-key onigiri, 7-key, …), lyrics and background events.

Non-goals for now: online scores, mobile as a sync-accurate target, keysounds.
(The chart editor, once a non-goal, is built: phase 10.)

Later (wanted, not now; the maintainer, 2026-11-25): public play, the
multiplayer home's Find match (automatic public rooms with CPUs filling
them) and Browse rooms (hosted rooms listed). Both still say "Coming
soon" in the game; what they would need is in section 5, "What comes
next".

Focused CPU-practice and invite-only-room prototyping is authorized as of
2026-11-10; see the [prototype handoff](plans/multiplayer-prototype-handoff.md).
What it has built is in the [progress note](plans/multiplayer-prototype-progress.md)
and in short in section 5, "Multiplayer":
the shared room model, CPU practice and invite-only private rooms (signed
in with Twitch, played live against the server) on both shells, stages
played to the match's results with battle attacks and adaptive charts as
match rules and each player's own targeting. Since 2026-11-14 the
prototype is reachable from the start menu by everyone (no hidden switch);
inside it, Find match and Browse rooms still say "Coming soon".

The next paragraph is the design's starting point as it was written
(2026-10-26 to 11-10); where it differs from what was built, section 5's
"Multiplayer" and decisions 85 onward are current (the competitor cap is
73, not eight; live online stages are built).

Multiplayer research began 2026-10-26 ([exploration](research/multiplayer.md));
a [provisional battle design](plans/multiplayer.md) began 2026-11-08 while the
player simulator develops independently. Proposed vocabulary: persistent Room,
finite Match (the battle session; one or more songs, four proposed by default),
and Stage (one song). Hosted public/private rooms, automatic public rooms with
CPUs, and local CPU practice use the same battle mechanism. Matches end with
overall rankings; newcomers normally wait for the next match, with uncompensated
late entry as a host option. Fresh battles each stage, optional persistent
elimination and winner song completion remain. Eight participants is the initial
cap with 100+ a design target. Stage/match announcer events follow those
mechanisms. On 2026-11-10 the maintainer authorized a separate implementation
lane for CPU practice and invite-only rooms while this design work continues.
The [handoff and scope](plans/multiplayer-prototype-handoff.md),
[implementation prompt](plans/multiplayer-prototype-prompt.md) and
[archived mockups](../tools/multiplayer-design/README.md) package that starting
point. No runtime implementation is included in the documentation handoff;
balance, full online battle synchronization and the remaining modes stay open.
A [navigation and screen plan](plans/multiplayer-ui.md) began 2026-11-09,
covering the menu tree, room and participation states, layout sketches and
announcer contexts for the three ways to play.

## 2. What the research settled

### 2.1 Chart formats (import sources)

| Source | Time base | Lanes | Note kinds | Timing features | Verdict |
|---|---|---|---|---|---|
| StepMania `.sm` | beats; 4-beat measures, rows at N ∈ {4,8,12,16,24,32,48,64,192} | per steps type (dance-single L,D,U,R; dance-solo L,UL,D,U,UR,R; double 2×4; …) | tap, hold, roll, mine, lift, fake, auto-keysound, attack | `#OFFSET` (time(beat 0) = −OFFSET), `#BPMS`, `#STOPS`, `#DELAYS`; negative BPM/stop = warp | **MVP** |
| StepMania `.ssc` | same | same | same | + `#WARPS`, `#SPEEDS` (beat=ratio=delay=unit), `#SCROLLS`, `#FAKES`, `#LABELS`, `#TIMESIGNATURES`, `#TICKCOUNTS`, `#COMBOS`; per-chart split timing (v ≥ 0.70) | phase 2 |
| DWI `.dwi` | beats; one char = 1/8 note, brackets `()`=1/16 `[]`=1/24 `{}`=1/64 `` `' ``=1/192 | SINGLE/DOUBLE/COUPLE/SOLO; numpad digits, `A`=U+D, `B`=L+R, `C`–`M` solo combos, `<…>` jumps | tap, hold (`X!Y`, released at next note in column) | `#GAP` ms (OFFSET = −GAP/1000), `#BPM`, `#CHANGEBPM`/`#FREEZE` in **quarter-beat** units, freeze in ms | phase 2 (small) |
| Dancing☆Onigiri (dos) | integer frames @ 60 fps; `blankFrame`/`startFrame`/`adjustment`/`playbackRate` | arbitrary, defined as data (5…23+ keys; onigiri/giko/iyo lanes; per-lane color group, shuffle group, scroll sign, position, default keys) | tap, hold (`frz*_data` pairs), dummy notes | no BPM; `speed_data` (global), `boost_data` (per-note), `color_data`/`acolor_data`/`ncolor_data`, `word_data`, `back_data`/`mask_data`, `scrollch_data`, `keych_data`; per-chart gauge params in `difData` | phase 3 |
| FFR (R^3 `beatBox`) | integer frames @ 30 fps (+ optional ms, + per-song `sync`) | 4 fixed (L,D,U,R) | tap only; color stored per note | none | late; the importer reads level files the player has. Adding one to a room is not blocked (the maintainer, 2026-11-25): the uploader is responsible for having the right to share it (the terms of use, `site/terms.html`), and FFR's music is licensed to FFR on the stated promise that it is not made available for download, a reason for a person to think first |
| KSF, BMS, `.osu`, `.sma` | various | | | | not planned; notes in research doc |

Semantics an importer must get right (all verified against StepMania source):

- Stop pauses **after** the row's notes are judged; delay pauses **before**. Delay is applied first when both sit on a row.
- Warps skip time; notes inside are unjudgeable unless a stop/delay sits on that exact row. `.sm` negative BPMs/stops convert to warps with StepMania's algorithm.
- `#SPEEDS` scale scroll speed with linear interpolation over beats or seconds; `#SCROLLS` rescale displayed beat distance. Neither changes judgement time.
- Hold tails (`3`) are derived from the head; rolls are heads of kind `4`.
- SM's internal grid is 48 rows per beat; it covers every quantization above and every DWI bracket. We adopt it.

Intentional deviations from StepMania 5.1 in our importer (more forgiving, documented in `crates/chart/src/formats/sm.rs`): per-note `{mods:len}` attack suffixes are skipped rather than read as a column; `.ssc` files containing negative BPMs/stops are converted to warps like `.sm` instead of being rejected. `A` note characters are ignored like SM 5.1.

The `.dwi` importer (`crates/chart/src/formats/dwi.rs`, whose module doc lists every deviation) follows the loader StepMania shipped up to 5.1.0. The current `5_1-new` branch carries an ITGmania change (`829f49f622`) that misreads jumps (`<24>` places only Down); we do not reproduce it. Other deviations: steps-type tags are case-insensitive, panels missing from the layout are dropped instead of landing in column 0, `#DISPLAYBPM` is read as decimal, non-positive freezes are dropped, and a chart StepMania would assert on is skipped.

### 2.2 Rules (judgement, scoring, combo, gauge)

The five games disagree on nearly every axis, which is the argument for a data-driven `Ruleset`:

| Axis | DDR (A→WORLD) | StepMania 5 default | ITG / Simply Love | FFR | Dancing☆Onigiri |
|---|---|---|---|---|---|
| Windows | Marvelous ±16.7 ms, Perfect ±33, Great ±92, Good ±142 (community table; A+ is ms-resolution and undocumented; one measured EXTREME table is asymmetric) | 22.5 / 45 / 90 / 135 / 180 ms (`scale*x + add`) | 21.5 / 43 / 102 / 135 / 180 + 1.5 ms add; FA+ 13.5 | asymmetric 30 fps table: −118…+117 ms, Amazing −18…+17, no late Average | symmetric 60 fps buckets ±2/4/6/8 frames; Excessive −9…−16 frames |
| Empty press | ignored | ignored | ignored | **Boo**: −5 score, −5 life | ignored unless Excessive on |
| Combo | Good keeps combo (2013+); 1 per row; OK doesn't add; NG breaks | Great keeps; 1 per note | same as SM | Miss breaks only | Shobon/Uwan break; Matari hides; separate freeze combo |
| Score | 1,000,000 × weighted% (5/5/3/1/OK 5) − 10 per non-Marvelous, rounded to 10; EX 3/2/1/OK 3 | DP percent 3/2/1/0/0, Held 3, mine −2; grade weights 2/2/1/0/−4/−8 | DP 5/4/2/0/−6/−12, Held 5, mine −6; EX 3.5/3/2/1 | raw ±50/50/25/5/−5/−10 + end formula with combo×1000 | 1,000,000 × (8/4/2/Kita 8 + combo terms)/(n×10); ranks SS≥97%… |
| Gauge | starts 50%; fixed % per judgement (community-measured, ~+0.4…1.2% Perfect, −4.8…−10% Miss, consecutive-miss and DANGER modifiers); LIFE4; RISKY; FLARE; GRADE | +0.008/+0.008/+0.004/0/−0.040/−0.080, Held +0.008, LetGo −0.080, mine −0.160; LifeDifficulty multiply/divide; regen lockout after miss; battery 4 lives | W5 −0.050, Miss −0.100, mine −0.050 | 0–100, start 50, ±5 | `{init, border, recovery, damage}` per gauge/chart; fixed or scaled by note count; max 1000 |
| Fail | immediate at 0 (Premium: continue, score frozen) | Immediate / ImmediateContinue / EndOfSong / Off | same | immediate at 0; a note missed at its sixth frame | border gauges evaluate at song end; life gauges fail at 0 |
| Holds | no release judgement; brief release tolerated; OK = full step, no combo; NG breaks | hold life decays over 0.25 s released, reset on press; roll decays over 0.5 s, reset on tap | hold 0.32 s, roll 0.35 s | none | start within ±4 frames, release tolerance `frzAttempt` 5 frames |

Grade tables verified: DDR A (AAA ≥ 990k … D < 550k), Simply Love (★★★★ 100% … D < 55%), StepMania (AAA all-W2, AA 93%, A 80%, B 65%, C 45%).

### 2.3 Technology

Decisions, with the reasoning in `tech-stack.md`:

- **Clock.** `AudioContext.currentTime` is authoritative. `getOutputTimestamp()` pairs it with `performance.now()`, which is also the timeline of `KeyboardEvent.timeStamp` and rAF timestamps. `getOutputTimestamp().contextTime` is already the sample leaving the device (it accounts for output latency), so the web backend adds `outputLatency` back to report a `currentTime`-equivalent, and the engine subtracts it once: heard time = context time − `outputLatency` − user audio offset. Render at predicted presentation time + user visual offset. Sanity-check `getOutputTimestamp` (Safari had a broken implementation) and fall back to back-to-back sampling.
- **Playback.** Decode whole song with `decodeAudioData` into one `AudioBuffer` kept in browser memory (never copied into wasm), start with ~100 ms lookahead via `AudioBufferSourceNode.start(when, offset)`. Song-select previews use Web Audio too (a context created in the click, the song decoded, a slice played with fades; before the player's first input the selected song decodes on an `OfflineAudioContext`, which needs no activation, so that input only starts the sound: 50 ms from the first key in Chrome and Firefox, against 300 and 680–760 ms when it decoded after the key, measured 2026-10-16 on Beatucada with stock autoplay rules): `<audio>` cannot play Ogg in Safari, and Safari only starts audio synchronously inside the gesture. Prefer OGG/Opus; MP3 without a LAME/Xing header has decoder-dependent ~25 ms gaps that StepMania never trimmed, so per-song offset editing is a first-class feature.
- **Input.** Keyboard via `event.code` + `event.timeStamp`, ignore repeats, track pressed set. Gamepads must be polled; use a `MessageChannel` 1 ms wake loop rather than rAF (DDR is the W3C's own motivating example). Dance pads enumerate as HID gamepads; WebHID is a Chromium-only extra for later. As built (phase 7): `ddi_platform::gamepad::PadTracker` turns polled snapshots into edges (buttons, axis halves with hysteresis, hat switches reported as one axis) and stamps each edge with `Gamepad.timestamp` when it moved forward and is plausible for that poll, else with the poll time; the web poller (`crates/web/src/web/gamepad.rs`) reads every pad in one JS call and runs the 1 ms loop only during play with a pad connected (option to poll per frame instead). The loop alternates a `MessageChannel` message and a `setTimeout` for the remaining time (a timeout set from a message task is not nested, so not clamped to 4 ms): ~900 polls/s at ~8–11% of the main thread in headless Chrome, against ~90% for a plain ping-pong spin, with no frame drops. Measured through a scripted fake pad (`auto=pad`): edges stamped with the pad's timestamp are judged exactly; poll-time stamping adds about +0.5 ms. All sources are merged, sorted by time and resolved by `LaneInput` (every press steps; a lane releases when its last control does). Touch lanes use pointer events on the play canvas.
- **Rendering.** wgpu 30 with `webgpu` + `webgl` features (WebGPU is Baseline since Jan 2026 but Firefox/Linux still needs the fallback), atlas-instanced sprites, glyphon for dynamic text, pre-rendered sprites for judgement words. Every screen drawn by the game's own UI core (decision 45); the web shell's pages are components of our own (`crates/web/src/component.rs`; Yew until 2026-10-16), plain DOM only for `#/video-check`, the crash page and the no-GPU page. No winit on web; rAF + web-sys. Same `render` crate on desktop under winit. Bevy and macroquad rejected: their audio layers hide the hardware clock and scheduled starts.
- **Storage/import.** Bundled demo songs via Trunk `copy-dir`; user imports via `<input webkitdirectory>`, drag-and-drop (`webkitGetAsEntry` for folders) or zip, stored as `Blob`s in IndexedDB, `navigator.storage.persist()` after the first import. Zips are read sans-IO by slicing the `File` (`ddi-library::zip`: central directory, then one entry at a time; stored entries go to storage as slices without entering wasm), so a large pack never sits in wasm memory. IndexedDB instead of OPFS: see decision 8.
- **Fallback decode.** When `decodeAudioData` rejects a file, or returns silence (Safari ≥ 18.4 accepts Ogg Vorbis and decodes it to silence; detected by sampling windows across the buffer), Symphonia 0.6 (features `ogg` + `vorbis` only, ≈ 95 KB gzip, MPL-2.0) decodes it in wasm (`ddi-platform` feature `decode`). It covers Safari's Ogg Vorbis gap. Ogg Opus goes to the Opus worker (`rusty-opus`, fetched only then; decision 9), whose float WAV `decodeAudioData` resamples to the context's rate.
- **Desktop parity** (`docs/plans/desktop.md`, 2026-10-16). Audio is our own small mixer on cpal, which gives each callback the host time its buffer is heard at: the web's `getOutputTimestamp()` pair, so the song clock is unchanged. This replaces the earlier choice of `web-audio-api` 1.7, whose `current_time()` moves in render blocks (measured: 0.9–1.7 ms jitter against cpal's 2–14 µs). Keys through winit, stamped by the OS on macOS (an `NSEvent` monitor) and on receipt elsewhere; controllers through gilrs on its own thread; Opus through `rusty-opus` (pure Rust, matches libopus); movies through the OS's decoders where a stream is checked, else FFmpeg in a sandboxed helper process (decision 54; the FFmpeg module under wasmtime until 2026-10-20).
- **Constraints.** GitHub Pages cannot set COOP/COEP: no SharedArrayBuffer, no wasm threads, no cpal AudioWorklet backend, 100 µs timers in Chrome. The design never needs them. Firefox rounds event timestamps to 1–2 ms; `resistFingerprinting` makes it 100 ms, so detect and warn.
- **Size budget.** ≤ 2 MB compressed first load (wgpu both backends ≈ 2–3 MB raw, glyphon ≈ 1–2 MB raw; Yew, gone since 2026-10-16, was 97 KB raw) with `opt-level="z"`, fat LTO, `wasm-opt -Oz`.
- **Crate versions (2026-10):** wgpu 30.0.1, glyphon 0.12, winit 0.30.13, cpal 0.18.2, gilrs 0.11.2, zip 8.x, symphonia 0.6.1, trunk 0.21.14. No usable `.sm` parser crate exists; we write our own and differential-test against `rgchart` 0.0.15 / `danceparser` 0.2.1.

---

## 3. Architecture

### 3.1 Workspace layout

Mirrors `../heddobureika` / `../noynoynoy` (Cargo workspace, edition 2024, Trunk, `justfile`, `xtask regen-seo`, boot shell in `site/index.html`, Pages workflow), with the game split into more crates because the platform-independence is the point.

```
DitoDitoInfinito/
  Cargo.toml                 workspace; default-members = ["crates/app"]
  Trunk.toml  justfile
  site/         index.html  styles.css  boot-init.js  seo/ (metadata.toml, favicon.svg): the web page
  .github/workflows/deploy.yml
  crates/
    chart/        ddi-chart     chart model + TimingMap + importers (sm, ssc, dwi, danoni, ffr)
    engine/       ddi-engine    SongClock, judge, combo, score, gauge, scroll, options → Frame + events
    render/       ddi-render    wgpu scene (atlas sprites, text), NoteSkin, background layers
    platform/     ddi-platform  traits: AudioBackend, InputSource, Surface; MP3 as StepMania reads it; optional decoders
    library/      ddi-library   pack scanning, sans-IO zip reader, manifest entries (shared by app and xtask)
    actor/        ddi-actor     StepMania's actor model: tweens, effects, sprite states, commands, model data (shared by noteskins and screens)
    ui/           ddi-ui        UI core: events → requests, hit-testing, gestures, navigation and focus, screens, dialogs, text field
    theme/        ddi-theme     our theme's look for the UI core's screens
    noteskin/     ddi-noteskin  StepMania noteskins (metrics, redirects, models, Lua at load)
    lua/          ddi-lua       StepMania's Lua for skins, sandboxed
    session/      ddi-session   one play session for both shells (play, calibration, backgrounds' rules)   [lib, both]
    shell/        ddi-shell     what both shells do between settings and renderer (field options, a work's layers' textures)   [lib, both]
    app/          ddi           the game: starts `web` on wasm, `desktop` natively [bin]
    web/          ddi-web       web shell, web-sys platform impls, canvas host     [lib, wasm32]
    desktop/      ddi-desktop   winit + wgpu + cpal + gilrs, movies in a sandboxed helper   [lib, native]
    opus-worker/  ddi-opus-worker  the web's Ogg Opus fallback (both ways) [bin, wasm32 worker]
    svg-worker/   ddi-svg-worker   skins' SVG images drawn as desktop draws them   [bin, wasm32 worker]
    importer-protocol/  ddi-importer-protocol  the app/importer helper's IPC contract
  video/                      the software video decoder (FFmpeg shims, sandboxed helper, its protocol)
  tools/                      the DanOni URL importer helper and SDK
  xtask/                      regen-seo, song manifest, noteskins' index, credits
  assets/       songs/ (CC-licensed .sm fixtures), noteskins/, fonts/
  docs/
```

The block above is the layout as first planned. Since then (to
2026-12-11) the workspace also has `room` (the multiplayer room's model,
shared with the private server), `battle-plan` (a stage's battle plan,
shared with the private server since 2026-12-01), `share-protocol`
(songs shared by link), `chat` (a room host's Twitch chat), `l10n` (the
UI's languages), `log` (the logging, since 2026-12-07), `msd` and
`rating` (chart ratings), `msd-worker` (the web's ratings worker),
`source-protocol` and `source-host` (song source plugins on desktop,
since 2026-11-26, with `tools/source-sdk` and
`tools/source-test-plugins`), `character`, `hand-plan`, `hand-pose` and
`dance-mat` (the dancing hand), and `icon` (the brand icon's
compositor); `AGENTS.md`'s "Layout" is the current description of each.

Dependency direction: `app` → `web` (wasm) or `desktop` (native); `web` and `desktop` → {`shell`, `session`, their platform impls, `render`, `engine`, `library`, `chart`}; `shell` → `session`, `render`, `ui`; `session` → `engine`, `chart`, `library`, `platform`, `ui`; `library` → `chart`, `engine` (a work's charts' keys), `platform`; `render` → `engine` (reads `Frame`), `actor`; `noteskin` → `actor`; `ui` → `actor`, `engine`; `engine` → `chart`; `platform`, `actor` → nothing. `chart`, `engine`, `actor`, `ui`, `platform`, `session`, `shell` compile for native and wasm and are tested with plain `cargo test`.

### 3.2 `chart`: the internal model

```rust
/// 48 ticks per beat (StepMania's ROWS_PER_BEAT): exact for 4th…192nd and all DWI brackets.
pub struct Tick(pub i64);

pub struct TimingMap {
    offset_seconds: f64,              // time(beat 0) = -offset (SM sign convention)
    bpms:   Vec<(Tick, f64)>,
    stops:  Vec<(Tick, f64)>,         // pause after row is judged
    delays: Vec<(Tick, f64)>,         // pause before row is judged
    warps:  Vec<(Tick, Tick)>,        // (start, length) skipped
    speeds: Vec<SpeedSegment>,        // ratio, delay, unit ∈ {Beats, Seconds}
    scrolls: Vec<(Tick, f64)>,
    fakes:  Vec<(Tick, Tick)>,
    time_signatures, tick_counts, combos, labels …
}
impl TimingMap {
    fn seconds_at(&self, t: Tick) -> f64;         // StepMania's FindEvent ordering
    fn tick_at(&self, seconds: f64) -> BeatPos;   // with in_stop / in_delay flags
    fn displayed_beat(&self, t: Tick) -> f64;     // scroll segments
    fn judgeable(&self, t: Tick) -> bool;         // !warp && !fake (stop/delay exception)
}

pub enum NoteKind { Tap, HoldHead { end: Tick }, RollHead { end: Tick }, Mine, Lift, Fake,
                    Shock /* DDR whole-row */, AutoKeysound, Dummy /* visual only */ }
pub struct Note { pub tick: Tick, pub lane: u8, pub kind: NoteKind,
                  pub keysound: Option<u16>, pub color: Option<ColorRef>, pub speed_mul: Option<f32> }

pub struct Layout {               // "steps type" / key mode as data, not an enum
    pub id: String,               // "dance-single", "dance-solo", "pump-single", "danoni-5", …
    pub family: LayoutFamily,     // StepMania | Danoni: picks per-family defaults
    pub lanes: Vec<Lane>,         // name, label, glyph (Arrow(rotation_deg) | Onigiri | Giko | Iyo | …),
                                  // color_group, shuffle_group, scroll_sign, column, row,
                                  // pad (which physical pad: double = 0,0,0,0,1,1,1,1), default_keys
    pub turn_left: Option<Vec<u8>>, // StepMania GetTrackMapping "Left"; Right is its inverse
    pub players: u8,
}
// Charts name their layout by id; `Song::layout_of(chart)` looks in the
// song's own `layouts` (file-defined, e.g. DanOni custom keys) first, then
// in `Layout::builtin`. A chart whose layout resolves nowhere is not played.

pub struct Chart { layout: LayoutId, difficulty: Difficulty, meter: u32, name, credit,
                   notes: Vec<Note>, timing: Option<TimingMap> /* SSC split timing */,
                   ruleset_hints: RulesetHints /* DanOni difData gauge params, FFR judge window */ }

pub struct Song { title, subtitle, artist, (translits), genre, credit, music: AssetRef,
                  preview: (start, len), banner/background/jacket: Option<AssetRef>,
                  timing: TimingMap, display_bpm: DisplayBpm, charts: Vec<Chart>,
                  effects: Vec<EffectEvent> /* BGCHANGES, FGCHANGES, DanOni word/back/mask/color */,
                  keysounds: Vec<AssetRef>, source: SourceInfo /* format, version, unknown tags */ }
```

Frame-based sources (DanOni 60 fps, FFR 30 fps) import losslessly onto this grid with a synthetic constant tempo: at 75 BPM one beat is 0.8 s = 48 frames at 60 fps, so **1 frame = 1 tick** (FFR: 1,500 BPM, 40 ticks a frame, so millisecond-timed notes fit too, and R^3's half frame and music start are whole ticks; `docs/plans/phase-10.md`). `blankFrame`/`startFrame`/`adjustment`/`sync` fold into `offset_seconds`; `playbackRate` becomes a music-rate hint. Quantization-based coloring is meaningless for those charts, which matches the source games (DanOni colors per lane group, FFR stores colors per note), so `Note.color` carries the explicit color and skins honour it.

Importers implement `trait ChartImporter { fn sniff(bytes, name) -> bool; fn import(files: &dyn FileSet) -> Result<Song> }`. `FileSet` abstracts a directory, a zip, or a single text file so the same code runs on web and desktop. Exporting is out of scope but the model keeps enough (`source.unknown_tags`, SSC version) not to preclude it.

### 3.3 `engine`: deterministic gameplay core

Inputs: a `Song` + chosen `Chart`, a `Ruleset`, `PlayOptions`, a stream of `InputEvent { lane, pressed: bool, host_time }`, and `ClockSample`s. Outputs: a `Frame` (what to draw: note positions, receptor state, judgement to flash, combo, gauge, score) and `JudgeEvent`s (for sounds, stats, replays). No I/O, no floats where a tick will do, no allocation in the hot path. Tests feed recorded input logs and assert judgement sequences, so every ruleset is regression-tested natively.

```rust
pub struct SongClock { /* anchor (context_time, host_time), output_latency, audio_offset,
                          visual_offset, rate; low-pass filtered, drift-corrected */ }
impl SongClock { fn song_time_at_host(&self, host: f64) -> f64; fn heard_now(&self) -> f64; fn render_time(&self, predicted_present: f64) -> f64; }

pub struct Ruleset {
    pub judge: JudgeTable,     // tiers with independent early/late bounds (s), scale + add,
                               // hold/roll/mine windows, optional W0 sub-window, rescore-early flag,
                               // empty-press policy (Ignore | Boo | ExcessiveEarly { lo, hi, factor })
    pub combo: ComboRules,     // lowest tier that continues, per-row vs per-note, OK/NG behaviour
    pub score: Box<dyn ScoreRules>,   // DdrMoney(SN2 | A), DancePoints{weights}, FfrRaw, DanOni; + EX secondary
    pub gauge: Box<dyn GaugeRules>,   // Bar{deltas, start, modifiers}, Battery{lives, costs}, Danoni{init,border,rec,dmg,scaled}, Flare…
    pub fail:  FailPolicy,     // Immediate | ImmediateContinue | EndOfSong { threshold } | Off
    pub grades: GradeTable,    // thresholds over money / percent / EX + FC lamps
    pub names: JudgeNames,     // Marvelous/Perfect/… vs Fantastic/Excellent/… vs イイ/シャキン/…
}
```

Most of a ruleset is data (serde, shippable as presets: `ddi`, our own and the default (decision 83), `ddr-a`, `ddr-extreme`, `sm5`, `itg`, `itg-fa+`, `ffr`, `danoni-normal`, …). `ScoreRules` and `GaugeRules` are traits because they carry state and formulas (DDR's step ordinal and running combo, StepMania's regen lockout, DanOni's note-count scaling). The hold model is StepMania's decaying hold-life with a configurable window, which reproduces DDR's "brief release tolerated" and ITG rolls.

`PlayOptions` (as built): `scroll` (x-mod or c-mod speed, reverse, scroll action Normal/Boost/Brake/Wave), `transform` (turn Off/Mirror/Left/Right/Shuffle; cut: timing Off/Quarters/Eighths, at once Any/Two/One, no holds, no stretch), `appearance` (Visible/Hidden/Sudden/HiddenSudden/Stealth), `seed` (fixes Shuffle), `clock` (audio and visual offsets, rate), `visible_range`, `receptor_snap`. It is `#[serde(default)]`, and the option enums deserialize leniently (`ddi_engine::lenient`: an unknown value falls back to that field's default instead of failing the whole settings object). `Player::new` applies the transform (`crates/engine/src/transform.rs`) before building the judge, so judging, the score's note counts and the results all describe the transformed chart; ticks never change, so judged times cannot. Scroll actions (`ScrollAction::adjust`) and appearance (`crates/engine/src/appearance.rs`) only change a note's drawn height and its alpha/glow in the `Frame`. `Results` carry the options played, the lane map and an `assist` flag (any cut). The autoplayer's press script (`crates/engine/src/autoplay.rs`) is built from the transformed notes. The maths follows StepMania; sources in `rules-ddr-itg-dwi.md` §4.1. `cover` (lane covers: Sudden+, Hidden+, both, with their heights; drawn only, moved in play and kept in the play's log, `docs/plans/lane-covers.md`). Not built yet: music rate, a separate judge offset in the UI.

### 3.4 `render` and skins

`render` consumes `Frame` and draws with wgpu: one instanced quad pipeline over a texture atlas, glyphon for score and judgment text, a procedural HUD pass for the gauge, outlined combo and watermark. It never touches web-sys or winit; the shell gives it `Device`, `Queue`, a `TextureView` and the DPI-scaled size, and the game lives in a fixed virtual coordinate space, letterboxed.

The accepted play HUD (2026-10-29) is in `render::hud`: a quiet jade/mint
textured gauge, coral damage and blue recovery sharing its turbulence,
Vivid at full life, lighter Iosevka numbers, outlined combo hundreds and
inverted color at 1000, and a still title watermark. Both shells provide
host time and reduced motion; session starts reset the visual state.
`tools/play-hud-design/approved.json` records the selected study values;
`docs/plans/play-hud.md` records the port and validation.

```rust
pub trait NoteSkin {
    fn receptor(&self, lane: &Lane, beat_phase: f32) -> Sprite;
    fn note(&self, lane: &Lane, kind: NoteKind, q: Quantization, beat_frac: f32, song_beat: f64,
            explicit: Option<ColorRef>) -> Sprite;   // static, quantized (NOTE), progress (RAINBOW), cycling (VIVID/FLAT)
    fn hold_body(&self, …) -> Sprite;  fn explosion(&self, judgement) -> Sprite;
}
pub trait BackgroundLayer { fn update(&mut self, song_time: f64, events: &[EffectEvent], frame: &Frame); fn draw(&self, …); }
```

Skins are data (atlas image + TOML describing per-lane rotation or per-lane sprites, color tables, animation) plus optional Rust implementations for procedural ones. Backgrounds are optional layers: none, static image, SM `BGCHANGES` playback, DanOni `back_data`, and built-in generative visualizers driven by beat/judgement events.

### Dancing hand

The production-audit repair restores mine clearance choices and roll scheduling,
and keeps continuous skin/knuckle clearance without changing contact tolerances.
Its focused rerun recovers 80 of 82 former-pass regressions; remaining contact
rejections and CPU caps are recorded in the plan.

The [dancing hand gameplay integration](plans/dancing-hand.md) adds a default-on,
configurable character on supported four-panel, dance-double eight-panel, Solo six-panel, DanOni five-key,
seven-key, 9A and 9B, Pump single/half-double/double and Techno single8 plays. 9B uses all nine mat
tiles, with air-time hazard clearance and no designated safe escape tile. The hand
simplifies its own copy to at most two contacts; gameplay notes, options and scoring
remain independent. Contact and pose preparation runs single-threaded in a three-second rolling window; startup
waits for its opening buffer and GPU frame. This production extraction keeps only
runtime assets/notices and basic tests; broader research and audits remain separate. The 2026-11-06 full library rerun
covers 12,100 original/generated records with four independent workers: 7,776
passes, 21 contact failures, three Pump pose failures, 78 pose CPU timeouts and
4,222 unsupported layouts. Contact/wall timeouts, fatal deadlines and settling
warnings are zero. Nineteen previous passes now hit the CPU cap; the plan records
these separately from new-layout failures and six nonfatal guide warnings. A focused Pump
pose repair clears the three original numerical failures: It's Me and Mmchk
complete; RUDE! reaches a later contact rejection also reproduced by the baseline
planner. Contact timing/assignments and numerical guards remain unchanged; the
full audit had not been rerun at that checkpoint. Those counts describe the
pre-rebase host; the independent-hand-copy 2026-11-08 rerun is recorded below.

Options → Play now includes [No stretch](plans/chart-simplification.md#no-stretch-2026-11-07)
(2026-11-07), a saved assisted-play transform for dance-double, Pump half-double/
double and DanOni 9A. It checks ongoing holds and final turned lanes against
layout regions; 9A's Oni may use either center. The hand-copy preparation API
applies it automatically alongside At once Two. Dance-double and Pump
half-double/double and DanOni 9A animation are now enabled. 9A chooses a physical
Oni center within the received window, freezes it with the published contact,
and aggregates both centers into one logical button. Oni hazards constrain both
centers; unscored corners and air time provide clearance.

Next, the [double-mat plan](plans/hand-double-mat.md) proposes one hand on two
side-by-side 3x3 mats for the remaining playable built-ins: dance-double, Pump
half-double/double and DanOni 9A. Shared physical geometry now lives in
`ddi-dance-mat`; versioned offline pose plans and a bounded reach survey fit every
No Stretch pair at the current 24 mm pitch. Two slow seam/held studies pass the
rolling pose runtime. Its explicit-geometry startup now uses the assigned opening
contacts, fixing the original wide jump while preserving single-mat output bit
for bit. Periodic world-yaw smoothing/interpolation clears the three remaining
mirrored/held numerical failures: all 12 variants pass natively and in headless
Chrome/WASM. Approach-aware shared spots now remove the rapid entry turn,
preserving frozen contacts and reducing its peak 120 Hz step from 61.35° to 2.21°.
Dance-double now has automatic three-second rolling contacts and actual-judge
replay on the 18-tile mat. It retains No Stretch, At once Two and the existing
single-threaded solver/contact bounds; 12 automatic/mirrored studies pass native
and headless WASM pose checks. Existing-layout whole plans and 499 rolling
publications match the previous implementation bit for bit. The 18-tile renderer and dance-double gameplay integration are now implemented
(2026-11-08), including Options preview, contact-reactive buttons/spill, framing,
preload and restart. Native off-screen GPU and headless WebGPU/WebGL2 checks
cover both pads and mirrored motion. Immediate right-pad starts choose their
unpublished rest near the first received head, preserving immutable prefixes and
all note times. Source notes/geometry are included in preload identity; geometry
and procedural-source changes invalidate paused render caches. Pump half-double
and double now use the same renderer and rolling runtime, scoring both centers
and choosing reachable unscored side escapes/lift returns. Their surveyed 36/68
ordered No Stretch pairs fit the unchanged model; 32 automatic/mirrored motion
studies pass native/WASM checks. Eight prior layouts' whole plans and 584 rolling
publications remain bit-identical at the Pump checkpoint. DanOni 9A now also
supports either Oni center with aggregated logical edges, both-center hazards
and unscored-corner escapes. Its 32 native/WASM motion cases pass; all ten prior
layouts' plans and 754 rolling publications remain bit-identical to `1f809923`.
The full 2026-11-08 native gameplay audit now covers 12,100 source/generated
records: 11,675 passes, 66 contact failures, 70 pose failures (all Dance Double),
55 pose CPU timeouts and 234 unsupported unplayable layouts. Contact/wall
timeouts, fatal deadlines and settling warnings are zero; five passing records
have nonfatal guide warnings. All 7,776 former passes remain passes; 3,874 newly
eligible records pass and 23 former timeouts recover. No tolerance/runtime change
accompanies this run. See the [audit and comparison](plans/dancing-hand.md#all-playable-hand-layouts-full-library-audit-2026-11-08).
The targeted Dance Double pose and mine-to-head follow-ups now pass all 70
formerly pose-failing records, including the three later contact rejections.
Opening support retention, bounded curve refinement, grouped mine clearance and
exact scored-flight landings preserve model, contact timing and immutable
prefixes. Known scored approaches have a guarded per-foot mine exception;
unknown-note early-hit neighborhoods gate fixed return commitment. Actual judge
windows and output tolerances are unchanged. Native/category regressions,
reference parity and headless WASM checks pass; the full audit was not rerun.
The original 66-contact targeted rerun had 43 passes and 23 rejections. After
lift/support repairs passed the four RUDE! versions and Silent Hill, rerunning
the 18 unresolved records gives six further passes and 12 contact rejections,
with no pose failures, timeouts or warnings. Timed arrival/departure guards now
also pass five affected records (1116 and Single/Double 人マニア/混乱少女), with
14 accepted control contact plans unchanged. The seven other prior contact
records, 55 historical pose CPU timeouts and broader choreography review remain
follow-up work; they were not rerun with this last repair. These targeted results
do not constitute a new full audit.

### 3.5 `platform` traits and the web shell

```rust
pub trait AudioBackend { type Buffer; type Error;
    fn now(&self) -> ClockSample;                 // { context_time, host_time, output_latency }
    fn play(&mut self, b: &Self::Buffer, start_at_context_time: f64, offset: f64, volume: f32) -> Result<SoundId, Self::Error>;
    fn duration(&self, b: &Self::Buffer) -> f64; fn sample_rate(&self) -> f64;
    fn master_ramp(&mut self, from: Option<f32>, to: f32, at: Option<f64>, seconds: f64);
    fn stop_all(&mut self); fn running(&self) -> bool; fn fingerprint(&self) -> Option<DeviceFingerprint>;
    fn buffer_from_pcm(&self, channels: Vec<Vec<f32>>, rate: f64) -> Result<Self::Buffer, Self::Error>; }
pub trait InputSource { fn poll(&mut self, out: &mut Vec<RawInput>); }   // RawInput { device, control, pressed, host_time }
```

Decoding stays with each shell (the browser's `decodeAudioData`, desktop's own), and so does the song library: there is no `SongStore`. What both share is the import's core, `ddi_library::scan` (a song's entry, its files found as StepMania finds them, the report's warnings), which the web runs on `Blob`s and desktop on its folders, and the play itself, `ddi_session::play::PlaySession`, generic over the `AudioBackend` and the shell's inputs (`docs/plans/desktop.md`, step 7.1).

`Bindings` maps `(device, slot, control)` → lane and lives in the engine so a dance pad, a keyboard and a touch overlay are interchangeable; `LaneInput` adds the per-lane hold state on top. The saved bindings (`ddi_engine::bindings::ControlBindings`, flattened into the app's settings) keep one keyboard table per layout and, per controller model, a `dance-single` table plus one per other layout; `ControlBindings::resolve(layout, connected pads)` builds a play's `Bindings` (decision 21). Web implementations: `WebAudioBackend` (noynoynoy's `audio.rs` is the starting point), `WebKeyboard`, `Gamepads` (MessageChannel loop, `crates/web/src/web/gamepad.rs`), `TouchLanes` (`crates/web/src/web/touch.rs`), `BundledStore` (fetch under `assets/songs/`), the IndexedDB song library (`crates/web/src/songs.rs`, `crates/web/src/web/idb.rs`) and the folder/zip/drop import (`crates/web/src/import.rs`, `crates/web/src/web/files.rs`). The web app owns routing (hash router) and the pages that host the UI core's screens and the game loop (rAF) on the canvas (Yew until 2026-10-16). Desktop later reuses everything except these implementations.

---

## 4. MVP / proof of concept

One screenful of scope, deliberately small, but built through the abstractions so that widening it later is additive.

**In:**

- `.sm` import for `dance-single` (taps, holds, mines parsed; mines not yet judged), BPM changes and stops, negative-BPM→warp conversion. Three pure CC-BY songs from OutFox Serenity bundled under the scheme in section 8 (REUSE.toml, LICENSES/, generated credits, in-game Credits screen).
- Keyboard input (arrows and a second binding set like D/F/J/K), rebindable in a simple settings panel.
- Engine with one `Layout` (4-panel) and two presets to prove the plug point: `itg` and `ddr-a`-style money score. Taps + holds (OK/NG with decaying hold life), combo, gauge bar, immediate fail, grade.
- wgpu renderer with one note skin (quantization-colored arrows, DDR "NOTE" style), receptors, hold bodies, judgement sprites, combo/score text. x-mod speed 1–8, reverse scroll.
- Audio clock design in full (anchor filtering, output latency, calibration): the calibration screen measures audio offset (tap to a click) and visual offset (tap to a moving marker) and stores them.
- Yew screens: song select with preview, options, gameplay, results. Hash routes so a song can be deep-linked.
- Trunk build, `justfile`, `xtask regen-seo`, GitHub Pages workflow, entry added to `../landing-page/links.toml`.

**Out (next phases):** `.ssc`, `.dwi`, DanOni, FFR; rolls, lifts, fakes, shock arrows; speeds/scrolls/warps rendering; gamepads; user import and storage; skin selection; backgrounds; desktop.

Definition of done: a chart plays in Chrome, Firefox and Safari with judgements that stay within a few ms of a known-good StepMania setup after calibration, verified with a recorded input log that is also a unit test.

## 5. Roadmap

Status as of 2026-12-11: one line per phase, the full notes below the table; then multiplayer, what was built beyond the original plan, the known gaps (reviewed 2026-10-22, with the corrections of 2026-11-25 and 2026-12-11 marked) and what comes next. The plans and their status are indexed in `docs/plans/README.md`.

| Phase | Status | Deliverable | Notes |
|---|---|---|---|
| 0 Scaffold | done | workspace, crates with empty APIs, Trunk boot shell, SEO xtask, justfile, `REUSE.toml` + `LICENSES/` + `reuse lint` in CI, CI deploy of a "hello" page | copy conventions from noynoynoy/heddobureika and detonito |
| 1 Core | done | `chart` (`.sm` parser, `TimingMap` with seconds↔tick, warp conversion) and `engine` (clock, judge, holds, combo, score, gauge, scroll) with native tests and replay fixtures; differential tests vs `rgchart`/`danceparser` | no browser needed; this is where correctness lives. Differential tests against two oracle parsers and corpus autoplay (notes below) |
| 2 Web platform | done | `WebAudioBackend`, keyboard, canvas + wgpu renderer, game loop; play a bundled chart | first playable |
| 3 MVP | done | song select, options, calibration, results, bundled songs with `PROVENANCE.toml`, `xtask gen-credits` + Credits screen, deploy | deployed with four OutFox Serenity songs |
| 4 Format breadth | done | `.ssc` (split timing, warps, speeds, scrolls, fakes), `.dwi`, rolls/lifts/fakes/mines judged, shock arrows | `.ssc` (speeds/scrolls drawn) and `.dwi` (hand-written fixtures, cross-checked against an equivalent `.sm`); rolls/lifts/fakes/mines verified in play with autoplay on a hand-made chart; shock arrows are full mine rows under the DDR A rules (decision 42); `#COMBOS` applied (decision 43) |
| 5 Import & storage | done | folder/zip/drag-drop import, OPFS/IDB store, per-song offset editor, Symphonia fallback decode | IndexedDB only (decision 8); folder handles re-read in place on Chromium (decision 32); notes below |
| 6 Layouts & DanOni | done | `Layout` as data in the UI, 6-panel solo, DanOni 5/7/9A/11 key modes (7i until 2026-10-13), onigiri lane, `speed_data`/`boost_data`, color events, lyrics (`word_data`) | solo, double and pump layouts (decisions 20–22, 40); Dancing☆Onigiri key modes and works (decisions 25–29); notes below |
| 7 Input devices | done | gamepad poller, dance-pad profiles, touch lanes, WebHID experiment | 1 ms poll loop with pad timestamps, bindings per controller model, touch lanes; WebHID out of scope; notes below |
| 8 Presentation | partial | skin packs (static/quantized/rainbow/vivid), background layers (BGCHANGES, DanOni back/mask, generative), DDR option set (Boost/Brake/Wave, Hidden/Sudden, Turn, Cut) | done: options, color schemes, `#BGCHANGES`/`#BGCHANGES2`, background videos (`docs/plans/video-backgrounds.md`), noteskins with Lua, models and legacy formats (`docs/plans/noteskins.md` and the skin plans), DanOni overlays and StepMania's named background effects and transitions (`docs/plans/overlays.md`). Scripted backgrounds and `#FGCHANGES`: `default.lua` folders, StepMania 3.9's and ITG's formats and render targets done (`docs/plans/scripted-backgrounds.md`); their movies since 2026-11-03 (`docs/plans/phase-8-gaps.md`), generative backgrounds from the music since 2026-11-05 (the same plan, step 5). Announcers: StepMania's packs imported and spoken, with a few lines of ours, done (`docs/plans/announcers.md`, decision 81); an announcer studio for pack authors on both shells, each line heard in its scene, in play too (`docs/plans/announcer-studio.md`); the dusk sky, the game's own background, the generated backgrounds' default since 2026-12-05 (decision 126); notes below. Open (2026-12-11): the generative backgrounds' decision and documentation (`docs/plans/phase-8-gaps.md`, step 6), StepMania 3.9 formats' movie layers, AV1, movie audio, MP4 through WebCodecs |
| 9 UI core & desktop | in progress | the screens drawn by our own UI core (`actor`, `ui`) on web and desktop (`docs/plans/ui-core.md`, decision 45); then the `desktop` crate: winit + wgpu + cpal + gilrs (`docs/plans/desktop.md`); same `engine`/`render`/`chart` | UI core and theme done (`docs/plans/ui-core.md`, `docs/plans/theme.md`); desktop parity steps 7.0–7.9 done (`docs/plans/desktop.md`); movies through OS decoders and a sandboxed FFmpeg helper (`docs/plans/native-video.md`); packaging and draft releases from tags (`docs/plans/packaging.md`); start menu since 2026-10-21, animated Dosis wordmark since 2026-10-25 (`docs/plans/start-menu.md`); Settings in place of Options since 2026-12-01 (`docs/plans/ui-levels.md`, decisions 123 and 124); the window as it was left and the cache folder's size (2026-11-28), the opening under a loader (2026-12-03 and 12-04, decision 127), the log file (decision 119; `docs/plans/desktop.md`, `docs/plans/logging.md`); left (2026-12-11): the maintainer's hardware checks, a whole fullscreen song under late pacing again, Windows (Media Foundation's runtime validation, the video helper's build, gilrs's polling), the instance lock's dialog, the restored window and the opening on Windows and Linux; the release workflow has never run (no version tag) and the first release is on hold (the maintainer, 2026-11-25); notes below |
| 10 Later | partial | FFR `beatBox` import (user-owned data), replays (from the play history, phase 9), more rulesets (DDR legacy scoring, FLARE, LIFE4), editor | replays and the ghost done (decision 49, `docs/plans/play-history.md`); importing plays done, FFR levels imported on both shells (`docs/plans/phase-10.md`) and played by FFR's rules (`ffr`, decision 58, `docs/plans/rulesets.md`); more rulesets done (decision 57, `docs/plans/rulesets.md`: `ddr-extreme`, DDR A's LIFE4, RISKY, FLARE and FLOATING FLARE gauges with FLARE SKILL, LIFE4's lamps; `ddr-x`, decision 59); a first chart editor on both shells (`docs/plans/editor.md`: the `.ssc`/`.sm` writer, notes and timing with undo, listening with the metronome, tap-to-tempo and the music's overview, playtests, saving and the autosave, the field in the player's skin in an edit and a play view, new songs from a music file; two minor items left, its plan's "Left"); the play history as a screen of its own across every song (round HS, 2026-12-09, `docs/plans/play-history.md`). Left (2026-12-11): music rate as a player option (the engine takes a rate, no setting offers one), FFR levels' timing against a real level's music |
| Multiplayer | built, provisional in its numbers (since 2026-11-10) | CPU practice and invite-only online rooms on both shells (the [handoff](plans/multiplayer-prototype-handoff.md)) | not one of the original phases: CPU practice, private online rooms on the private server, live stages with attacks, the audience, the host's Twitch, a room's own songs and group choice, own charts under Adaptive, a stage's battle plan made by the server; room model revision 25 (2026-12-01); Find match and Browse rooms (Quickplay and Public rooms on the Battle home) later. The section "Multiplayer" below; the [progress note](plans/multiplayer-prototype-progress.md) for each round |

### Phase notes

What each phase delivered and how it was checked, in full.

**1 Core.** No browser needed; this is where correctness lives. Differential tests (`crates/chart/tests/differential.rs`): 300 seeded random `.sm` files per oracle, structure against `danceparser`, note times against `rgchart` (±2 ms); both agree. `DDI_DIFF_CORPUS=<dir>` runs the same comparison over any local song folder, plus a `.dwi`-against-`.sm` check where a folder holds both; it is opt-in and not part of CI. On 2026-10-14 every local chart agrees (1,147 `.sm` files, 458 DWI charts against their conversions), after teaching the test three oracle quirks (danceparser keeps every BPM change on one beat and misreads a row across its 4 KiB read buffer; rgchart times nothing without an `#OFFSET`); `DDI_AUTOPLAY_CORPUS=<dir>` autoplays every chart of a folder (decision 44): 30,960 plays of the local corpus all perfect, 4,198 shock rows among them under DDR A. In headless Chrome (WebGPU) and Firefox (WebGL2), a scratch pack of local songs imported and autoplayed to the results all top tier: pump charts with ticked holds and H.264 MP4 movies, a `#COMBOS` chart, still-image background changes, an AVI with a DWI/SM pair (the `.sm` taken), a chart with mines just before notes (none hit) and DDR shock rows on single and double (a shock stepped on by hand: one N.G., all lanes go off, the arrows hidden for a moment). Headless Firefox's software WebGL2 drops frames with a movie, so the automatic setting turns movies off there; with them on, they play

**5 Import & storage.** IndexedDB only (decision 8); per-song offset on the results screen; Ogg Vorbis fallback only. Banners/backgrounds without tags are classified by image size like StepMania. Imports verified by hand in Firefox and Safari, including private windows; Firefox asks once per site to confirm sharing a folder's files. Chromium keeps a picked folder's handle (`showDirectoryPicker`) and re-reads it in place, removing songs whose folders are gone (decision 32); Shift-JIS simfiles and zip names decode (decision 31); imported packs show their banners (decision 30); the browser is asked to keep the library from a click or drop, and the song list says whether it does

**6 Layouts & DanOni.** Layouts resolved through the song (decision 20), StepMania `dance-solo` and `dance-double` playable end to end (pump's `pump-single`, `pump-halfdouble` and `pump-double` since 2026-10-13, decision 40): style selector on the song list (decision 22), keyboard and controller bindings per layout with the guided flow, double on two controllers (decision 21), touch columns per layout, Turn/Shuffle per layout, shuffle order on the results with each lane's arrow; imports keep any pack with a playable chart and list left-out layouts in the details for pack authors. Native replay fixtures autoplay solo and double all top tier under every turn and cut on the ITG, SM5 and DDR A presets; headless Chrome autoplays both on WebGPU and WebGL2, two identical fake pads play one half of double each, `auto=pad` on double stays all top tier. Every built-in Dancing☆Onigiri key mode (5 … 23 keys, pattern 0) is `Layout` data (decision 25), of which 5, 7, 9A and 9B keys are played (decision 27; 7i until 2026-10-13); two-row modes (kept for later) draw each row's receptors at its own end with its own scroll direction, touch splits such fields into halves, the bindings page and the bind flow offer the key modes the library has charts for; native fixtures autoplay 5, 7, 7i, 9A, 11, 12, 17 and 23 keys all top tier under every turn, headless Chrome autoplays 5 to 17 keys (charts written as `.sm` files with a `danoni-<mode>` steps type) on both backends. Dancing☆Onigiri works import (decision 26), in the key modes the game plays (decision 27): pages with inline or external dos (Shift_JIS and other declared charsets decoded by the browser, music found where danoniplus loads it or by name, encoded music scripts decoded) and dumps of the research tool's format; every chart of a work with holds, dummy charts, `speed_data`/`speed_change` as scroll segments and `boost_data` per note; one song per music file, the work's fields stored once for all of them; chart buttons show the chart's name; the x-mod plays a work at its declared tempo, or the chart's own speed as an option (decision 23); the work's note colors (`setColor`, `frzColor`, `color_data`, `acolor_data`, `ncolor_data`) as an option; `startFrame` starts the play part-way, `endFrame` stops and `fadeFrame` fades the music; lyrics (`word_data`) over the field (decision 29). Rules: "the ruleset below for every chart" by default, "each chart's own game's rules" and "Dancing☆Onigiri rules for every chart" as options, with danoniplus's frame windows, hold rules, gauges (including a work's custom ones), score and ranks (decision 28). `DDI_DANONI_CORPUS=<dir> cargo test -p ddi-chart --test danoni_corpus` compares every captured chart of a local dump corpus with danoniplus's own parse (lane names, tap and hold frames, speed and boost events, adjustment): the 9 references of the 2026-10-09 corpus match exactly; headless Chrome imports danoniplus's sample pages and the corpus and autoplays 5, 7 and 7i charts all top tier on both backends (AP and 1,000,000 under a work's own rules), with chart colors on and off; the onigiri, giko and iyo symbols are checked under the vivid, rainbow and subdivision schemes. Left out: key-group switching (`keych_data`; a work like Defeat,I Doll draws all its lanes at once), `playbackRate` (no work at hand uses a rate other than 1; it needs judging windows in real time and a rate on the music), divided external dos, `wordRev_data` (`back_data`/`mask_data` since 2026-10-14, phase 8)

**7 Input devices.** 1 ms `MessageChannel` poll loop with pad-timestamp/poll-time stamping (`PadTracker`, natively tested); bindings per controller model (`Gamepad.id`) for buttons, axis directions and hat directions, with a guided "press each arrow" flow for the keyboard and any pad and standard-mapping defaults; controller Start/Back on the play screen; touch lanes aligned to the receptors. Verified in headless Chrome with a scripted fake `getGamepads` (`auto=pad` plays a chart through it). The song list moves with a controller, a dance pad's arrows and Start/Back, or the arrow keys (decision 30). Not done: WebHID (out of scope), a Safari-specific pad start (Safari does not treat pad presses as a gesture, so the prompt asks for a tap)

**8 Presentation.** Done: Turn (Mirror/Left/Right/seeded Shuffle), Cut (quarters or eighths only, at most two or one panel at once, no holds; marked as assist on the results), Boost/Brake/Wave, Hidden/Sudden/Hidden+Sudden/Stealth, all following StepMania's maths; options persisted, summarised on song select and the results, and ignored by calibration. Native replay fixtures show identical judgements under every scroll action and appearance, lane-permuted judgements under every turn, and an all-top-judgement autoplay on the ITG, SM5 and DDR A presets under every turn × cut × scroll action, with each appearance paired in; headless Chrome autoplays (WebGPU and WebGL2) with several options on at once also end with only top judgements. The song's static background drawn behind the field (decoded by the browser, copied into a texture; brightness, default 40 %, and a DDR-style field filter behind the lanes, default 40 %; since 2026-10-24 drawn only over a drawn background, so a song without one, or with backgrounds off, plays on one ground, `docs/plans/overlays.md`, "Field filter"). Note color schemes on the procedural skin: by subdivision, vivid and flat cycling rainbows (StepMania's `midi-vivid` hues and 4-beat cycle, with the tail-to-tip gradient along each arrow measured on DDR footage) and rainbow by position (DDR's bands, each a two-shade gradient flowing once per beat), plus a single color; vivid is the default (`crates/render/src/note_colors.rs`). Both backends draw in linear light through an sRGB view (decision 17). `#BGCHANGES` playback for still images (`crates/library/src/backgrounds.rs`, decision 18), verified with a synthetic pack on both backends; the second layer, `#BGCHANGES2`, since 2026-10-16 (decision 48): drawn over the first with its images (their transparency kept) and movies, with what StepMania gives that layer alone, checked natively, offscreen on desktop and with a synthetic pack in headless Chrome (WebGPU, WebGL2) and Firefox. Background videos (decision 35; `docs/plans/video-backgrounds.md`, researched in `docs/research/video-backgrounds.md`): every format StepMania plays, through a cut-down FFmpeg compiled to wasm (`just video`, `just video-check`) that runs in a worker and is fetched only when a song needs it; H.264 AVIs, nearly all pack movies, through the browser's decoder (WebCodecs) with the module's frame times and exact seeks, so a song whose movies are all H.264 never downloads the module; played behind the field on the audio clock as StepMania times them (rates, loops, rewinds, resuming a movie where it left off); imports sniff each movie and store or link it; the Background videos setting (automatic turns a movie off for the rest of a song when it costs frames; off never fetches the decoder) and the background frame (decision 34); the module's licence notices are served next to it and its credits generated from `video/FFMPEG.toml`. Checked: the module on generated clips under Node and in the browser (`#/video-check`), the H.264 order and times against `ffprobe` on 93 local H.264 AVIs, the browser's decoder against the module frame by frame in Chrome (pixels) and Firefox (times; its own colors), full autoplays on WebGPU and WebGL2 all top tier with no frame dropped or late, and a build without the module (the song background, one line on the results). Noteskins (decision 36; `docs/plans/noteskins.md`, researched in `docs/research/noteskins.md`): StepMania noteskins import with songs or on their own (folders, zips, `NoteSkins` trees), stored in the browser, chosen under Options as the arrows of the dance layouts (and since 2026-10-13 of Dancing☆Onigiri's and pump's, `docs/plans/danoni-skins.md`, `docs/plans/pump.md`); drawn as StepMania draws them (fallback chains to stand-ins for its own `default` and `common`, lookups and redirects, sheets and file name hints, beat-locked frames and vivid, color by texture translation, holds with tiled bodies and caps under normal and reverse scroll, receptors and explosions driven by the engine's events with the metrics' commands), at first without a skin's Lua or 3D models (what needed them was drawn by the built-in skin), both since drawn too (below); checked with a synthetic skin in headless Chrome on WebGPU and WebGL2 (all top tier) and on the 54 dance skins of StepMania, ITGmania and OutFox natively. The Lua runtime skins will run on (`lua/`, `docs/plans/lua.md`): a hardened fork of piccolo with per-skin memory and string limits, fuel and a deadline per call, StepMania's `cmd` keyword and Lua 5.1's globals, checked on the local skin corpus and on adversarial cases natively and in wasm; a skin's Lua runs at load and in play (`crates/noteskin/src/lua/`, with StepMania's own Lua for its `default` and `common`): its elements built through it, the engine's events, queued commands and update functions played through it each frame within a fuel budget, the load in slices so the page keeps drawing; a skin whose Lua stops is drawn without it (natively at load, built in for the rest of a play) and turned off after a second stop; all 345 local skins load and play natively, and synthetic skins in headless Chrome on WebGPU and WebGL2. Noteskins' 3D models (`docs/plans/models.md`): MilkShape meshes, materials, animated textures and rigid bones, drawn as StepMania draws them in the field's perspective (back faces culled, a model's own faces sorted, color by texture translation masked per vertex, textures scrolled on the beat, bones posed from their keys); a preview page draws a skin's notes alone (`#/skin-preview`, `docs/plans/skin-preview.md`), checked against Peter Lawrence's published renders, and plays a short autoplayed chart (taps hit in every judgement's window and a miss, holds and rolls kept and dropped, a mine; `crates/engine/src/demo.rs`) on any built-in layout, which Options' field preview now plays with the options chosen; all 338 model files of the local corpora parse, and StepMania's, ITGmania's and Peter Lawrence's model skins draw in headless Chrome (WebGPU, WebGL2) and Firefox. Skins in StepMania 3.9's and OpenITG's format (`docs/plans/legacy-skins.md`): their `.sprite`, `.actor`, `.model` and XML actor files built natively, a file per note type, OpenITG's receptor and explosion rows on the engine's events, and a stand-in for OpenITG's own `dance/default` by its layout; Peter Lawrence's 16 Open-ITG and Not-ITG skins build every element as their own natively and play in headless Chrome (WebGPU, WebGL2) and Firefox. Dancing☆Onigiri's back and mask layers since 2026-10-14 (decision 41, `docs/plans/overlays.md`). StepMania's named background effects and transitions since 2026-10-21 (`docs/plans/overlays.md`, "Named effects and transitions"): every effect StepMania 5.1 ships (placements at the image's own size, in quarters and stretched, `Color1`/`Color2` tints, `OverlayAdd`'s and the visualizations' additive blend, the flashes, two files) and every transition (crossfades, the soft-edged `Fade*` wipes, the `Slide*` moves) on both layers, as data rather than theme scripts; checked natively, offscreen on desktop and with a synthetic pack in headless Chrome (WebGPU, WebGL2) and Firefox. Scripted backgrounds and `#FGCHANGES` since 2026-10-21 (`docs/plans/scripted-backgrounds.md`): folders with a `default.lua` on either layer and as foregrounds, their Lua on the noteskins' sandboxed host in a VM of the song's own (the folder seen at `/Songs/<pack>/<song>/`), `InitState`, `On`, `GainFocus` and `LoseFocus` at the changes, foregrounds for their tweens' time, one fuel budget a frame and a stop for them all (a note on the results), drawn on StepMania's screen in the background frame on both shells; checked natively, offscreen on desktop and with a synthetic pack in headless Chrome (WebGPU, WebGL2) and Firefox. Their text (`BitmapText`) since, in the platform's sans-serif face. Their sounds since, on the play's sound. StepMania 3.9's and ITG's formats (`BGAnimation.ini`, `default.xml`, 3.0-style layer folders, which StepMania 5.1 itself plays only in quirks mode) since 2026-10-22, built natively as StepMania 3.9 read them (layers, particles, tiles, OpenITG's XML), on both shells. Their render targets (`ActorFrameTexture`) since, within 4 Mi pixels a song. Their movies since 2026-11-03 (`docs/plans/phase-8-gaps.md`, steps 2 and 3: a movie as an effect's second file, a script's movie sprite on its file's own clock, its frames drawn into a texture the script's quads sample); StepMania 3.9's formats' movie layers still draw nothing. Announcers since 2026-11-03 (decision 81, `docs/plans/announcers.md`; every line for pack authors in `docs/announcer-lines.md`): StepMania-family packs imported on the web (a folder, a `.zip` or a `.smzip`, stored in IndexedDB) and found in place on desktop (the song folders' `Announcers/`, zips too), chosen under Options → Sound with a volume of their own, and spoken where StepMania 5.1 speaks them (in play, on the results, on song select), Etterna's two names included, with our own lines in the same layout; our own packs, made with Kokoro, bundled since 2026-11-06, one built-in announcer on by default since 2026-11-17 speaking the game's language; checked by the library's, session's and UI's tests, whole plays on the session's fake clock, desktop's offscreen `announcer_flow`, headless Chrome under the user-activation autoplay rule with a generated pack, and the maintainer's local packs read by `local_announcers` (never copied).

**9 UI core & desktop.** UI core steps 0–6 done 2026-10-16 (`actor`, `ui`, the 2D pass, our theme `theme/`, `docs/plans/theme.md`: every web page is the theme's screens on the canvas, song select, options, results, the start prompt, calibration's menu and outcomes, the credits, the device notices; Dancing☆Onigiri's lyrics in the scene; no Yew; the play history, `docs/plans/play-history.md`); desktop parity steps 7.0–7.9 done 2026-10-16 (`docs/plans/desktop.md`: one session for both shells in `session/` and the import's core in `library/`; cpal with our own mixer and CoreAudio's latency, every music format, MP3 as StepMania 5.1 decodes it; the library read in place from folders and zips, simfiles and works; keys with the OS's stamps, controllers through gilrs; play with noteskins and their Lua, backgrounds, movies (since 2026-10-20 through the OS decoders and a sandboxed FFmpeg helper process; wasmtime dropped), a work's layers and lyrics, the theme's results and the history; calibration and device profiles; CI on Linux, macOS and Windows); next: the maintainer's checks on hardware (listed at the top of `docs/plans/desktop.md`), frame pacing: late with two frames in flight defaults on when a macOS display link is available, block with one elsewhere (`--pacing-report` compares all four); the follow-up held 120 Hz with no acquire-inferred misses in late·2 and 4.20 ms mean frame start to estimated shown; target gaps are now distinguished from observed repeats; fullscreen (direct presentation) measured 2026-10-22, where late pacing missed: a wait for a drawable is no longer a miss, and late pacing that keeps missing with its margin at its cap blocks until the window's size or fullscreen state changes (simulated, then rerun on the Mac: late·1 falls back, late·2 halves its misses and stays late; a whole fullscreen song of late·2 fell back on the fullscreen transition's stall, which no longer counts toward it, and is next again); macOS hardware video for checked H.264/HEVC/VP9 subsets implemented with exact seeks and software fallback, MP4/Matroska/WebM packets demuxed by the sandboxed helper (`video/helper`); Windows Media Foundation experimental and opt-in, wider stream classes next (decision 50); packaging done 2026-10-21 (`docs/plans/packaging.md`: an ad hoc signed `.app` in a zip and a `.dmg`, a Linux tarball, a Windows zip, built by `release.yml` for draft releases from tags); SDL3 if winit timestamps are a problem. Since 2026-11-25: Options became Settings at two levels with the experimental settings screen (2026-11-26 to 2026-12-10, `docs/plans/ui-levels.md`, decisions 123, 124 and 130); desktop's window opened as it was left and its cache folder kept to a size (2026-11-28), its opening under a loader as the web's (round DS-A, 2026-12-03 and 12-04, decision 127; the web's loader decided by the same rule, `ddi_ui::loader`, since round LD, 2026-12-10); the logging, a log file on desktop and a quiet terminal (2026-12-07 to 2026-12-11, `docs/plans/logging.md`, decisions 119, 131 and 132); the play history as a screen of its own (round HS, 2026-12-09)

**10 Later.** Replays done (2026-10-16, decision 49, `docs/plans/play-history.md` "Replays"): a kept play watched again on both shells from its results ("Watch replay"), from song select's plays list for a chart (P, or a long press on a phone's chart: newest first, the best marked, its results, removal) and its best (W), `#/play?replay=<id>` and desktop's `--replay`; its results checked against the record's, refusals said; the ghost of the chart's best play beside a play (off by default). Importing plays done since (`docs/plans/phase-10.md`; this note said "not done" until 2026-11-25), FFR levels, more rulesets and the chart editor too (the table above). Not done: music rate as a player option, FFR levels' timing against a real level's music

### Multiplayer

As of 2026-12-11, room model revision 25 (`ddi_room::ROOM_MODEL_REVISION`,
since 2026-12-01; revision 24 was of 2026-11-24).
Not one of the original phases: the maintainer authorized CPU practice
and invite-only rooms on 2026-11-10 ([handoff](plans/multiplayer-prototype-handoff.md));
each round since is a dated section of the
[progress note](plans/multiplayer-prototype-progress.md) (to round PC,
2026-12-05; the rounds of the room's settings, its pictures and its
results since are in `plans/ui-levels.md` and `plans/theme.md`), and the
decisions are 85 to 118, then 120, 121, 125 and 129. Reachable by everyone from the
start menu since 2026-11-14, where the mode is called Battle since
2026-12-01 (decision 125); on both shells.

What exists:

- **The room's model** (`crates/room`): rooms, matches of stages, roles
  (owner, co-hosts, the picker), readiness, standings and awards, the
  attack ledger, live play's contract and the audience's, as one pure
  crate that CPU practice's local authority and the private server's
  rooms both run. A stage's battle plan from its chart is a crate of its
  own (`crates/battle-plan`, since 2026-12-01), which the devices and,
  since revision 25, the server run: the server makes the plan from the
  room's shared song, the members' offers its fallback (decision 118),
  an offer by anyone but the picker or an operator kept until a second
  person offers the same plan (`plan-offers-v2`, round RM, 2026-11-30);
  every device holds a song someone else shared to the server's bounds
  before reading its chart (2026-12-08).
- **CPU practice**: a room on the device, no sign-in and no network, up
  to 72 CPUs (named from a roster) at ten levels (shown as stars) playing the whole
  chart.
- **Private online rooms** on the private server (`../ddi-server`, a Rust
  Cloudflare Worker with a Durable Object a room), signed in with Twitch,
  joined by invite link; the host's succession, co-hosts, one picker at a
  time, Kick; up to 73 competitors (people and CPUs) and 384 members.
- **Live stages**: everyone plays the same song at once on the room's
  clock, the others' fields drawn beside one's own about half a second
  behind or less; attack power earned by timing, full bars launched as
  shocks (mines that lock their lane) at a target the player's policy
  picks (Spread, Retaliate, Top score); a stage's standings and awards,
  a match's results; watching a stage (Play or Watch; a grid of fields
  or one competitor followed); late entry; CPUs in online rooms computed
  alike on every device.
- **Adaptive charts** (a match rule, the default): a player steps down
  the song's ladder at zero life and up after clean bars, ranked by the
  score as earned; since revision 23 each player starts on a chart of
  their own.
- **The audience**: people beyond the members watch by a link of its own,
  without signing in, through relays.
- **The host's Twitch**: bans and blocks mirrored to keep people out, a
  ban or a timeout heard in the room's chat making the room ask about
  that person again (round RT, 2026-11-25, decision 121), and the host's
  chat behind the play on each member's device, its emotes and, since
  2026-12-04, its emoji drawn as emotes from Noto's bundled set; a new
  room starts with the host's last choice of both, else Bans and Emotes
  (decision 116), each player's own "Twitch chat in rooms" Off by
  default.
- **A room's own songs**: a list apart from each member's library,
  uploaded when added, downloaded ahead by each device; who may add (the
  owner's choice); Song choice by the host or by the group (a draw
  among the players' choices); on desktop a song a song source found
  added without importing it (2026-11-26, decision 122); the server's
  operator removing a reported song (round AT, 2026-11-27).
- **A room's rules and settings in Settings** (round ST3, 2026-12-01):
  This room first while in a room (match rules held and applied together,
  room settings and the player's own part at once), Battle → When you
  host for what a new room starts with, in place of the Rules pop-up and
  Host options (decision 124); changes held as a match starts kept
  (round RHC, 2026-12-10).
- **The stage's screens since 2026-11-25**: the quit button and the
  volume in the top-left corner and the miniatures in level rows (round
  PC, 2026-12-05, decision 129); a stage's results revealing its grade
  and its standings moving to the match's new order (round SR,
  2026-12-05, `plans/theme.md`).
- **Around it**: the server's operator panel; usage statistics and the
  web's error reports, said in the privacy note (`site/privacy.html`);
  the terms of use for rooms and uploads (`site/terms.html`, round TU2,
  2026-11-27, decision 120; its wording approved 2026-11-26, not
  published until the maintainer has read the two pages), both written
  as one person, the developer, says them; bots for testing rooms (a
  development tool, `--mp-bots`).

What is provisional, in one paragraph: the numbers and many rules are
first versions, each named and versioned in the code (about 60
`PROVISIONAL` markers) and listed in the progress note's "Provisional
choices" (about 180 rows; counts from the review of 2026-11-25; round
HY marked 30 of the rows decided, retired or answered the same day),
with its "Open questions". They wait on different things: real players' use
(live timing, readiness windows, the room songs' and the audience's
bounds), play-testing (the attack rules, shock placement, settlement,
Adaptive's steps, DDI's combo weights, the battle's voice, the views of
large fields), measuring the CPUs against people (no CPU level has been),
and real Twitch traffic (the chat's budgets, the emote atlas).
Unverified in the real world: the ban mirror met real Twitch once, the
maintainer's run with a second account on 2026-11-25 (round BM: joins,
kicks, picks and blocks kept out as built; a timeout then a kick let the
person back in during the timeout, its cause not found by reading, the
server's reading made stricter and a retest written down); the web's chat
sockets are untried (`plans/multiplayer-twitch.md`, "Still unverified");
and one session with real people (5 to 15, 2026-11-16, at about revision
11) is the only one; since then the maintainer, bots and fakes. Outcomes
are self-reported (decision 101).

### Beyond the original plan

Controller hints and reachability (bindings/reachability implemented 2026-10-27;
[plan](plans/controller-hints.md)): detect Xbox, PlayStation and Nintendo
families conservatively, with generic glyphs and saved per-controller hint
overrides. Resolve hints from actual bindings and the active device. The
[reachability audit](research/controller-reachability.md) records gaps in
song-select entry points, empty search, results focus, binding capture and
editor controls. Defaults retain positional Confirm/Back and North shortcuts,
add West for More and contextual shoulders, and separate editor Place/Listen.
Reachability fixes now precede the remaining hints work (decision 73). All free-text entry
may use a keyboard (no virtual keyboard); numeric editing and continuation
after typing must work with controllers. Track browser/OS activation limits
separately. More menus, results focus/scrolling, explicit binding capture,
controller editor operations and numeric forms are implemented. Detection,
hints and overrides are next; dance-pad and arcade hint profiles are deferred.

Start menu (implemented 2026-10-21; [plan](plans/start-menu.md)): a
Singleplayer-first entry before song select, disabled Multiplayer hint
(Multiplayer opens the multiplayer home since 2026-11-14, decision 88;
the two read Freeplay and Battle since 2026-12-01, decision 125),
Options (Settings since 2026-12-01) returning to its caller, and desktop Quit. Back from ordinary
song browsing returns to the silent menu in one press, preserving its filter
and place; Clear resets search explicitly. Web Start is `#/`, Songs is
`#/select`; app-owned history preserves callers across reload. The shared
`TitleMenu` actor boundary prepares future theme work.

Done beyond the original plan: calibration that converges on the real
gameplay path, per-device audio/display offset profiles (their banners and the prompt's new-device step went 2026-10-29, decision 76),
receptor snap, fail fade, cancel gesture, debug overlay, calibration drawn
with the chosen noteskin (2026-10-14; in the audio test, which hides the
notes, with the beat held still so that a skin pulsing on it gives no
cue, and any key judged for the one lane but shown on its own receptor),
a search over the
song list (2026-10-14: every word typed found in a song's title, artist,
their transliterations, pack, credits, chart names or step artists,
ignoring case, accents, width and katakana/hiragana, and in romaji both
ways: fields with kana and the transliterations romanised (kana in
Hepburn) and reduced to one romaji spelling, so `sakura` finds さくら and
かくめい finds 革命 transliterated `KAKUMEI`, while Latin fields are
matched only as written (no `Lemon` for `moon`); from three characters,
two with any beyond ASCII (Japanese), or on a space or Enter;
the packs it finds songs in open, other styles with matches offered; kept
across a play; `/` to search, Enter or Down into the list; songs imported
before it are found by their transliterations once imported again), and
autoplay in play pressing on the judged timeline, exact under any
calibrated offset (2026-10-15; calibration's autoplayer still follows the
heard or drawn cue).

Song select navigation (2026-10-20): all four arrows browse songs with
provisional continuous motion, isolated difficulty pairs, opposite-pair
chaining and capped accelerating holds. Timings come from the maintainer's
local calibration tool; both shells share the recognizer, physical release
routing and list motion (`docs/plans/song-navigation.md`, decision 53).

Favorite songs (2026-11-18): a heart on song select (a click, F, More)
marks a song, kept per device by its library id, and a Favorites pack at
the top of the list gathers them, left out while searching; singleplayer
and a room's picker, never a share (`docs/plans/song-navigation.md`,
"Favorites").

Chart ratings (2026-11-18, decision 84): MSD, Etterna's chart difficulty,
translated for four keys (`crates/msd/`) and shown in place of the songs'
numbers, with a skill radar on song select, each behind an option Off by
default, until a rating of the game's own replaces it
([`msd-ratings.md`](plans/msd-ratings.md)). Since 2026-11-20 (round SLB)
the radar is always there, the DDI estimate is the default, and From the
song draws a Groove radar of StepMania 5.1's radar values; song select's
song side is a title band over two squares (the cover and the radar), and
a room's song select has its players as a foldable panel at the right
([`song-navigation.md`](plans/song-navigation.md)). DDI song select shows qualified
skills at the chart's displayed level, marks structurally inactive skills, and
leaves gaps for unavailable estimates. Which skills qualify, by a chart's
size, its mines and its level, widened through 2026-12-11 (the
1,201–3,200-note band and, with mines, the 901–1,200-note one); the
estimator's own documents say where each stands
([`msd-ratings.md`](plans/msd-ratings.md), `crates/rating/README.md`).

Additional onigiri-free charts (2026-10-18): Options can expose 5-key →
Single, 7-key → Solo, 9A → Double and 9B → Techno 8-panel versions alongside
their originals. Only the generated versions are assisted by this feature;
indexes, original digests and replays remain stable. See
[`chart-simplification.md`](plans/chart-simplification.md).

Additional center-free pump charts (2026-10-24, decision 60): on by
default, pump single and half-double charts → Single and pump double →
Double, the center removed and each pad turned an eighth clockwise,
assisted, their holds still ticked as pump's; since 2026-10-25 (decision
62) listed by default only where a style lacks the difficulty, and marked
in song select. See
[`chart-simplification.md`](plans/chart-simplification.md).

Pump single and 5 keys converted to each other (2026-10-25, decision 64):
off by default, every lane kept, marked in song select but not assisted,
played by the original's rules. See
[`chart-simplification.md`](plans/chart-simplification.md).

Menu backgrounds (2026-10-18): cached Gaussian-filtered images replace the
offset copies. Filtering runs once at 256 pixels on upload; frames draw
one sprite per layer. Sharp pictures keep separate cache entries, including
the start prompt's central picture (`docs/plans/theme.md`).

Built since 2026-11-25 (added 2026-12-11; each in its plan):

- **Settings** (2026-11-26 to 2026-12-10, decisions 123, 124 and 130;
  [`ui-levels.md`](plans/ui-levels.md)): Basic and Advanced, the words
  at each level, a home and seven sections of cards, choosers, dials and
  pictures the game draws, a room's rules among them, its pictures
  drawn ahead; the **experimental settings** screen (2026-11-28,
  `#/experimental`, `--screen experimental`) for the hidden switches, a
  log level and desktop's cache size and log file.
- **Song sources on desktop** (2026-11-26 to 2026-12-01, decision 122;
  [`source-plugins.md`](plans/source-plugins.md)): native plugins over a
  versioned protocol, "This computer" built in behind its own switch,
  Find songs, a found song played, imported or added to a room, its
  plays kept.
- **The play history screen** (round HS, 2026-12-09;
  [`play-history.md`](plans/play-history.md)): every kept play of every
  song, newest first, from Freeplay's song select (More and H).
- **The results** (`plans/theme.md`): the grade revealed on a counter's
  wheel (round AN, 2026-11-28, a first version to tune), the smallest
  step to DDI's next letter under it (round GH, 2026-12-05,
  [`ddi-ruleset.md`](plans/ddi-ruleset.md)), buttons that say what
  happens next (round RB, decision 128), a room's standings moving to
  the match's new order (round SR).
- **The logging** (2026-12-07 to 2026-12-11, decisions 119, 131 and
  132; [`logging.md`](plans/logging.md)): one subscriber for both shells,
  a log file on desktop, the web's console by level, records worded so
  that nothing names a person or their files, and a player's terminal
  left quiet.
- **The desktop app's opening** (round DS-A, 2026-12-03 and 12-04,
  decision 127), its window opened as it was left and its cache folder
  kept to a size (2026-11-28; [`desktop.md`](plans/desktop.md)).
- **The dusk sky** (2026-12-05, decision 126) and **a play's corner**
  (round PC, 2026-12-05, decision 129).


### Known gaps before phase 9 (2026-10-15, reviewed 2026-10-22)

Everything known to be missing, approximate or unchecked before the
desktop build, gathered in one place; what has been built since is
removed. Items marked *new* were found in
code comments or test reports and were not written down before; the
others point to where they are described. Corrected 2026-11-25 where it
had become false (the chart editor is built; a phone was tried) and
2026-12-11 (the generated backgrounds' default); not reviewed again as a
whole, and multiplayer's gaps are in its section above and the progress
note.

Charts and import:

- *New:* `.sm` routine charts keep only the first player's notes
  (`crates/chart/src/formats/sm.rs`, module doc); routine and couple are not
  played anyway (`docs/plans/pump.md`).
- *New:* `#ATTACKS` (song and chart) is parsed, but no modifier is ever
  applied; per-note `{mods}` are skipped (section 2.1).
- `.lrc` lyrics, jackets, CD titles, `.ssc` per-chart `#MUSIC` and
  `#PREVIEW` are used since 2026-10-21 (`docs/plans/format-gaps.md`);
  `#PREVIEWVID` plays in song select's banner place since 2026-10-22
  (`docs/plans/lane-covers.md`, "Preview video").
- *New:* zips with encrypted entries, XZ or PPMd compression, or
  several disks are refused (`crates/library/src/zip.rs`; Deflate64,
  bzip2, LZMA and Zstandard are read since 2026-10-22,
  `docs/plans/format-gaps.md` decision 11).
- Layouts not played (couple, routine, techno, kb7, para, ez2, …) are
  left out with a note (decision 27); KSF, BMS and `.osu` are not
  read (section 2.1); FFR levels play by FFR's rules only where each
  chart is left to its game (decision 58), and are timed as R^3 times
  them (its half frame and music start, 2026-10-22,
  `docs/plans/phase-10.md`) but not yet checked against a real level's
  music (Flash's MP3 decode); keysounds are a non-goal
  (section 1).
- Korean and Chinese legacy encodings are told apart by a heuristic
  (`ddi_library::legacy`, `docs/plans/format-gaps.md`): a short title
  may still be misread.
- Songs imported before a change need importing again to gain it:
  transliterations for search, pump charts, legacy skins' files,
  Shift-JIS, Korean and Chinese text, background files named with `,`
  or `=`, lyrics, jackets, CD titles, chart and preview music, FFR
  levels' timing as R^3's (this section; `docs/plans/format-gaps.md`,
  `docs/plans/pump.md`, `docs/plans/legacy-skins.md`,
  `docs/plans/phase-10.md`, decision 31).

Rules and options:

- *New:* the `itg`, `itg-fa+`, `sm5`, `ddr-a`, `ddr-x`, `ddr-extreme`,
  `ffr` and `danoni` presets exist; R^3's own options (autofail, another
  judge window) are not built, nor DDR X2 to 2014's rules
  (`docs/plans/rulesets.md`).
- Not built: music rate, a separate judge
  offset (section 3.3); LIFE4's standings and the
  FLARE SKILL total (across plays and DDR's versions;
  `docs/plans/rulesets.md`). The battery is an option of the StepMania
  presets, not a preset (`docs/plans/rules-options.md`).
- DDR A windows and gauge are approximations (section 7), as are its
  FLARE drains (community estimates), DDR EXTREME's and DDR X's life
  bars (StepMania 3.9's) and DDR X's windows (the 60 fps table quoted
  before DDR A; `docs/plans/rulesets.md`);
  the shock window and hide time are not measured (decision 42);
  `#COMBOS` has no miss counter and comes from `.ssc` only (decision 43);
  ticked holds' known deviations (`docs/plans/pump.md`).

Play screen:

- O.K. / N.G. for holds and DDR shock rows show over their lanes, a
  little past the receptors, animated as StepMania 5.1's `_fallback`
  `HoldJudgment` (2026-10-16; `render::scene::hold_judgements`, the
  ruleset's names: "Held" and "Let Go" under ITG), centered there and
  sized to fit the lane; none in the pump game (StepMania's
  `HoldJudgmentY` −99999 there), and with ticked holds only the shocks';
  under Dancing☆Onigiri's rules its freeze judgement, still, for 60
  frames, beside the tap judgement as danoniplus places it (two arrows
  right, 1.4 down). Drawn as text in our HUD face, not as the default
  theme's graphic (StepMania's `_fallback` has none; no noteskin carries
  one); StepMania's squash at the end is a fade here. The play ends once
  the last O.K. or N.G. has shown (`Player::end_time`; StepMania keeps
  drawing judgements through its out transition).
- *New:* a skin's `Def.Sound` is kept silent
  (`crates/noteskin/src/lua/convert.rs`); the game's own mine sound and
  assist clap, made in code, are the event sounds
  (`docs/plans/rules-options.md`).
- *New:* shock rows are drawn as the skin's mine; StepMania skins have no
  shock graphic (decision 42).
- *New:* in the calibration audio test the beat is held still, but a
  skin effect timed in seconds still runs and could give a visual cue.
- Hold checkpoints show no judgement word (`docs/plans/pump.md`);
  Dancing☆Onigiri's rank X is not shown (decision 28).

Menus:

- *New:* search: a controller reaches the field (Up from the list's
  top), clears it and leaves it where the list was (2026-10-22,
  `plans/song-navigation.md`), but types only with a keyboard (a browser
  needs `/` or a tap; no on-screen keyboard); a short query or Enter on a large
  library opens most packs (not yet tried on the maintainer's full
  library); kanji titles without a transliteration are not found by
  romaji (no reading dictionary); input methods tried by the
  maintainer in Safari on the published URL (2026-10-22).
- The skin preview shows the chosen skin only; lifts and fakes are not in
  its demo (`docs/plans/skin-preview.md`).

Audio and video:

- *New:* Firefox: the maintainer saw lag and a slow "preparing audio…"
  on a song with a software-decoded movie, not reproduced headless and
  not seen again after the refresh-rate fix
  (`docs/plans/video-backgrounds.md`). An autoplay that failed before
  the judged-timeline change needed a calibrated offset near 100 ms,
  which may mean Firefox reports no output latency there; unchecked.
- wasm memory grows after a fallback decode of Ogg Vorbis or MP3 (Opus
  decodes in a worker that is ended after); previews decode the whole
  song (sections 2.3, 7).
- Videos: AV1 does not play, the module is 2.4 MB, Firefox's colors
  for SD movies are its own, MP4 through WebCodecs and movie audio are
  later (section 7, `docs/research/video-backgrounds.md`,
  `docs/plans/video-backgrounds.md`); `-random-` and random movies play
  since 2026-11-03 (`docs/plans/phase-8-gaps.md`, step 1).
- Phase 8: the generative backgrounds of the phase's deliverable are
  drawn from the music alone (not the play's events), four looks the
  player chooses from, in place of a missing song background and
  optionally over a picture, since 2026-11-05
  (`docs/plans/phase-8-gaps.md`, steps 4 and 5; its step 6, their
  decision and documentation here, is left); since 2026-12-05 the dusk
  sky, drawn without analyzing the music, is the default and Off, the
  plain ground, went (decision 126). The named background
  effects (2026-10-21) and scripted backgrounds and `#FGCHANGES` (their
  Lua, text, sounds, StepMania 3.9's and ITG's formats and render
  targets, by 2026-10-22) are done, their movies with StepMania 5.1's
  random movies and a movie as an effect's second file since
  2026-11-03 (`docs/plans/phase-8-gaps.md`; StepMania 3.9's formats'
  movie layers still draw nothing).

Noteskins, Lua and models:

- Center notes for the other bundled skins (`docs/plans/pump.md`; pump
  skins, `NoteSkins/pump/*`, since 2026-10-16); OutFox's `global/` skins
  (`docs/plans/noteskins.md`); StepMania 5.1's "newskin" format
  (`docs/research/noteskins.md`).
- *New:* legacy actor files' `Quad`, `BitmapText`, `ActorScroller` and
  `BGAnimation` are not drawn (`crates/noteskin/src/legacy.rs`); the cabinet
  light effect clocks are reported and ignored (`crates/noteskin/src/actor.rs`).
- *New:* quads beyond one device buffer in a frame are not drawn
  (`crates/render/src/textured.rs`).
- *New:* a bundled skin's Lua stopping is untested (none stops).
- Known drawing differences and Lua gaps (`docs/plans/noteskins.md`,
  `docs/plans/lua.md`), model features left out
  (`docs/plans/models.md`), Lua actors drawn by the built-in skin
  (`docs/plans/lua.md`), the VM's known costs (`docs/plans/piccolo-fork.md`),
  NotITG's mods (`docs/plans/legacy-skins.md`); a skin's Lua state over a
  retry, skin images' storage (section 7).
- A phone: the maintainer tried the touch controls on one on
  2026-11-21 (`docs/plans/touch-controls.md`, round TC2); Safari was
  last checked by them on 2026-10-22, before multiplayer, and a desktop
  touch screen never. (WebGPU in Firefox is the maintainer's everyday
  setting; headless Firefox has no adapter.)

Dancing☆Onigiri:

- *New:* the danoniplus sample "Combative InstinctⅡ", chart 2 (5 keys),
  imports with no notes and ends at once; unexplained (a quirk of the
  sample or of the importer), left as is.
- Key-group switching, `playbackRate`, divided external dos,
  `wordRev_data`; two-row and other key modes; key patterns past the
  first; layers' color boxes, transforms and script-computed positions
  (phase 6, decisions 25–27, `docs/plans/overlays.md`,
  `docs/plans/danoni-skins.md`).

Input and browsers:

- *New:* Firefox's coarse timestamps (`resistFingerprinting`) are named
  as a risk with "detect and warn" (section 7), but nothing detects them.
- Safari on the published URL checked by the maintainer (2026-10-22):
  the loader drawn at once, Start after song select, the preview after
  a play, pump charts with ticked holds, the search field, the
  msmpeg4v3 movie.
- WebHID left out; Safari takes no pad press as a gesture; small touch
  targets on phones; storage eviction without `persist()`; a browser
  refusing the sRGB view (phase 7, section 7).

Tooling:

- The local-corpus tests (differential, autoplay, skins, Lua) are opt-in,
  not in CI (phase 1, `AGENTS.md`).

### What comes next (the maintainer, 2026-11-25)

After the review of 2026-11-25 the maintainer set the direction: before
public play, their own list below, in their order. Each item is their
wish in a few sentences and **needs design**: nothing here is designed
or decided beyond the wish. Under each, the questions a design will have
to answer that are already visible from the code and from the licensing
rules (`AGENTS.md`, "Licensing and attribution"); none of the sites
named was looked at for this list.

1. **FFR as a source.** Search and load songs and charts from FFR
   (FlashFlashRevolution), at least on desktop, perhaps as a plugin as
   the DanOni URL importer is, so that they can also be shared into an
   online room. Needs design. Visible questions:
   - FFR's terms of use and robots rules for searching and downloading
     by a program, and whether a search needs an index of its own.
   - FFR's content is not ours to redistribute (section 2.1: the
     importer is for user-owned data). A song added to a room's list is
     uploaded into the room's share and downloaded by every member
     (decision 106); room shares are readable by anyone holding their id,
     not only by members (`docs/plans/shared-songs.md`, "Room shares").
     Whether a downloaded level may be shared into a room at all, and to
     whom, is the first question. For songs a person already has, the
     maintainer answered on 2026-11-25: nothing is blocked by where a song
     came from, rooms are private and their uploads temporary, and the
     uploader is responsible for having the right to share it; the terms
     of use, an upload notice and a contact for reports were drafted for
     their approval (round TU). A source that fetches from FFR is still
     this item's open design.
   - The precedent: the DanOni URL import is a user-triggered single
     download of one work, desktop only (not the web, not Windows), in
     a separate native helper with public-address checks, limits and
     pacing, and no robots request because a person asked for that one
     work (decision 51, `docs/plans/danoni-importer.md`). Whether FFR
     follows that shape, and whether it needs a helper at all: the game
     already reads FFR levels and a SWF's chart and music natively
     (`ddi_library::ffr`, `swf`, `docs/plans/phase-10.md`), and plays
     them by FFR's rules (`ffr`, decision 58).
   - The web: a browser cannot fetch another site's files without that
     site's leave (CORS); a proxy through our server would make our
     server the one redistributing.
2. **Other sources the same way.** stepmaniaonline.net,
   zenius-i-vanisher.com (its v5.2 simfiles), etternaonline.com,
   possibly more. Needs design. Visible questions:
   - Each site's terms and robots rules, whether downloads need an
     account, and what rate is acceptable.
   - What each serves (single songs, packs as zips) against what the
     import reads (`.sm`, `.ssc`, `.dwi`, zips and `.smzip` with the
     compression methods of `docs/plans/format-gaps.md`), and which
     format version "v5.2" names and whether our readers cover it.
   - Most of these songs carry commercial music under no licence to
     share; the same question as FFR's for a room's share, and the
     share's limits (100 MB a file upload on most Cloudflare plans,
     `docs/plans/shared-songs.md`; 100 songs a room's list).
   - How a song's source travels with it (where it came from, for the
     credits and for a room's list).

   For items 1 and 2, the maintainer then asked for a plugin interface
   that a site's own maintainers could implement, native and desktop
   only, as the DanOni importer is. Its design, with the choices left to
   the maintainer: [Song sources: native plugins](plans/source-plugins.md)
   (2026-11-25; its choices decided 2026-11-26, decision 122). Status
   (2026-12-11), desktop only: built are the protocol and its test
   vectors, the host that starts each plugin as a process of its own
   (exactly the program it hashed, since 2026-12-01), the store of
   fetched songs (memory first), the SDK's start in this repository with
   a well-behaved and a misbehaving test plugin (stage 1, 2026-11-26);
   "This computer", a source built in behind its own switch, and Find
   songs from song select's More, a found song played without importing
   it or imported (stage 2, 2026-11-26; imported in place since round
   PH, 2026-11-27); a found song added to an online room without
   importing it (stage 3, 2026-11-26); one ordered level of how far a
   source's songs may go, play, rooms or keep (round RC, 2026-11-27);
   every play of a found song kept with where it came from, and the
   songs played before from each source (round PH); the plugins' rows,
   now in Settings → Songs at Advanced (stage 4, 2026-11-28). No plugin
   for any real site exists, and the game ships none. Still open
   design: each site's terms, robots rules and pacing, what a site's
   songs may go into a room (the level is a plugin's wish the game
   honors, not a protection), the SDK's own repository, and the web,
   which has no plugins.
3. **A settings revamp.** A better hierarchy, and previews for each
   option beyond today's live field preview: the choices side by side
   where what they look like matters. Most of the work is deciding each
   option's interface. Needs design. Visible questions: Options today is
   one screen of sections built from the settings for both shells
   (`ddi_ui::screens::options_model`, `options_shell`), with one field
   preview (`ddi_render::field_preview`, P to change its layout), a
   skin's parameters under Arrows and a play's own options on the start
   prompt; which options get a preview and of what; what several
   previews at once cost on WebGL2 and on phones; how it meets items 7
   and 8; keyboard, controller and touch, reduced motion and the
   languages' walk (`l10n_tests.rs`); stored settings keep reading.
4. **A credits revamp.** Complete but not all at once: those directly
   involved, those indirectly, and the tools, libraries and asset
   bases, simple first with the detail on opening an item. Needs design.
   Visible questions: the Credits screen is generated
   (`xtask gen-credits` from each `PROVENANCE.toml`, the fonts' own
   copyright notices, `video/FFMPEG.toml`, `credits/THIRD_PARTY.toml`
   and the Rust crates' licences, not from `REUSE.toml`, into
   `target/credits/credits.json` and `credits-desktop.json`,
   `ddi_library::credits`); none of those sources
   says whether an entry is direct or indirect involvement today; the
   attribution CC BY asks for must stay reachable in the game (section
   8), and the Rust libraries' licence texts must still ship; the
   privacy note's and the terms of use's folds live there too.
5. **Music on the main menu, and the dancing hand behind it.** Its
   animation may change with the focused submenu. Needs design. Visible
   questions: the start menu is silent today by design (the preview's
   sound belongs to song select, `docs/plans/start-menu.md`); a browser
   starts sound only from a person's press (Safari only inside it), so
   the web's menu cannot play before the first input; which music, and
   under what licence and attribution; the hand plays a chart's notes as
   an autoplay, so it needs a chart and its timing to dance to, and it
   has a frame budget (`hand-load-v0`); the web's loader and first
   screens are readied before the fade (`AGENTS.md`, "Deployment"); the
   one Volume, reduced motion, and the announcer's song-select intro.
6. **A calibration revamp,** perhaps calibration done automatically in
   the background as a person plays. Needs design. Visible questions:
   decision 76 keeps calibration quiet and applies nothing from the kept
   plays ("as the maintainer asked"), which an automatic correction
   would revise; the audio and visual offsets are told apart only by
   the muted and the hidden tests (section 2.3, the timing model in
   `AGENTS.md`); offsets are per device profile; what a correction made
   during plays does to kept plays, replays and bests, and in a room;
   Firefox's coarse timestamps are not detected (known gaps).
7. **Two UI levels.** Basic, the default, without jargon or technical
   detail, and Advanced, for people who know the genre and
   StepMania, Etterna or ITGmania, switched in the settings. Needs
   design. Visible questions: which options and words are jargon (other
   games' ruleset names, MSD and the Groove radar, timing windows'
   names); whether Advanced only adds rows or also changes wording (two
   wordings a message in every language); what Basic does with a
   setting already changed; the convention that UI text avoids other
   games' jargon (`AGENTS.md`, "Conventions").
8. **A hidden settings screen** like a browser's `about:config`, for
   experimental and advanced options. Needs design. Visible questions:
   what is hidden today (`Settings::multiplayer_rules_first` and
   `multiplayer_watch_link`, the sharing switch `#/?share=1`, desktop's
   flags, the developer screen `crates/ui/src/dev.rs`) and the testing
   parameters (round HY is listing them, 2026-11-25); how it is reached;
   whether its values persist and how they reset; whether its entries
   are translated messages or data.

   Items 3, 7 and 8 are designed together, with the choices left to the
   maintainer: [Basic and Advanced, the settings' hierarchy and a hidden
   settings screen](plans/ui-levels.md) (2026-11-26; its stage 1, the
   level and Basic hiding Options' Advanced rows, built the same day on
   the plan's recommendations; on 2026-11-26 the maintainer chose the
   switch's words, "Show advanced options: Off / On", and leaned the
   rows toward Advanced; its stage 2, the plain words at Basic and
   today's at Advanced, built the same day; its stage 3, Options
   regrouped into the plan's tree of twelve sections, built 2026-11-27
   on the plan's recommendation for the tree; its stage 4, the
   experimental settings screen, built 2026-11-28 on the plan's
   recommendations for how it is reached, its entries' language and its
   day-one list; round ST1, built 2026-12-01 on the options redesign the
   maintainer approved: the screen called Settings, seven sections in
   groups with second places, a home with a find field, Ctrl+Comma and
   the Mac's Settings… menu item; round ST2, built the same day: a
   section's settings as cards with a picture of their choice, the
   arrows between cards and minus and plus on one, the Preview key in
   place of the field preview beside the list).

   Status (2026-12-11): items 3, 7 and 8 are built (decisions 123 and
   124). Since stage 5 (2026-11-29) a row's choices open side by side in
   a chooser over Settings, and the start prompt's options open the same
   choosers (round CH5, 2026-11-30); a room's rules and settings are
   Settings' This room and Battle → When you host (round ST3,
   2026-12-01); a number has a dial, an On/Off row its two sides drawn,
   a rule needing a sentence an Explained chooser (rounds ST4 and ST5,
   2026-12-01); and rounds PX-A to PX-M, LR, PN and BP (2026-12-01 to
   2026-12-09) drew the pictures with the game itself (the field and a
   play's scenes in the player's skin, Battle's stages, the sounds heard
   and shown, the room's screens), the dusk sky behind them (decision
   126). Settings' pictures are drawn ahead while the player idles on
   any screen but gameplay (rounds PL, PA2 and PA3, 2026-12-09 and
   12-10, decision 130). Still open: a simplified performance selector,
   to design first (the maintainer, 2026-11-27); questions 3 to 8 and
   10 to 16 of the plan's section 8 were built as recommended without
   an answer of the maintainer's (the tree's, question 9, came with the
   approved redesign); Settings' new words in Japanese are agents'
   drafts.

   Item 4 has a design for the maintainer to decide:
   [The credits revamp](plans/credits.md) (2026-12-11). Its stage 0 is
   built (what was wrong or missing in the credits' licence notices and
   sources); the maintainer accepted its recommendations and chose
   the screen's shape on 2026-12-12, a roll with a detail view over
   it, and nine choices are still open. The screen itself is not
   built.
   Items 5 and 6 are not started (2026-12-11).

Below these, later:

- **Browse rooms and Find match** (decision 85; Public rooms and
  Quickplay on the Battle home, shown as Coming soon). Not designed past
  the screen studies (`docs/plans/multiplayer-ui.md`). From the review of
  2026-11-25, what they would need: what a host can do to strangers
  beyond Kick, closed admission and a new invite link (reports, bans
  beyond one room, rules for room and display names); whether a public
  room may pass a member's uploaded songs to strangers (room uploads are
  people's own simfiles, often not theirs to share); whether
  self-reported outcomes (decision 101) stay acceptable; rate and abuse
  limits beyond the present per-network ones; whether browsing needs a
  sign-in; the server's room registry exists (its README, "The
  registry"). Find match needs all of that and more: rooms the server
  runs (today the host's device drives the picks and every device
  computes the CPUs, decision 103), a song pool the server may serve to
  anyone (only the bundled songs qualify today), a skill bracket (the
  DDI estimate and the CPU levels are not a player's rating), and
  checked results, such as plays judged by the server from the play logs
  the engine already records.
- **The first desktop release: on hold** (the maintainer, 2026-11-25).
  Ready: the packages and the tag-triggered release workflow
  (`docs/plans/packaging.md`), never run. What it would decide first
  (the review's list): Windows without the video helper (movies fall
  back to the song's background), no notarization, Apple silicon only
  on macOS, the Linux baseline (glibc 2.39), the release's language gate
  (Japanese is reviewed by agents only), and phase 9's open items above.
  The Linux baseline no longer holds as written: since early December
  2026 GitHub's `ubuntu-latest`, on which `release.yml` builds the Linux
  package (as CI's Linux jobs run, `AGENTS.md`, "Deployment"), is
  Ubuntu 26.04 rather than 24.04, and a package built there needs that
  release's glibc or newer, not 2.39. The package check
  (`tools/danoni-importer/build.py`'s `native_dependencies`) checks only
  which system libraries the executables need and where they are found,
  not the glibc symbol versions they require, so it would not catch the
  change. Which baseline the release builds for (24.04's glibc 2.39, an
  older one in a container, or 26.04's) is a decision for when the
  release comes off hold, not made now (`docs/plans/packaging.md`).
- **A second session with real people** when it can happen (the
  maintainer: maybe in a few weeks). Most provisional numbers wait for
  it (section 5, "Multiplayer"); attacks in online rooms, Song choice by
  the group, own charts, a room's song list and Kick have met only the
  maintainer, bots and fakes.
- **A native Japanese review** when one can happen (not to be counted on,
  the maintainer said): Japanese is shipped with every message reviewed
  by agents and none by a person (`locales/ja/reviewed.toml`); on
  2026-12-11, 165 messages new or changed since their review are
  unverified drafts (`xtask l10n report ja --unverified`), 3,081
  reviewed by agents.

## 6. Decisions (1–7 confirmed 2026-10-06; 8–10 made with phase 5, 2026-10-07; 11–12 with phase 7, 2026-10-07; 13–19 with phase 8, 2026-10-08; 20–29 with phase 6, 2026-10-08/09; 30–33 with the loose ends, 2026-10-09; 34–35 with the background videos, 2026-10-10; 36 with noteskins, 2026-10-10; 37–39 with bundled noteskins and skins' scripts, 2026-10-12; 40 with pump layouts, 2026-10-13; 41 with the overlays, 2026-10-14; 42–44 with the local corpus sweep, 2026-10-14; 45 with the UI core, 2026-10-15; 46–47 with desktop parity, 2026-10-16; 48–49 with the second layer and replays, 2026-10-16; 50 with native video, 2026-10-17; 51–52 with DanOni URL imports and simplified charts, 2026-10-18; 53–54 with song navigation and the video helper, 2026-10-20; 55 with the rules options, 56 with skin parameters, 57 with more rulesets, 2026-10-21; 58–59 with FFR's and DDR X's rules, 2026-10-22; 60 with center-free pump charts, 61 with the start prompt's loading, 2026-10-24; 62–84 each with its work, 2026-10-25 to 2026-11-18, dated in its entry; 85–115 multiplayer's, made 2026-11-09 to 2026-11-25 and recorded here 2026-11-25; 118 the server's battle plans, 2026-12-01; 119 the logging, 2026-12-07; 120–132 recorded 2026-12-11 from the plans, each dated in its entry, 2026-11-25 to 2026-12-11)

Each decision names the screens as they were when it was made: Options' sections and rows are Settings' since 2026-12-01 (decision 124), and Singleplayer and Multiplayer are Freeplay and Battle (decision 125).

1. **Licence: MIT.** Bundled songs keep their own licences in `assets/songs/*/LICENSE`.
2. **Rendering: wgpu from day one** (WebGPU + WebGL2 fallback), not Canvas2D, because desktop parity is a stated goal and heddobureika already proves the wgpu+Trunk path. Costs ~1 MB on the wire.
3. **Menus in Yew, gameplay in wgpu.** Same split as heddobureika; the HUD stays in the renderer so it exists on desktop. Superseded by decision 45 (2026-10-15).
4. **Frame-based sources map onto the 48-ticks-per-beat grid via a synthetic tempo** (75 BPM: 1 frame = 1 tick at 60 fps, 2 ticks at 30 fps) instead of adding a seconds-based position variant. For Dancing☆Onigiri at playback rate 1, danoniplus plays note frame `F` at `(F − blankFrame + floor(adjustment)) / 60` seconds into the music file (the fraction of `adjustment` cancels out in v51; `formats-ffr-danoni.md` B8), so a chart's `offset_seconds` is `(blankFrame − floor(adjustment)) / 60`, per chart since `blankFrame` and `adjustment` are.
5. **Deploy path: lowercase `--public-url /ditoditoinfinito/`** derived in the workflow from the repo name, with hash routing. Correction (2026-10-07): on a custom domain GitHub Pages serves the project path **case-sensitively** (`/DitoDitoInfinito/` and `/ditoditoinfinito/` are different URLs), so the repository was renamed to `sugoijan/ditoditoinfinito`; the local folder keeps its mixed-case name.
6. **Branch: `main`** (matches landing-page and heddobureika).
7. **MVP ruleset presets: `itg` and `ddr-a`.** DDR A+ exact windows are undocumented, so `ddr-a` uses the community frame table (±16.7/33/92/142 ms) and is labelled approximate in the UI.
8. **Imported songs live in IndexedDB as `Blob`s, not OPFS** (2026-10-07). The access pattern is write once, read whole files, which IndexedDB handles everywhere; OPFS is absent in Firefox private windows and Safari gained main-thread writes only in version 26. One code path instead of two.
9. **Fallback decode: Ogg Vorbis and MP3 in the app, Ogg Opus in a worker fetched when needed** (2026-10-07, Opus 2026-10-16): browsers decode MP3/WAV/FLAC natively, and each extra Symphonia codec costs wasm size. Since 2026-10-16 the fallback decodes MP3 too, as StepMania does (decision 46). Opus first had no pure-Rust decoder; now `rusty-opus` 1.0.1 (BSD-3-Clause) matches libopus within float rounding (desktop's decoder, `docs/plans/desktop.md` 7.0), and the bundled songs are all Opus, so a browser that cannot decode Opus (Safari before 18.4, WebKit builds without it) decodes it in wasm: `ddi_platform::decode::Decoder` reads Ogg Opus with the feature `opus` (the `OpusHead` pre-skip dropped, the stream ended at its last granule, the output gain applied; `crates/platform/src/opus.rs`), and desktop's `decode_all` now goes through the same code. **Size** (release, `wasm-opt -Oz`, measured 2026-10-16 on a 6.60 MB raw, 2.71 MB gzip, 2.07 MB brotli bundle): the decoder in the app would add 182 KB raw, 82 KB gzip, 65 KB brotli, and resampling to the context's rate with rubato (desktop's) 175, 82 and 54 more: 119 KB brotli (6 %) to every first load, already past the 2 MB budget, for a few browsers. So it is a **worker of its own** (`opus-worker/`, built by Trunk beside the app, `data-type="worker"`, no preload), started only when `decodeAudioData` rejects an Ogg Opus file or returns silence for it: 401 KB raw, 178 KB gzip, 151 KB brotli (plus 3 KB of glue), fetched then and compiled once a session, its memory gone when the page ends it (one worker a decode, handed the compiled module, ended at once when the decode is no longer wanted: a preview the player moved past, a play left; a worker that has not started in 25 s fails with the reason), its files named by their hash (`xtask stage-opus`) so a deploy never mixes two builds'; the app grows by 4 KB raw, 1 KB brotli. **Resampling** is the browser's: the worker answers with a WAV of 32-bit floats at 48 kHz, which `decodeAudioData` reads at the context's rate, resampled as the browser resamples its own decodes. rubato was tried first: 51–52 dB from Chrome's own decode at 44.1 kHz (the filters differ), against 136 dB for the WAV where no sample passes ±1, and it would have cost the worker 54 KB brotli. **Checked** (a forced fallback, `__DDI_FORCE_WASM_DECODE`, on the four bundled songs; the browser's own decode of the same file as the reference, lag by normalised cross-correlation on eight windows a channel): in headless Chrome, Playwright's Firefox and WebKit the lag is 0 samples everywhere (correlation 1.000000), and at 48 kHz the samples are the browser's within float rounding (137–138 dB, at most 4.2e-7) once the browser's peaks above ±1 are clamped, as `rusty-opus` clamps (80, 26, 21, 10 and 1 samples of Beatucada, Some Things Must and Into My Dream reach 1.01–1.08; desktop.md 7.0); at a 44.1 kHz context 134–136 dB where nothing clips, 77–107 dB where the clamped peaks pass through the resampler. Our stream ends at the last granule, the browsers' 99–312 samples earlier (RFC 7845's end, as desktop's). The worker's decode and the WAV's took 0.7–1.4 s a song in Chrome and WebKit, 9–26 s in Playwright's Firefox (its slow wasm; Firefox decodes Opus itself). Playwright's WebKit decodes Ogg Opus natively, so there too the fallback was tested forced. Autoplays with the forced fallback, every bundled song's Beginner chart in Chrome (its context at 44.1 kHz), Firefox and WebKit (48 kHz): all top tier, nothing let go. Previews decode there too; a preview the player moved past ends its worker. Since 2026-11-08 the worker also encodes, for the announcer studio's packs where the browser has no `AudioEncoder` (`docs/plans/announcer-studio.md`, step 6): 672 KB raw, 298 KB gzip, 251 KB brotli.
10. **Per-song offset moves the notes, not the audio**: `Song::shift_notes` lowers `#OFFSET` (and every split timing), like StepMania's song offset edit, stored per song id in the settings. Positive = notes later.
11. **Controller bindings are keyed by `Gamepad.id` and never assume a layout** (2026-10-07). The id describes the model and stays the same across sessions (the index does not); identical pads share bindings, fine for one player. Browsers format the id differently, so each browser keeps its own. Only pads with the `standard` mapping get defaults; everything else (dance pads, adapters) is bound with the guided flow, which records whatever control moves: a button, an axis direction or a hat direction.
12. **Gamepad edges are stamped with `Gamepad.timestamp` only when it is plausible** (2026-10-07): it must have moved since the previous poll and lie between shortly before that poll and now; otherwise the poll time is used. Browsers differ in whether and how they update it, so the per-pad split is shown in the debug overlay rather than assumed. The 1 ms loop only runs during play with a pad connected and a visible tab, and can be turned off.

13. **Play options follow StepMania where it defines the maths** (2026-10-08), or DDR where StepMania has no equivalent (the eighth-note cut), cited in `rules-ddr-itg-dwi.md` §4.1. Turn and Cut are chart transforms inside `Player::new`; scroll actions and appearance only move or hide what is drawn. Cut makes a play an assist; Turn does not (as in DDR).
14. **Shuffle uses a built-in SplitMix64**, seeded per play by the app and kept in the results (2026-10-08), so a dependency update can never change a seeded shuffle and a play stays reproducible.
15. **Hidden/Sudden lines are scaled to the screen, Boost/Brake are not** (2026-10-08): StepMania's lines are screen pixels on a 7.5-arrow-tall screen, ours is 10 arrows tall, so they are scaled by 10/7.5 (approximately the same place on screen: our receptors sit 1.5 arrows from the top, 15 % of the screen against StepMania's 20 %, so the Hidden line lands at about 44 % of the screen height instead of 49 %; a portrait screen is taller than 10 arrows); Boost and Brake act on beats before the speed multiplier, so StepMania's units carry over unchanged.
16. **Background images are decoded by the browser** (`createImageBitmap`, scaled down to at most 2048 px a side, the size every WebGL2 device supports; an image still over the device's limit is skipped) and copied with `copy_external_image_to_texture` (2026-10-08): no image decoder in the wasm, and the same path works on WebGPU and WebGL2. A desktop shell would write decoded RGBA into the same texture. Brightness and the field filter are perceptual on either kind of target (see decision 17).

17. **Draw in linear light through an sRGB view on both backends** (2026-10-08). WebGL2 offers an sRGB surface; a WebGPU canvas has none but accepts an sRGB view of its format (`viewFormats`), so both blend in linear light and look the same. Colors stay written as they should look (sRGB-encoded, `crates/render/src/color.rs`) and the renderer converts them to linear for an sRGB target, including the sprite shader's own constants; solid colors look exactly as on the earlier WebGPU path, only anti-aliased edges and translucent overlays blend more smoothly. Text is converted the same way, which keeps glyphon's darker look from the old WebGPU path. A browser refusing the sRGB view keeps the plain path, and the renderer passes colors through unchanged there. Amended 2026-10-12: a noteskin's quads blend as StepMania's do, in encoded values, through a plain view of the same canvas texture on WebGPU (faint pixels and fades stay as faint as in StepMania; `docs/plans/bundled-skins.md`, step 5). WebGL2's surface has no other view, so there (since 2026-10-13) every frame is drawn offscreen: the scene in a half-float texture of linear light, each run of a skin's quads in a plain texture the frame is encoded into and decoded back from by shaders, the frame drawn to the surface at the end; both backends then show the same pixels, within one level. A WebGL2 device that cannot render and blend half floats keeps linear light for skins, and the built-in arrows (the lighter choice) skip the offscreen frame. Amended 2026-10-16: text is no longer darkened. Glyphon already turns a run's color into linear light where the target holds it (its accurate mode), and the renderer converted it once more, so the HUD's words came out about as their color's 2.2th power ("Decent", written (0.75, 0.5, 1.0), drew as (133, 54, 255)) on WebGPU, WebGL2, desktop and the field preview alike. Now text colors go to glyphon as written, in its accurate mode on targets holding linear light (sRGB views, the half-float scene) and as they are on plain ones (`render::text::color_mode`), so every judgement word, the combo, the score and the timing error draw as written (Decent as (191, 128, 255)); the judgement words look brighter than they have since 2026-10-08. The 2D pass's colors (the theme's accent `#ff6ea0`) already drew as written, and the arrows' and skins' colors are unchanged (`crates/desktop/tests/hud_colors_offscreen.rs` reads them back).

18. **Background changes play still images only, following StepMania** (2026-10-08): the first layer of `#BGCHANGES` becomes a schedule on the song's timing (a change shows when the song reaches its beat, before a delay there), the song background shows before the first change and, unless the file ends with the `-nosongbg-` marker, again from the last beat, `CrossFade` transitions fade (1, 0.75 or 0.5 s; StepMania's wipes and slides become 1 s fades, unknown names cut), and videos, scripted animations and missing files show the song background. The images a song refers to are listed in its manifest entry (`bg_images`, earliest first) and stored with an imported song under `bg/<path>` (at most 32, scaled to 1280 px); they are decoded during the start prompt and copied to the GPU before the music starts, or during play only when no change is due within a second. A scan of 735 local DDR/DWI charts found 57 with `#BGCHANGES`, all of them videos, so the feature was first tested with a synthetic pack, then with a real one: D2R from Suko's ZiV DDR Legacy Accurate collection cuts between two stills (`MAX-EXTREME/robot1.png`, `robot2.png`) at beats 243.75 and 244.75, verified locally with the images placed in the song folder. StepMania finds such names in its shared folders, so imports now recognise them too (decision 19). The second layer, `#BGCHANGES2`, followed on 2026-10-16 (decision 48).

19. **Shared background folders are part of the library, resolved at play time** (2026-10-08). Any imported folder named `RandomMovies` or `SongMovies`, or one of those followed by a separator (ignoring case; a picked `RandomMovies (low rez).zip` imports as such a folder; the innermost one counts when a zip wraps its own folder; never inside a song folder), is a shared folder: its images are stored once for the whole library under `shared/<RandomMovies|SongMovies>/<path>`, in batches; videos are skipped. The import records which background-change images a song's folder lacks (`bg_shared`, as StepMania lets a song-folder file win); when the song is played those are looked up in StepMania's order (`SongMovies/<pack>/`, `SongMovies/`, `RandomMovies/`; `BackgroundUtil::GetGlobalRandomMoviePaths`), so songs and shared folders can be imported in either order. The import report lists songs that were not imported (including folders with music but no simfile) and warnings for songs imported with something missing (`#BANNER`/`#BACKGROUND` naming a missing file with no other image to stand in, since StepMania quietly uses a stand-in and packs often rename files without updating the simfile; background-change images found nowhere (videos are not reported: they are never shown), more than 32 change images); none of these stops the import. A "details for pack authors" box in the import panel (saved in the settings) also lists inconsistencies that make no difference in play: renamed files a stand-in replaced, and background videos or animations, which are not played.

20. **Layouts are data resolved through the song** (2026-10-08). A chart names its layout by id; the song's own layouts (a file may define them) come first, then the built-in ones. Turns are per layout: Left and Right only where the layout has StepMania's table, Mirror and Shuffle within each shuffle group as danoniplus does (`applyMirror`/`applyRandom`, `js/lib/dataLoader.js`), which for StepMania's one-group layouts is the full reversal and the full shuffle; a seed gives the same shuffle as before groups existed.

21. **Bindings are kept per layout and per device; two-pad layouts take two controllers** (2026-10-08). The keyboard has a table per layout (none saved: the layout's default keys). A controller keeps its `dance-single` table (the saved shape stays as it was) plus one per other layout; standard-mapping controllers get defaults for the built-in layouts (solo: shoulder buttons for the diagonals; double: d-pad left pad, face buttons right pad). On `dance-double`, controllers without a double table of their own each play one pad with their single bindings, by `Gamepad.index` (the lower one on the left), as StepMania gives each side its own controller; edges carry the pad's index (`RawInput::slot`) so two identical pads, which share `Gamepad.id`, stay apart. A lone standard controller plays the whole double field on its defaults; further controllers beyond the layout's pads are unused; the sides follow `Gamepad.index`, so an idle controller with a lower index takes the left pad (pads are revealed by a press, and a pad first pressed during play re-resolves the sides). The options page labels each controller from the same plan (`ControlBindings::plan`) the play uses. A saved but empty table means "cleared" and hides the defaults; "use defaults" drops a layout's table again. Start and Back are shared by every layout: the guided flow keeps them when skipped and refuses a control that plays a lane in another layout's table, and a control bound to a lane later clears them. Older settings load unchanged: `keys_single` moves into the per-layout table on load and is still written as a mirror of the single table, so a tab of an older version left open across an update keeps the player's keys.

22. **A style selector picks the layout on the song list** (2026-10-08), remembered in the settings, offering only layouts the library has charts for; songs without a chart in that style are hidden. The options page edits bindings for one style at a time.

23. **One consistent game first, an archive second** (2026-10-08). Default ruleset mode: the chosen StepMania preset for every chart, Dancing☆Onigiri charts included; "each chart's original rules" and "Dancing☆Onigiri rules for every chart" are options (`presets::for_chart`; the importer keeps a work's gauge, hold and Excessive headers so switching needs no re-import). Speed: one setting meaning the same everywhere (on frame-based charts the x-mod acts as a constant speed at the work's declared BPM, else at 150 BPM), with the chart's own DanOni speed as an option (`speed_for_chart`: danoniplus moves notes 2 px a frame per unit of speed on 50 px arrows, 2.4 arrow heights a second, over a field about as many arrows tall as ours, so the conversion keeps both the spacing and the reading time). Note colors: the player's scheme everywhere, a work's own colors as an option. Lyrics show by default (they are the work's text, not a gameplay change) and can be turned off.

24. **Dancing☆Onigiri behaviour follows danoniplus v51.2.2 (`80c3c47`)** (2026-10-08) where it defines it; the points the earlier notes got wrong or left open are in `formats-ffr-danoni.md` B8 (judging buckets are `[−k, k+1)` frames, cumulative hold release budget, force-removal of a late note, Light/Easy recovery doubling, color events keyed by arrival frame).

25. **Dancing☆Onigiri key modes are built-in layout data generated from danoniplus** (2026-10-08): pattern 0 of every mode in `g_keyObj` (`crates/chart/src/layout/danoni_table.rs`, ids `danoni-<mode>`, named "<mode> keys"), with key names converted to `KeyboardEvent.code` as danoniplus does; other key patterns are left to the bindings. Lanes are one lane width apart (danoniplus spaces them 45–57.5 px for 50 px arrows). A lane in the lower row (`pos > div − 1`) has its receptor at the bottom and scrolls down (Reverse swaps both rows), and the field is centered where danoniplus centres it, so the upper row of 11 keys sits right of centre and uneven fields (9i, 14i) keep their offset. On touch screens each half of a two-row field plays its row, and a finger keeps the row it went down on while it slides. 12i keeps danoniplus's F1–F12 and also gets its second pattern's letter row, since laptops send F-keys as media keys. Lanes are labelled by number and direction ("6 · Down-left"); giko, iyo and the other ASCII-art lanes draw as plain circles until there is art for them. `.sm` files may use a `danoni-<mode>` steps type, which is how charts on these layouts are tested before the Dancing☆Onigiri importer exists.

26. **Dancing☆Onigiri works are read the way danoniplus reads them, without running them** (2026-10-08). The importer (`crates/chart/src/formats/danoni/`) follows `dosConvert`, `headerConvert`, `keysConvert` and `scoreConvert` (v51.2.2): fields split on `|` and `&`, later fields win, note arrays are `parseFloat` lists, effect values are evaluated as plain arithmetic (danoniplus evaluates them as JavaScript; anything beyond arithmetic falls back to the field's default), frames land on ticks at 75 BPM with the offset `(blankFrame − floor(adjustment)) / 60`. External dos files are scripts in danoniplus; only a literal `g_externalDos = …` assignment is read, and a work that builds its dos with code is reported, never run. An imported song stores its music number and a reference to the work's merged dos fields, which are stored once per work under a key named by their content (`works/<hash>`, dropped when no song refers to them; songs imported before keep the fields inline), so loading re-imports it and a better importer improves stored songs. A work's own key modes get ids `danoni-<mode>~<hash of the definition>`, so identical definitions share bindings across works. `playbackRate` is not applied: charts play at the music's own speed, the timing their authors wrote against. `startFrame` starts the play part-way, with the music joining `blankFrame` frames later and fading in as danoniplus does; `endFrame` stops the music (notes after it are left out, as danoniplus never reaches them) and `fadeFrame` fades it; each per chart with danoniplus's fallbacks, and the fades scheduled on the audio clock so they follow the music exactly. Frame values are truncated like `parseInt`. A tap on the frame of a hold start in the same lane is dropped (danoniplus judges neither). The dump format of the research tool (`docs/research/danoni-corpus.md`) imports too, which is how the local corpus is played; third-party works stay out of the repository. Imported files are untrusted, so the importer bounds what they can cost: shorthand lists expand to at most 1024 entries (an adversarial review found `x@:99999999999` exhausting memory), key modes to 255 lanes, field references to 8 MB, expressions to 64 levels of nesting, works to 512 charts, color changes to 100,000 per chart with 1024 targets an entry, lyrics to 1 KB each and 4 MB a work, rule headers to 64 KB a work, and frames beyond 2⁴⁰ are dropped; a second review's stress inputs (lyrics re-copied per cue, a quadratic comma merge, color lookups scanning every change) run in milliseconds and megabytes now. Header-defined key mode ids hash an explicit, versioned description, so a later importer keeps them stable.

27. **Four lanes first, with near neighbours** (2026-10-09). The game is a 4K VSRG with room for adjacent formats: StepMania Single, Solo and Double (and pump's single, half-double and double since 2026-10-13, decision 40), and Dancing☆Onigiri 5, 7, 9A and 9B keys (`PLAYED_DANONI_MODES`; 7i until 2026-10-13, when skins came to these layouts: its giko and iyo lanes have nothing in a skin to stand for them). The rest of danoniplus's key modes stay as data (custom keys refer to them) but are not offered, and works in them, or in key modes a work defines or redefines itself (Twilight's 15-lane `7wi`, Defeat,I Doll's 43-lane `Tr`), are left out with a note in the import report. Non-arrow lanes draw as symbols in the arrows' style (a thick stroke with a darker rim; receptors as thin outlines): a star for the onigiri, a square for giko, a circle for iyo; a triangle would read as an up arrow. The color schemes' gradients apply to them radially: the flowing schemes as rings moving outward with the arrows' phase, the tail-to-tip ramp as centre to rim. Since 2026-10-13 the chosen noteskin draws these layouts too, from its own folders and the ones it falls back on only (`docs/plans/danoni-skins.md`): an arrow lane takes the dance button its angle names (or the skin's own `DownLeft`/`DownRight`, pump's, decision 40), else the Down arrow turned; the onigiri the skin's `Onigiri` elements (our name; Dito has a star), else StepMania's `Center` ones (pump's and techno's middle panel), else its Down note unturned.

28. **Dancing☆Onigiri rules as danoniplus plays them, inside the engine's rule model** (2026-10-09; `crates/engine/src/rules/danoni.rs`). Windows are frame buckets, `k` frames early and `k + 1` late, for the four judge ranges; Shobon is the fourth tier and the fifth is off. Holds keep a cumulative release budget of `frzAttempt` frames (`HoldRules::ReleaseBudget`), start only within the `sfsf` window (`HoldStart::accept`) and are judged as taps only with `frzStartjdgUse` (otherwise they count by their outcome alone, and the chart's steps exclude them). A late note gives way to the next one in its lane (`Supersede`): a tap to the next tap once that is within Shakin and the tap more than Ii late, a hold's start to the next tap or hold by `sfsf` and Kita; a hold never takes over from an earlier tap. Matari neither adds to nor breaks the combo (`ComboRules::neutral`); hold outcomes keep their own combo inside the score. Gauges are resolved per chart the way `resolveGaugeValues` does: the survival or border list by the difData border, `customGauge` (inline or `survival`/`border`), difData on the first overridable family with Light and Easy taking twice its recovery, then `gauge<Name>` headers (per chart via `$` lists and numbered headers), with the variable gauges scaled by the note count; border gauges are checked at the end, survival gauges stop at zero. The player chooses a gauge by name (a chart that does not offer it plays its first), the judge range, and Excessive (the chart's setting by default). A border is checked at the end in life units, as danoniplus compares; a chart of holds alone whose starts are not judged earns the full-combo lamp when all are held. Score `(8·Ii + 4·Shakin + 2·Matari + 8·Kita + 2·maxCombo + 2·freezeMaxCombo) / (10·fullArrows) × 10⁶` with ranks SS…D, AP, PF and F. Fast and slow count only beyond a dead zone, one frame under these rules (`justFrames`) and 1 ms elsewhere, so on-time presses (autoplay) count as neither. Rank X (no rank) is not shown; rolls and mines from other formats keep StepMania's windows, and a mine costs a miss's damage.

29. **Lyrics are an HTML overlay** (2026-10-09; drawn by the 2D pass over the play since 2026-10-16, below). The HUD font has Latin glyphs only and lyrics are often Japanese, so `word_data` is drawn by the browser over the canvas (`crates/web/src/lyrics.rs`), from an engine timeline (`crates/engine/src/lyrics.rs`) that follows `updateWord`: even depths at the top of the field, odd at the bottom, swapped under Reverse on one-row modes (`wordAutoReverse` overrides; lyrics with line breaks stay), `[fadein]`/`[fadeout]`, alignment and `[fontSize=n]` relative to danoniplus's 500 px field; markup is reduced to text with line breaks. The DOM changes only when a line does. Since 2026-10-16 the lines are drawn by the UI core's 2D pass over the play (`crates/render/src/lyrics.rs`; the browser's text on the web, cosmic-text with the system's fonts on desktop), placed as danoniplus places its `lblword` labels on its stage (a box 100 px in from either side, 10 px from the top or 60 px up from the bottom, the text wrapped and aligned in it, `#cccccc` with a soft shadow), the stage mapped onto the screen as the work's layers are; the 2D pass draws through the play's sRGB surface on WebGL2 (its colors decoded first).

30. **The song list is an accordion of packs that keeps its place** (2026-10-09). A controller button still held from the page before (the Start that picked a song, the Back that left one) is not a press on the next page: a pad's first reading reports held buttons only when its timestamp says they went down after the page opened, which keeps the press that reveals a pad to the browser (`PadTracker::held_before`). The bundled songs come first as a pack like the others; one pack is open at a time, each headed by its banner (StepMania's group banner: the first image at the pack folder's root, `png` before `jpg`, `jpeg`, `gif`, `bmp`, else an image named like the folder beside it, `SongManager::AddGroup`), or its name where it has none; a search (2026-10-14) opens every pack it finds songs in, and closing it returns to the pack that was open. The open pack and the chart last started are kept per tab (`sessionStorage`), so coming back from a play shows the same pack with that chart focused. The list moves with the arrow keys and Escape, a standard controller's d-pad or left stick with A/Start and B/Back, or a dance pad's arrows (its `dance-single` table) with its Start and Back (`ControlBindings::menu_input`); up and down move between rows keeping the column, back goes from a song to its pack and closes an open pack, and a held direction repeats.

31. **Shift-JIS where text reads as Japanese** (2026-10-09). A simfile that is not UTF-8 is decoded as Shift-JIS (the browser's `TextDecoder`, strict) when the result reads as Japanese, else as Windows-1252. Windows-1252's accents and typographic quotes are Shift-JIS lead bytes and half-width katakana, so Western text can decode cleanly into lone kanji inside Latin words ("Don’t" → "Don稚"); such a character rules Shift-JIS out, and Japanese is recognised by full-width kana or forms, runs of kanji or half-width katakana, or a kanji standing alone, with NEC's and IBM's extensions accepted (`pack::reads_as_japanese`). A zip's legacy names are decided for the whole archive (UTF-8 if all are valid, Shift-JIS if all decode and read as Japanese, else CP437), so a folder never splits between two readings. StepMania only tries UTF-8 and the system code page, so on a Western system it shows such titles as mojibake; Japanese packs are common enough to do better. Songs imported before keep their stored text until imported again.

32. **Keeping the library** (2026-10-09). Browsers may clear a site's storage under pressure unless it is marked persistent; that covers IndexedDB and OPFS alike, so moving the library to OPFS would not help. The game asks (`navigator.storage.persist()`) from the click or drop that starts an import, since Firefox shows a prompt, and the song list says whether the browser keeps the songs, with a "keep them" button when it does not. Where `showDirectoryPicker` exists (Chromium), a picked folder's handle is kept in IndexedDB under a key of its own (the same folder picked again, by `isSameEntry`, keeps its key; two folders may share a name), every song imported from it records that key, and an open pack from it offers "re-read folder": the folder is imported again after the browser's permission prompt, changed songs update, new ones are added, and songs from that folder whose folders are gone are removed (not those inside a zip that failed to read). Removing songs is disabled while an import runs, since it clears shared records the import may be about to use. Firefox and Safari keep the folder input; there a pack is updated by picking its folder again.

33. **Folder imports are linked where the browser can keep the folder** (2026-10-09). Copying a whole library into the browser costs its full size (2.4 GB for a local test library, almost all music; OPFS would cost the same). Where `showDirectoryPicker` exists, a chosen folder's songs keep their chart text and banner in the browser (kilobytes, so the list needs no disk access) and record the rest (music, background, background-change images) as paths inside the kept folder, a zip's entry by name (`songs::Link`); a song reads them through the folder handle when it plays or previews, a zip's directory read again. A linked song is about 5 % of a copied one. The browser asks again for a kept folder after a restart (Chrome offers "allow on every visit"): the chart and preview clicks ask in advance, and the play page shows an "allow reading the folder" button when the permission is still missing. A folder moved or deleted leaves its songs unplayable, with a message pointing to re-reading or importing again. Re-reading keeps how a pack was imported (linked or copied); files whose names hold `\` are copied (Chromium lists them but will not open them by name); a zip's directory is read once per play for all its linked files; images of shared background folders (`RandomMovies`) are still copied, since they serve many songs and other imports. "Store a chosen folder's songs in the browser" copies as before; zips and files picked or dropped are always copied, and Firefox and Safari copy everything. Copies stay in IndexedDB: OPFS would give copies and links the same shape (a folder handle and a path) but needs a worker to write in Safari and a migration, while the same uniformity is kept in code (`songs::song_file` reads a copy or a link).

34. **Backgrounds are fitted into the screen their art was made for** (2026-10-10). Pack stills and movies were drawn for a cabinet's 4:3 or 16:9 screen, and on a cabinet a song never jumps between them; StepMania cover-fits each to the player's screen (`CoverPreserve`), so a 4:3 still and a 16:9 movie, or a movie with its own bars, zoom at every change. Backgrounds and movies are cover-fitted into a centered frame instead, and the rest of the screen shows a blurred, dimmed extension of what the frame shows. `Background frame`: automatic (default; the shape of the song's first movie less its own black bars, found by sampling it during the start prompt, else the background image's, snapped to 4:3 or 16:9), 4:3, 16:9, or the whole screen (StepMania's look). The frame never changes once a movie shows. Movies have their own setting, `Background videos` (automatic, on, off): automatic turns them off for the rest of a play when the display falls behind because of them (three seconds under 80 % of the refresh rate pause them for a trial; off only if the display then keeps up, since 2026-10-16) or the decoder does (late frames in two seconds running), off never fetches the decoder (`docs/plans/video-backgrounds.md`, steps 5 and 8). When a song's first background change is a movie at or before its first note, that movie's frame where the change starts, kept as a still at import, is the song's picture in song select, behind the start prompt and in the field before the change (the maintainer's decision, 2026-10-16; step 8).

35. **Background videos play every format StepMania plays: H.264 AVIs through the browser, the rest through FFmpeg compiled to wasm** (2026-10-10). Pack movies are AVIs with H.264, Xvid/DivX or MPEG-1/2, now and then MP4, MPEG program streams or Matroska; browsers play none of them from an AVI. The software decoder is StepMania 5.1's FFmpeg build cut down (every built-in video decoder, demuxer and parser, no audio, single-threaded), compiled with wasi-sdk to a 5.9 MB module (2.4 MB gzipped) by `video/build.sh` from the release pinned in `video/FFMPEG.toml`; it is LGPL-2.1-or-later, so it is never committed, is served as a separate file with its licence notices and FFmpeg's source tarball next to it, and credited on the Credits screen, and the app (MIT) only talks to it through a worker. It is fetched when a song needs it and hands out YUV planes the shader converts with each movie's matrix and range. Movies are timed as StepMania times them (each frame at its packet's decode time, `#BGCHANGES` rates, loops and rewinds, the shared movie texture that resumes a file where it stopped), on the audio clock, three frames ahead. H.264 AVIs, nearly all pack movies, go through WebCodecs instead: the AVI is demuxed in Rust and the decoder's output order replayed from the slice headers (FFmpeg's `h264_select_output_frame`), so every frame has the module's time and seeks land on the same frame in every browser; a song whose movies are all H.264 never downloads the module. Where WebCodecs gives RGB frames (Firefox on macOS) they go to the GPU as they are (an `ImageBitmap` copied into a texture) in the browser's own color conversion: Firefox converts SD movies with BT.709 where StepMania uses BT.601, a mean difference of 0.5–10 of 255 that is not visible side by side, so it is left uncorrected. Any WebCodecs failure, or a decoder silent for 4 s, moves that movie to the module at the same position. Movies that cannot play (AV1, a missing file, a build without the module) show the song background, and the results say why in one line. Imports sniff each movie's format and store or link it with the song (`import_videos`).

36. **Imported noteskins are drawn by StepMania's rules, their Lua not run yet** (2026-10-10; their Lua runs since 2026-10-12, decision 39, and their 3D models are drawn, `docs/plans/models.md`). Players' noteskins are StepMania 5 skins (ITGmania and OutFox read the same format); almost none carries an explicit licence on its art and many copy Konami's, so they are imported like songs, not bundled. A skin is a chain of folders ending in StepMania's `default` and `common`, whose art is not freely licensed: stand-ins list their files by name, so lookups and redirects land where StepMania's do, and what lands on them is drawn by the built-in skin. Everything that is not a skin's own Lua is StepMania's behaviour: lookup, sheets and hints, `[NoteDisplay]` metrics, frames on the beat and vivid, color by texture translation, holds, receptor and explosion commands from the metrics on the engine's events (a row flashes when a press completes it). Nearly every real skin defines its taps and receptor in Lua, so until a Lua runtime (a hardened fork of piccolo, `docs/plans/lua.md`) and a MilkShape model loader follow, an imported skin mostly contributes its holds, mines and explosions; the import report says which elements are drawn built in and why. The procedural arrows stayed the look of every non-dance layout until 2026-10-13, when skins came to Dancing☆Onigiri's layouts (decision 27); since 2026-10-12 the default for the layouts skins draw is Dito, the same arrows as a bundled skin whose Lua runs in every play (decision 37), with the color schemes as its variants; the procedural arrows remain what a stopped or missing element falls back on, and a choice ("built in, without a skin"; since 2026-10-21 Dito's `Lighter` parameter, decision 56). Since 2026-10-11 a skin's Lua runs, at load and in play (`docs/plans/lua.md`, step 4); only 3D models were still drawn built in, and since 2026-10-12 they are drawn too (`docs/plans/models.md`). Since 2026-10-12 the few skins whose art carries a free licence are bundled (decision 37).
37. **Freely licensed noteskins are bundled** (2026-10-12; `docs/plans/bundled-skins.md`). Skins whose upstream files declare a licence on their art (CC BY, CC BY-SA, Apache-2.0, the Unlicense, CC0) ship under `assets/noteskins/<game>/<name>/`, byte-identical with a `PROVENANCE.toml` like songs, credited on the Credits screen; Lua we may not take (derived from unlicensed skins) is replaced by our own. They are served with the game and read without storage (an index of their files and texts, generated before each build), listed under Options before imported skins, and cannot be removed; a stop of their Lua counts for the session only. An imported skin's fallbacks are imported skins first, so an import named like a bundled skin stands in for it there (as StepMania's own folder would); a bundled skin's are bundled ones only, so no import changes it; choosing a bundled skin always plays it. First: StepMania 5.1's Delta (CC BY 3.0), then Alpha-Arrows (Apache-2.0 images, our own Lua and metrics) and Dake (Apache-2.0, its dance files; our Lua host stands in for the few OutFox and theme names it reads), and once models drew, Peter Lawrence's CF_CHROME, CF_VIBRANT and CF_ALLOY (the Unlicense; CF_CHROME's mine explosion CC0), then (2026-10-13) his Peters-DDR-Vivid with Peters-DDR-Note, which it falls back on (the Unlicense). Combined on 2026-10-22 as Peters-DDR with Note colors (Vivid / By subdivision) and Explosions parameters; old selections migrate with their colors and old names remain compatibility variants. The original art is retained as a starting point for a later SVG redesign. The default for the layouts skins draw (dance, and since 2026-10-13 Dancing☆Onigiri's) is Dito, the built-in arrows as a bundled skin of our own (art generated from the shader's shapes, a variant per color scheme, explosions of its own), so every play runs a skin's Lua.
38. **Skins may use SVG** (2026-10-12; `docs/plans/bundled-skins.md`, step 2). Our extension: an `.svg` is an image wherever a bitmap is, read only in a static subset that browsers and `resvg` draw alike (shapes, paths, gradients, masks, `use`; no text, images, filters, styles, scripts or outside references), sized by its root's `width` and `height`, and drawn at four times that size so vector art stays sharp on large lanes (since 2026-10-24 at what the screen needs, up to four times, and at most its root's `data-raster-scale`). Dito's art is SVG; StepMania itself would not read it. Since 2026-10-24 (`docs/plans/noteskin-svg.md`) both shells draw it with the same code (`ddi_noteskin::raster`, resvg): desktop on its loading threads, the web in a worker of its own (`ddi-svg-worker`, fetched and compiled once a session when a skin with SVG loads, a few drawing at once), so an image's pixels are the same on both and in every browser; the browser draws it (an image element) only where that worker cannot start. The web build is compiled with wasm SIMD for it (the worker's rasterizer is 1.5 times faster), so browsers without wasm SIMD (Safari before 16.4) are told the game cannot run. With one rasterizer the subset admits filters (blur and drop shadow, offset, flood, composite, merge, blend, color matrix, component transfer, morphology; at most eight primitives a filter, blurs and radii bounded), and what an image's layers cost at the size drawn is bounded before it is drawn (`ddi_noteskin::raster::layer_work`).
39. **A skin's scripts are untrusted and run in a sandbox of our own** (2026-10-12; `docs/plans/lua.md`, `docs/plans/piccolo-fork.md`). A player never has to trust a noteskin: its Lua runs in a hardened fork of piccolo (`lunita` on crates.io since 2026-10-13; pure Rust, stackless, the same natively and in wasm), one VM per skin sharing nothing. Every call has a fuel budget and a wall-clock deadline (a play's frame 200,000 fuel and 50 ms for all of a skin's Lua; a load 20 million fuel, with a day of Lua time only as a backstop since round LT, in turns of 8 ms or 100,000 fuel that let the page and desktop's window draw), fuel is charged before the work it pays for, memory is capped (32 MiB), and so are source size, strings, actors (16,384) and textures; there is no bytecode, `debug`, `os`, `io` or loader but the skin's own files, and the host API reads game state only (the player's key bindings, for one, are not shown). A stop is never a crash: the skin is drawn without its Lua (natively at load, built in for the rest of a play), the next play tries again, and a second stop turns its Lua off until the skin is imported again (bundled skins: for the session). Fuel, not time, decides in normal runs, so a skin behaves the same on every machine; the deadline is the backstop, and since round LT (2026-11-30, `docs/plans/lua.md`, "Slowness is not the skin's") a stop of the clock alone is never held against a skin: at load it is drawn natively for now and tried again at its next readying, in a play a frame the clock cuts short skips the rest of that frame's Lua, and only a play whose frames it keeps cutting rests its Lua for that play. Song backgrounds' scripts, if they come, get VMs of their own under the same rules.

40. **Pump layouts are played, drawn with the chosen skin** (2026-10-13; `docs/plans/pump.md`). StepMania's second pad game, `pump` (five panels: down-left, up-left, centre, up-right, down-right), has charts in ordinary simfiles, three bundled songs among them. Its single, half-double and double styles are layouts like dance's, named "Pump single", "Pump half-double" and "Pump double" (StepMania's own name for the game), in StepMania's track order with its turns, and judged as dance except for holds: since 2026-10-14 a rule option, Holds, ticks them on pump charts by default as StepMania 5.1's pump game does (checkpoints at the chart's `#TICKCOUNTS`, 4 a beat without one, each row one judgement in score and life and the holds kept added to the combo; a hold never dropped before its end, its head always a top judgement), or dance-style or ticked for every chart. The chosen dance skin draws them from its own folders and its fallbacks only: a skin's own `DownLeft`, `DownRight` and `Center` elements when it has them, else its Down arrow turned for the diagonals and as it is for the centre; its Lua is told the dance game, as StepMania never loads a dance skin for pump. Dito has a centre, a square as the built-in arrows draw it. Pump skins (`NoteSkins/pump/*`) are left for later.

41. **Dancing☆Onigiri's back and mask layers are drawn in the scene, as danoniplus places and animates them** (2026-10-14; `docs/plans/overlays.md`). Half the captured works use them, where StepMania's second background layer and foreground have no use at hand, so they come first. They lie under and over the arrows, which the canvas draws, so they are textured quads in the wgpu scene rather than HTML: danoniplus's stage (its frame, widened for the key modes, `windowWidth`/`windowHeight`) mapped onto the screen as the lyrics' field is (decision 29), images from the work's files and text drawn by the browser, placed as danoniplus's `<img>` and `<span>` are, with its own 16 layer animations reproduced (CSS `ease`, transforms about the centre), clipped to the stage; masks lie over the field and under our HUD, where danoniplus's cover its judgements too. A work's own animations, defined in a stylesheet neither a capture nor a page import reads, play as none, and color boxes, layer transforms and script-computed positions are left out; the import report says so. StepMania's `#FGCHANGES` entries are actors shown until their tweens end, so a still or movie never shows: the foreground joins scripted backgrounds.
42. **A row of mines across every lane is a DDR shock arrow under the DDR A rules, and mines under the others** (2026-10-14). StepMania-format DDR packs write shock arrows as full mine rows (1,113 such rows in one local pack); DDR has "only full lines of four or eight Shock Arrows" ([RemyWiki DDR glossary](https://remywiki.com/DDR_Glossary)). Under DDR A such a row is one shock: avoided it is an O.K. that adds one to the combo ("jumps and avoided shock arrows both increment the combo by one", [ddrguide](https://ddrguide.com/glossary/)), stepped on in any lane, or a panel held as it passes ("triggered by a player standing on any of the arrows", [Rhythmic Keystrokes](https://rhythmickeystrokes.wordpress.com/2018/10/08/shock-arrows-the-floor-is-lava/)), it is an N.G. that breaks the combo and costs life as a miss does, and "subsequent arrows disappear for a short time" (RemyWiki), drawn as 0.2 s without the notes still to come (no measured figure is published). It scores as a freeze arrow: one unit of the million (`SC = 1,000,000 / (steps + freezes + shock arrows)`, [RemyWiki SN2 scoring](https://remywiki.com/DanceDanceRevolution_SuperNOVA2_Scoring_System)), 3 EX for an O.K. ([RemyWiki EX Score](https://remywiki.com/EX_Score)), counted with the freezes' O.K.s and N.G.s on the results as DDR counts them. Its window stays the mines' 0.07 s; DDR's is not published. ITG and SM5 keep the row as mines, as StepMania plays it.
43. **`#COMBOS` applies as StepMania 5.1 applies it** (2026-10-14). A combo segment's values multiply what a row adds to the combo and how many times its judgement is counted (`ScoreKeeperNormal::HandleTapNoteScoreInternal`, `HandleComboInternal`, `HandleRowComboInternal`): a row or checkpoint row that continues the combo counts the segment's combo, one that breaks it its miss combo; dance points, the holds' own outcomes, mines and shocks are unchanged, and there is no miss-combo counter to multiply. Before the first segment the first applies (`GetSegmentIndexAtRow`, as for tick counts since). As StepMania 5.1, from `.ssc` files only (its `.sm` loader has no `#COMBOS`), under every StepMania preset and not under Dancing☆Onigiri's rules; one local chart uses them (×4 and ×3 for seven beats).
44. **A mine is crossed while held only if its lane was down at the mine's time** (2026-10-14). The judge counts a mine crossed while its lane is down only when the lane was down at the mine's time, from the presses' and releases' own timestamps (a second key on a lane already down keeps it down since the first; a lane let go and pressed again within a frame was down over a mine it passed before), where StepMania looks at the panel's state on the frame that crosses the mine; otherwise a mine a fraction of a beat before a note was stepped on by the press for the note, by an amount that depends on the frame rate. The autoplayer lets each press go before its lane's next press or mine and keeps roll re-taps 0.1 s from mines, as StepMania's autoplayer never steps on one; with that, `DDI_AUTOPLAY_CORPUS=<dir> cargo test --release -p ddi-engine --test local_autoplay` plays every chart of a local folder under ITG, SM5 and DDR A and expects only top judgements, 100 %, the full EX score and 1,000,000.

45. **The game draws its own screens, on web and desktop** (2026-10-15; `docs/plans/ui-core.md`, researched in `docs/research/ui-toolkits.md` and `docs/research/stepmania-themes.md`). Every player-facing screen moves from Yew over the DOM to a UI core of our own drawn on the GPU, so that the game ships a look of its own, StepMania themes can later be hosted in the same scene (StepMania 5 gameplay and evaluation decorations first), and the same screens run on desktop and later on constrained targets without a WebView. Both web and desktop are kept in view from the start. No existing toolkit fits: the general ones lack StepMania's actor model (tween queues, sprite sheets, blend modes, draw order, a virtual screen) and menu navigation by pad, and Masonry, the closest, would add a second renderer and system and is unreleased since 2025-10 with the web a low priority for its maintainers. Japanese input must work (a hidden text field on the web is acceptable); on the web the browser draws the text (system fonts, Japanese included, no font download; cosmic-text, as on desktop, stays possible behind the same interface); fonts under OFL-1.1 may be bundled; portrait layouts wait until after the desktop build and the known gaps; accessibility is deprioritized. How the rest of the core is built (P1–P13 in the plan) is proposed there and settled step by step.

46. **MP3s are heard where StepMania 5.1 has them, on desktop and in every browser** (2026-10-16; `docs/plans/desktop.md`, D9 and 7.2). StepMania 5.1's MP3 reader (libmad, `RageSoundReader_MP3.cpp`) trims nothing (no encoder delay, no decoder delay, no padding), skips a first frame holding a `Xing` tag and plays one holding an `Info` tag as a frame of silence, "so we match DWI sync"; charts were synced against that. Browsers decode the same file earlier, each its own way, measured on 2026-10-16 with `decodeAudioData`: on generated LAME files Chrome and Firefox (151 and 158, stock and Playwright's) trim LAME's delay and the decoder's (`Info` +2257 samples against StepMania, `Xing` +1105, no tag 0; an earlier Playwright Firefox trimmed only the decoder's 529, and Firefox still does for a tag without LAME's figures), Playwright's WebKit 529 always and the whole delay on most stereo files, plus 1152 more at 48 kHz (+1681 to +3409, +529 to +2257, +529); on 16 local tagged MP3s all three gave +2257 (`Info`) and +1105 (`Xing`) on 15, and 1152, 1681 and 2257 on the 16th. A table cannot cover that (nor Safari, untestable here), so the web measures it per song: the start of the MP3 is decoded in wasm as StepMania does (`ddi_platform::decode`, which now decodes MP3, +113 KB of wasm, +34 KB brotli, with room reserved for that start only), and the music decides which of the lags the first frame allows is the browser's (`ddi_platform::mp3::align`: the tag frame, a frame more or less, LAME's delay and the decoder's 529 samples each trimmed or not, every lag measured above among them; each scored at its exact offset on up to eight stretches spread over the start, taken when its correlation is at least 0.9 and 0.05 above every other's). A free search was tried first and rejected: periodic intros (a tone, a saw, a sub-bass, hi-hat loops) matched wrong lags as well as the right one, and two stretches agreed on the same wrong answer. When the music cannot tell (a pure tone, silence for 40 s, a decode that differs) the lag measured for this browser and kind of file stands in (`FirstFrame::expected`), logged. The buffer keeps its samples; its lead is kept on it and sounds made from it start that much later (or further in), so no second copy of the song is made. The song's audio start moves, nothing else (the audio clock, user offsets and calibration are untouched). It costs 17–60 ms of main-thread time a song in Chrome, about 100 ms when the music cannot tell (40 s decoded), and the wasm memory of that start's left channel only, room reserved for its first 8 s and grown when more is needed (a six-minute song's whole decode reserved 120 MB before). The built-in fallback and desktop decode MP3 that way directly, and find an MP3 where StepMania's reader finds one: past junk and ID3v2 tags anywhere within 32 KB (75 of 219 local MP3s start with 417 zero bytes), inside a WAV of format 0x55; a later tag frame (files joined end to end) and a tag frame in a file with CRCs are frames of silence, as StepMania decodes them. 203 of 219 local MP3s have no tag frame and were not moved; on the 16 others plays move 25 or 51 ms later, where StepMania has them. **Dancing☆Onigiri works are the exception**: danoniplus schedules the browser's own decode (`docs/research/formats-ffr-danoni.md`, "Frame to music time"), and works are made and synced in Chrome, so a work's music goes where Chrome's decode has it: its lead is the lag found less Chrome's expected lag for the file (`FirstFrame::target_lag`, `mp3::Target::Chromium`), so Chrome's decode stays as it is and another browser's moves by its difference from Chrome's; the built-in decoder and desktop cut Chrome's lag from the start of StepMania's decode (`decode_all::Range::target`; `ddi_session::music_target` says which a song wants). Previews the same.
47. **The desktop shell is the same game, not a port** (2026-10-16; `docs/plans/desktop.md`, D1–D11 as settled there). What a play does is shared code both shells run: the session, calibration and the backgrounds' rules (`session/`), the import's core for simfiles and Dancing☆Onigiri works (`crates/library/src/scan.rs`, `works.rs`), song select's data and the screens (`ui/`); a shell keeps only its platform. Desktop's sound is cpal with our own mixer (not web-audio-api: its clock is a hundred times steadier, and only our own backend can correct CoreAudio's latency), every music format decoded natively (Opus through `rusty-opus`); keys are stamped with the OS's time where it gives one (macOS's `NSEvent`), controllers read by gilrs on their own thread; frames use late pacing with two in flight when a macOS display link is available, blocking with one elsewhere (Mailbox, else Fifo; revised 2026-10-17); the library is the player's folders, StepMania roots and zips read in place, nothing copied, with a cache; movies through the web's FFmpeg module under wasmtime (feature `video`, on by default; since 2026-10-20 the OS decoders and a sandboxed FFmpeg helper, decision 54); data in the platform's folders (`DDI_HOME` moves them, for agents and tests); a `desktop` build profile beside wasm's `release`. Device profiles and pad bindings are each shell's own (fingerprints differ); ids, records and bests are the same for the same songs. Packaging and signing come in their own plan.
48. **The second background layer plays as StepMania 5.1 plays it** (2026-10-16). `#BGCHANGES2` (and `#BGCHANGES1`, the first layer, as `SMLoader::ProcessBGChanges` numbers them with `sscanf("BGCHANGES%d")` on the tag's name as written, so `#bgchanges2` is the first layer; a third layer is dropped, as StepMania has two, `NUM_BackgroundLayer`) becomes a second schedule (`backgrounds::second_layer`), drawn over the first and under the field on both shells, with what `Background.cpp` does for that layer and not the first: it shows nothing until its first change, which cuts in (the song background is put at beat −10000 on the first layer only, and with no background before it no transition runs); `-nosongbg-`, `-random-`, files found nowhere and BGAnimations found nowhere are never loaded there, so the layer keeps what it shows ("Tried to switch to a background that was never loaded"), cutting short a fade that is running (the faded-out one is dropped), and nothing returns at the last beat (`SMLoader::TidyUpData` looks at the first layer only); a change naming no file is not there at all; `songbackground` (compared exactly) and the song's `#BACKGROUND` show the song's picture, and `songbackground` in a song without one the plain backdrop, opaque, where StepMania shows its theme's fallback graphic. Its changes are otherwise timed, matched and played as the first layer's (decision 18: transitions, rates, movie effects, the last of a beat winning), and on both layers a change to what is fading in cuts the fade (the fading background becomes the current one and is dropped). Every layer draws its incoming background and then the one leaving over it, fading out (`DrawPrimitives`, `BackgroundTransitions/CrossFade.xml`; the first layer drew the other way round before), the first layer over black (StepMania's screen under its backgrounds) and the second over the first; images keep their own transparency (StepMania draws them as blended sprites), so black shows through a transparent first-layer image and the first layer through the second's. Blending is in linear light (decision 17), so a half-transparent image mixes as (148, 148, 30) where StepMania, blending encoded values, shows (115, 115, 30): kept, as everywhere else. What StepMania would play there but the game cannot show (movies that cannot play, BGAnimations that exist, which the import records as `bg_scripted`) shows nothing on the second layer, the first showing through, as the first layer shows its song background for them. Movies play on the second layer through the same paths (WebCodecs or the module's worker on the web, on desktop the module under wasmtime, since 2026-10-20 the OS decoders or the sandboxed helper): each layer's current and next movie are decoded (`backgrounds::movie_segments_at`), a file current on both layers once, into its one texture; the one automatic video rule covers both (it watches one drawn movie, so a change on the other layer does not start its warm-up again; off or a trial stops both); and a file on both layers shares one clock, as StepMania's layers share the movie's texture and each advances it (`RageTextureManager`, `Sprite::Update`): both layers' current segments add to its position, a restart on either starts it over for both (a decoder whose position goes back within a lap seeks, `SEEK_BACK_SECONDS`), a no-loop change on either stops it looping from then on, mid-segment too. Both layers' files are listed by the import (images stored, movies sniffed, shared folders looked up), in order of first use across both; songs imported on the web before 2026-10-16 lack the second layer's files and the BGAnimations' names, so they show the first layer only until imported again; desktop's library cache (version 4) is read again. The opening still (step 8 of `docs/plans/video-backgrounds.md`) is the first layer's alone: the second never makes the song's picture, and in play it draws over the still as over anything on the first layer. Also from `SMLoader::LoadFromBGChangesVector`: a change naming a `.ini` or `.xml` file (field 2 or 8) is dropped at load, on either layer. On the web every image is decoded with its colors unmultiplied (`premultiplyAlpha: "none"`): WebGL2 takes a bitmap as it is, so premultiplied ones darkened half-transparent edges there (backgrounds, noteskins, a work's layers, the 2D pass's pictures). StepMania's named effects (placements, tints, the additive blend, the flashes, two files) and transitions since 2026-10-21, on both layers (`docs/plans/overlays.md`). None of the 5,094 local simfiles (local packs, StepMania and OutFox installs, converted works; 449 with a `#BGCHANGES`) has a `#BGCHANGES2`, so it was checked natively against cases derived from StepMania's source, offscreen on desktop (`crates/desktop/tests/play_layers.rs`), and with synthetic packs in headless Chrome (WebGPU, WebGL2) and Firefox.
49. **A replay is the record's play judged again as it is watched, on this device's clock** (2026-10-16; `docs/plans/play-history.md`, "Replays"). The log is in judged song time, so a replay feeds each edge to a new play (`Player::input_at`) when this device's judged time reaches it, before the frame's update: no edge is ever behind what was judged, at any frame rate, so the watched results are the record's exactly, and they are checked against the same log judged at once, the timing kept and the summary (all of it but `late_edges`, which only a live play has); a difference is shown, never hidden. It plays the record's chart (by digest, in any song that has it), rules (`RulesetKey`), options as played (seed and worked-out speed included), song offset and drawing settings (the snapshot kept), with this device's volume, bindings and graphics; the offsets are the record's on the devices it was played on and this device's elsewhere (the record's corrected other hardware; judging never reads them). It never records, counts toward a best or changes a setting. What it cannot reproduce is refused with the reason: a newer record format or judge, a song or chart gone or changed, a skin no longer installed. Records now keep the judge that judged them (`judge_version`, 1 for older ones) and summaries the options (for the plays list). The ghost of the best play is the same mechanism: the best's log played beside a play, judged to the same point every frame, its score's lead shown under the score (off by default).

50. **OS video decoders come before a native FFmpeg helper** (2026-10-17; `docs/plans/native-video.md`). The sandboxed wasm module remains the baseline decoder and fallback (on desktop the sandboxed FFmpeg helper since 2026-10-20, decision 54; the web keeps the module); the verified macOS paths (indexed 8-bit H.264 AVI, checked single-slice H.264/HEVC MP4/Matroska and visible-picture VP9 WebM/MP4, copied planes) now select hardware VideoToolbox automatically, with exact-position module recovery and an explicit module override. Windows Media Foundation/D3D11 now has an experimental opt-in implementation and a deferred-host fidelity runner; Windows Auto stays on the software decoder until real hardware validation. Extend and validate OS decoders, selecting only supported streams that preserve the module's frame times and exact seeks; unsupported or failed movies return to the module. Keep packet demuxing separate from decode, as WebCodecs does: our checked AVI reader first, a bounded packet interface from the sandboxed module for other containers (ABI v1, checked Rust reader and streaming H.264/HEVC/VP9 consumers implemented). The M1 Max spike hardware-decodes H.264, HEVC and VP9; it does not establish support for every profile or OS. CPU plane copies remain the default. An opt-in `video-metal` build with `DDI_VIDEO_PLANES=metal` now shares macOS NV12 planes on wgpu's actual device, following rendered measurements and 4,800 exact frame comparisons; command-buffer leases, bounded retention and copied fallback protect GPU lifetimes. Other Macs and physical GPU loss still need validation before changing defaults. D3D11/DX12 sharing awaits Windows evidence. Linux VA-API needs a separate driver/capability spike. Later, if the remaining codecs need more speed, use the same FFmpeg shim in a sandboxed child with bounded pipe messages and shared-memory frames, never native FFmpeg in the game's process. The child must have a working, tested OS sandbox before it is offered to players; the module remains available on every platform. Done since: decision 54.

51. **DanOni URL imports start on desktop with an SSC/Opus handoff**
(2026-10-18). Retain the embeddable SDK and its pinned, confined worker inputs
under `tools/danoni-dump/`, with dedicated locked CI checks. The SDK and helper
share the root workspace/lock and use the native `importer` build profile; the
generated upstream Ruffle worker keeps its independent pinned workspace. Hand
prepared SSCs, Opus music and title artwork to the existing desktop loader and shared play
session; do not introduce a second gameplay path or change music offsets.
The managed store's verified catalog publishes entries with the SDK's stable
IDs; recursively scanning its transactions would expose cancelled or obsolete
songs. The optional `danoni-importer` feature (`danoni` alias) now builds a
separate Rust 1.99 SDK helper and confined worker automatically on macOS and
x86_64 Linux; the Rust 1.98 game links only the pure protocol, URL validator and
hashing. Add songs' URL tab uses anonymous-pipe IPC, owned cancellable jobs and
complete verified snapshots. Since 2026-10-20 it asks only for the URL, reuses
cached files automatically, and shows task counts with continuous activity
between updates (stationary under reduced motion). Explicit desktop downloads
skip site-approval prompts and robots.txt; SDK research/batch defaults still
respect robots. Public-address checks, limits and pacing remain in both modes.
The executable-relative content bundle includes
exact helper/SDK/worker lock graphs, inventory, copied-code/font notices and
source retrieval information. No runtime operator configuration or host-executable
binding is required. The package command audits native dependencies and stages
assets, notices and any video compliance payload for relocation. See
`docs/plans/danoni-importer.md` and `docs/plans/danoni-import.md`. CI retains
synthetic handoff/IPC tests and adds an actual native package/relocation check;
Windows checks the pure SDK and keeps URL import unavailable. Frozen corpus
measurements remain historical evidence, not a current live-import claim.
Windows confinement, managed-store durability and browser URL acquisition
remain separate work.

52. **Simplifications can expose additional chart versions** (2026-10-18; `docs/plans/chart-simplification.md`). The Without onigiri option exposes converted DanOni charts in Single, Solo, Double and Techno 8-panel. Shared library loading appends them for native works and simfiles (including SSC exports) with explicit provenance and stable indexes; the option controls their visibility. Originals stay unchanged and unassisted by this feature. Converted charts have their own content digests, assisted results and bests, and keep their source chart's lyrics, layers and replay identity. Existing cut options keep their behavior.

53. **Song browsing takes priority over difficulty gestures** (2026-10-20; `docs/plans/song-navigation.md`). Physical direction edges feed a shared recognizer. A first tap previews 20% over 260 ms, then completes the same curve over 160 ms; logical commit never restarts easing. Difficulty pairs require 180 ms of quiet afterward; opposite pairs remain provisional to avoid a transient song jump. Browsing is immediate until 400 ms of quiet. Holds start at 275 ms and ramp 8→24 rows/s over 1.2 s, stopping on release. Row geometry and emphasis follow the wheel continuously. Other menus retain standard repeat, and pointer scrolling retains its existing physics. These values were selected in the maintainer's local timing tool.

54. **Desktop decodes movies in a sandboxed FFmpeg process, and wasmtime leaves the game** (2026-10-20; `docs/plans/native-video.md`, section 10). Decision 50's "later" helper is now the desktop's software decoder: `ddi-video-helper` (`video/helper`) links the same pinned FFmpeg release natively and statically, with `video/ddivideo.c` and `video/packets.c` unchanged in what they decode, built by `video/build-native.sh` and staged beside the game by `crates/desktop/build.rs`. The game and the helper speak a bounded, hand-encoded pipe protocol (`video/protocol`, `ddi-video-protocol`: a sequence number per request, lengths and handles checked on both sides) and move every bulk byte through one anonymous shared-memory arena: the helper never opens a file (the game serves 64 KiB reads of the one movie each handle names, as the web worker serves blobs), frames and packets come back in slots whose dimensions the game checks before copying. The helper confines itself before it reads anything (Seatbelt through `sandbox_init` on macOS; Landlock and a seccomp-bpf allowlist on Linux; a restricted token, untrusted integrity and a job object on Windows, unverified on hardware) and then tries to open a file, list a directory, reach localhost and start a process: any success and it refuses to serve, which the game reports as a decoder that is not available, so an open sandbox never decodes a movie. A dead, stuck (10 s) or lying helper is a crash as a trap was: every open movie fails, the helper is killed and the next open starts a fresh one. FFmpeg runs with assembly and a few frame threads (half the cores, at most four; `DDI_VIDEO_THREADS`); frame times are StepMania's as before (a frame lacking a DTS in a stream whose other packets have one is the one case threads can shift, by design accepted). wasmtime and the module's compile cache are gone from the desktop build; the web keeps the wasm module untouched. The OS decoders' demux goes through a helper of its own per movie. Not done: Windows on hardware (its FFmpeg build needs MSYS2 and the MSVC tools; `crates/desktop/build.rs` skips the helper there unless `DDI_VIDEO_NATIVE=1`), Linux beyond the container checks recorded in section 10.

55. **StepMania's player options are options of the StepMania presets, kept with each play** (2026-10-21; `docs/plans/rules-options.md`). The fail type (Immediate, Delayed, Fail at end, Off), the life and judge difficulty as StepMania 5.1's levels (life 1–7, judge 1–8 and Justice, 4 the preset as it is) and the life meter (the preset's bar or a battery of 1–10 lives) apply to `itg`, `itg-fa+`, `sm5` and `ddr-a`, never to Dancing☆Onigiri's rules (its gauges and judge range are its own) or calibration. A play's `RulesetKey` keeps them, so its replay and re-judging build the same rules; bests are kept apart by judge level only (the rest changes whether a play fails, not how it is judged). ITG FA+ is ITG with Simply Love's 15 ms window shown (blue and white Fantastics, Simply Love's EX percentage), not Simply Love's FA+ mode. The event sounds (the mine sound, the assist clap) are made in code and played through the session's audio backend, the clap scheduled on the audio clock where the music plays its row.
56. **Skins declare their parameters; Dito's looks are its parameters** (2026-10-21; `docs/plans/skin-parameters.md`). Our extension, as SVG images are: a skin's `metrics.ini` lists parameters (`[Parameters] List`, a `[Parameter <name>]` each: a choice, a toggle, a number in a range or a color, with a label, a description and a default; bounded, malformed ones left out with a warning), merged under its fallbacks like any metric. Options shows the chosen skin's as rows under Arrows; the values are kept per skin key in the settings (a default not stored), go into a play's settings snapshot and its drawn record so replays draw the same, and reach the skin's Lua read-only (`NOTESKIN:GetParameter`), with the same values for Options' preview and a play (`ddi_shell::play_skins`, `field_preview_skin`). A choice may name the skin that draws it (one falling back on this one), loaded in its place, so Dito's color schemes stay the skins they were and are its `Colors` choice. The note colors and songs' own colors are Dito's parameters (older settings migrate on load), with `Explosions` (read by its Lua) and `Lighter`, which draws the built-in arrows instead: the visible Built-in choice is retired into it, the procedural arrows staying what missing elements, a stopped Lua and a song's own colors fall back on. The game reads Dito's colors, songs' own colors and lighter by name; other skins' parameters reach only their own Lua. A skin without declarations behaves as before.

57. **DDR's legacy score is a preset of its own, DDR's gauges and LIFE4's lamps go with DDR A** (2026-10-21; `docs/plans/rulesets.md`). `ddr-extreme` is DDRMAX2 and EXTREME's normal play: EXTREME's windows as measured from its `GAME.DAT` (Marvelous only in courses), MAX2's money score by the song's feet, MAX's dance points for the grade (AAA at 100%, E failed), a jump adding two to the combo, and StepMania 3.9's life bar for DDR's unpublished one (approximate). SuperNOVA2/X and an `ffr` preset are not built. DDR A takes DDR's other gauges as a player option (`StepManiaOptions::gauge`: LIFE4, RISKY, FLARE I–EX with BEMANIWiki's WORLD drains, FLOATING FLARE), replaced by StepMania's battery when that is chosen; a DDR A play keeps its gauge, the FLARE rank its gauge kept and its FLARE SKILL points (`Results::ddr`), and earns LIFE4's clear types as lamps (LIFE4 clear, single digit perfects). Bests are kept with every gauge's plays. LIFE4's standings and the FLARE SKILL total are across plays and DDR's own songs, not a play's. `JUDGE_VERSION` 2 judges kept plays again for them.

58. **FFR's rules are a preset, `ffr`, as R^3 plays them** (2026-10-22; `docs/plans/rulesets.md`, "FFR"). rCubed (`e57179c`, AGPL-3.0: read for its rules, nothing transcribed) gives the rules: its default judge around the note (Amazing −18/+17 ms, Perfect −51/+50, Good −85/+117, Average −118 early only), a note missed only at its sixth frame (5.5 frames after the instant judged, so a later press goes on to the lane's next note: `JudgeTable::miss_at`), every stray press a Boo from the chart's first note on (`EmptyPress::BooFromFirstNote`), the raw score (50/50/25/5, Boo −5, Miss −10) as the score shown and kept for bests, the total score (with the longest combo × 1,000) and raw goods among the results' stats, a whole-number life of 0–100 from 50 with ±5 that ends the play at 0. No grade: the lamp is R^3's song icon in its own order (PASS, FC, SDG, OMNIFLAG, MISSFLAG, AVFLAG, BLACKFLAG, BOOFLAG, AAA; new `Lamp`s above FC). Charts of other games play as R^3 plays a StepMania chart: holds and rolls taps at their heads, mines and the rest left out (`JudgeTable::taps_only`, not an assist). StepMania's options do not apply (none are FFR's). FFR levels play by `ffr` where each chart is left to its game's rules (`RulesetMode::Original`, `Chart::ffr`), as Dancing☆Onigiri works do by theirs; otherwise by the ruleset chosen, `ffr` among them for any chart. A level holds no judge window, so there is no per-chart hint. Found for the import and changed there the same day (`docs/plans/phase-10.md`, "Timing as R^3 has it"): R^3 judges a note half a frame into its frame and starts the music at the SWF frame its stream begins at, less 2; the import puts the notes there (new digests; desktop's library cache 10; levels imported on the web before keep their old timing until imported again).

59. **DDR X's rules are a preset, `ddr-x`, its grades by the chart's difficulty** (2026-10-22; `docs/plans/rulesets.md`, "DDR X"). Decision 57 left SuperNOVA2 and X out for their gaps; built at the maintainer's request, the gaps filled from the nearest sources and written down. `ddr-x` (approximate) is DDR X's normal play: SuperNOVA2's score (SC = 1,000,000 ÷ (steps + freezes + shocks); Marvelous and O.K. SC, Perfect SC − 10, Great SC/2 − 10, the rest 0; the exact total floored to ten, as BEMANIWiki's X2 to 2014 pages and StepMania's 2012 SN2 script have it; no EX score, which X lacked); the grades of RemyWiki's and BEMANIWiki's table by the chart's difficulty (AAA 990,000 and AA 950,000 everywhere; A/B/C 800/700/500k on Beginner and Basic, 850/750/600k on Difficult, 900/800/700k on Expert and Challenge, an edit as Challenge, E failed); X's judgements (Marvelous in every mode since SuperNOVA2; Almost the old Boo, Boo a miss) in the 60 fps frame table quoted for DDR before A (no version's windows were measured); Great keeping the combo, a jump one, an N.G. (a freeze let go, a shock stepped on) breaking it, a shock avoided adding one and a freeze held none (DDR A's rule; no source for X); StepMania 3.9's life bar as `ddr-extreme`'s (X's amounts are not public; its pattern matches), with no DANGER, which X did not show. The ruleset is built for its chart (`presets::stepmania` gives `ddr-x` the chart's difficulty's grades), so a replay and a play judged again grade alike; no `JUDGE_VERSION` change. StepMania's options apply to it; DDR's gauges stay DDR A's (X had no LIFE4 or RISKY to choose). Not modeled: the gauge's variation by stage and combo, per-cabinet judging, courses, X2 to 2014's changes (Almost gone, Good keeping the combo).

60. **Pump charts are offered as dance charts without their center, on by default** (2026-10-24; `docs/plans/chart-simplification.md`, "Pump charts without the center"). A second kind of generated version beside decision 52's: Options → Song list → Simplify → Without center (on by default, also for settings stored before it) lists pump-single and pump-half-double charts on Single and pump-double on Double, every note on a center removed and each pad turned an eighth clockwise (DL → Left, UL → Up, UR → Right, DR → Down; half-double's four corner panels by their place around the gap between the pads: pad 1's UR Up, its DR Left, pad 2's DL Down, its UL Right). The versions are drawn, bound and listed as dance charts but keep their source's game: their holds are ticked under "by the chart's game", as StepMania's pump game ticks the holds their authors wrote. Assisted, with their own digests, bests and replays; onigiri-free versions stay before them so their indexes hold; imported manifests' variants version 2, desktop's library cache 11.
61. **The start prompt never waits; a loading screen shows only after an early Start** (2026-10-24; `docs/plans/start-prompt.md`). What a play needs (the song, its noteskin with its Lua, SVG and models, the music decoded, its pictures and scripts) is readied behind the prompt, as before, but Start is offered at once on both shells: pressed before all is ready it shows a discreet loading screen ("Loading" and stepping dots in a corner, after 0.3 s) over the play's own background, whose entrance (the framed copy reaching its place, the last unblur) runs there, so the play's first frame continues from it with nothing left to move. What the play waits for is what it waited for before (on the web now its pictures and scripts too, for at most 5 s), so a play runs as it did; a load that fails ends in the prompt's error or a fallback, never a stuck screen. Escape leaves the loading screen. A play chosen in song select counts down to Start (Options → Song list → Start countdown: off, 3 s (the default, also for settings stored before it), 5 s, 10 s; no switch on song select or the prompt): Enter (or a pad's Start, or Start tapped) skips it, any other key, button, tap or navigation stops it and Start waits, releases, repeats, hover and the wheel do neither. Its Start is no user gesture, so on the web it runs only where song select handed over its running audio context (the music decoded on it before Start); a direct address, a replay, a playtest, calibration and the prompt after Retry or an interruption wait for Start. The prompt offers the options a player changes between songs, as StepMania's player options come before each song: Speed, Reverse, Turn, Appearance, Lane cover and the noteskin, Options' own rows (rules, timing and the display stay in Options: a ruleset changes how a play is scored and its bests). A change applies to this play and its Retry only, never to the stored settings (a discreet "Save as default" stores those rows); the play runs with, draws (its skin read again when it changes) and keeps (its record's settings snapshot and options) what it was played with.
62. **Pump charts' versions without the center fill the difficulties a style lacks, marked in song select** (2026-10-25; `docs/plans/chart-simplification.md`, "Where missing"). Without center becomes Off / Where missing (the default) / All: by default a version is listed only where its style has no original chart of its difficulty (Edits always), so the bundled songs gain 3 versions rather than 16. The old on reads as Where missing, off as Off. Only the list changes; indexes, digests, bests and replays do not. Without onigiri stays On/Off, its works' charts being Edits in layouts of their own. Song select marks a version where it is picked: the ladder's line says what it leaves out, a phone's chart button has a dot and its Play label "· ASSIST".
63. **The results show hits by their notes' places in the beat, and life's largest drop** (2026-10-25; `docs/plans/theme.md`, Results, "Since 2026-10-25"). The panel sets are tabs over the panels. A By beat panel (4th, 8th, 16th, …, the rare ones together as Other: the maintainer's choice over a best-and-worst ranking) takes By lane's place in Overview; By lane stays in Song. Life's note is the largest fall within 4 s (the maintainer's choice over the fall from a high to a later low), not the lowest point, which on ITG's gauge never says more than its 50% start. Each judgement keeps its note's place in the beat in the kept timing, version 2, in its kind byte's upper bits (no byte more); version 1 still reads, its places unknown (that panel then says so), and a replay's check ignores what it does not say.
64. **Pump single and 5 keys are converted to each other, marked but not assisted** (2026-10-25; `docs/plans/chart-simplification.md`, "Pump single and 5 keys"). Options → Song list → Convert: Pump on 5 keys and 5 keys on Pump, on by default (the maintainer's choice: nothing is left out, so they are offered like originals, marked), two more kinds of generated version appended after decision 52's and 60's. The corners turn as Without center turns them (DL → Left, UL → Up, UR → Right, DR → Down) and the center goes on the onigiri, the reverse the other way, so a conversion without its onigiri or center is the existing simplification. Only these two layouts: half-double and double have no key mode of as many lanes. Nothing is left out, so plays are not assisted; the song list still marks a version as not original (the ladder's "From Pump single ·", the phone's dot) and its own digest keeps its bests apart. Each keeps its source's game: a pump chart's holds stay ticked on 5 keys, a 5-key chart's do not on pump single (`Chart::pump_game` reads the provenance first) and keep its Dancing☆Onigiri rules. Imported manifests' variants version 3, desktop's library cache 12.
65. **A skin may draw its elements as components of its SVG, painted by its own WGSL materials** (2026-10-25; `docs/plans/noteskin-scene.md`). Our extension, as SVG images are, opted into per element: setup Lua returns `Def.Component` (or `Def.LongNote`, `Def.Lift`) for the elements it draws this way, every other element resolving through the skin's files and fallbacks as before. A component is a `<symbol>` of the skin's SVG; its children are parts, each drawn once at load (only what of the file it reaches, so the same part of two components is drawn once) and never reshaped in play: motion is transforms, frames, visibility, opacity, tints and material inputs, set by `Bind.*` bindings on the engine's clocks (the note's beat, the song's beat and seconds, presses and releases, the time since a judgment, the end of a hold), compiled to native data at load. A part may be painted by a material: the skin's own WGSL `paint` function, checked at load (16 KB, no loops, bindings or entry points, at most 65,536 expressions with its calls inlined; one prelude with noise, color spaces and `fmod`), writing sRGB straight alpha that the wrapper converts for each render path, and compiled for WebGL2 too. Holds, rolls and lifts are components by part roles (band, envelope, protect, outside, shadow, join) through one layered long-note path; judgment effects are instances, one per recent judgment on its own clock. Parts draw into the same quad stream as actors, with the same blends, masks and textures, packed into atlas pages; actors stay for StepMania's elements. Across lanes, mine links stay the engine's; judgment links are decision 66's. A component never changes judging or replay inputs.

66. **The authored SVG skin becomes Infinito, the only default, with opt-in adjacent judgment contours** (2026-10-25). The design developed as Spiral Base replaces the earlier Dito and its color variants (never released, so removed outright) under the stable default key `bundled:dance/infinito`; procedural arrows remain an internal fallback, without a picker entry or Lighter control. Saved Dito / Spiral Base selections and controls move to Infinito, and what it no longer declares or takes is let go. Its taps, receptors, long notes, lifts and hit effects use components and skin-owned materials; mines retain actors for field-aligned neighboring electricity. A judgment component declaring all three roles `rim-left`, `rim-right` and `link` opts into links between visible matching effects on physically adjacent receptors, partitioned by scroll row. The renderer finds the neighbors from where the lanes are drawn (whatever the layout's order or direction), places a bridge by its two ends alone (not by the explosion's own turn, zoom or motion) and hides a rim only on the instance that is linked. The bridge uses the weaker endpoint fade; repeated hits emit one bridge per pair. Ordinary components are unchanged (`crates/render/src/noteskin/judgment_links.rs`).
67. **No jumps becomes At once, which can also keep jumps and leave out hands** (2026-10-26; `docs/plans/chart-simplification.md`, "At once"). For charts written for a keyboard, or for a hand beside both feet, played on a pad. Options → Play → At once: Any, Up to two (StepMania's NoHands, `RemoveSimultaneousNotes(2)`), One (its NoJumps, as before). A play option rather than a generated version (the maintainer's choice): it applies to every chart, generated versions included, adds nothing to song select and marks the play assisted, as the other cuts do. One row rather than a second toggle beside No jumps (the maintainer's choice): `TransformOptions::at_once` replaces `no_jumps`, which settings and kept plays from before still read as One.
68. **One header on every screen, the play's quit button on every pointer, no autoplay switch** (2026-10-26; `docs/plans/theme.md`, "The screens' header"). The maintainer's requests. Song select, Options, the credits and calibration pages, the results and the editor share the header: a Back button of three bars at the left (the compact layouts' "‹" became it too), the Dosis wordmark filling the header's height, live as the start menu's title, then a divider and the screen's name in small muted caps. Song select's search field goes to the header's right, the mods beside it; its autoplay switch is gone (not useful): the address's `auto=1` and desktop's `--auto` alone. The play has no link out of it on either shell: the scene's quit button (the touch screens', hold or double-tap to quit) shows on both shells for two seconds after the mouse moves, and throughout on a touch screen; the web's "← back" link over the play is gone. The credits' and calibration's pages have a scrollbar beside the column (`Column.Bar`: the track jumps, the thumb drags).

69. **The menus move part by part, screens following each other on both shells** (2026-10-26; `docs/plans/theme.md`, "Transitions"). The maintainer's request. The header and the start menu's title come from above, the footer and the menu's choices from below, the lists (song select's wheel, Options's rows, a page's column, the results's panels) from the right, a song's side (the song panel, the sections, the score) from the left, the backdrop fades (`ddi_ui::screens::transitions`, tuned by `Motion.*` in `infinito.toml`); reduced motion keeps the fades. Screens never cross: the one leaving plays `Off` first, then the next comes in, and a screen uncovered plays `On` again. The web's pages are one `Ui` each, so its `Navigate` and `Back` requests now leave the screen first and go out once it has left, the layer kept as it ended until the page changes; the browser's own Back shows the entrance alone. Desktop's stack covers the screen under a pushed one the same way, so both shells show the same sequence.
70. **The number pad is every layout's second set of keys** (2026-10-27; `crates/chart/src/layout/mod.rs`). The maintainer's request. A pad seen from above: 4 2 8 6 for the arrows, 7 and 9 for the up diagonals, 1 and 3 for the down ones, 5 for the middle panel or the onigiri; Single, Solo, Double's right pad, 5 keys, 7 keys and 9B keys (the whole pad, its second set of arrows on the corners) join pump and techno, which had it. The main keys stay first and unchanged; `Numpad*` codes are the number pad's alone on both shells (the physical `KeyboardEvent.code`, whatever Num Lock says), so the number row never plays. 9A keeps danoniplus's keys: its two hands do not map to one pad. Every version writes the single table, so `ControlBindings::sanitize` reads a table equal to a layout's defaults less the numpad keys as the defaults (`NUMPAD_ADDED`), and a player who never bound keys gets the pad; a table changed by hand stays as it is. The menus take the pad's 8 2 4 6 as the arrows on every screen (`ddi_ui::nav::key_action`), with Numpad Enter as before; a text field being typed into keeps the digits.
71. **CI keeps its FFmpeg builds in a release and its caches under the cap** (2026-10-27; `docs/plans/video-backgrounds.md`, "CI"; AGENTS.md, "Deployment"). The maintainer asked for faster CI. The caches held 12.5 GB against a 10 GB cap, so GitHub evicted entries in use: the web's decoder module was rebuilt on cold runs, the test job took 14 min instead of 6, the DanOni handoff 42. Now the FFmpeg builds, pure functions of pinned recipes, are assets of the rolling `build-inputs` pre-release named by their recipes' hashes, built by `build-inputs.yml` when a recipe changes and fetched by every job (`.github/scripts/video-assets.sh`); Rust caches are saved on main only, pruned to the newest of each key after every deploy and DanOni run (`prune-caches.sh`; the first run showed the DanOni caches saved after deploy's prune, their predecessors keeping the total over the cap), and built without debug info. The DanOni importer's pinned Ruffle worker (the two largest entries left) may join the release later; caching our own crates' compiles (sccache) is the next step if the measured runs still spend their time compiling. The Linux jobs' `ffmpeg` command came from Ubuntu's package next: the Azure apt mirror throttled its 150 packages to 40 KB/s on three runs in a day (9, 18 and 28 minutes against the usual 30 s), so it is a static build from BtbN/FFmpeg-Builds' releases, pinned by tag and SHA-256 and installed by `.github/scripts/ffmpeg-command.sh` (the same major as the helper's FFmpeg). The next run had the mirror throttle the headers' own install (a systemd upgrade `libudev-dev` requires, 3 minutes) and the importer's Mesa (9 minutes), and the same reports stand against the Ubuntu 26.04 image (actions/runner-images#15142): the image is not the cause, so `.github/actions/apt` keeps each job's `.deb` files in the Actions cache by package set and image version (dpkg installs them on a hit, nothing fetched) and, on a miss, puts Canonical's archive before the Azure mirror in the runner's mirror list before downloading. Its first run had every apt step miss and finish in 14 to 45 s through Canonical's archive (the Mesa set's 40 MB in 5 s), and showed a run's jobs landing on two image versions while GitHub rolls one out, so the prune script keeps the apt entries of every image (a few MB each, dropped by GitHub after a week unused) rather than the newest per package set, which evicted the other image's every run.
72. **The field preview's skin is readied ahead and never stands in** (2026-10-27; `docs/plans/start-prompt.md`, "Readied ahead"; `docs/plans/ui-core.md`, 6.3's desktop note). The maintainer saw the start prompt's receptors appear late, Options' preview show the built-in arrows for a moment when its layout changed on the web, and no change at all on desktop. Now song select's place report has each shell ready the diagram's skin for the chart shown (`Controls::for_chart`, `ddi_shell::receptor_skin`; `Field::warm`, `FieldPreviewHost::warm`), the web's one preview outliving its pages; both previews draw nothing until the skin wanted is in, readied for the layout wanted (the last frame holds meanwhile); desktop hands the preview the options' edited settings on the layout picked for it (`Shared::preview_settings`), as the web did; and P on Options cycles that layout from anywhere (Shift+P backwards), its keycap on the selector.

73. **Controller hints follow actual bindings, with reachability fixed first**
74. **The web loader shows the title, on the game's clock** (2026-10-28; `docs/plans/start-menu.md`, "Screen"; AGENTS.md, "Deployment"). The maintainer wanted the loading screen to look like the game's UI and asked whether the animated title fits the first round trip. It does: the title study's shaped Dosis paths as inline SVG, each distinct outline once and placed by reference (seven for fifteen glyphs), the initials' rings cut by the atlas's clearance and painted with the palette as a repeating gradient folded by a turbulence, 2.1 KB compressed (`site/boot-title.svg`, `tools/title-design/boot_title.py`); the page, which Trunk now minifies in release builds (10.1 KB to 6.3 before the title), stays at 8.9 KB of the 12.5 the rule allows. The title and the bar stand where the start menu's title and Singleplayer land (the boot script mirrors the virtual screen, the narrow fit and the title menu's layout), the SVG's time is `performance.now()` and the screens' live art took the shell's clock (`Ui::set_clock`, `Cx::clock`; desktop's host clock) instead of each screen's own count, so the loader's title and the menu's share a phase (the ring's color measured 0.11 of the palette past the material's phase, both going backward a palette per 4 s) and the header's wordmark keeps its phase across screens; the shell fades once the first screen is at rest (`boot::ready_when_settled`), a quarter second after the menu's entrance began, so the menu appears under the same title; the menu built under the loader stands its title in place from its first frame (`StartScreen::in_place`), the entrance kept for its later visits, since the maintainer saw it slide in under the loader's. The page is minified in release builds only (`Trunk.toml`), and check-boot holds a dev build's page (unminified, the dev server's reload script inside) to everything but the budget. The first look showed the rings without their gap and without folds: the clearance mask and the folds filter were named `c` and `f`, as two of the glyph shapes, and a `url(#…)` landing on a path is ignored; the masks, filter and gradients now take names no shape can have. Reduced motion holds both at zero. First as a gradient folded by a turbulence, a likeness; then, the maintainer asking for the real thing, the Vivid material ported to JavaScript on a canvas (`site/boot-art.js`: the WGSL's math on doubles, each ring's field at most half the device's pixels, a few milliseconds a frame), with the menu's outline rain particle for particle (`crates/theme/src/rain.rs`'s math, the atlas's two outlines) and the progress bar painted the same way, the rain's clock on the shell's too, so that title, rings, rain and colors are the game's at the handoff; 11.3 KB of the 12.5. The clock is the wall clock (seconds since the epoch, on the web the page's time origin plus the frame's time, on desktop the wall origin run on by the host clock), as the maintainer asked, so a reload or a start never begins the art over from the same state; the shell's fade waits for the first screen's textures too (the rain's atlas, an SVG, came late on a cold load: the SVG worker's module was fetched and compiled on that first image; it is warmed at boot now, and `web::textures::counts` holds the fade); then, the maintainer wanting nothing essential left to load at 100%, the web's `preload` loads from the first host's first frame the theme's essential images at the sides the screens draw them (`ddi_ui::screens::essential_images`, kept beside the screens so it cannot rot), the song manifest, the skins' index and the skin the settings name readied for their style on the app's field preview, the bar's last stretch counting each (8 s at most), the maintainer choosing to wait for the skin too, a snappy first play over a sooner menu; then, the maintainer wanting the bar to move evenly, each part is weighted by the milliseconds it should take (the boot script measures the link over the download's first half and sizes the download's share from the rest's expected time, left by the app in `localStorage` at the last fade; the app weighs the skin's files by their bytes on that link, all asked for at once as the index names them, and its drawings by the count its last load took, a skin that should take longer than it waits for not waited for at all), and the bar as drawn follows the reports at a bounded pace, under 0.95 of them, filling the rest over 0.24 s once the app is ready; the screens built under the shell keep their entrances for the fade (`Ui::hold_entrances`, `Ui::reveal`), the title in place meanwhile, and a direct play route's prompt is waited for as a page's screen is (`boot::expect_host`); the bar's done part borrows the focused button's outline paint (the loader's first bar, painted as the title's rings, looked wrong at that scale). The deployed page came out at 12.3 KB against the local 11.3: CI builds with Trunk 0.22, whose swc minifier serves `data-trunk` script assets only (files of their own, which the rule forbids) while an inlined script is copied verbatim and its HTML pass keeps JavaScript's comments and names (0.21's minify-js did not; Trunk dropped it as broken), so `xtask minify-boot`, a pre-build hook, minifies the boot script (moved to `site/boot.js`) and the art with the same swc crates, three compress passes and top-level mangling, into `target/boot/` for release builds and copies them for dev builds; the page is back near 10.5 KB.
75. **A quit is a play, kept and shown; the results leaner** (2026-10-28; `docs/plans/play-history.md`, `docs/plans/start-prompt.md` "Entry points", `docs/plans/theme.md` results; AGENTS.md). The maintainer wanted a cancelled play (Escape held or twice, the quit button) to land on the results with its partial outcome, recorded with a marker. Now `Player::quit_at` judges the play to the quit and leaves the notes left unjudged, as an immediate fail does (since 2026-10-29: counting them as misses, the first form, filled the results' timing panels with red; the gauge stays, so a quit never reads as a fail), finishes the play and grades it QUIT (`Results::quit`); the session's `Aborted` carries the results and facts, both shells keep the play (`Ending::Quit`, the lamp QUIT; never a best nor the ghost: the partial score is a null, not a zero) and show the results, QUIT in the danger color where the grade goes, no lamp; the log keeps where it quit (`PlayLog::end`, format version 3), so a replay and a judging again quit there and check out. The results screen lost the panel sets' tabs (the main set shows; the setting waits for a picker), its bar is Retry then Song list as plain buttons (the accent look of Retry read as a focus beside the outline on Song list), Song list focused first, Left and Right moving the focus along the bar; and the prompt after Retry counts down to Start as song select's does, the web's Retry press keeping a context for the play the same way.
    (2026-10-27, implemented; [plan](plans/controller-hints.md),
    [audit](research/controller-reachability.md)). Keep positional South/East
    Confirm/Back on every family, including Nintendo B/A; hint-style overrides
    never remap input. Preserve North's contextual shortcuts, add West for a
    visible More actions menu and shoulders for chart/section/panel navigation
    (editor: lane selection). Controller results directions navigate focus;
    shoulders change panels. Editor South places while dedicated Start listens.
    Dance Single defaults use LB/LT/RT/RB for Left/Down/Up/Right, retaining
    D-pad and face alternatives. Saved/cleared tables and other layouts stay
    unchanged. Per-layout manual setup remains where defaults do not exist. The maintainer permits keyboard/IME entry in all free-text fields,
    with controller access before and after typing; numeric editing must work
    with a controller. No virtual keyboard. Both shells use the shared
    contextual resolver; More menus, armed capture and numeric forms provide
    the audited alternate paths. Shared binding-derived hints use conservative
    family detection, Generic fallback and per-model presentation overrides.
    The receptor diagram follows the play's device assignment with pressed
    states. Native GPU and shared tests cover synthetic inputs; real hardware
    and transport combinations still need verification.

76. **No device alerts; calibration settles by itself** (2026-10-29; `docs/plans/quiet-calibration.md`). The maintainer found the first-run and new-device banners, the devices line, the prompt's new-device step and the calibration outcome card too technical and too intrusive, and asked for them to go: a device first seen plays on the default offsets, kept as its profile from the play on with nothing asked (`Settings::register_devices`; the notice bar, `ddi_ui::screens::notices`, the web's device watcher and desktop's banner went with it, the UI's chrome layer staying for later use); a calibration run adds a meaningful correction to the offset in effect by itself, says what it came to in one plain line on calibration's menu (`ddi_session::calibration::settle`, `screens::calibration::last_runs`) and goes on to the guided flow's next test or back to the menu. In their place, one quiet line on the start prompt beside its buttons ("Timing not calibrated", or "Hits run 21 ms late", with a Calibrate link), kept or dropped by what the kept plays on the devices in use say of the timing (`history::timing::timing_verdict`: a consistent shift suggests calibrating, noise around zero over enough hits dismisses the suggestion, anything else leaves the neutral line for an uncalibrated setup only; nothing is ever applied from it, as the maintainer asked).

77. **W A S D are the arrows' second set** (2026-10-30; `crates/ui/src/nav.rs`, `crates/chart/src/layout/`). The maintainer asked for W A S D beside the arrows, in the menus and in Single and Dancing☆Onigiri's 5 keys, with Space for Enter (the menus took Space already). The menus read KeyW, KeyA, KeyS and KeyD as Up, Left, Down and Right by physical code (Z Q S D on AZERTY); Single's defaults are the arrow keys, W A S D, then the number pad, the maintainer choosing W A S D over D F J K, whose D clashed (Left there, Right here); 5 keys gains W A S D between its arrow keys and the number pad, the onigiri staying on Space. A table saved with an earlier version's defaults (D F J K with or without the pad, 5 keys without W A S D) reads as the defaults (`bindings::earlier_defaults`). W A S D always move, so the W shortcuts moved, as the maintainer chose: the results' and song select's Watch replay to V, the editor's audio view to G (Shift G its modes).
78. **The field sits in the middle, or on a side** (2026-10-31; `ddi_engine::FieldPlace`, `FieldGeometry::placed`). The maintainer asked to place the field left or right, centered by default: Options → Screen → Field position, Center, Left or Right. A side's field is centered on that half of the screen, where StepMania puts player 1's and player 2's, the same size as the centered one, and never nearer the edge than an arrow's width where the screen has that much room (an upright phone's field, filling the width, does not move). What is drawn with the field moves with it (the filter band, the life gauge, centered over it as wide as before, the judgment, the combo, the lyrics and a work's stage, the touch lanes, the quit button's room, the start prompt's band), since the sides are meant for local two-player matches later, each player's field with its own gauge; the score and the watermark keep their places on the screen for now. Drawing only: judging, replays and the history never see it. Options' field preview, the prompt's controls diagram and the chart editor stay centered.
79. **R or `\` restarts the play at once** (2026-11-03; `ddi_session::play::SessionEvent::Restart`, `PlaySession::into_restart`). The maintainer asked for a quick restart made as the quit is, held or pressed twice: R, or `\`, which no played layout binds. A key a lane is bound to plays the lane instead, as the lane covers' keys do: Dancing☆Onigiri 9A's third lane is played on E or R (danoniplus's own key table, kept as it is), so `\` restarts there, and the same goes for a player's own binding. The play starts again at once on the same sound, music, chart and options, with no prompt and no countdown, the backdrop as it was; the play left is not kept (a do-over, not a quit: the history would fill with QUIT lamps), though a fail already kept at the fail stays kept. None in a replay or a calibration; the editor's playtest starts again where it started. The bar under the hint is blue, the quit's red.
80. **The built-in notes are Infinito's, made light** (2026-11-03; `crates/render/src/shader.wgsl`, `render::sprite::{Glyph, Paint}`). The maintainer asked for the built-in arrows (what a skin's missing elements, a skin that did not load and `builtin` draw) to look like Infinito, simplified to stay very light, with a super light mode with few features in mind for later. They stay one instanced pipeline and one draw, with no textures, no material passes and no per-frame work beyond the instances, each fragment a handful of distance fields and sines. Kept exactly: Infinito's silhouettes from `_spiral components.svg` (the arrow with its chevron and shaft grooves, Up and Down a unit toward their tails as its vertical shapes; pump's rounded-square centre; the onigiri, its nori open below; a ring for any other lane), 0.83 of a lane wide; its palette; the four-step one-beat charge, full on the hit; the receptors' neutral band, light on each beat's first fifth, its faint fill and press. Simplified: the material's domain-warped noise is a few sines (the same palette window, broader blotches); a long note's body is a column as wide as the arrow, its head end rounded as the wings, its tail pointed, painted with Infinito's green or purple waves without their noise, with thin chevron ribs pointing as the arrow (rolls' ribs at twice the pitch, without the stacked scales and their pulse); a lift is a pale mint arrow without its trail or reversed charge; a mine is an eight-pointed band turning round a red core, its edge lit blue, without the electricity or links; a hit glows round the receptor in the judgment's color, lightened, without Infinito's explosion art. The note color setting still chooses the paint: Vivid and Flat take Infinito's palette window at its phase (`ColorScheme::palette_phase`), Rainbow its families' waves, Quantized, one color and the chart's own colors a plain shimmering band. A super light mode would drop the paint field and the shadows first (a flat band, the same shapes), then the charge.
81. **Announcers: StepMania's packs imported, spoken where 5.1 speaks them, and a few lines of ours** (2026-11-03; `docs/plans/announcers.md`, `docs/announcer-lines.md`, `docs/research/announcers.md`; `ddi_library::announcer`, `ddi_session::announcer`). The maintainer asked to import the announcer packs made for StepMania, ITGmania, Etterna and the rest, Etterna's extension of StepMania's lines the starting point, then a few lines more. Imported, never bundled: the maintainer's example packs stay local (an ignored test reads them; tests generate their own), and a pack of our own is explored apart (ElevenLabs, not bundled; bundling it would amend this). Amended 2026-11-06: our own packs, `Mr. Clank` (English) and `ガキンさん` (Japanese), made with Kokoro-82M and released as CC0, come with both shells (`assets/announcers/`, keys `bundled:<name>`, listed first, never removed), the maintainer keeping the announcer Off by default; no other pack is bundled. Off by default, one choice for every layout under Options → Sound, with a volume of its own as a share of the music's; presentation only, never judging, the clock, a play's log or a replay's outcome, and a line not decoded when due is left out (Start never waits for it). On the web an import's announcers are stored in IndexedDB (`announcers`, their sounds in `files`); desktop finds them in place in the song folders' `Announcers/`, zips too. Read: StepMania 5.1's layout, names and aliases, without regard to case, Etterna's `evaluation aaaaa` and `evaluation f`; a folder with no sound in it is no line (5.1 lets a readme silence one). Spoken with 5.1's timings and order: `ready` and `here we go` fitted into the lead-in, one gate shared by the comments (10 s), the combos and `combo stopped` (2 s), counted from the play's start, a line that comes too soon dropped rather than queued, lines free to overlap; one results line by precedence, then the cheer 2.5 s later for AA or better; song select's intro at each showing and a chosen chart's comment (repeat, new, hard, general); each line's variants taken from a shuffle kept for the run, a play decoding only what it can use, four variants of a line at most. Ours, in StepMania's style so a pack with them still works there, each falling back to a 5.1 line or to silence (the maintainer wanted all of them): `gameplay restart` (decision 79), `gameplay full combo w1`…`w3` and `gameplay full combo` as the last note is judged, then `cleared`; `gameplay life lost` and `gameplay last life` on the gauges that count lives; `gameplay N combo` past 1000 before `combo overflow`; `evaluation quit` (decision 75); `evaluation first clear`, which the maintainer chose over `new record` for a chart's first cleared play, `new record` speaking for a first play only where no other results line can. The `oni` comment speaks on the gauges of lives (StepMania's battery, DDR's LIFE4 and RISKY), as the maintainer chose. Never in calibration (nothing may cue the player), the field preview, the controls diagram or the editor; autoplay, replays and playtests speak but never say `first clear` or `new record`. The voice is on a bus of its own after the master on both shells, which a fail's hold and a work's fades leave alone, so `gameplay failed` carries into the results; desktop keeps the play's sound through its results for their line. Lamps past the full combos (single-digit perfects, LIFE4's) wait for a pack author's asking. Effects audition 2026-11-15: `tools/announcer-design/effects.py` compares the existing takes through SoundCraft's race, arena and stadium treatments, at matched loudness in both languages, alone and over music. On 2026-11-16 the maintainer selected `stadium-soft` and the lead "Here comes the next challenge.…" after the endings study (`pack-endings.toml`). All 217 English sounds use that lead; both packs (433 sounds) include the effect through `stadium.py`/`stadium.json` and SoundCraft 0.20.1, then the shared gain/limiter finish (`announcer-finish-v1`). Opening-call durations stay unchanged by the effect, other tails are bounded to 0.6 s, and MP3 encoding happens once at the end. After the FFmpeg replacement was approved, studio and generation moved to shared Rust processing (`announcer-stadium-rust-v1`), using the same captured responses and saturation. Advanced → Stadium effect is optional and saved with the draft, applied to original recordings for preview/scenes/export. The browser loads response files on first use. Neither studio nor generation needs SoundCraft; FFmpeg remains for pack encoding/metering. Amended 2026-11-17 (the maintainer): the two packs are one built-in announcer (`assets/announcers/Clank/`, `bundled:clank`, a voice a language), **on by default**, speaking the game's language unless a Language row says otherwise (each language, or Mixed); settings with it Off or with either old pack moved to it once (`Settings::announcer_moved`), the old language not kept, other packs kept, those who had it Off told once on song select with a link to turn it off; a chosen announcer that is gone falls back to it, never to Off. Announcers are pools of takes a pack's folders make (`announcer.ini` declares languages and names), filtered by the player's choices before the session sees them, so its timing and precedence are unchanged; a pack's `announcer.lua` may build its pool once at load on the sandboxed Lua (a take for several lines, tags the player switches off, parameters declared in `announcer.ini`), never during a play, refused whole for its folders when it fails; the built-in runs on its own (`docs/plans/announcers.md`, the last sections).
82. **The UI speaks Fluent messages, English the source and Japanese first** (2026-11-07; `docs/plans/localization.md`, `crates/l10n/`, `locales/`). The maintainer asked for the UI in Japanese as well as English, the approach settled first so that more languages are easy to add (British English, the main European languages, Russian, Korean, Turkish, Tagalog later; none right to left), no text reaching the screen without passing through translation, and a check of each language's coverage before a release. Messages are Fluent files, one a language an area, each English message a typed function made at build time (its comment declares its variables), returning a `UiText` in the thread's language, falling back to English; what is not ours to translate is `UiText::data`. Judgments, grades and the game's readouts vary with the Judge, never with the language. Whoever changes English text writes every maintained language in the same change; a translation is unverified until a review is recorded against hashes of the English and the translation (an agent's or the maintainer's), so drafts always show and a review lapses by itself when either side changes. The pseudo-language `qps-ploc` and a walk of the screens catch text written in code (those not moved yet listed, the list only shrinking); `xtask l10n check` fails a language missing a message, and a shipped language must be complete for a release, its review states listed, not required. Japanese is drawn with Noto Sans CJK JP (the DanOni SDK's face), with Unicode line breaking. Fluent's runtime costs the web build 58 KB gzipped, under 2%. Amended 2026-11-17 (the maintainer): Japanese is shipped, so a Japanese system gets it on the web and on desktop, its drafts unreviewed as they are; DDI's judgment words are English by default (Japanese or the game's language where chosen); stored settings' language, judgment words and cursor were put back to the defaults once (`Settings::defaults_reset_2026_11_17`).
83. **DDI, the game's own ruleset, is the default** (2026-11-12; `docs/plans/ddi-ruleset.md`, `crates/engine/src/rules/ddi.rs`). Until now the game played other games' rules; multiplayer needs one ruleset everyone plays, and a ruleset of our own takes what we like of each family: windows on a 1/120 s grid (1/144 Hard, 1/90 Easy) with an early and a late word a tier, W0 "Absolute" inside the best one, combo to W3, optional Boos, mines that lock their lane for a second, holds credited by whole seconds, a life of 0 to 100, one point count shown as a score out of 1,000,000, a percent and an absolute score, grades to Absolute Dito with floors, DDR's full-combo lamps with three FFR-style flags. It is the first ruleset in Options and the default for new settings; settings that named ITG, the default before, moved to it once (the settings store every value, so a default and a choice cannot be told apart), and their kept ITG plays were judged again under it from their input logs, what they came to under ITG kept beside (`docs/plans/play-history.md`, "Judged again under other rules"). The other rulesets stay, unchanged. It plays every chart, pump's and Dancing☆Onigiri's too, under the ruleset mode's default. The multiplayer prototype's rooms play it alone since round 3 (2026-11-12): its difficulty and Boos are match rules, and a battle's shock is a mine that locks its lane.
84. **MSD stands in for a rating of our own** (2026-11-18; `docs/plans/msd-ratings.md`, `crates/msd/`, `ddi_ui::state::ratings`). The maintainer wants chart ratings of the game's own in place of the simfiles' numbers, and a skill radar, both behind options Off by default; their simulation rating (`teacher-v1`) was not ready ("too slow and too flat a scale"), so: "Maybe we can use MSD for the feature and replace it with a new system when it's ready." MSD is Etterna's calculator (MIT), translated file for file for four keys and checked against upstream's own build to the bit on nearly every chart. Ratings are made in the background where an option wants them, never during a play ("we should pause it during gameplay, even if it can in theory run in parallel"), kept per device by chart digest and calculator version, and are each device's own display (nothing is agreed between peers). Everything that reads a chart's meter for a decision (sorting, ladders, the CPUs, the editor) keeps the song's number. Amended 2026-11-20 (round SLB, the maintainer; `docs/plans/msd-ratings.md`, "Round SLB"): the skill radar is always shown, with no option, and the DDI estimate (`crates/rating`, the game's own estimate of a dance-single chart's level) is the default rating, made in the background for everyone (stored settings moved to it once, `Settings::ratings_moved`); MSD and From the song (the simfile's own numbers, with StepMania 5.1's Groove radar) stay choices. Since 2026-11-24 MSD is not computed while From the song is chosen. So the decision's title is history: MSD no longer stands in by default, the estimate does, and it is not behind an option Off by default.

The multiplayer decisions below (85–115) were recorded on 2026-11-25 from the multiplayer plans, the progress note and the coordinator's notes of the rounds, each with where it is written; they were made between 2026-11-09 and 2026-11-25. Numbers, windows and versioned rules that stay provisional are not decisions and are listed in the progress note's "Provisional choices".

85. **Multiplayer begins with CPU practice and invite-only rooms; public play comes later** (2026-11-10; [the handoff](plans/multiplayer-prototype-handoff.md); 2026-11-25, section 5 "What comes next"). The maintainer authorized these two flows while the wider design went on; public matchmaking (Find match) and room browsing (Browse rooms) stay unbuilt, and on 2026-11-25 the maintainer moved them from non-goals to "later".

86. **Online rooms run on the private server, and the room's model is one crate both run** (2026-11-10; the progress note, M1 and M5c). The maintainer asked for every backend part in the private server (`../ddi-server`, a Rust Cloudflare Worker) and for its messages and state machines to be shared with the game; so the room's reducer is `crates/room`, pure, run by CPU practice's local authority and by the server's rooms alike. (That the shared crate lives in the game's repository was the coordinator's choice from that request.)

87. **Twitch is the online identity; CPU practice needs no sign-in** (2026-11-09 and 2026-11-10; `docs/plans/multiplayer-ui.md`, "Sign-in and participant identity"; the prototype's request). No registration, password or recovery of the game's own; bots are an identity of their own (decision 114).

88. **Multiplayer is open to everyone** (2026-11-14; the progress note, "Feedback round D", "Multiplayer is no longer hidden"). "I think we can remove the dev flag for the Multiplayer mode": the start menu's Multiplayer opens the multiplayer home on both shells; inside it Find match and Browse rooms say "Coming soon"; the home's order puts CPU practice last.

89. **Rooms play DDI alone** (2026-11-11 and 2026-11-12; `docs/plans/multiplayer-ui.md`, D0 and "DDI in rooms"; decision 83). The ruleset is the match's, never a player's own Options ruleset; DDI's Timing difficulty and Boos are match rules; Practice is never offered.

90. **Attacks are automatic and a match rule, On by default; a shock is a mine** (2026-11-11 and 2026-11-12; `docs/plans/multiplayer-ui.md`, D1–D8, "DDI in rooms" and "after testing attacks"). Power is earned by timing (DDI's W0 and W1 earn 2, W2 earns 1), a full bar is launched as an attack by itself, and a battle's shock is judged as a mine: it costs life, breaks the combo and locks its lane for a second. "I think it's working really well, we can switch it to On by default"; anyone turns the rule Off in Rules.

91. **Each player chooses an attack policy, changeable during the play; Top score attacks the top score** (2026-11-11, 2026-11-20; `docs/plans/multiplayer-ui.md`, D8; the progress note, "Round DC"). Spread, Retaliate or Top score (named Leader until 2026-11-20), chosen before a stage and changed during it from the next checkpoint, kept in the play's log. Top score: "Make it attack the top score", ties "Random pick as tie breaker" (a pick drawn from values every device shares).

92. **Shocks per attack is a match rule, four by default** (2026-11-16; the progress note, "Feedback round N2"). After the session with real people found eight a lot; 2, 4, 6 or 8, an attack's cost unchanged.

93. **One picker at a time** (2026-11-12; `docs/plans/multiplayer-ui.md`, "one picker at a time"). The room's picker, its owner at first, chooses its songs; an operator takes the pick over at once with Pick songs; it goes back to the owner when its holder goes.

94. **What a room does when its host goes is a room setting** (2026-11-12 and 2026-11-13; `docs/plans/multiplayer-ui.md`, "a room's host"; the progress note, "Decisions round B1", "The host's succession"). "If the host leaves": Pass it on (the default) or Close the room. "A co-host role should never be inherited", a co-host comes before a member, and a co-host's disconnection changes no role; an observing administrator is skipped. Leaving asks first where it costs something; CPU practice is never asked about.

95. **One award table for every field size, first place alone at 12** (2026-11-13; the progress note, "Rooms of 1+72 players", "The award curve", and "Decisions round B1", "One award rule"). Fields of nine or more read the eight-player table (12, 9, 7, 5, 4, 3, 2, 1) stretched toward the top, fields under eight read it squeezed up the field ("for consistency"), in whole numbers, equal neighbors fine; "first place alone at 12 seems good for all curves".

96. **Up to 73 competitors a room** (2026-11-12 and 2026-11-13; the progress note, "Rooms of 1+72 players"). "I want to increase the room limit from 1+8 to 1+72 players, and for 'watch only' I'd like to have no limit (at least within reason of what the Cloudflare deploy can work with)": 73 competitors, people and CPUs (`RoomPolicy::INITIAL_COMPETITOR_CAP`); the member bound of 384 is provisional.

97. **Adaptive charts, the default for a new room** (2026-11-13, 2026-11-14; the progress note, "Adaptive charts" and "Feedback round D", "Adaptive is the default"). A player who runs out of life steps down to an easier chart of the song rather than going out, and steps up after clean bars, the picked chart's harder ones too; stepping down never ranks a player below by itself: a stage under Adaptive ranks by the score as earned. "I think we can also make Adaptive the default."

98. **Under Adaptive each player starts on a chart of their own** (2026-11-22, room model revision 23; the progress note, "Round OC"). The pick or the draw names the song; each player's chart is chosen on the room's song list or the Ready card, their usual difficulty where they chose none; CPUs by their level.

99. **Leaving a stage's play is a forfeit at once** (2026-11-13; the progress note, "Watching a stage", "Out of a stage"; the coordinator's notes). A forfeit keeps a place in the standings, and the player watches the stage on from their own dimmed field until it is decided.

100. **Every opponent is a field of their own, drawn in the player's own noteskin; no list of opponents** (2026-11-10, 2026-11-12, 2026-11-14; the progress note, M6, "Feedback round A" and "Feedback round E1"; `docs/plans/multiplayer-ui.md`, "no list of opponents"). One noteskin for everything ("doesn't have to look super good"); at least eight opponents always shown, every opponent where they fit (up to 72).

101. **Outcomes are self-reported: private rooms run on trust** (2026-11-24, the maintainer, in the coordinator's notes; `docs/plans/multiplayer-online-play.md`, "Trust"). Each device judges its own play and reports it; the room ranks the reports (`self-reported-v0`). What matters for private rooms is that hosts and co-hosts can kick and that people banned or blocked on the host's Twitch are kept out; anti-cheat matters later, for public rooms, matchmaking or rankings.

102. **A client and the server of different room model revisions refuse each other; the server deploys first** (2026-11-13, 2026-11-14; the progress note, "Decisions round B1", "Reload to update", and "Revision 9"). "Refusing with 'reload to update' seems useful, I'd rather not focus on keeping compatibility right now": `ROOM_MODEL_REVISION` is raised whenever peers must agree on something new, an older client is told to update (the web offers Reload), a client refuses an older server ("The server is being updated"), and no per-feature soft failures are built for older peers. The server and the game deploy together, the server first. A room stored by an older revision still loads.

103. **CPUs in an online room are computed alike on every device** (2026-11-13; the progress note, "CPUs in private online rooms"; `docs/plans/multiplayer-online-play.md`, `online-cpus-v0`, PROVISIONAL). The maintainer queued CPUs for private online rooms; the way they play (no connection plays them, every device computes each one from the chart, its level, its seed and the shocks put in, devices report for them and the room takes the first report) is that round's design, and whether the first or a majority of reports should stand is still open.

104. **A CPU has one of ten levels, shown as stars, and plays the whole chart** (2026-11-12, 2026-11-14; `docs/plans/multiplayer-ui.md`, "CPU levels"; the progress note, "CPUs play the full chart"). Levels 1 to 5 silver, 6 to 10 gold, never a number or "of 5"; "CPUs should play the full charts" (holds, rolls, lifts, the chart's mines). The levels themselves are provisional (never measured against people).

105. **The audience watches without signing in** (2026-11-15; the progress note, "The audience watches without signing in"; `docs/plans/multiplayer-audience.md`, "Sign-in: none"). "I think we should let the audience spectate without having to sign-in and be anonymous": anonymous seats counted by the connecting network (eight a network, "as long as sign-in seats don't count on their own network"), the address dropped once its daily mark is made.

106. **An online room keeps its own list of songs** (2026-11-19 to 2026-11-22, room model revisions 17, 19 and 21; `docs/plans/multiplayer-room-songs.md`; the progress note, "Round RL1" to "Round RL3", "Round DB"). Songs uploaded when added and kept while the room lives, downloaded ahead by each member's device; hosts add by default, the owner may let everyone add (a person up to half the list, hosts and co-hosts exempt); bundled songs are uploaded as any other; an abandoned room's songs are kept a day after its last activity; no cap below the share's own limits (2026-11-22: "leave the share limit").

107. **Song choice by the group is a match rule, by a draw** (2026-11-19, room model revision 22; `docs/plans/multiplayer-room-songs.md`, "The maintainer's decisions of 2026-11-19"). Host (the default) or Group; under Group only those who will play choose, a host's or co-host's own choice starts the countdown, the server draws one entry a person, the choices are cleared after each draw; Repeats: Allowed (the default), Not in a row or Not in a match.

108. **A host may keep out the people banned or blocked on their Twitch** (2026-11-20; `docs/plans/multiplayer-twitch.md`, B1–B8 and "The maintainer's answers"). A room setting, Off by default, checked at join, at each ticket and at each pick, with one neutral line to whoever is refused; the lists stay those of the person who set it while they are a member; a timeout keeps a person out while it lasts; Twitch not answering lets a person in, checked again later.

109. **A kick is not a ban, and there is no "kick and keep out"** (2026-11-20, 2026-11-24; `docs/plans/multiplayer-twitch.md`, B9, answers 5 and 12; the 2026-11-24 decision in the coordinator's notes). Kick, behind a Moderate toggle for the host and co-hosts, removes a person at once and keeps no list; to keep someone out the host bans or times them out on Twitch with the mirror on, then kicks them (or closes admission or replaces the invite link). A kick forgets the mirror's cached answer for that person (2026-11-24). Since revision 24 a kicked person comes back only as a newcomer would.

110. **No Twitch ban events; ban checks on the app token later** (2026-11-22, 2026-11-24; the coordinator's notes; `docs/plans/multiplayer-twitch.md`, B4). The mirror asks Twitch at join, ticket and pick; subscribing to `channel.ban` events is not to be built or planned ("I'd skip doing 2"). Asking Get Banned Users with the app token instead of the setter's own link: later, once the mirror is proven against real Twitch.

111. **The host's chat never passes through our server and never shows in singleplayer** (2026-11-19/20, 2026-11-21; `docs/plans/multiplayer-twitch.md`, the request, C1–C2 and "Round TW7"). Each device opens its own socket to Twitch, subscribed by the server with that person's token; the host sets a ceiling and each device opts in, both Off by default; "singleplayer should never require online connectivity, the chat/emotes background should be purely an optional multiplayer feature" (a development script excepted).

112. **A person's Twitch access is kept on the server, and not given up for 30 days unused** (2026-11-20, 2026-11-22; `docs/plans/multiplayer-twitch.md`, answer 1, A2–A4 and "Round TB", "Permissions kept"). A store a person, deleted after 30 days unused; a permission a device used within 30 days is asked for again at that device's next sign-in ("maybe if a permission isn't used for 30 or 60 days, it isn't requested on the next sign-in"), so turning a feature off and on again is not a new trip through Twitch.

113. **The dancing hand in multiplayer is a local choice, Off by default** (2026-11-14; the progress note, "Feedback round E1"). "We should have a local option of whether to show the dancing hand in multiplayer, by default only on singleplayer": Options → Multiplayer, never a match rule; Off, a stage prepares no hand at all.

114. **Bots for testing are a kind of player of their own** (2026-11-11; the progress note, M7d). A development tool against the deployed server or a local one: identity `bot:<name>`, never confusable with a Twitch user, labeled Bot wherever players are listed, signed in with an administrator's share token, never an administrator in a room; bounded by the server (sessions an hour, bots a room).

115. **Usage statistics and error reports, without anything that identifies a person** (2026-11-16, 2026-11-17/18; the progress note, "Usage statistics, steps 1–4"; `site/privacy.html`). The maintainer asked to collect what a real session could not tell them (devices and browsers, connection health, readiness, runtime errors "as long as they don't carry any sensitive information"); daily totals and a room's session log by seat number and fixed words, never per person; the privacy note says what is kept, approved by the maintainer.

116. **A new room starts with the host's Twitch on, its permission asked where a room is made** (2026-11-25; `docs/plans/multiplayer-twitch.md`, "Round RD"). "I'd like to make the default option for creating rooms to be 'Twitch bans: Bans' and 'Show my Twitch chat: Emotes', … the first 'Sign-in with Twitch' should request the extra permissions it needs only when it comes from creating a private room", then "ask at creation. If the person declines make the room with whatever was granted. Keep the host's last choice for new rooms." A new room takes the host's last choice on that device, else Bans and Emotes, made by the server only as far as the host's access grants it; the sign-in from making a room states its purpose and the server picks a fixed set; joining asks nothing new; the room is always made. The host's chat needs no permission of the host (each device reads it with its own). Amends decisions 108 and 111's "Off by default" for the room's two settings; each player's own "Twitch chat in rooms" stays Off by default.
117. **A declined Twitch trip saves the bans Off; an ended access takes only the bans, and one trip puts them back** (2026-11-25; `docs/plans/multiplayer-twitch.md`, "Round RD2"). "After someone declines at Twitch, should their saved choice become Off?" "Yes." The same in Host options: the saved choice follows what the room ended up with. "When a host's Twitch access ends, should chat stay on and only bans go off?" "I think 'yes' too, but the host should sign-in again while asking for the same permissions that were shared before so the host-options can stay the same." The server turns only the room's bans off when the setter's link is gone (the chat needs nothing of the host); the host's device remembers for the session what the room had and offers one trip, asking Twitch for the permissions the access had, after which the bans come back by themselves; declined, decision 1 applies. Remembered on the device, not in the room: no room model revision.

118. **The server makes a stage's battle plan; the members' offers are its fallback** (2026-12-01, room model revision 25; `docs/plans/multiplayer-online-play.md`, "Who makes the plan"). "I'd rather have the server compute it. Eventually I think the server might end up doing that for public rooms and for detecting cheating. So that just moves into that direction a little bit." One planner for devices and server (`crates/battle-plan`, its plans pinned by digest across the move); the server reads the room's shared song in a request of its own, bounded before anything is read, and answers within ten seconds of the song's availability; "no plan" (a reader that finds no chart of the digest, a song past the bounds, an FFR level's SWF, lateness) opens the offers exactly as before.

119. **The game logs through `tracing` with a subscriber of its own; nothing leaves the device** (2026-12-07; `docs/plans/logging.md`, after `docs/research/logging.md`). `tracing`, spans included, never `tracing-subscriber`, `tracing-appender` or `tracing-web`; five levels (error: failed, the player sees it or data was lost; warn: handled; info: a fact of the run; debug: one area turned on; trace: per frame or message, never in a release build, whose ceiling is info); `DDI_LOG` on desktop, `log=` on the web, the experimental settings' level, nothing in Settings' rows; desktop writes a log file by default for the player's own window run alone (info, five runs of 4 MiB at most, the cache folder's `logs/`); no remote sink and no seam for one; the deterministic crates never log.

120. **Uploads are the uploader's to answer for; terms of use say so, in one person's voice** (2026-11-25, 2026-11-26 and 2026-11-27; the progress note, "Round TU" and "Round TU2"; `site/terms.html`). Rooms are private, an upload is readable only by its link and temporary, nothing is blocked by where a song came from, and whoever uploads answers for having the right to share it with their room. The wording was approved on 2026-11-26; the upload notice is a line always shown under an online room's status line, never a dialog; signing in shows one muted line, "Signing in means that you agree to the terms of use.", with the two pages as links and no checkbox; a reported song that should not be on the server is deleted and its room may be closed (the server's operator removes one room song since round AT, 2026-11-27); a key's link lasts an hour to a month, no expiry an administrator's alone; the terms and the privacy note say "I", the developer (私). Not published until the maintainer has read the two pages.

121. **A ban or a timeout heard in a room's chat makes the room ask about that person again** (2026-11-25; `docs/plans/multiplayer-twitch.md`, "Round RT"). "we can't capture a block in real time, which is fine, but we can catch a ban/timeout and I think we could do an immediate kick in those cases", then "Go ahead with that." A device showing the room's chat that hears Twitch's `channel.chat.clear_user_messages` for someone in the room asks the room to check them, once a person in 15 s; the server asks Twitch itself and removes them as the mirror does. It works only while a device in the room shows its chat; decision 110's refusal of Twitch's ban events stands.

122. **Song sources are trusted native plugins on desktop; none shipped; songs not imported stay in memory; one level says how far a song may go** (2026-11-25 to 2026-11-27; `docs/plans/source-plugins.md`, section 9, "How far a song may go" and "Round PH as built"). "akin to plugin systems of other software, like OBS": installed by the player, a process of its own each, no sandbox or network imposed by the host; "I think we shouldn't ship any plugins by default"; memory first, the known cache folder only where memory will not do; "This computer" built in, tentatively, behind its own switch; a source's songs reach one of three levels, each allowing what is before it ("playing locally only -> playing online too -> saving it locally"), the default the deepest; "We should keep the play even if the song isn't kept", with where it came from. The plugins' rows are Advanced.

123. **Two levels of the interface, Basic by default** (2026-11-25 and 2026-11-26; `docs/plans/ui-levels.md`, "The request", sections 8, 9 and 12). Basic avoids the genre's jargon and technical detail, Advanced is for people who know the genre and other games; "lean into erring more towards marking a simple option as advanced than marking a complex option as basic"; one switch, "Show advanced settings" (the maintainer asked for "Enable advanced options: On / Off"), Off by default; Basic hides rows, never their effect; a message may have a second wording at Advanced (`locales/README.md`, "Two wordings"); and a hidden screen for experimental switches ("about:config"-like; reached by an address or a flag and found again once used, as the plan recommended). "Limit jumps" stays Basic (2026-11-27).

124. **Options becomes Settings: a home, seven sections of cards, choices shown side by side, a room's rules among them** (2026-12-01; `docs/plans/ui-levels.md`, sections 21 to 25, the redesign the maintainer approved). The screen is "Settings" wherever a person sees it ("Options" stays for one play's options on the start prompt; the code keeps `options`); a home of seven sections, Gameplay, Look, Sound, Controls, Songs, Battle and General, each in named groups, a row shown in a second place where people look for it, a find field over every row; Ctrl+Comma and the Mac's Settings… open it; a section's settings are cards in bands with a picture of their choice, opening a chooser, a dial or two drawn sides; a room's rules and host settings are Settings' This room and Battle → When you host, in place of the Rules pop-up and Host options. Changes held as a match starts stay held and move to where they can land (round RHC, 2026-12-10, undoing the rule of 2026-12-08).

125. **The modes are Freeplay and Battle; "Arcade" is reserved** (2026-12-01; `docs/plans/ui-levels.md`, "Round ST1b"). "Battle" (バトル) for what the screens called Multiplayer, "Freeplay" (フリープレイ) for Singleplayer, on the start menu, the Battle home and Settings' section; code ids, routes and flags unchanged. The Battle home lists Quickplay, Public rooms (Coming soon), New room, Join room and CPU practice (2026-12-05, the commit that renamed them).

126. **The dusk sky is the game's own background** (2026-12-05; `docs/plans/ui-levels.md`, "The dusk sky, the game's own background"). Of Settings' mock background: "I actually like this background more than the other generic backgrounds we use. Maybe we should use it in other places as well", in the three places offered and "nowhere else": Settings' pictures and Preview, plays on the plain ground, and songs with no picture. Drawn by the game at the frame's size as one more generated look, the default of Generated background; Off, the plain ground, went, a stored Off and the old default read as the sky. Amends phase 8's generated backgrounds (`docs/plans/phase-8-gaps.md`), whose decision and documentation are still its step 6.

127. **The desktop app opens under a loader, answering at once** (2026-12-03 and 2026-12-04; `docs/plans/desktop.md`, "The app's opening (round DS-A)"). "respond at once and show that work goes on, rather than make every step cheaper": nothing sits between the launch and the loader's first frame, the window is made hidden and shown with its first frame, the start menu's title and rain stand in place under the loader, the window as it was left (fullscreen included) is put back under it; and the maintainer "would rather wait up to about 5 s more under the loader than meet the first screens readying after it", so the first screens' costs (the settings' skin, a play's view) are readied there, each bounded.

128. **The results' buttons say what happens next** (2026-12-10; `docs/plans/theme.md`, round RB). A play's results: Again (a new play of the same chart, kept as its own, not a second try) then Next, focused first; a kept play's Watch replay then Back; a replay's Watch again then Back; a summary's Back; a stage's Back to room. "Retry" stays the name of R during a play.

129. **A play's quit button and volume sit in the top-left corner; opponents' miniatures line up** (2026-12-05; the progress note, "Round PC"). "The X and volume controls mid-stage should move to the top-left corner", for a room's stage and, in a commit of its own, every play (a control that changed corners between a solo play and a stage "would be found by nobody"); "the miniatures to the right and to the left of the main field don't line up … we should make them so they do line up": both sides' rows level row for row (`lined-up-v1`).

130. **Settings' pictures are drawn ahead on any screen at rest, never in gameplay** (2026-12-10; `docs/plans/ui-levels.md`, section 45, rounds PA2 and PA3). "both shells should start drawing Settings' pictures ahead on the start menu (and on song select and battle screens too, it doesn't have to be screen specific, at most avoid doing it during gameplay": one rule, a screen waiting on the player and at rest for a second; shut for gameplay, which lets go of the skin it readied; that skin let go too once the list is drawn; Settings' first visit after a play about 0.45 s later, accepted; desktop with the bundled skins alone, the web with the player's chosen one too.

131. **What a log record may name: a device's model and settings, never an imported thing's name** (2026-12-08, 2026-12-09 and 2026-12-10; `docs/plans/logging.md`, "What a record carries" and round LG3). Revising decision 119's first rule: a record may carry a device's product name, kind, vendor and product numbers and settings, never what is unique to one unit; a device named after a person is accepted, and the experimental settings say the log names your devices. The name a person gave a skin or an announcer they imported is never in a record ("imported"), nor a folder in `plugins/` that is no plugin.

132. **A player's run prints nothing; what happened is a record** (2026-12-11; `docs/plans/logging.md`, "A quiet terminal for a player's run (round QL)"). Moments of a run (a preview decoded, a line spoken, a play's judgments, a battle's attacks) are `debug` records in their area, printed by no run and asked for with `DDI_LOG`; the snapshot a run ended in stays a print, byte for byte, only for the runs that measure or test (`--seconds` and the like). A player's own run prints none of it.

## 7. Risks

- Safari: codec gaps (Ogg only from 18.4 and shaky), `getOutputTimestamp` regressions, context interruptions, 44.1 kHz contexts. Mitigation: sanity checks, the wasm fallback (Symphonia for Ogg Vorbis, `rusty-opus` in a worker for Ogg Opus, decision 9).
- MP3 decoder delay mismatch vs StepMania-synced packs (25–51 ms). Settled by decision 46: MP3s are lined up with StepMania 5.1's decode on every browser; a song whose first 40 s are silent keeps the browser's decode.
- Gamepad polling competes with rendering on the main thread. Mitigation: one JS call per poll, a loop that sleeps between polls and runs only during play with a pad connected, an option to poll per frame, FPS and polls per second in the debug overlay. Touch targets are small on phones (the field's arrow size is capped in device pixels, so middle lanes are about 50 CSS px wide in portrait).
- Safari does not treat gamepad presses as a user gesture (WebKit bug 217675), so a song started with a controller's Start button cannot start audio there; the prompt then asks for a tap or key.
- Firefox timestamp precision and `resistFingerprinting`. Mitigation: detect quantised timestamps and warn.
- Ecosystem churn (wgpu majors every few months, winit 0.31 beta, Trunk 0.22 rc). Mitigation: pin, upgrade deliberately, keep wgpu behind `render`.
- DDR's exact modern windows and gauge numbers are not public; presets are approximations and should say so in the UI.
- Safari: `decodeAudioData` accepting Ogg Vorbis and returning silence; covered by the silence check, but a decode that returns noise instead would not be caught. Previews decode the whole song (~0.5 s before sound).
- Imported packs: text in Korean and Chinese legacy encodings is read by a heuristic (`docs/plans/format-gaps.md`; a short title may be misread, the charts parse either way); wasm memory grows by a song's raw PCM size after a fallback decode and never shrinks; browsers may evict the library unless `persist()` is granted (Safari's 7-day rule for origins without interaction).

- Background videos: the module is 2.4 MB gzipped, downloaded on the first song with a movie that is not an H.264 AVI (a slow connection shows its progress on the start prompt, and the movie starts late rather than the song). Movies in a codec FFmpeg only decodes through hardware or external libraries (AV1) cannot play. WebCodecs differs per browser: Firefox and Safari give frames out in timestamp order and Chrome in bitstream order (frames are identified by their chunk, so both work), Firefox on macOS gives RGB frames in its own colors, and a decoder that stalls or errors moves the movie to the module. Firefox and Safari are checked by hand (`#/video-check?decoder=both`).

- Noteskins: a skin's Lua state carries over to a retry (its actors start over). Skin images are kept in IndexedDB like copied songs (a skin of thousands of large images costs that space); the library's database went to version 2 for them.

- A browser that refuses an sRGB view of the canvas falls back to drawing without one (colors stay right; edges blend as before). The headless runs read `srgb_view` from the debug state; Firefox and Safari are only checked by hand.

## 8. Bundled songs: licensing and attribution

The demo songs are committed to the public repo and served with the MVP. The repo stays MIT for code, every asset carries exact SPDX metadata, and the in-game credits are generated from that metadata so they can never drift from the files. Conventions follow `../detonito`.

**Selection rule.** Only songs where music, charts *and* graphics are each covered by an explicit per-song licence file upstream, and all three are CC-BY (any version). CC-BY-SA is acceptable as a second tier (a bundle is a collection, so the MIT code is unaffected), but the first three should be pure CC-BY. Nothing NC, ND, undeclared, or granted only on a web page rather than in the distributed files (this excludes Sockpuppet for now; its CC BY-SA grant exists only on itch.io).

Candidates meeting the rule, from `docs/research/cc-songs.md` (all OutFox Serenity, `.ssc`, Opus audio):

| Song | Music | Charts | Graphics | dance-single |
|---|---|---|---|---|
| Some Things Must (OutFox Edit) — Sevish | CC-BY 4.0 | CC-BY (per `#CREDIT`) | CC-BY 3.0 | 2/9/10/13/16 |
| Into My Dream — Lagoona (Andreas Viklund) | CC-BY 4.0 | CC-BY | CC-BY 4.0 | 1/2/3/8/12/15 |
| Sweeteners — Jack5 | CC-BY 3.0 | CC-BY | CC-BY 4.0 | 3/10/13 |
| Beatucada — Kurio Prokos (second tier) | CC-BY-SA 4.0 | CC-BY | CC-BY 4.0 | 1/3/7/11/11 |

Re-verify each song's upstream `credits.txt`/`license.txt` at the pinned commit before committing it; the research scan is a snapshot.

**Repository layout.**

```
LICENSES/                 MIT.txt, CC-BY-3.0.txt, CC-BY-4.0.txt (+ CC-BY-SA-4.0.txt if Beatucada)
REUSE.toml                "**" → MIT, すごいジャン; then one block per song path with the real authors
assets/songs/<slug>/
  <song>.ssc              unmodified upstream chart
  <song>.opus             unmodified upstream audio (see transcoding note)
  <song>-bn.png, -bg.png  graphics, only when their licence is CC-BY
  credits.txt             upstream credits/licence file, verbatim
  PROVENANCE.toml         upstream repo URL + commit hash, retrieval date, files excluded (e.g. .mp4 BGA),
                          modifications (none, or exact transcode command), SPDX ids per file
credits/CREDITS.md        generated; checked in; CI fails if stale (beside THIRD_PARTY.toml, THIRD_PARTY_RUST.md)
```

`REUSE.toml` per-song blocks list `SPDX-FileCopyrightText` for the musician, every chart author from the `#CREDIT` tags, and the graphic authors, with `SPDX-License-Identifier` matching the file (separate blocks for audio, charts and graphics when the versions differ, e.g. `CC-BY-3.0` audio next to `CC-BY-4.0` art).

**Generated credits.** `xtask gen-credits` reads every `PROVENANCE.toml` (songs, noteskins, announcers, fonts, the title's font), the fonts' own copyright notices, `video/FFMPEG.toml`, `credits/THIRD_PARTY.toml` and the Rust crates' licences (not `REUSE.toml`, which only the REUSE lint reads) and writes `credits/CREDITS.md` and `credits/THIRD_PARTY_RUST.md` plus a JSON file a build (`target/credits/credits.json`, served beside the web app; `credits-desktop.json`, beside the desktop's assets) that the app reads. The app shows a Credits screen (title, creator, source URL, licence with link, chart authors, modifications) and links it from the start menu, satisfying CC-BY §3(a) in the published game, not only in the repo. `xtask gen-credits --check` runs in CI like the landing page's build check.

**CI.** A `reuse lint` job (`fsfe/reuse-action` in CI; locally `just reuse-lint`, which runs it through `uvx` with its encoding extra) and the credits check gate every push. Rust sources carry SPDX headers only if `reuse lint` requires them for the chosen layout; the `**` annotation covers them otherwise.

**Modifications.** Ship upstream bytes unmodified when the browser can decode them. Serenity audio is Opus-in-Ogg; Chrome, Firefox and Edge decode it, Safari only from 18.4 and unreliably. If Safari testing fails, add a transcoded copy (CC-BY permits it) and record the exact command in `PROVENANCE.toml` and the credits line, rather than replacing the original. Dropping large `.mp4` BGAs is an exclusion, not a modification, and is noted the same way.

**README and LICENSE.** The repo `LICENSE` is MIT and states that `assets/**` are under their own licences as recorded in `REUSE.toml` and `CREDITS.md`.

**Code from other projects.** Code or data copied into the game keeps its upstream form where possible (StepMania 5.1's two noteskin `metrics.ini` files byte for byte under `crates/noteskin/src/builtin/stepmania/`, StepMania 3.9's two under `crates/noteskin/src/builtin/stepmania39/`; danoniplus's key tables converted by a script), is annotated in `REUSE.toml` (StepMania's MIT-style licence as `LicenseRef-StepMania`, whose terms ask for the notice in all copies and in supporting documentation) and listed in `THIRD_PARTY.toml`, from which `CREDITS.md` and the Credits screen show each project's notice. Nothing is copied from ITGmania, GPLv3 since 2024-09-20; StepMania 5.1 holds the same older files under its own licence.
