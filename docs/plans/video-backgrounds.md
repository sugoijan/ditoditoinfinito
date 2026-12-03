# Implementation plan: video backgrounds (2026-10-09)

The research and every decision are in
[`../research/video-backgrounds.md`](../research/video-backgrounds.md)
(read it first; sections 5 and 6 are the design and the toolchain trial).
This document turns them into steps, in order, each ending in a commit the
maintainer makes. `docs/PLAN.md` decisions 18–19 (still backgrounds, shared
folders) and 33 (linked folders) are the ground this builds on; the timing
model in `AGENTS.md` is untouched: nothing here feeds the judge.

What gets built, in one sentence: `#BGCHANGES` movies play behind the field
in the browser, decoded either by WebCodecs (H.264, hardware) or by a
cut-down FFmpeg compiled to a separate wasm module that is fetched only
when a song needs it, scheduled from the audio clock like the still images,
with a Video setting whose default turns a movie off when it costs frames.

## Step 0. Repository layout and conventions

- `video/` (new, top level): the FFmpeg module's sources and build.
  - `video/ddivideo.c`: the C shim (appendix A).
  - `video/build.sh`: downloads the pinned wasi-sdk and FFmpeg tarballs into
    `target/video/` (never into the repository), verifies their SHA-256,
    runs the configure line (appendix B), builds the four libraries, links
    the shim, strips, writes `target/video/ddivideo.wasm` and
    `target/video/ddivideo.json` (version, configure line, size). Idempotent:
    skips what is already built. Runs on macOS (arm64) and Linux (x86_64,
    CI); no Docker.
  - `video/FFMPEG.toml`: version, git tag, source URL, licence, configure
    line, SHA-256 of the tarballs; read by `xtask gen-credits` for the
    Credits screen and `CREDITS.md`.
