//! The schema of `credits/credits.json`: what `xtask gen-credits` writes
//! and the Credits screen reads. One declaration, so that the two cannot
//! drift apart; the file's fields are in the order they are declared.
//!
//! Since round CR1 (2026-12-12, `docs/plans/credits.md`, stage 1) it also
//! carries what the Credits screen's roll shows, [`Roll`]: its lines made
//! by the generator from the records, so that the screen invents nothing.
//! Every field added then has a default, so a file written before reads.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Code or data from another project compiled into the game
/// (`credits/THIRD_PARTY.toml`), with the notice its licence asks to ship.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CodeCredit {
    pub name: String,
    pub what: String,
    /// The files it is in (the generated `CREDITS.md`'s).
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub spdx: String,
    /// The licence's name as shown.
    pub license: String,
    pub holders: Vec<String>,
    pub source: String,
    /// The Git commit taken (empty where there is none).
    pub commit: String,
    pub license_url: String,
    pub notice: String,
    /// The version taken where it is not a Git commit (a release's name).
    #[serde(default)]
    pub version: String,
    /// For an expression of several licences (`MIT AND CC0-1.0`), each
    /// with its own page; empty for one licence, whose page is
    /// `license_url`.
    #[serde(default)]
    pub licenses: Vec<LicenseLink>,
    /// What it is: `code`, `data`, `art`, `font`, `model`, `mark` or
    /// `library` (`THIRD_PARTY.toml`'s `kind`).
    #[serde(default)]
    pub kind: String,
    /// The roll's line it is named on: `code`, `emoji`, `hand`,
    /// `importer` or `mark`.
    #[serde(default)]
    pub group: String,
    /// The name that line shows for it (empty: its holders').
    #[serde(default)]
    pub project: String,
    /// A mark's trademark line, as its `what` writes it.
    #[serde(default)]
    pub trademark: String,
    /// Whether its licence obliges the game to carry something (a notice,
    /// a link); else it is credited by courtesy ([`obliged`]).
    #[serde(default)]
    pub obliged: bool,
}

/// One licence of an expression of several, with its page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LicenseLink {
    /// Its name as shown.
    pub name: String,
    pub spdx: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SongCredit {
    /// Its folder (the generated `CREDITS.md`'s).
    #[serde(default)]
    pub id: String,
    pub title: String,
    pub artist: String,
    pub source_url: String,
    pub source_path: String,
    pub source_commit: String,
    #[serde(default)]
    pub retrieved: String,
    pub parts: Vec<PartCredit>,
    /// Chart author → playable charts credited to them.
    #[serde(default)]
    pub chart_authors: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub excluded: Vec<String>,
    #[serde(default)]
    pub modifications: Vec<String>,
    /// Its playable charts, each with its author as the simfile's
    /// `#CREDIT` writes it and the people that names
    /// (`credits/people.toml`'s spellings joined), in the simfile's order:
    /// the screen words each as song select does.
    #[serde(default)]
    pub charts: Vec<ChartCredit>,
}

/// A playable chart of a bundled song and who made it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartCredit {
    /// As the simfile's `#CREDIT` writes it (empty: uncredited).
    pub author: String,
    /// The people it names, as the roll shows them.
    #[serde(default)]
    pub people: Vec<String>,
    /// The chart's layout's id (`dance-single`).
    pub layout: String,
    /// Its difficulty's name (`Challenge`).
    pub difficulty: String,
    pub meter: u32,
}

/// A bundled noteskin (`assets/noteskins/<game>/<name>/`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkinCredit {
    pub name: String,
    pub author: String,
    pub source_url: String,
    pub source_path: String,
    pub source_commit: String,
    #[serde(default)]
    pub retrieved: String,
    pub parts: Vec<PartCredit>,
    #[serde(default)]
    pub excluded: Vec<String>,
    #[serde(default)]
    pub modifications: Vec<String>,
}

