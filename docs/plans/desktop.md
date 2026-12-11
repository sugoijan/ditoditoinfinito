# Implementation plan: desktop parity (2026-10-16)

Step 7 of `docs/plans/ui-core.md`, joined with the rest of phase 9
(`docs/PLAN.md`, section 5): the desktop shell grows from a window running
the theme's screens on sample data into the game. Audio with a clock the
timing model can trust, keyboards and controllers with timestamps, play
with the same engine, renderer, noteskins and results as the web, and the
library read from folders on disk. Research: `docs/research/tech-stack.md`
sections 1, 2, 4 and 5 (clocks, input, native audio and input),
`docs/research/video-backgrounds.md` (the decoder), and the crates checked
on crates.io on 2026-10-16 (versions below).

## Where it stands (2026-10-21)

`cargo run` opens the silent Start menu on desktop; Singleplayer opens
song select on the bundled songs and
the song folders on disk (simfiles and Dancing☆Onigiri works, folders
and zips read in place), options with the bindings, the UI core's start
prompt, plays through the session the web runs (keyboard and
controllers, noteskins with their Lua, backgrounds, movies, a work's
layers and lyrics), the theme's results, the play history, calibration
with per-device offsets, and the device notices. Each step's results are
under it in section 7:

| Step | State |
|---|---|
| 7.0 Measure | the clock, Opus and the video module measured; the loopback, key timing and the controller wait for the maintainer |
| 7.1 One session | done: `session/`, the import's core in `library/` |
| 7.2 Audio | done: cpal with our mixer, CoreAudio's latency, every format, MP3 as StepMania |
| 7.3 Library | done: folders, StepMania roots and zips in place, the cache |
| 7.4 Input | done: keys with the OS's stamps on macOS, gilrs, the bind flow |
| 7.5 Play | done, and its review's fixes |
| 7.5b Works | done: Dancing☆Onigiri works, layers, lyrics |
| 7.6 Calibration | done, and its review's fixes |
| 7.7 Video | done: FFmpeg in a sandboxed helper process (decision 54, since 2026-10-20; the module under wasmtime before) and macOS checked H.264/HEVC/VP9 with opt-in Metal planes; Windows MF/D3D11 experimental opt-in, runtime validation pending |
| 7.8 Windows and Linux | CI on all three; Windows checked from the Mac; the gilrs change waits |
| 7.9 Docs | done |

**Left to do:**

- Frame pacing: late with two frames in flight is the default when a
  macOS display link is available, block with one elsewhere. The link
  held 120 Hz in the maintainer's follow-up run, with no inferred
  misses in late·2 and 4.20 ms mean frame start to estimated shown.
  The report now distinguishes target gaps from observed repeats.
  Fullscreen measured 2026-10-22 ("Frame pacing"): late pacing missed
  there (late·2 44 acquire misses in 21 s, none windowed). Since then a
  wait for a drawable is no miss, and late pacing that keeps missing with
  its margin at its cap blocks (as many in flight) until the window's
  size or fullscreen state changes; simulated, the fullscreen run is
  to repeat (item 9).
- OS video: checked 8-bit H.264, HEVC and VP9 subsets now use hardware
  VideoToolbox, with copied planes, exact seeks and the software decoder
  as fallback. MP4/Matroska/WebM packets come from the sandboxed helper's
  bounded demuxer (`video/packets.rs`);
  streaming HEVC tracks POC and short-term DPB references, VP9 accepts
  single visible pictures. Windows Media Foundation/D3D11 is implemented as
  an experimental opt-in, with a deferred-host check runner; Windows Auto
  remains the software decoder until runtime validation. See `native-video.md` section 7.
  macOS `video-metal` plus `DDI_VIDEO_PLANES=metal` opts into shared NV12
  planes; copied planes remain the default. Rendered fidelity, real
  offscreen play and bounded GPU-lifetime/fallback tests pass locally;
  other Macs, physical GPU loss and manual play remain to be checked.
  `native-video.md` sections 4f/7 record the gates and validation (decision 50).
- Packaging and signing: done in their own plan (`packaging.md`):
  `tools/package/package.py` makes the relocatable folder (the app, its
  assets, the video helper with its LGPL payload, the licences, the credits
  and the importer, on by default since 2026-10-21) and the archives, an ad hoc signed `.app` (zip and `.dmg`), a
  Linux tarball with a desktop entry, a Windows zip; tags `v*` build them
  in CI (`release.yml`) for a draft release; the window's icon (Linux,
  Windows), the Wayland app id, the Windows executable's icon and
  version, and a flagged run's output in the console it was started from.
  Left there: notarization, Intel Macs, Windows' video helper, and those
  Windows parts checked on Windows.
- Windows: the gilrs change (8 ms polling, stamps from the reading) needs
  the maintainer's account and a Windows machine; a run on Windows
  hardware; the helper's FFmpeg built on Windows (`DDI_VIDEO_NATIVE=1`,
  untested).

**The maintainer's checks** (what no agent or CI can do here):

1. **The microphone loopback** (7.0, item 2): a click played and
   recorded on the built-in speakers, wired headphones and Bluetooth;
   the true output latency against what the clock reports.
2. **Key timing** (7.0, item 3): the monitor's stamps against receipt at
   60 and 120 Hz (a `--seconds` run prints the pairing at its end).
3. **The controller** (7.0, item 4; 7.4): song select, options and play
   by a real controller, binding it.
4. **Windowed play** (7.5): whole plays by keyboard and controller in
   the window, against Firefox on the same Mac (the calibrated offsets
   should agree within a few milliseconds once the latencies are
   subtracted); a song folder of one's own and its bests.
5. **Calibration by hand** (7.6): on speakers and on Bluetooth
   headphones, kept per device; the new-device notices.
6. **Video on desktop** (7.7): a pack's movies in play, by eye.
7. **IME** on song select's search (macOS).
8. **Linux and Windows hardware:** the window, sound, IME and a
   controller on a real Linux desktop (a UTM VM will do) and on Windows.
9. **Frame pacing** (section 3, "Frame pacing"): `DDI_HOME=<scratch>
   cargo run --profile desktop -- --play beatucada --chart 0 --auto
   --start --pacing-report --volume 0.005`, the window left alone in
   front until the results, windowed at 120 Hz (ProMotion), then in
   fullscreen; the printed report's four columns (block·1, block·2,
   late·1, late·2, four seconds each in turn): "display link:
   CADisplayLink" in the title, refresh times 100 % link, the link's
   period 8.333 ms with a small spread, present cadence, inferred target
   gaps and collisions, acquire misses, and frame start → estimated shown.
   These are model estimates, not measured presentation latency or repeats.
   The follow-up run below supports late·2 windowed; in fullscreen
   (2026-10-22) late pacing missed, and now falls back where it keeps
   missing. In fullscreen also `--pacing late --in-flight 2
   --pacing-report` (late·2 alone, as a play runs by default), once
   entering fullscreen before Start and once clicking it mid-play. What
   to look for: "Fullscreen in the model" and "The late·2-alone run" in
   section 3.

## Goals

- **`cargo run` plays songs from local folders** with the same screens
  (song select, options, calibration, play, results, credits), the same
  timing model and the same results as the web, and keeps the play
  history.
- **One game, two shells.** What a play does (the session, calibration,
  song select's data, the import's song building) is shared code, not a
  desktop copy of the web's. The shells keep only what is the platform's:
  audio output, input, windows, files, storage.
