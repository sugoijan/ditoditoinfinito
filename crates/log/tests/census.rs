//! What the shells' records say, counted (round S6C,
//! plan `logging`, "Who may say what"): every `ddi_log::` call
//! under `crates/desktop/src` and `crates/web/src` (and the records both
//! wrote, moved to `crates/shell/src/records.rs`, and the achievements'
//! in `crates/ui/src/state/achievements.rs`) read as text, and each
//! value it writes by `%`, `?` or `{}` (a `Display` or `Debug` of
//! something) found to be either a `said` function's result, which is the
//! one place that decides what a record may carry of a thing, or one this
//! census lists below with why it may be written as it is. A value that is
//! neither fails the test: a new one is said through a `said` function,
//! or added here once read. A value no longer there fails it too, so the
//! list stays the truth. A value given bare (`n = count`, `line =
//! l.trim()`) is counted the same since round VF: a number, yes or no,
//! the game's fixed words or a `said` function's, never a person's text
//! unsaid. A field named alone (`kind`, tracing's shorthand for `kind =
//! kind`) is not read.
//!
//! `DDI_CENSUS=1 cargo test -p ddi-log --test census -- --nocapture`
//! prints every value and the counts.

use std::path::{Path, PathBuf};

/// Why a value that is no `said` function's result may be written as it
/// is (read at the call site).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Why {
    /// A number, yes or no, or numbers in words of the game's (`12 KB`).
    Number,
    /// An enum's kind, a variant's name, or the game's own fixed words.
    Kind,
    /// A device's product name, model or settings (the system and the
    /// architecture the build runs on among them), or what a graphics
    /// or video driver, wgpu or a decoder of ours said
    /// (plan `logging`, "What a record carries": devices, the
    /// maintainer's decision of 2026-12-08; the graphics' failures as wgpu
    /// and the browser word them; the video decoder's lines).
    Device,
    /// Text that may carry what a record must not (a file's name, a
    /// person's words) and that no `said` function says yet: the number
    /// this census existed to bring to zero, which round LW did
    /// ([`no_value_is_text_any_more`] holds it there).
    Text,
    /// A test's own record, with a path on purpose.
    Test,
    /// A `Said` by its parameter's type (a function of
    /// `crates/shell/src/records.rs` taking `&Said`): said, counted so.
    Typed,
}

use Why::*;