/// One of our announcers (`assets/announcers/<name>/PROVENANCE.toml`):
/// what made it, its licence, and the recordings its voice learned from
/// where they ask for credit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnnouncerCredit {
    pub name: String,
    pub author: String,
    pub language: String,
    /// "Kokoro-82M (hexgrad, Apache-2.0), voice bm_george".
    pub made_with: String,
    pub model_url: String,
    pub revision: String,
    #[serde(default)]
    pub made: String,
    pub parts: Vec<PartCredit>,
    #[serde(default)]
    pub trained_on: Vec<TrainedOnCredit>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrainedOnCredit {
    pub voice: String,
    pub what: String,
    pub url: String,
    pub spdx: String,
    pub holders: Vec<String>,
    pub license_url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartCredit {
    pub part: String,
    pub spdx: String,
    pub holders: Vec<String>,
    /// The licence's own text or page.
    pub url: String,
    /// The page where the work's source declares this licence, where it
    /// does so on a page of its own (OutFox Serenity's guidelines).
    #[serde(default)]
    pub declared: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FontCredit {
    /// The file's name; for [`FontCredit::title`], the font's.
    pub file: String,
    /// Its family's name, as the file's own `name` table says it (the
    /// title's font: its record's name).
    #[serde(default)]
    pub family: String,
    pub spdx: String,
    pub holders: String,
    pub source: String,
    #[serde(default)]
    pub modified: String,
    /// The licence's page.
    #[serde(default)]
    pub license_url: String,
    /// What its licence asks every copy to carry: its copyright notice
    /// (the file's own), then the licence's text.
    #[serde(default)]
    pub notice: String,
    /// The font the title's lettering is shaped from (Dosis,
    /// `assets/title/PROVENANCE.toml`): no file of it ships.
    #[serde(default)]
    pub title: bool,
}

/// The video decoder: FFmpeg and what is linked with it, the web's module
/// (`video/build.sh`) or the desktop's helper (`video/build-native.sh`),
/// each build's file its own's (components, notices).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VideoCredit {
    pub name: String,
    pub version: String,
    pub spdx: String,
    pub homepage: String,
    pub source_url: String,
    /// The release tarball at FFmpeg, and the same file served next to the
    /// module (`xtask stage-video`), as a path relative to the site.
    pub tarball_url: String,
    pub tarball: String,
    pub tarball_sha256: String,
    /// The flags after the toolchain ones, the decoders last.
    pub configure: Vec<String>,
    /// The desktop helper's (`video/build-native.sh`), the decoders last:
    /// the desktop's Credits screen shows these.
    #[serde(default)]
    pub native_configure: Vec<String>,
    pub components: Vec<ComponentCredit>,
    /// Served next to the module, when the build has it.
    pub notices: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentCredit {
    pub name: String,
    pub spdx: String,
    pub url: String,
    /// Its short name, as the roll's video line shows it.
    #[serde(default)]
    pub short: String,
}

/// What the roll shows, in its order (`docs/plans/credits.md`, 5.2): its
/// lines are the generator's, every name data (no licence's name since
/// round CR1d: those are in the pop-ups); the screen
/// adds only its headings and labels, which are messages.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Roll {
    /// "Made by": the people who made the game's own works.
    #[serde(default)]
    pub people: Vec<PersonCredit>,
    /// "With the work of": the bundled songs, in their order.
    #[serde(default)]
    pub songs: Vec<SongLine>,
    /// The collections the songs come from, named after them ("OutFox
    /// Serenity": a holder of every song's charts, "OutFox Serenity
    /// contributors", left out of their lines).
    #[serde(default)]
    pub collections: Vec<String>,
    #[serde(default)]
    pub noteskins: Vec<WorkLine>,
    /// What an announcer voice learned from.
    #[serde(default)]
    pub readings: Vec<WorkLine>,
    /// "Built with": its lines, in their order.
    #[serde(default)]
    pub groups: Vec<GroupLine>,
    /// The tools and the coding assistants (`credits/tools.toml`).
    #[serde(default)]
    pub tools: Vec<ToolCredit>,
    /// The models whose output ships, from the records' `made_with` (the
    /// announcers'): the speech synthesis line.
    #[serde(default)]
    pub models: Vec<ModelCredit>,
    /// The marks' trademark lines (Twitch's), each with its entry in
    /// [`Credits::code`](crate::credits) (an index).
    #[serde(default)]
    pub marks: Vec<MarkLine>,
    /// "Special thanks" (`credits/thanks.toml`, round CR1d): its groups,
    /// each a few names and the reason they are thanked, in the file's
    /// order.
    #[serde(default)]
    pub thanks: Vec<ThanksGroup>,
    /// The game's own licence: its holders.
    #[serde(default)]
    pub game_holders: Vec<String>,
    /// The game's own licence's notice (MIT, with its holders).
    #[serde(default)]
    pub game_notice: String,
}

/// One build's roll as the game compiles it in (`credits/roll-web.json`,
/// `credits/roll-desktop.json`, written by `xtask gen-credits`, round
/// CR1b): its lines never come from a file read at run time. `key` is
/// a hash of the roll's own JSON, which the build's details file
/// (`credits.json`, `credits-desktop.json`) carries too as `roll_key`:
/// details are shown only where the keys match.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CompiledRoll {
    pub key: String,
    pub roll: Roll,
}

/// A person of "Made by" (`credits/people.toml`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PersonCredit {
    pub id: String,
    pub name: String,
    /// The name in Latin letters, where the name is in another script.
    #[serde(default)]
    pub latin: String,
    /// Their page, only where they give one.
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub roles: Vec<String>,
    /// What they made for the game.
    #[serde(default)]
    pub works: Vec<WorkCredit>,
}

