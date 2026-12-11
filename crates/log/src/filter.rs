//! Which records are kept: a level for the game's own targets, a level
//! for the dependencies', and levels by target, from one string
//! (`DDI_LOG` on desktop, the web's `log=`, the experimental settings'
//! level), parsed here (no `env-filter`, no regex):
//!
//! ```text
//! DDI_LOG=info,ddi::room=debug,wgpu=warn
//! ```
//!
//! Items are separated by commas. A bare level (`off`, `error`, `warn`,
//! `info`, `debug`, `trace`, any case) is **the game's** level, its
//! targets' (`ddi`, `ddi::…` and the crates `ddi_…`); the dependencies
//! stay at [`DEPENDENCIES`] unless named (`wgpu=info`) or given all at
//! once (`*=debug`). `TARGET=LEVEL` sets a target and everything under
//! it, by whole segments ([`target_covers`]): `ddi::room` covers
//! `ddi::room::live` and never `ddi::room_store`; a name of one segment
//! also covers its family's crates (`wgpu` covers `wgpu_core` and
//! `wgpu_hal`, `ddi` covers `ddi_ui`); the longest match wins. A bare
//! path (`ddi::chat`) is that target at `trace`; a bare word that is no
//! level (`debgu`) is not read. What cannot be read is left out and said
//! by [`Filter::parse`].
//!
//! The dependencies whose records name a file's path, or what is unique
//! to one unit of a device, or whose warnings are about harmless content
//! (a song's tags), are quiet unless named ([`QUIET`]): `*=debug` leaves
//! them as they are.

use std::fmt;

/// A record's level, the most severe first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Error = 1,
    Warn = 2,
    Info = 3,
    Debug = 4,
    Trace = 5,
}

impl Level {
    /// Every level, the most severe first.
    pub const ALL: [Level; 5] = [
        Level::Error,
        Level::Warn,
        Level::Info,
        Level::Debug,
        Level::Trace,
    ];