/// Every value read and allowed, by file (under `crates/`) and value
/// (`name = %expr`, its spaces made one).
const REVIEWED: &[(&str, &str, Why)] = &[
    // cpal's words of a sound device not opened (a device's name at most).
    ("desktop/src/audio/mod.rs", "error = %e", Device),
    // the sound device's name as the system gives it (a product's; a first name in it accepted, 2026-12-08).
    ("desktop/src/audio/mod.rs", "device = %name", Device),
    // the device's buffer setting, frames.
    ("desktop/src/audio/mod.rs", "buffer = %buffer", Device),
    // the sound device's name, as above.
    ("desktop/src/audio/mod.rs", "device = %info.device", Device),
    // the sound host's name (CoreAudio, WASAPI, ALSA).
    ("desktop/src/audio/mod.rs", "host = %info.host", Device),
    ("desktop/src/audio/mod.rs", "latency = %latency", Number),
    ("desktop/src/cache/mod.rs", "error = %e.kind()", Kind),
    // A kind of `ddi_chat::picture`'s own (`Left`, round LW).
    ("desktop/src/chat/picture.rs", "why = %s.why", Kind),
    ("desktop/src/editor/new_song.rs", "error = %e.kind()", Kind),
    // the remarks' expectation failed: its kind, the game's fixed words (a `&'static str`).
    ("desktop/src/expected.rs", "reason = why", Kind),
    // `said::io`'s words of the system's error (its kind alone, no path), or "none".
    ("desktop/src/expected.rs", "error = %error", Kind),
    // winit's words of the event loop, and the window's or wgpu's of a device not made (`Shell::error`).
    ("desktop/src/lib.rs", "error = %e", Device),
    ("desktop/src/logging.rs", "unread = %unread.join(\",\")", Kind),
    ("desktop/src/logging.rs", "error = %e.kind()", Kind),
    ("desktop/src/logging.rs", "path = %whole", Test),
    // a controller's vendor and product numbers (one model's, never a unit's).
    ("desktop/src/pads.rs", "ids = %ids", Device),
    // gilrs's fixed words of a reader not started (an errno, a library's name).
    ("desktop/src/pads.rs", "error = %e", Device),
    // a song source plugin's id (its folder's name, as find.rs's).
    ("desktop/src/library/managed.rs", "plugin = %plugin", Kind),
    ("desktop/src/library/managed.rs", "unread = unread.len()", Number),
    ("desktop/src/room.rs", "song = %song", Number),
    ("desktop/src/room.rs", "stage = %stage", Number),
    ("desktop/src/share.rs", "error = %e.kind()", Kind),
    // wgpu's and winit's words of a device not made (round LW: as the
    // device errors below).
    ("desktop/src/shell.rs", "error = %e", Device),
    ("desktop/src/shell.rs", "status = ?other", Kind),
    // the graphics adapter's model.
    ("desktop/src/shell.rs", "adapter = %info.name", Device),
    // the graphics driver's version.
    ("desktop/src/shell.rs", "driver = %info.driver_info", Device),
    ("desktop/src/shell.rs", "backend = ?info.backend", Kind),
    ("desktop/src/shell.rs", "kind = ?info.device_type", Kind),
    // wgpu's validation words (our own resources' labels).
    ("desktop/src/shell.rs", "error = %error", Device),
    // the driver's words of a device lost.
    ("desktop/src/shell.rs", "message = %message", Device),
    ("desktop/src/shell.rs", "reason = ?reason", Kind),
    // why the credits' details were not taken: one of three fixed words
    // (absent, unreadable, another build's; round CR1b).
    ("desktop/src/shell.rs", "why = %why", Kind),
    ("desktop/src/songs.rs", "plugins = asked", Number),
    ("desktop/src/songs.rs", "plugin = %plugin", Kind),
    ("desktop/src/songs.rs", "songs = songs.len()", Number),
    ("desktop/src/sources/find.rs", "operation = %op", Kind),
    ("desktop/src/sources/mod.rs", "error = %e.kind()", Kind),
    // a song source plugin's id (its folder's name), a plugin stopped and
    // the snapshot the game asked of it failed.
    ("desktop/src/sources/mod.rs", "plugin = %plugin", Kind),
    ("desktop/src/start_log.rs", "{} text", Kind),
    ("desktop/src/start_log.rs", "{} step = step", Kind),
    (
        "desktop/src/store.rs",
        "kept_as = %aside.map_or(ddi_session::said::Said::ours(\"nothing\"), |p| crate::logging::relative(&p))",
        Kind,
    ),
    ("desktop/src/studio.rs", "why = ?why", Kind),
    ("desktop/src/video.rs", "{} id", Number),
    // the decoder chosen, our fixed words.
    ("desktop/src/video.rs", "{} status.backend", Device),
    // Why a movie fell back to software: the OS decoder's and our words
    // (a codec, a profile, a refusal), never the movie's file.
    (
        "desktop/src/video.rs",
        "{} status .fallback .as_ref() .map_or(String::new(), |e| format!(\" ({e})\"))",
        Device,
    ),
    // `FFmpeg <version>`, the helper's Hello.
    ("desktop/src/video.rs", "decoder = %decoder", Device),
    // the sandbox's name, the helper's Hello.
    ("desktop/src/video.rs", "sandbox = %sandbox", Device),
    // the helper's or the host's words of a crash (a pipe's I/O error, a reply's kind, a panic of ours); never a movie's name.
    ("desktop/src/video.rs", "cause = %cause", Device),
    // Metal's and our words of a plane not shared.
    ("desktop/src/video/metal.rs", "error = %e", Device),
    ("web/src/components/game_canvas.rs", "filled = ?filled", Kind),
    ("web/src/logging.rs", "unread = %unread.join(\",\")", Kind),
    // the remarks' expectation failed: its kind, the game's fixed words (never the worker's own).
    ("web/src/expected.rs", "reason = why", Kind),
    // how many charts it failed for (all a lost worker was asked, else one).
    ("web/src/expected.rs", "charts = charts.len()", Number),
    // why the chart ratings stopped: its kind, the game's fixed words (never the worker's own, nor a song's).
    ("web/src/ratings.rs", "reason = why", Kind),
    // the web's record of the same trouble spots (desktop's above).
    ("web/src/history.rs", "spots = %m.spots", Number),
    // The game's own fixed words (`MovieShell::info` takes `&'static str`).
    ("web/src/movies.rs", "{} line", Kind),
    ("web/src/movies.rs", "picture = ?p", Number),
    ("web/src/web/audio.rs", "error = %e", Kind),
    // the browser's id of a controller (its model's name and numbers).
    ("web/src/web/gamepad.rs", "id = %id", Device),
    // the browser's words of no WebGPU adapter.
    ("web/src/web/gfx.rs", "detail = %detail", Device),
    // wgpu's and the browser's words of a surface or a view not made.
    ("web/src/web/gfx.rs", "error = %err", Device),
    // wgpu's and the browser's words of graphics or a text canvas not made.
    ("web/src/web/screen.rs", "error = %e", Device),
    // wgpu's validation words.
    ("web/src/web/screen.rs", "error = %error", Device),
    // the goals awarded, by their stable ids (the game's fixed words).
    ("ui/src/state/achievements.rs", "goals = %ids.join(\",\")", Kind),
    ("shell/src/records.rs", "report = %report", Number),
    ("shell/src/records.rs", "error = %error", Typed),
    ("shell/src/records.rs", "via = ?via", Kind),
    (
        "shell/src/records.rs",
        "answer = %match answer { Ok(bytes) => format!(\"{bytes} bytes\"), Err(e) => e.to_string(), }",
        Typed,
    ),
    // Round VF: values given bare, read (a number or yes or no; the game's
    // own fixed words: a literal, a constant, an enum's `&'static str`;
    // the build's and a device's facts; a test's own).
    ("desktop/src/audio/mod.rs", "rate = info.rate", Device),
    ("desktop/src/audio/mod.rs", "channels = info.channels", Device),
    ("desktop/src/cache/mod.rs", "removed = pass.gone.len()", Number),
    ("desktop/src/cache/mod.rs", "before_mb = pass.before / 1_000_000", Number),
    ("desktop/src/cache/mod.rs", "after_mb = pass.after / 1_000_000", Number),
    ("desktop/src/cache/mod.rs", "cap_mb = cap / 1_000_000", Number),
    ("desktop/src/chooser_music.rs", "from_s = from", Number),
    ("desktop/src/chooser_music.rs", "frames = made.series.frames()", Number),
    ("desktop/src/chooser_music.rs", "took_ms = started.elapsed().as_secs_f64() * 1000.0", Number),
    ("desktop/src/history.rs", "moved = m.moved", Number),
    ("desktop/src/history.rs", "left = m.left", Number),
    // a chart's trouble spots in the game's words and numbers (parts,
    // beats, rates, the reasons a play was left out; no id, no name).
    ("desktop/src/history.rs", "spots = %m.spots", Number),
    ("desktop/src/library/mod.rs", "from = FROM", Kind),
    ("desktop/src/library/mod.rs", r#"section = "passed over""#, Kind),
    ("desktop/src/library/mod.rs", r#"kind = "pack held by an earlier folder""#, Kind),
    ("desktop/src/library/mod.rs", "count = report.duplicates.len()", Number),
    ("desktop/src/library/mod.rs", r#"kind = "folder not read""#, Kind),
    ("desktop/src/library/mod.rs", "count = report.missing.len()", Number),
    // a song source plugin's id (its folder's name, as managed.rs's).
    ("desktop/src/library/mod.rs", "plugin = %plugin", Kind),
    ("desktop/src/library/mod.rs", "shadowed = n", Number),
    ("desktop/src/logging.rs", r#"version = env!("CARGO_PKG_VERSION")"#, Kind),
    ("desktop/src/logging.rs", "system = std::env::consts::OS", Device),
    ("desktop/src/logging.rs", "arch = std::env::consts::ARCH", Device),
    ("desktop/src/logging.rs", r#"build = env!("DDI_BUILD_PROFILE")"#, Kind),
    ("desktop/src/logging.rs", r#"video = cfg!(feature = "video")"#, Number),
    ("desktop/src/logging.rs", "n = 7", Test),
    ("desktop/src/logging.rs", "n = 3", Test),
    ("desktop/src/logging.rs", "ok = true", Test),
    ("desktop/src/online.rs", "socket = label", Kind),
    ("desktop/src/online.rs", "method = request.method.as_str()", Kind),
    ("desktop/src/pads.rs", r#"numbering = if standard { "standard" } else { "raw" }"#, Kind),
    ("desktop/src/play/stage.rs", "content = kind", Kind),
    ("desktop/src/preview_movie.rs", "kind = e.kind()", Kind),
    ("desktop/src/room.rs", "stage = order.number", Number),
    ("desktop/src/share.rs", r#"folder = "cache:rooms/…""#, Kind),
    ("desktop/src/share.rs", "song = n", Number),
    ("desktop/src/shell.rs", "why = line", Kind),
    ("desktop/src/shell.rs", "pacing = self.pacer.mode().name()", Kind),
    ("desktop/src/shell.rs", "in_flight = self.pacer.in_flight()", Number),
    ("desktop/src/shell.rs", "display_link = link.is_some()", Number),
    ("desktop/src/shell.rs", "hidden_s = secs", Number),
    ("desktop/src/video/native.rs", "movie = id", Number),
    ("desktop/src/video/native.rs", "from = NAME", Kind),
    ("desktop/src/video/native.rs", r#"kind = "software""#, Kind),
    ("desktop/src/video.rs", "movie = id", Number),
    ("web/src/chooser_music.rs", "from_s = from", Number),
    ("web/src/chooser_music.rs", "frames = made.series.frames()", Number),
    ("web/src/chooser_music.rs", "took_ms = (now_ms() - started).round()", Number),
    ("web/src/movies.rs", r#"from = "browser""#, Kind),
    ("web/src/movies.rs", "kind = reason.kind()", Kind),
    ("web/src/noteskins.rs", "cleared = writes.len()", Number),
    ("web/src/online.rs", "method = request.method.as_str()", Kind),
    ("web/src/room_store.rs", "rooms = n", Number),
    ("web/src/scripts.rs", r#"what = "file""#, Kind),
    ("web/src/scripts.rs", r#"kind = "not read""#, Kind),
    ("web/src/scripts.rs", r#"what = "picture""#, Kind),
    ("web/src/scripts.rs", r#"kind = "not decoded""#, Kind),
    ("web/src/scripts.rs", r#"what = "movie""#, Kind),
    ("web/src/web/audio.rs", "base_ms = to_us(base)", Number),
    ("web/src/web/audio.rs", "output_ms = to_us(out)", Number),
    ("web/src/web/audio.rs", "taken_off_ms = taken_off.map(to_us)", Number),
    ("web/src/web/audio.rs", "packets = pcm.skipped_packets", Number),
    ("web/src/web/gamepad.rs", "slot = index", Number),
    ("web/src/web/gamepad.rs", r#"mapping = if standard { "standard" } else { "none" }"#, Kind),
    ("web/src/web/opus.rs", "packets = skipped", Number),
    ("web/src/web/screen.rs", "texture = id.0", Number),
    // Round QL: desktop's report's moments as records: counts, times,
    // tiers and the score, a calibration's numbers, a kept play's id (its
    // time stamp and a number), and the game's own words.
    ("desktop/src/play/host.rs", "decoded = stats.decoded", Number),
    ("desktop/src/play/host.rs", "shown = stats.shown", Number),
    ("desktop/src/play/host.rs", "dropped = stats.dropped", Number),
    ("desktop/src/play/host.rs", "late = stats.late", Number),
    ("desktop/src/play/host.rs", "seeks = stats.seeks", Number),
    ("desktop/src/play/host.rs", "chart = play.request.chart", Number),
    ("desktop/src/play/host.rs", "tiers = ?results.tally.taps", Number),
    ("desktop/src/play/host.rs", "score = %ddi_ui::screens::play::score_text(&results)", Number),
    ("desktop/src/play/host.rs", "failed = results.failed", Number),
    ("desktop/src/play/host.rs", "mode = mode.id()", Kind),
    ("desktop/src/play/host.rs", "offset_ms = (o.total() * 10_000.0).round() / 10.0", Number),
    ("desktop/src/play/host.rs", "rounds = o.rounds", Number),
    ("desktop/src/play/host.rs", "hits = o.hits", Number),
    ("desktop/src/play/host.rs", "misses = o.misses", Number),
    ("desktop/src/play/host.rs", "converged = o.converged", Number),
    ("desktop/src/play/host.rs", "applied = settled.applied", Number),
    ("desktop/src/play/host.rs", "how = how", Kind),
    ("desktop/src/play/host.rs", "at_s = (t.at * 1000.0).round() / 1000.0", Number),
    ("desktop/src/play/host.rs", r#"how = if t.spoken() { "said" } else { "shown" }"#, Kind),
    ("desktop/src/play/host.rs", "at_s = (s.start * 1000.0).round() / 1000.0", Number),
    ("desktop/src/play/host.rs", "voiced_s = (s.voiced_end * 1000.0).round() / 1000.0", Number),
    ("desktop/src/play/host.rs", "end_s = (s.sound_end * 1000.0).round() / 1000.0", Number),
    ("desktop/src/play/host.rs", "said = said.len()", Number),
    // the game's fixed words of where the lines come from (`Announcer::how_told`: logged, stored, told again, worked out, live).
    ("desktop/src/play/host.rs", "told = play.session.announcer_told()", Kind),
    ("desktop/src/play/host.rs", "dropped = a.dropped()", Number),
    ("desktop/src/play/host.rs", "play = %rp.id", Number),
    ("desktop/src/preview.rs", "took_ms = (done.took.as_secs_f64() * 1000.0).round()", Number),
    ("shell/src/records.rs", r#"cause = match cause { ddi_noteskin::stops::Cause::Clock => "clock", ddi_noteskin::stops::Cause::Skin => "skin", }"#, Kind),
];

/// The calls that are a `said` function: a function of a module named
/// `said` (`ddi_session::said::js_error(…)`, `said::skin_text(…)`), a
/// `said()` method, and desktop's and the web's own words for a path and
/// a browser's value (`logging::relative`, `logging::js`) and the names
/// desktop gave the shared ones.
fn is_said(expr: &str) -> bool {
    let e = expr.trim_start_matches(['&', '*']).trim();
    let call = |name: &str| {
        e.find(name).is_some_and(|at| {
            let before = &e[..at];
            (before.is_empty() || before.ends_with("::"))
                && before.chars().all(|c| c.is_alphanumeric() || c == '_' || c == ':')
        })
    };
    let said_path = e.find("said::").is_some_and(|at| {
        let before = &e[..at];
        before.chars().all(|c| c.is_alphanumeric() || c == '_' || c == ':')
            && e[at + "said::".len()..]
                .find('(')
                .is_some_and(|p| e[at + "said::".len()..at + "said::".len() + p].chars().all(|c| c.is_alphanumeric() || c == '_'))
    });
    said_path
        || (e.ends_with(".said()") && e.matches('(').count() == 1)
        || call("logging::relative(")
        || call("relative(")
        || call("logging::js(")
        || call("logging::without_addresses(")
}

/// A `ddi_log::` macro's arguments, from just after its `(`.
fn arguments(s: &str, start: usize) -> Vec<String> {
    let b = s.as_bytes();
    let mut depth = 0usize;
    let mut i = start;
    let mut from = start;
    let mut out = Vec::new();
    while i < b.len() {
        match b[i] {
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'r' if (b.get(i + 1) == Some(&b'"') || b.get(i + 1) == Some(&b'#'))
                && !(i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')) =>
            {
                let hashes = b[i + 1..].iter().take_while(|&&c| c == b'#').count();
                if b.get(i + 1 + hashes) == Some(&b'"') {
                    let close = format!("\"{}", "#".repeat(hashes));
                    let body = i + 2 + hashes;
                    i = body + s[body..].find(&close).expect("a raw string's end") + close.len() - 1;
                }
            }
            b'\'' => {
                // A char literal (`'"'`, `'\n'`), not a lifetime.
                if b.get(i + 2) == Some(&b'\'') {
                    i += 2;
                } else if b.get(i + 1) == Some(&b'\\') {
                    i += s[i + 2..].find('\'').map_or(0, |n| n + 2);
                }
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i = s[i..].find('\n').map_or(b.len(), |n| i + n);
                continue;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth == 0 => {
                out.push(s[from..i].to_string());
                break;
            }
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                out.push(s[from..i].to_string());
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.into_iter()
        .map(|a| a.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|a| !a.is_empty())
        .collect()
}

/// The values a call's arguments write by `%`, `?` or `{}`, each as
/// `name = %expr`, `name = ?expr` or `{} expr`.
fn values(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let message = args.iter().position(|a| a.starts_with('"') || a.starts_with("r#") || a.starts_with("r\""));
    for (i, a) in args.iter().enumerate() {
        if ["target:", "parent:", "name:"].iter().any(|p| a.starts_with(p)) {
            continue;
        }
        match message {
            Some(m) if i == m => {
                // A format string's own captures (`"{text}"`).
                let mut rest = a.as_str();
                while let Some(open) = rest.find('{') {
                    if rest[open + 1..].starts_with('{') {
                        rest = &rest[open + 2..];
                        continue;
                    }
                    let close = rest[open..].find('}').map_or(rest.len(), |c| open + c);
                    let inner = rest[open + 1..close].split(':').next().unwrap_or_default();
                    if !inner.is_empty() && !inner.chars().all(|c| c.is_ascii_digit()) {
                        out.push(format!("{{}} {inner}"));
                    }
                    rest = &rest[(close + 1).min(rest.len())..];
                }
            }
            Some(m) if i > m => out.push(format!("{{}} {a}")),
            _ => {
                if let Some((name, value)) = a.split_once('=').filter(|(n, v)| {
                    !v.starts_with('=') && n.trim().chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')
                }) {
                    let value = value.trim();
                    if value.starts_with('%') || value.starts_with('?') {
                        out.push(format!("{} = {}{}", name.trim(), &value[..1], value[1..].trim()));
                    } else {
                        // Given bare (`n = count`): the value as it is
                        // (round VF: a `&str` is text too).
                        out.push(format!("{} = {value}", name.trim()));
                    }
                } else if let Some(name) = a.strip_prefix('%').or_else(|| a.strip_prefix('?')) {
                    out.push(format!("{name} = {}{name}", &a[..1]));
                }
            }
        }
    }
    out
}

/// The expression a value writes.
fn expression(value: &str) -> &str {
    match value.split_once(" = ") {
        Some((_, v)) => v.strip_prefix(['%', '?']).unwrap_or(v),
        None => value.trim_start_matches("{} "),
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).expect("a source folder").flatten().collect();
    entries.sort_by_key(|e| e.path());
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Every value written by the shells' records: (file under `crates/`,
/// line, value).
fn census() -> Vec<(String, usize, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates/");
    let mut files = Vec::new();
    for shell in ["desktop/src", "web/src"] {
        rust_files(&crates.join(shell), &mut files);
    }
    // The records both shells wrote, moved to one place (round S6C):
    // their values counted as where they were.
    files.push(crates.join("shell/src/records.rs"));
    // What a play was awarded, said for both shells by the state they
    // share.
    files.push(crates.join("ui/src/state/achievements.rs"));
    let mut out = Vec::new();
    for f in files {
        let s = std::fs::read_to_string(&f).expect("a source file");
        let name = f.strip_prefix(crates).unwrap().to_string_lossy().replace('\\', "/");
        let mut at = 0;
        while let Some(found) = s[at..].find("ddi_log::") {
            let start = at + found + "ddi_log::".len();
            at = start;
            let tail = &s[start..];
            let Some(bang) = tail.find("!(") else { break };
            let mac = &tail[..bang];
            if !mac.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                continue;
            }
            let line = s[..start].matches('\n').count() + 1;
            for v in values(&arguments(&s, start + bang + 2)) {
                out.push((name.clone(), line, v));
            }
        }
    }
    out
}

#[test]
fn every_value_the_shells_records_write_is_said_or_read() {
    let all = census();
    let print = std::env::var_os("DDI_CENSUS").is_some();
    let mut said = 0;
    let mut unread = Vec::new();
    let mut counts = std::collections::BTreeMap::<Why, usize>::new();
    let mut used = vec![false; REVIEWED.len()];
    for (file, line, value) in &all {
        if is_said(expression(value)) {
            said += 1;
            if print {
                println!("said\t{file}:{line}\t{value}");
            }
            continue;
        }
        match REVIEWED.iter().position(|(f, v, _)| f == file && v == value) {
            Some(i) if REVIEWED[i].2 == Typed => {
                used[i] = true;
                said += 1;
                if print {
                    println!("said\t{file}:{line}\t{value}");
                }
            }
            Some(i) => {
                used[i] = true;
                *counts.entry(REVIEWED[i].2).or_default() += 1;
                if print {
                    println!("{:?}\t{file}:{line}\t{value}", REVIEWED[i].2);
                }
            }
            None => unread.push(format!("{file}:{line}\t{value}")),
        }
    }
    let stale: Vec<_> = REVIEWED
        .iter()
        .zip(&used)
        .filter(|(_, u)| !**u)
        .map(|(r, _)| format!("{}\t{}", r.0, r.1))
        .collect();
    println!(
        "census: {} values, {said} said, {:?}",
        all.len(),
        counts
    );
    assert!(
        unread.is_empty(),
        "values neither said nor read (say them through a `said` function, or list them in REVIEWED with why):\n{}",
        unread.join("\n")
    );
    assert!(stale.is_empty(), "REVIEWED lists values no longer written:\n{}", stale.join("\n"));
}

/// Round LW: every value the census once counted as text is said by a
/// `said` function or written as what it is; none may be listed as text
/// again (say a new one through a `said` function instead).
#[test]
fn no_value_is_text_any_more() {
    let text: Vec<_> = REVIEWED.iter().filter(|r| r.2 == Text).map(|r| format!("{}\t{}", r.0, r.1)).collect();
    assert!(text.is_empty(), "values listed as text:\n{}", text.join("\n"));
}

/// The files that may make a `Said` of words (`Said::decided`): the
/// `said` modules, and desktop's and the web's `logging` for a path in the
/// game's folders and a browser's value. `Said::ours`, the game's own
/// fixed words, anyone may.
const DECIDERS: [&str; 5] = [
    "noteskin/src/said.rs",
    "ui/src/said.rs",
    "session/src/said.rs",
    "desktop/src/logging.rs",
    "web/src/logging.rs",
];

#[test]
fn only_a_said_module_decides_what_a_record_says() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates/");
    let mut files = Vec::new();
    for dir in std::fs::read_dir(crates).expect("crates/").flatten() {
        for sub in ["src", "tests", "examples"] {
            let d = dir.path().join(sub);
            if d.is_dir() {
                rust_files(&d, &mut files);
            }
        }
    }
    let census = Path::new(file!()).file_name().unwrap();
    let mut found = Vec::new();
    for f in files {
        let name = f.strip_prefix(crates).unwrap().to_string_lossy().replace('\\', "/");
        if DECIDERS.contains(&name.as_str()) || f.file_name() == Some(census) {
            continue;
        }
        let s = std::fs::read_to_string(&f).expect("a source file");
        if s.contains("Said::decided(") {
            found.push(name);
        }
    }
    assert!(found.is_empty(), "`Said::decided` outside a `said` module: {found:?}");
}

/// The census reads what it should: a said value, one listed, and one of
/// neither.
#[test]
fn the_census_reads_a_calls_values() {
    let src = r#"ddi_log::warn!(target: "ddi::x", error = %said::other(&e), file = %path, n = 3, line = l.trim(), why = said::other(&w), ?kind, "a {thing} of {}", x.y);"#;
    let args = arguments(src, src.find("!(").unwrap() + 2);
    let read = values(&args);
    assert_eq!(
        read,
        [
            "error = %said::other(&e)",
            "file = %path",
            "n = 3",
            "line = l.trim()",
            "why = said::other(&w)",
            "kind = ?kind",
            "{} thing",
            "{} x.y"
        ]
    );
    // A bare value's expression, and one said bare.
    assert_eq!(expression(&read[3]), "l.trim()");
    assert!(is_said(expression(&read[4])));
    assert!(!is_said(expression(&read[3])));
    assert!(is_said("said::other(&e)"));
    assert!(is_said("ddi_session::said::js_error(&e)"));
    assert!(is_said("crate::logging::relative(&dir)"));
    assert!(is_said("e.said()"));
    assert!(!is_said("path"));
    assert!(!is_said("e.to_string()"));
    assert!(!is_said("said"));
}