/// One work a person made for the game: what it is, its licence, its
/// notice or its licence's page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorkCredit {
    /// `game`, `noteskin`, `announcer` or `code`.
    pub kind: String,
    /// Its name (data: a skin's, a voice's, an entry's; the game's own
    /// name for `game`).
    pub name: String,
    /// The parts of it that are this person's, as the records write them
    /// (each with its licence).
    #[serde(default)]
    pub parts: Vec<PartCredit>,
    /// The notice its licence asks for (MIT's, with its holders), where
    /// it has one; else its licence's page is in its parts.
    #[serde(default)]
    pub notice: String,
}

/// A song's lines in the roll.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SongLine {
    /// The song (an index into `songs`).
    pub song: usize,
    /// Its title, as the roll shows it (data). No licence's name: those
    /// are in its pop-up (round CR1d).
    #[serde(default)]
    pub title: String,
    /// Each part's people: its holders, and for the charts the authors
    /// the simfile's `#CREDIT` tags name, spellings joined.
    pub parts: Vec<RollPart>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RollPart {
    /// As the record names it (`music`, `charts`, `graphics`).
    pub part: String,
    pub people: Vec<String>,
}

/// A noteskin's or a reading's line: its name and its people (its
/// licences are in its pop-up, round CR1d).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorkLine {
    /// The noteskin's (an index into `noteskins`), or the announcer's (an
    /// index into `announcers`, with [`WorkLine::trained`]).
    pub index: usize,
    /// The reading's index in its announcer's `trained_on`.
    #[serde(default)]
    pub trained: usize,
    pub name: String,
    pub people: Vec<String>,
}

/// A line of "Built with": a group and the names it shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupLine {
    /// `fonts`, `video`, `code`, `importer`, `emoji`, `hand`,
    /// `libraries`, `tools`, `speech` or `assistants`.
    pub group: String,
    /// The names it shows, each once.
    pub names: Vec<String>,
    /// How many things it holds (the libraries: the standard library
    /// and the crates; the tools: all of them).
    pub count: usize,
    /// Its entries in `code`, for the groups of code from other projects.
    #[serde(default)]
    pub items: Vec<usize>,
}

/// A tool whose output ships, or a coding assistant (`credits/tools.toml`):
/// credited by courtesy, no licence text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ToolCredit {
    pub name: String,
    /// What it made in the game (data, as the record writes it).
    #[serde(default)]
    pub made: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub assistant: bool,
}

/// A model whose output ships (the announcers' `made_with`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelCredit {
    /// Its name ("Kokoro-82M").
    pub name: String,
    /// What it made: the voices' names.
    pub made: Vec<String>,
    /// Its page, as the records give it.
    #[serde(default)]
    pub link: String,
}

/// A group of "Special thanks": its names, and one reason under them
/// all (a group of one: the reason is that name's alone).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThanksGroup {
    pub names: Vec<ThanksName>,
    /// Why, as a key the screen words as a message (`livestreams`);
    /// empty: none.
    #[serde(default)]
    pub reason: String,
}

/// A name of "Special thanks" (data, as the maintainer writes it).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThanksName {
    pub name: String,
    /// Their page, only where the maintainer gives one: shown in its
    /// pop-up, never on the roll.
    #[serde(default)]
    pub link: String,
    /// The person named together with their chat, one line ("Zoe and
    /// Zoe's chat"): the screen words it as a message taking the name.
    #[serde(default)]
    pub chat: bool,
    /// A key where languages write the name their own way (Japanese:
    /// ゾイ for Zoe): the screen shows the message
    /// `pages-credits-thanks-name-<key>` in the name's place. Empty: the
    /// name as written, in every language.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
}

/// A mark's trademark line, and its entry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MarkLine {
    pub line: String,
    /// Its entry (an index into `code`).
    pub code: usize,
}

/// Whether an entry under `spdx` is obliged to carry something (its
/// notice, its licence's link, its source where MPL or LGPL asks one),
/// or is credited by courtesy (CC0, the Unlicense, the public domain:
/// they ask nothing). A mark is obliged by its owner's guidelines.
pub fn obliged(spdx: &str) -> bool {
    !spdx
        .split(" AND ")
        .flat_map(|s| s.split(" OR "))
        .map(str::trim)
        .all(|id| matches!(id, "CC0-1.0" | "Unlicense" | "LicenseRef-PublicDomain"))
}

/// Rust's standard library (`core`, `alloc`, `std` and what they bring
/// in), compiled into every build and listed by no `cargo tree`: credited
/// as the installed toolchain ships its notices
/// (`share/doc/rust/COPYRIGHT-library.html` and `licenses/`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StdCredit {
    /// As the toolchain's notices name it ("The Rust Standard Library").
    pub name: String,
    /// The compiler's version that built it (`rustc --version`).
    pub version: String,
    /// What it is licensed under, as its notices say.
    pub license: String,
    /// Its notices: the in-tree files' licences and copyrights, then the
    /// texts of the licences they name.
    pub notice: String,
    /// Where its source is.
    pub source: String,
}