    /// Its name in lower case (`warn`), as the filter reads it.
    pub fn name(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warn => "warn",
            Level::Info => "info",
            Level::Debug => "debug",
            Level::Trace => "trace",
        }
    }

    /// Its name as a line shows it (`WARN`).
    pub fn label(self) -> &'static str {
        match self {
            Level::Error => "ERROR",
            Level::Warn => "WARN",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
            Level::Trace => "TRACE",
        }
    }

    pub(crate) fn from_tracing(l: tracing::Level) -> Level {
        match l {
            tracing::Level::ERROR => Level::Error,
            tracing::Level::WARN => Level::Warn,
            tracing::Level::INFO => Level::Info,
            tracing::Level::DEBUG => Level::Debug,
            _ => Level::Trace,
        }
    }

    pub(crate) fn from_log(l: log::Level) -> Level {
        match l {
            log::Level::Error => Level::Error,
            log::Level::Warn => Level::Warn,
            log::Level::Info => Level::Info,
            log::Level::Debug => Level::Debug,
            log::Level::Trace => Level::Trace,
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The most a target may record: nothing, or up to a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Max {
    Off,
    Up(Level),
}

impl Max {
    /// `level` is kept under this.
    pub fn allows(self, level: Level) -> bool {
        match self {
            Max::Off => false,
            Max::Up(max) => level <= max,
        }
    }

    /// Read from a level's name, or `off`.
    pub fn parse(text: &str) -> Option<Max> {
        let t = text.trim();
        if t.eq_ignore_ascii_case("off") {
            return Some(Max::Off);
        }
        Level::ALL
            .into_iter()
            .find(|l| t.eq_ignore_ascii_case(l.name()))
            .map(Max::Up)
    }

    pub fn name(self) -> &'static str {
        match self {
            Max::Off => "off",
            Max::Up(l) => l.name(),
        }
    }
}

/// The game's own targets: `ddi::area` written at a call site, and the
/// crates' module paths (`ddi_desktop::…`) where none is written.
pub const OURS: &str = "ddi";

/// The dependencies' level where nothing names them.
pub const DEPENDENCIES: Max = Max::Up(Level::Warn);

/// The game's level where nothing names it.
pub const DEFAULT: Max = Max::Up(Level::Info);

/// Dependencies whose records name what a record never carries (a file's
/// whole path, so the account's name; what is unique to one unit of a
/// device), at the most they record unless named (code review 3 and the
/// rule revised on 2026-12-08; their log sites read in their sources,
/// `docs/plans/logging.md`, "What a record carries"): fontdb,
/// cosmic-text, usvg, resvg and fontconfig-parser warn with paths and
/// addresses and their errors name none; rfd's name a picked file.
/// gilrs is at the dependencies' level ([`DEPENDENCIES`]): its lines name
/// a controller's model (its product's name, vendor and product numbers,
/// its SDL mapping's id, made of the bus, those numbers and the version,
/// the same for every unit of a model), which a record may carry. Only
/// gilrs-core's module that reads the devices,
/// `gilrs_core::platform::platform::gamepad` (the same path on every
/// system), is off: on macOS its lines print the system's whole
/// description of a device and its location id, which for a Bluetooth
/// controller is made from its hardware address. Its force feedback's
/// module is off too: on Linux its errors print the device node's file,
/// a path (the game asks for no force feedback; nothing is lost).
///
/// Symphonia's reading of a music file's tags, too (round QL): a tag it
/// cannot read is passed over and the sound is as it should be, so its
/// warnings say nothing a player can act on, at every song (a malformed
/// Vorbis comment, an ID3v2 frame skipped). `symphonia_metadata` warns of
/// nothing else, and `symphonia_core::formats::probe` only of trailing
/// tags skipped for an error and of junk skipped before the stream (its
/// errors, a probe that found nothing, still show). Its formats' and
/// codecs' crates warn where the sound may be wrong (an Ogg page's
/// checksum, an MP3 frame's header, a FLAC frame lost) and stay at the
/// dependencies' level.
pub const QUIET: [(&str, Max); 10] = [
    ("fontdb", Max::Up(Level::Error)),
    ("cosmic_text", Max::Up(Level::Error)),
    ("usvg", Max::Up(Level::Error)),
    ("resvg", Max::Up(Level::Error)),
    ("fontconfig_parser", Max::Up(Level::Error)),
    ("gilrs_core::platform::platform::gamepad", Max::Off),
    ("gilrs_core::platform::platform::ff", Max::Off),
    ("rfd", Max::Off),
    ("symphonia_metadata", Max::Up(Level::Error)),
    ("symphonia_core::formats::probe", Max::Up(Level::Error)),
];

/// What [`Filter::parse`] could not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread(pub Vec<String>);

/// Levels by target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    /// Where no item matches: the dependencies'.
    rest: Max,
    /// `(target, max)`, the longest target first.
    items: Vec<(String, Max)>,
}

impl Default for Filter {
    /// The game's targets at [`DEFAULT`], the dependencies' at
    /// [`DEPENDENCIES`], those of [`QUIET`] at theirs.
    fn default() -> Filter {
        let mut f = Filter {
            rest: DEPENDENCIES,
            items: vec![(OURS.to_string(), DEFAULT)],
        };
        f.items
            .extend(QUIET.iter().map(|(t, m)| (t.to_string(), *m)));
        f.sort();
        f
    }
}

impl Filter {
    /// The default with `text`'s items over it, and what was left out.
    pub fn parse(text: &str) -> (Filter, Unread) {
        let mut f = Filter::default();
        let unread = f.apply(text);
        (f, unread)
    }

