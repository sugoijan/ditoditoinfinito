//! Chart model and importers.
//!
//! Holds the format-independent song/chart representation (notes on a
//! 48-ticks-per-beat grid, a [`TimingMap`] converting beats to seconds and
//! back, lane [`Layout`]s as data) and the importers for external formats
//! (StepMania `.sm`/`.ssc`, DWI, Dancing☆Onigiri, FFR). No I/O: importers
//! take text or bytes.
//!
//! See the main plan's §3.2.

pub mod digest;
pub mod formats;
pub mod groove;
pub mod layout;
pub mod model;
pub mod simplify;
pub mod song_ext;
pub mod timing;

pub use digest::ChartDigest;
pub use layout::{BUILTIN_LAYOUTS, Glyph, Lane, Layout, LayoutFamily, PLAYED_DANONI_MODES};
pub use model::{
    Chart, Color, DanoniChart, Difficulty, DisplayBpm, EffectEvent, EffectTime, Note, NoteKind,
    Quantization, Song, SourceFormat, SourceInfo, Tick,
};
pub use timing::{
    BeatWalk, BpmSegment, ComboSegment, FakeSegment, Label, ScrollSegment, SpeedSegment, SpeedUnit,
    StopSegment, TickCount, TimePosition, TimeSignature, TimingMap, WarpSegment,
};

/// Ticks per beat. StepMania's `ROWS_PER_BEAT`; exact for every quantization
/// from 4ths to 192nds and for every DWI bracket.
pub const TICKS_PER_BEAT: i64 = 48;