- `justfile`: `just video` runs the build; `just check` does not need it,
  and Trunk builds run it when the module is missing or out of date
  (below; the app works without the module: section "Without the
  module").
- `index.html`: `<link data-trunk rel="copy-file" href="target/video/ddivideo.wasm" data-target-path="video" />`
  only when the file exists: Trunk fails on a missing file, so the copy
  line is written by the `regen-seo`-style pre-build hook (`xtask video-link`)
  that emits an include fragment, or the module is produced by a Trunk
  pre-build hook that runs `video/build.sh` when its inputs exist. Choose
  the simpler of the two after reading `Trunk.toml`; CI builds the module
  before `trunk build`.
- `LICENSES/LGPL-2.1-or-later.txt`; `REUSE.toml` annotation for
  `video/ddivideo.c` (MIT, ours) and a note that the built module is
  LGPL-2.1-or-later (built artifacts are not committed).
- CI (`.github/workflows`): a `video` job that caches `target/video/` keyed
  by `video/build.sh` + `video/FFMPEG.toml`, runs `video/build.sh`, and the
  `build` job that consumes it before `trunk build`.
- Test videos: never in the repository. Local third-party files from
  `~/Music/Simfiles` are copied into a scratch directory for one-off runs
  only. For fixtures that may be committed, generate tiny clips with
  `ffmpeg -f lavfi -i testsrc=size=64x48:rate=30 -t 2 -c:v mpeg4 x.avi`
  (and `-c:v libx264`/`-c:v mpeg2video -f mpegvideo`): synthetic, ours.

## Step 1. The module and its build (commit 1)

1. Add `video/ddivideo.c` from appendix A, changed from the trial so that
   `ddi_next` hands over YUV 4:2:0 planes instead of RGBA (research 5.6):
   one contiguous buffer `Y (w×h), U, V ((w+1)/2 × (h+1)/2)`, plus
   `ddi_colorspace()` (`f->colorspace`: BT.601 = 5/6, BT.709 = 1, else
   unspecified → 601 for height < 720, 709 otherwise, as players do) and
   `ddi_full_range()` (`f->color_range == AVCOL_RANGE_JPEG`). Drop
   `swscale` from the configure line and the link. Keep `ddi_seek(t)`:
   `av_seek_frame` to the keyframe before `t` then decode-and-drop until
   `pts ≥ t` (used when a change is entered late or on loop); on failure
   reopen.
2. `video/build.sh` and `video/FFMPEG.toml` as above. Pin wasi-sdk 34.0 and
   FFmpeg n9.0.2 (the versions the trial used).
3. A native test harness is not possible (the module is wasm); instead
   `video/check.mjs` (Node ≥ 22, `node:wasi`) opens a given file, decodes N
   frames, prints ms/frame and writes one frame as PNG (appendix C). `just
   video-check <file>` runs it. Used by hand and in the CI `video` job on a
   generated 2-second clip of each codec.
4. Expected: `--enable-small -Oz` ≈ 1.5 MB raw / ≈ 630 KB gzipped (the
   trial's numbers with swscale; without it, less); Xvid 640×360 ≈ 0.8
   ms/frame under V8.

Verification: `just video` on macOS; CI green on Linux with the same
hashes; `check.mjs` decodes the three codecs.

**Done 2026-10-09.** What differs from the above, and what later steps need:

- Module: 1,123,345 bytes, 528,520 gzipped. Exports only the `ddi_*`
  functions (`--export=` per function, not `--export-dynamic`, which also
  kept FFmpeg's public API); 1 MiB stack placed first (an overflow traps);
  memory capped at 1 GiB; frames over 3840×2160 refused. Xvid 640×360
  0.74 ms/frame, H.264 852×480 2.7 ms, 1280×720 3.8 ms under Node.
- Imports: 20, all `wasi_snapshot_preview1`, but not quite the trial's
  set: `environ_get`, `environ_sizes_get`, `clock_time_get`, `fd_close`,
  `fd_fdstat_get`, `fd_fdstat_set_flags`, `fd_filestat_get`,
  `fd_prestat_get`, `fd_prestat_dir_name`, `fd_read`, `fd_readdir`,
  `fd_seek`, `fd_write`, `path_filestat_get`, `path_open`,
  `path_remove_directory`, `path_rename`, `path_unlink_file`,
  `poll_oneoff`, `proc_exit`. Step 2's worker implements these.
- Planes: any 8–16-bit planar YUV or grey becomes 8-bit 4:2:0 in the
  shim (4:4:4 and 4:2:2 chroma averaged, high bit depth rounded).
- Timestamps follow StepMania 5.1 (`MovieDecoder_FFMpeg::DecodePacketInBuffer`
  stamps a frame with `frame->pkt_dts`, the packet that released it): with
  B-frames the first frame is at one or two frame periods, not 0, as packs
  were timed against. Step 4 shows the first frame from the segment's start
  ("the first frame is always shown", research section 4); step 6 must stamp
  WebCodecs frames the same way. `ddi_duration` is −1 when the container
  only guesses it from the bitrate (raw MPEG-2): the end is known at EOF.
- Seeking lands on the same frame, byte for byte, as decoding straight
  through: it backs off by the reorder delay, goes back one keyframe more
  when the target was an open-GOP B-frame the decoder drops, and decodes
  from the start when a seek finds nothing (an AVI whose index is lost to
  truncation). A seek in 720p H.264 with long GOPs took up to 1.2 s, so
  step 4 opens and seeks early.
- `video/clips.sh` (behind `just video-check`) generates eight clips with
  FFmpeg's test pattern (the three pack codecs, 4:4:4, 4:2:2, 10-bit,
  tagged and untagged BT.709) and compares every frame with the `ffmpeg`
  command's decode; H.264 is bit-exact, MPEG-4/MPEG-2 ≥ 78 dB.
- FFmpeg comes from the signed ffmpeg.org release tarball, not GitHub's
  generated archive (stable bytes). `LICENSES/LGPL-2.1-or-later.txt` is not
  committed (`reuse lint` rejects a licence no tracked file uses); the
  build copies FFmpeg's `COPYING.LGPLv2.1` to
  `target/video/ddivideo.LICENSE.txt`, served next to the module.
- CI cached only the outputs, keyed on `build.sh`, `FFMPEG.toml` and the
  shim, and uploads them as the `ddivideo` artifact for step 2's build.
  Since 2026-10-27 the module comes from the `build-inputs` pre-release
  instead ("CI" below): the cache evicted it under the repository's cap.
- Reproducible across hosts (fixed 2026-10-10): CI's Linux module first
  came out 22 % larger than the macOS one. The verbose link showed why:
  clang's wasm driver runs whichever `wasm-opt` is on `PATH` after
  linking (Homebrew's on the Mac, none on the runner), and Homebrew's
  `C_INCLUDE_PATH`/`CPLUS_INCLUDE_PATH`/`LIBRARY_PATH` reached the wasm
  compiler too (no header was used: the libraries matched). `build.sh` now
  clears those variables, links with `--no-wasm-opt` and runs a pinned
  Binaryen (`version_133`, per-host SHA-256 in `FFMPEG.toml`) itself; a
  clean macOS rebuild gives the same module byte for byte. CI keeps the
  verbose link log (`link.out`) in the `ddivideo-build` artifact.

## Step 2. The worker (commit 2)

`crates/web/src/web/video_worker.js` (plain JS, served by Trunk `copy-file`; it
is small and it must run before any Rust) and `crates/web/src/web/video.rs` (the
Rust side that owns the `Worker`).

The worker:
- Fetches `video/ddivideo.wasm` on first use (`WebAssembly.instantiateStreaming`),
  reports download progress to the page (`{type: "loading", loaded, total}`),
  caches nothing itself (the browser's HTTP cache does).
- Implements the 20 `wasi_snapshot_preview1` imports the module has
  (research section 6): a file table where fd 3 is the preopened directory
  `/v`; `path_open("/v/<name>")` returns a new fd bound to a `Blob` the page
  sent; `fd_read` reads with `FileReaderSync` in 64 KB slices from the fd's
  position; `fd_seek`, `fd_filestat_get` (size), `fd_fdstat_get`, `fd_close`
  as expected; `clock_time_get` from `performance.now()`; `fd_write` to 1/2
  logs to the console; `environ_*` empty; `proc_exit` throws; `fd_readdir`,
  `path_*` others, `poll_oneoff` return `ENOSYS` (52); `path_open` of
  `/dev/urandom` returns `ENOENT` (44). Errno values: WASI preview1.
- Protocol (page → worker): `open {id, blob, name}`; `seek {id, t}`;
  `want {id, n}` (decode up to `n` more frames); `close {id}`.
  Worker → page: `opened {id, width, height, duration, codec, colorspace,
  full_range}`; `frame {id, pts, planes: ArrayBuffer}` (transferred); `eof
  {id}`; `error {id, message}`. Frames are decoded only on `want`, so the
  page controls the queue depth (3 ahead).
- One worker per play session, created when the session has a movie to
  show, terminated with the session.

Rust side (`video.rs`): a `VideoDecoder` trait in `platform` (configure
with a codec id and an opaque source; `seek`; `want(n)`; `poll() ->
Vec<Frame>`; `close`) with this worker as its web implementation; `Frame
{pts, width, height, planes}`. Desktop implements it with the OS's
decoders and FFmpeg in a sandboxed helper process
(`docs/plans/native-video.md`, PLAN.md decision 54).

Verification: a headless-Chrome page (verify skill) loads the module from a
worker and decodes a generated clip; the same page run in Firefox and
Safari by the maintainer, which settles research section 7's first item.

**Done 2026-10-09.** What differs, and what later steps need:

- Firefox (maintainer, by hand, five local pack movies): the module loads
  in the worker and every seek is exact; H.264 640×360 1.7–2.2 ms/frame,
  MPEG-2 640×360 0.8 ms, Xvid 320×240 0.5 ms, the slowest seek 0.5 s.
  SpiderMonkey is as fast as V8 here.
- Safari (maintainer, published site, ten local movies of every kind):
  the same, within about 20 %: H.264 720p 4.2–4.6 ms/frame, 480p 2.7–3.4,
  640×360 2.1, MPEG-2 1.0, Xvid and DivX 0.3–0.5; every seek exact; the
  MP4-in-`.avi` movie refused as expected. The module needs no
  per-browser rule: `auto` (step 5) judges by the session. A hidden tab
  throttles the check page's polling (Safari: about once a second), which
  inflated its "with hand-over" times and one seek to 9 s while the tab
  was in the background; the decode times measured in the worker were
  unaffected, and play happens in a visible tab. This settles research
  section 7's first item.

- The worker script is embedded in the app (`include_str!`) and started
  from a blob URL instead of served with `copy-file`, so a cached old
  script can never speak an older protocol than the app. It fetches
  `video/ddivideo.json` revalidated, then `ddivideo.wasm?v=<sha256>`, with
  progress against the size in the JSON (the body arrives decompressed).
  A failed download is retried by the next open.
- The module reaches the site through a Trunk `post_build` hook,
  `xtask stage-video`, which copies `target/video/ddivideo.{wasm,json,LICENSE.txt}`
  into `video/`; `index.html` is unchanged and a build without the module
  still works. Since 2026-10-16 the hook first runs `video/build.sh` when
  the module is missing or older than `build.sh`, `FFMPEG.toml` or
  `ddivideo.c`, and fails the build if that fails: `cargo clean` had
  removed the module and every later site quietly lacked it.
  `DDI_NO_VIDEO=1` builds without it on purpose. CI's `build` job needs `video`, downloads
  its artifact after rust-cache (which may clean `target/`) and fails if
  the site lacks the module.
- CI (2026-10-27): the module and the helper's static FFmpeg are pure
  functions of pinned recipes, and the Actions cache evicts under the
  repository's 10 GB cap and after a week unused, so the module was
  rebuilt (104 s plus the toolchain downloads and the 53 s clip check)
  on every cold run. They are now assets of the rolling `build-inputs`
  pre-release, named by their recipes' SHA-256 (`video/build.sh --recipe`:
  the script, `lib.sh`, `FFMPEG.toml` and the shims;
  `video/build-native.sh --recipe`: the hash `ffmpeg.json` records) and,
  for the libraries, the target (`ddivideo-<hash>.tar.gz`,
  `ffmpeg-native-<target>-<hash>.tar.gz`, with the FFmpeg and zlib
  tarballs the site and the package serve). `.github/workflows/build-inputs.yml`
  builds and uploads them when a recipe changes (the module checked on
  the clips once, there); `.github/scripts/video-assets.sh fetch` unpacks
  them into `target/video/` in deploy's `video`, `test` and `desktop`
  jobs and the release's, with the module's times set to now so
  `stage-video` sees it as current, and a job whose recipe the release
  lacks builds as before (the first run after a recipe change). The
  release is not a release of the game: `--prerelease`, never latest.
- Protocol: `want` carries the seek generation; a seek cancels the wants
  from before it and the end cancels the rest (`eof` once per generation).
  `VideoDecoder::pending()` says how many frames are still coming, so step
  4 asks for `ahead − queued − pending`. Frames also carry their color
  tags and decode time.
- Crashes: anything thrown out of the module (trap, `abort()`, a stack
  overflow, which V8 reports as `RangeError`) fails every open movie and the
  one being opened, and the next open gets a fresh instance; the worker's
  `onerror` fails every movie too.
- Seeking now lands on the frame showing at the target when frames are
  missing (Xvid's dropped frames hold the one before): the last frame that
  starts by the target, held by reference. `video/clips.sh` has a clip
  with a gap; both checks seek into every gap.
- Step 4: loop when the decoder reports `End`, not at `duration` (an H.264
  AVI with B-frames reports 2.0 s with its last frame stamped 2.033 s);
  `End` carries the last frame's time.
- `#/video-check` (unlinked) decodes picked movies in the worker, reports
  ms/frame and seeks compared by fingerprint, and mirrors the results to
  `window.__DDI_VIDEO_CHECK`; `?src=a,b` checks files of the site.
- Headless Chrome on an Apple Silicon laptop: Xvid and MPEG-2 640×360
  0.8 ms/frame, H.264 852×480 3.0 ms, 1280×720 3.9 ms; every seek exact,
  the slowest 0.85 s (720p H.264). Random and empty files fail with a
  message; a truncated AVI plays what it has.
- One local movie is not AVI: `REVOLUTION.avi` (DDR 2013) is H.264 in an
  MP4 container under an `.avi` name (the research note's survey counted
  it as AVI), so step 3's sniffer must look at the bytes, not the
  extension. That led to the format decision below.

**Formats (2026-10-10, maintainer's decision): everything StepMania plays.**
StepMania 5.1 builds its FFmpeg (a June 2026 commit) with every built-in
decoder, demuxer and parser and zlib (`CMake/SetupFfmpeg.cmake`); OutFox's
engine source is not public, so StepMania is the reference. The module now
has all 355 demuxers, 67 parsers, the 264 video decoders (FFmpeg's whole
video set less the hardware and external-library ones; not the audio and
subtitle decoders, since a movie's sound is ignored), zlib 1.3.2 (compiled
by `build.sh`; Zlib licence, for step 7's credits) and swscale for the
pixel formats the shim does not copy itself (RGB and palette images from
older codecs, packed YUV). No AV1, as in StepMania: FFmpeg decodes it only
through hardware or libdav1d. Size: 5,889,297 bytes, 2,446,734 gzipped
(StepMania's exact set, with the audio decoders, would be 3.85 MB
gzipped), fetched only for songs that have a movie. Measured before the
decision: MP4/MOV alone +66 KB gzipped, WebM with VP8/VP9 +169 KB, WMV +95
KB, Ogg/Theora +28 KB. Decoding is as fast as with the AVI-only module.
`video/clips.sh` checks 30 synthetic formats (MP4, HEVC, MOV, MKV, WebM
VP8/VP9, Ogg Theora, WMV, FLV, DivX 3, MPEG-1/2 program and transport
streams, MJPEG, HuffYUV, FFV1, Cinepak, MS Video 1, ZMBV, PNG, QuickTime
RLE, and the AVI set); a clip whose encoder the local ffmpeg lacks is
skipped and named. MPEG program streams have no index, so a seek lands
between keyframes: the shim now steps back 0.5, 1, 2 and 4 s from where a
seek landed, then decodes from the start, until the target frame comes
out first. WebCodecs (step 6) still comes first where the browser has the
codec; the module is the fallback for everything.
- Step 7, from FFmpeg's checklist (https://ffmpeg.org/legal.html) and
  LGPL-2.1 §6: serve the FFmpeg source tarball from the same site (item 8),
  and how the module was built: `ddivideo.c`, `build.sh`, `FFMPEG.toml`
  (item 6; the shim is linked into the same file); the credit line with a
  link to that source (item 9); consider a name that says FFmpeg
  (item 16, no obfuscated names). wasi-libc is linked in too: its musl
  (MIT) and cloudlibc (BSD-2-Clause) notices must go with the module (the
  wasi-sdk tarball has none; take them from the wasi-libc repository).

## Step 3. Import: know which songs have playable movies (commit 3)

- `crates/library/src/video.rs`: `sniff(head: &[u8]) -> Option<VideoCodec>` from
  the first 64 KB: RIFF `AVI ` → `strh`/`strf` fourcc (`H264`/`avc1`/`X264`
  → H264; `XVID`/`xvid`/`DX50`/`DIVX`/`MP4V`/`FMP4` → Mpeg4; `MPG2`/`mpg2`
  → Mpeg2; else `Other(fourcc)`); bytes `00 00 01 B3` → Mpeg2 (raw
  stream); `ftyp` at offset 4 → `Other("mp4")`; anything else `None`.
  Natively tested with synthetic headers.
- `ManifestEntry.bg_videos: Vec<VideoRef {name, path, codec}>` (serde
  default), filled by `import_song` from the movies `#BGCHANGES` names
  (reusing `backgrounds::unshown_files`, which already lists them) when the
  file exists in the import or in a shared folder; the import report's
  note "videos are not played" becomes "N videos will play / M in a format
  the game cannot play (codec)".
- Storage: linked imports (decision 33) link movies like other files
  (`bg/<path>` → `Link`); copying browsers copy a movie only when the new
  import option `import_videos` (default off; on since 2026-10-21) is on, else record it as
  `absent` with a note. Shared-folder movies: same rule, stored under
  `shared/` keys with the same option.
- `backgrounds::schedule` gains `BgImage::Movie(String)` segments for
  names that resolve to a playable video; the `-random-` marker still picks
  from images only (StepMania picks random movies; out of scope).

Verification: native tests for `sniff` and the schedule; headless Chrome
import of a scratch pack with the three codecs plus an unsupported one,
checking the report and the manifest.

**Done 2026-10-10.** What differs, and what later steps need:

- Formats: with every StepMania format playable (step 1's decision), the
  sniffer returns a `VideoFormat {container, codec}` (`platform::video`;
  serde as `{"container":"avi","codec":"h264"}`) for AVI, MP4/MOV,
  Matroska/WebM, Ogg, ASF, FLV, MPEG program, transport and raw streams;
  unrecognised bytes are `unknown` and still tried. Only AV1 is
  unplayable (and so never stored). A file is a movie by StepMania's
  extensions (`video::MOVIE_EXTENSIONS`), as `ActorUtil` decides, then by
  its bytes.
- MP4s usually keep their index after the media data: the top-level box
  sizes in the first 64 KB say where (`mp4_index_at`), and the import reads
  up to 4 MB from there for the codec. Of a deflated zip entry only the
  start is inflated (`zip::inflate_prefix`), so an MP4 inside a compressed
  zip keeps an unknown codec. All 188 local movies sniff as `ffprobe`
  reads them (`DDI_MOVIES=<dir> cargo test -p ddi-library local_movies`).
- Manifest: `bg_videos: [{name, format, stored}]`; `bg_shared` now lists
  absent movies as well as images (`absent_files`), and play time splits
  the shared ones (`LoadedSong::shared_videos`). The schedule takes the
  playable movie names and gives `BgImage::Movie` segments; until step 4
  draws them they show the song background (`shown` falls back), so play
  looks as before. `load_background` already returns a movie's blob,
  stored, linked or shared.
- Storage: linked imports link movies (`bg/<name>`); copying ones store
  them only with the new "also store background videos" box (setting
  `import_videos`, default off, on since 2026-10-21; added here rather than in step 5, since
  the import needs it), otherwise `stored: false` and a note. Shared-folder
  movies follow the same rule: copied as blobs under `shared/`, or, when
  linked, a `SharedLink {folder, path, entry}` JSON at the same key; a kept
  folder that such a link uses is not dropped as unused.
- Report: "N background videos will play", "kept N shared background
  videos", "left out N background videos (\"also store background videos\"
  is off)"; warnings for unplayable formats (named, e.g. "AV1 in
  Matroska") and for images or videos found nowhere; scripted animations
  are the only "not played" notes left.
- Checked in headless Chrome with a scratch pack (synthetic H.264 AVI, MP4
  with the index at the end, MPEG-2 program stream, AV1 MKV, a missing
  movie, a scripted animation, a shared movie and image): copied with the
  box off and on, linked through a kept OPFS folder (then re-read after
  removing the song folder: the folder and the shared link stay), and a
  deflated zip; the linked song autoplays past its movie changes on WebGPU
  and WebGL2 with every judgement top tier and no console errors.

## Step 4. Drawing movies (commit 4)

- `crates/render/src/background.rs`: a second background texture kind, YUV: three
  `R8Unorm` textures (Y, U, V) and a fragment shader variant that converts
  with BT.601 or BT.709 and limited or full range from a uniform; the
  `Backdrop` mix (crossfade) works unchanged across kinds. `Renderer::
  add_video(width, height)` returns an id like `add_background`;
  `update_video(id, planes)` writes the three planes with `write_texture`
  (odd sizes: chroma is `(w+1)/2`). A native WGSL validation test like the
  one in `crates/render/src/sprite.rs`.
- `crates/web/src/game_loop.rs`: `MovieState` per scheduled movie segment:
  `open` 1 s before the segment starts (decoder `open` + `want 3`); on each
  frame compute `movie_time = (song_time − segment.seconds) × rate`
  (`rate` from the change's field, default 1), apply loop as `movie_time
  mod duration` when known (`seek` on wrap), take the newest polled frame
  with `pts ≤ movie_time`, drop older ones, `want` as many as were
  consumed, upload at most one frame per display frame. Show nothing new
  while the decoder is behind (the last frame stays, as StepMania does).
  A frame decoded more than 0.5 s late twice is "cannot keep up" (step 5).
  Close the decoder when the segment ends and nothing else uses the movie.
- `shown()` in `library::backgrounds` resolves `BgImage::Movie` to the
  video's texture id or, before its first frame arrives, to the song
  background (so a change to a movie never flashes black).
- Memory: at most two movies open at once (current and the next segment);
  the YUV textures are reused when sizes match.

Verification: a scratch pack with a synthetic 30 fps clip whose frames are
numbered (`drawtext`), autoplayed headless on WebGPU and WebGL2; sample the
background pixel color at known song times to confirm the frame shown is
the one `movie_time` says (within one frame), including after a loop and
after starting mid-segment (`&song_offset` via the per-song offset or a
late `#BGCHANGES` beat); `__DDI_DEBUG` gains `video: {decoded, dropped,
late}`.

**Done 2026-10-10.** What differs, and what later steps need:

- The movie clock follows StepMania's source, not the sketch above
  (`Background.cpp`, `BackgroundEffects/Stretch*.lua`,
  `MovieTexture_Generic.cpp`, 5_1-new). Field 3 is the rate (`StringToFloat`:
  an empty field is 0, a frozen movie); field 5 = 0 is `StretchNoLoop` and
  field 6 ≠ 0 `StretchRewind` (field 7 names the effect directly): those
  start over at each change, `StretchNoLoop` holds its last frame. Every
  change naming a file shares one movie texture (`RageTextureManager`), so
  the default effect resumes where the file was when it lost focus, a
  restart resets that for the later changes, and once a change stops it
  looping it stays so (`backgrounds::movie_position`, `movie_loops`). A
  movie fading out is paused. A change to the movie already shown is kept
  when it restarts it or changes its rate. Looping restarts the clock at
  0.5 s, StepMania's "best effort" (`platform::video::LOOP_RESTART`).
- Deliberate differences: StepMania shows at most one frame per update and
  never drops one, so a slow display drifts behind the music; here the
  newest frame not after the clock shows, frames passed over are dropped,
  and the movie stays on the music. After a loop StepMania flashes frame 0
  and catches up; here it goes straight to the frame due. A movie whose
  change is earlier than StepMania's own start time is a little further
  in here. Chroma is sampled centre-sited (H.264 and MPEG-2 are
  left-sited: half a luma pixel, invisible on a dimmed background).
- `platform::video::MovieTrack` is the playback policy, natively tested
  with a fake decoder: frames kept three ahead; the first frame of a run as
  soon as it arrives; seeks when the clock jumps (not when the decoder is
  merely slow: its frames show as they come, counted late), never while a
  seek is unanswered; a run from the start keeps its frames (up to 24 MB)
  and, reaching the end within them, plays every later lap from memory
  without seeking (a seek per lap would be slower than a short movie's
  lap); the end learned by one track seeds the movie's next ones; laps
  saturate. The worker reports the file's last frame time at the end even
  when a seek past it decoded it without handing it over
  (`ddi_last_time`).
- `crates/web/src/movies.rs` (`MovieDeck`): the current and next movie segments
  (opened 2 s ahead) at most; a decoder moves to its movie's next segment
  instead of reopening the file; one texture per movie, shown only once it
  holds a frame of the current run (a retry or a restarting change shows
  the song background until then); a movie that fails shows the song
  background and is tried again on a retry, with a new worker if the old
  one stopped; decoding stops when the song ends (the results show the
  song background). The renderer's YUV kind (three `R8Unorm` planes,
  BT.601/709, limited/full range, linearised on sRGB targets) draws behind
  the field with the images' brightness and crossfades.
- Checked headless on WebGPU and WebGL2 with numbered clips (each frame a
  color coding its number) read back from the screen at chosen song
  times (`window.__DDI_SONG_TIME`): first run, image between, resume,
  rewinding loop (from memory), double rate, a long clip wrapping at its
  end, a change at a negative beat (joined 8 s in), two movies alternating
  every 0.5 s, one movie in consecutive segments with rewinds and a rate
  change, a broken and a missing movie, a retry; every sample on the frame
  due. A local pack song (H.264 640×360) plays at 60 fps with no late or
  dropped frame. An independent review (movie clock against StepMania,
  the app's lifecycle, the render path) found the resume-past-the-end
  freeze, the per-lap seeking of short loops, slow-seek live-lock, the
  per-file texture sharing and the rest fixed above.
- Step 5's "cannot keep up" rule can read `MovieStats::late` (and
  `dropped`) from `MovieDeck::stats`.
- Songs without background changes: StepMania's `Song::TidyUpData` plays
  the only movie among the song folder's own files from beat 0, without
  looping ("DWI style"), when neither layer has a change
  (`backgrounds::implicit_movie`; the import keeps it like a named one).
  Two local songs rely on it (Koi hadou Moro Hadou OK Houteishiki!!, DDR
  2014; REVOLUTION, DDR 2013) and play.
- Fit: backgrounds and movies are both covered (StepMania's default
  `BackgroundFitMode`, `CoverPreserve`). Many pack movies are 4:3 pictures
  pillarboxed in a 16:9 frame next to a 4:3 background still, so on a
  wide screen the change looks like a zoom; StepMania's other fit modes
  (`FitInside`, `FitInsideAvoidLetter`, `FitInsideAvoidPillar`,
  `CoverDistort`) align them at the cost of bars. Step 5 adds that
  preference to the options; cropping a movie's own black bars would align
  them without bars (not in StepMania; later, if wanted).

## Step 5. The setting and the auto rule (commit 5)

- The background frame (decided 2026-10-10, the maintainer's idea): pack
  assets were drawn for a cabinet's screen, not for the player's, so
  backgrounds and movies are fitted (StepMania's `CoverPreserve`) into a
  virtual frame, and outside it the screen shows a blurred, dimmed
  extension of what is in the frame (moving with the movie; a small blur
  pass at low resolution). `Settings.background_frame`: `Auto` (default),
  `4:3`, `16:9`, `Screen` (the whole display: today's behaviour,
  StepMania's on a wide display).
  - Auto takes the song's movie picture: its frame less its own black bars
    (JOMANDA's movie, DDR 2014, is a 4:3 picture pillarboxed in 852×480,
    so the frame is 4:3, its 4:3 still covers it exactly and the bars are
    cropped: no jump at the change, as on the cabinet). Without a movie,
    the song background's shape; with several movies, the first one's.
    (KUNG FU FIGHTING, the song that raised this, has a full 16:9 movie
    and a 4:3 still: its frame is 16:9 and the change still zooms; the
    4:3 setting lines the two up there.)
  - A local survey (188 songs with one movie, 2026-10-10): 70 have a 4:3
    still and a full 16:9 movie, 30 both 4:3, 22 a 16:9 still and a 4:3
    movie, 12 both 16:9, 24 a square jacket as background, about 25 a
    movie with bars inside its frame. Stills and movies come from
    different releases, so the movie, which plays most of the song, sets
    the frame; where the still differs in content it still zooms at the
    change, no worse than now.
  - Bars are found before the movie shows (a frame change mid-song would
    be a jump of its own): the worker samples a handful of frames spread
    through the movie while the start prompt is up, skipping all-black
    ones (fade-ins), and takes the largest non-black area that stays
    consistent; about a second per movie, overlapped with the prompt.
- `Settings.video: VideoMode {Auto, On, Off}` (lenient, default Auto);
  options page: "Background videos" with the three choices and one line of
  explanation. (The `import_videos` checkbox came with step 3.)
- Auto: while a movie is being drawn, if `FpsMeter.fps` stays below 0.8 ×
  the estimated refresh rate for 3 consecutive seconds, or the decoder
  reports "cannot keep up", stop the video for the rest of the song (the
  song background shows), remember `video_stopped: Some(reason)` in the
  session, and show it on the results ("video was turned off for this
  song: frames were being dropped" with a link to Options). Never during
  the first 2 s of a movie (textures warming up). `On` never stops; `Off`
  never opens a decoder or fetches the module.
- The start prompt shows "loading the video decoder… 40 %" while the
  module downloads, and the song can be started before it finishes (the
  movie joins when ready).

Verification: force the rule with a debug query parameter (`&slow=1`
making the loop sleep) in headless Chrome and check the results card;
autoplay stays all top tier throughout (video never touches judging).

**Done 2026-10-10.** What differs, and what later steps need:

- The frame snaps to a cabinet shape: Auto takes the nearest of 4:3 and
  16:9 (split at their geometric mean, 1.54), so a square jacket fills a
  4:3 frame and an ultrawide picture a 16:9 one. It settles once a movie
  frame shows, or when the song starts with no probe running, and never
  changes after that (`PlayView::frame_aspect`, `ddi_shell::play_view`). The renderer draws the
  layers cover-fitted into the frame through the viewport. A separate
  full-screen base uses the same current layers, cover-fitted in the
  opening source's aspect ratio, Gaussian-blurred (σ = 6, radius 18 at
  up to 256 pixels) and drawn at 0.2 over #05020d. It remains present
  when the content frame fills the screen. Static layers reuse this
  encoded, premultiplied intermediate; changed crossfade weights and
  YUV, NV12 or direct RGB movie uploads invalidate it. The prompt/play
  entrance temporarily adds a softer copy at up to 1024 pixels; see
  `docs/plans/theme.md`, “Into the song”. Both targets cap resolution at
  the opening image's size so small images keep the menu's blur strength.
- The probe runs in the worker (`probe` message): six frames at 15–90 % of
  the duration (or at 1–20 s when it is unknown), each the first after a
  new shim export, `ddi_seek_key` (keyframe at or before the time, no
  exact decode; under 2 ms a sample on the clips). Without a keyframe
  index (MPEG-TS) a seek can land past the last keyframe; that sample is
  redone with `ddi_seek`. The Y planes come back and
  `platform::video::picture_bounds` takes the union of the non-black
  areas (a row or column is black at mean luma ≤ 28 and no sample above
  80, limited range; scaled for full range), skipping all-black frames.
  Sample aspect ratios are ignored, as StepMania ignores them. The module
  check (`check.mjs`) now runs six keyframe seeks on every clip and
  checks each gives a frame decoded straight through.
- The automatic rule is `platform::video::VideoGuard`, natively tested: a
  movie (each new segment) warms up for 2 s, then three measured seconds
  in a row below 80 % of the refresh rate measured before the play, or
  two in a row with at least two late frames each (one stall, a
  collection pause, makes one burst, not two), turn the movies off for
  the rest of the play. Retry plays them again. The results card says
  "video was turned off for this song: frames were being dropped" (or
  "the decoder could not keep up") with a link to the options. The
  refresh rate is the most frames counted in one of the last four
  seconds, snapped to a common panel rate. Until 2026-10-14 the shortest
  frame interval also counted, but Firefox's frame timestamps jitter by
  several milliseconds, so at a steady 125 fps it read a 165 Hz screen
  and turned every movie off after a few seconds.
- The worker starts, and fetches the module (`load` message), as soon as
  the first movie file of the song is read, during the start prompt;
  the prompt shows "loading the video decoder… N %" and the song can
  start at any time. Off reads no movie file: no worker, no fetch.
- Verified on JOMANDA (local, 852×480 H.264 with bars): the probe found
  (106, 0, 640, 480), as `cropdetect` does; full plays on WebGPU and
  WebGL2 all top tier with 3714 frames shown, none dropped or late; with
  `&slow=1` the movie turned off about 5 s in, the card said so and the
  judgements stayed all top tier; with On and `&slow=1` it played on at
  24 fps; Off fetched nothing. Throttled to 1.5 MB/s the prompt counted
  from 3 % to 99 %.

## Step 6. WebCodecs for H.264 (commit 6)

- `crates/library/src/avi.rs`: a RIFF/AVI demuxer that yields the video stream's
  chunks with frame index, keyframe flag (`idx1` `AVIIF_KEYFRAME`, or the
  `movi` scan when there is no index) and the stream's `scale`/`rate`;
  natively tested on a generated clip. H.264 in AVI is Annex B with
  in-band SPS/PPS, which is what `VideoDecoder` takes with no
  `description`.
- A second `VideoDecoder` implementation (`crates/web/src/web/webcodecs.rs`):
  `isConfigSupported({codec: "avc1.<profile from SPS>", optimizeForLatency: true})`,
  chunks as `EncodedVideoChunk {type: key|delta, timestamp: index × scale /
  rate × 1e6}`; output `VideoFrame`s uploaded with
  `copy_external_image_to_texture` (`ExternalImageSource::VideoFrame`, both
  backends) into an RGBA background texture, then `close()`d. Runs in the
  worker too (it holds the file), with the `VideoFrame` transferred.
- Selection per movie: H.264 and `isConfigSupported` → WebCodecs; else the
  FFmpeg module. The sniffed codec in the manifest makes the choice
  without opening the file, so the module is fetched only when a song's
  movies need it (research 5.1–5.2).

Verification: headless Chrome plays an H.264 AVI through WebCodecs (debug
state says which decoder); Firefox and Safari by the maintainer.

**Done 2026-10-10.** What differs, and what later steps need:

- Frames are copied out (`VideoFrame.copyTo`, I420 or NV12) into the
  module's YUV planes and closed at once, instead of
  `copy_external_image_to_texture`: the track keeps frames queued ahead
  and short movies whole, and a hardware decoder stalls when its few
  output buffers are held. The upload, the shader and the track are the
  module's, unchanged. It runs on the page, not in the worker: the
  decoding is the browser's, off the main thread; the page reads the
  chunks (`Blob.slice`, 1 MB at a time) and copies each frame.
- Frames are known by their own chunk (carried in the chunk timestamp),
  never by the order the browser gives them out in: Chrome reorders by
  the bitstream, Firefox and Safari by the timestamps (the review found
  this; Chrome alone would have hidden it). Each chunk's picture order
  count comes from its slice header (`h264::PictureOrder`, POC types 0
  and 2), and `h264::OutputOrder` replays FFmpeg's
  `h264_select_output_frame` with the SPS's fixed reorder delay: which
  picture each packet releases (stamped with that packet's frame), which
  it drops, and the drain at the end. The frames go out in that order
  with those times; one the browser never gives out is skipped after
  eight later ones. `optimizeForLatency` is not set (Firefox stops
  reordering with it). Seeks are the module's (`seek_start` backs off by
  the delay; `ExactSeek` holds up to the target; a late first frame goes
  back 0.5 s, doubling, four times, then from the start for good).
- A local check against FFmpeg's own decode
  (`crates/library/tests/local_h264.rs`): all 93 local H.264 AVIs give out the
  pictures FFmpeg does, in its order (each frame's packet, `pkt_pos`) and
  with its times (`pkt_dts`); 78 have delay 0, 9 delay 1, 6 delay 2;
  every keyframe of their indexes is an IDR, and every one has the
  restriction, POC type 0 and progressive frames. In headless Chrome,
  `#/video-check?decoder=both` on 12 of them (delays 0–2, 304×176 to
  1280×720, BT.601 and BT.709) gave every frame the module's time and
  pixels, and every seek was exact.
- Left to the module: no bitstream restriction (FFmpeg grows the delay
  as it sees reordering), interlaced, not 8-bit 4:2:0, POC type 1, no
  index, a start keyframe that is not an IDR (other non-IDR keyframes go
  in as delta chunks), and anything the browser refuses. A movie the
  browser fails on, or whose decoder stays silent 4 s with frames wanted,
  moves to the module, which the track seeks to where the movie stands
  (checked with a copy whose index was shifted by two bytes: the probe
  and the movie moved to the module, 604 frames shown by 20 s, none
  late). A memory-management reset (MMCO 5) is not modelled; no local
  stream has one. FFmpeg's probe rule is kept: a B slice in the first
  chunks of a stream whose SPS says no delay holds one frame back.
- `library::avi` reads the stream header (with `dwStart`: frames count
  from it, as in FFmpeg), the extradata (`strf` after its 40-byte header:
  the parameter sets, in Annex B before every IDR, or an `avcC` record as
  the decoder's description) and the OpenDML index when there is one,
  else the legacy `idx1` (looked for past `JUNK`); frame numbers count
  empty chunks and repeated entries without making packets of them. On
  the 163 local AVIs its video packet counts are FFmpeg's. The parsers
  take hostile input without panicking (checked arithmetic; FFmpeg's SPS
  limits: bit depth 8–14, a crop smaller than the picture, at most 16
  reorder frames).
- The module is fetched only for a movie that needs it: a song whose
  movies are all H.264 AVIs never downloads it (JOMANDA, full plays on
  WebGPU and WebGL2: no request for it, all top tier, 3714 frames shown,
  none dropped or late), and its black-bar probe samples IDR keyframes
  through WebCodecs. `window.__DDI_VIDEO_DECODER = "module"` forces the
  module (tests); `__DDI_DEBUG.video.decoders` names each open movie's.
  `#/video-check?decoder=both` runs both decoders on each file and
  compares every frame's time and pixels: the check to run in Firefox
  and Safari.
- Only YUV frames give the module's pixels. Firefox on macOS hands out
  `BGRX` (already converted, with its own guess at the matrix and range),
  from its hardware decoder and with `hardwareAcceleration:
  "prefer-software"` alike (the maintainer's check, 2026-10-10). After
  the first RGB frame the session takes the browser's frames as they are
  (the direct path, follow-up commit): each `VideoFrame` becomes an
  `ImageBitmap` (`createImageBitmap`, on the GPU; the frame closes at once
  and the decoder has its buffer back), copied into an RGBA texture with
  `copy_external_image_to_texture` and drawn like a still background,
  with no copy through memory, so an old machine keeps hardware decoding.
  (wgpu's WebGL2 backend takes a bitmap but not a `VideoFrame` without
  web-sys's unstable APIs: it panicked.) A bitmap is kept until the frame
  after its upload (WebGL2 copies at submit); the first copies are
  checked in an error scope, and a failure moves every movie to the
  module. Such frames are never kept for later laps (a lap decodes
  again), and the probe reads their luma from the RGB. Usually the probe
  sees the RGB during the start prompt, before any movie opens.
  `window.__DDI_FAKE_RGB = true` makes copied-out frames count as RGB,
  to check this in Chrome: there JOMANDA played the direct path on WebGPU
  and WebGL2, all top tier, about 605 frames shown by 20 s, none late.
- `#/video-check?decoder=both` shows each file's frame from both decoders
  side by side (frame 900, 30 s in, or 30 in a short movie), and for
  frames in the browser's colors compares times only and measures the
  colors: the mean difference (of 255) from the module's frame converted
  under BT.601 and BT.709, limited and full range. Chrome's own
  conversion came out closest to what the module uses (BT.601 limited
  0.6 for 640×360, BT.709 limited 0.4 for 1280×720).
- Firefox on macOS (maintainer, 2026-10-11): every file's times match the
  module's; its conversion is closest to BT.709 limited for every size
  (mean difference 0.3–0.7 of 255; against BT.601 limited, which the
  module uses for SD, 1.1–2.2), no difference visible side by side, so it
  is left as it is.
  Seeks with two frames of delay used to stop near a movie's end: Firefox
  holds frames back and gives them out in timestamp order, copied frames
  waiting on a held one counted toward the frames in flight, and the nudge
  only looked at the decoder's. It now nudges whenever the queue is
  starved and blocked; the four such files seek 53 or 54 of 53 or 54
  exact. JOMANDA plays on the direct path (`browser_frames: "direct"`,
  none dropped or late).

## Step 7. Documentation and handover

- `docs/PLAN.md`: phase 8 row (video done, what is left: overlays,
  DanOni back/mask), decisions 34 (video pipeline) and 35 (the setting),
  risks (module size, codecs the module does not have, Firefox/Safari
  worker differences).
- `.claude/skills/verify/SKILL.md`: how to run the module check, the
  synthetic clips, the debug state, the `&slow=1` parameter.
- `AGENTS.md`: one line under Layout for `video/` and one under Commands
  for `just video`; keep it short.
- Credits: FFmpeg entry generated from `video/FFMPEG.toml` with the version
  and a link to the source tag and the configure line (LGPL notice).

**Done 2026-10-10.** What differs:

- Decision 34 (the background frame, step 5) already holds the setting, so
  the pipeline is decision 35; the risks name the module's size, AV1, and
  how WebCodecs differs per browser.
- `ddivideo.LICENSE.txt`, served next to the module, now starts with a
  notice (FFmpeg's version, the unmodified source tarball and tag, how
  the build script rebuilds the module, also against a modified FFmpeg)
  and holds every licence text the module needs: FFmpeg's LGPL 2.1,
  zlib's, and wasi-libc's MIT with the musl and cloudlibc notices (the
  wasi-sdk tarball ships none: the build downloads them from wasi-libc at
  the commit wasi-sdk 34 builds, pinned by hash in `FFMPEG.toml`).
  compiler-rt (Apache 2.0 with LLVM Exceptions) needs no notice in
  compiled form and is named only.
- `xtask gen-credits` reads `video/FFMPEG.toml`: `CREDITS.md` and the
  Credits screen have a "Video decoder" section with FFmpeg's version,
  licence, source tarball (with its SHA-256) and tag, the other parts of
  the module, a link to the licence texts and the configure flags.
- The source tarball the credits named was ffmpeg.org's until 2026-10-11;
  since then `xtask stage-video` serves the release tarball the build
  checked next to the module (`video/ffmpeg-<version>.tar.xz`, 12 MB, not
  downloaded by players) and refuses to stage the module without it, as
  LGPL 2.1 §4 asks (source offered from the same place); the credits and
  the notice link that copy, ffmpeg.org's as the release. CI keeps the
  tarball with the module (in the `build-inputs` asset since 2026-10-27).
- "Without the module" below: movies that fail are now named on the
  results card once, after the song ("3 videos could not play: the video
  decoder is not included in this build; the song background showed"),
  besides the start prompt's line. Checked on a bundle with `video/`
  removed and on the full one (no line).

## Step 8. The opening still, and frames lost in Firefox (2026-10-16)

**The song's picture from its opening movie** (maintainer's decision,
2026-10-16; `docs/plans/theme.md`, the selected song's background). When
a song's first background change is a movie at or before its first note,
the frame that movie shows when its change starts is the song's picture in
song select's backdrop, behind the start prompt, and in the field before
the change; otherwise its `#BACKGROUND` stays, as before.

- The rule is `backgrounds::opening_movie` (natively tested): segment 1 of
  the play's schedule is a movie, and it starts at or before the earliest
  first note of the song's playable charts, each on its own timing.
  Background changes are the song's, not a chart's: StepMania 5.1 reads
  `#BGCHANGES` only among the song's tags (`NotesLoaderSSC.cpp`), so one
  still serves every chart, and a chart with split timing whose first note
  comes before the movie counts like any other. A song without changes
  and with one movie (StepMania's DWI rule, step 4) qualifies from beat 0.
- "The frame at that point" is `movie_position` where the change starts,
  or at the play's first drawn frame when the change is earlier:
  `backgrounds::PLAY_START`, −0.8 s, the one constant the web shell's
  start lookahead (`play.rs`) is taken from, since play draws from there
  while the music is scheduled. Bad Apple!! (`#OFFSET:1.660`, the movie at
  beat 1, −1.23 s) is joined 0.43 s in, as play joins it, and the movie
  runs on from the still (review, 2026-10-16: at first song second 0 was
  used, so the cut jumped back 0.8 s). The frame is the one a play draws
  there: `movies::frame_at` decodes it through the browser's decoder or
  the module, chosen as play chooses (falling back the same way), and
  picks it with a `MovieTrack`. A looping movie whose position may be past
  its end (a short clip from a negative beat) has its end learned first
  (a seek past it reports it), and the frame is taken at the wrapped
  position with StepMania's 0.5 s loop restart, as play wraps it. In play,
  such a short loop starts over from 0 to keep its frames; the track now
  catches up unseen (`MovieTrack`, `CATCH_UP_SECONDS`, natively tested)
  instead of flashing the frames behind the clock and counting them late.
- Taken after the import, as `still.jpg` with the song's files (copied,
  linked and zip imports alike; linked songs keep it in the browser, like
  their banner), at the movie's size scaled down to 1280 px on the longest
  side (what background-change images are kept at): 640×480 and 1280×720
  frames take 3–100 KB at JPEG quality 0.9 (every browser's canvas encodes
  JPEG; Safari's no WebP). Decoded planes are converted on the CPU as the
  shader converts them (`VideoFrame::rgba`: centre-sited chroma
  interpolated as the sampler does, then `yuv_to_rgb`, natively tested);
  a browser frame in its own colors (Firefox's direct path) is drawn as
  the browser draws it. Song select and the prompt read the JPEG and never
  load the decoder. The stills are taken in a pass after the import (since
  the review: the report and the songs show at once, the status line says
  "taking pictures from the songs' videos… N of M", the next import never
  waits, and the song list reloads when they are done; Checks went from
  0.6 to 4 s in Firefox when they were taken inside the import). A frame
  that does not come in 20 s is tried again later, not recorded as a
  failure. The record keeps what became of it
  (`ImportedSong::still`: `taken` with movie, position and size,
  `no_movie`, or `failed` with the reason); a movie that cannot be decoded
  leaves the `#BACKGROUND` and a line in the import's details. A movie not
  stored (copied without "also store background videos") never plays, so
  it is no opening movie either.
- Songs imported before have no `still` in their record (the format is
  unchanged otherwise; nothing to re-import), and one that recorded
  `no_movie` before its shared folder was imported is looked at again
  when its opening movie is found now: the first play takes it
  during the start prompt, with the video setting not off (Off never
  loads a decoder), and the prompt switches to it when it arrives; song
  select shows it from then on. An idle pass in song select was left out
  on purpose: it would load the 2.4 MB module while the player browses.
  The fill and the play share one worker (`VideoWorker::shared`), so the
  module is fetched and compiled once.
  A decoder that could not load (offline, no module) leaves the record
  unchanged, to be tried again.
- Blank stills (the lead's refinement of the maintainer's rule, for the
  maintainer to overrule): Bad Apple!!'s still is black, its opening
  frame, and a blank still shows nothing of the song where the backdrop
  is meant to show it. A still is blank when nearly uniform and near black
  or white (`ddi_platform::video::blank_picture`: BT.601 luma spread at
  most 3 of 255, at most 0.5 % of the pixels further than 16 from the
  mean, mean within 32 of either end; natively tested: a dim silhouette,
  Bad Apple!!'s 153 s frame with luma about 20 and spread 6, is a
  picture); it is
  decided when the still is taken and kept as `blank` in the record
  (stills taken before it was kept get it on their next play). Song
  select's backdrop and the results then show the `#BACKGROUND`; the
  prompt and the field keep the still, so the cut into the movie stays
  seamless.
- In play the still is `BgImage::Still`: `backgrounds::shown` puts it in
  place of the song background before the first change, and in place of
  the opening movie until its first frame while the movie is expected to
  play (`MovieDeck::opening_plays`), so the cut is seamless. A movie that
  does not play (failed, turned off by the automatic rule) shows the
  `#BACKGROUND` from its change on, as StepMania would; with Video off the
  still is not used in play at all, and the prompt shows the
  `#BACKGROUND` too, so its cut matches (the lead's call after the
  review). StepMania's return to the song background at the last beat
  (and a change naming it) shows the `#BACKGROUND` itself. The automatic
  background frame takes the still's shape until the black-bar probe
  answers. The results' backdrop is the still (the `#BACKGROUND` when
  blank), kept in one place so the order is fixed.
- The start prompt now draws the song's picture behind it (the still, else
  the `#BACKGROUND`) at the play's background brightness, with the field
  filter at the chart's width (doubles and pump included) and scroll
  direction, through the play's own drawing path with an empty field,
  from the prompt until the music starts, so the prompt, the field and the cut to the movie are one
  picture. `__DDI_DEBUG.still` (the still is loaded) and
  `prompt_backdrop` (`still`, `background`, `none`) say what shows.
- Checked headless in Chrome (WebGPU and `gfx=gl`) and Firefox on a
  scratch pack (a numbered-color clip from beat 0, H.264 from beat −8,
  the same clip after the first note, a broken file) and on local packs:
  Bad Apple!! (DivX 3 AVI, module), BAD (1920×1080 H.264 MP4, stored
  1280×720), BANG BANG (1280×720 MP4), 1116 (H.264 AVI, WebCodecs; in
  Firefox the direct path). The pixel left of the field is the same on the
  prompt and at the start of play; the beat −8 clip's still is frame 118
  (3.93 s in); the late movie keeps its `#BACKGROUND`; the broken one says
  "could not be decoded" in the details; records stripped of their still
  got it on their first play. Full autoplays stay all top tier.

**Frames lost in Firefox.** The maintainer's Firefox on macOS played Bad
Apple!! "a bit laggy" and once turned it off. What was measured:

- Real Firefox 158 on this Mac has a WebGPU adapter (a headed run; headless
  ones have none and play on WebGL2), so the maintainer's plays run on
  WebGPU, which the headless checks never covered. Headed and headless,
  WebGPU and WebGL2, Bad Apple!! plays at 120 fps with no late frame on an
  idle machine; the movie path costs 0.02–0.12 ms of the main thread a
  frame (decoding is in the worker). The lag did not reproduce as such.
- What did: on a loaded machine (load average 33–38 from parallel builds)
  headless Firefox fell to about 60 fps in bursts, and the automatic rule
  turned the movie off, before and after the changes below, although the
  movie was not the cause: a page busy with something else (an init script
  spinning 12 ms a frame) turned it off the same way, with the movie
  costing 0.05 ms a frame.
- Garbage per frame: the worker sliced a new `ArrayBuffer` for each
  frame's planes (460 KB at 640×480), the page copied it into a new `Vec`,
  WebCodecs frames made two more. Each is now reused: the page gives the
  buffer back to the worker (transferred, `recycle`), planes go into kept
  `Vec`s once uploaded (`video::spare_planes`, `recycle`; both sides drop
  the oldest when full, so a movie of another size takes over), and the copy of
  a browser frame goes through a kept scratch buffer. In one headed
  WebGPU run each under that load, frames over 25 ms went from 16 to 0
  (the longest from 52 to 17 ms); headless runs are dominated by the
  machine's load, either way.
- The automatic rule (`VideoGuard`, natively tested) now blames the movie
  only for sustained loss the movie causes. A second with a frame over
  250 ms (a hidden tab, a compile, a collection, a seek catching up)
  starts the warm-up again. Three slow seconds no longer turn the movie
  off at once: they pause it (decoding and uploads stop, the frame shown
  stays) for a trial of three seconds of wall time at most (a second
  with a stall counts as not keeping up; since the review, a trial
  through stalls or a hidden tab could otherwise last the song); when
  the display then keeps
  up (two seconds at 80 % of the refresh rate and 15 % of it faster than
  the slow seconds), the movie was the cause and goes off as before; when
  it does not, it plays on from where the music is, and dropped frames are
  not held against it for the rest of the play. A decoder that falls
  behind (late frames two seconds running) still turns it off. Checked in
  headless Firefox: the busy page paused the movie, found the display slow
  without it, and played it to the end; `&slow=1` (cost while the movie
  plays, now not while it is paused) paused it about 5 s in and turned it
  off two seconds later, with the results' note; autoplay all top tier in both.
- For the maintainer's Firefox: the debug overlay now has a `video:` line
  (frames decoded, shown, dropped and late, the main thread's ms a frame
  for the movies and the worst, and "turned off" with the reason), next to
  the frame rate, the worst frame and the clock drift. Laggy with that
  line near 0 ms and nothing late means frames are lost elsewhere (the
  WebGPU backend, the compositor, the machine); then the same song with
  Video off, or with `?gfx=gl`, tells whether the movie or the backend
  costs them. `__DDI_DEBUG.video` adds `update_ms`, `update_ms_max`,
  `paused` and `guard` (`watching`, `trial`, `excused`).

## Step 9. Movies on the second layer (2026-10-16)

`#BGCHANGES2` plays (PLAN.md decision 48), its movies too. The decks
(`crates/web/src/movies.rs`, `crates/desktop/src/play/movies.rs`) take both layers'
schedules and decode what `backgrounds::movie_segments_at` names: each
layer's current and next movie segment, a file current on both layers
once (by the segment that started last, whose decoder was readied for its
start), so one texture per file, as StepMania's texture manager keeps one
per file. A decoder handed to another segment of its file seeks only when
the movie does not run on from where it was. Positions come from
`backgrounds::movie_position_in`: a file shown on both layers advances
once per layer showing it (StepMania's two sprites each update the shared
texture's clock), a restarting change on either layer starts it over for
both (a `MovieTrack` whose position goes back more than
`SEEK_BACK_SECONDS` within a lap seeks there; it used to hold its frame
until the position caught up), and a no-loop change on either stops it
looping from then on, mid-segment too (`movie_loops_in`, set each frame).
The automatic rule watches one drawn movie and keeps it while it is drawn,
so a change on the other layer does not start its warm-up again; it pauses
or turns off both layers' movies. `__DDI_DEBUG.video.layers` gives each
open decoder's layer (1 or 2). The probe that sets the background frame
stays the first layer's first movie. The opening still is the first
layer's only (step 8): a second-layer movie is never the song's picture,
and shows nothing until its first frame (the first layer shows through),
where the first layer's would show the song background.

Both shells' decks share their segment logic since 2026-10-20
(`ddi_session::movies::MovieSlots`, tested natively with a fake decoder):
which segments have a decoder, retargeting and closing them, the feed
loop, what shows, failures, the automatic rule's pause and turn-off, stop
and reset. The shells keep what is theirs through `MovieShell` (opening a
decoder, the web's WebCodecs-to-module fall back, desktop recycling a
replaced early frame's planes, the worker or helper started again after it
stopped) and make the textures and upload the frames `update` returns.
Every close now learns the movie's end for its later tracks (the web
learned it only when a decoder closed mid-play, not at the song's end),
and `MovieSlots::version` changes with anything `shown_ids` would show, so
both shells keep the backdrop's texture list
(`ddi_session::movies::BackdropTextures`) until an image or a movie
changes rather than building it every frame.

## Settings' movie tiles: a stand-in until a bundled song has a movie

Settings' Background videos and Random movies show the play's screen
over a movie (`docs/plans/ui-levels.md`, section 28). No bundled song has
a movie, so that movie is a stand-in made in code
(`ddi_render::field_preview::mock_movie`). The maintainer (2026-12-03):
"we should mark to update this when (and we eventually should) have a
built-in song that has a background video." **When a bundled song has a
movie**, those tiles show that song's movie, decoded as a play decodes
it, and the stand-in goes.

## Without the module

The app must keep working when `target/video/ddivideo.wasm` is absent
(`DDI_NO_VIDEO=1`, a Windows build host, a site copied without `video/`):
movies in a format WebCodecs handles still play; the others show the song
background, and the results card says "video decoder not included in this
build" once. The fetch of a missing module is a 404 handled like any
load failure, never a crash.

## Order of work and what to measure first

1. Steps 1–2 settle the only open questions (the module in a worker in all
   three browsers; Firefox/Safari decode speed). Stop and report after
   them if any browser cannot run it.
2. Steps 3–5 are the feature.
3. Step 6 is an optimisation for H.264 (the module already decodes it) and
   can slip.

Each step: native tests where the code is native, headless Chrome on
WebGPU and WebGL2 for the rest, an independent review before the handover
of steps 2, 4 and 6 (worker protocol, scheduling, demuxer), and a
suggested commit message. Adversarial inputs for the demuxer and the
sniffer are welcome (truncated AVIs, huge chunk sizes, zero-size streams),
run under the memory watchdog like every ad-hoc binary.

## Appendix A. The shim as validated on 2026-10-09 (RGBA variant)

Step 1 changes it to hand over planes; this is the version that was built
and measured.

```c
// Decoder shim: opens a file through libavformat, decodes the best video
// stream, converts frames to RGBA. Exported for the worker.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <libavformat/avformat.h>
#include <libavcodec/avcodec.h>
#include <libswscale/swscale.h>
#include <libavutil/imgutils.h>

#define EXPORT __attribute__((visibility("default"), used))

// wasi-libc declares `clock()` but this sysroot does not define it;
// libavutil's random seed calls it.
#include <time.h>
clock_t clock(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (clock_t)(ts.tv_sec * 1000000 + ts.tv_nsec / 1000);
}

typedef struct {
    AVFormatContext *fmt;
    AVCodecContext *dec;
    AVPacket *pkt;
    AVFrame *frame;
    struct SwsContext *sws;
    int stream;
    uint8_t *rgba;
    int width, height;
    double time_base;
} Video;

EXPORT Video *ddi_open(const char *path) {
    Video *v = calloc(1, sizeof *v);
    if (!v) return NULL;
    if (avformat_open_input(&v->fmt, path, NULL, NULL) < 0) goto fail;
    if (avformat_find_stream_info(v->fmt, NULL) < 0) goto fail;
    const AVCodec *codec = NULL;
    v->stream = av_find_best_stream(v->fmt, AVMEDIA_TYPE_VIDEO, -1, -1, &codec, 0);
    if (v->stream < 0 || !codec) goto fail;
    AVStream *st = v->fmt->streams[v->stream];
    v->dec = avcodec_alloc_context3(codec);
    if (!v->dec || avcodec_parameters_to_context(v->dec, st->codecpar) < 0) goto fail;
    v->dec->workaround_bugs = 1;
    v->dec->error_concealment = 3;
    if (avcodec_open2(v->dec, codec, NULL) < 0) goto fail;
    v->pkt = av_packet_alloc();
    v->frame = av_frame_alloc();
    v->time_base = av_q2d(st->time_base);
    return v;
fail:
    avcodec_free_context(&v->dec);
    avformat_close_input(&v->fmt);
    free(v);
    return NULL;
}

EXPORT int ddi_width(Video *v) { return v->dec->width; }
EXPORT int ddi_height(Video *v) { return v->dec->height; }
EXPORT const char *ddi_codec(Video *v) { return avcodec_get_name(v->dec->codec_id); }
EXPORT double ddi_duration(Video *v) {
    return v->fmt->duration > 0 ? v->fmt->duration / (double)AV_TIME_BASE : -1.0;
}

// Decodes the next frame into the RGBA buffer; returns its presentation
// time in seconds, -1 at the end, -2 on error, -3 without a timestamp.
EXPORT double ddi_next(Video *v) {
    for (;;) {
        int r = avcodec_receive_frame(v->dec, v->frame);
        if (r == 0) break;
        if (r == AVERROR_EOF) return -1.0;
        if (r != AVERROR(EAGAIN)) return -2.0;
        r = av_read_frame(v->fmt, v->pkt);
        if (r < 0) {
            avcodec_send_packet(v->dec, NULL);
            continue;
        }
        if (v->pkt->stream_index == v->stream) avcodec_send_packet(v->dec, v->pkt);
        av_packet_unref(v->pkt);
    }
    AVFrame *f = v->frame;
    if (f->width != v->width || f->height != v->height || !v->rgba) {
        v->width = f->width;
        v->height = f->height;
        free(v->rgba);
        v->rgba = malloc((size_t)v->width * v->height * 4);
        sws_freeContext(v->sws);
        v->sws = NULL;
    }
    v->sws = sws_getCachedContext(v->sws, f->width, f->height, f->format, v->width, v->height,
                                  AV_PIX_FMT_RGBA, SWS_BILINEAR, NULL, NULL, NULL);
    uint8_t *dst[1] = { v->rgba };
    int stride[1] = { v->width * 4 };
    sws_scale(v->sws, (const uint8_t *const *)f->data, f->linesize, 0, f->height, dst, stride);
    int64_t pts = f->best_effort_timestamp;
    double t = pts == AV_NOPTS_VALUE ? -3.0 : pts * v->time_base;
    av_frame_unref(f);
    return t;
}

EXPORT uint8_t *ddi_rgba(Video *v) { return v->rgba; }

EXPORT void ddi_close(Video *v) {
    if (!v) return;
    free(v->rgba);
    sws_freeContext(v->sws);
    av_frame_free(&v->frame);
    av_packet_free(&v->pkt);
    avcodec_free_context(&v->dec);
    avformat_close_input(&v->fmt);
    free(v);
}

EXPORT void *ddi_malloc(size_t n) { return malloc(n); }
EXPORT void ddi_free(void *p) { free(p); }
```

## Appendix B. The build as validated

wasi-sdk 34.0 (`wasi-sdk-34.0-arm64-macos.tar.gz`, `…-x86_64-linux.tar.gz`
from `https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-34/`),
FFmpeg `n9.0.2` (`https://github.com/FFmpeg/FFmpeg/archive/refs/tags/n9.0.2.tar.gz`).

```sh
WASI=…/wasi-sdk-34.0-<arch>
./configure --target-os=none --arch=wasm32 --enable-cross-compile \
  --cc=$WASI/bin/clang --ar=$WASI/bin/ar --ranlib=$WASI/bin/ranlib \
  --nm=$WASI/bin/nm --strip=$WASI/bin/strip \
  --disable-everything --disable-programs --disable-doc --disable-network \
  --disable-pthreads --disable-w32threads --disable-os2threads \
  --disable-runtime-cpudetect --disable-autodetect --disable-debug \
  --disable-avdevice --disable-avfilter --disable-swresample \
  --enable-avcodec --enable-avformat --enable-swscale \
  --enable-decoder=h264,mpeg4,mpeg2video \
  --enable-parser=h264,mpeg4video,mpegvideo \
  --enable-demuxer=avi,mpegvideo --enable-protocol=file \
  --enable-small --extra-cflags="-msimd128 -Oz"
make -j8
$WASI/bin/clang -Oz -msimd128 -I. -o ddivideo.wasm ddivideo.c \
  libavformat/libavformat.a libavcodec/libavcodec.a \
  libswscale/libswscale.a libavutil/libavutil.a \
  -Wl,--no-entry -Wl,--export-dynamic -Wl,--export=malloc -Wl,--export=free \
  -Wl,--strip-all -mexec-model=reactor
```

(`configure` probes `stdbit.h` and fails that one test; harmless. Step 1
drops `--enable-swscale` and `libswscale.a`.) Result: 1,529,923 bytes,
627,065 gzipped; imports listed in the research note's section 6.

## Appendix C. The Node harness as validated

```js
import { WASI } from 'node:wasi';
import { readFile } from 'node:fs/promises';
const [wasmPath, dir, file, maxFrames] = process.argv.slice(2);
const wasi = new WASI({ version: 'preview1', preopens: { '/v': dir }, args: [], env: {} });
const { instance } = await WebAssembly.instantiate(await readFile(wasmPath),
  { wasi_snapshot_preview1: wasi.wasiImport });
wasi.initialize(instance); // reactor: `_initialize`, not `_start`
const e = instance.exports;
const mem = () => new Uint8Array(e.memory.buffer);
const cstr = (s) => { const b = Buffer.from(s + '\0'); const p = e.ddi_malloc(b.length); mem().set(b, p); return p; };
const v = e.ddi_open(cstr('/v/' + file));
if (!v) { console.log('open failed'); process.exit(1); }
const w = e.ddi_width(v), h = e.ddi_height(v);
let frames = 0; const t0 = performance.now();
for (;;) { const t = e.ddi_next(v); if (t === -1) break; if (t < -1) continue; frames++;
  if (maxFrames && frames >= Number(maxFrames)) break; }
const dt = performance.now() - t0;
e.ddi_close(v);
console.log(`${file}: ${w}x${h} ${frames} frames ${(dt / frames).toFixed(2)} ms/frame`);
```

Writing one frame as PNG (to look at it) is twenty more lines with
`node:zlib`'s `deflateSync`; the trial did that and the frames were right.