    /// `text`'s items put over this filter's; what could not be read.
    pub fn apply(&mut self, text: &str) -> Unread {
        let mut unread = Vec::new();
        for item in text.split(',').map(str::trim).filter(|i| !i.is_empty()) {
            match item.split_once('=') {
                None => match Max::parse(item) {
                    Some(m) => self.set(OURS, m),
                    // A path, never a bare word: a misspelled level is said.
                    None if is_target(item) && item.contains("::") => {
                        self.set(item, Max::Up(Level::Trace))
                    }
                    None => unread.push(item.to_string()),
                },
                Some((target, level)) => {
                    let target = target.trim();
                    match Max::parse(level) {
                        Some(m) if target == "*" => {
                            self.rest = m;
                            self.items.retain(|(t, _)| t != OURS);
                            self.items.push((OURS.to_string(), m));
                            self.sort();
                        }
                        Some(m) if is_target(target) => self.set(target, m),
                        _ => unread.push(item.to_string()),
                    }
                }
            }
        }
        Unread(unread)
    }

    /// Target `target` (and everything under it) at `max`.
    pub fn set(&mut self, target: &str, max: Max) {
        match self.items.iter_mut().find(|(t, _)| t == target) {
            Some((_, m)) => *m = max,
            None => {
                self.items.push((target.to_string(), max));
                self.sort();
            }
        }
    }

    /// The game's own level ([`OURS`]).
    pub fn ours(&self) -> Max {
        self.max_for(OURS)
    }

    fn sort(&mut self) {
        // The longest first, so the first match is the longest; then by
        // name, so equal filters compare equal.
        self.items
            .sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
    }

    /// The most `target` records.
    pub fn max_for(&self, target: &str) -> Max {
        self.items
            .iter()
            .find(|(t, _)| target_covers(t, target))
            .map_or(self.rest, |(_, m)| *m)
    }

    /// A record of `level` at `target` is kept.
    pub fn allows(&self, target: &str, level: Level) -> bool {
        self.max_for(target).allows(level)
    }

    /// The most any target records (for the facades' run-time ceiling).
    pub fn most(&self) -> Max {
        self.items
            .iter()
            .map(|(_, m)| *m)
            .chain([self.rest])
            .max()
            .unwrap_or(Max::Off)
    }

    /// As the filter's string reads it (`warn,ddi=info,…`), the
    /// dependencies' level first.
    pub fn text(&self) -> String {
        let mut parts = vec![format!("*={}", self.rest.name())];
        let mut items = self.items.clone();
        items.sort();
        parts.extend(items.iter().map(|(t, m)| format!("{t}={}", m.name())));
        parts.join(",")
    }
}

/// An item `item` covers `target`: the same, or `target` under it by whole
/// segments (`ddi::room` covers `ddi::room::live`, never `ddi::room_store`);
/// a name of one segment also covers its family's crates (`wgpu` covers
/// `wgpu_core`, `ddi` covers `ddi_ui::screens`).
pub fn target_covers(item: &str, target: &str) -> bool {
    let Some(rest) = target.strip_prefix(item) else {
        return false;
    };
    rest.is_empty() || rest.starts_with("::") || (!item.contains("::") && rest.starts_with('_'))
}