- **The timing model of `AGENTS.md`, unchanged.** The audio clock is
  authoritative; inputs carry host timestamps taken as close to the
  hardware as the platform allows and are judged against heard time
  (stream time minus output latency minus the user's audio offset); the
  visual offset moves only what is drawn; offsets are kept per device
  profile, now from real device names.
- **macOS first, Windows and Linux built and tested in CI.** The
  maintainer has a Mac and a standard controller; Linux is checked in
  local containers; Windows only in CI.
- **Measured before built on.** The audio clock, keyboard stamps and the
  controller thread are measured on macOS before play depends on them
  (step 7.0).

Not goals for now: packaging and signing (an `.app`, an installer, a
Flatpak), automatic updates, ASIO or JACK, dance-pad lights, keysounds,
multiplayer, mobile.

## Where it started

(Before step 7; kept for the record.)

- **`desktop/`** (`ddi-desktop`, run by `app/` natively): a winit 0.30
  window, the painter over a plain-format surface (`crates/desktop/src/gpu.rs`),
  cosmic-text with the bundled faces and system fonts, keys as the DOM
  names them (`keys.rs`), typing with winit's IME in own mode
  (`shell.rs`), rfd, arboard, links through the OS (`os.rs`), banners
  decoded off the draw path (`images.rs`, PNG and JPEG), settings in
  `storage.json` (`store.rs`), the play history's file store
  (`plays.rs`, nothing records yet). The screens run on sample data
  (`ddi_ui::screens::sample`). `UiRequest::StartAudio`, `Navigate` and
  `FieldPreview` are ignored.
- **`platform/`:** `ClockSample`, `HostTime`, `RawInput`, `DeviceId`,
  `AudioBackend` (implemented only by `crates/web/src/web/audio.rs`),
  `InputSource`, `HostClock`, `DeviceFingerprint`/`DeviceProfile`,
  `gamepad::PadTracker` (edges from snapshots, axis hysteresis, hats,
  timestamps), `storage`, `history::PlayStore`, `video` (`VideoDecoder`,
  `VideoBackend`, `MovieTrack`, `VideoGuard`), and `decode` (Ogg Vorbis
  through Symphonia, the web's fallback). The doc still names a
  `SongStore` trait that does not exist.
- **What the web does that desktop must match**, and where it lives:
  - the play session (`crates/web/src/play.rs`: the `Player`, input sources,
    bindings, cancel gesture, autoplay, fail fade, `startFrame`/`endFrame`
    fades, the facts a play is recorded with), calibration
    (`crates/web/src/calibration.rs`), the frame loop (`crates/web/src/game_loop.rs`:
    refresh estimate, backgrounds, the video guard), movies
    (`crates/web/src/movies.rs`), Dancing☆Onigiri layers (`crates/web/src/stage.rs`),
    lyrics (still DOM);
  - the library (`crates/web/src/songs.rs`, `crates/web/src/import/mod.rs`,
    `crates/web/src/noteskins.rs`), song select's data (`crates/web/src/select_data.rs`),
    previews (`crates/web/src/select_preview.rs`, `crates/web/src/preview.rs`);
  - device profiles (`crates/web/src/web/devices.rs`, `display.rs`, the device
    watcher), the history (`crates/web/src/history.rs`).
  Most of the session and calibration code is platform-free already: it
  names `WebAudio`, `WebKeyboard`, `Gamepads`, `TouchLanes` and a few
  web-sys types, and little else.
- **The UI core's remaining web steps** matter here: options with the
  bindings and bind flow (6.3) and calibration's menu, credits and the
  play screen's DOM parts (6.4: the start prompt, the quit button,
  lyrics). Desktop play needs 6.4's prompt in the scene; until then
  desktop draws none and starts at once.

## Decisions (proposed, then settled step by step in section 7)

- **D1. One play session for both shells.** The session, calibration,
  song select's data and the import's song building move out of `web/`
  into platform-free code (step 7.1), behind `ddi_platform` traits. A
  desktop copy of `play.rs` would drift within weeks; the move is checked
  by the web's existing headless runs, which must not change.
- **D2. Audio: our own small mixer on cpal, not web-audio-api.** The
  web's clock rests on `getOutputTimestamp()`: a pair of "this sample
  leaves the device at this host time". cpal hands exactly that to every
  callback (`OutputStreamTimestamp { callback, playback }`, on CoreAudio
  from `mHostTime`, on WASAPI from QPC), so a backend that counts the
  frames it wrote can publish the same pair. web-audio-api 1.7 hides it:
  its `current_time()` moves in render blocks on another thread and
  `output_latency()` is `playback − callback` with no host time beside it
  (`src/io/cpal.rs`), so the clock would be sampled back to back, with
  a buffer's worth of jitter. What a play needs of Web Audio is small:
  buffers started at a frame, gains with linear ramps, a master gain, a
  stop. Step 7.0 measures both before this is final.
- **D3. Decode everything natively, Opus included.** Symphonia (already
  a dependency) for MP3, Ogg Vorbis, FLAC and WAV; a pure-Rust Opus
  decoder for the bundled songs, all Opus; resampled once to the device's
  rate at decode, as `decodeAudioData` does. MP3s decode the way
  StepMania 5.1 does (see D9).
- **D4. Keys stamped on receipt, and with the OS's own time where there
  is one.** winit 0.30 and 0.31-beta give key events no time. On macOS
  an `NSEvent` local monitor reads each key's `timestamp` (seconds since
  boot, the clock Rust's `Instant` uses there), so a busy main thread
  costs nothing. Elsewhere the event is stamped when winit hands it over,
  and the main thread is kept from blocking on presentation (D6). SDL3
  stays the fallback named in `PLAN.md` if step 7.0 or players show
  frame-quantised stamps on Windows or Linux.
- **D5. Controllers through gilrs on a thread of their own, into the
  existing `PadTracker`.** The thread blocks in `next_event_blocking`,
  stamps each event, builds the pad's snapshot and runs the same tracker
  the web runs, so axes, hats, hysteresis and bindings behave the same.
  Standard pads (gilrs's SDL mappings) get the W3C standard button
  numbers, so the standard defaults apply unchanged; other pads (dance
  pads, adapters) number their raw controls and are bound with the bind
  flow, as decision 11 has it.
- **D6. Present without blocking input.** Mailbox where the surface has
  it (Vulkan, DX12: no tearing, no wait), Fifo elsewhere (Metal), with
  `desired_maximum_frame_latency = 1` during play and frames paced by
  `ControlFlow::WaitUntil`, so events are read while the loop waits
  rather than while it is stuck in `get_current_texture`. One surface,
  plain format with an sRGB view (the web's WebGPU arrangement): the
  painter draws in encoded values (P11) and the play field's `Renderer`
  in linear light with `SkinBlending::PlainView`, inside the painter's
  `External` slot.
- **D7. The library is folders on disk, read in place.** Songs folders
  chosen in Options (StepMania's `Songs/<pack>/<song>/` or a single
  pack), zips in them or picked read in place by the sans-IO zip reader,
  nothing copied; a manifest cache makes the start instant. "Import" on
  desktop adds a folder or a zip to the list.
- **D8. Video through the same module the web runs**, under wasmtime on
  a decoder thread, last (step 7.7). One decoder, the same frame times
  and seeks as the web, the LGPL part still a separate replaceable file,
  and no FFmpeg development libraries at build time. FFmpeg linked
  dynamically through `ffmpeg-next` stays a later option for speed.
  *Superseded 2026-10-20 (decision 54, `native-video.md` section 10):
  the same shims and FFmpeg release, native and sandboxed in a helper
  process; wasmtime left the build. 7.7 below describes the module
  host as it was; the helper client keeps its messages and guarantees.*
- **D9. Fidelity details follow StepMania 5.1** (the maintainer's rule):
  MP3 decoder delay and the Xing/LAME frame as its `RageSoundReader_MP3`
  handles them, read before 7.2 and cited in the code; the songs folder
  layout, pack banners and shared movie folders as `SongManager` finds
  them (decisions 19 and 30 already do).
- **D10. Data folders by platform convention**, through `dirs` 7.0:
  settings in the config folder (as now), the play history and the song
  folders list in the data folder, the manifest cache in the cache
  folder. On macOS and Windows config and data are one folder; on Linux
  `plays/` moves from `~/.config/ditoditoinfinito/` to
  `~/.local/share/ditoditoinfinito/` before anything records there.
- **D11. A desktop build profile.** The workspace's `release` profile is
  tuned for wasm (`opt-level = "z"`, `panic = "abort"`). Desktop gets
  `[profile.desktop]` (inherits release, `opt-level = 3`,
  `panic = "unwind"`): decoders run on untrusted files, and the image
  loader's `catch_unwind` (`crates/desktop/src/images.rs`) only works with
  unwinding.

## 1. Audio

### Candidates (crates.io, 2026-10-16)

| Crate | Version | Licence | Clock and latency | Platforms | Verdict |
|---|---|---|---|---|---|
| cpal | 0.18.2 (2026-08-16) | Apache-2.0 | per callback: `callback` and `playback` `StreamInstant`s (CoreAudio `mach_absolute_time`, WASAPI QPC, ALSA htstamp, PipeWire `pw_stream_get_time_n`, PulseAudio `Instant`); buffer size chosen with `BufferSize::Fixed` within the device's range | macOS, Windows (WASAPI; ASIO optional), Linux (ALSA always; PipeWire, PulseAudio optional) | **the base** (D2) |
| web-audio-api | 1.7.0 (2026-08-08) | MIT | `current_time()` per render block, `output_latency()` = playback − callback, no host time paired; `set_sink_id`, `onsinkchange`; decodes through Symphonia (no Opus) | on cpal (cubeb optional) | the fallback if 7.0 shows our mixer buys nothing |
| kira | 0.12.5 (2026-09-26) | MIT OR Apache-2.0 | clocks and sound positions are the mixer's, no output latency or host time | on cpal | no: hides the hardware clock |
| rodio | 0.23.0 (2026-10-11) | MIT OR Apache-2.0 | playback position only | on cpal | no |
| firewheel | 0.14.0 (2026-09-05) | MIT OR Apache-2.0 | a graph with its own clock; latency and timestamps undocumented (docs.rs: 0 % documented) | on cpal | no: an API still moving monthly |
| cubeb | 0.38.0 (2026-08-18) | ISC | Firefox's library: position and latency | C++ built with CMake | no: a C++ build for what cpal gives |
| sdl3 (audio) | 0.20.0 (2026-09-07) | MIT (SDL zlib) | no output latency | C build | no (kept for input, D4) |
| oddio, tinyaudio | 0.7.4 (2023), 2.0.0 | | stale / raw callback only | | no |

All are permissive; none is copyleft. On Linux, cpal always links ALSA
(`alsa` 0.11 → `alsa-sys`, found with pkg-config): `libasound2-dev` at
build time, `libasound.so.2` (LGPL-2.1-or-later, a system library,
linked dynamically) at run time. See the risks.

### The backend: `crates/desktop/src/audio/`

- **Stream.** The default output device, `f32`, the device's own rate
  (no resampling in the callback), stereo (mono and more channels mixed
  down or up), `BufferSize::Fixed` near 5 ms (256 frames at 48 kHz)
  within `SupportedBufferSize`, else the default. A setting (automatic,
  small, medium, large) for devices that crackle.
- **Mixer** (`mixer.rs`, the callback): voices of decoded PCM
  (`Arc<[f32]>`, never copied), each started at a frame of the output
  timeline, with its own gain and a list of linear ramps scheduled on
  frames; a master gain with the same ramps and a 15 ms smoother for set
  volume (the web's `set_target_at_time(…, 0.015)`). Commands arrive
  through an `rtrb` 0.4 ring (MIT OR Apache-2.0, real-time safe); the
  callback never locks or allocates. Finished voices go back through a
  second ring to be dropped off the audio thread.
- **Clock.** Each callback publishes, through a sequence lock of atomics,
  the frame its buffer starts at and the host time that frame is heard:
  `playback` converted to host time. The conversion offset is the
  smallest `Instant::now() − callback` over the last second, so it holds
  whichever clock the host's `StreamInstant` uses. `now()` returns the
  web's `ClockSample` exactly: `context_time` the `currentTime`
  equivalent (heard position plus latency), `host_time` now,
  `output_latency` = `playback − callback`. The engine's `SongClock`
  then works unchanged (its drift filter absorbs the device clock's ppm
  error against the host's).
- **Host time.** One epoch for the process (`crates/desktop/src/clock.rs`, an
  `Instant` taken at start): audio, winit, the pad thread and the history
  all stamp against it.
- **Device changes.** cpal's error callback (device gone) and a check of
  the default device every second in menus reopen the stream on the new
  default; the clock re-anchors (`SongClock`'s re-anchor after 8
  agreeing samples), and a play in progress is flagged on the results,
  as the web's device watcher does.
- **Fingerprint.** `audio:<host>:<device name>:<rate>:<latency bucket>`
  (latency in 5 ms buckets, as the web), labelled with the device's name,
  replacing the web's guess from latencies (`DeviceFingerprint`'s doc
  already asks native shells for the real id). Offsets are per profile as
  on the web; desktop profiles are their own.

### `ddi_platform::AudioBackend` grows

The trait gains what the session uses `WebAudio` for directly today, so
the session can be generic (D1): `sample_rate`, `set_master_volume`,
`master_ramp(to, at, seconds)` (the fail fade, `startFrame` fade-in,
`endFrame` stop), `stop_all`, `running`, `buffer_from_pcm` (calibration's
click track), `fingerprint`. Decoding stays outside the trait: it is async
on the web and on a worker thread on desktop, and the session is handed
buffers. `crates/web/src/web/audio.rs` implements the additions with the calls
it already makes.

### Decoding: `crates/platform/src/decode.rs`

- A new feature `decode-all` (desktop) beside `decode` (the web's Ogg
  Vorbis fallback, unchanged in size): Symphonia 0.6.1 (MPL-2.0,
  file-level copyleft, linked unmodified: fine for MIT, as now) with
  `mp3`, `ogg`, `vorbis`, `flac`, `wav`, `pcm`; and Opus.
- **Opus.** Pure-Rust decoders now exist: `opus-decoder` 0.1.1 (MIT OR
  Apache-2.0, "RFC 8251 conformant, no unsafe, no FFI"), `rusty-opus`
  1.0.1 and `opus-rs` 0.1.37 (both BSD-3-Clause). Chosen after 7.0's
  measurement: `rusty-opus`, fed packets by Symphonia's Ogg reader, with the
  `OpusHead` pre-skip and output gain applied; checked against libopus
  (the `ffmpeg` command's decode) on the four bundled songs within
  rounding (it clamps to ±1 where libopus's peaks reach 1.076: 7.2 takes
  its output before the clamp if the crate allows, or keeps the
  difference in mind for loud masters). Fallback: libopus through `opus` 0.4.0
  (MIT/Apache-2.0 bindings, libopus BSD-3-Clause, a C build). If it
  holds, the web could use it too (decision 9's "no pure-Rust Opus
  decoder" is no longer true); a separate question.
- **Resampling** to the device rate with `rubato` 5.0.1 (MIT OR
  Apache-2.0), once, on the decoder thread.
- **MP3** as StepMania 5.1 decodes it (D9): read `RageSoundReader_MP3.cpp`
  for the Xing/LAME frame and encoder delay, set Symphonia's gapless
  option to match, and measure the shift against Chrome's decode on local
  MP3s with and without an Info tag; the per-song offset stays the
  remedy for packs synced elsewhere.
- **Memory.** A whole song decoded is about 64 MB (3 minutes, stereo,
  f32); one song at a time plus the preview.

### Previews, volume, sounds

- **Previews** (`SelectCall::Selected`): the decoder thread seeks to
  `#SAMPLESTART` and decodes only `#SAMPLELENGTH` plus the fades (the web
  decodes the whole song, a known gap), then the mixer loops it with the
  web's 0.5 s fades; the beat pulse (`BeatFn`) reads the preview's heard
  position from the clock. No gesture rule on desktop: the preview starts
  as soon as it is decoded.
- **Volume:** `Settings::volume` on the master gain; the options' volume
  sample plays through the same path.
- **Developer screen's sound** (`UiRequest::StartAudio`): a short tone
  from `buffer_from_pcm`.

### Calibration

Unchanged in method (the generated 120 BPM chart with a click baked into
its audio, batches of 8, convergence at |mean| ≤ 2σ/√n, the ±250 ms
range, arrows only / sound only / combined): `crates/web/src/calibration.rs`
moves into the shared session (step 7.1) and runs on the desktop backend.
The calibration autoplayer keeps following the physical cue (`AGENTS.md`).
A desktop device profile with no offsets prompts to calibrate at song
start, as on the web.

## 2. Input

### Keyboard

- **What winit gives:** `KeyEvent` without a time in 0.30.13 and in
  0.31.0-beta.3 (checked on docs.rs). The shell stamps with the process
  clock when the event reaches `window_event`; the delay is however long
  the main thread was busy.
- **macOS:** `NSEvent::addLocalMonitorForEventsMatchingMask:handler:`
  (`objc2` 0.6.5, MIT; `objc2-app-kit` 0.3.2, Zlib OR Apache-2.0 OR MIT)
  queues each key down and up with its `timestamp` and key code; the
  shell pairs winit's next `KeyboardInput` with it by physical key and
  uses that time. Seconds since boot are `mach_absolute_time`, the clock
  of Rust's `Instant` on macOS, so the conversion is exact.
- **Windows:** `GetMessageTime` has tick resolution (about 15.6 ms):
  not used. Stamped on receipt; the main thread does not block on
  presentation (D6). If that proves not enough, a Raw Input thread
  (`RIDEV_INPUTSINK` on a message-only window, `windows` 0.62, MIT OR
  Apache-2.0) receives keys whatever the main thread does.
- **Linux:** X11 and Wayland events carry millisecond server times that
  winit does not expose; stamped on receipt (D6). A playable 1 ms is
  what Firefox gives on the web.
- **Kept from the web:** physical codes for bindings (`keys::code`),
  repeats dropped, a pressed set against doubled reports, everything
  released on `Focused(false)`. The play's sources become `InputSource`s
  as on the web: `DesktopKeyboard` fed by the shell.

### Controllers

- **gilrs 0.11.2** (Apache-2.0/MIT), its own thread (`crates/desktop/src/pads.rs`),
  `GilrsBuilder` with the default filters off (no deadzone or jitter
  filter: `PadTracker` does hysteresis), `next_event_blocking` with a
  short timeout. Each event becomes a `PadSnapshot` of that pad (slot,
  id, standard, timestamp, buttons, axes) for the pad's `PadTracker`;
  edges go to the main thread over a channel, which wakes the loop with
  an `EventLoopProxy` (P13).
- **Timestamps.** gilrs stamps a `SystemTime`: on Linux the kernel's
  evdev event time; on macOS the moment its IOKit callback runs on its
  own run-loop thread; on Windows the moment its Windows.Gaming.Input
  thread polls, every 8 ms (`EVENT_THREAD_SLEEP_TIME`; read in
  `gilrs-core`'s main branch on 2026-10-16, to confirm against 0.6.8). The thread converts a `SystemTime` to host time through
  a pair `(SystemTime::now(), Instant::now())` read with each event, so
  wall-clock steps never reach a stamp. `PadTracker`'s plausibility rule
  (decision 12) stays: a stamp not after the previous one, or in the
  future, falls back to the receive time; the split is counted for the
  debug overlay.
- **Windows' 8 ms polling** is the weak point (up to 8 ms late, 4 ms on
  average). Proposed: a merge request to gilrs making the interval
  configurable and stamping from the reading's own `Timestamp`; until
  then Windows pads play with it, shown in the debug overlay. SDL3's
  gamepad subsystem is the fallback.
- **Ids and controls** (D5): the binding id is
  `<name> (Vendor: vvvv Product: pppp)` from gilrs's vendor and product
  ids, desktop's own (decision 11: each platform keeps its own).
  Standard pads map gilrs's `Button`s to the W3C numbers (South 0, East
  1, West 2, North 3, LeftTrigger 4, RightTrigger 5, LeftTrigger2 6,
  RightTrigger2 7, Select 8, Start 9, LeftThumb 10, RightThumb 11, DPad
  12–15, Mode 16) and axes likewise, so `ControlBindings`' standard
  defaults and menu input work unchanged. Other pads number raw button
  codes in ascending order (stable per device) and raw axes the same;
  hats arrive as two axes and bind as `axis:N±`.
- **Dance pads:** as on the web, any HID joystick works through the bind
  flow; keyboard-emulating pads through the keyboard. On Linux the
  device node must be readable: udev grants it to joysticks
  (`ID_INPUT_JOYSTICK`), and a pad udev does not classify needs a rule;
  the options page says so when no pad is seen. Not testable here (no
  pad); built from documented HID behaviour and checked with the
  standard controller and a scripted fake pad.
- **Menus:** pads drive the screens through `ControlBindings::menu_input`,
  as on the web; a pad press is a gesture on desktop (no browser rule).

## 3. Play on desktop

### The frame loop (`crates/desktop/src/play/`)

- **Menus** stay on demand (`ControlFlow::Wait`, P13). **Play** runs
  continuously: each frame reads the clock, drains input, updates the
  session, builds the `Frame` at the predicted presentation time and
  draws.
- **Present modes** (D6): Mailbox if offered, else Fifo (`AutoVsync`);
  `desired_maximum_frame_latency` 1 in play, 2 in menus. Frames are paced
  with `WaitUntil(next_vblank − margin)`, the refresh rate from winit's
  `MonitorHandle::refresh_rate_millihertz` checked against frames
  measured (the web's `FpsMeter`). An option "lowest latency (may tear)"
  uses Immediate. As built: "Frame pacing" below.
- **Predicted presentation** = the frame's start plus the frame interval
  times the frames in flight; wgpu gives no present timestamps, and the
  visual offset (calibrated per display profile) absorbs the constant.
  Measured in 7.0: the time spent in `get_current_texture` and `present`,
  per present mode.
- **One surface, two views** (D6): configured plain (`Bgra8Unorm`) with
  `view_formats = [Bgra8UnormSrgb]`. The play field is the `External`
  slot of the 2D pass, drawn by `Renderer` into the sRGB view with skins
  into the plain view (`SkinBlending::PlainView`), as on WebGPU. A
  Vulkan driver without mutable swapchain formats falls back to
  `SkinBlending::Offscreen`, the WebGL2 path, already built.
- **The display profile:** `display:<monitor name>:<w>x<h>@<scale>`
  (winit's `MonitorHandle`), refresh rate excluded (`AGENTS.md`);
  `ScaleFactorChanged` and a move to another monitor are a device change.
- **Judging** does not depend on the frame rate (`docs/plans/play-history.md`,
  step 1), so frame pacing only moves stamps and drawing. Edges must
  reach the engine within `JUDGE_LAG` (30 ms) or they count as
  `late_edges`, published in the debug state.

### Frame pacing (2026-10-17)

`crates/desktop/src/pacing/` (pure, tested on a fake clock), driven by the
shell's loop; `--pacing block|late`, `--pacing-report`.

**Blocking frames (the default without a display link).** The loop polls; each
frame waits in `get_current_texture` until the frame before is shown
(Fifo with one frame in flight: on Metal `maximumDrawableCount` 2, from
`desired_maximum_frame_latency` 1, so `nextDrawable` returns when the
refresh releases the older drawable), then reads the clock and input,
draws and presents, and is shown at the next refresh. Between the play
reading its input and the picture showing it lies a whole refresh
(16.7 ms at 60 Hz, 8.3 at 120), and the main thread spends most of each
frame blocked. Judging does not suffer (keys carry the OS's stamps on
macOS, pads gilrs's, D4), but on Windows and Linux keys are stamped on
receipt, which a blocked loop delays (D6), and what the player sees of
their press (the receptor, the judgement) is a refresh older than it
could be.

**Late pacing (`--pacing late`).** Each frame starts as late before the
refresh it is for as its cost allows, the loop asleep in
`ControlFlow::WaitUntil` until then (events are still read as they
come), so it never waits in the acquire:

- **Present mode:** Fifo, two frames in flight with a display link
  by default, one otherwise (`--in-flight 1|2` overrides), whatever the surface
  offers. The waits are how the refreshes are found (below); Mailbox
  never waits, so it says nothing of them, and drawing as fast as it
  takes frames spends a core (Metal has no Mailbox anyway). Immediate
  tears; not considered. Where blocking frames use Mailbox (DX12 and
  Vulkan surfaces that offer it), a frame is shown up to a refresh
  sooner than under Fifo, so the session's prediction, and the notes,
  sit about half a period apart between the two modes there: a visual
  offset calibrated in one is off by that much in the other. On Metal
  both are Fifo and agree.
- **The refreshes (`Grid`).** wgpu 30 gives no present timestamps (the
  Metal hal keeps the `CAMetalDrawable` private, so `presentedTime` and
  `addPresentedHandler` are out of reach without a fork). What the
  surface does tell: an acquire that waited (over 1 ms) returned when
  the frame before was shown. The period starts as the OS's rate
  (`refresh_rate_millihertz`), is seeded from the median of consecutive
  returns when that is more than 10 % off (a wrong rate, none), and
  refined by the slope of the returns against their refresh count; the
  phase is the median residual, returns more than 2 ms (or a quarter
  period) off left out. Returns that do not fit a grid (under 70 % of
  them, or a spread over 1 ms: a compositor that releases at no fixed
  time, a variable rate with no cadence) are no grid, and with no grid,
  or none seen for 2 s, frames block as before. Robust to the odd acquire
  held up for another reason (tested with 10 % strays).
- **Locking and probes.** A play's first frames block, as before, until
  six returns fit. Then every half second one frame (a probe) starts
  right after the one before: its acquire waits for the refresh (one
  more return, the grid kept locked and its period refined), and it is
  still shown at the next refresh, so no refresh is lost; only that
  frame has the old latency (2 frames a second). Every 4 s a burst of
  four such frames looks for a faster refresh: returns closer together
  than three quarters of the period (a display gone from 60 to 120 Hz
  while the OS's rate was not read again) start the grid again on their
  spacing (simulated: found within one burst, 120 frames a second after,
  no repeats).
- **The schedule.** The next frame starts at the last frame's refresh
  plus a period, minus the budget: the 95th percentile of the last 120
  frames' costs plus a margin. A frame's cost runs from its planned
  start (or the frame before's end, where that came later: no timer was
  set, and counting from the plan charged a frame the one before's
  overrun) to its present's return with the waits left out, so it holds
  the timer's lateness (up to the largest budget, below), the loop's turn, the UI's update, the play's
  tick and drawing and the present call. On macOS winit's `WaitUntil`
  is a `CFRunLoopTimer`; when it fires, `about_to_wait` asks for the
  redraw, `request_redraw` wakes the run loop and `RedrawRequested`
  comes in the next turn (microseconds), all counted in the cost.
- **The margin** covers GPU work and the compositor's deadline. It
  starts at 2 ms. An acquire's wait that ends a refresh or more after the
  refresh that frees the frame's drawable says the frame before missed
  (a missed frame frees it a refresh later); one that ends sooner is the
  compositor keeping the drawable, and the frame waited for it (half a
  refresh was the line until 2026-10-22). Repeated misses within
  10 s raise the floor by 0.5 ms and the margin by 1.5 ms; an isolated
  miss with more spare time than recent successful frames changes neither.
  The margin decays to the floor over 5 s. The cap is half a refresh per
  frame in flight: with two, the spare drawable allows up to 8.33 ms at
  120 Hz, instead of the old 4.17 ms ceiling. Each number of frames in
  flight keeps its own margin and floor (the report alternates them).
  The floor survives songs
  and drops 0.5 ms after a minute without misses (including time in menus).
  A miss within 30 s of lowering it doubles that hold, up to eight
  minutes. Wake lateness remains part of the measured cost's 95th
  percentile; the margin covers recurring tails. This inference is
  imperfect, especially when compositor releases drift across its
  half-period threshold; direct presentation timestamps would improve it.
- **The fallback** (2026-10-22). Misses with the margin already at its
  cap on 15 of the last 1200 frames late pacing ran with as many in
  flight (1.25 %, ten seconds at 120 Hz) make it block, as many frames
  in flight (the surface is not configured again), until the surface's
  size or fullscreen state changes (`Pacer::set_surface`, from the
  shell's resize; a new song keeps it). The play keeps getting the
  grid's refresh, the full queue's as the report estimates block's, so
  the notes do not jump. The report's late columns say whether and when
  they fell back, and the shell prints a line when it happens. The
  threshold: a compositor's stalls, which blocking frames miss too, come
  on under 0.5 % of refreshes windowed (15 in 1200 is then a one in 10⁴
  chance); in the fullscreen model late·2 misses on about 1.5 % with its
  margin at its cap, late·1 on about 3 %. Not counted (since the
  late·2-alone run below): a miss whose frame woke later than the
  largest budget late pacing gives (the costs' 95th percentile and the
  margin at its cap), a stall of the loop that no margin answers and
  blocking meets as well, which also moves neither the margin nor its
  floor (and adds no more than that budget to the costs); and any miss
  in a new surface's first 2 s from its first frame, a transition (macOS
  names the fullscreen surface as its animation starts) not being the
  surface late pacing will meet.
- **The predicted presentation** for late pacing is the estimated
  target refresh on the grid, handed to the play (`Host::present_at`
  → `View::present_at`). Blocking keeps the session's prediction,
  "now plus the frame interval". They agree in the simple one-in-flight
  model where a refresh immediately releases its drawable; delayed
  compositor releases and a queued second frame break that assumption.
  Compare visual calibration after changing modes or queue depth. Neither
  prediction is a measured presentation time, and neither changes judging.
- **A variable refresh rate** at its top rate (the rate the OS gives):
  a frame presented before the shortest period has passed is shown when
  it does, so the grid holds as on a fixed display; slower frames are
  shown on arrival, early by at most the margin.
- **Menus** are unchanged: on demand (`Wait`), AutoVsync, two frames in
  flight; nothing paced, nothing polled.
- **Judging** is unchanged: the audio clock is the play's, input keeps
  its stamps, and only when the frame reads them and what it draws
  move.

**What the first reports showed (2026-10-17).** Two `--pacing-report`
runs on the maintainer's M1 Max (ProMotion, the OS says 120 Hz),
windowed. The grid from the acquires' returns locked for 0–13 % of the
frames, so late pacing ran as blocking frames; the returns came at no
fixed time. The report counted 300 and 743 inferred target gaps for
block in about 44 s (then labelled repeats), its present-to-present
9–10 ms ± 2.7–3.4 ms with builds of
1.3–2.3 ms, waiting 7–7.5 ms a frame in the acquire; the rate measured
111–117 Hz. Nobody felt a difference.

A possible explanation: with one frame in flight the layer has two drawables
(`maximumDrawableCount` = `desired_maximum_frame_latency` + 1 in
wgpu's Metal backend; Apple allows 2 or 3, 3 by default). The frame
after a present waits until the compositor lets go of the drawable it
replaced, which in a window comes some time after the refresh, not at
it; the frame then has what is left of the period for its build and
the compositor's deadline, and when that is too little it misses and
the refresh repeats. Developers report the same of two drawables on
Apple's forums (drawables held longer than expected, `nextDrawable`
blocking; [forum 711033](https://developer.apple.com/forums/thread/711033)),
and Apple's guidance for variable refresh displays is to draw for the
display link's `targetTimestamp` at the link's own rate, which can be
below the display's top rate ([WWDC21 10147](https://developer.apple.com/videos/play/wwdc2021/10147/)).
Adaptive-Sync scheduling is for full-screen apps; a window's rate is
the compositor's, which ProMotion lowers when content does not keep up
or does not ask for more. `CADisableMinimumFrameDurationOnPhone` is an
iPhone key; a Mac asks through the display link's
`preferredFrameRateRange`. `presentsWithTransaction` stays off (wgpu's
default) and `displaySyncEnabled` on for Fifo. A simulation
produces similar gaps with a compositor that keeps a replaced drawable
6 ms and wants frames 1 ms before the refresh: blocking frames with one
in flight repeat a third of the refreshes, with two in flight none
(`a_compositor_that_keeps_drawables_needs_two_in_flight`).

**What changed for it.**

- **A display link** (`crates/desktop/src/display_link.rs`): on macOS 14 and
  later the window's view's `CADisplayLink` (`NSView.displayLink(target:
  selector:)`, objc2's bindings), on the main run loop, paused outside
  play, its `preferredFrameRateRange` pinned at the OS's rate (120 Hz on
  ProMotion) so the window is not held back; before macOS 14 a
  `CVDisplayLink` (the active displays', on its own thread). Each
  refresh's `timestamp` and `targetTimestamp`, read on the host clock
  (`CACurrentMediaTime` counts `mach_absolute_time`, as `Instant` and the
  keys' stamps do; tested), are the pacer's grid while they keep coming
  (`Grid::tick`; the link's own interval is the period): no locking
  phase, no probes or bursts. Elsewhere, and if the link stops, the
  grid is inferred from the acquires' returns as before. The shell
  feeds the latest refresh before asking for a frame and before starting
  one; the link's callbacks wake the loop each refresh in play.
- **Frames in flight** (`--in-flight 1|2`, 2 with a link, 1 otherwise): two give the
  layer three drawables, so a frame never waits for the compositor to
  let go of one. Blocking frames then queue a frame ahead (a refresh
  more latency, smooth); late frames start before each refresh as
  before and keep the queue empty. The pacer knows which refresh frees a
  drawable (the last frame's with one in flight, the one before's with
  two) and learns how long after it the compositor lets go (the waits
  that end within a refresh of it). A late frame started before its
  drawable is free waits for it in the acquire, which returns as it
  comes free. (Until 2026-10-22 it waited by its timer for the 95th
  percentile of the releases learned, which woke late; and the releases
  learned were only those waited for, so the estimate crept later.) A
  miss is a wait that ends a refresh or more after that refresh,
  whatever the frames in flight.
  With two in flight a missed refresh leaves a frame queued behind;
  the next acquire then waits and says so only when the compositor keeps
  drawables longer than the frame's budget leaves (the ProMotion case);
  with one, every miss shows.
- **The report** runs four columns in turn, four seconds each: block·1,
  block·2, late·1 and late·2, all on Fifo, and says
  whether a display link runs (and which), where each column's refresh
  times came from (link or returns), and the link's period and its
  spread (whether ProMotion held 120 Hz).

On Vulkan and DX12, Fifo waits in the acquire, the present or the GPU
depending on the driver; the report says which.

**The linked run and the next default (2026-10-17).** The maintainer's
M1 Max run held 120.00 Hz in all four columns (link period 8.333 ms,
sd 0–0.005 ms, grid locked 100%). The report inferred 40 target gaps
for block·1 in 25 s, none for block·2; 60 for late·1 and 23 for late·2 in 21 s
(46 and 18 inferred misses). Builds averaged 0.9–1.3 ms and wake
lateness p95 was about 1.5 ms; late's margin had reached its old
4.17 ms ceiling. No difference was felt by hand without calibration.
Late·2 is now the default with a link; block·1 stays the fallback
without one. The follow-up below checks the revised default on hardware.

The old block latency figures, 29.8/51.4 ms mean/p95 for one frame in
flight and 76.4/125.5 for two, **do not establish those latencies**.
The estimate carried a phantom queue forward whenever its inferred
refresh fell behind. `target_after` now bounds it by the configured
queue capacity. Block assumes that capacity is full; late carries only
frames still inferred due. Actual compositor scheduling is still unknown.

The deterministic ProMotion-like model (120 Hz, build 1.1±0.3 ms,
exponential timer lateness averaging 0.5 ms, drawable release
4.5±0.7 ms after refresh, latch deadline normally 1 ms and 6 ms on
0.4% of frames) now gives, in a 100 s alternating report: repeats
46 / 0 / 86 / 4 for block·1 / block·2 / late·1 / late·2; frame start
to estimated presentation means 11.03 / 19.27 / 4.26 / 8.18 ms.
A separate ten-minute late·2 run repeats 18 of 71,923 frames, nine in
the first minute, then 0/3/0/2/1/2/0/1/0 each minute; mean 8.61 ms,
p95 9.51, final margin 6.50 ms. This is near-zero in the model after
learning, not a claim about the next hardware run.

**Follow-up hardware run (2026-10-17).** Beatucada chart 0 autoplayed
perfectly (276 judgements), with no lost devices, occluded frames or audio
xruns. CADisplayLink held 120.00 Hz in every column, period 8.333 ms with
reported sd 0.000; every frame had a locked grid. This supports keeping
late·2 as the default, without another margin change from this run.

| Figure | block·1 | block·2 | late·1 | late·2 |
|---|---:|---:|---:|---:|
| Frames (seconds) | 2940 (24.4) | 2868 (23.9) | 2519 (21.0) | 2520 (20.9) |
| Present interval mean / sd / max (ms) | 8.33 / 0.17 / 10.73 | 8.35 / 0.60 / 38.36 | 8.34 / 0.36 / 13.13 | 8.33 / 0.32 / 9.76 |
| Acquire mean / p95 (ms) | 7.91 / 8.09 | 7.91 / 8.11 | 0.03 / 0.04 | 0.03 / 0.05 |
| Frame start → estimated shown mean / p95 (ms) | 11.43 / 16.64 | 19.71 / 24.98 | 4.35 / 5.31 | 4.20 / 5.07 |
| Target gaps (then labelled estimated repeats) | 643 | 639 | 1 | 0 |
| Acquire-inferred misses (late only) | — | — | 1 | 0 |

**Windowed and fullscreen (2026-10-22).** The same play, once windowed
and once in fullscreen, both perfect (276), CADisplayLink at 120.00 Hz
with every frame on a locked grid. Windowed agrees with the run above.
In fullscreen late pacing misses: late·1 falls to about 91 frames a
second with 768 acquire misses, and late·2, the default, has 44 acquire
misses and 85 target gaps in 21 s (2 windowed), its frame start →
estimated shown 8.23 ms instead of 4.66. Block is unchanged by
fullscreen. The likely cause is direct presentation: fullscreen hands
the drawable to the display, which keeps it longer, so a frame started
by the windowed margin waits in the acquire. The maintainer chose: a
larger margin learned from the misses, and block where they keep
coming; as built, "Fullscreen in the model" below.

| Figure | block·1 | block·2 | late·1 | late·2 |
|---|---:|---:|---:|---:|
| Windowed: frames (seconds) | 2943 (24.5) | 2858 (23.8) | 2509 (20.9) | 2516 (20.9) |
| Windowed: present interval mean / sd / max (ms) | 8.33 / 1.11 / 13.33 | 8.34 / 1.31 / 33.70 | 8.36 / 0.83 / 15.17 | 8.34 / 0.79 / 12.50 |
| Windowed: frame start → estimated shown mean / p95 (ms) | 12.36 / 16.64 | 20.84 / 24.98 | 4.48 / 5.05 | 4.66 / 6.40 |
| Windowed: target gaps · acquire misses | 598 · — | 553 · — | 8 · 3 | 2 · 0 |
| Fullscreen: frames (seconds) | 2892 (24.4) | 2853 (23.8) | 1906 (20.9) | 2435 (20.9) |
| Fullscreen: present interval mean / sd / max (ms) | 8.47 / 1.17 / 25.02 | 8.37 / 2.94 / 35.83 | 11.00 / 2.49 / 18.50 | 8.62 / 1.79 / 20.82 |
| Fullscreen: frame start → estimated shown mean / p95 (ms) | 12.24 / 16.64 | 20.96 / 25.46 | 7.97 / 13.64 | 8.23 / 10.43 |
| Fullscreen: target gaps · acquire misses | 657 · — | 628 · — | 605 · 768 | 85 · 44 |
| Fullscreen: time blocked in acquire | 80 % | 79 % | 18 % | 3 % |

Late·2's wake lateness was 0.46 / 0.99 / 1.27 ms (median / p95 / max),
its build 0.35 / 0.55 / 1.12 ms (mean / p95 / max); margin 4.00 ms.
Block·2 had one large build maximum, 30.29 ms. These CPU observations
do not establish actual presentation latency or an absence of stutter.

**Fullscreen in the model (2026-10-22).** `sim::Compositor::DIRECT`:
frames wanted 3.5 ms before the refresh (1 in a window), the replaced
drawable released 3 ± 0.5 ms after it (4.5 ± 0.7) and on 1.5 % of
refreshes a refresh later still; this report's costs (builds 0.35 ±
0.1 ms, the timer 0.2 ms plus an exponential 0.35 ms late). With the
pacer as it was, the alternating report: block·1 8.50 ms between
presents (measured 8.47), block·2 8.34 (8.37), late·1 83 frames a second
and 37 acquire misses a second (91, 37), late·2 1.8 misses a second
(2.1) with its margin at its 8.33 ms cap (6.61 at the column's end).
Neither half fits alone: the earlier deadline makes late·1 miss (its
margin stops at half a refresh) and leaves late·2 clean; drawables kept
longer, alone, slow block·1 as much as late·1, which the measurement
does not show. As modeled, late·1 cannot cover the deadline with its
capped margin, and its waits for drawables released after half a
refresh counted as misses too. Late·2 meets a kept drawable as a wait
past a refresh: read as a miss, the pacer moved its refreshes on a
refresh (a queue it assumed) and started the next frame a refresh late,
a repeat of its own making, and raised the margin, which started frames
sooner, where they met kept drawables more often.

What changed: a wait for a drawable that ends within a refresh is no
miss; late frames are no longer held back to the learned release (the
acquire waits for the drawable); each number of frames in flight keeps
its own margin and floor; and the fallback above. Simulated with the
report's alternation (120 s, the pacer before and after side by side in
a scratch harness over the same `sim`; repeats are refreshes the
simulated display showed no new frame at, a second; shown is frame
start to the glass, ms):

| Repeats · shown | block·1 | block·2 | late·1 | late·2 |
|---|---:|---:|---:|---:|
| Window, before | 0.36 · 11.72 | 0 · 20.00 | 0.39 · 3.84 | 0.36 · 6.86 |
| Window, after | 0.29 · 11.71 | 0 · 20.00 | 0.54 · 5.13 | 0.29 · 7.37 |
| Fullscreen, before | 2.42 · 13.39 | 0.03 · 21.36 | 36.8 · 11.02 | 1.68 · 8.99 |
| Fullscreen, after | 2.39 · 13.39 | 0.03 · 21.37 | 2.51 · 11.78 | 1.14 · 11.12 |

After, in fullscreen, late·1 fell back after 5.0 s of its frames and
late·2 after 18.8 s (its column blocking for its last quarter). Late·2
alone, a minute in a window then 30 s in fullscreen (five seeds): before,
1.82 repeats a second; after, it falls back in every seed and then
repeats none (0.03 for block·2), at a refresh more latency (21.4 ms
frame start to the glass, 9.6 before). Block·2, not block·1: block·1
repeats on every kept drawable (2.4 a second in the model; measured
8.47 ms between presents against block·2's 8.37). Windowed late·2 is
unchanged: ten minutes on the 2026-10-17 model repeat the same 18 of
71,923 frames (8.61 / 9.52 ms, margin 6.50), no fallback. Windowed
late·1 gives up about 1.3 ms (its margin, not the learned release, now
sets its start); on the 2026-10-17 model's 1.1 ms builds it falls back
after 8.7 s of its frames, where it missed 14 refreshes a second.

In the next run, windowed: late·2's "late fell back to block" says
"no", acquire misses and target gaps as before (0–2). Fullscreen: the
fallback row for late·1 and late·2 (share of the column's frames, and
after how many seconds of them), a line on stderr when one falls back,
late·1's acquire misses far below 768, late·2's present-to-present mean
near block·2's; `--pacing late --in-flight 2 --pacing-report` for
late·2 alone, as a play runs by default. Late·2 not falling back, with
misses at windowed levels, would say the release's reading was the
whole story; leaving fullscreen undoes a fallback.

**The rerun (2026-10-22).** The same play after the change, windowed
then fullscreen, both perfect, CADisplayLink at 120.00 Hz. Windowed is
as before: neither late column fell back, late·2 with 6 target gaps and
2 acquire misses, 4.58 ms frame start → estimated shown (p50). In
fullscreen late·1 fell back after 1.2 s of its frames (94 % of them
blocked, its figures block·1's), with the line on stderr. Late·2 did
not fall back: its acquire misses and target gaps about halved (24 and
45, from 44 and 85), 118.3 frames a second (116.5 before; 120 is every
refresh), its margin at its 8.33 ms cap and frame start → estimated
shown 11.23 ms mean (8.23 before). Frames a second, which "target gaps"
cannot be for block, say what each column dropped in fullscreen:
block·1 112.5 (about 7.5 refreshes a second without a new frame, 118.5
in the first run), block·2 120.2 (none), late·2 118.3 (about 1.7).

| Fullscreen, rerun | block·1 | block·2 | late·1 (fell back) | late·2 |
|---|---:|---:|---:|---:|
| Frames (seconds) | 2744 (24.4) | 2860 (23.8) | 2348 (20.9) | 2472 (20.9) |
| Present interval mean / sd / max (ms) | 8.93 / 2.17 / 37.68 | 8.34 / 1.17 / 36.36 | 8.94 / 2.12 / 33.35 | 8.48 / 1.51 / 19.44 |
| Frame start → estimated shown mean / p50 (ms) | 12.73 / 13.97 | 20.87 / 22.13 | 12.54 / 13.95 | 11.23 / 11.12 |
| Target gaps · acquire misses | 712 · — | 578 · — | 585 · 15 | 45 · 24 |
| Margin (ms) | — | — | 4.17 | 8.33 |

The model was too hard on late·2: it misses on about 1 % of refreshes
(24 of 2472, not all of them with the margin capped), against the
model's 1.5 %, which fell back after 18.8 s. That is close to the
fallback's 1.25 %: were all 24 counted, random misses at that rate
would reach 15 in 1200 within a minute in nine plays out of ten. Next:
`--pacing late --in-flight 2 --pacing-report` in fullscreen, late·2
alone for the whole song, says whether a normal play falls back to
block·2 (smooth, a refresh more latency) or keeps late·2's 1.7 drops a
second.

**The late·2-alone run (2026-10-22).** `--play beatucada --chart 0
--auto --start --pacing late --in-flight 2 --pacing-report`, CADisplayLink
at 120 Hz. Fullscreen was clicked as the window opened, which
interrupted the play (a hidden window did then), and the play was
started again in fullscreen. Late·2 fell back after 0.6 s of its frames
(99 % of its 12237 frames blocked) on 19 acquire misses; the missed
frames had 6.98 ms to spare and woke 45.64 ms late (medians), and the
late frames as a whole woke 47.79 / 52.44 / 55.46 ms late (p50 / p95 /
max). The fallback then held for the whole song: no later size change
undid it. About 70 late frames in 0.6 s, each "woken" about 48 ms late,
cannot all have been held that long; what the pacer called lateness was
mostly its own. A stall (the transition held the loop, as the
interruption says) put tens of milliseconds into the costs' 95th
percentile, so the next frames' planned starts lay before the frame
before had even ended; each frame started at once, and the time since
that plan counted as its lateness, a cost, which kept the budget up
(with the margin at its cap, a whole refresh for late·2, it barely came
down),
the frames back to back as blocking ones are and the acquires' waits
read as misses. The margin, already capped, made each one count. No
margin answers that, and blocking would not have avoided the stall.

What changed: a frame's lateness counts from the later of its planned
start and the frame before's end; lateness counts into the costs only up
to the largest budget (the costs' 95th percentile plus the margin's
cap), so a stall raises the budget a cap at most and lateness that keeps
coming still gets learned, a few frames a step; a miss whose frame woke
later than that largest budget is a stall: it moves neither the margin
nor its floor, is no miss in the window that makes misses frequent, and
counts toward no fallback; and misses in a new surface's first 2 s count
toward none either. The report counts the stalls ("acquire misses after
a stall"). Simulated (the loop held 48 ms after each frame for half a
second right after the surface changes, then five seconds, three seeds
each): before, 230 to 340 of the next 600 frames "woke" over 10 ms late
and the budget stayed at 46 ms, and with late·2's margin already capped
in fullscreen up to 14 misses in those five seconds came with frames
that woke late (one short of falling back, which the run's restart
crossed); after, none woke over 5 ms late, the budget was back to 10 ms,
none fell back, in a window, a window going fullscreen and fullscreen
with the margin capped. A window whose loop is held 40–52 ms four times
a second for a minute took the floor to its 8.33 ms cap in five runs of
six; now 5.50 ms (12 of 21 misses stalls). A resize whose transition
misses every frame for 1.9 s (a deadline beyond late·2's cap) fell back
without the settling and does not with it. Late·1 in fullscreen still
falls back (7.3 s alone in the model, 6.6 without the settling); the
fullscreen model is left as it was (late·2 falls back there after about
14–19 s, more than measured: 24 misses in 2472 frames, no fallback in
21 s), since `tests/pacing.rs` judges a play through that fallback.

Next run: the same command, once entering fullscreen before Start and
once clicking fullscreen mid-play. Late·2 should not fall back in its
first seconds, if at all; "woke late ms" should
stay near a millisecond (the stall's own frames aside, at most a few);
"acquire misses after a stall" counts the transition's misses with late
wakes, and "missed: spare · woke late" should no longer show tens of
milliseconds of lateness. A fallback with stalls near zero and misses
with on-time wakes would be the fullscreen deadline itself, as for
late·1.

**After the change (2026-10-23).** The same command twice: entering
fullscreen before Start, and clicking fullscreen mid-play ("the window
was hidden for 0.55 s: the play goes on"; woke late 546.66 ms at most,
the transition, and no miss counted after a stall in either). Late·2
fell back after 27.1 s and after 18.0 s of its frames, with 34 and 33
acquire misses whose frames woke on time (0.45 ms, p50) and the margin
at its cap: the fullscreen deadline itself, about 1 % of refreshes. The
maintainer kept the fallback: in fullscreen a play ends up on block·2,
no repeats and about 21 ms frame start to shown, against late·2's 11 ms
and 1.7 repeats a second. The notes stay where they belong either way
(each frame is drawn for the refresh it is shown at); what the
fallback costs is how soon a press's flash and explosion show.

The hundreds of block target gaps **do not establish repeated refreshes**.
`target_after` rounds each present up to a refresh and assumes a full
queue. Small jitter across a refresh boundary can assign consecutive
frames targets two refreshes apart, then assign two frames the same
target; the report counted the positive gap only. A regression with
120 Hz presents alternating ±0.1 ms around ticks reproduces 60 gaps and
60 collisions over 120 intervals, none longer than 8.54 ms. That is a
plausible explanation for the block counts, not proof from this report:
the old output did not count collisions or retain individual presents.
The revised report names target gaps and collisions explicitly, and
calls the other counts target later/earlier and acquire misses. None
are direct display observations. Pacing and margin learning are unchanged.

To measure directly on Metal, retain each `CAMetalDrawable` and attach
[`addPresentedHandler`](https://developer.apple.com/documentation/metal/mtldrawable/addpresentedhandler(_:)),
then associate its [`presentedTime`](https://developer.apple.com/documentation/metal/mtldrawable/presentedtime)
with the frame's input sample and start. wgpu-hal 30 keeps the drawable
private; `Texture::as_hal` exposes the texture, not that drawable. This
needs a small Metal surface/present hook in wgpu-hal (or an upstream
API), with callbacks delivering records without touching the renderer.
It measures presentation, not photons or end-to-end device latency.

**Measuring (`--pacing-report`).** A play runs its columns in turn,
four seconds each (block·1 first; counted from the first successful
present, with half a second after startup and each switch left out), all on Fifo (so the columns differ in pacing and frames in flight
only; the surface is configured again when the frames in flight change;
where block alone would use Mailbox the title says so), and prints,
when it ends (or the window closes), a column for each: frames, the
refresh and where it came from (link, measured, the OS's or assumed),
the share of refresh times from a display link and from the returns,
the link's period (mean and sd), the share on a locked grid, present-to-present
intervals, time in the acquire, the present call, the build (acquire's
return to present), how late the timer woke, input read → estimated shown and
frame start → estimated shown (to the refresh the grid gives the frame),
inferred target gaps and collisions (consecutive frames assigned the same
or an earlier refresh), targets later or earlier than predicted before
building, acquire-inferred misses (late only) and those of them after a stall,
whether and when a late column fell back to blocking (and the share of its frames since), probes
and the margin. With `--pacing` or `--in-flight` the report runs that
column alone.
Boundary jitter can pair target gaps with collisions at a steady present
cadence; these counts cannot establish repeated refreshes. Keys and pads
reach the play when the loop polls them, just before a frame starts; a blocking frame
then waits in the acquire, so "input read → estimated shown" (from the clock
read after the acquire) understates what a press waits for under block,
and "frame start → estimated shown" is the closer figure: late's gain for keys
and pads is the larger of the two. The probes and bursts make late's
present-to-present intervals uneven (they start right after the frame
before); what is shown stays one frame a refresh, which the estimate approximates. Startup `Occluded` acquires
are retried quietly and never enter the report.

**The harness.** `pacing::sim::Surface` is a Fifo swapchain on a fake
clock (drawables, a compositor's deadline, the release after a refresh,
now and then a refresh later) over a fixed or variable display, and
`sim::Compositor` the Mac's window and fullscreen as fitted above; `sim::run` and `sim::Loop` drive a
`Pacer` as the shell's loop does and say when each frame was really
shown. It is built for tests only (`cfg(test)`, and the `sim` feature
the integration tests turn on through ddi-desktop's dev-dependency on
itself), not into the shipped binary. Tests
(`crates/desktop/src/pacing/tests.rs`): the grid (a 119.88 Hz display called
120, a wrong rate, strays, no grid), block never sleeps, late at 60, 120
and 144 Hz (latency, the same drawn-for time as block, no repeats, one
frame a refresh), one overrun costs one repeat and no more, a 3 ms
deadline it is not told is learned, hiccups every 20 s for ten minutes
leave the floor where it was, the floor comes down without misses and
the learned floor survives a new play, a faster refresh found with a stale OS rate, a
timer up to 2 ms late, a variable refresh rate, a new play locks again,
the report over one alternating run, a display link as the grid from
the first frame, a compositor that keeps drawables (one in flight
repeats, two do not), fullscreen's direct presentation (late·1 and
late·2 fall back, the report says so), a window never falls back (ten
minutes of late·2), a drawable kept past half a refresh is no miss,
leaving fullscreen undoes the fallback, a stalled transition is no
reason to block (no lateness of the pacer's own making after it, in a
window, going fullscreen and in fullscreen), stalls of the loop teach
nothing, a new surface's misses count after it settles; `display_link.rs`: a `CVDisplayLink` run with no
window ticks at the display's rate on the host clock, and
`CACurrentMediaTime` is the host clock. A review's simulation (phase
shifts, 60 ↔ 120 Hz, a 3 s stall, late releases) ran on it too. `crates/desktop/tests/pacing.rs`: every bundled chart autoplayed with its
frames at the times late pacing gives them (60 Hz, 144 Hz, a 48–144 Hz
variable display, a missed refresh, a late timer, fullscreen falling
back) judged as at a steady 60: the same tally, the same log (so the same replay), every hit at the
same offset.

### What a play draws and plays

- **Noteskins with their Lua:** `ddi-noteskin`, `lunita` and
  `ddi_render::noteskin` run natively today (the local skin tests play
  345 skins). Desktop adds the files: bundled skins from `assets/noteskins/`
  through the generated index, imported ones from `NoteSkins/<game>/<name>/`
  beside a songs folder (StepMania's layout), images decoded by the
  shell. **SVG** (Dito, the default skin, is SVG; decision 38): rasterised
  with `resvg` 0.48.1 (Apache-2.0 OR MIT) at four times its size, the
  subset `crates/noteskin/src/svg.rs` checks being the one browsers and resvg
  draw alike. The image loader gains GIF, BMP and WebP (`image`
  features), the formats `pack::IMAGE_EXTENSIONS` lists.
- **Backgrounds:** the still images and `#BGCHANGES` schedule
  (`ddi_library::backgrounds`), decoded by the shell into RGBA as
  decision 16 foresaw; the background frame and the blur as on the web.
- **Dancing☆Onigiri layers** (`crates/web/src/stage.rs`'s timeline moves to
  the session) and lyrics (drawn in the scene once 6.4 moves them there;
  cosmic-text draws Japanese with system fonts).
- **Results** are the theme's screen (`ddi_ui::screens::results`), from
  the engine's `Results`; the per-song offset editor writes the settings.
- **The play history:** recorded when a song ends (finished or failed),
  through `FilePlayStore`, with the facts the web records
  (`PlayFacts`: devices, clock figures, settings), re-worked when stale
  as on the web. The autoplay flag as on the web.
- **Start and quit:** without 6.4's prompt, a play starts when its music
  is decoded; Escape or Back held or pressed twice quits, as on the web.

### Video (D8)

- **Options weighed:**
  - *The web's module under wasmtime* (`wasmtime` 49.0.3,
    `wasmtime-wasi` 49.0.3, Apache-2.0 WITH LLVM-exception). The module
    is a WASI reactor importing 20 calls (`crates/web/src/web/video_worker.js`
    implements them in JavaScript); wasmtime-wasi or our own 20 calls
    over a file give it the same. Same decoder, frame times and seeks as
    the web's software path; LGPL compliance unchanged (a separate file,
    replaceable, with its notices); no C toolchain or FFmpeg libraries to
    build the game. Costs: a large dependency (compile time, several MB
    of binary) and wasm speed: the research's native single-thread
    figures (1.35 ms a frame for H.264 852×480, 1.86 ms at 720p) at the
    planning factor of 1.5–2 for Cranelift stay well inside a 33 ms frame
    on a thread of its own.
  - *FFmpeg linked natively* (`ffmpeg-next` 9.0.0, WTFPL, over
    `ffmpeg-sys-next` 9.0.1): fastest, hardware decoders possible, but
    FFmpeg's development libraries at build time on every platform,
    shipped DLLs on Windows (dynamic linking for LGPL), and a second
    decoder path to keep in step with the shim's seeking rules.
  - *Platform decoders* (VideoToolbox, Media Foundation, VA-API): H.264
    only, not Xvid or MPEG-2; no.
- **Proposed:** wasmtime, behind a cargo feature `video` (on by default
  for `cargo run`), implementing `VideoBackend`/`VideoDecoder`
  (`crates/desktop/src/video.rs`) on one decoder thread per movie, the module
  looked for beside the executable, then in `target/video/` (dev), then
  `DDI_VIDEO_MODULE`. Without it, movies show the song background with
  the results' one line, as a web build without the module does. Planes
  go to the renderer's YUV path, shared with the web.
- **It can come later:** every song plays without it. Step 7.7, after
  play.

## 4. Library

### Folders (D7)

- **Settings:** `song_folders` (desktop only, under its own storage key
  so the web's settings object is untouched), edited on the Options page
  ("add folder", "remove", "scan again"); `--songs <dir>` adds one for a
  run. First start with none: song select shows the bundled songs and
  offers "add your songs folder", with StepMania's, ITGmania's and
  OutFox's usual locations offered when they exist
  (`~/Library/Application Support/StepMania 5.1/`, `%APPDATA%\ITGmania\`,
  `~/.itgmania/` and the like), never scanned without the player's
  choice.
- **What a folder may be:** a StepMania root (it has `Songs/`; then its
  `NoteSkins/`, `RandomMovies/` and `SongMovies/` are used too), a
  `Songs` folder (children are packs), or one pack. The walk lists files
  relative to the folder, StepMania's depth (pack/song/files, plus pack
  banners at the pack's root), skipping what `pack::is_ignored` skips,
  and hands the listing to `pack::find_songs`.
- **Zips** found in a songs folder or added by "import" are read in place
  (`ddi_library::zip`, a file and seeks), each a pack, as the web links a
  zip's entries by name (decision 33).
- **Ids:** `pack::song_id(pack, dir)`, as the web: the same pack has the
  same ids on both, so per-song offsets and history entries match by id
  and digest. Two folders holding the same pack: the first in the list
  wins, the other is listed in the import report.
- **Shift-JIS:** `pack::decode_text_with` with `encoding_rs` (already a
  dependency) where the web uses `TextDecoder`.

### Scanning and the cache

- **Shared song building.** `crates/web/src/import/mod.rs::import_song`'s
  platform-free part (parse, playable layouts, `resolve_assets`,
  `classify_images` from image headers, missing-file warnings and notes,
  `summarize`, the chart digests) moves to `crates/library/src/scan.rs` behind a
  small reader trait (list, read a range, read whole), used by the web's
  import, `xtask gen-songs` and desktop. The report (`ImportReport`)
  moves with it.
- **Cache:** `<cache folder>/library-v1.json`: per song folder, the
  simfile's path, size and modification time, a hash of the folder's
  listing, the `ManifestEntry` with its resolved file paths and digests.
  At start the list shows from the cache at once; a scan thread checks
  every folder (a directory listing and a `stat` per simfile), parses
  only what changed and feeds song select through its `Feed`
  (`ddi_ui::screens::select::FEED`). Deleting the cache is always safe.
- **On demand, from disk:** the chart is parsed again when a song is
  played or previewed (milliseconds); music, banners, backgrounds and
  movies are read from their paths; nothing is copied. Banners go
  through the existing image loader (absolute paths already allowed,
  `crates/desktop/src/images.rs`).
- **To measure** (7.3): a full scan and a cached start of the local
  library (`~/Music/Simfiles`, about 1,200 simfiles, one-off and local
  only).

### Song select's data, the history, removal

- `crates/web/src/select_data.rs` (packs, styles, charts, bests from the
  history) moves into `ui::state` (D1), fed by either shell's library.
- The history stays two files a play (`crates/desktop/src/plays.rs`), in the data
  folder (D10); bests by chart digest work across both shells' ids.
- "Remove a pack" on desktop removes it from the list (the folder is
  hidden), never deletes files. "Read again" rescans the folder.

## 5. Platform services

- **File dialogs:** rfd 0.17.2 (MIT), on Linux through the XDG desktop
  portal (no GTK). Where no portal answers (a bare window manager), the
  folder setting takes a typed path in the UI core's text field.
  Dropping folders or zips on the window (winit's `DroppedFile`; not on
  Wayland) adds them, as the web's drop imports.
- **Clipboard:** arboard 3.7.0 (MIT OR Apache-2.0; bump from 3.6.1).
- **Links:** `crates/desktop/src/os.rs` as now (`open`, `rundll32`, `xdg-open`).
- **Quitting** (2026-11-07, `crates/desktop/src/quit.rs`): the shell
  ends the process itself, from inside the event loop once what quits
  with the game is done (the importer's shutdown, the snapshot printed
  at exit by the runs that measure or test, `args::REPORTS`, round QL),
  with its window still open, as AppKit's own `terminate:` ends
  an app; the system takes the window down with the process. winit
  closes every window as its loop ends, and on macOS a window closed in
  its fullscreen Space starts the Space's way out, which the app runs
  on its run loop: a process ending right after left the window's last
  frame frozen on screen for a while after it had gone. winit answers
  `terminate:` by closing the windows too, so the app menu's Quit (⌘Q)
  and the quit Apple Event (the Dock's Quit, logging out) are pointed
  at the shell's quit instead. (The day before, a quit first took the
  window out of fullscreen and waited for AppKit to say it was out: a
  visible step back to the desktop's window, and half a second, that
  native apps do not take.)
- **IME:** done in step 3 (own mode, preedit and commit, the caret area).
  Windows (`WM_IME_*`) and Linux (X11 XIM through ibus or fcitx,
  Wayland's text-input-v3) are checked by hand only (section 6).
- **Fonts:** cosmic-text 0.19 with the bundled faces and the system's
  fonts (fontdb scans the font folders; on Linux it reads fontconfig's
  files without the library). Japanese falls back to the system's CJK
  fonts (Hiragino, Yu Gothic or Meiryo, Noto CJK when installed); a Linux
  without a CJK font shows boxes, said once in the import report. The
  time fontdb takes to load a system's fonts is measured at start. A
  system with no font at all (round AD, 2026-11-19: a Linux with none
  installed made cosmic-text panic, "no default font found", drawing a
  Dancing☆Onigiri work's text) never panics: a work's text
  (`play/stage.rs`'s font system) then takes the bundled faces, Iosevka
  Term standing for every generic name (`ddi_render::cosmic::back_with`),
  the 2D pass has them always, and a run with no face at all draws
  nothing; a character in no face draws nothing, its room kept (its
  .notdef, glyph 0, left out, by the stage's text and the 2D pass alike).
- **Folders** (D10): `dirs` 7.0.0 (MIT OR Apache-2.0) for config, data
  and cache, replacing the hand-written lookup in `store.rs`.
- **Assets:** bundled songs, noteskins, fonts and the video module are
  read from `DDI_ASSETS`, then beside the executable, then the
  repository's `assets/` (as `images.rs` does today). Where a packaged
  app keeps them is a packaging question (section 8).
- **Debug state:** the web's `window.__DDI_DEBUG` becomes
  `--debug-json <file>` (written every second and at exit) and the debug
  overlay, with the same fields where they mean the same (clock drift,
  latency, stamps by source, late edges, frames, the history counts).
- **Command line**, mirroring the URL parameters for tests:
  `--play <song id> [--chart n] [--auto[=pad]] [--bias ms]`,
  `--calibrate visual|audio|combined`, `--songs <dir>`,
  `--backend metal|vulkan|dx12|gl`, `--seconds N`, `--debug-json`.

### One app a data folder (2026-11-12)

Several apps could be opened on one data folder. Each loads
`storage.json` into memory at start and writes the whole file on every
change (atomically, so nothing corrupts), so the last writer won: a
setting changed in one window was silently undone by the other. The
online session's file and the announcer studio's draft are kept the same
way; the play history is a file a play.

- **The lock** (`crates/desktop/src/instance.rs`): an advisory OS lock,
  the standard library's `File::try_lock` (`flock` on Unix, `LockFileEx`
  on Windows; no dependency), on `instance.lock` in the configuration
  folder, taken before the settings are read and kept by keeping the
  file open for the life of the process. The system releases it when the
  process ends, however it ended (a crash, a kill): on macOS that may be
  a few milliseconds after the killed process was reaped (5 to 20 ms
  measured, where it had a thread waiting on a child of its own), so a
  start that very moment is refused once; the tests wait for the lock to
  be free, never a time (`tests/instance.rs`'s `wait_free`). Only the lock
  decides: the file's existence and contents never do. The process id
  and start time written into it are for the message alone (Windows
  refuses reads of a locked file, so the line there names no process),
  and the file is never deleted, since deleting a lock file races.
- **Who takes it:** every run that opens the window, whatever its flags
  (`--play`, `--screen`, `--seconds`, `--replay`, `--calibrate`,
  `--edit`, `--shared`, `--join`, `--dev`, `--widgets`, and a lone
  `--help`, which the app has no page for). **Who does not:** the runs
  that open none, `--danoni-bundle-info`, `--danoni-importer-check`,
  `--mp-bots` (its `--help` too), `--video-check`, `--share`, `--shares`
  and `--delete-share` (`instance::utility`), which may run beside an
  open app. The offscreen tests and the `screenshot` example never go
  through `run` and take none.
- **A second app does not start:** a line on stderr naming the folder
  and the other process, a system dialog (rfd's message dialog, its
  words `shell-running-title` and `shell-running` in the player's
  language, read from the settings without writing them) and exit
  status 3 (`instance::EXIT_RUNNING`). The other window is not raised.
  The dialog is for a player's own run: a run with `DDI_HOME` (an
  agent's, a test's, a second game from a terminal) or with no display
  says it on stderr alone, so an agent's stray second run never leaves a
  modal dialog on the maintainer's screen.
- **No lock possible** (the folder cannot be written, a file system
  without locks, no configuration folder): the app starts as before,
  with one line on stderr.
- **A second player on one machine:** `DDI_HOME=<another folder>` is a
  second, independent app with its own lock.
- **The utilities write no settings.** They used to open the same
  writing store: `Settings::load` writes back what it migrates or
  clamps, and `--sharing`, `--multiplayer` or `--mp-rules-first` given
  beside `--share`, `--shares` or `--delete-share` saved the switch, so
  a utility beside an open app wrote a file the app would overwrite from
  its memory (or the app's last change, if it quit first). A run without
  a window now reads the settings into memory and never writes, moves or
  makes the file (`store::install_reading`, `FileStore::reading`), and
  says on stderr that such a switch is not saved: start the game with
  it. None of them reads or writes the online session's file (the bots
  sign in through the server each run and keep nothing), the studio's
  draft or the play history. What they still write is derived: the
  library's cache and a share's files in the cache folder (`--share`, a
  hosting `--mp-bots`); `--danoni-importer-check` starts the importer's
  helper on its own folders (`danoni/` under the data and cache
  folders), which this lock does not cover.
- **Children do not inherit it.** The standard library opens files
  close-on-exec on Unix and not inheritable on Windows; the video
  decoder is started with descriptor 3 alone passed on (Unix) or an
  explicit handle list (Windows), the importer's helper and the
  browser's command with plain `Command`. Tested on Unix: the
  descriptor's flag, and a process the app started outliving a killed
  app without keeping the folder (`crates/desktop/tests/instance.rs`,
  where each "app" is the test binary started again to do what `run`
  does first, with no window).
- Checked on macOS; Linux and Windows by compilation only.

### The window as it was left (2026-11-28)

The window opens as it was left: its size, its place, maximized or not,
fullscreen or not (round WN; `crates/desktop/src/window_state.rs`, pure,
tested as plain data; the shell's part in `shell.rs`'s `open`,
`note_window`, `write_window`).

- **What is kept, and where.** A desktop-only value,
  `ddi.desktop.window.v1` in `storage.json` (never the settings the web
  shares): the normal frame (the inner size in logical units, the outer
  frame's top-left from the top-left of the display it is on, that
  display's name, place, size and scale, and the window's scale), whether
  it is maximized, whether it is fullscreen and on which display. Logical
  units, so a display whose resolution or scale changed keeps the window
  the size it looks (its text the same size); the place relative to its
  display, found again by its name (two of one name told apart by their
  place, then their size), so displays arranged otherwise keep it on the
  same display. The normal frame is learned only while the window is
  neither maximized nor fullscreen, so leaving either goes back to it; a
  minimized window (Windows says −32000 and no size) teaches nothing; a
  change of it seen less than 1.5 s before the window says it is
  fullscreen (`restore::TRANSITION`) is taken for the fullscreen
  animation's, whose resizes macOS may tell first, and gives way to the
  frame before it (whoever asked for fullscreen; that macOS tells them in
  that order is not confirmed: the model refuses it from the order
  alone).
- **When it is written.** As the window changes (`Resized`, `Moved`, a
  scale changed), a second after it was last changed (a drag writes once,
  at its end; `window_state::WRITE_AFTER`, the loop woken for it), and
  whatever is still to be written as the game quits (`Shell::exit`, before
  the store's flush). Times are the caller's numbers: the tests give them.
- **Checked against the displays present at start** (`window_state::place`,
  over winit's `available_monitors` and `primary_monitor`, before the
  window is made, so it is made at its place and size, no flash of
  another size): a value that does not read as a window (not its shape,
  or numbers no window has), a display that is gone, a window under
  320 × 240 logical (`MIN_SIZE`: the screens' compact design is a phone's
  360 × 640), one larger than its display, or one whose title bar would
  not be on its display (its top edge on it, at most 16 points over its
  edges, `OVERHANG`, for Windows' invisible borders; 120 points of it
  across, `GRAB`) gives a new window instead: 1280 × 720, smaller with its
  shape kept where that fills more than 90 % of the display
  (`sensible`), centered on the primary display, a line on stderr saying
  why. A saved fullscreen on a display that is gone is fullscreen on the
  primary one; maximized stays maximized. Nothing saved (a first start, a
  fresh `DDI_HOME`) opens as before, where the system puts a new window.
  What was read and not given back is replaced by what the window became.
- **Which runs.** Every run that opens the window, but a timed one
  (`--seconds`, the runs scripts and watchdogs make), which neither reads
  nor writes it (`window_state::remembers`). No flag sets a window's size
  or fullscreen. Offscreen runs and the tests open no window and never
  reach it (`Shell::window_memory` is off unless the app's run sets it).
- **Fullscreen by the system's own ways** is remembered as any other:
  macOS's green button (winit names it fullscreen on the window's display
  as the transition starts), and the key the app now has for it, which it
  had none of before: ⌃⌘F on macOS (Apple's), F11 on Windows and Linux
  (as browsers and file managers there), with no other modifier, in the
  menus only (a play's keys are its own: Dancing☆Onigiri's twelve keys
  play on the F keys) and never while a control is being bound
  (`window_state::is_fullscreen_key`). The app has no menu item for it
  (winit makes only the app menu; AppKit would name an item with
  `toggleFullScreen:` in the system's language, not the game's).
- **Made fullscreen.** Windows and Linux: winit's `with_fullscreen` at
  creation, which keeps the frame the window is made with for leaving it
  (Windows saves its placement; the window manager does on X11 and
  Wayland). macOS: the window is made at its normal frame and asked for
  fullscreen once it has settled (below; macOS's own animation, as the
  green button's): winit's fullscreen at creation makes the window at
  the display's frame, and leaving fullscreen would then keep a window
  the size of the display. Making it hidden first was considered and
  left: winit's `set_fullscreen` unwraps the window's `screen`, which a
  window not yet shown may not have.
- **Restoring fullscreen (round WN2, 2026-11-28;
  `window_state::restore`, pure; `window_os.rs`).** The maintainer's run:
  launched from a terminal while every display showed another app's
  fullscreen Space, the window appeared on a desktop Space, macOS
  switched a display to it, and the request for fullscreen made at once
  was refused with the system's error sound and never made again: the
  game stayed windowed. What winit 0.30.13 does there (its macOS
  `window_delegate.rs`): `set_fullscreen` replaces its own notion of
  fullscreen first, then calls `toggleFullScreen:`. AppKit refuses a
  toggle during a Space's transition ("all toggleFullscreen events will
  be failed", winit's own note); where it says so
  (`windowDidFailToEnterFullScreen:`) winit puts its notion back to
  windowed, and asks again by itself (every 0.5 s, by
  `performSelector:afterDelay:`) only for a window made fullscreen
  (`with_fullscreen`, `initial_fullscreen`), which this one is not. Where
  AppKit refuses without starting a transition, nothing tells winit:
  `Window::fullscreen` then says fullscreen of a window that is not, and
  `set_fullscreen` with the same is nothing (`fullscreen ==
  old_fullscreen` returns). So:
  - what the window is comes from the system (`window_os::is_fullscreen`:
    the `NSWindow`'s style mask on macOS, winit's state elsewhere), for
    the restore, what is kept and the pacer's surface;
  - the request waits until the window has settled: it has the focus
    (`Focused`), is not occluded (`Occluded`) and visible, is on the
    active Space (`NSWindow.isOnActiveSpace`, read each turn), and none
    of those changed for 0.3 s (`QUIET`), its signals read every 0.25 s
    (`POLL`) while it waits, as a switch may end with no event; a window
    that never settles is asked anyway 5 s after it was made
    (`SETTLE_LIMIT`);
  - it is confirmed by the window's own state; not taken, it is made
    again once the window has settled again (never into the window's
    own transition), 0.4, 0.8, 1.6 and 3 s after each request (`WAITS`:
    four requests over about six seconds), then given up, quietly; made
    again through winit where winit agrees the window is windowed, else
    by AppKit's own `toggleFullScreen:` (`window_os::enter_fullscreen`),
    which winit's delegate follows (`windowWillEnterFullScreen:` keeps
    or sets its notion), so the two never stay out of step;
  - it stops at once where the window is fullscreen (whoever did it),
    where the player presses the fullscreen key, resizes, moves or
    maximizes the window (a change of its normal frame, or its being
    maximized, once it had settled and over 1.5 s after a request,
    `TRANSITION`: earlier ones are the system's; `window_state::note`),
    and where a play starts (no request over a play);
  - **what is kept**: fullscreen stays what was left while the restore
    runs and after it gave up or a play stopped it
    (`Writes::want_fullscreen`), so a refused restore is tried again at
    the next start rather than overwritten with "windowed" at the next
    quit (which would hide the failure for good); only the player's own
    choice (the key, a resize, move or maximize of theirs) or fullscreen taking
    releases it (`Writes::released`), after which the window is kept as
    it is.
  The same machine runs elsewhere and finds the window fullscreen at its
  first turn (winit made it so). Tested as plain data on given times
  (`window_state/restore/tests.rs`); the window itself by hand only.
- **Under the loader, in one transition (round DS-A, phase 3,
  2026-12-04).** The maintainer's starts as a player starts the app (no
  `--seconds`, both displays showing other apps' fullscreen Spaces, the
  game left fullscreen): the window appeared on a desktop Space, the
  loader ran, the menu came in, and only then was fullscreen asked for,
  so the menu was shown, taken away by a second Space switch and usable
  about two seconds after its reveal. The request itself held the
  window's thread: `toggleFullScreen:` answered after 206 ms in our
  timed run and after 373 and 609 ms in the maintainer's (their "long
  turn of the loop … (other …)": the restore was not a part of the
  timeline then). Now:
  - **asked before the window is first shown** (macOS): made hidden at
    its saved frame, asked for fullscreen through winit, then ordered
    front, so that it opens straight into its fullscreen Space, as apps
    the system restores do (`Restore::asked_early`). Its frame is the
    saved one, which leaving fullscreen goes back to (winit's
    `with_fullscreen` would make it at the display's frame); the request
    counts as the restore's first, so the window's changes during its
    transition are the system's, it is confirmed by the window's own
    state and, refused, asked again once the window has settled, as
    before; the player's key, resize or move still ends it. In the timed
    runs with `DDI_WINDOW_RESTORE=1` the window took fullscreen at once
    and was in its Space 0.4 to 0.6 s after it showed, one transition;
    asked once settled (`DDI_WINDOW_EARLY=0`, TESTING ONLY, the old way)
    it showed on a desktop Space, was occluded 0.7 s by the second switch
    and was in 1.1 s after the first frame;
  - **the loader waits for it**: a part of the loader's rule (`boot`'s
    `window`), in at once for a windowed start and on Windows and Linux
    (made fullscreen from the start); on macOS in once the restore took,
    was given up, or was ended by the player or a play, and the window's
    transition is over (`restore::Arrival`: on its Space, in view, and
    steady for 0.3 s at a size other than the one it was made at, or
    steady at all where it did not take; 2.5 s after the restore ended at
    the latest, `ARRIVAL_LIMIT`, a window that never settles not holding
    the menu); bounded as the loader is, by its 8 s cap, the restore's
    own give-up (about six seconds over four requests) coming first. Its
    time is remembered in `ddi.desktop.start.v1` (`window_ms`) only where
    a restore was wanted, so a windowed player's bar is as before;
  - **the timeline says it**: the window as it was left (windowed, in at
    once; fullscreen, put back; not read on a timed run), each request
    with the signals it saw and how it was made, took, given up or ended
    by the player, the window's transition as its signals change, and
    "the window as it was left: in";
  - **`DDI_WINDOW_RESTORE=1`** (TESTING ONLY, beside `DDI_WINDOW_PLAIN`):
    a run that remembers no window (`--seconds`) opens as the saved state
    says, fullscreen included, and saves nothing, so a timed start
    includes the restore.
- **`DDI_WINDOW_LOG=1`** prints to stderr, with the host clock's seconds,
  what the window was told and what it said: the displays, what was read
  and how the window is made, its creation, each focus, occlusion,
  resize and move, what the restore waits on each time that changes,
  each request (and how: winit or AppKit's toggle) and what the window
  said right after, its success, give-up or stop, and each state saved
  (at quit too). Off by default, nothing printed otherwise.
- **Pacing** is unchanged but for the window's own state: the shell's
  resize hands the surface's size and `window_os::is_fullscreen` to
  `Pacer::set_surface`, so a window going fullscreen is a fullscreen
  surface once it is, and its transition's first 2 s count toward no
  fallback, as any.
- **Wayland** tells no window's place: the size alone is kept and given
  back, the compositor placing the window.

**Borderless or exclusive fullscreen: borderless everywhere, no choice
offered.** What winit 0.30.13 offers and what it would change for this
game, system by system (read in its sources and wgpu-hal 30's):

- **macOS.** `Fullscreen::Borderless` is macOS's own fullscreen Space
  (`toggleFullScreen:`, what the green button does). `Exclusive` is the
  same Space plus capturing the display and changing its mode
  (`CGDisplayCapture`, `CGDisplaySetDisplayMode`, both behind `assert!`s
  that would end the game where they fail), over a shielding window that
  hides notifications and the ⌘⇥ switcher. The Space already presents the
  game's frames to the display directly (the 2026-10-22 runs above:
  fullscreen's later deadline is that), so capturing gains nothing
  measured; not offered. The choice that is real on macOS is another one:
  the Space against "simple" fullscreen in place (winit's
  `set_simple_fullscreen`: no Space, no animation, the menu bar and Dock
  hidden). Whether a window in place stays composited, and so keeps late
  pacing's windowed latency (4.6 ms frame start to shown against the
  Space's fallback to block·2 at about 21 ms), is unmeasured; it is a
  question for the maintainer (`--pacing-report` in both), not built.
- **Windows.** `Borderless` is a popup window covering the monitor;
  `Exclusive` changes the display's mode (`ChangeDisplaySettingsExW`,
  `assert!`ed) under that same window. wgpu never asks DXGI for exclusive
  fullscreen (no `SetFullscreenState`; its DX12 swap chain is
  `FLIP_DISCARD`), and a flip-model swap chain filling the monitor is
  presented by independent flip, so the mode change gives no latency
  either; it only changes the resolution and rate, which the pacer then
  meets as a new refresh rate. Not offered; untested here (compiled for
  `x86_64-pc-windows-msvc` only).
- **Linux.** Wayland has no exclusive fullscreen (winit ignores it with a
  warning); on X11 `Exclusive` is an XRandR mode change, and most
  compositors unredirect a fullscreen window anyway. Not offered; untested here
  (compiled through the same code as Windows: nothing in it is
  Linux's alone).

So the option row was not built: on no system is there a difference that
is both real for the game and tried. Should the macOS in-place
fullscreen measure better, it would be a desktop-only, macOS-only row in
Options → Screen at the Advanced level.

### The cache folder's size (2026-11-28)

The app's cache folder (`paths::cache_dir()`: `~/Library/Caches/
DitoDitoInfinito` on macOS, `%LOCALAPPDATA%\DitoDitoInfinito` on Windows,
`$XDG_CACHE_HOME/ditoditoinfinito` on Linux, `$DDI_HOME/cache`) keeps
to one size, the experimental settings' **Cache size** (`cache.cap`,
`Settings::cache_cap_gb`: 4 GB by default, chosen among 1, 2, 4, 8, 16,
32 and 64 GB, 1 GB at the least; desktop only). Round CC,
`crates/desktop/src/cache/` (`plan.rs` pure but for reading the folder,
tested on made-up folders in `tests.rs`).

**Not the importer's build cache.** The URL importer's *build* cache
(`tools/danoni-importer/build.py`: `~/.cache/ditoditoinfinito/
danoni-importer/`, or `DDI_IMPORTER_BUILD_CACHE`; its own cap,
`DDI_IMPORTER_CACHE_CAP_GB`) is a developer's build tool's, made by a
build and never read by the app. On Linux it sits *inside* the app's
cache folder. The app neither counts nor touches it; it prunes itself
when a build uses it. The app's own importer cache is
`<cache folder>/danoni/` (below).

**What the app keeps there, by name.** Only these are counted and may
go; any other name (an unknown folder, `danoni-importer/`, a stray
file) is left alone and not counted.

| Name | What | Made | Removed before | Its own bound | Under the cap |
|---|---|---|---|---|---|
| `shares/<id>/` | a share's songs (`share::load_with`, its movies by `ensure_all`) | opening a link, a room's pick of a pending stage | never | none | goes whole, least recently used first; kept while loaded this run |
| `rooms/<store>/` | an online room's songs downloaded ahead | in a room | the room left, the next start | `Settings::room_ahead` | counted, never removed by the cap (this run's) |
| `sources/` | songs fetched from sources over their memory budget, their movies | a fetch, a play | the start and the end | 2 GiB a run (`StoreLimits::disk`) | counted, never removed (this run's) |
| `sources-check-<pid>/` | `--source-check`'s store | the check | the check's end | the check's | goes when another process's and an hour idle |
| `movies/<hash>.<ext>` | a movie taken out of a zip | a play | `trim_movies` | 2 GiB (`MOVIE_CACHE`) | goes, least recently used first; kept while a play or the preview has it (`MovieAt`'s hold) |
| `movies/*.part` | a movie being taken out | a play | an hour old, at the start | | counted, never removed |
| `previews/<song>-<stamp>.<ext>` | a preview's music out of a zip, a level or a fetched song | song select | `clean_previews` | 64 files | goes; kept while it is made ready or plays (`Prepared`'s and `PreviewSong`'s hold, at most the 48 previews made ready) |
| `emotes/<hash>` | a provider's answer for Settings' chat pictures, a set or an emote's image (`chat::PictureIo`, round EM) | a chooser with a chat picture | never | none | goes, least recently used first; read again for a day, then asked again |
| `plugins/<id>/` | a plugin's own cache (`Dirs::cache`) | the plugin | never | none | goes whole; kept for any run that made a plugin host (before a plugin can start) |
| `danoni/network/` | the URL importer's downloads (an HTTP replay cache) | an import | never | none | goes whole, only while no import runs here and its `.writer.lock` can be had |
| `danoni/staging/<job>/` | an import's work folder | an import | the import's end | none | goes whole while no import runs |
| `library-v1.json` | the song list of the player's folders | a scan | Options' reset | | counted, never removed: reading every folder again takes minutes |

**The rule.** At the start (on the thread `ddi-cache`, after the
settings are read; the window never waits for it), after a share, a
movie or an import is written (those written close together, a room's
songs downloaded one after another, answered by one pass once a second
passes without another, four at most after the first,
`cache::gather_written`), and when the cap changes (desktop's store
follows the stored settings, `cache::follow_settings`, so Options' Reset
of the experimental settings counts too): where the kinds above take
more than the cap, units go least recently used first (the newest
time a file in them was written; a use leaves its time, `cache::touch`:
a share's `.ddi-used`, a movie's or a preview's file), never one in use
(`cache::keep`, for the run: a share loaded, the plugins' caches;
`cache::hold`, while what holds it lasts: an import running, a play's or
the preview's movie, a preview made ready or playing), until
they fit or nothing more may go. Clear now is the same with a cap of
nothing. Nothing happens during a play (`cache::set_quiet`): a pass a
play starts during stops at its next unit or trash entry, and what is
left goes once the play ends.

**Safe by construction.** A unit goes by a rename into
`<cache folder>/.ddi-trash/`, decided under the lock that marks a thing
in use, so anything that starts using it marks it first and finds it
either kept or gone (and made again); the trash is emptied on the
thread. Nothing below the cache folder is followed: a kind's folder
that is a link is not read, a unit that is a link counts nothing and its
link alone goes, every folder between the cache folder and a unit must
be a folder, a link in the trash is removed as itself, and a use's
mark (`cache::touch`) is never written through a link, its time set
rather than left to the write. The movies'
and previews' own trimming removes a file only under the same lock
(`cache::remove_unless_used`). Rooms' and sources' stores emptied at the
start and when a room is left are moved aside the same way and deleted
on the thread (`cache::discard`; deleted in place by a run without the
window, or where it cannot be moved), and refused whole where a folder
on their way is a link: nothing is deleted through one.

**Another process on the same folder.** The runs that open no window
may run beside the app on its folder (`crate::instance`), and some use
its cache: `--source-check`'s plugins `plugins/`, the importer's check
`danoni/`, `--mp-bots` each bot's store in `rooms/`. Such a run says so
by a shared lock on the folder's `.ddi-users` (`cache::using`, held
until it ends; made where there is none, never opened through a link),
and every move of the app's (a pass's, Clear now's, `cache::discard`'s)
first claims the lock files on its unit's way and in it, keeping the
unit where another process holds one, and holding the claim until the
move is done, so a run that begins using a folder meanwhile waits for
it and finds the folder kept or gone (and made again). The start's
emptying of `rooms/` goes store by store, keeping a bot's. A process's
own locks never keep anything from itself. (A `.ddi-users` in a kind's
folder is no unit and counts as nothing.) On Windows a moved folder's
lock file is not told apart from a new one at the same path, so a run
beginning its use at the very moment of a move may use a folder that
went; nowhere else.

Everything that may go is made again when needed: a share read again
from the server (while it lives; an expired share cannot be played
anyway, its document is read first), a movie or preview taken out
again, a plugin's cache its own to fill (`Dirs`: the app may empty it
while no plugin of its runs), the importer's downloads fetched again (an
*offline* import of a work then has nothing to work from until it is
imported online once more). The library's list is a cache too but slow
to make again, so it is kept by its nature.

Not part of it: the chart ratings and estimates kept by chart digest
(`ddi.msd.v1`, `ddi.estimate.v1`, a record of a few dozen bytes a chart,
never trimmed) live with the settings in the configuration folder's
`storage.json`, a cache kept outside the cache folder. The web keeps no
cache of its own beyond the browser's: a room's store (IndexedDB's
`room/<store>/`) is emptied when the room is left and at the next start
once no tab has touched it for 30 minutes; shared songs are held in
memory; what else it keeps (imported songs, the play history,
announcers, the studio's drafts) is the player's own, not a cache.

## 6. Testing

- **Natively, in CI (Linux):**
  - the shared session (7.1) with a fake audio backend whose clock the
    test drives (drift, jitter, latency steps) and scripted keyboard and
    pad edges: autoplay and `auto=pad` plays of the bundled songs and the
    replay fixtures all top tier, judged again from their logs to the
    same results; calibration converging on a simulated device with a
    known latency;
  - the mixer's arithmetic (voices started on a frame, ramps, master
    smoothing, loop points) and the clock's anchor maths, with a
    simulated callback stream;
  - decoders against references: the bundled Opus songs, generated MP3,
    Vorbis, FLAC and WAV clips (the CI's `ffmpeg` job makes them and
    decodes them for comparison, as `video-check` does);
  - the library scan on a generated songs tree (packs, zips, Shift-JIS,
    missing files, shared movie folders) against the web import's
    reports for the same files; the cache's invalidation;
  - `PadTracker` fed with recorded gilrs event streams (standard and
    unmapped pads, hats as axes);
  - offscreen GPU tests (`crates/desktop/tests/*_offscreen.rs`, skipped without
    an adapter): a play's frame with the built-in arrows, Dito and a Lua
    skin, matched against the web's pixels within 2 levels, as the
    developer screen is; results and options on real data.
- **CI on Linux** installs `libasound2-dev` and `libudev-dev` (cpal and
  gilrs need them at build time; see the risks); everything else keeps
  loading its libraries at run time. CI has no sound device: the backend
  opens none and the session tests use the fake one.
- **CI on macOS and Windows** (GitHub's `macos-latest`, `windows-latest`):
  build and `cargo test -p ddi-desktop` on each, the offscreen tests
  where an adapter exists (WARP on Windows). This is the only Windows
  check available; Windows-only code paths (the WGI pad thread, WASAPI,
  IME) are kept small and covered by unit tests of their pure parts.
- **Linux locally:** `act` runs the CI jobs, `container` reproduces the
  Ubuntu build. Neither has a display, audio or a pad: for the window,
  sound, IME and controller on Linux, a Linux VM on the Mac (UTM) is the
  way, if the maintainer wants it.
- **By the maintainer:** the list under "Where it stands" at the top.
- **Not checkable here:** Windows (only CI builds and tests), dance pads
  (no pad), Linux audio latency on real hardware. Each is said in the
  step that ships it.

## 7. Steps

Each step is its own commit or a few, checked natively, in CI, and by
the maintainer on the Mac where it says. Steps 7.2–7.4 can go in parallel
with the UI core's 6.3 and 6.4; 7.5 needs 6.3's options, and the start
prompt from 6.4.

### 7.0 Measure (scratch, not committed)

Spikes in a scratch crate outside the repository (path dependencies on
the workspace, its own target folder), like ui-core's step 0:

1. **The audio clock on macOS:** cpal with our anchor against
   web-audio-api's `current_time()` sampled back to back, 60 s each at
   the default and at a 256-frame buffer: the jitter of
   `context_time − host_time` around a fitted line, the drift between
   the device and `Instant` (ppm), the reported latency.
2. **Latency by loopback** (with the maintainer, not unattended: it
   records the room and macOS asks for the microphone): a click played
   and recorded through the built-in microphone, its onset found; the
   true output plus input latency against what cpal reports (built-in
   speakers, wired headphones, Bluetooth). The answer decides whether
   calibration's default offset needs a platform constant; until then,
   calibration on the real gameplay path carries it, as on the web.
3. **Key stamps:** winit's receipt time against `NSEvent.timestamp`
   while drawing with Fifo at 60 and 120 Hz and with an artificial 10 ms
   frame: how late receipt is, and whether the monitor's pairing holds.
4. **The controller:** gilrs on macOS with the maintainer's controller:
   events a second, the stamp against receipt, buttons and axes as gilrs
   maps them.
5. **Opus:** `opus-decoder` against `ffmpeg`'s libopus decode of the four
   bundled songs (sample difference, pre-skip, speed).
6. **The module under wasmtime:** frames a second for H.264, Xvid and
   MPEG-2 local movies, against the browser's figures.

Result: a short report in this plan; D2, D4 and D8 confirmed or changed
before the steps that build on them.

#### Results (2026-10-16)

Unattended items 1, 5 and 6 on an M1 Max laptop (macOS, Rust 1.99),
scratch crate outside the repository, digital silence only. Items 2–4
wait for the maintainer (no controller was connected: gilrs saw none).

**1. The audio clock.** cpal 0.18.2 and web-audio-api 1.7.0, 60 s each,
the clock sampled about every 1.6 ms. The default device was the
**headphone jack** ("External Headphones", 44.1 kHz; nothing plugged in
is needed for the clock); the built-in speakers (48 kHz) were opened by
name for a second set. Jitter is the residual of `context_time −
host_time` around a fitted line; drift is the device against `Instant`.

| Path | Buffer | Jitter sd / max | Drift | Reported latency |
|---|---|---|---|---|
| cpal + anchor, jack | default (512) | 14 µs / 63 µs | +2.4 ppm | 14.69 ms |
| cpal + anchor, jack | 256 | 14 µs / 47 µs | +2.5 ppm | 8.89 ms |
| cpal + anchor, speakers | default (512) | 5 µs / 14 µs | +2.1 ppm | 13.67 ms |
| cpal + anchor, speakers | 256 | 2 µs / 7 µs | +1.8 ppm | 8.33 ms |
| web-audio-api `current_time()`, jack | default (`Interactive`: 128) | 0.86 ms / 1.5 ms | +2.3 ppm | 5.99 ms |
| web-audio-api `current_time()`, jack | 256 | 1.69 ms / 2.9 ms | +1.5 ppm | 8.89 ms |

- cpal's stamps (CoreAudio's `mHostTime`) are smooth to microseconds;
  `current_time()` moves in 128-frame steps (2.9 ms) and its sawtooth is
  a hundred times wider. Callbacks came at a steady 512 or 256 frames.
- **cpal's `playback` on CoreAudio over-counts.** Read in
  `host/coreaudio/macos/device.rs` and measured: `callback` is the render
  timestamp's `mHostTime`, which is not the call time but the time the
  buffer's first frame reaches the device, already a buffer plus the
  safety offset ahead of the call (measured 7.38 ms at 256 frames =
  256 + 69 frames; 13.14 ms at 512). `playback` then adds the buffer,
  the device latency and the safety offset again (`playback − callback`
  = 256 + 66 + 70 frames on the jack), and leaves out the stream latency
  (24 frames). By Apple's model the first frame is heard at `mHostTime`
  + device latency + stream latency (2.0 ms on the jack), so cpal's
  figure is 6.9 ms too late at 256 frames and 12.6 ms at 512.
  web-audio-api's `output_latency()` inherits the same figure.
- The plan's anchor (`Instant::now() − callback`, smallest over a second)
  happens to cancel that over-count on macOS, landing 0.5 ms early (the
  missing stream latency). Proposed instead for 7.2: on CoreAudio,
  `StreamInstant` is `mach_absolute_time` like `Instant`, so use
  `callback` as host time directly and add the device and stream
  latencies read from the HAL; keep the anchor for hosts whose
  `StreamInstant` has another epoch, and check WASAPI's and ALSA's
  meaning of `callback` the same way before trusting `playback` there.
  The loopback (item 2) settles what is left.

**5. Opus.** The four bundled songs (all stereo, pre-skip 312, gain 0),
against `ffmpeg` 9.0.2's libopus decode in float. `ffmpeg -c:a libopus`
decodes to 16-bit unless given `-request_sample_fmt flt`; the reference
job in section 6 must pass it.

| Decoder | Against libopus (float) | Speed (per song) |
|---|---|---|
| libopus 1.6.1 through `opus` 0.4.0 | identical (RMS 3e-8) | 450–500× real time (0.22–0.33 s) |
| `rusty-opus` 1.0.1 | within float rounding (≥ 135 dB SNR, max 0.0 LSB16) once libopus is clamped to ±1 | 280–335× (0.33–0.48 s) |
| `opus-rs` 0.1.37 | the same output as `rusty-opus`, sample for sample | 290–335× |
| `opus-decoder` 0.1.1 | 16-bit output (RMS 0.3 LSB16, 88 dB), clamped | 5–7× (16–30 s) |

- Pre-skip and length: every decoder aligns at lag 0 with 312 frames
  dropped; we end at last granule − pre-skip (RFC 7845), `ffmpeg` 312
  frames (6.5 ms) earlier.
- The Rust decoders clamp to ±1. libopus's float output overshoots on
  loud passages (peaks 1.076 in Beatucada, 1.069 in Some Things Must,
  1.006 in Into My Dream; 106, 31 and 1 samples), the only place they
  differ. At full volume the device clips the same; at lower volume the
  browsers' unclamped decode keeps those peaks. Small; noted.
- `opus-decoder` is rejected: it decodes through 16-bit and spends most
  of its time in `sincos` (twiddles recomputed on every FFT).
- **Proposed for D3:** `rusty-opus` 1.0.1 (BSD-3-Clause, no
  dependencies, bit-exact on the RFC vectors by its tests, `unsafe` only
  in SIMD kernels with scalar twins), `opus-rs` (BSD-3-Clause, identical
  output, older and more used) as the alternative. No C build:
  libopus through `opus` would need CMake and a C compiler
  (`opusic-sys`, bundled). BSD-3-Clause adds a notice to the credits.

**6. The module under wasmtime.** wasmtime 49.0.3 with `wasmtime-wasi`'s
preview 1 (the module needs nothing else), planes copied out of wasm
memory each frame. Node 26 on the same files and machine for comparison
(`video/check.mjs`; browsers measured about the same as Node before).
Generated clips are 20 s of `testsrc2`; the rest are local pack movies.

| Movie | wasmtime ms/frame (p99, max) | Node ms/frame |
|---|---|---|
| Xvid 640×360 (clip) | 0.43 (1.2, 1.6) | 0.38 |
| MPEG-2 640×360 (clip) | 0.50 (2.2, 5.4) | 0.38 |
| DivX 3 640×480 (Bad Apple, 6571 frames) | 0.45 (1.6, 6.1) | 0.36 |
| H.264 640×360 (clip) | 1.04 (1.5, 3.9) | 0.92 |
| H.264 640×360 AVI (pack, 3524 frames) | 1.41 (3.6, 20) | 1.24 |
| H.264 854×480 (clip) | 1.97 (4.7, 11) | 1.55 |
| H.264 1280×720 (clip) | 4.04 (7.0, 12) | 3.53 |
| H.264 1280×720 MP4 (pack) | 6.67 (22, 36) | 5.93 |
| H.264 1920×1080 MP4 (pack, 25 fps) | 14.5 (37, 55) | 12.6 |

- wasmtime runs at 1.1–1.3× Node's time, inside a 33 ms frame for
  everything packs ship below 1080p; 1080p H.264 averages 14.5 ms but
  peaks past a frame, which a decoder thread a few frames ahead absorbs.
- Compiling the module with Cranelift takes 0.8–1.1 s (once per run, on
  the decoder thread, or cached with `Module::serialize`); instantiating
  0.5 ms, opening a movie 3–21 ms, wasm memory 8–26 MB.
- Cost: a clean release build of wasmtime and wasmtime-wasi (default
  features) takes 84 s on 10 cores (460 s of CPU) and adds 13 MB to a
  stripped binary; trimming features is for 7.7.

**Claims checked.**
- gilrs-core 0.6.8 (gilrs 0.11.2): Windows.Gaming.Input is polled every
  8 ms (`EVENT_THREAD_SLEEP_TIME`, XInput 10 ms), and each event is
  stamped `SystemTime::now()` at the poll; the reading's `Timestamp` only
  skips unchanged readings. On macOS events are stamped in the IOKit
  callback. Confirmed.
- winit 0.30.13 and 0.31.0-beta.3 (`winit-core`'s `KeyEvent`: key, text,
  location, state, repeat, `text_with_all_modifiers`): no time. Confirmed.
- `NSEvent.timestamp`'s clock (`NSProcessInfo.systemUptime`) read
  against `CLOCK_UPTIME_RAW`, Rust's `Instant` on macOS: the same clock
  (`CLOCK_MONOTONIC_RAW`, which counts sleep, was 5 hours ahead).
  Confirmed.

**Decisions.**
- **D2 confirmed:** our mixer on cpal. Its stamps are about a hundred
  times steadier than web-audio-api's `current_time()`, and only our own
  backend can correct cpal's CoreAudio latency (7.2 does it as above);
  web-audio-api inherits the error and hides the stamp.
- **D4 confirmed:** winit still gives no key time, and the `NSEvent`
  timestamp is on `Instant`'s clock, so the monitor converts exactly.
  How late receipt is (item 3) waits for the maintainer.
- **D8 confirmed:** the module under wasmtime decodes at 1.1–1.3× the
  web's time per frame, well within budget below 1080p; build time and
  binary size are the cost, behind the `video` feature as planned.
- **D3 changed (crate only):** `rusty-opus` instead of `opus-decoder`,
  which is too slow and decodes through 16-bit. Decision 9's question
  for the web (a pure-Rust Opus decoder now matches libopus) stays open.
  Settled 2026-10-16: the web's fallback decodes Opus with the same code
  (`crates/platform/src/opus.rs`, which `decode_all` now goes through), in a
  worker fetched only when needed (PLAN.md decision 9).

### 7.1 One session for both shells

- New crate `session/` (`ddi-session`, platform-free, natively tested):
  `PlaySession` and `SessionConfig` from `crates/web/src/play.rs`, generic over
  `AudioBackend` and fed `RawInput`s; `Calibrator` and the click track
  from `crates/web/src/calibration.rs`; the backgrounds schedule and video guard
  glue from `crates/web/src/game_loop.rs`; the layers' timeline from
  `crates/web/src/stage.rs`; the `PlayFacts` a play is recorded with.
  Dependencies: `engine`, `chart`, `library`, `platform`, `ui` (settings).
- `ddi_platform::AudioBackend` extended (section 1); `WebAudio`
  implements it; `SongStore` dropped from the docs.
- `crates/web/src/select_data.rs` → `ui::state::select_data`;
  `import_song`'s core → `crates/library/src/scan.rs` (section 4).
- Checked: every web run that exists, unchanged (autoplay all top tier on
  WebGPU and WebGL2, `auto=pad`, calibration's automatic runs, plays
  recorded with the same facts, imports with the same reports), plus the
  session's native tests (section 6). Wasm size reported.

#### Done, 7.1 (2026-10-16)

- **`session/`** (`ddi-session`): `play.rs`, the play the web ran in
  `crates/web/src/play.rs` (the engine's `Player`, bindings, the quit gesture,
  autoplay and `auto=pad`, the fail's fade, a work's fades, the facts a
  play is kept with), generic over `ddi_platform::AudioBackend` and an
  `Inputs` trait (begin and poll, connected pads, interruptions, device
  changes, the test pad); `calibration.rs` (modes, chart, click track,
  generic); `backgrounds.rs` (the frame's shape, the refresh meter, the
  automatic video setting's step); `stage.rs` (a work's layers'
  timeline). The web keeps a thin wrapper (`crates/web/src/play.rs`: its
  keyboard, gamepads, touch lanes, listeners, and what the field draws).
  Nine native tests on a fake clock: autoplay all top tier at 60, 144
  and 37 fps, through a test pad, calibration converging on a late
  player (visual +30 ms, audio −20 ms), the quit gestures, an
  interruption, the click track and the chart's gaps, the frame and
  the meter.
- **`AudioBackend`** gained what the session needs (sample rate, master
  volume and its ramps, stop all, running, a buffer from PCM, the
  device's fingerprint); `WebAudio` and desktop's `Audio` implement it.
  `SongStore` is gone from the docs (PLAN.md 3.5).
- **Song select's view** of the library is `ddi_ui::state::select_view`
  (the web's `select_data.rs` keeps what only it knows: banners from
  storage, the import's panel).
- **The import's core:** `crates/library/src/scan.rs` now has its steps apart
  (`read_song`, `Reading::images_to_size` and `sized`,
  `Reading::movies`, `Reading::finish` with the files `Naming::InPlace`
  or `Naming::Stored`), so the web's `import_song` runs it on `Blob`s
  (its reads asynchronous) and desktop's `scan_song` on its folders; the
  web's own copy is gone, and so are its `identity` and `LOOSE_PACK`
  (`SongCandidate::identity`, `pack::LOOSE_PACK`) and its duplicate
  check (`scan::Duplicates`). Encrypted zip entries are left out and
  reported ("encrypted; not read"), as desktop does, instead of failing
  the song when read.
- **Checked** in Chrome (`--disable-audio-output`) against a bundle built
  before: autoplay all top tier on WebGPU and WebGL2 and through
  `auto=pad` (Beatucada, 38 taps), calibration's three automatic runs
  converging on +30 ms in one adjustment, the plays kept with the same
  records; the stills checks (opening stills, prompts, the play's
  pixels and the movie guard on generated packs) the same up to timing
  noise; an import of a folder (12 songs: four songs of two local packs, with
  background changes and movies, seven generated MP3 songs and a loose
  one) and of a zip (one song, an encrypted simfile beside it), every stored song record (ids, entries, digests, links) and file
  key and size identical, the zip's report now listing its encrypted
  entries; desktop's `every_layout_has_the_webs_ids`. Firefox and WebKit
  runs were not made (the Mac's sound was unavailable; see the report).
- **Wasm:** 6,578,792 → 6,627,052 bytes after `wasm-opt` (+48 KB),
  2,060,263 → 2,072,889 brotli (+12.6 KB), with other work landed in
  the same tree meanwhile and the MP3 fixes included.

### 7.2 Audio on desktop

- `crates/desktop/src/audio/` (stream, mixer, clock, decoder thread),
  `crates/desktop/src/clock.rs`, `decode-all` in `platform`, `[profile.desktop]`
  (D11).
- Song select on sample data plays previews; the developer screen's
  sound; the options' volume sample.
- Checked: the mixer and clock tests; the decoders against references;
  by the maintainer: previews start promptly, no clicks at the fades,
  the device changed while playing (headphones unplugged) keeps sound.

#### Done, 7.2 (2026-10-16)

Built: `crates/desktop/src/audio/` (`mod.rs` the backend and the cpal stream,
`mixer.rs`, `clock.rs`, `hal.rs`, `decoder.rs`), `crates/desktop/src/clock.rs`
(the process's epoch), `crates/desktop/src/preview.rs` (song select's
previews, the developer screen's tone), `decode-all` in `platform`
(`crates/platform/src/decode_all.rs`), `[profile.desktop]` in the workspace's
`Cargo.toml`, and the shell's wiring (`StartAudio`, song select's
`Selected`, the pulse's `BeatFn`).

- **The clock as built.** On CoreAudio a frame is heard at cpal's
  `callback` (`mHostTime`) plus the device's and its output stream's
  latency read from the HAL (`hal.rs`, read on the main thread once a
  second and when cpal reports the system moved the stream). Stream
  instants become host time through an offset measured once from the
  tightest of 16 back-to-back readings of cpal's `Stream::now()` and
  `Instant` (the same clock on macOS, so the offset is constant). The
  latency reported is the lead (how far ahead of its call a buffer
  reaches the device, the largest over the last 0.5–1 s) plus the HAL's
  latencies, so `context_time` is, at a callback's start, the first
  frame of its buffer (`currentTime`) and the engine's `heard =
  context_time − output_latency` is `mHostTime` + HAL exactly. Other
  hosts keep the plan's anchor (smallest `entry − callback` over 0.5–1
  s) with cpal's `playback` and `playback − callback` as the latency;
  WASAPI's and ALSA's meaning of `callback` is still to check. Without
  the HAL, cpal's `playback` is used. Published through a sequence lock;
  `Audio::now` returns the web's `ClockSample`.
- **Measured** in the running shell (`cargo run -- --seconds 6 --volume
  0.005`, the clock sampled every millisecond on another thread, the
  first half second dropped), M1 Max, the default output (the headphone
  jack, 44.1 kHz), a 256-frame buffer: latency **9.45 ms** (9.42–9.49)
  = a 7.41 ms lead + 90 frames from the HAL (66 device + 24 stream,
  2.04 ms), where cpal alone would say 8.89 ms from `callback` and hear
  everything 6.9 ms late; jitter of `heard − host` about a fitted line
  **sd 18–20 µs, max 31–52 µs** over four runs, dev and `desktop` profile alike (7.0's 14 µs / 47–63 µs
  on the jack); drift +1.0 to +3.3 ppm; output peak −46 dBFS at master
  0.005. The bundled preview (Some Things Must, from its start to the
  preview's end) decoded and resampled in 0.15–0.19 s.
- **The mixer** (`mixer.rs`): voices of `Arc<Pcm>` (interleaved, mono or
  stereo; 5.1 folded as Web Audio does) started on an output frame (a
  start already past plays at once from its offset, Web Audio's rule),
  each with a gain that follows `Set`, `Hold`, linear `Ramp` and
  `Target` events (`AudioParam`'s, sample-accurate), a master with the
  same events (`set_master_volume` is the web's 15 ms target,
  `master_ramp(to, at, seconds)` and `master_set_at` the fades), stops
  on a frame or at once with a 5 ms fade (the web stops dead; a click
  is not worth it), linear interpolation only if a stream reopened at
  another rate. 64 voices, 16 events a gain, two `rtrb` rings of 256
  (commands in, finished voices out to be dropped on the main thread);
  the callback neither locks nor allocates. Deviation from Web Audio,
  on purpose: a ramp with nothing pending before it starts when it is
  scheduled, not at the last event's time.
- **`Audio`** implements `AudioBackend` (`now`, `play`, `stop`,
  `set_volume`, `duration`) and has, as inherent methods under the
  names section 1 gives them, `sample_rate`, `set_master_volume`,
  `master_ramp`, `stop_all`, `running`, `buffer_from_pcm` (resampled to
  the device's rate) and `fingerprint` (`audio:<host>:<device>:<rate>:<5 ms
  bucket>`, labelled with the device's name), so 7.1's grown trait is a
  move of signatures. Also `status_line` (with the output's peak, the
  web's meter) and `ClockProbe` for measurements. Without a device the
  clock is the host's and nothing sounds (CI).
- **Device changes.** macOS: cpal's default-output stream follows the
  system's default itself (`DeviceChanged`); the HAL's latencies and
  the name are read again. Elsewhere, and when the stream fails, it is
  opened again on the new default within a second, its timeline going
  on from where the old one was; sounds playing then stop (a preview
  starts again on its next loop). Not exercised unattended (no
  unplugging).
- **Decoding** (`decode-all`): Symphonia's readers (MP3, Ogg, FLAC, WAV,
  AIFF; ID3 and APE tags skipped) and decoders, Ogg Opus through
  `rusty-opus` (pre-skip dropped, ended at the last granule, the
  header's gain applied; mapping family 0 only, which every simfile
  uses), a `Range` to stop early, and `resample_interleaved` (rubato's FFT
  resampler over the whole clip, its delay trimmed). The decoder thread
  reads the file, decodes to the end of what is asked, drops what is
  before its start, resamples once and hands back a `Sound`; a newer
  job replaces any waiting, a panic fails its job only. Checked: the
  four bundled songs against libopus's float decode (`ffmpeg 9.0.2 -c:a
  libopus -request_sample_fmt flt`, libopus 1.6.1) above 120 dB SNR
  and within 1e-4 once libopus is clamped to ±1 (`rusty-opus` clamps
  inside its decode and has no unclamped output, so loud masters'
  peaks above 1 stay clipped: the 7.0 note stands); our length ends at
  the granule, ffmpeg's 312 frames earlier. FLAC and WAV lossless,
  Vorbis identical to the web's fallback, resampling keeping pitch,
  phase and length.
- **MP3 as StepMania 5.1 decodes it (D9).** Read in `RageSoundReader_MP3.cpp`
  (libmad): no encoder delay or padding trimmed, a first frame holding a
  `Xing` tag skipped, one holding an `Info` tag decoded as audio (a
  frame of silence) "so we match DWI sync" as BASS does, frames whose
  bit reservoir is missing played as silence. Built as Symphonia
  without gapless trimming, plus 1152 (MPEG-1; 576 for MPEG-2/2.5)
  frames of silence when the first frame holds `Info` (or `VBRI`, which
  StepMania's `xing_parse` does not know), plus silence of a packet's
  length for packets that fail. Checked sample for sample against
  FFmpeg's untrimmed decode (`-flags2 +skip_manual`, which drops the tag
  frame as Symphonia does) on generated fixtures with an `Info` tag, a
  `Xing` tag and none, and the shift against a gapless decode: +2257
  frames with LAME's `Info` (1152 + 576 + 529), +1105 with `Xing`, 0
  without. Local MP3s (`~/Music/Simfiles`, 219 files, scanned locally
  only): 203 have no tag frame (decoded as browsers do), 13 a LAME
  `Info` tag (2257 frames, 51 ms at 44.1 kHz later than a browser's
  decode; checked on one by decoding), 2 a LAME `Xing` tag (1105
  frames, 25 ms), 1 no frame in its first 64 KB (an `Info` file behind
  a large ID3 tag, found by the stricter scan since). That was the data
  for the web's separate question, settled the same day: the web now
  lines MP3s up with StepMania's decode too (PLAN.md decision 46), and
  the MP3 decoder is `ddi_platform::decode`'s, shared by both shells.
- **Previews** as the web's (300 ms settle, `#SAMPLESTART` for
  `#SAMPLELENGTH`, 12 s when none and 30 s at most, 0.5 s fades, again
  0.6 s after it ends), with no gesture needed, decoded from the file's
  start to the preview's end and cut (exact, and 0.2 s for a bundled
  song; seeking is for later if long songs make it slow). The pulse
  reads the heard position from the clock (`Player::beat`); the shell
  draws a frame when the first sample is heard. Sample data's made-up
  songs have no music and pulse by their BPM. The developer screen's
  sound is the web's tone (880 Hz, 0.2 s, −14 dBFS) through the master.
  The options' volume sample: `Player::sample(song, play, volume)` and
  `Player::set_volume` are ready; desktop's options run on sample data
  with no platform yet, so it waits for the options screen's desktop
  shell.
- **`[profile.desktop]`** inherits `release` with `opt-level = 3` and
  `panic = "unwind"`; `cargo run --profile desktop` (AGENTS.md). A clean
  build takes about 5 minutes (fat LTO, one codegen unit), 1.5 minutes
  after a change.
- **Linux:** CI's test job installs `libasound2-dev` (and `ffmpeg` for the
  references); AGENTS.md says so. Checked in a Debian 13 container (`rust:1`,
  Rust 1.99, through `container`): `ddi-desktop` builds against ALSA and
  its tests pass (no sound device there: the backend runs silent), and
  `decode-all`'s pass; libopus 1.5.2 there decodes Sweeteners 86 dB from
  1.4 (Ubuntu 24.04, CI's) and 1.6.1, which agree with `rusty-opus`
  above 135 dB, so the reference test's bar is 80 dB and 2e-4. Not run:
  sound on a Linux machine.
- **Not checked here:** Windows (WASAPI's `callback`, only CI will build
  it), Linux's timing on real hardware, the loopback (7.0 item 2), and
  by ear: previews starting promptly, no clicks at the fades or stops,
  headphones unplugged while one plays.

**After review (2026-10-16).** An independent review's findings, fixed:

- **Underruns no longer reopen the stream.** cpal reports `Xrun` on
  CoreAudio overloads and on WASAPI, ALSA and PipeWire; only
  `DeviceNotAvailable`, `StreamInvalidated`, `HostUnavailable` and
  `BackendError` reopen it now. Underruns are counted (`Audio::xruns`,
  across reopens, in the status line) for 7.5 to flag a play;
  `RealtimeDenied` and the rest are ignored.
- **One timeline across reopens and without a device.** A new stream's
  clock is seeded from the old timeline and its first reading's frames
  renumbered so heard time goes on from it; with no stream the last
  timeline is extrapolated (a silent backend's starts at 0). Measured
  with the reviewer's harness: no step back in a `SongClock`'s song
  time across a forced reopen, `context_time` never 0 again (reopen
  takes 13–57 ms on the Mac).
- **The mixer:** a voice stopped (or `stop_all`) before it sounds is
  handed back at once (it played 5 ms at full gain); a `Target` snaps
  to its value and ends when within 1e-6 or when a step no longer moves
  an `f32` (0.8 → 0.5 stalled at 0.500021, 0 went subnormal), and the
  callback sets FTZ/DAZ on x86-64 (checked by compiling for it in a
  container); gains are cleaned at the API and in every event (finite,
  0 to 8).
- **Retry without a device:** the player wakes the loop once a second
  whatever the stream's state, so a gone device is opened again.
- **The fingerprint** is `None` until sound runs and buckets the
  stream's nominal latency (on CoreAudio the stream's buffer, the
  safety offset and the HAL's latencies; elsewhere `playback −
  callback`), so a device near a bucket's edge cannot flip profiles.
- **No voice freed on the audio thread:** the return ring holds every
  voice that can exist (commands, mixer) and is emptied before each
  command; a voice it had no room for would be leaked and counted, not
  freed.
- **Decoding:** an Ogg stream (Vorbis, Opus) ends at its last whole page
  (garbage after it no longer fails the probe); container errors are
  read past (32 in a row end the stream there); audio the reader drops
  (a corrupt FLAC frame, an Ogg page with a bad CRC) comes back as
  silence of its length from the packets' times, and FLAC and PCM are
  padded to their header's length, so later audio stays in time (the
  reviewer's corruption harness: every damaged FLAC, Opus and Vorbis
  case keeps its length; a 200-byte-flipped Ogg still fails its
  headers). MP3 is found as StepMania does, through up to 32 KB of junk
  (its 25,000-byte limit, checked as its 16 KB buffer runs dry) and
  past every ID3v2 tag met on the way, and fails past that ("Can't find
  data"); the probe no longer has to recognise the start, and a WAV of
  format 0x55 is read as the MP3 it holds.
- **Memory:** a decode keeps only its range (`Range::from`: frames
  before it dropped as they come) and resamples straight into the
  interleaved buffer the mixer plays: the decoded part and the result
  at most, not four copies. The reviewer's 500 preview switches peaked
  at 220 MB RSS (it saw 0.5–1.3 GB), 92 KB live after closing.
- **Tests added** for each: errors' kinds, the timeline across a forced
  reopen (with the Mac's device, and without), voices stopped before
  sounding, cleaned gains and arriving targets, the Opus output gain
  (−6 dB set in the header, −6.000 dB measured), ranges, garbage around
  Ogg and MP3, a corrupt FLAC frame.
- **Left as it is, with its alternative written down:** WASAPI's and
  ALSA's instants are on `Instant`'s clock too, so `Timebase::Host` with
  a measured offset may be exact there as well; the anchor stays until
  a check on such a machine logs `Stream::now()` against `Instant` and
  what `callback` means there (`audio/clock.rs`).

### 7.3 The library on disk

- Song folders in the settings, the scan thread and cache, zips in place,
  bundled songs from `assets/`, noteskins from `NoteSkins/` and the
  bundled index, the history in the data folder (`dirs`).
- Song select on the real library (`Feed`), with bests; previews from
  disk; Options lists the folders.
- Checked: the scan tests; the local library scanned and cached (times
  reported); by the maintainer: their folder added, a pack zip, packs
  removed and read again.

Done, 7.3 (2026-10-16):

- **Shared building** (`crates/library/src/scan.rs`): `scan_song` is the
  platform-free part of the web's `import_song` (parse, notes and
  warnings, `resolve_assets`, `classify_images` from image headers,
  movies sniffed, missing files, `summarize`, the chart digests) over a
  `Reader` (read, read a range); `scan_root` builds a listing's songs.
  It follows the web's import where they differed: songs at an import's
  root are named by their simfile (`SongCandidate::identity`, with
  `pack::LOOSE_PACK`, both now in `ddi_library::pack` for the web to
  call in 7.1), a second song folder with the same pack and folder
  names is reported and left out (`scan::Duplicates`), scripted
  background animations get the web's notes; zip names are sorted as
  the web sorts its paths; a movie read in place counts as kept
  (`VideoRef::stored`), as in the web's linked import. Encrypted zip
  entries are reported and skipped on desktop (the web lists them,
  then fails to read them). The web's import is not moved onto it yet
  (7.1), so the two copies must agree until then; the ids and digests
  below say they do.
- **Logical paths** (2026-10-17): `ddi_library::path::{RelPath,
  RelPathBuf}` carry manifest filenames, scan candidates and reader paths.
  They preserve the original text, ordering, hashes and plain-string JSON;
  only `to_path(base)` converts to an OS path, component by component,
  rejecting lexical escape above the base. The local wrapper keeps those
  exact string semantics and a fallible conversion without another
  dependency; it has no `AsRef<Path>` or implicit string dereference.
  This is lexical validation, not a symlink sandbox. The separator test
  runs on every OS and Windows clippy checks the consumers. The existing
  `every_layout_has_the_webs_ids` passes; a before/after scan of 26 local
  songs in seven roots produced identical cache bytes and source listings.
  A fresh Chrome import of the same scratch corpus produced identical
  IndexedDB JSON strings (only import timestamps removed), ids, digests,
  keys and 119 stored-file hashes. Firefox also imported the two synthetic
  ZIP layouts. No cache or IndexedDB migration is needed.
- **Folders** (`crates/desktop/src/library/`): `ddi.desktop.folders.v1` in
  desktop's storage (the web's settings untouched); each is a StepMania
  root (`Songs/`, with `RandomMovies/` and `SongMovies/` as the shared
  folders and `NoteSkins/` for skins), a songs folder, one pack, or a
  zip; zips lying in a songs folder are packs of their own. Each root's
  files are named as the web names the same folder or zip picked for an
  import (the folder's name first; a zip's entries under its name, a
  zip in a songs folder under the folder's), so packs, ids and titles
  come out the same in every layout: a pack whose name has a dot, a
  StepMania root's loose songs, a folder that is itself a song, a zip
  with one song at its root (`every_layout_has_the_webs_ids`). File
  names are compared as bytes: Chrome and Firefox give a folder's and a
  zip's NFD names as they are on disk, as desktop reads them (measured),
  so no normalisation is applied (it would change existing web ids).
  `files.rs` walks a folder as `pack` lists files (six levels, ignored
  names skipped, symbolic links never walked twice) and reads zips in
  place through `ddi_library::zip` (the central directory, then each
  entry by a seek, a range of one by a seek or by inflating only as far
  as the range; legacy names decoded as the web does, Shift-JIS by
  `encoding_rs`). Links are followed only inside the root, a folder
  reached both as itself and through a link is walked as itself, names
  that are not Unicode are reported. The first folder holding a pack
  wins; the others are reported. `--songs <dir>` adds a folder for a run; `--sample` shows
  the sample data instead.
- **Scan and cache:** a thread of its own; `library-v1.json` in the
  cache folder (`dirs::cache_dir()/DitoDitoInfinito`) keeps, per root,
  its songs with a hash of each song folder's listing (names, sizes,
  times, hashed over the song's own sorted range), a zip's size and
  time, and the folders that failed (tried again when their listing
  changes); each song is read with its pack's files only. At start the
  cache's list (of the folders listed now) shows at once; the scan then
  parses only what changed and song select's `Feed` follows. A newer
  scan stops an older one, which never saves. A folder that is not
  there (an unplugged drive) keeps its cached songs for its return.
  "Read again" reads that pack whole (song select's Manage) or every
  folder (Options).
- **Song select on the library** (`crates/desktop/src/songs.rs`): the bundled
  songs first, then the library by pack, through
  `ddi_ui::state::select_view` (the web's `select_data` logic in
  `ui::state`, D1; the web adopts it in 7.1), with bests from the
  history; previews from the music's path (a zip's music extracted
  once into `previews/` in the cache folder); banners and backgrounds
  by path, a zip's as `zip:<zip>!<entry>` through `crate::images`;
  "Add songs" opens the system's folder or zip picker (rfd; files
  other than zips are reported); removing a pack or a song hides it
  (`ddi.desktop.hidden.v1`), files untouched, until the folder is added
  or the pack read again. A library song's preview is made ready on a
  thread (its simfile read, a zip's music extracted once into
  `previews/`, written whole then renamed, named by the zip's size and
  time, the folder kept to 64 files).
- **Options:** a "Songs" section lists the folders with Remove, Add…
  and Read again, and what the last scan found
  (`OptionsPlatform::add_folder`, `remove_folder`, `rescan`, default
  no-ops on the web); its reset forgets the folders, what was hidden and
  the cache (in desktop's words: nothing in the folders is deleted); the
  noteskins of the folders' `NoteSkins/` (walked on a thread) and the
  bundled index are listed with the web's keys
  (`crates/desktop/src/library/noteskins.rs`; drawn natively from phase 9:
  the field preview keeps the built-in arrows until then); the play
  history exports as JSON lines to a file the player picks.
- **History** in the data folder (`crates/desktop/src/history.rs`, D10):
  `~/Library/Application Support/DitoDitoInfinito/plays` on macOS,
  `%APPDATA%\DitoDitoInfinito\plays` on Windows,
  `~/.local/share/ditoditoinfinito/plays` on Linux, where plays kept in
  the config folder before are moved before anything records: the
  folder renamed, or file by file (each removed once copied, never over
  a newer file), what is left said on the console. Plays judged by an
  older judge are worked out again as on the web (2026-10-20,
  `history::Rework` over the shared `Reworker`; `play-history.md`,
  "Re-working on both shells"): charts read, plays judged and summaries
  written on the history's thread, the summaries in memory set on the
  event loop's, song select's bests following.
- **Measured** on the local library (`~/Music/Simfiles`, local only,
  `--profile desktop`): 1,305 songs from 1,332 simfiles (27 without
  their music, reported); a full scan 1.6 s (4.9–5.7 s before the
  per-song ranges); the cache 2.1 MB; a start with the cache lists the
  songs in 7–11 ms and its scan takes 110–230 ms, nothing parsed.
  Synthetic: 8,000 songs in 80 packs scan in 1.6–3.0 s (61 s before),
  640 ms from the cache.
- **Ids:** two local packs imported on the web (folder input, a fresh
  Chrome profile) and the same pack zipped: the same 12 ids and chart
  digests on both shells for each; bundled songs keep their folder
  names.
- **Not yet:** drawing a folder's noteskins (phase 9). The first
  start's offer came with 7.8.

### 7.4 Input on desktop

- `DesktopKeyboard` with receipt stamps and the macOS `NSEvent` monitor;
  `crates/desktop/src/pads.rs` (gilrs thread, `PadTracker`, ids and standard
  numbering); menu input by pad; the bind flow and bindings on 6.3's
  options screen.
- Checked: the tracker tests with recorded streams; a fake pad source
  (`--auto=pad`); by the maintainer: song select and options by
  controller, binding the controller's buttons.

Done, 7.4 (2026-10-16):

- **Keys** (`crates/desktop/src/keyboard.rs`): `Stamps` pairs winit's
  `KeyboardInput` with the OS's stamp of the same key code (winit's
  `to_scancode`, macOS's virtual key code; a key winit cannot name by
  the OS's own code, macOS's ISO § key, 0x0a, as winit's `Backquote`),
  direction and repeat: of the stamps of that key and direction before
  its next stamp the other way, the newest (the older ones were never
  delivered: a key an input method or a system panel took, a doubled
  call), the older dropped; a key without one (another platform, a
  stamp gone stale after a second, one more than 2 ms in the future)
  is stamped on receipt. On macOS
  the `NSEvent` local monitor (objc2-app-kit, key down and up; modifier
  keys' `FlagsChanged` are not monitored and stamp on receipt) queues
  each event's `timestamp`, converted to host time by reading
  `CLOCK_UPTIME_RAW` (`clock_gettime_nsec_np`) and the host clock back
  to back, and hands the event on unchanged. `DesktopKeyboard` is the
  play's `InputSource` (physical codes, repeats and doubles dropped,
  everything released on `Focused(false)`), kept from 7.5 on; menus get
  the stamped time already. The shell's UI times are the host clock's
  now (`crate::clock`), so keys, pads and audio share one.
- **Controllers** (`crates/desktop/src/pads.rs`): gilrs 0.11.2 with its filters
  off on a thread of its own, blocking in `next_event_blocking`; each
  report becomes `PadEvent`s, read as one snapshot by the pad's
  `PadTracker` (the d-pad's two buttons of one hat change are one
  reading, so their stamp is trusted), the stamp from gilrs's
  `SystemTime` through `SystemTime::now()` and the host clock read
  together. Ids `<name> (Vendor: vvvv Product: pppp)`; pads SDL's
  mappings know, or (Linux, Windows) mapped by their driver with a
  gamepad's buttons (Linux: `BTN_GAMEPAD` in sysfs' capabilities), by
  the W3C numbers, buttons the standard does not name from 17 on (by
  their raw index); gilrs 0.11 calls every unmapped pad `Driver`, so on
  macOS any other HID joystick, as a dance pad, reads raw. Pads there
  before gilrs started get their `Connected` from `gamepads()`, a pad
  first seen through an event is made then, and a pad connected again
  in its slot lets go of what it held. Mapped pads by the W3C numbers, the d-pad's axes
  (macOS's hat) as buttons 12–15, the sticks' y turned down; unmapped
  ones by their raw codes, in ascending order and the same each time
  (macOS: the button page's usages from 1, the generic desktop's axes
  from X, so the hat is axes 9 and 10 as browsers number it; Linux:
  `BTN_*` from `BTN_MISC`, `ABS_*` codes; Windows: the raw indices),
  hats as two axes. Edges go to the main thread over a channel and wake
  the loop through an `EventLoopProxy`; a pad unplugged releases what
  it held.
- **Menus by pad on every screen** (`crates/desktop/src/input.rs`): edges
  through `ControlBindings::menu_input` (the options' bindings as
  edited, else the stored ones) as `UiEvent::Menu`, a gesture always;
  while a screen binds (`Ui::wants_raw`), as `UiEvent::Raw`, decided
  for each edge once the one before was handled (the press that opens
  the bind flow sends the next ones raw).
- **Options on desktop** (`crates/desktop/src/options.rs`): `--screen options`
  is the theme's options on the stored settings through
  `options_shell` (the API unchanged), `OptionsPlatform` on desktop: the
  volume sample on the preview player, the controllers connected and
  what each holds (the bind flow's), the settings as edited for the
  field preview and the menus, Back to the songs. Export, removal,
  calibration and the demo wait for 7.3, 7.5 and 7.6.
- **Fake pad:** `--fake-pad "1.0:13+,1.1:13-"` (seconds, W3C button,
  pressed) plays a standard pad through the same thread, hub and
  routing; `Pads::fake` does in tests.
- **Linux:** gilrs links libudev: CI installs `libudev-dev` beside
  ALSA's headers; AGENTS.md says so. Checked in a container (`rust:1`,
  Debian, with `libasound2-dev` and `libudev-dev`): the desktop crate
  and its tests build, the keyboard and pad tests pass.
- **Checked:** keyboard pairing on recorded macOS streams (a roll, a
  repeat, stale, missing and future stamps), the conversion of a stamp
  onto the host clock; the hub on recorded standard and unmapped
  streams (W3C numbers, the d-pad's hat, stick hysteresis, a stamp from
  the future falling back to receipt, an unplugged pad); gilrs's own
  events through `button_event` and `axis_events`; the bind flow on
  desktop's options driven by the fake pad (`crates/desktop/tests/bind_flow.rs`:
  the pad moves down the rows as a menu, opens its own row's bind flow
  with A, binds its d-pad, Start and Back, and the stored bindings have
  them); 4-second windowed runs with gilrs (no controller connected:
  none seen, the monitor installed) and with the fake pad driving
  options (6 edges to menus). By the maintainer: a real controller in
  song select and options, binding it, and keys' stamps (the monitor's
  pairing ratio is printed at the end of a `--seconds` run).

### 7.5 Play

- `crates/desktop/src/play.rs`: the session on the desktop backend and sources,
  the play field in the painter's `External` slot, the present modes and
  pacing (D6), noteskins with Lua and SVG, backgrounds, layers, results,
  the history recorded, `--play`/`--auto`.
- Checked: offscreen frames against the web's; autoplay of every bundled
  song to its results all top tier in CI (fake audio) and on the Mac
  (real audio); `--auto=pad`; the maintainer plays by keyboard and
  controller, and compares with Firefox on the same Mac.

#### Done, 7.5 (2026-10-16)

Built in `crates/desktop/src/play/`:

- **`mod.rs`:** `Play`, the shared session (`ddi_session::play`) on the
  desktop's `Audio` and `DesktopInputs`: the shell's keyboard and pad
  edges come through a `Feed` (the keyboard's only while a play reads
  them; a window hidden for more than two seconds interrupts the play,
  as a hidden page does; a moment hidden, as macOS reports a window
  moving to or from its fullscreen Space, does not, `HIDDEN_GRACE` in
  `shell.rs`),
  `--auto=pad`'s test pad answers there too. The play is kept in the
  history at its fail or its end through `ddi_session::record`, the
  record the web now builds the same way (moved out of
  `game_canvas.rs`). Sound dropouts during the play (`Audio::xruns`) are
  a line on the results.
- **`load.rs`:** the song read on a thread from where the library has
  it (a bundled folder, a song folder, a zip in place), its music
  decoded and resampled once (`audio::decoder::sound`).
- **`view.rs`:** the play field's `Renderer` over the window's surface,
  configured plain with an sRGB view format (D6): the scene through the
  sRGB view, skins through the plain one (`SkinBlending::PlainView`); the
  backgrounds and their changes (images decoded on a thread, uploaded as
  the web uploads them), the frame's shape and the automatic video
  setting's guard (`ddi_session::backgrounds`). A surface without the
  sRGB view (Vulkan without mutable swapchain formats, wgpu's
  `SURFACE_VIEW_FORMATS`) draws the play into the plain surface itself,
  its pipelines encoding (skins blend as the scene does; `Offscreen` is
  not open to it: it needs an sRGB target): the same picture
  (`a_plain_surface_draws_the_same_play`, mean difference under 3 of
  255). The frame itself is drawn by the body both shells share
  (`ddi_shell::play_view::PlayView`, over desktop's `PlayHost`).
- **`skins.rs`:** the chosen noteskin readied natively, as the web's
  `noteskins.rs` does in two passes: bundled skins from the index,
  the song folders' `NoteSkins/` (`library::noteskins`), the Lua run by
  `ddi-noteskin`/`lunita` (the skin's Lua steps every frame in
  `NoteskinPlay::update`), PNG and the rest through `image`, SVG (Dito)
  checked and rasterised through `resvg` 0.48.1 at four times its size.
  Read on a thread (`skins::Reading`: the files, the first pass, the
  images decoded; Dito took 113 ms on the UI thread), made on the UI
  thread (`skins::build`: the Lua's VM stays where it is made); the
  prompt says it loads until then, and Options' preview lets a pick's
  read go when another comes first. A skin's Lua that stops twice is
  off for the run (`library::noteskins::lua_stopped`, the web's rule for
  bundled skins; a skin on disk can change, so it is not kept), named so
  in Options' list; a stall on the clock is not held against it.
- **`movies.rs`** (feature `video`): the web's `MovieDeck` without its
  browser path: every movie on the FFmpeg module (7.7's host), the same
  schedule rules, lead time and queue depth (since 2026-10-20 the same
  code: `ddi_session::movies::MovieSlots`, each shell bringing its
  decoders and textures).
- **The start prompt** is the UI core's (`ddi_ui::screens::prompt`,
  6.4's), as the web's play route shows it: the song, its chart and
  mods over its background in the play's frame with the field's filter
  (drawn by the 2D pass); "loading…" until the song is read and its
  skin made, "preparing audio…" until the play's sound runs (opened
  while the prompt is up, so a play starts on a running output: its
  clock, latency and device known; Start offered anyway after 3 s), on
  new devices their offsets offered first (`new_device_step`: another
  device's, calibrate now, play with defaults; not for a test or
  autoplay), an interrupted play's Retry, a test's outcome on its card.
  An offscreen picture of desktop's prompt against the web's play route
  for the same chart differs in 0.8 % of its pixels (the focus ring,
  text edges).
- **`host.rs`:** the shell's side: song select's call (`SelectCall` and
  its `PlayFn`; `Songs` keeps whether plays autoplay, `--auto`), the
  prompt while the song is read, the play, the theme's
  results with retry (the prompt again) and the song list.
- **The shell:** a play's keys and pads go to it, not to the menus;
  play mode (the keys read, the present mode) follows the play after
  each poll and each frame (a play ends inside a frame), the keyboard's
  queue dropped at each change (`play_mode.rs`); frames run
  continuously while the play is up, and the prompt asks for one when
  it changes; in play
  the surface presents Mailbox where it has it, else Fifo, with one
  frame in flight, and back to AutoVsync after. `--play SONG [--chart N]
  [--auto | --auto=pad]` opens a chart's prompt at once; `--silent`
  opens no sound device (`audio::set_headless`: every `Audio::new` is
  `Audio::headless`, which runs on the host clock, silent, with no
  latency).
- **A fix in `render`:** the HUD's text (`TextPipeline`) now uses only
  the embedded font, as on the web: on desktop cosmic-text matched a
  system face ("System Font" on macOS) even for the embedded family's
  name, so the HUD differed from the web's (the field preview's too).

Checked, with no sound device (CoreAudio is off limits for now) and no
window (the display is asleep):

- `crates/desktop/tests/play.rs`: every playable chart of the four bundled
  songs autoplayed on a fake clock at 60 and 144 frames a second, all
  top tier, no hold let go, kept once in the history; Beatucada through
  the test pad, the same tally.
- **Against the web:** five charts (Beatucada's Challenge and double,
  Into My Dream's Challenge, Some Things Must's pump double, Sweeteners'
  Hard) autoplayed in Chrome (`--disable-audio-output`) and here: the
  same presses and releases in the same order, judged times at most
  47–56 µs apart (the web's estimate of its audio clock), and each log
  judged again under the web's record (its ruleset and options): the
  same judgement for every note, the same tally, money and EX score
  (`the_same_judgements_as_the_web`, `DDI_WEB_PLAYS`).
- `play_offscreen.rs` on the Mac's GPU: the prompt's picture, then a
  frame 12 s into Beatucada's Challenge with Dito (SVG), Delta (Lua) and
  the built-in arrows: receptors, notes, the background, the skin
  loaded. Against Chrome's screenshot of the same chart at the same
  second at 1280×720: the background, the field's filter, the receptors
  and the HUD's corner (the score) are identical (mean 0.29 levels over
  the frame, 99% of pixels within 1); what differs is the judgement's
  animation phase (the frames are 0.1 s apart) and the web's DOM "back"
  link.
- `play_flow.rs`: song select's call, the prompt, Enter, the play drawn
  every frame to its end, the results, kept once, R retries (the
  prompt), Escape goes back to song select.
- `play_movie.rs` (feature `video`): a song folder made with FFmpeg's
  test pattern as its `#BGCHANGES` movie, listed by the scan and played:
  the module compiled, 180 frames decoded, 217 shown (it loops), none
  late.

With sound (once CoreAudio was back): Beatucada's Beginner autoplayed
on the Mac's output in real time at master volume 0.005 (peak −47.8
dBFS), all top tier, no late edge, no dropout; the clock over the play
read 9.43 ms of latency (9.41–9.46), jitter 13.0 µs (σ; 25.8 µs at
most), drift +5.2 ppm (`a_play_on_the_sound_device`,
`DDI_AUDIO_DEVICE_TESTS=1`). Windowed runs (`--play SONG --auto
--start`, `DDI_HOME` in a scratch folder) draw about 115 frames a
second, but with the display asleep macOS reports the window covered
and the play stops as a hidden page's does, so whole windowed plays
wait for the maintainer.

After the maintainer's first look:

- **`DDI_HOME`** (`crates/desktop/src/paths.rs`): the configuration, data and
  cache folders move under it; every agent's and test's run sets it
  (AGENTS.md, the verify skill), so no run writes the player's
  `storage.json` again.
- **No test reaches the player's folders** (2026-11-28): a plain
  `cargo test -p ddi-desktop` without `DDI_HOME` had about twenty tests
  (the chat's global demo, the announcers' and the shell's unit tests,
  the start menu's, the rooms' and the announcer flows) asking for the
  platform's configuration and data folders: the player's settings and
  their announcers were read. Now only the player's own run reaches
  them: `ddi_desktop::run`, the game's `main`, says it is that run first
  (`paths::players_run`; never in a build for tests, nor from an
  executable in Cargo's `deps/`, `examples/` or `build/…/out/` beside
  its `.cargo-lock`), and any other process (a test, the lib's unit
  tests, an example, the DanOni probe) without `DDI_HOME` has a home of
  its own: `<process id>-<made at>/` in the user's own folder of the
  system's temporary folder (on Unix `ddi-homes-<user id>/`, made private
  to the user and refused where it is a link or another user's; on
  Windows `ddi-homes/` in the user's own temporary folder), made once a
  process, which holds its lock file `.alive` until it ends; the homes
  whose lock is free (over a minute old) removed as one is made, on
  every system (those from before the lock files: on Unix once their
  process is gone, elsewhere once a day old). A test executable that
  says it is the player's run is refused by the guard itself
  (`tests/paths.rs`, `a_test_executable_claiming_the_players_run_is_refused`). Such a process does not look in the
  player's folders for other games' songs either (`offer::Bases::here`,
  none), and an app that does not start shows a dialog only for the
  player's run. Nothing a test has to remember: the default is the safe
  one, and the platform's folders are asked of the system in `paths.rs`
  alone (the workspace's `clippy.toml` refuses `dirs::*` and
  `std::env::home_dir` elsewhere). `tests/paths.rs` starts its binary
  again without `DDI_HOME` and checks every folder is its own home's;
  the player's runs, with or without `DDI_HOME`, are unchanged.
- **Options' field preview** readies the noteskin play would draw
  (`Settings::noteskin_for`, the pump skin for pump layouts) natively,
  shown from the next frame after a pick
  (`crates/desktop/tests/field_skin_offscreen.rs`).
- **Movies on by default:** feature `video` is ddi-desktop's default
  (`--no-default-features` builds without wasmtime; CI tests both). A
  `cargo run` finds the module in `target/video/` under any profile
  (the desktop one included); the desktop
  profile's binary is 24.5 MB with it (7.7 measured +8.4 MB for it, +6.8
  stripped). Bad Apple!! (a local pack, `--songs`, read in place)
  plays its movie: 20 s offscreen, 603 frames decoded, 595 shown, 6
  dropped, none late (`a_local_songs_movie_plays`,
  `DDI_MOVIE_SONGS=<dir>`, ignored by default).
- **`/` opens search without typing itself:** the key that starts a
  field's typing does not commit its text (`types_text` in the shell;
  `/` is the only key that opens a field).
- **The mouse pointer** hides on a key's or a pad's press and comes
  back when the mouse moves.

Not done here: the pacing by `WaitUntil` ahead of the display (frames
wait in `get_current_texture` under Fifo; not measured yet; since built
behind `--pacing late`, section 3's "Frame pacing"), WebKit
comparisons. Dancing☆Onigiri works: 7.5b.

Then, after its review (2026-10-16): play mode now ends with the play
(it stayed on, presses piling up for the next play); the play's sound
opens with the prompt (records had no devices and no latency: the
stream had not called back yet; latency facts now come from a running
output only, `ddi_session::play`); the refresh rate the OS gives stands
in until frames measure it (a first play recorded 60 Hz on a 120 Hz
display); a record's noteskin is the layout's (`noteskin_for`, both
shells) and its time whole milliseconds; a device error is logged and
a lost device made again (the window's surface and the UI's textures;
a play stops as interrupted, its prompt readies it again; results
stay), tried with `--lose-device-after S`; `--songs` folders' noteskins
are found; movies inside zips play: a stored entry read in place
(`video::MovieFile`'s range), a compressed one extracted once into the
cache folder (`movies/`, 2 GB kept, `zip::extract_to` streaming).

### 7.5b Dancing☆Onigiri works

- Desktop's library reads works where they are (pages with their
  external dos, music and back and mask images; dumps), found as the
  web's import finds them, with the same ids and entries; plays them
  with their layers, lyrics and music lined up with Chrome's decode.
- Checked: local works read in place against the web's import of the
  same folder; every chart autoplayed all top tier headless; a work
  with back and mask layers offscreen against Chrome.

#### Done, 7.5b (2026-10-16)

- **One core for both shells** (`crates/library/src/works.rs`): what the web's
  import did with a page or a dump once read, moved as 7.1 moved the
  simfiles' (`scan.rs`): a page's dos (`read_page`, then
  `Page::finish` with the external dos), a dump's (`dump_work`), the
  songs, their ids, music, layer images and the report's lines
  (`plan`), a song's entry with its charts' keys (`entry`). The web's
  import (`crates/web/src/import/danoni.rs`)
  reads the files and stores what it found, as before.
- **The library on disk** (`crates/desktop/src/library/`): each root's works
  scanned after its simfiles (read every scan: a few files each; a
  zip's kept with the zip's stamp), the page decoded in its declared
  charset (`encoding_rs`); a song's `WorkRef` says where its work is
  (page or dump, external or effective dos, music, layer images),
  kept in the cache (version 3). Works that cannot play (a key mode
  the game does not play, a dump without its dos) are reported as the
  web reports them.
- **A play** reads the work again (`play::load::read_work`, as the web
  reads its stored work), its music (a script's decoded, a dump's blob
  sniffed) lined up with Chrome's decode, its layers' images where
  they are. Previews of works too: from the start, a script's or a
  zip's music written once into the previews folder, lined up the same
  way.
- **Layers** (`crates/desktop/src/play/stage.rs`, the web's `stage.rs`): the
  contents read on a thread (images at most 2048 px, their own size in
  the stage's px; texts drawn with cosmic-text on the system's fonts as
  the web's canvas draws them, three times their size, in their color),
  their textures registered as a skin's (again after a skin replaces
  them), placed by `ddi_render::stage` on the play's timeline
  (`ddi_session::stage`).
- **Lyrics** (the renderer's `ddi_render::lyrics`): drawn by a 2D pass
  over the play (a painter of the play's view, cosmic-text with the
  bundled faces and the system's, Japanese included, read on a thread
  when the chart has lyrics), through the plain view where the surface
  has one, as the web's game loop draws them.
- **Checked:** the local corpus (`~/Music/DanOni/corpus`, read in place,
  13 works): the same 4 songs as Chrome's import of the folder (ids,
  pack, title, artist, BPM, length, layer images, every chart's layout,
  difficulty, meter, notes, digest and excessive setting); the 9
  others not read (key modes the game does not play, dumps without
  their dos); 6 charts autoplayed headless, all top tier
  (`crates/desktop/tests/works.rs`, `local_works`, with `DDI_WORKS` and
  `DDI_WEB_WORKS`). A generated work with back and mask layers (two
  images, a text, Japanese lyrics; a folder and the same as a zip): the
  same id as Chrome's import, and offscreen at 2 s against Chrome's
  frame at 2 s, 0.6 % of the pixels differing (the text's face, the
  web's back link) (`a_works_layers_show_in_play`, always run where
  there is a GPU). `ddi_library::works` has its own test.
- **A known limit, kept as the web's:** a work's id hashes its pack and
  the last part of its page's path with its music number
  (`pack::song_id`), so two works at `site/a/index.html` and
  `site/b/index.html` of one pack get the same ids and the second is
  skipped as a duplicate. Changing the id needs a migration: the play
  history, bests and song offsets are kept by id. A way: a new id from
  the whole path inside the pack, and on both shells a one-time map
  from each old id to the new one, applied to the stored records and
  settings (the web's at its next import or load, desktop's at its
  next scan), the old id kept as an alias until then.
- **After its review (2026-10-16):** a fresh checkout's tests write the
  bundled songs' and noteskins' indexes they read when missing
  (`crates/desktop/tests/common/mod.rs`; checked on a fresh copy with its own
  target folder), and CI writes them before its tests in both jobs; a
  charset label no decoder knows (`UTF-8N`) or a "replacement" one
  reads the page by what its bytes are, as the web does; text layers'
  colors are every form a canvas reads (`csscolorparser`); a page over
  8 MB is not read as a work; works are cached by their folder's
  listing, as simfile folders are (a page's music or images outside
  that folder changing does not read it again: "read again" does);
  the prompt waits for the song's pictures (5 s at most), after a lost
  device too; a bare `--calibrate` and a `--bias` that is not a number
  are errors.

### 7.6 Calibration and device profiles

- Calibration's three tests on desktop (6.4's menu), audio and display
  fingerprints from device names (section 1, section 3), the prompt for
  an uncalibrated profile, device changes flagged on the results.
- Checked: the automatic calibration runs (`--calibrate … --auto`)
  converge to the simulated and the real offsets; by the maintainer: a
  calibration on speakers and on Bluetooth headphones, kept per device.

#### Done, 7.6 (2026-10-16)

- **The tests run as plays** (`crates/desktop/src/play/`): a calibration is a
  `Request` like a song's (`Request::calibration`), its chart and click
  track generated (`load::calibration`, the session's
  `calibration::song` and `click_samples` at the output's rate), played
  through the shared session with the web's configuration
  (`SessionConfig::calibrate`, now shared: the plain chart, the
  calibration ruleset, the sound-only test's notes hidden, the
  arrows-only one muted; the field with no background and each hit's
  error shown). The autoplayer follows the physical cue as on the web
  (the session's). A test is never kept in the history.
- **Its outcome** is the start prompt's card, as on the web
  (`ddi_session::calibration::card`, the web's `calibration_card`
  shared): what was measured, the offsets in effect, the devices, a
  device change during the test; save (to the device's profile, else
  the default), the guided flow's next, again, done. Done (and Escape,
  and leaving a test's prompt or quitting it) opens the menu again; the
  last step's done goes back to the songs, as the web's.
- **Calibration's menu** (`crates/desktop/src/calibrate.rs`): 6.4's page, from
  song select's Calibrate link and Options' Calibrate button, its tests
  started through the library's play call (the menu closes, the test's
  prompt comes), Options in its place, the reset asked first.
- **Devices** (`crates/desktop/src/devices.rs`): the audio path's fingerprint
  (the output's host, device, rate and nominal latency in 5 ms buckets,
  7.2) and the display's (`display:<monitor>:<w>x<h>@<scale>`, the
  refresh rate left out), looked at every second; the web's notices in
  the scene as the UI core's chrome (`NoticeBar`: "First time here?",
  "New audio path: …", the devices' line for five seconds), with their
  actions (calibrate opens the menu, use defaults, another device's
  offset, later, which holds for those devices); none over a play, its
  prompt or results, or calibration's pages: the prompt offers a new
  device's offsets itself before a play (its `NewDevice` step, as the
  web's). A play starts on the devices seen, touched in the settings
  (new ones at the default offsets when the prompt did not ask: a test,
  an autoplay), and a change during it is flagged on its results. `--silent` has no audio path: plays take the defaults.
- **CLI:** `--calibrate visual|audio|combined [--auto] [--bias MS]
  [--start]`; a timed run's last lines say the devices and the notice.
- **Checked:** headless on a fake clock (`crates/desktop/tests/calibration.rs`):
  every test reads a 30 ms late autoplayer as +30 ms, and saving the
  sound-only and arrows-only tests' results brings offsets set 40 and
  25 ms off back to 0 ± 4 ms, the check then reading nothing to change;
  the window's flow offscreen (`calibration_flow.rs`: the menu, the
  arrows-only test's prompt and play, its card's Save as the visual
  offset, next, Escape back to the menu); the watcher's notices
  (`devices::tests`). On this Mac's headphones at volume 0.003 the
  sound-only test autoplayed converged at +0.0 ms in 20 hits (the
  latency the clock reports is the one heard); a fresh profile showed
  "New audio path: External Headphones · 44.1 kHz · ~9 ms output
  latency. New display: …".

Not done here: a calibration by hand on speakers and Bluetooth (the
maintainer's).

Then, after its review (2026-10-16): a skin in the settings' song
folders is found when read on its thread (the folders are taken on the
caller's: the settings are a thread's; `crates/desktop/tests/skins.rs`); a
compressed movie inflates whatever its ratio (never miniz's `Finish`,
which wanted the rest of the output at once: 11 of 313 local movies;
a stream cut short is an error); two loads of a zipped movie extract it
side by side (parts of their own, the first one's kept), a load let go
gives its extraction up, a movie larger than the cache is not
extracted, parts left by an earlier run go at the start
(`zip_movies.rs`); a lost device reads the song's pictures again and the
prompt waits for them, and Retry after an interruption brings the
prompt's Start back (and its new-device step) rather than playing at
once (`play_recover.rs`); a record keeps the autoplayer's bias; the
web's `__DDI_MP3` says when the built-in decoder decoded the MP3; a
work's preview keeps Chrome's decode when its chart does not load.
Audio profiles match desktop's ids within 10 ms too (the web's rule, on
host, device and rate), and the watcher says nothing when only the
bucket moves; it reads the play's output while one runs, and the play's
output is kept between frames (voices given back; opened again, the
play stops as interrupted). The prompt's "preparing audio…" is looked at
every 15 ms. A misspelt `--calibrate` mode is an error. `just test`
writes the bundled songs' and noteskins' indexes first.

### 7.7 Video

- `crates/desktop/src/video.rs` on wasmtime (feature `video`), the module found
  as section 3 says, the YUV path, the automatic setting's guard.
- Checked: the module's frames against the web's on generated clips
  (`video-check`'s references), a local pack with movies played all top
  tier with no frame late; a build without the module.

#### Done, 7.7 groundwork (2026-10-16)

What play (7.5) plugs in, behind ddi-desktop's `video` feature (off by
default until then): `crates/desktop/src/video.rs`, its unit tests in
`crates/desktop/src/video/tests.rs`, `crates/desktop/tests/video.rs`, and
`--video-check FILE [--reference REF.yuv] [--frames]` (run with
`--features ddi-desktop/video`).

- **The host.** `VideoHost` (`VideoBackend`, its source a path) runs the
  FFmpeg module on one decoder thread, shared by every movie
  (`VideoHost::shared`, as the web shares its worker), and `DesktopVideo`
  is `VideoDecoder`. It mirrors `crates/web/src/web/video_worker.js` and
  `crates/web/src/web/video.rs` call for call: the module's 20 WASI calls are
  ours (no `wasmtime-wasi`), over the movie files with the worker's
  64 KiB read-ahead and names (`/v/<id>.<ext>`), everything else refused;
  messages in order (open, seek, want, close, probe, recycle, load);
  frames only on `want`, so `MovieTrack` sets the queue's depth; a seek's
  generation cancelling older wants and frames; the end once until the
  next seek, with `ddi_last_time`; 50 broken frames fail a movie; a trap
  fails every open movie and the next open starts a fresh instance.
  Frame buffers are recycled as on the web (`VideoHost::recycle`, eight
  kept; frames a seek or close passes over go back by themselves). The
  black-bar probe is there too (`probe`, `probe_result`, `Picture`).
- **Frames as the renderer takes them:** `VideoFrame`'s planes are what
  `Renderer::set_video_frame` reads (Y, then U and V, 8-bit 4:2:0, rows
  packed), so `video::show(renderer, device, queue, id, &frame)` passes
  them with the matrix and range; 7.5 calls `Renderer::add_video` once a
  movie is opened and `show` with `MovieTrack::update`'s frame.
- **The module and its compilation.** Found at `DDI_VIDEO_MODULE`, beside
  the executable (`video/ddivideo.wasm`), then, for an executable built
  in the workspace (any profile), the workspace's `target/video/`,
  found by walking up from the executable to its `target` folder.
  Missing, every open fails with the web's "the video decoder is not
  included in this build". Compiled with Cranelift (`OptLevel::Speed`,
  parallel) on first use or `preload()`: 0.85 s (desktop profile), 1.9
  s (dev); serialised into the cache folder (`dirs::cache_dir()`'s
  app folder, as the library's, `/video/`, or `DDI_VIDEO_CACHE`), named by the
  module's hash and size and the engine's compatibility hash, written
  aside and renamed; read back in 5 ms (wasmtime refuses a file from
  another version or config, and it is compiled again). Memory is capped
  at 1 GiB per instance (`StoreLimits`), as the module's own build caps
  it for the web.
- **Packaging, later:** ship `ddivideo.wasm` with `ddivideo.json` and
  `ddivideo.LICENSE.txt` in a `video/` folder beside the executable (or
  the bundle's resources, with `module_path` taught where), and FFmpeg's
  source tarball or an offer for it, as the site serves them (LGPL-2.1,
  the module a separate replaceable file, decision 35); the cache folder
  needs nothing.
- **Checked against the web module under Node** on all 29 clips of
  `video/clips.sh` (generated in a scratch folder; Theora skipped, this
  ffmpeg has no encoder): every frame's time and planes' CRC-32 the same
  as `video/check.mjs`'s run under Node, every clip against `ffmpeg`'s
  own decode within `clips.sh`'s bounds, and 104–124 seeks a clip (each
  frame time, mid-periods, the gap of dropped frames, the end, past it,
  and a loop back to the start) landing on the straight-through frames
  byte for byte. `crates/desktop/tests/video.rs` does the same on four clips it
  generates (Xvid, Xvid with dropped frames, MPEG-2, H.264), plus two
  movies decoded at once, a truncated file (plays what it has and ends),
  a corrupt one (fails to open, the decoder carries on), and the cache
  read back by a new host; skipped without the module or `ffmpeg`.
- **Speed** (desktop profile, M1 Max, the machine busy with other
  builds): 0.40 ms a frame for Xvid and DivX 3 640×480 (Bad Apple!!,
  6,571 frames), 1.19 ms for H.264 640×360, 1.71 ms at 854×480, 3.78 ms
  at 1280×720 (clip), 6.66 ms for a pack's 720p MP4 and 13.6 ms for a
  1080p one: 7.0's figures (0.43–0.45, 1.04–1.41, 1.97, 4.04, 6.67,
  14.5). Single frames took up to 0.5 s on the 720p and 1080p MP4s
  under that load (7.0 saw 36 and 55 ms), which a decoder thread a few
  frames ahead and `MovieTrack`'s late-frame rule absorb; to measure
  again on a quiet machine. Exact seeks within a GOP cost up to 0.7–1.4 s
  on H.264 with long GOPs, as on the web.
- **Binary size** (`--profile desktop`): 21.9 MB with `video` (18.5 MB
  stripped) against 13.6 MB without (11.7 MB): +8.4 MB, +6.8 MB stripped
  (7.0 measured +13 MB with `wasmtime-wasi` and default features).
- **Hardened after review (2026-10-16).** Every call into the module
  has a deadline (`CALL_DEADLINE`, 10 s: wasmtime's epoch interruption,
  the epoch moved every 50 ms by a ticker thread): past it the call
  traps and counts as a crash (every open movie fails, the next open
  starts a fresh instance), so a module spinning on a broken file
  cannot hold the thread. A panic while handling a message (none known)
  counts as a crash too instead of leaving the thread dead while its
  status reads `Ready`; the probe's and frames' reads from the module's
  memory are checked and the WASI calls' sums saturate. The cached
  compilation is sealed with its length and two checksums (CRC-32,
  SipHash) and checked before wasmtime runs it, so a file cut short or
  damaged recompiles instead of crashing every launch (it did, with
  SIGILL); a new compilation removes the cache's older modules and
  temporary files an hour old, and its temporary name is the process's
  own. The module may hold 32 files open (more are refused, `EMFILE`),
  a decoder message is cut at 4 KB, a later success clears a `Failed`
  status, and no build path is kept in the binary (the workspace's
  `target/video/` is found from the executable, any profile).
  `crates/desktop/src/video/tests.rs` runs a stand-in module written as text
  (`wat`, a dev-dependency) that traps, spins, opens its movie 1,000
  times, writes 64 MiB of messages with no line end, asks for files
  outside `/v` and claims a 100,000×100,000 picture; and damages and
  truncates the cache. The deadline's checks cost decode time in tight
  loops: on the clips, interleaved with the earlier build, Cinepak,
  MS Video 1 and ZMBV at 320×240 went from 0.7–1.3 to 1.3–2.9 ms a
  frame, PNG 2.2–2.9 to 2.9–4.1, H.264 at 720p 1.86–1.92 to 2.04–2.12
  (on the decoder thread, well within a frame); all 29 clips still
  decode to the same frames as under Node.
- **Not done here:** the play's wiring (7.5: `MovieTrack` per movie, the
  textures, `VideoGuard`), the probe's use in the menus, Windows (CI
  only), and the module's build on Linux and Windows hosts
  (`video/build.sh` is macOS- and Linux-tested for the web already).
- **Since:** 7.5 wired it into play (movies play, the probe frames the
  backgrounds, the feature is on by default), and its review added
  movies inside zips (a stored entry read in place, a compressed one
  extracted once into the cache).

### 7.8 Windows and Linux

- CI jobs on `macos-latest` and `windows-latest`; Linux's build-time
  libraries; the gilrs merge request (Windows polling); platform paths
  checked (`%APPDATA%`, XDG).
- Checked: CI green on all three; Linux by `act`; by hand where hardware
  allows (section 6).

Done, 7.8 (2026-10-16):

- **CI:** a `desktop` job (`.github/workflows/deploy.yml`) on
  `ubuntu-latest`, `macos-latest` and `windows-latest`, `fail-fast` off:
  `cargo test -p ddi-desktop`, then with `--features video` (wasmtime; the sandboxed helper since 2026-10-20),
  rust-cache keyed `desktop`, ALSA and udev headers on Linux. Not among
  the deploy's needs: the site does not use the desktop shell, and the
  `test` job still builds and tests it on Linux before every deploy.
  `DDI_NO_GPU=1` makes `gpu::adapter` find none, so the GPU tests skip
  as on a machine without one (runners have software or virtual
  adapters the pictures were not checked against); sound tests open a
  device only with `DDI_AUDIO_DEVICE_TESTS`.
- **Windows, checked from the Mac:** `cargo check` and `cargo clippy`
  of `ddi-desktop` and its tests for `x86_64-pc-windows-msvc` (with and
  without `video`) and `aarch64-pc-windows-msvc`: clean, nothing to fix
  in cfgs, paths or the keyboard's other-platform path (keys stamped on
  receipt). Folders: settings and plays in `%APPDATA%\DitoDitoInfinito`
  (config and data are both Roaming there), the library's cache and
  previews and the compiled video module in
  `%LOCALAPPDATA%\DitoDitoInfinito` (the video cache was the only one
  named in lower case on macOS and Windows: it follows the app folder
  now); file dialogs are rfd's native ones. Controllers: a pad mapped by
  its driver counts as standard only when Windows.Gaming.Input sees a
  `Gamepad` (XInput's and WGI's own; gilrs-core gives those a nil uuid),
  any other raw game controller (a dance pad) reads raw.
- **Linux:** the job's commands in `catthehacker/ubuntu:act-latest` (the
  image `act` uses) through `container run`: both test runs pass (58
  and 64 tests in the library, the integration tests skipping without a
  GPU). `act` itself with `socktainer` 1.5.3 stops at the first `run`
  step: its scripts never reach the container (the copy into
  `/var/run/act/workflow` leaves it empty), so the image is run
  directly.
- **The first start's offer** (D7, `crates/desktop/src/library/offer.rs`): with
  no song folder (settings and `--songs`) and no answer kept
  (`ddi.desktop.offer.v1`), the places StepMania 5, ITGmania and OutFox
  keep songs are looked at by folder names only (a folder counts with a
  `Songs` folder holding a folder): `StepMania 5`, `StepMania 5.1`,
  `StepMania 5.2`, `ITGmania` and `Project OutFox` in `~/Library/
  Application Support` (macOS) or `%APPDATA%` (Windows), Linux's
  `~/.stepmania-5.0`, `~/.stepmania-5.1`, `~/.stepmania-5.2`,
  `~/.itgmania` and `~/.project-outfox` (from StepMania 5.1's
  `MountUserFilesystems`, MIT, and the games' documentation; nothing
  from ITGmania's code), and portable installs: folders named
  StepMania…, ITGmania…, OutFox… in `/Applications`, `~/Applications`,
  `C:\Games` and Steam's `steamapps/common`. Found folders are offered
  in our theme's dialog over song select (`ddi_ui::screens::
  folders_offer`, opened through song select's `Feed::overlay`): "Add
  them" adds them as song folders (StepMania roots: their noteskins and
  movie folders come too), "No thanks" (or backing out) declines; either
  answer is kept, and Options adds and removes folders later. A `--seconds`
  run's last lines name the UI's layers (`select › folders-offer`).
  Checked: the places on made-up trees for each system, the dialog in
  the harness (it opens through the feed, "Add it" answers yes) and on
  the GPU (`crates/desktop/tests/offer_offscreen.rs`), first-start runs on a
  scratch `HOME` (offered; on this Mac also OutFox's real folders in
  `/Applications/OutFox` and `~/Library/Application Support/Project
  OutFox`, which confirm macOS's OutFox place).
- **Not done:** the gilrs merge request (Windows' 8 ms polling, stamps
  from the reading's `Timestamp`) needs the maintainer's account and a
  Windows machine to test; CI on macOS and Windows runs once this is
  pushed (only Linux could be run here).

### 7.9 Docs

- `PLAN.md` (phase 9's row, decisions for D1–D11 as settled, section 3.1
  with `session/`, the crate versions line), `AGENTS.md` (layout:
  `session/`, desktop's modules; commands: `cargo run -- --play …`, the
  desktop profile, the CI libraries), this plan's results under each step.

Done, 7.9 (2026-10-16): this plan's status at the top with what is left
and the maintainer's checks in one place; PLAN.md's phase 9 row and
decisions; AGENTS.md's desktop and web paragraphs rewritten shorter (the
details live here and in the code's docs).

## The app's opening (round DS-A)

Phase 1, 2026-12-03: measured, nothing changed yet. `DDI_START_LOG=1`
prints the start as a timeline on stderr (`src/start_log.rs`): a first
line saying the build's profile, the load average and whether this
executable (its path, size and modification time, in the cache folder's
`start-log-seen.txt`) was started before; a `context:` line (song
folders, the library's cache, the play history's files); a line a step
with its milliseconds since the process started (the system's own start
time where it gives one) and its own; the marks "first frame
presented", "first frame drawn with every image it asked for", "screens
at rest", "settled", the window shown and focused; then every frame or
turn over 20 ms in the first 10 s with its parts. Off, each call reads a
flag. `cargo run -p ddi-desktop --example start_timeline` runs the same
start without a window on an offscreen device (`ddi_desktop::prepare`,
`start_beside`; `--select-at S`, `--probe-fonts`, `--probe-audio`,
`--make-plays N`). TESTING ONLY, `DDI_START_UNFOCUSED=1` makes the
window without taking the focus (not key, the app not activated over
the one in front); macOS may then never show it, so it measures the
start up to the window and not its first present.

What it found on the `desktop` profile (Apple silicon, load 6 to 16):
from the process's start, the first frame presented at 1.2 to 1.8 s.
The largest waits: macOS showing the window after it is ready (0 to
0.9 s, wgpu giving no frame while `NSWindow.occlusionState` says
hidden, the shell idle meanwhile); Metal compiling the pipelines on the
first frame of some new builds (up to 1.2 s, mostly the field preview's
renderer, made on the start menu's first frame); the first frame's text
layout, cosmic-text matching fonts (100 to 260 ms, and as much on song
select's first frame); the play history read on the window's thread
before the window (124 to 374 ms at 3000 plays); the fonts read twice
(the painter's, 37 to 107 ms, and the lyrics' thread's, 85 to 212 ms);
the sound device looked up on the window's thread (55 to 77 ms, the
stream unmeasured); the importer hashing its bundle at every start on its
thread (about 300 MB). Phase 2 (the window first, the first frame's work
during macOS's wait, a loader in the real painter, readiness and the
reveal) waits for the maintainer's go.

Phase 2, 2026-12-03: built. The maintainer's rule: respond at once and
show that work goes on, rather than make every step cheaper; any step
may take seconds on another machine (a disk under heavy writes, a busy
CPU, a cold cache), so none sits between the launch and the loader's
first frame, and none stalls the loader once it shows.

What the start does now, in order: the data folder's lock and the
settings (the window's place, reduced motion, the language); the play
history's thread started (`history::open`, `ddi-history`: read and
parsed there, taken by the loop, `history::poll`); the small files song
select is built from (the removed songs, the bundled songs' index, the
list's place: a few milliseconds); the sound device's thread started
(`Audio::deferred`, `ddi-sound-open`: the same device opened by the same
call with the same readings, 0.6 s measured; until it is in the menus
are silent and no device profile is kept for it, and a song's preview
starts again once it is); the screens built, their entrances held
(`Ui::hold_entrances`, the start menu's title in place); the fonts'
thread (`fonts.rs`, `ddi-fonts`: the system's and the bundled faces read
once, matched for the start menu's two weights in the UI's language,
then for the text faces' weights 400 to 800, upright and italic, and the
numbers' face, so that song select's and Settings' first frames only
draw (song select's first frame took 168 to 185 ms in layout and text
before, 7 to 23 ms after; Settings' 64 to 81 ms, then under 40; 110 to
750 ms more on that thread, under the bar or before the window shows),
handed to the painter, then a sibling for the lyrics, the database
copied); the event loop; the window made hidden, its ground the theme's
and macOS's opening animation off (`window_os::ground`), then shown;
the GPU and the painter. While macOS has not shown the window (wgpu
gives no frame), the first frame is drawn into a texture of the
surface's format and size, which compiles the painter's pipelines and
uploads what it asked for; the surface is asked again at each refresh
until winit says the window shows (`Occluded(false)`), and the first
present follows at once. Nothing is drawn into a hidden window.

The loader (its rule `ddi_ui::loader`, platform-free and pure, on a
clock it is given, its bar paced with the web's loader's numbers, and a
starting point, zero here; the web's opening takes it too since round
LD, the page then mapping its reports past the pre-loader's share; the
desktop's parts in `boot.rs`; only the player's window run has one,
`boot::window_run`; the same on macOS, Windows and Linux but for the
window made hidden and shown on its ground, macOS's alone): the screens come in once the
menus' fonts are drawn, every image the screen asked for is in, no
screen is in a transition, the field preview's pipelines are compiled
(on a thread from the first frame shown, a renderer made there and let
go, `Field::release`; the preview's own is made on a frame after, 13
ms), the library has a list (its cache's or its scan's) and the history
is in. The last two have no bound: each is waited for at most
`BEHIND_CAP_MS` (5 s since phase 4; 3 s before) past the first frame
shown, then goes on behind the menu; everything else at most `CAP_MS`
(10 s since phase 4; 8 s before). The settings' skin is
readied on the preview for Single from the first frame shown (as the
web's preload does) and waited for, at most `boot::SKIN_WAIT_MS` (5 s
since phase 4) (the follow-up, the maintainer's
choice: the prompt's diagram and Settings show it from their first
frame); it is put on the preview a budget of its textures a frame
(`ddi_shell::stage::StagedSkin`, 8 Mpx, as the choosers' stills are),
never all on one frame (that took 18 to 41 ms). A warm later start's
loader is then up about 0.5 to 0.8 s past the first frame, its bar
seen. A bar shows only where the screens are not in by
`SHOW_BAR_AFTER_MS` (150 ms) past the first frame shown; it fades in
over 200 ms (at once under reduced motion), its progress weighted by
what each part took at the last start (`ddi.desktop.start.v1`: the
fonts, an image, the screen at rest, the pipelines, the history, the
list; guesses the first time), moving at a bounded pace, never back,
held under 0.95 and creeping on a little past what is reported,
then filled over 240 ms once ready and faded out over 150 ms as the
screens come in. It is drawn where the start menu's first choice lands
(`Screen::loader_place`), in the active outline's Vivid paint over a
track (`Look::loader_bar`). Nothing is pressed under it (only focus and
resizes reach the screens); closing the window and Quit work at once.
A key pressed under it never reaches the screens after the reveal
either: not its repeats while it is held, nor its release; pressed again
it counts (`boot::key_passes`).
Runs with no window (the tests, the tools, `Shell::offscreen` and the
screenshot tool) have no loader, read the history and their fonts
where they are needed as before, and make the preview at once.

Behind the menu, where a person meets what is still coming: song
select's reading line for the list; Settings' history rows say "reading
the play history…" and offer nothing until it is in
(`World::reading_plays`); a play's Start waits on the loading screen
for the history (its ghost, Prior and bests), the prompt's timing hint
coming once it is in, never from an empty history; Find songs' Played
before says "Reading your plays…" (`FindView::played_reading`); a
Settings dial's or a chooser's sound asked while the sound device is
still being opened starts once it is in, from its first loop
(`preview::mix`, `Audio::pending`); deleting the history
meanwhile drops what the thread reads (`history::forget_reading`).
TESTS ONLY, `boot::hold` holds a step (the fonts, the history, the
images, the library, the sound) until released, and `DDI_HOLD=history:
5000` does so by hand; `tests/opening.rs` drives the offscreen shell
with the window's loader (`Shell::with_loader_for_tests`) through each,
and its ignored `sheets` draws the loader's pictures
(`DDI_OPENING_SHEETS=<dir>`).

The importer's catalog (its bundle hashed in full, then its helper
run) starts once the loader has revealed the menu, on its thread below
the game (`boot::lower_this_thread`: macOS's background band, `nice` 10
on Linux; the helper process `nice` 10, `boot::lower_child`); an import
a person asks for keeps the game's priority. Only the maintainer's
build with the importer runs it for real: the agents' builds are
`DDI_IMPORTER_TEST_ONLY`.

Left as they were: Settings' pictures are drawn when Settings asks for
them (warming them under the loader would put the stills' renderers and
a skin's upload on loader frames, to save one frame of 24 to 32 ms on
Settings' first visit: measured with the ignored `first_visits` of
`tests/opening.rs`, `DDI_OPENING_VISITS=1`; see phase 4 for the home's
pictures); a
play still opens its own sound device on the window's thread as its
prompt readies. (A play's own pipelines and view are made under the
loader since phase 4.)

When the window shows is macOS's: between the window ordered front
and its first `Occluded(false)` 0.2 to 1.8 s went on this busy machine,
the same for a window made hidden and shown after as for one made
visible (`DDI_WINDOW_PLAIN=1`, TESTING ONLY, makes it visible as before,
its ground set at once after), and in both the app is not yet active
nor the window key when it is ordered front, and both are once it
shows. Where another app's fullscreen Space is in front, macOS switches
Spaces to show it, which takes most of a second; the first acquire
after it may block as long (733 to 758 ms measured). A person sees the
theme's ground in the window throughout, then the loader's frame the
moment one can be had. The timeline says the window's state as it is
ordered front and as it shows (visible, occlusion, key, the app
active, its level, on the active Space), and once, two seconds after
the window was made, that it has not shown, with that state.

The timeline (`DDI_START_LOG=1`) counts from `main`; its first line says
how long the process ran before it, which under `cargo run` is cargo's
own check and any compile (cargo replaces itself with the game).

What stays on the window's thread before the loader's first frame, and
why: the data folder's lock and the settings (the window's place and
the language, under a millisecond); the small files song select is
built from and the screens (about 10 ms); AppKit's event loop (35 to 70
ms) and the window (40 to 170 ms), the GPU's device and surface and the
painter (10 to 20 ms), which the frame needs; the keyboard monitor and
Quit's route (under 0.1 ms). After it: everything else. A step that must
run there after the first frame holds the loader still for its
duration, never a window without it (TESTS ONLY, `DDI_HOLD=window:MS`:
measured with 5 s, the loader's first frame on screen and still).

The web's Rust half decides by the same rule since round LD
(`crates/web/src/opening.rs`, `crate::boot` its glue): its parts the
fonts and the device, a step each, and the first screen's stretch, six
steps' worth, whose share is the rule's `ratio` over the textures, the
preload's units and the screen's rest; its caps deadlines on its clock
(`Loader::cap_at`: 8 s from the app's start, and 8 s, or 12 s for the
play route's prompt, from the stretch's start); a part's item partly
in, `Part::partial` (the skin's files and drawings so far; 0 for the
desktop's parts, whose arithmetic is unchanged). It reports
`Loader::target` and fades at `Loader::ready`, never telling the rule a
frame was shown: the page draws the bar. What could not be one rule
stays the web's: the preload's units are one ledger, a part of its own,
since the skin's unit sized again by the skins' index after its wait
ran out moves the ledger's total as separate parts would not, and so
the skin's wait (4 s, 10 s for the prompt, from the preload's start)
stays beside it; `ddi.boot.v1` and `ddi.preload.v1` keep their forms.
Its decisions are pinned by `crates/web/src/opening/cases.txt`, written
before the move. The page's script (`site/boot-art.js`) keeps its own
copy of the pacing numbers, and the download's share, the fill and the
fade.

### Phase 3: the opening as a player starts the app (2026-12-04)

The maintainer's two starts as a player starts the app (no `--seconds`,
fullscreen left, every display showing another app's fullscreen Space)
had costs no run of ours included; what they were and what was done:

- **The fullscreen restore** ran after the reveal and took the menu
  away: now asked before the window is first shown and waited for by
  the loader ("The window as it was left", "Under the loader, in one
  transition").
- **The 0.4 to 0.6 s stand-still** ("long turn of the loop … (other
  …)", just after the skin's line): the restore's request,
  `toggleFullScreen:`, which AppKit answers only once it has begun its
  transition (206 ms measured here in a turn now parted "window's
  restore"). Asked before the window shows, it falls before the
  loader's first frame. Every section of a turn is now a part of the
  timeline (the app menu, the device polled, the restore, the frames
  asked for), so nothing of ours is "other".
- **No bar for 860 ms** after the first frame: no frames, the system's.
  The timeline now says each stretch over 100 ms in the first ten
  seconds without a frame presented, with why (`start_log::Gaps`): the
  window occluded and for how long, frames not drawn, no frame from the
  surface, frames asked for and begun, the longest a request waited to
  begin, the loop's turns and the longest turn and frame. In every run
  here the gaps under the loader were a frame asked for that began 100
  to 600 ms later with a single turn of the loop meanwhile (AppKit
  holding the main thread's run loop while it switches Spaces, so
  winit's queued redraw waits), and acquires that blocked 160 to 360 ms
  (wgpu's Metal surface waits for a drawable with no timeout while the
  compositor keeps them through a transition).
- **The skin's textures** go on at a budget that follows what each
  step takes (`ddi_shell::stage::StageBudget`: 4 ms aimed at, between
  0.5 and 16 Mpx, starting at 4) rather than a fixed 8 Mpx: Infinito's
  went on in 6 steps of 22 ms in all. A frame's acquire is no measure:
  the maintainer's frames waited 30 ms there with no skin going in.
- **The skin's wait** had a bound of its own and a remembered time that
  decided (`boot::SKIN_WAIT_MS`, 1 s from the first frame shown, the
  web's rule at a quarter of its 4 s): waited for where the last start
  had it within that, not at all where it took longer (then readied
  behind the menu, its time measured once in and remembered for the
  next start). Phase 4 waits for it always, at most 5 s. Where its time goes (timed runs here, 8 cores, load
  average 5 to 6): read on its thread 330 to 480 ms, of which its 404
  SVG documents drawn and hashed on 8 threads 220 to 350 ms; made on
  the window's thread 15 ms in one turn; put on the preview 22 ms in 6
  steps over 60 to 200 ms of frames. A disk cache of the drawings (40
  Mpx, 160 MB as RGBA, about 60 MB compressed) would save most of the
  drawing and cost a read of that size, a cache key by the skin's files
  and the drawing scale, and its own eviction: not built.
- **The importer's catalog** starts 3 s after the reveal
  (`IMPORTER_AFTER_MS`), never while a play is on (a play then delays
  it), rather than at the reveal's frame, where the fullscreen
  transition and the first presses were. Its frames could not be
  measured here: the agents' builds leave the importer out
  (`DDI_IMPORTER_TEST_ONLY`).
- **AppKit's launch** ("event loop made", 61 to 420 ms, then 60 to 220
  ms to the loop's first resume) is winit's `EventLoop::new` and
  `NSApplication`'s own `finishLaunching` (winit makes the app menu
  there); nothing of ours runs in either (the app menu is named in our
  turns after it, `app_menu::follow_language`; the keyboard monitor and
  Quit's route after the window, under 0.1 ms).

Not built: the loader drawn from a thread of its own. wgpu 30's Metal
surface asks AppKit from the thread that acquires a frame (the layer's
view's `window`, then the window's `occlusionState`, both main-thread
only) and turns off the drawable's timeout (`allowsNextDrawableTimeout`
false), and a resize or a scale change sets the layer's drawable size
from the thread that configures, outside the main thread's Core
Animation transaction; the UI core and its screens are bound to their
thread (thread-local storage, languages and settings, `Rc`s), so a
second thread would need a second, self-contained loader picture and
its own textures. The person sees, during a blocked acquire before the
first frame, the window's ground in the theme's color (set before the
window is shown); after it, the last frame presented.

### Phase 4: readied under the loader (2026-12-04)

The maintainer would rather wait up to about 5 s more under the loader
than meet the first screens readying after it. What each first visit
cost after the reveal, measured frame by frame offscreen (the ignored
`first_visits_walk` of `tests/opening.rs`, `DDI_OPENING_WALK=1`, with
`DDI_START_LOG=1 DDI_START_LOG_SECONDS=120` for each long frame's parts;
`desktop` profile, 1280×720, load average 9 to 41), and what became of
it:

| First visit | What it cost | Where it runs now | Loader time | Held for a player who never visits |
|---|---|---|---|---|
| Song select from the menu | its banners decoded (in by its 13th frame, inside its entrance); frames of 20 to 40 ms | left as it was: the song's own, cheap | none | none |
| The prompt's controls diagram | the preview's first draw of the skin: its materials and atlas, 45 to 48 ms and as much of the GPU's | under the loader, a few pipelines a step for at most 4 ms a frame (`Field::draw_ahead`), then a frame drawn out of sight | 0.2 to 0.4 s after the skin | nothing (its target let go) |
| The prompt's play view | its renderer made, 17 to 20 ms | made under the loader for the first prompt to take (`Host::ready_ahead`) | one frame | one renderer, no textures |
| The play's pipelines | the play's first frame, 36 to 59 ms (124 ms at load 26) | compiled on a thread under the loader (`ddi-play-warm`, a renderer made and let go, 45 to 70 ms), then made on the view a step a frame from what the system kept | 0.1 to 0.3 s | the view's pipelines |
| The play's skin on its view | uploaded whole on one frame, 25 to 75 ms and as much of the GPU's | put on a budget a frame behind the prompt (`ddi_shell::stage::SkinHolder`), the play waiting for it as for its read; its atlas packed behind the prompt (`PlayView::warm`, as the web's prompt does) | none | none |
| The play's skin read again | 145 to 360 ms on its thread, its 404 SVGs drawn again (27 to 94 ms) | left: a thread, behind the prompt, and the play's textures are of another kind than the preview's | none | none |
| The hand's first frame | 2 to 18 ms, once 705 ms (its renderer's first frame, uncompiled) | left: the hand's own preparation | none | none |
| Settings' home pictures | asked once the home has idled a second (by design), four skins read and drawn | left: four skins' textures and the stills' renderers for a player who may never open Settings | none | 4 skins |
| A section, a chooser, P, the multiplayer home | nothing over a frame of their own | as they were | none | none |

The skin is waited for again, always, for at most `boot::SKIN_WAIT_MS`
(5 s, never skipped for the last start's time, which still paces the
bar); what is readied after it at most `boot::AHEAD_WAIT_MS` (6.5 s);
the history and the library's list at most `BEHIND_CAP_MS` (5 s: no
part with a bound should wait longer than the skin, and a first scan of
a large folder still goes on behind the menu); everything at most
`CAP_MS` (10 s: the skin's bound and what follows it, with the window's
restore beside them, measured at 1.5 to 3 s, and room to spare). Each
new part is the loader's with its own remembered time
(`ddi.desktop.start.v1`'s `drawn_ms`, `play_view_ms`), and nothing of
it is longer than a frame on the window's thread (a step made the play's
pipelines there took up to 340 ms, hence the thread). TESTS ONLY:
`boot::hold`'s `Ahead` step (`DDI_HOLD=ahead:MS`), `hold::unbounded`
(no bound but the cap, for a test meeting the screens after the reveal)
and `DDI_LOADER_AHEAD=0` (nothing readied ahead, to compare).

Before and after, alternated in one session (the same test binary for
"before", built at phase 3's code; worst frame on the window's thread,
ms, three pairs; load average at the start of each pair):

| Visit | Before | After | Loads |
|---|---|---|---|
| The prompt | 72, 69, 81 | 35, 28, 33 | 11, 9, 8 |
| The first play's first frame | 36, 38, 51 | 9, 27, 9 | |
| Song select | 24, 22, 49 | 22, 24, 26 | |
| Settings' home, a section, a chooser, P, the multiplayer home | 31 at most | 35 at most, 22 but for the home | |
| The loader, up | 0.87, 1.30, 1.20 s | 1.87, 1.48, 1.39 s | |

An earlier pair of three at load 12 to 26: the prompt 77, 60, 76 against
33, 23, 28 ms, the first play's first frame 39, 36, 39 against 20, 8, 14
ms, the loader 1.0 to 1.2 s against 1.8 to 3.1 s. The prompt's frames
left over 20 ms are the GPU's (the song's own skin going on) and the
skin's Lua made in its turns, 15 to 22 ms; its picture and its skin are
the song's own.

In the app (`--silent --seconds 8`, a home of its own, load average 13
to 14), the screens came in after the first frame presented: windowed,
1.36 s on a new build's first start and 1.23 s on a warm one (phase 3's
build, warm, beside it: 1.59 s); fullscreen put back, 1.69 s (0.85 s
after the window was in). The steps under the loader took 2.5 to 5 ms
of their frames; the frames over 20 ms there waited in the acquire.
Seen there: a fullscreen start draws no frame through the system's
transition, and the preview's pipelines and the skin were asked for on
the frame after the first (0.85 s later). They are asked for as the
first frame is presented now (`Shell::begin_preload`,
`Field::begin_reading`), so the skin is read during the transition: the
screens then came in 0.76 and 1.07 s after the window was in (load 7),
against 0.84 s (load 13) before; the steps that need frames still wait
for the transition's end.

A disk cache of the skin's drawings (Infinito's 404 SVG documents, 60
Mpx) would save 30 to 420 ms of the read on its thread (up to 660 ms
at load 26), at the first start and again at each prompt's read of
it, for a cache of about 60 MB compressed keyed by the skin's files and
the drawing scale: not built.

## 8. Dependencies

Added or changed, all compatible with MIT distribution:

| Crate | Version | Licence | Where | Note |
|---|---|---|---|---|
| cpal | 0.18.2 | Apache-2.0 | desktop | links ALSA on Linux (below) |
| rtrb | 0.4.0 | MIT OR Apache-2.0 | desktop | the mixer's command rings (7.2) |
| symphonia | 0.6.1 | MPL-2.0 | platform (`decode-all`) | file-level copyleft, unmodified: already accepted |
| rusty-opus | 1.0.1 | BSD-3-Clause | platform (`decode-all`) | chosen by 7.0 (5); else `opus-rs` 0.1.37 (BSD-3-Clause), or `opus` 0.4.0 over libopus |
| rubato | 5.0.1 | MIT OR Apache-2.0 | platform (`decode-all`) | resampling at decode (7.2) |
| objc2-core-audio | 0.3.2 | Zlib OR Apache-2.0 OR MIT | desktop (macOS) | the HAL's latencies (7.2); already under cpal |
| gilrs | 0.11.2 | Apache-2.0/MIT | desktop | links libudev on Linux (below) |
| objc2, objc2-app-kit | 0.6.5, 0.3.2 | MIT; Zlib OR Apache-2.0 OR MIT | desktop (macOS) | the `NSEvent` monitor |
| resvg | 0.48.1 | Apache-2.0 OR MIT | desktop | SVG skins; tiny-skia under it is BSD-3-Clause |
| image | 0.25.10 | MIT OR Apache-2.0 | desktop | + `gif`, `bmp`, `webp` features |
| dirs | 7.0.0 | MIT OR Apache-2.0 | desktop | config, data, cache folders |
| arboard | 3.6.1 → 3.7.0 | MIT OR Apache-2.0 | desktop | |
| wasmtime | 49.0.3 | Apache-2.0 WITH LLVM-exception | desktop (`video`) | removed 2026-10-20 (decision 54). 7.7: `cranelift`, `runtime`, `std`, `anyhow`, `parallel-compilation` only; the WASI calls are ours, no `wasmtime-wasi` |
| wat | 1.262.0 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | desktop (dev-dependency) | removed 2026-10-20 with wasmtime. The video host's tests write their stand-in module as text |
| winit | 0.30.13 | Apache-2.0 | desktop | 0.31 is still beta (0.31.0-beta.3) |
| glyphon | 0.12 (workspace) | MIT OR Apache-2.0 OR Zlib | desktop | 7.5b: a work's text layers drawn with its cosmic-text |
| csscolorparser | 0.9.0 | MIT OR Apache-2.0 | desktop | 7.5b: the text layers' colors, every form a canvas's `fillStyle` reads |

System libraries, linked dynamically, flagged as copyleft: ALSA's
`libasound` and `libudev` (systemd) are LGPL-2.1-or-later; dynamic
linking against the system's copy keeps the game MIT. The FFmpeg module
stays LGPL-2.1-or-later, a separate file (decision 35). Not added:
web-audio-api, kira, rodio, firewheel, cubeb, SDL3 (fallbacks named
above).

A distributed desktop build has to carry its Rust dependencies' notices
(Apache-2.0's NOTICE files, BSD's and MIT's texts); `cargo-about` or the
credits generator can list them. That belongs to packaging (section 9).

## 9. Risks and open questions

Each with a recommendation; those the lead should decide are marked.

- **web-audio-api was the plan; this proposes cpal directly** (D2).
  *Decided below ("Decided here").* Recommendation: our mixer on cpal, since it gives the
  web's output-timestamp pairing and the API surface we use is small;
  7.0 measures both, and web-audio-api remains a drop-in fallback behind
  the same trait.
- **What cpal's `playback` instant means differs by host.** On CoreAudio
  it is `mHostTime` plus buffer, device latency and safety offset (cpal's
  source); stream latency and Bluetooth may be missing. Recommendation:
  trust it as the web trusts `outputLatency`, measure the gap by
  loopback (7.0), and let per-device calibration carry the rest, which is
  what it is for.
- **Linux needs `libasound2-dev` and `libudev-dev` at build time**,
  breaking "builds with no system libraries" (cpal's `alsa` is not
  optional; gilrs-core's `libudev-sys` uses pkg-config). *Decided below ("Decided here").*
  Recommendation: accept both (two apt packages in CI; both libraries are
  on every desktop Linux), rather than a desktop without sound or pads
  in CI or a fork that loads them at run time.
- **Windows pads are polled every 8 ms by gilrs.** Recommendation: the
  upstream change (configurable interval, the reading's timestamp);
  SDL3's gamepads if it does not land; say so in the debug overlay
  meanwhile.
- **Key stamps on Windows and Linux are receipt times.** Recommendation:
  never block the main thread on presentation (D6) and measure; a Raw
  Input thread on Windows, or SDL3, only if players or measurements show
  frame-sized errors.
- **MP3 decoding may differ from the browsers'** by the encoder delay
  (about 25 ms) where an Info tag is present. *Decided below ("Decided here"); whether
  the web should follow is a separate question.* Recommendation: desktop decodes as StepMania 5.1
  does (D9, the maintainer's fidelity rule); whether the web should
  switch MP3s to the same decode is a separate question, answered by
  7.2's measurement of how many local MP3s differ.
- **Pure-Rust Opus decoders are young.** 7.0 settled it: `rusty-opus`
  matches libopus within float rounding at about 300× real time
  (`opus-decoder` was rejected: 16-bit output, 5–7× real time). This
  reopens decision 9 for the web, a separate question.
- **wasmtime is large** for one feature (superseded 2026-10-20: decision 54 replaced it with a sandboxed FFmpeg helper). *Decided below ("Decided here").* Recommendation:
  take it behind the `video` feature for the same decoder everywhere;
  revisit with `ffmpeg-next` if 7.0's speed figures or the binary size
  disappoint.
- **The release profile is wasm's** (`opt-level = "z"`,
  `panic = "abort"`), so `cargo run --release` builds a slow desktop that
  aborts on a decoder panic. Recommendation: `[profile.desktop]` (D11),
  and AGENTS.md saying `cargo run --profile desktop`.
- **Desktop and web profiles and bindings are separate.** Offsets are
  per device fingerprint and pad bindings per id, both platform-specific
  (decision 11 already keeps browsers apart). Recommendation: keep them
  apart; settings themselves (speed, rules, skin, colors) are the same
  JSON and could be exported and imported between the two later.
- **Where a packaged app keeps its assets, its licences and the video
  module**, and code signing (Gatekeeper, SmartScreen). *When: decided below ("Decided
  here").* Recommendation: after 7.8, in its own plan; until then the game
  runs from the repository with `cargo run`.
- **Testing without the hardware:** no Windows machine, no dance pad, no
  Linux desktop. Recommendation: CI on all three systems for builds and
  pure logic, the fake pad and fake audio for play, a UTM Linux VM if the
  maintainer wants hands-on Linux checks; ask testers with pads and
  Windows once a build is published.
- **Library size and memory:** a cache of a large library and banners
  for thousands of songs. Recommendation: the cache stores entries only
  (kilobytes a song); banners stay under the texture cache's budget (P9,
  `crates/desktop/tests/banners.rs`); measured on the local library in 7.3.
- **Two folders with the same pack** give the same song ids.
  Recommendation: the first folder in the list wins, the rest are
  reported, as StepMania keeps the first song folder it loads.

## Decided here (the maintainer may change any)

The lead's calls on the questions above (2026-10-16; the maintainer left
step 7 to the lead and may change any of them):

- **D2, cpal with our own mixer**, as recommended, confirmed or changed
  by 7.0's clock measurements before 7.2 builds on it; web-audio-api
  stays the fallback behind the same trait.
- **Linux build libraries:** CI installs `libasound2-dev` and
  `libudev-dev` (dynamically linked LGPL system libraries; the game
  stays MIT). AGENTS.md's "builds on Debian with no system libraries"
  changes in the same commit that adds them.
- **Video under wasmtime** behind a `video` feature, as the last step
  (7.7); native FFmpeg stays a later option. Superseded 2026-10-20:
  FFmpeg in a sandboxed helper process (PLAN.md decision 54).
- **MP3 on desktop follows StepMania 5.1's reader** (charts were synced
  against it). Whether the web should match it is its own question,
  measured on local MP3s with encoder-delay headers and settled in a
  separate change, so the two shells are never knowingly apart without
  a note in the results of that check. *Settled 2026-10-16:* the web
  matches it in every browser (PLAN.md decision 46; what each browser's
  `decodeAudioData` does is measured there).
- **A `[profile.desktop]`** for native release builds (speed, unwinding),
  leaving the wasm release profile as it is.
- **Packaging, signing and the dependencies' licence notices** after 7.8,
  in their own plan.
- **The microphone loopback** (7.0, item 2) waits for the maintainer;
  everything else in 7.0 runs unattended.

- One shared play session; the web refactored first, unchanged in
  behaviour.
- The library is read in place from folders and zips; nothing is copied
  on desktop.
- Desktop's device profiles and pad bindings are its own.
- Video is the last step; songs with movies play with the background
  until it lands.