/// `t` may be a target: letters, digits, `_`, `-`, `.` and `::`.
fn is_target(t: &str) -> bool {
    !t.is_empty()
        && t.split("::").all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_keeps_ours_at_info_and_theirs_at_warn() {
        let f = Filter::default();
        assert!(f.allows("ddi::room", Level::Info));
        assert!(!f.allows("ddi::room", Level::Debug));
        assert!(f.allows("ddi_desktop::play", Level::Info));
        assert!(f.allows("wgpu_core::device", Level::Warn));
        assert!(!f.allows("wgpu_core::device", Level::Info));
        assert_eq!(f.most(), Max::Up(Level::Info));
    }

    #[test]
    fn levels_by_target_the_longest_winning() {
        let (f, unread) = Filter::parse("info,ddi::room=debug,wgpu=warn");
        assert_eq!(unread, Unread(vec![]));
        assert!(f.allows("ddi::room", Level::Debug));
        assert!(f.allows("ddi::room::live", Level::Debug), "under it");
        assert!(!f.allows("ddi::chat", Level::Debug));
        assert!(f.allows("ddi::chat", Level::Info));
        assert!(
            f.allows("wgpu_hal::metal", Level::Warn),
            "its family's crates, as env_logger's"
        );
        assert!(!f.allows("wgpu_hal::metal", Level::Info));
        assert_eq!(f.most(), Max::Up(Level::Debug));
        let (f, _) = Filter::parse("ddi::room=off,ddi=trace");
        assert!(!f.allows("ddi::room", Level::Error));
        assert!(f.allows("ddi::chat", Level::Trace));
    }

    #[test]
    fn a_bare_level_is_ours_and_star_is_everyone_s() {
        let (f, _) = Filter::parse("debug");
        assert!(f.allows("ddi::x", Level::Debug));
        assert!(!f.allows("naga::front", Level::Info), "theirs stay at warn");
        let (f, _) = Filter::parse("*=debug");
        assert!(f.allows("naga::front", Level::Debug));
        assert!(f.allows("ddi::x", Level::Debug));
        let (f, _) = Filter::parse("error");
        assert!(!f.allows("ddi::x", Level::Warn));
        assert!(f.allows("winit", Level::Warn), "theirs at warn still");
        let (f, _) = Filter::parse("off");
        assert_eq!(f.ours(), Max::Off);
        assert!(!f.allows("ddi::x", Level::Error));
    }

    #[test]
    fn a_bare_target_is_everything_and_the_unreadable_said() {
        let (f, unread) = Filter::parse(" ddi::chat , WARN,  =info, ddi=loud, a b=info,,");
        assert!(f.allows("ddi::chat", Level::Trace));
        assert!(!f.allows("ddi::room", Level::Info), "WARN, any case");
        assert_eq!(
            unread,
            Unread(vec!["=info".into(), "ddi=loud".into(), "a b=info".into()])
        );
    }

    #[test]
    fn later_items_replace_earlier_and_the_text_reads_back() {
        let mut f = Filter::default();
        f.apply("ddi::start=off");
        f.apply("ddi::start=info,trace");
        assert!(f.allows("ddi::start", Level::Info));
        assert!(!f.allows("ddi::start", Level::Debug));
        assert!(f.allows("ddi::room", Level::Trace));
        let (back, unread) = Filter::parse(&f.text());
        assert!(unread.0.is_empty());
        assert_eq!(back, f);
    }

    #[test]
    fn levels_order_and_names() {
        assert!(Level::Error < Level::Trace);
        assert_eq!(Max::parse("Trace"), Some(Max::Up(Level::Trace)));
        assert_eq!(Max::parse("verbose"), None);
        assert!(Max::Off < Max::Up(Level::Error));
        for l in Level::ALL {
            assert_eq!(Max::parse(l.name()), Some(Max::Up(l)));
        }
    }
    /// A target is matched by whole segments (code review 3): `ddi::room`
    /// is never `ddi::room_store`; a crate's name still covers its crate's
    /// modules (`ddi_desktop::cache`) and its family's crates
    /// (`wgpu_core`, `ddi_desktop` under `ddi`).
    #[test]
    fn targets_match_by_whole_segments() {
        let (f, _) = Filter::parse("info,ddi::room=debug,ddi_desktop=trace,wgpu=info");
        assert!(f.allows("ddi::room", Level::Debug));
        assert!(f.allows("ddi::room::live", Level::Debug));
        assert!(!f.allows("ddi::room_store", Level::Debug), "another target");
        assert!(f.allows("ddi::room_store", Level::Info));
        assert!(f.allows("ddi_desktop::cache", Level::Trace));
        assert!(f.allows("ddi_desktop", Level::Trace));
        assert!(f.allows("wgpu_core::device", Level::Info));
        assert!(f.allows("wgpu", Level::Info));
        assert!(!f.allows("wgpuish", Level::Info), "not wgpu's");
        assert!(f.allows("ddi_ui::screens", Level::Info), "ours");
        assert!(!f.allows("ddish", Level::Info), "not ours");
        assert!(target_covers("ddi::start", "ddi::start::x"));
        assert!(!target_covers("ddi::start", "ddi::starting"));
    }

    /// A bare word that is no level is said unread (`DDI_LOG=debgu`), not
    /// taken for a target at trace; a bare path still is.
    #[test]
    fn a_misspelled_level_is_said() {
        let (f, unread) = Filter::parse("debgu,ddi::chat");
        assert_eq!(unread, Unread(vec!["debgu".into()]));
        assert_eq!(f.max_for("debgu"), DEPENDENCIES);
        assert!(f.allows("ddi::chat", Level::Trace));
        assert!(!f.allows("ddi::room", Level::Debug), "the default otherwise");
    }

    /// The dependencies whose records name a file's path, or what is
    /// unique to one unit of a device, are quiet by default (code review
    /// 3, "What a record carries", the rule revised on 2026-12-08):
    /// fontdb, cosmic-text, usvg, resvg and fontconfig to their errors
    /// (which name none), gilrs-core's devices' module and rfd off; gilrs
    /// itself at the dependencies' level; named, they say what they say.
    #[test]
    fn the_dependencies_that_name_paths_or_devices_are_quiet() {
        let f = Filter::default();
        for t in [
            "fontdb",
            "cosmic_text::font",
            "usvg::parser::image",
            "resvg",
            "fontconfig_parser::types",
        ] {
            assert!(!f.allows(t, Level::Warn), "{t}");
            assert!(f.allows(t, Level::Error), "{t}");
        }
        for t in [
            "gilrs_core::platform::platform::gamepad",
            "gilrs_core::platform::platform::ff",
            "rfd::backend",
        ] {
            assert!(!f.allows(t, Level::Error), "{t}");
        }
        for t in [
            "gilrs::gamepad",
            "gilrs::mapping",
            "gilrs::ff::server",
            "gilrs_core",
        ] {
            assert!(
                f.allows(t, Level::Warn),
                "{t}: a device's model, never a unit's own"
            );
            assert!(!f.allows(t, Level::Info), "{t}: at the dependencies' level");
        }
        // Round QL: Symphonia's tags and its probe's skipped junk, quiet;
        // what says the sound may be wrong, at the dependencies' level.
        for t in [
            "symphonia_metadata::embedded::vorbis",
            "symphonia_metadata::id3v2",
            "symphonia_core::formats::probe",
        ] {
            assert!(!f.allows(t, Level::Warn), "{t}");
            assert!(f.allows(t, Level::Error), "{t}");
        }
        for t in [
            "symphonia_format_ogg::demuxer",
            "symphonia_bundle_mp3::demuxer",
            "symphonia_bundle_flac::demuxer",
            "symphonia_core::io",
            "symphonia_core::formats::util",
        ] {
            assert!(f.allows(t, Level::Warn), "{t}: the sound may be wrong");
            assert!(!f.allows(t, Level::Info), "{t}");
        }
        assert!(f.allows("wgpu_core", Level::Warn), "the others at warn");
        let (f, _) = Filter::parse("*=debug");
        assert!(!f.allows("fontdb", Level::Warn), "not by the star");
        assert!(
            !f.allows("gilrs_core::platform::platform::gamepad", Level::Error),
            "not by the star"
        );
        let (f, _) = Filter::parse(
            "fontdb=warn,gilrs_core::platform::platform::gamepad=warn,symphonia_metadata=warn,symphonia_core=warn",
        );
        assert!(f.allows("fontdb", Level::Warn), "named");
        assert!(f.allows("symphonia_metadata::embedded::vorbis", Level::Warn), "named");
        assert!(!f.allows("symphonia_metadata::embedded::vorbis", Level::Info), "named at warn");
        assert!(
            !f.allows("symphonia_core::formats::probe", Level::Warn),
            "a family's name leaves a longer quiet item as it is"
        );
        assert!(
            f.allows("gilrs_core::platform::platform::gamepad", Level::Warn),
            "named"
        );
        let (f, _) = Filter::parse("symphonia_core::formats::probe=warn");
        assert!(f.allows("symphonia_core::formats::probe", Level::Warn), "named");
        let (back, _) = Filter::parse(&Filter::default().text());
        assert_eq!(back, Filter::default());
    }
}
