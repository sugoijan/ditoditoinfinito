//! The announcer in play and on the results (plan `announcers`,
//! step 4): when each line speaks, as StepMania 5.1's `ScreenGameplay`
//! and `ScreenEvaluation` have it (research note `announcers`,
//! sections 2.2 and 2.3), over what the play already knows each frame.
//! The shells decode the sounds ([`wanted`]: the lines the play can
//! speak, a few of each, the next of the run's turn, [`Bags`]) into a
//! [`Voice`] and hand it to the session; the [`Announcer`] plays them on
//! the voice's bus ([`AudioBackend::play_voice`]), the director deciding
//! what is said and when (`ddi_voice_director`, plan `announcer-revamp`,
//! step 2 of section 2.16: round S2a) over the moments the play raises
//! ([`moments`]), and cutting a line with a fade where its class lets
//! another ([`AudioBackend::stop`]). Presentation only: it never touches
//! judging, the clock or a play's log, and a line not decoded when it is
//! due is left out (Start never waits for it).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

use ddi_engine::player::Results;
use ddi_engine::rules::ddi::Lamp as DdiLamp;
use ddi_engine::rules::{FullCombo, GradeTable};
use ddi_engine::transform::SplitMix64;
use ddi_library::announcer::pool::{LineMark, Marks, TakeMark};
use ddi_library::announcer::{Asked, Battle, Grade, Kept, Letter, Line, Remark, Spoken};
use ddi_library::path::RelPathBuf;
use ddi_platform::{AudioBackend, SoundId};
use ddi_voice_director::{
    Class, Command, Director, Facts, Has, Level, Lines, Moment as Raised, Place, Sense,
    Step as DStep, TakeInfo, When,
};

pub mod ahead;
pub mod battle;
pub mod cache;
pub mod evaluation;
pub mod kept;
pub mod log;
pub mod moments;
pub mod scene;
pub mod spots;
pub mod trace;

pub use log::{AnnouncerLog, TakeId};
pub use trace::Trace;
use trace::{Entry, Reason, TRACE_ENTRIES};

pub use ddi_library::announcer::{CHEER_DELAY, COMBO_GAP, GO_BEFORE};
/// A line starts this far ahead of now on the audio clock, so its start
/// is never in the past by the time it is scheduled.
pub(crate) const LEAD: f64 = 0.03;

/// How far ahead of the voice's time a stored replay puts its log's
/// lines on the audio clock (round EA, A1, proposed): fifteen frames at
/// 60 Hz, so a frame that stalls up to about this long starts none of
/// them late, and a quit within it has little to take back.
pub const REPLAY_AHEAD: f64 = 0.25;

/// The most sounds a stored replay keeps on the audio clock ahead of the
/// frames that reach them (review 6, M1, proposed): a kept play's log is
/// data an import brings in, and one made to start thousands of lines at
/// once would put them all there. A play's log starts a line or two in
/// [`REPLAY_AHEAD`]; one past this is started by its frame, as a line was
/// before round EA.
pub const AHEAD_AT_MOST: usize = 16;

/// How late a stored replay may still say a line whose take was not
/// ready at its time (round EA, A2, proposed), where it still ends
/// before the next line its log starts: half a second.
pub const LATE_AT_MOST: f64 = 0.5;

/// The lines a play speaks: in play and on its results.
pub fn speaks(line: Line) -> bool {
    matches!(line.spoken(), Spoken::Play | Spoken::Results)
}

/// How many of a line's sounds a play decodes (decision 8: at most
/// four): the comments and the evaluation's remarks, the combo past 1000 and a battle's attacks speak
/// again and again, a broken combo, the comeback, the retort and a
/// stage's steps now and then, the rest once a play.
pub fn variants(line: Line) -> usize {
    match line {
        Line::CommentHot
        | Line::CommentGood
        | Line::CommentDanger
        | Line::CommentOni
        | Line::Remark(_)
        | Line::ComboOverflow
        | Line::Battle(Battle::AttackIncoming | Battle::AttackLaunched) => 4,
        // The comeback (O12) and the retort (C6) at most twice a play: a
        // take for each; a chart's trouble spots (C3, at most three) two.
        Line::ComboStopped
        | Line::Comeback
        | Line::Retort
        | Line::SpotClean
        | Line::SpotCleanFirst
        | Line::SpotAhead
        | Line::Battle(Battle::StepUp | Battle::StepDown) => 2,
        _ => 1,
    }
}

/// How each line's takes come round (round S2d, plan `announcer-revamp`,
/// section 2.16): what a voice decodes draws `count` of a line's files,
/// by place, those to say first first.
pub trait Draw {
    /// The next `count` (at most `files.len()`) of announcer `key`'s
    /// `line`'s `files`, each once.
    fn draw(&mut self, key: &str, line: Line, files: &[RelPathBuf], count: usize) -> Vec<usize>;
}

/// The run's turn of each line's takes (round S2d, plan
/// `announcer-revamp`, section 2.16), per announcer and choice
/// ([`Kept::bag_key`]) and line, for the whole run of the game: rounds,
/// each holding every take once in a shuffled order, a new round's first
/// drawn from all but the take last heard and the rest shuffled after
/// it, so that no take comes twice in a row and none again before all
/// have (two takes take turns). The play, the results, a stage and song
/// select draw from it alike.
///
/// It moves on only with what was said: a voice's decode looks at the
/// next takes without taking them ([`Bags::upcoming`]), and a line
/// started takes its take ([`Bags::heard`], through [`Voice::on_heard`];
/// a line cut counts, one dropped does not).
#[derive(Clone, Debug)]
pub struct Bags {
    turns: HashMap<(String, Line), Turn>,
    /// The turns' seed (each line's own drawn from it, its key's and
    /// line's).
    base: u64,
    /// The plays' seeds ([`Bags::play_seed`]).
    seed: u64,
}

/// One line's turn ([`Bags`]).
#[derive(Clone, Debug)]
struct Turn {
    /// The line's files ([`file_id`]), as the round was drawn from: the
    /// takes are their places.
    files: Vec<u64>,
    /// The rest of the round, in the order to say them.
    round: VecDeque<usize>,
    /// The file last heard ([`file_id`]; one of `files` or not: a take
    /// heard before the line's turn was drawn, a replay's).
    last: Option<u64>,
    /// Its shuffles' state ([`SplitMix64`]).
    rng: u64,
}

impl Turn {
    fn new(rng: u64, files: Vec<u64>) -> Turn {
        Turn {
            files,
            round: VecDeque::new(),
            last: None,
            rng,
        }
    }

    /// A new round: its first drawn from all but the take last heard
    /// (where there are two or more), the rest shuffled after it.
    fn plan(&mut self) {
        let n = self.files.len();
        let mut rng = SplitMix64(self.rng);
        let mut all: Vec<usize> = (0..n).collect();
        let first: Vec<usize> = all
            .iter()
            .copied()
            .filter(|&i| n < 2 || Some(self.files[i]) != self.last)
            .collect();
        if let Some(&f) = first.get((rng.next_u64() % first.len().max(1) as u64) as usize) {
            all.retain(|&i| i != f);
            rng.shuffle(&mut all);
            all.insert(0, f);
        }
        self.rng = rng.0;
        self.round = all.into();
    }

    /// The next take, as though heard.
    fn next(&mut self) -> Option<usize> {
        if self.round.is_empty() {
            self.plan();
        }
        let i = self.round.pop_front()?;
        self.last = self.files.get(i).copied();
        Some(i)
    }

    /// The next `count` takes, each once, taking none (a look a take:
    /// a conditioned line's draw walks all of them, review 5, H1).
    fn upcoming(&self, count: usize) -> Vec<usize> {
        let want = count.min(self.files.len());
        let mut ahead = self.clone();
        let mut out = Vec::with_capacity(want);
        let mut seen = vec![false; self.files.len()];
        while out.len() < want {
            match ahead.next() {
                Some(i) if !std::mem::replace(&mut seen[i], true) => out.push(i),
                Some(_) => {}
                None => break,
            }
        }
        out
    }

    /// Take `file` heard: out of its round (a new one drawn first where
    /// the last was over), and the file last heard.
    fn heard(&mut self, file: u64) {
        if let Some(i) = self.files.iter().position(|&f| f == file) {
            if self.round.is_empty() {
                self.plan();
            }
            if let Some(at) = self.round.iter().position(|&j| j == i) {
                self.round.remove(at);
            }
        }
        self.last = Some(file);
    }
}

impl Bags {
    pub fn new(seed: u64) -> Bags {
        Bags {
            turns: HashMap::new(),
            base: seed,
            seed,
        }
    }

    /// A play's own seed, drawn from these (plan `announcer-revamp`,
    /// section 2.22: its log keeps it, so that a replay with another
    /// announcer draws that one's takes from it, [`kept::draw`]).
    pub fn play_seed(&mut self) -> u64 {
        let mut rng = SplitMix64(self.seed);
        let seed = rng.next_u64();
        self.seed = rng.0;
        seed
    }

    /// Announcer `key`'s `line`'s turn (begun from the turns' seed, its
    /// key's and line's, where there is none yet).
    fn entry(&mut self, key: &str, line: Line) -> &mut Turn {
        let base = self.base;
        self.turns
            .entry((key.to_string(), line))
            .or_insert_with(|| {
                let own =
                    ddi_library::pack::fnv1a64(format!("{key}\n{}", line.folder()).as_bytes());
                Turn::new(base ^ own, Vec::new())
            })
    }

    /// Announcer `key`'s `line`'s turn, over `files`: begun anew where
    /// they changed (the file last heard kept).
    fn turn(&mut self, key: &str, line: Line, files: &[RelPathBuf]) -> &mut Turn {
        let ids: Vec<u64> = files.iter().map(|f| file_id(f.as_str())).collect();
        let turn = self.entry(key, line);
        if turn.files != ids {
            *turn = Turn {
                last: turn.last,
                ..Turn::new(turn.rng, ids)
            };
        }
        turn
    }

    /// The next `count` (at most `files.len()`) of announcer `key`'s
    /// `line`'s `files`, by place, each once: looked at, none taken.
    pub fn upcoming(
        &mut self,
        key: &str,
        line: Line,
        files: &[RelPathBuf],
        count: usize,
    ) -> Vec<usize> {
        self.turn(key, line, files).upcoming(count)
    }

    /// Announcer `key`'s `line`'s take from file `file` ([`file_id`])
    /// was heard (a line started): its turn moves on.
    /// One heard before the line's turn was drawn (a replay's stored
    /// take, the page or the game just opened) is the take its first
    /// round's first is not.
    pub fn heard(&mut self, key: &str, line: Line, file: u64) {
        self.entry(key, line).heard(file);
    }
}

impl Draw for Bags {
    fn draw(&mut self, key: &str, line: Line, files: &[RelPathBuf], count: usize) -> Vec<usize> {
        self.upcoming(key, line, files, count)
    }
}

/// The shuffles a kept play's seed draws takes from: version 1 logs'
/// results' lines (the play is kept before they are said, and that log
/// does not name them) and a replay told with another announcer
/// ([`kept::draw`]). StepMania 5.1's `g_DirSoundOrder`, as every voice
/// drew before round S2d: each line's sounds taken from a bag, shuffled
/// anew once empty, none again until each has.
#[derive(Clone, Debug)]
pub struct Shuffles {
    bags: HashMap<(String, Line), Vec<usize>>,
    seed: u64,
}

impl Shuffles {
    pub fn new(seed: u64) -> Shuffles {
        Shuffles {
            bags: HashMap::new(),
            seed,
        }
    }

    /// The next `count` (at most `n`) of the `n` sounds of announcer
    /// `key`'s `line`, each once: taken from its bag, which is shuffled
    /// anew once empty (leaving out those already taken).
    pub fn take(&mut self, key: &str, line: Line, n: usize, count: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let want = count.min(n);
        let mut bag = self
            .bags
            .remove(&(key.to_string(), line))
            .unwrap_or_default();
        bag.retain(|&i| i < n);
        while out.len() < want {
            if bag.is_empty() {
                bag = (0..n).filter(|i| !out.contains(i)).collect();
                let mut rng = SplitMix64(self.seed);
                rng.shuffle(&mut bag);
                self.seed = rng.0;
            }
            match bag.pop() {
                Some(i) => out.push(i),
                None => break,
            }
        }
        self.bags.insert((key.to_string(), line), bag);
        out
    }
}

impl Draw for Shuffles {
    fn draw(&mut self, key: &str, line: Line, files: &[RelPathBuf], count: usize) -> Vec<usize> {
        self.take(key, line, files.len(), count)
    }
}

/// The sounds a play of a chart of `notes` notes decodes: those of the
/// lines it can speak ([`speaks`]; no combo it cannot reach; DDI's own
/// lines, its lamps, letters and near the next one, and the evaluation's
/// remarks, only under DDI, `ddi`), up to [`variants`] of each, the next of each line's bag, its
/// opening's first.
pub fn wanted(
    kept: &Kept,
    notes: u32,
    ddi: bool,
    bags: &mut dyn Draw,
) -> Vec<(Line, Vec<RelPathBuf>)> {
    take(kept, bags, |line| {
        speaks(line)
            && match line {
                Line::Combo(n) => n <= notes,
                Line::ComboOverflow => notes > 1000,
                Line::Lamp(_) | Line::Letter(_) | Line::NearNext | Line::Remark(_) => ddi,
                _ => true,
            }
    })
}

/// Whether `settings` play `chart` under DDI: its lamp, letters and the
/// lines of step 2 that say them ([`For::Play`]).
pub fn plays_ddi(settings: &ddi_ui::state::settings::Settings, chart: &ddi_chart::Chart) -> bool {
    settings.ruleset_for(chart).grades.is_ddi()
}

/// Song select's sounds to decode: up to [`MENU_VARIANTS`] of each of
/// its lines, the next of each line's bag, its intro's first. Song select
/// keeps them for the session and speaks each line's in turn
/// ([`Voice::next_asked`]), so entering it again says another of the intro's
/// sounds (round D, 2026-11-14: with one sound a line, as before, every
/// entering said the same sound, heard as the line said twice).
///
/// Of a line some of whose takes have conditions, its plain ones alone:
/// song select's moments know no facts, so no condition holds there
/// (review 5, H1).
pub fn menu(kept: &Kept, bags: &mut dyn Draw) -> Vec<(Line, Vec<RelPathBuf>)> {
    take_each(
        kept,
        bags,
        |line| line.spoken() == Spoken::Menu,
        |_| (MENU_VARIANTS, 0),
    )
}

/// Whose sounds a shell decodes: a play's (of a chart of `notes` notes,
/// under DDI or not, [`wanted`], [`plays_ddi`]), a multiplayer stage's
/// ([`battle::wanted`]) or song select's ([`menu`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    Play { notes: u32, ddi: bool },
    Stage,
    Menu,
}

impl For {
    /// Its sounds of announcer `kept`, the next of each line's bag in
    /// `bags`.
    pub fn wanted(self, kept: &Kept, bags: &mut dyn Draw) -> Vec<(Line, Vec<RelPathBuf>)> {
        match self {
            For::Play { notes, ddi } => wanted(kept, notes, ddi, bags),
            For::Stage => battle::wanted(kept, bags),
            For::Menu => menu(kept, bags),
        }
    }
}

/// How many of a song select line's sounds are decoded for the session
/// ([`menu`]): its few lines are said again at every entering, each in
/// turn among these (StepMania 5.1 says another of the folder's each
/// time, `g_DirSoundOrder`).
pub const MENU_VARIANTS: usize = 8;

/// The most of a line's conditioned sounds a play decodes where some of
/// its takes are said only under conditions (a pack's `when`, round S7a;
/// proposed): the next ones of its turn, up to this many, so that one
/// meeting a moment's conditions is there to say, beside [`variants`] of
/// its plain ones (review 5, H1: the conditioned never crowd them out).
pub const CONDITIONED_VARIANTS: usize = 8;

/// [`variants`] of each of `kept`'s lines `which` keeps, from their bags,
/// those said first first: a play's opening, then here we go; song
/// select's intro. A line some of whose takes have conditions: as many
/// of its plain ones, and up to [`CONDITIONED_VARIANTS`] of the others
/// (round S7a; review 5, H1).
fn take(
    kept: &Kept,
    bags: &mut dyn Draw,
    which: impl Fn(Line) -> bool,
) -> Vec<(Line, Vec<RelPathBuf>)> {
    take_each(kept, bags, which, |line| {
        (variants(line), CONDITIONED_VARIANTS)
    })
}

/// [`take`], of each line `count(line)`'s sounds: of a line none of whose
/// takes have conditions, its first many from its bag (as before round
/// S7a); of one some of whose have, its next plain ones up to the first,
/// its next conditioned ones up to the second, in its turn's order, and
/// every sound of a file several of its takes share with other marks.
fn take_each(
    kept: &Kept,
    bags: &mut dyn Draw,
    which: impl Fn(Line) -> bool,
    count: impl Fn(Line) -> (usize, usize),
) -> Vec<(Line, Vec<RelPathBuf>)> {
    // Its shuffles apart for each of its choices (English and Japanese
    // take turns apart).
    let key = kept.bag_key();
    let mut lines: Vec<(Line, Vec<RelPathBuf>)> = kept
        .lines
        .iter()
        .filter_map(|(folder, files)| {
            let line = Line::parse(folder)?;
            if !which(line) || files.is_empty() {
                return None;
            }
            let (plain, conditioned) = count(line);
            let picks = if kept.marks.has_conditions(folder) {
                // Walked in its turn's order, each kind counted apart (a
                // take whose `when` asks nothing is plain). A file several
                // takes share with other marks (round FD) is kept whole,
                // every sound, outside the counts (review 6, packs M1:
                // round FD's other way), so the voice holds each of its
                // takes, its `k`th sound the `k`th's (`Marks::take_at`).
                let (mut p, mut c) = (0, 0);
                let shared = kept.marks.each.get(folder.as_str());
                bags.draw(&key, line, files, files.len())
                    .into_iter()
                    .filter(|&i| {
                        let file = files[i].as_str();
                        if shared.is_some_and(|e| e.contains_key(file)) {
                            return true;
                        }
                        let always = kept
                            .marks
                            .take_at(folder, file, 0)
                            .and_then(|m| m.when.as_ref())
                            .is_none_or(When::is_always);
                        let (n, most) = if always {
                            (&mut p, plain)
                        } else {
                            (&mut c, conditioned)
                        };
                        *n += 1;
                        *n <= most
                    })
                    .collect()
            } else {
                bags.draw(&key, line, files, plain)
            };
            Some((line, picks.into_iter().map(|i| files[i].clone()).collect()))
        })
        .collect();
    lines.sort_by_key(|(line, _)| match line {
        Line::Ready | Line::Restart | Line::SelectMusicIntro => 0,
        Line::HereWeGo => 1,
        _ => 2,
    });
    lines
}

/// An announcer as a record (`ddi::announcer`) names it: ours by its key,
/// the game's own; an imported one `imported`, never its name, which the
/// person gave it (round BT2).
pub fn said_announcer(key: &str) -> &str {
    if ddi_library::announcer::is_bundled(key) {
        key
    } else {
        "imported"
    }
}

/// The announcer's sounds not read, said as desktop says it
/// (plan `logging`, "A play's records"): what failed in a word
/// or two (`not opened`, `not read`, `not decoded`), never what was said
/// of it, which may name a file; the sound by its `file` (its path in the
/// pack) only where the announcer is ours, the game's file, never an
/// imported one's, the person's (round BT2: the web's loader).
pub fn not_read(key: &str, kind: &'static str, file: Option<&str>) {
    let announcer = said_announcer(key);
    match file.filter(|_| ddi_library::announcer::is_bundled(key)) {
        Some(file) => ddi_log::warn!(
            target: "ddi::announcer",
            announcer,
            kind,
            file,
            "the announcer's sounds were not read"
        ),
        None => ddi_log::warn!(
            target: "ddi::announcer",
            announcer,
            kind,
            "the announcer's sounds were not read"
        ),
    }
}

/// Settings' sample of an announcer not played ([`not_read`]'s way):
/// what failed in a word or two (`no sound`, `not opened`, `no sounds`,
/// `not read`, `not decoded`, `not played`; `left`: the page went first).
pub fn sample_not_played(key: &str, kind: &'static str) {
    let announcer = said_announcer(key);
    ddi_log::warn!(
        target: "ddi::announcer",
        announcer,
        kind,
        "the announcer's sample was not played"
    );
}

/// An announcer's `announcer.lua` stopped (`stop`, what it said), its
/// folders speaking instead ([`not_read`]'s way: ours by its key, an
/// imported one `imported`; both shells, round LG2). The script is
/// `@announcer.lua` to its Lua, so what it said names no folder.
pub fn script_stopped(key: &str, stop: &dyn std::fmt::Display) {
    let announcer = said_announcer(key);
    ddi_log::warn!(
        target: "ddi::announcer",
        announcer,
        stop = %stop,
        "its script stopped: its folders speak"
    );
}

/// A sound's file, as the voice tells two apart ([`Voice::add_sound`]).
pub fn file_id(path: &str) -> u64 {
    ddi_library::pack::fnv1a64(path.as_bytes())
}

/// A sound of a line as decoded: its rank among the line's sounds asked
/// for, its file ([`file_id`], where the shell told it), its tail
/// (seconds after its voice ends, `ddi_library::announcer::tail`, 0 for
/// none or where nobody measured it) and its buffer.
#[derive(Debug)]
struct Decoded<B> {
    rank: usize,
    file: Option<u64>,
    /// Its file's path and content hash, where the shell told them (the
    /// announcer log's take, [`Voice::add_sound`]).
    take: Option<TakeId>,
    tail: f64,
    buffer: B,
}

/// How a replay says its kept play's log ([`Made`], without its data).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReplayMode {
    /// The voice has not said how it was made yet.
    Waiting,
    Stored,
    Seeded,
    /// Made as a play's: the replay's lines worked out as before the log.
    Fresh,
}

/// What a voice was made of, as the shell made it (plan
/// `announcer-revamp`, section 2.22): the announcer log reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Made {
    /// A play's: announcer `id` resolved with `choice`
    /// (`ddi_library::announcer::Kept::choice`), its takes drawn from the
    /// run's turns ([`Bags`]); the play's log names them, and keeps its
    /// own `seed` for a replay with another announcer ([`Made::Seeded`]).
    Play {
        id: String,
        choice: String,
        seed: u64,
    },
    /// A replay's: the kept play's own takes, its lines said again as it
    /// said them; each take checked as it is read (round EA, A2), and
    /// [`Made::Mended`] from the first found gone or changed
    /// ([`Voice::mend`]).
    Stored,
    /// A replay's: [`Made::Stored`], some of the kept play's takes gone
    /// or changed since (round FD, item 6): each found as it was said as
    /// it was, the others replaced ([`Mended`]); every line at its time.
    Mended(Mended),
    /// A replay's: takes drawn from shuffles of the kept play's seed
    /// ([`Shuffles`]),
    /// its moments told by the director of the day (another announcer, or
    /// a take gone or changed).
    Seeded,
}

/// A stored voice's takes gone or changed since the play, and what says
/// their lines instead ([`Made::Mended`], round FD, item 6, the
/// maintainer's C4 "B"): each such line's takes as a replay with another
/// announcer draws them (from shuffles of the play's seed, resolved with
/// the play's own choices: [`kept::Plan::make`]), its `k`th saying in
/// the log said by the `k`th of them, wrapping; a line with none any
/// more not said there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mended {
    /// Each stored take not found as it was, by line, in the order first
    /// said.
    pub replaced: Vec<(Line, TakeId)>,
    /// Each line of [`Mended::replaced`]'s takes in the order drawn, by
    /// path in the pack.
    pub drawn: Vec<(Line, Vec<String>)>,
}

/// What says a stored take's line where its take is not found as it was
/// ([`Voice::replacement`]).
#[derive(Clone, Copy)]
enum Replacement {
    /// Not a take replaced ([`Made::Mended`]): not decoded yet.
    None,
    /// Its line has no take any more: not said.
    Gone,
    /// The stored take itself, at this place among its line's sounds.
    AsItWas(usize),
    /// The take that replaces it, at this place among its line's sounds.
    Instead(usize),
}

/// What [`Announcer::say_stored`] did with a stored line.
enum Stored {
    /// Started: the sound put on the audio clock ahead for it, where it
    /// is its take, claimed by its entry ([`Announcer::settle`]).
    Started(Option<(usize, SoundId)>),
    /// Its line has no take any more: not said.
    Gone,
    /// Its take is not decoded yet.
    NotDecoded,
}

/// Whether `rules` raise a moment of `line` at all: its kind not one their
/// level leaves out (`ddi_voice_director::Rules::leaves_out`). Every place
/// the session raises a moment asks this first, so the game never raises
/// a kind left out; the director's own drop of one is the study's and the
/// tests' path.
fn raised(rules: &ddi_voice_director::Rules, line: Line) -> bool {
    !rules.leaves_out(moments::kind(line))
}

/// A stored line left out as its line has no take any more.
fn no_line(tried: Vec<String>) -> Reason {
    Reason::NoLine { tried }
}

/// A stored line left out as its take was not decoded in time.
fn not_decoded(tried: Vec<String>) -> Reason {
    Reason::NotDecoded { tried }
}

/// The announcer's sounds as decoded, by line.
#[derive(Debug)]
pub struct Voice<B> {
    /// Each line's sounds, in the order spoken.
    lines: BTreeMap<Line, Vec<Decoded<B>>>,
    /// The file last spoken: a take a pack says for several lines is
    /// never said twice in a row through two of them.
    last: Option<u64>,
    /// The lines being decoded: one of these not there when it is due
    /// was not decoded in time ([`Trace::missing`]); any other the pack
    /// lacks ([`Trace::absent`]).
    expected: BTreeSet<Line>,
    /// How many of each line's sounds are being decoded, where the shell
    /// said ([`Voice::expect_sounds`]).
    coming: BTreeMap<Line, usize>,
    /// The next of each line's sounds.
    cursor: BTreeMap<Line, usize>,
    /// What the shell made it of (`None`: not said, or not yet).
    made: Option<Made>,
    /// Told each take as its line starts ([`Voice::on_heard`]).
    heard: Option<Heard>,
    /// Its pack's classes and senses for its lines (round S7a).
    line_marks: BTreeMap<Line, LineMark>,
    /// Its pack's senses and conditions for its takes, by line and file
    /// ([`file_id`]): a take's one mark; a file several takes of a line
    /// share with other marks (round FD, item 1, `Marks::each`), each of
    /// its sounds' marks in order, its `k`th sound the voice holds for
    /// the line saying the `k`th.
    marks: HashMap<(Line, u64), Vec<TakeMark>>,
    /// Each of [`Mended::replaced`]'s places among the stored takes, as
    /// found ([`Voice::mend`]).
    mend_order: Vec<usize>,
}

/// What a voice tells of each take as its line starts: the line and the
/// take's file ([`file_id`]).
struct Heard(Rc<dyn Fn(Line, u64)>);

impl std::fmt::Debug for Heard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Heard")
    }
}

impl<B> Default for Voice<B> {
    fn default() -> Voice<B> {
        Voice {
            lines: BTreeMap::new(),
            last: None,
            expected: BTreeSet::new(),
            coming: BTreeMap::new(),
            cursor: BTreeMap::new(),
            made: None,
            heard: None,
            line_marks: BTreeMap::new(),
            marks: HashMap::new(),
            mend_order: Vec::new(),
        }
    }
}

impl<B> Voice<B> {
    /// The lines to be decoded ([`wanted`]'s).
    pub fn expect(&mut self, lines: impl IntoIterator<Item = Line>) {
        self.expected.extend(lines);
    }

    /// [`Voice::expect`], each line with how many of its sounds are
    /// decoded: one some of whose came, none of them meeting a moment's
    /// conditions, is decoding until all have (review 5, L5).
    pub fn expect_sounds(&mut self, lines: impl IntoIterator<Item = (Line, usize)>) {
        for (line, n) in lines {
            self.expected.insert(line);
            self.coming.insert(line, n);
        }
    }

    /// What the shell made it of ([`Made`]), once known.
    pub fn set_made(&mut self, made: Made) {
        self.made = Some(made);
    }

    /// A stored voice's take found gone or changed as it was read (round
    /// EA, A2): replaced for its own sayings as `mend` says, its line's
    /// takes drawn for it to come ([`Made::Mended`], as a voice made with
    /// every take read first had it: each list in the order first said).
    pub fn mend(&mut self, mend: &kept::Mend) {
        let mut m = match self.made.take() {
            Some(Made::Stored) => Mended::default(),
            Some(Made::Mended(m)) => m,
            other => {
                self.made = other;
                return;
            }
        };
        let pair = (mend.line, mend.take.clone());
        if !m.replaced.contains(&pair) {
            let at = self.mend_order.partition_point(|&o| o < mend.order);
            self.mend_order.insert(at, mend.order);
            m.replaced.insert(at, pair);
        }
        if !m.drawn.iter().any(|(l, _)| *l == mend.line) {
            m.drawn.push((mend.line, mend.drawn.clone()));
        }
        let first = |line: &Line| m.replaced.iter().position(|(l, _)| l == line);
        let mut drawn = std::mem::take(&mut m.drawn);
        drawn.sort_by_key(|(l, _)| first(l));
        m.drawn = drawn;
        if mend.more > 0 {
            self.expected.insert(mend.line);
            *self.coming.entry(mend.line).or_default() += mend.more;
        }
        self.made = Some(Made::Mended(m));
    }

    /// What the shell made it of, if it said.
    pub fn made(&self) -> Option<&Made> {
        self.made.as_ref()
    }

    /// What its pack's script says of its lines and takes beyond their
    /// sounds (round S7a: `kept.marks` of the announcer resolved): each
    /// line's class and sense for the director, each take's sense and
    /// conditions. A pack that says none: as before.
    pub fn set_marks(&mut self, marks: &Marks) {
        self.line_marks = marks
            .lines
            .iter()
            .filter_map(|(folder, m)| Some((Line::parse(folder)?, *m)))
            .collect();
        // A take's mark, a shared file's marks over it where it has some
        // ([`Marks::take_at`]).
        fn by_line<T: Clone>(
            map: &BTreeMap<String, BTreeMap<String, T>>,
        ) -> HashMap<(Line, u64), T> {
            (map.iter())
                .filter_map(|(folder, files)| Some((Line::parse(folder)?, files)))
                .flat_map(|(line, files)| {
                    (files.iter()).map(move |(file, m)| ((line, file_id(file)), m.clone()))
                })
                .collect()
        }
        self.marks = (by_line(&marks.takes).into_iter())
            .map(|(k, m)| (k, vec![m]))
            .collect();
        for (k, each) in by_line(&marks.each) {
            if !each.is_empty() {
                self.marks.insert(k, each);
            }
        }
        // Said as the voice is made, the pack read (round FD, item 1).
        for t in &marks.twice {
            ddi_log::info!(
                target: "ddi::announcer",
                line = %crate::said::line(&t.line.folder()),
                differ = t.differ(),
                "a sound is taken twice for one line: each take is its own"
            );
        }
    }

    /// The pack's mark for `line`'s decoded sound `d`, if it has one: of
    /// a file several takes of the line share with other marks, the
    /// mark of the take its place among the file's sounds the voice
    /// holds for the line says ([`Voice::marks`], [`Marks::kth`]).
    fn mark_of(&self, line: Line, d: &Decoded<B>) -> Option<&TakeMark> {
        let file = d.file?;
        let marks = self.marks.get(&(line, file))?;
        let k = if marks.len() > 1 {
            (self.lines.get(&line)?.iter())
                .take_while(|o| !std::ptr::eq(*o, d))
                .filter(|o| o.file == Some(file))
                .count()
        } else {
            0
        };
        Marks::kth(marks, k)
    }

    /// `line`'s decoded sound `d`, `length` seconds long, as the director
    /// takes it: its rank, its voiced length and the sense its pack gives
    /// it (no file: the voice tells its files by [`file_id`] alone, and
    /// the director's `file` is the study's). A play's take and a stored
    /// replay's are made here alike (round R5D).
    fn info(&self, line: Line, d: &Decoded<B>, length: f64) -> TakeInfo {
        TakeInfo {
            take: d.rank,
            file: None,
            length,
            voiced: voiced_length(length, d.tail),
            sense: self.mark_of(line, d).and_then(|m| m.sense),
        }
    }

    /// Whether `line`'s decoded sound `d` may be said for a moment that
    /// knows `facts` (its conditions, where it has some, met).
    fn meets(&self, line: Line, d: &Decoded<B>, facts: &Facts) -> bool {
        self.mark_of(line, d)
            .and_then(|m| m.when.as_ref())
            .is_none_or(|w| w.holds(facts))
    }

    /// `heard` told the line and the take's file ([`file_id`]) of each
    /// take as its line starts (a line cut counts; one dropped does not):
    /// the shell's run of takes ([`Bags::heard`]) moves on with it.
    pub fn on_heard(&mut self, heard: impl Fn(Line, u64) + 'static) {
        self.heard = Some(Heard(Rc::new(heard)));
    }

    /// `line`'s take in `slot` started: told ([`Voice::on_heard`]).
    fn started(&self, line: Line, slot: usize) {
        if let (Some(h), Some(file)) = (
            &self.heard,
            self.lines
                .get(&line)
                .and_then(|s| s.get(slot))
                .and_then(|d| d.file),
        ) {
            (h.0)(line, file);
        }
    }

    /// The takes decoded of each line the results say, in the order
    /// spoken (a kept play's log keeps them, [`log::LogTake`]: the play
    /// is kept before they are said).
    pub fn results_takes(&self) -> Vec<(Line, TakeId)> {
        self.lines
            .iter()
            .filter(|(line, _)| line.spoken() == Spoken::Results)
            .flat_map(|(line, sounds)| {
                sounds
                    .iter()
                    .filter_map(move |d| Some((*line, d.take.clone()?)))
            })
            .collect()
    }

    /// A sound of `line`, decoded: the `rank`th of those asked for,
    /// decoded in any order, spoken in its place among them, what was
    /// spoken already staying behind the line's next sound (none: after
    /// the line's others); from file `path` of the announcer's; its file
    /// `take` where a play's log names it (its path and content hash, as
    /// the announcer log keeps them: `path`'s); its voice followed by a
    /// `tail` of that many seconds as measured
    /// (`ddi_library::announcer::tail::tail`).
    pub fn add_sound(
        &mut self,
        line: Line,
        rank: Option<usize>,
        path: Option<&str>,
        take: Option<TakeId>,
        buffer: B,
        tail: f64,
    ) {
        let file = path.map(file_id);
        let sounds = self.lines.entry(line).or_default();
        let rank = rank.unwrap_or(sounds.len());
        let at = sounds.partition_point(|d| d.rank < rank);
        sounds.insert(
            at,
            Decoded {
                rank,
                file,
                take,
                tail: tail.max(0.0),
                buffer,
            },
        );
        if let Some(next) = self.cursor.get_mut(&line)
            && at < *next
        {
            *next += 1;
        }
    }

    /// TESTS: a sound of `line`, after its others, of no file, no tail.
    #[cfg(test)]
    pub(crate) fn add(&mut self, line: Line, buffer: B) {
        self.add_sound(line, None, None, None, buffer, 0.0);
    }

    /// TESTS: [`Voice::add`] with a `tail`.
    #[cfg(test)]
    pub(crate) fn add_tailed(&mut self, line: Line, buffer: B, tail: f64) {
        self.add_sound(line, None, None, None, buffer, tail);
    }

    /// TESTS: a sound of `line`, after its others, its file `take`'s.
    #[cfg(test)]
    pub(crate) fn add_take(&mut self, line: Line, take: TakeId, buffer: B, tail: f64) {
        let path = take.path.clone();
        self.add_sound(line, None, Some(&path), Some(take), buffer, tail);
    }

    /// The place among `line`'s sounds of take `take`, decoded.
    fn slot_of(&self, line: Line, take: &TakeId) -> Option<usize> {
        self.lines
            .get(&line)?
            .iter()
            .position(|d| d.take.as_ref() == Some(take))
    }

    /// What says `line`'s stored `take` in its `said`th saying (from 0)
    /// where the take is not found as it was ([`Mended`]).
    fn replacement(&self, line: Line, take: &TakeId, said: usize) -> Replacement {
        let Some(Made::Mended(m)) = &self.made else {
            return Replacement::None;
        };
        if !m.replaced.iter().any(|(l, t)| *l == line && t == take) {
            return Replacement::None;
        }
        let drawn = m.drawn.iter().find(|(l, _)| *l == line).map(|(_, d)| d);
        let Some(path) = drawn.and_then(|d| d.get(said % d.len().max(1))) else {
            return Replacement::Gone;
        };
        self.lines
            .get(&line)
            .and_then(|sounds| {
                sounds
                    .iter()
                    .position(|d| d.take.as_ref().is_some_and(|t| t.path == *path))
            })
            .map_or(Replacement::None, Replacement::Instead)
    }

    /// Where a stored replay says `line`'s stored `take` in its `said`th
    /// saying (from 0): the take as it was, else its replacement
    /// ([`Voice::replacement`]); `None` where not decoded yet.
    fn stored_slot(&self, line: Line, take: &TakeId, said: usize) -> Option<Replacement> {
        match self.slot_of(line, take) {
            Some(slot) => Some(Replacement::AsItWas(slot)),
            None => match self.replacement(line, take, said) {
                Replacement::None => None,
                r => Some(r),
            },
        }
    }

    /// The sounds decoded so far.
    pub fn decoded(&self) -> usize {
        self.lines.values().map(Vec::len).sum()
    }

    /// The line of `line`'s chain that has sounds.
    fn find(&self, line: Line) -> Option<Line> {
        self.find_asked(line.into())
    }

    /// The line of `asked`'s chain ([`Asked::chain`]) that has sounds.
    fn find_asked(&self, asked: Asked) -> Option<Line> {
        asked
            .chain()
            .into_iter()
            .find(|l| self.lines.get(l).is_some_and(|b| !b.is_empty()))
    }

    /// The highest count past `old` and up to `new` it has a combo line
    /// for, decoded or being decoded.
    fn combo_within(&self, old: u32, new: u32) -> Option<u32> {
        self.lines
            .keys()
            .chain(&self.expected)
            .filter_map(|l| match *l {
                Line::Combo(n) if n > old && n <= new => Some(n),
                _ => None,
            })
            .max()
    }

    /// The next count past `combo`, up to `most`, whose line it would
    /// say ([`combo_due`]: a count of its own, else a hundred), where it
    /// has a sound for it through the line's chain (decoded or being
    /// decoded: past 1000, `combo overflow` where it has no line of its
    /// own). Looked up as a milestone is reached or a combo breaks, never
    /// a frame: each hundred up to `most` at worst.
    fn next_combo(&self, combo: u32, most: u32) -> Option<u32> {
        let has = |l: &Line| {
            self.lines.get(l).is_some_and(|s| !s.is_empty()) || self.expected.contains(l)
        };
        let own = self
            .lines
            .keys()
            .chain(&self.expected)
            .filter_map(|l| match *l {
                Line::Combo(n) if n > combo && n <= most => Some(n),
                _ => None,
            })
            .min();
        let mut hundred = None;
        let mut h = (combo / 100 + 1) * 100;
        while h <= most && own.is_none_or(|o| h < o) {
            if Line::Combo(h).chain().iter().any(has) {
                hundred = Some(h);
                break;
            }
            h += 100;
        }
        match (own, hundred) {
            (Some(o), Some(h)) => Some(o.min(h)),
            (o, h) => o.or(h),
        }
    }

    /// What it holds: the sounds decoded and the lines expected (a line
    /// it had nothing for may be there once either changes).
    fn held(&self) -> (usize, usize) {
        (self.decoded(), self.expected.len())
    }

    /// The place among `found`'s sounds of the one it speaks next: the
    /// next in turn, past any of the file last spoken where it has
    /// another.
    fn pick(&self, found: Line) -> usize {
        self.pick_where(found, |_| true)
            .unwrap_or_else(|| self.cursor.get(&found).copied().unwrap_or(0))
    }

    /// [`Voice::pick`] among the sounds whose conditions `facts` meet
    /// (round S7a): the next in turn of those, past any of the file last
    /// spoken where there is another; none where none does. With no
    /// conditions, exactly [`Voice::pick`].
    fn pick_given(&self, found: Line, facts: &Facts) -> Option<usize> {
        self.pick_where(found, |d| self.meets(found, d, facts))
    }

    /// The `at`th take of `found` (wrapping) taken: its turn moved past
    /// it and its file the one said last. Its slot among the line's.
    fn took(&mut self, found: Line, at: usize) -> usize {
        self.cursor.insert(found, at + 1);
        let sounds = &self.lines[&found];
        let slot = at % sounds.len();
        self.last = sounds[slot].file;
        slot
    }

    /// The next in turn of `found`'s sounds that `keep` keeps, past any of
    /// the file last spoken where there is another; none where none is
    /// kept ([`Voice::pick`] keeps every one, round EA, B5).
    fn pick_where(&self, found: Line, keep: impl Fn(&Decoded<B>) -> bool) -> Option<usize> {
        let sounds = self.lines.get(&found)?;
        let n = sounds.len();
        let next = self.cursor.get(&found).copied().unwrap_or(0);
        let meets = |skip: usize| keep(&sounds[(next + skip) % n]);
        let first = (0..n).find(|&skip| meets(skip))?;
        if self.last.is_some() {
            for skip in first..n {
                if meets(skip) && sounds[(next + skip) % n].file != self.last {
                    return Some(next + skip);
                }
            }
        }
        Some(next + first)
    }

    /// TESTS: the sound `line` (or the first of its chain decoded) speaks
    /// next.
    #[cfg(test)]
    pub fn peek(&self, line: Line) -> Option<(Line, &B)> {
        self.peek_tailed(line).map(|(found, b, _)| (found, b))
    }

    /// The sound `line` (or the first of its chain decoded) speaks next,
    /// with its tail (seconds).
    pub fn peek_tailed(&self, line: Line) -> Option<(Line, &B, f64)> {
        let found = self.find(line)?;
        let sounds = &self.lines[&found];
        let d = &sounds[self.pick(found) % sounds.len()];
        Some((found, &d.buffer, d.tail))
    }

    /// How long the take `line` (or the first of its chain decoded) would
    /// be said with next, for a moment that knows `facts`, is voiced,
    /// seconds, its sound's length by `duration` (as the director's
    /// [`Lines::peek`] has it): none where it has none for them.
    pub fn next_voiced(
        &self,
        line: Line,
        facts: &Facts,
        duration: impl Fn(&B) -> f64,
    ) -> Option<f64> {
        #[cfg(test)]
        NEXT_VOICED.with(|n| n.set(n.get() + 1));
        let found = self.find(line)?;
        let sounds = &self.lines[&found];
        let at = self.pick_given(found, facts)?;
        let d = &sounds[at % sounds.len()];
        Some(self.info(found, d, duration(&d.buffer)).voiced)
    }

    /// TESTS: [`Voice::next_asked`] of `line` alone.
    #[cfg(test)]
    pub fn next(&mut self, line: Line) -> Option<(Line, &B)> {
        self.next_asked(line.into())
    }

    /// The sound a line asked with another ([`Asked`]) speaks next, of
    /// the first of its chain with sounds ([`Voice::peek_tailed`]'s), its
    /// turn moved past it.
    pub fn next_asked(&mut self, asked: Asked) -> Option<(Line, &B)> {
        let found = self.find_asked(asked)?;
        let at = self.pick(found);
        let slot = self.took(found, at);
        Some((found, &self.lines[&found][slot].buffer))
    }
}

/// How long a sound `length` seconds long with a `tail` of so many seconds
/// after its voice ([`ddi_library::announcer::tail`], `voice-tail-v0`) is
/// said: until its voice ends. Wherever the voice asks whether a line is
/// still being said, or when it ends (a line placed after another, the
/// lines that never talk over one, a stage's line being said), it is
/// this; the sound itself plays to its end, its tail under what follows
/// (both shells' voice buses mix what they play, never cutting one sound
/// for another). A sound without a tail (every StepMania pack's that
/// measures none) is said for its whole length, as before.
pub fn voiced_length(length: f64, tail: f64) -> f64 {
    (length - tail.max(0.0)).max(0.0)
}

/// The voice as the shell decodes it and the session speaks it.
pub type SharedVoice<B> = Rc<RefCell<Voice<B>>>;

/// How long song select's line asked for while its sound decodes may
/// wait to be spoken, seconds (later, its moment has passed).
pub const MENU_WAIT: f64 = 1.5;

/// Song select's lines of the announcer chosen (step 5): its sounds as
/// the shell decodes them, the first time a line is asked for, and the
/// line asked for before its sound came, spoken if it comes while due;
/// the director of song select deciding them ([`Place::Select`]: plan
/// `announcer-revamp`, section 2.8, the start's comment cuts the intro;
/// an intro asked for while one speaks waits as long as it is worth
/// saying). The times are seconds on any clock the shell keeps.
pub struct MenuVoice<B> {
    key: String,
    pub voice: SharedVoice<B>,
    /// A line asked for before its sound was decoded, and when.
    pending: Option<(Asked, f64)>,
    /// The line last asked for with another ([`Asked`]): its fallbacks are
    /// its chain, then that line's.
    asked: Option<Asked>,
    director: Director<'static>,
    /// The takes the voice chose for the starts to come.
    taken: Vec<(Line, usize)>,
    /// The director's sound said last, and the shell's for it once told
    /// ([`MenuVoice::started`]).
    playing: Option<(usize, Option<SoundId>)>,
}

/// What song select's voice asks of the shell now: a line to start (the
/// line found and its sound; the shell tells the sound it played,
/// [`MenuVoice::started`]), and a sound to fade out over so many seconds
/// ([`AudioBackend::stop`]), first.
pub struct MenuSaid<B> {
    pub cut: Option<(SoundId, f64)>,
    pub say: Option<(Line, B)>,
}

impl<B: Clone> MenuVoice<B> {
    /// Announcer `key`'s, its sounds decoded into `voice`.
    pub fn new(key: String, voice: SharedVoice<B>) -> MenuVoice<B> {
        MenuVoice {
            key,
            voice,
            pending: None,
            asked: None,
            director: Director::new(rules(), Place::Select),
            taken: Vec::new(),
            playing: None,
        }
    }

    /// The announcer's key.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// `asked` at `now`, its sounds `duration` long: what to cut and say
    /// now (the line, else the first of its chain, else the line it was
    /// asked with, [`Asked`]); a line whose sound is not there yet waits
    /// for it ([`MenuVoice::poll`]), in place of any line waiting so.
    pub fn ask(
        &mut self,
        asked: impl Into<Asked>,
        now: f64,
        duration: impl Fn(&B) -> f64,
    ) -> MenuSaid<B> {
        let asked = asked.into();
        if asked.or.is_some() {
            self.asked = Some(asked);
        }
        let first = self.director.next_id();
        let out = self.decide(now, Some(moments::of(asked.line, now)), &duration);
        let unsounded = self.director.entry(first).is_some_and(|e| e.unsounded());
        self.pending = unsounded.then_some((asked, now));
        out
    }

    /// At `now`: the line waiting for its sound, once decoded, while it
    /// is due ([`MENU_WAIT`]; dropped once it is not), and a line waiting
    /// behind another starting.
    pub fn poll(&mut self, now: f64, duration: impl Fn(&B) -> f64) -> MenuSaid<B> {
        if let Some((asked, at)) = self.pending {
            if now - at > MENU_WAIT {
                self.pending = None;
            } else if self.voice.borrow().find_asked(asked).is_some() {
                self.pending = None;
                return self.decide(now, Some(moments::of(asked.line, now)), &duration);
            }
        }
        self.decide(now, None, &duration)
    }

    /// The shell's sound for the line it was last given to say.
    pub fn started(&mut self, id: SoundId) {
        if let Some((_, sound @ None)) = &mut self.playing {
            *sound = Some(id);
        }
    }

    /// A line waits for its sound, or behind another.
    pub fn waiting(&self) -> bool {
        self.pending.is_some() || self.director.has_waiting()
    }

    fn decide(
        &mut self,
        now: f64,
        moment: Option<Raised>,
        duration: &dyn Fn(&B) -> f64,
    ) -> MenuSaid<B> {
        let voice = self.voice.clone();
        let mut v = voice.borrow_mut();
        {
            let mut lines = VoiceLines {
                voice: &mut v,
                asked: self.asked,
                duration,
                taken: &mut self.taken,
            };
            self.director.advance(now, &mut lines);
            if let Some(m) = moment {
                self.director.frame(now, &[m], &mut lines);
            }
        }
        let mut out = MenuSaid {
            cut: None,
            say: None,
        };
        let commands: Vec<Command> = self.director.commands().collect();
        for c in commands {
            match c {
                Command::Fade { sound, seconds, .. } => {
                    if let Some((s, Some(id))) = self.playing
                        && s == sound
                    {
                        out.cut = Some((id, seconds));
                    }
                }
                Command::Start { sound, .. } => {
                    if self.taken.is_empty() {
                        continue;
                    }
                    let (line, slot) = self.taken.remove(0);
                    if let Some(d) = v.lines.get(&line).and_then(|s| s.get(slot)) {
                        out.say = Some((line, d.buffer.clone()));
                        self.playing = Some((sound, None));
                        v.started(line, slot);
                    }
                }
            }
        }
        self.director.trim(MENU_TRACE);
        out
    }
}

/// How many entries song select's director keeps.
const MENU_TRACE: usize = 16;

/// What a play is handed before it starts (plan `announcer-revamp`,
/// section 2.5, "The outlook"; round S5c, in place of [`Prior`], which it
/// holds): made once by both shells for a play that is kept, never
/// changed during it. A replay, a playtest, calibration, a stage, a CPU's
/// play and the studio's scenes have none. What is not known is none:
/// the history not loaded yet leaves the prior and the model's part out.
///
/// Since round S6b, the chart's trouble spots where they were made before
/// the play (when the song was shown on song select, off the frame). Not
/// yet: the best's pace (plan section 2.16, step 6; waiting with round
/// S5c's part 2).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outlook {
    /// What the history says of the chart, as before round S5c (the
    /// results' first clear and new record); none where the history does
    /// not know (not loaded yet, its read failed, no store: round FD, as
    /// [`Outlook::plays`]), and neither line is said.
    pub prior: Option<Prior>,
    /// Counting plays of the chart of this kind (its rules, the assist),
    /// fails among them; none where the history does not know (not
    /// loaded yet, its read failed, no store: review 5), which a pack's
    /// `when` on them does not meet.
    pub plays: Option<u32>,
    /// The accuracy expected of the play, a share of the most points (0
    /// to 1): the player model's ([`ddi_ui::state::history::model::KeyStats::expected`]);
    /// none where fewer than two plays of its kind finished. Under DDI the
    /// evaluation's bands are read against it.
    pub expected: Option<f64>,
    /// How much of a stretch the chart is for the player.
    pub stretch: ddi_ui::state::history::model::Stretch,
    /// The song is one of the player's favorites.
    pub favorite: bool,
    /// The chart's trouble spots for plays of this kind, by the chart's
    /// ticks (the session puts them on the play's own clock, its song
    /// offset in it: [`spots::Watching`]), and the player's floor on it;
    /// none where they were not made before the play or it has none.
    pub spots: Option<ddi_ui::state::history::spots::Trouble>,
}

impl From<Prior> for Outlook {
    fn from(prior: Prior) -> Outlook {
        Outlook {
            prior: Some(prior),
            ..Outlook::default()
        }
    }
}

impl Outlook {
    /// The outlook of `song`'s chart `chart` played under `settings`,
    /// before the play to come, where `history` is `loaded`:
    /// [`Prior::before`] from it, and what the player model says of the chart
    /// ([`ddi_ui::state::history::model::PlayerModel::before`], the levels
    /// of song select's model where it made one); `favorite`: the song is
    /// a favorite. The chart's trouble spots where they were made for
    /// its plays now (`ddi_ui::state::history::spots::kept`): looked up,
    /// never made here.
    pub fn before(
        history: &ddi_ui::state::history::History,
        loaded: bool,
        song: &ddi_chart::Song,
        chart: usize,
        settings: &ddi_ui::state::settings::Settings,
        favorite: bool,
    ) -> Outlook {
        use ddi_ui::state::history::{History, model, spots};
        let prior = loaded.then(|| Prior::before(history, song, chart, settings));
        let key = History::key_of_play(song, chart, settings).filter(|_| loaded);
        let before = key
            .as_ref()
            .map(|key| model::PlayerModel::before(history, key, model::kept().as_deref()))
            .unwrap_or_default();
        Outlook {
            prior,
            plays: key.as_ref().map(|_| before.plays),
            expected: before.expected.map(|p| p / 100.0),
            stretch: before.stretch,
            favorite,
            spots: key
                .and_then(|key| spots::kept(history, &key))
                .and_then(|s| s.trouble()),
        }
    }
}

/// What the history says of a chart (under the rules and the assist it
/// is played with) before a play: the results' first clear and new
/// record are told from it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Prior {
    /// A play of it counted (not autoplayed, not quit).
    pub played: bool,
    /// One of them cleared it.
    pub cleared: bool,
    /// The best score ([`ddi_ui::state::history::score_value`]).
    pub best: f64,
}

impl Prior {
    /// What `history` says of `song`'s chart `chart` played under
    /// `settings`, before the play to come.
    /// A first clear reads every clear of the chart for a play with an
    /// assist, only those without one for a play without (plan
    /// `announcer-revamp`, section 2.14, item 7); a new record and near
    /// the next letter read plays of the same kind only.
    pub fn before(
        history: &ddi_ui::state::history::History,
        song: &ddi_chart::Song,
        chart: usize,
        settings: &ddi_ui::state::settings::Settings,
    ) -> Prior {
        let (best, cleared) = history.before_play(song, chart, settings);
        Prior {
            cleared,
            ..Prior::of(best.as_ref())
        }
    }

    fn of(best: Option<&ddi_ui::state::history::Best>) -> Prior {
        use ddi_ui::state::history::{Lamp, score_value};
        best.map_or(Prior::default(), |b| Prior {
            played: b.plays > 0,
            cleared: b.lamp >= Lamp::Clear,
            best: score_value(&b.score),
        })
    }
}

/// What the results' line is told from.
#[derive(Clone, Debug, PartialEq)]
pub struct Ending {
    pub quit: bool,
    pub failed: bool,
    /// The ruleset's grade name (`""`: none).
    pub grade: String,
    pub full_combo: FullCombo,
    /// [`ddi_ui::state::history::score_value`].
    pub score: f64,
    /// Under DDI, the next letter was one note away ([`near_next`]).
    pub near_next: bool,
    /// The ruleset keeps the combo on the fourth judgment: a plain full
    /// combo is then W4's.
    pub combo_w4: bool,
}

impl Ending {
    /// A play's results `r` under `rules`.
    pub fn of(r: &Results, rules: &ddi_engine::rules::Ruleset) -> Ending {
        Ending::with(
            r,
            rules.combo.continue_min == ddi_engine::rules::Judgement::W4,
        )
    }

    /// A play's results `r`, its ruleset keeping the combo on the fourth
    /// judgment where `combo_w4` says.
    pub fn with(r: &Results, combo_w4: bool) -> Ending {
        Ending {
            quit: r.quit,
            failed: r.failed,
            grade: r.grade.clone(),
            full_combo: r.full_combo,
            score: ddi_ui::state::history::score_value(&r.score),
            near_next: near_next(r),
            combo_w4,
        }
    }
}

/// Whether a DDI play's next letter was one note away: the smallest
/// change `next-hint-v1` finds to reach it (the results' quiet line under
/// the grade, `ddi_engine::rules::ddi_hint::next_hint`) changes one note
/// (plan `announcer-revamp`, section 2.21). Never after a fail or a quit,
/// at SSS or Absolute Dito, or without the play's combo course.
pub fn near_next(r: &Results) -> bool {
    use ddi_engine::rules::ddi;
    let Some(view) = r.score.ddi.as_ref() else {
        return false;
    };
    if r.failed || r.quit || r.ddi.is_none() {
        return false;
    }
    if [ddi::ABSOLUTE_DITO, ddi::ABSOLUTE_BOT, "SSS"].contains(&r.grade.as_str()) {
        return false;
    }
    r.course
        .as_ref()
        .and_then(|c| ddi_engine::rules::ddi_hint::next_hint(view, &r.tally, c))
        .is_some_and(|h| h.change.notes() == 1)
}

/// The line of DDI's grade `grade` as it lands (`evaluation grade …`,
/// plan `announcer-revamp`, section 2.21): none for a name that is not
/// one of its letters.
pub fn letter(grade: &str) -> Option<Letter> {
    use ddi_engine::rules::ddi;
    if grade == ddi::ABSOLUTE_DITO || grade == ddi::ABSOLUTE_BOT {
        return Some(Letter::Absolute);
    }
    Letter::ALL
        .into_iter()
        .find(|l| l != &Letter::Absolute && l.name().eq_ignore_ascii_case(grade))
}

/// How a play's song seconds fall on the audio clock: song second `t`
/// at `start + (t − offset) / rate`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    pub start: f64,
    pub offset: f64,
    pub rate: f64,
}

impl Timing {
    /// Where song second `t` falls on the audio clock.
    pub fn at(&self, t: f64) -> f64 {
        self.start + (t - self.offset) / self.rate.max(1e-6)
    }

    /// The song second that falls at `t` on the audio clock
    /// ([`Timing::at`]'s inverse).
    pub fn song_at(&self, t: f64) -> f64 {
        self.offset + (t - self.start) * self.rate.max(1e-6)
    }
}

/// The play as the announcer reads it, each frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    /// The audio clock now.
    pub now: f64,
    /// Host seconds since the last frame.
    pub dt: f64,
    /// The song second judged to.
    pub song_time: f64,
    pub combo: u32,
    /// The gauge's life, `0..=1`.
    pub life: f32,
    /// The gauge is in danger and the play can fail.
    pub danger: bool,
    /// The lives left, where the gauge counts lives.
    pub lives: Option<u32>,
    pub failed: bool,
    /// The end is known: failed at once, the last note judged and its
    /// time passed (or the song over, when a play fails at its end), or
    /// the play's end moment where it is held open to it
    /// (`crate::play::song_end`).
    pub ended: bool,
    /// Past the last note, the play held open to its end moment (round
    /// SE): its routine lines (combos, comments) are over.
    pub outro: bool,
    /// The full combo kept, once the end is known.
    pub full_combo: FullCombo,
    /// Under DDI, the play's lamp, once the end is known (`Lamp::of`, as
    /// the results have it): the end says its line.
    pub lamp: Option<DdiLamp>,
    /// A mistake was judged since the last frame ([`moments::mistake`]):
    /// it may draw the retort (round S3b).
    pub mistake: bool,
}

/// The comeback's watch for `player`'s play from song second `from`
/// (round S3a): its notes from there ([`comeback_notes`]) and its gauge
/// ([`comeback_gauge`]).
pub fn comeback_watch(player: &ddi_engine::player::Player, from: f64) -> ddi_voice_director::Watch {
    ddi_voice_director::Watch::new(
        &rules().comeback,
        &comeback_gauge(player),
        &comeback_notes(player, from),
    )
}

/// `player`'s gauge as the comeback's rule reads it: one that can fail
/// (failing not off), its danger line, a gauge of lives or not.
pub fn comeback_gauge(player: &ddi_engine::player::Player) -> ddi_voice_director::Gauge {
    let rules = player.ruleset();
    ddi_voice_director::Gauge {
        can_fail: !matches!(rules.fail, ddi_engine::FailPolicy::Off),
        danger: rules.gauge.danger_line().map(f64::from),
        lives: rules.gauge.lives().is_some(),
    }
}

/// The notes `player` judges from song second `from`, as the comeback
/// counts them: taps, holds' and rolls' heads and ends, lifts (mines are
/// not notes).
pub fn comeback_notes(player: &ddi_engine::player::Player, from: f64) -> Vec<f64> {
    player
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable && n.note.kind.is_tap_like() && n.seconds >= from)
        .flat_map(|n| [n.seconds, n.end_seconds])
        .collect()
}

/// TESTS: one sound of a test's voice, `len` seconds long with `tail`,
/// of take `take` where given (its file the take's).
#[cfg(test)]
pub(crate) struct Sound {
    pub len: f64,
    pub tail: f64,
    pub take: Option<TakeId>,
}

#[cfg(test)]
impl Sound {
    /// `len` seconds long, of no file, no tail.
    pub(crate) fn of(len: f64) -> Sound {
        Sound::tailed(len, 0.0)
    }

    /// `len` seconds long with `tail`, of no file.
    pub(crate) fn tailed(len: f64, tail: f64) -> Sound {
        Sound {
            len,
            tail,
            take: None,
        }
    }

    /// Take `take`, `len` seconds long with `tail`.
    pub(crate) fn take(take: TakeId, len: f64, tail: f64) -> Sound {
        Sound {
            len,
            tail,
            take: Some(take),
        }
    }
}

/// TESTS: a voice of `sounds`, in turn: each line expected, its sound
/// added after its others.
#[cfg(test)]
pub(crate) fn voice_of(sounds: impl IntoIterator<Item = (Line, Sound)>) -> SharedVoice<f64> {
    let mut v = Voice::default();
    for (line, s) in sounds {
        v.expect([line]);
        match s.take {
            Some(take) => v.add_take(line, take, s.len, s.tail),
            None => v.add_tailed(line, s.len, s.tail),
        }
    }
    Rc::new(RefCell::new(v))
}

/// TESTS: every line a play says, then counts of the tests' own (20, 64,
/// 150).
#[cfg(test)]
pub(crate) fn play_lines() -> impl Iterator<Item = Line> {
    Line::all().into_iter().filter(|l| speaks(*l)).chain([
        Line::Combo(20),
        Line::Combo(64),
        Line::Combo(150),
    ])
}

/// The rules the game's announcer runs at Normal: the director core's
/// ([`ddi_voice_director::RULES`], its defaults as decided), the same the
/// library's studio warns by.
pub fn rules() -> &'static ddi_voice_director::Rules {
    rules_at(Level::Normal)
}

/// The rules of `level` ("Announcer lines", plan `announcer-revamp`,
/// section 2.24): the library's, one value a level.
#[cfg(not(test))]
pub use ddi_library::announcer::kinds::rules_at;

/// The rules of `level`; in this crate's own tests, those a test put in
/// place on its thread ([`with_rules`]: round S9's comparison of Rough's
/// rule before and after), else the game's.
#[cfg(test)]
pub fn rules_at(level: Level) -> &'static ddi_voice_director::Rules {
    TEST_RULES
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| ddi_library::announcer::kinds::rules_at(level))
}

#[cfg(test)]
thread_local! {
    /// TESTS ONLY: [`Voice::next_voiced`]'s calls on this thread.
    pub(crate) static NEXT_VOICED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    static TEST_RULES: std::cell::Cell<Option<&'static ddi_voice_director::Rules>> =
        const { std::cell::Cell::new(None) };
}

/// `f` run with `rules` in place of the game's on this thread (a test's
/// alone: the game has no other rules).
#[cfg(test)]
pub(crate) fn with_rules<T>(rules: &'static ddi_voice_director::Rules, f: impl FnOnce() -> T) -> T {
    let before = TEST_RULES.with(|r| r.replace(Some(rules)));
    let out = f();
    TEST_RULES.with(|r| r.set(before));
    out
}

/// How long a cut fades out the line it ends, seconds (the rules' `cut`,
/// plan `announcer-revamp`, section 2.3): the shells' `stop` is asked
/// for this.
pub const CUT_FADE: f64 = 0.06;

/// A comment the director did not say (another line held the voice past
/// its window, or outranked it) is not raised again for this long,
/// seconds.
pub const COMMENT_RETRY: f64 = 2.0;

/// How many of the shell's sounds the announcer keeps by the director's
/// number, for a cut: the last started.
const SOUNDS: usize = 8;

/// The comments, as [`Announcer::remarks_from`] keeps them: the life's,
/// then the evaluation's remarks (under DDI since round S4b).
const COMMENTS: [Line; 8] = [
    Line::CommentDanger,
    Line::CommentOni,
    Line::CommentHot,
    Line::CommentGood,
    Line::Remark(Remark::Rough),
    Line::Remark(Remark::Even),
    Line::Remark(Remark::Strong),
    Line::Remark(Remark::OnFire),
];

/// The comment of the life in `m`: hot at full life, danger in danger,
/// else good.
fn life_line(m: &Moment) -> Line {
    if m.life >= 1.0 {
        Line::CommentHot
    } else if m.danger {
        Line::CommentDanger
    } else {
        Line::CommentGood
    }
}

/// `line`'s place among [`COMMENTS`].
fn comment_index(line: Line) -> usize {
    COMMENTS.iter().position(|&l| l == line).unwrap_or(0)
}

/// A voice's lines as the director asks after them
/// ([`ddi_voice_director::Lines`]): the sounds decoded, the lines being
/// decoded, each line's chain ([`Line::chain`]) its fallbacks, and the
/// take said next the voice's own ([`Voice::pick`]: in turn, never the
/// file just said twice).
struct VoiceLines<'v, B> {
    voice: &'v mut Voice<B>,
    /// A line asked with another ([`Asked`], song select's): its
    /// fallbacks.
    asked: Option<Asked>,
    /// A sound's whole length, seconds.
    duration: &'v dyn Fn(&B) -> f64,
    /// The takes said, in order: the line and its place among the line's
    /// sounds, for the commands that start them.
    taken: &'v mut Vec<(Line, usize)>,
}

impl<'v, B> VoiceLines<'v, B> {
    /// `voice`'s lines, no line asked with another.
    fn of(
        voice: &'v mut Voice<B>,
        duration: &'v dyn Fn(&B) -> f64,
        taken: &'v mut Vec<(Line, usize)>,
    ) -> VoiceLines<'v, B> {
        VoiceLines {
            voice,
            asked: None,
            duration,
            taken,
        }
    }
}

impl<B> VoiceLines<'_, B> {
    fn info(&self, line: Line, d: &Decoded<B>) -> TakeInfo {
        self.voice.info(line, d, (self.duration)(&d.buffer))
    }
}

impl<B> Lines for VoiceLines<'_, B> {
    fn has(&self, line: &str, facts: &Facts) -> Has {
        let Some(l) = Line::parse(line) else {
            return Has::No;
        };
        if let Some(decoded) = self.voice.lines.get(&l).map(Vec::len).filter(|&n| n > 0) {
            // Decoded: had where a take's conditions are met (round S7a;
            // else the line falls back along its chain), decoding where
            // none is and more of its takes are to come (review 5, L5).
            if self.voice.pick_given(l, facts).is_some() {
                Has::Yes
            } else if self.voice.coming.get(&l).is_some_and(|&n| decoded < n) {
                Has::Decoding
            } else {
                Has::No
            }
        } else if self.voice.expected.contains(&l) {
            Has::Decoding
        } else {
            Has::No
        }
    }

    fn class(&self, line: &str) -> Option<Class> {
        let l = Line::parse(line)?;
        self.voice.line_marks.get(&l).and_then(|m| m.class)
    }

    fn sense(&self, line: &str) -> Option<Sense> {
        let l = Line::parse(line)?;
        self.voice.line_marks.get(&l).and_then(|m| m.sense)
    }

    fn fallbacks(&self, line: &str) -> Vec<String> {
        Line::parse(line).map_or_else(Vec::new, |l| {
            let chain = match self.asked {
                Some(a) if a.line == l => a.chain(),
                _ => l.chain(),
            };
            chain.into_iter().skip(1).map(Line::folder).collect()
        })
    }

    fn peek(&self, line: &str, _said: usize, facts: &Facts) -> Option<TakeInfo> {
        let l = Line::parse(line)?;
        let sounds = self.voice.lines.get(&l).filter(|s| !s.is_empty())?;
        let at = self.voice.pick_given(l, facts)?;
        Some(self.info(l, &sounds[at % sounds.len()]))
    }

    fn take(&mut self, line: &str, _said: usize, facts: &Facts) -> Option<TakeInfo> {
        let l = Line::parse(line)?;
        let n = self.voice.lines.get(&l).map_or(0, Vec::len);
        if n == 0 {
            return None;
        }
        let at = self.voice.pick_given(l, facts)?;
        let slot = self.voice.took(l, at);
        self.taken.push((l, slot));
        Some(self.info(l, &self.voice.lines[&l][slot]))
    }
}

/// How the results' grade landed (round S2a, D3 and D4): at the reveal's
/// end (or at once where nothing is revealed), by a press that skipped
/// it, or under another screen (Settings) opened over the results.
pub use ddi_ui::screens::results::Landed;

/// A multiplayer stage's voice beside the director: what its results
/// will say (which the play's end looks ahead to), its opening, and the
/// play's end and the stage's end kept until they are told.
#[derive(Clone, Debug)]
struct Stage {
    /// The opening's line, once the play has begun.
    opened: Option<Option<Line>>,
    /// The play's end (failed, the full combo, DDI's lamp), kept until
    /// the frame's battle moments are told.
    ending: Option<(bool, FullCombo, Option<DdiLamp>)>,
}

/// A comment tried and not said for want of a sound, or said already in
/// its stretch (round S9): on a battery gauge or not, the life's line,
/// what the voice held then, and the evaluation's stretch where the line
/// is said once a stretch (not tried again until one of them changes).
type Tried = (bool, Line, (usize, usize), Option<u32>);

/// When each line speaks in a play and on its results: the director
/// (`ddi_voice_director`, its rules [`rules`]) deciding the moments the
/// play raises ([`moments`]), its starts and cuts carried out on the
/// voice's bus, its trace kept ([`Trace`]).
pub struct Announcer<B> {
    voice: Option<SharedVoice<B>>,
    /// The rules of the player's level ([`Announcer::at_level`]; Normal's
    /// by default), its director's and its log's.
    rules: &'static ddi_voice_director::Rules,
    /// The voice's gain ([`ddi_ui::state::settings::Settings::voice_volume`]).
    volume: f32,
    /// `None`: nothing to tell first clears and records from (autoplay,
    /// a replay, a playtest).
    prior: Option<Prior>,
    /// Off in calibration (nothing may cue the player).
    on: bool,
    /// Where its director decides the play ([`Announcer::deciding_in`]):
    /// a play's place, a replay's, a battle stage's.
    place: Place,
    timing: Timing,
    /// The first note's song second.
    first_note: Option<f64>,
    /// The line a scene of the announcer studio's is for: what is not it
    /// is said quieter.
    example: Option<Line>,
    /// What opens the play: `gameplay ready`, or after a quick restart
    /// `gameplay restart` (ours, ready where the pack lacks it).
    opening: Line,
    /// Ready and here we go: placed at the first frame, here we go ending
    /// [`GO_BEFORE`] before the first note.
    opened: bool,
    /// Here we go's entry and when it was placed (its moment raised for
    /// its own start; the trace keeps the placing's time, as before).
    go_raised: Option<(usize, f64)>,
    /// Here we go still to place (its sound not decoded at the first
    /// frame), and where it may not start before (ready's end).
    go_after: Option<f64>,
    /// What the last frame knew ([`moments::Play`]).
    play: moments::Play,
    /// The comment last raised, while it may still be said; and the
    /// voice's time before which none is raised again.
    comment: Option<usize>,
    comment_retry: f64,
    /// The earliest each comment ([`COMMENTS`]) may be raised by the
    /// director's spacing, as last read from it
    /// ([`Director::remarks_from`], read again whenever it decided
    /// something): a frame before them raises none.
    remarks_from: [f64; COMMENTS.len()],
    /// The chart ahead (a play of one's own: [`ahead::Ahead`]), for the
    /// spacing's markers (round S2d): when the remarks may begin, the
    /// next milestone, the end.
    ahead: Option<ahead::Ahead>,
    /// The markers of the play's start raised; the next milestone's
    /// time and line as last raised.
    marked: bool,
    expected: Option<(f64, Line)>,
    /// The next trouble spot's warning's start as last raised, expected
    /// ahead by the remarks' spacing (round FD, proposed).
    spot_expected: Option<f64>,
    /// The comeback worked out as the play goes (round S3a, O12): a play
    /// that can have one (not a stage, nor calibration), fed the life
    /// each frame ([`Announcer::with_comeback`]).
    comeback: Option<ddi_voice_director::Watch>,
    /// The chart's trouble spots as the play goes (round S6b, C3): a play
    /// of one's own handed them by its outlook, or a studio's scene
    /// ([`Announcer::with_spots`]), fed each frame's judgments.
    spots: Option<spots::Watching>,
    /// Spot ahead's moment in the frame's batch and its aim as heard
    /// (round S9B), noted on its entry as it is decided
    /// ([`Announcer::decide`]).
    aimed: Option<(usize, spots::Aimed)>,
    /// The play's mistakes so far, each one's number its moments' subject
    /// (round S3b: one mistake, one line).
    mistakes: u32,
    /// The comment last due that had no sound (on a battery gauge, and
    /// the life's line), and what the voice held then: not raised again
    /// each frame until one of them changes.
    unsaid: Option<Tried>,
    /// A multiplayer stage's ([`battle`]).
    stage: Option<Stage>,
    /// Battle lines due ahead, raised with the next frame.
    dues: Vec<f64>,
    director: Director<'static>,
    /// The hidden evaluation (round S4b, step 4): under DDI, in a play of
    /// one's own, its remarks in place of the life's hot and good comments
    /// ([`Announcer::with_evaluation_decided`]), fed each frame's judgments
    /// ([`Announcer::judged`]).
    pub(crate) evaluation: Option<evaluation::Evaluating>,
    /// What the remarks are read against, decided as the play began
    /// (round E5b; today's bands by default).
    remarks: evaluation::Decided,
    /// The takes the voice chose for the starts to come.
    taken: Vec<(Line, usize)>,
    /// The director's sounds and the shell's, the last started.
    sounds: VecDeque<(usize, SoundId)>,
    /// The first entry of the director's not yet converted for the trace.
    synced: usize,
    /// Those before it that may still change, as the last converted were
    /// ([`Director::unsettled`]): converted again (review 5, S1).
    unsettled: Vec<usize>,
    /// Tests: the director's entries converted for the trace, of all.
    #[cfg(test)]
    converted: usize,
    /// A frame's moments, kept to be filled again.
    batch: Vec<Raised>,
    /// The press that skipped the results' reveal, its entry (a stage's
    /// places known then are skipped with it).
    skipped_by: Option<usize>,
    /// What it sees and says, kept for the play's announcer log (a play
    /// that may be kept, [`Announcer::logged`]).
    recorder: Option<kept::Recorder>,
    /// A kept play's announcer log said again: its replay's
    /// ([`Announcer::replaying`]).
    replayed: Option<kept::Replayed>,
    /// What the outlook says before the play, for a pack's `when` (round
    /// S7a): the stretch, the plays of the chart and the favorite; none
    /// where the play has no outlook ([`Announcer::knowing`]).
    known: Facts,
    /// What it did, for the record and the tests (`__DDI_DEBUG.announcer`,
    /// desktop's records, the studio's scenes): every moment's entry and
    /// the line last started ([`trace`]).
    pub trace: Trace,
    /// The comparison's look at each frame's judgments, in tests alone
    /// (`play/tests/stage/compare.rs`, [`Announcer::judged`]).
    #[cfg(test)]
    pub(crate) observe: Option<Observe>,
}

/// A test's look at a frame's judgments (`player`'s, `events`, judged to
/// song second `t`).
#[cfg(test)]
pub(crate) type Observe =
    Box<dyn FnMut(&ddi_engine::player::Player, &[ddi_engine::judge::JudgeEvent], f64)>;

/// A director of `place` for a play on the music's `timing`: its play
/// starts where the music's does (the retort's first seconds counted
/// from there, round S3b).
fn director(
    rules: &'static ddi_voice_director::Rules,
    place: Place,
    timing: &Timing,
) -> Director<'static> {
    let mut d = Director::new(rules, place);
    d.play_starts_at(timing.start);
    d
}

/// The combo line due as the combo goes from `old` to `new`: the highest
/// count reached that `voice` has a line for (any count: `gameplay 64
/// combo`), else the hundred crossed (StepMania's to 1000; past it,
/// `combo overflow` where the pack has no line of its own, as in 5.1).
fn combo_due<B>(voice: Option<&SharedVoice<B>>, old: u32, new: u32) -> Option<Line> {
    if new <= old {
        return None;
    }
    let own = voice.and_then(|v| v.borrow().combo_within(old, new));
    own.or_else(|| (new / 100 > old / 100 && new >= 100).then_some(new / 100 * 100))
        .map(Line::Combo)
}

impl<B> Announcer<B> {
    /// `on`: it speaks at all; `first_note`: the chart's first judged
    /// note's song second, if any.
    pub fn new(
        on: bool,
        volume: f32,
        prior: Option<Prior>,
        timing: Timing,
        first_note: Option<f64>,
    ) -> Announcer<B> {
        let rules = rules();
        Announcer {
            voice: None,
            rules,
            volume,
            prior,
            on,
            place: Place::Play,
            timing,
            first_note,
            example: None,
            opening: Line::Ready,
            opened: false,
            go_after: None,
            go_raised: None,
            play: moments::Play::default(),
            comment: None,
            comment_retry: f64::NEG_INFINITY,
            remarks_from: [f64::NEG_INFINITY; COMMENTS.len()],
            ahead: None,
            marked: false,
            expected: None,
            spot_expected: None,
            comeback: None,
            spots: None,
            aimed: None,
            mistakes: 0,
            unsaid: None,
            stage: None,
            dues: Vec::new(),
            director: director(rules, Place::Play, &timing),
            taken: Vec::new(),
            sounds: VecDeque::with_capacity(SOUNDS),
            evaluation: None,
            remarks: evaluation::Decided::default(),
            synced: 0,
            unsettled: Vec::new(),
            #[cfg(test)]
            converted: 0,
            batch: Vec::new(),
            skipped_by: None,
            recorder: None,
            replayed: None,
            known: Facts::default(),
            trace: Trace::default(),
            #[cfg(test)]
            observe: None,
        }
    }

    /// Decided by the rules of `level` (the player's "Announcer lines",
    /// plan `announcer-revamp`, section 2.24): its director, the remarks'
    /// spacing, the kinds it leaves out (never raised), its log's rules'
    /// name. Set before the play's other parts (a stage's place).
    pub fn at_level(mut self, level: Level) -> Announcer<B> {
        self.rules = rules_at(level);
        self.director = director(self.rules, self.place, &self.timing);
        self
    }

    /// Its director deciding the play at `place`: what the play is for
    /// (round EA, B5, proposed: a replay's, a calibration test's), which
    /// tells what a play's does but for what it reads of earlier plays.
    pub fn deciding_in(mut self, place: Place) -> Announcer<B> {
        self.place = place;
        self.director = director(self.rules, place, &self.timing);
        self
    }

    /// The rules it runs (its level's).
    pub fn rules(&self) -> &'static ddi_voice_director::Rules {
        self.rules
    }

    /// Whether a moment of `line` is raised at all ([`raised`]).
    fn raises(&self, line: Line) -> bool {
        raised(self.rules, line)
    }

    /// Whether kind `id` is told at the play's place (a battle stage's,
    /// else a play's), asked before a play's routine moment is raised
    /// (round EA, B1, `Tag::Routine`). The play's place, not the one the
    /// director has gone on to: a play's results landed do not stop its
    /// spots' end being raised, as before.
    fn tells(&self, id: &str) -> bool {
        let place = if self.stage.is_some() {
            Place::Stage
        } else {
            Place::Play
        };
        self.rules.tells(id, place)
    }

    /// A play that may be kept: what it sees and says is kept for its
    /// announcer log ([`Announcer::log`]).
    pub fn logged(mut self) -> Announcer<B> {
        self.recorder = Some(kept::Recorder::new());
        self
    }

    /// What `outlook` says before the play, which its moments tell a
    /// pack's `when` (round S7a): the stretch where it is known, the
    /// plays of the chart and the favorite. A play with no outlook (a
    /// replay, autoplay, a stage, a scene: `None`) knows none of them,
    /// and a condition on them is not met.
    pub fn knowing<'a>(mut self, outlook: impl Into<Option<&'a Outlook>>) -> Announcer<B> {
        use ddi_ui::state::history::model::Stretch as Model;
        use ddi_voice_director::when::Stretch;
        let Some(outlook) = outlook.into() else {
            return self;
        };
        self.known = Facts {
            stretch: match outlook.stretch {
                Model::Unknown => None,
                Model::Comfortable => Some(Stretch::Comfortable),
                Model::Fair => Some(Stretch::Fair),
                Model::AStretch => Some(Stretch::Stretch),
                Model::OutOfReach => Some(Stretch::OutOfReach),
            },
            plays: outlook.plays,
            favorite: Some(outlook.favorite),
            ..Facts::default()
        };
        self
    }

    /// What a moment of this frame knows (round S7a): the combo, the
    /// life's band, the evaluation's state where it runs and has one, and
    /// what the outlook said ([`Announcer::knowing`]); `broke`: the combo
    /// broke from this many in the frame.
    fn facts_now(&self, m: &Moment, broke: Option<u32>) -> Facts {
        Facts {
            combo: Some(m.combo),
            broke_at: broke,
            life: Some(ddi_voice_director::when::Life::of(
                f64::from(m.life),
                m.danger,
            )),
            form: self.evaluation.as_ref().and_then(|e| e.watch().form()),
            ..self.known
        }
    }

    /// The hidden evaluation's remarks in place of the life's hot and
    /// good comments (round S4b, O14): a play of one's own under DDI,
    /// read as `decided` (round E5b: the experimental remarks; today's
    /// fixed bands where it says so).
    pub fn with_evaluation_decided(mut self, decided: evaluation::Decided) -> Announcer<B> {
        self.evaluation = Some(evaluation::Evaluating::against(decided.against.clone()));
        self.remarks = decided;
        self
    }

    /// What its remarks would have been read against, for a play with no
    /// evaluation (its record and the debug state say it).
    pub fn with_remarks_decided(mut self, decided: evaluation::Decided) -> Announcer<B> {
        self.remarks = decided;
        self
    }

    /// What the remarks are read against, as decided when the play began.
    pub fn remarks(&self) -> &evaluation::Decided {
        &self.remarks
    }

    /// The chart's trouble spots `trouble` (round S6b, C3), on
    /// `player`'s clock: each one's clean line raised at its end where no
    /// error fell inside it, and spot ahead before it where the voice has
    /// that line. None: none watched.
    pub fn with_spots<'a>(
        mut self,
        trouble: impl Into<Option<&'a ddi_ui::state::history::spots::Trouble>>,
        player: &ddi_engine::player::Player,
    ) -> Announcer<B> {
        if let Some(trouble) = trouble.into() {
            self.spots = Some(spots::Watching::new(trouble, player));
        }
        self
    }

    /// The trouble spots as watched, for a test's look.
    pub fn spots(&self) -> Option<&spots::Watching> {
        self.spots.as_ref()
    }

    /// This frame's judgments (`player`'s, `events`, judged to song second
    /// `t`), for the evaluation and the trouble spots where there are.
    pub fn judged(
        &mut self,
        player: &ddi_engine::player::Player,
        events: &[ddi_engine::judge::JudgeEvent],
        t: f64,
    ) {
        if let Some(e) = self.evaluation.as_mut() {
            e.judged(player, events, t);
        }
        if let Some(s) = self.spots.as_mut() {
            s.judged(events);
        }
        #[cfg(test)]
        if let Some(observe) = self.observe.as_mut() {
            observe(player, events, t);
        }
    }

    /// The comment due in `m`: the life's ([`life_line`]); under the
    /// evaluation (round S4b) its remark where it agrees with itself
    /// (none: it waits), danger and a battery's comment still the life's.
    fn comment_line(&self, m: &Moment) -> Option<Line> {
        match &self.evaluation {
            Some(e) if !m.danger && m.lives.is_none() => e.remark(),
            _ => Some(life_line(m)),
        }
    }

    /// Tests: what it sees and says kept for a log whatever the play
    /// (a stage's, a staged one's: their sizes measured, `heard.rs`).
    #[cfg(test)]
    pub(crate) fn keep_log(&mut self) {
        if self.recorder.is_none() && self.replayed.is_none() {
            self.recorder = Some(kept::Recorder::new());
        }
    }

    /// A kept play's replay with its announcer `log` (plan
    /// `announcer-revamp`, section 2.22): as its voice was made
    /// ([`Made`]), the stored lines said again at their times, or the
    /// stored moments told by the director of the day; a voice made as a
    /// play's says the replay's own as before the log.
    pub fn replaying(mut self, log: AnnouncerLog) -> Announcer<B> {
        let r = kept::Replayed::new(log);
        if r.restarted() {
            self.opening = Line::Restart;
        }
        self.replayed = Some(r);
        self
    }

    /// The play's announcer log so far: what its announcer saw and said,
    /// where it was kept ([`Announcer::logged`]) and its voice was made as
    /// a play's ([`Made::Play`]).
    /// It keeps the takes drawn for every results' line decoded.
    pub fn log(&self) -> Option<AnnouncerLog> {
        let voice = self.voice.as_ref()?.borrow();
        self.recorder
            .as_ref()?
            .log(&self.rules.name, voice.made(), voice.results_takes())
    }

    /// [`Announcer::log`] of a play ending as `r` (its `grades`),
    /// keeping the takes drawn for the results' lines it may say alone
    /// ([`results_may_say`]), as the play is kept.
    pub fn log_ending(&self, r: &Ending, grades: &GradeTable) -> Option<AnnouncerLog> {
        let voice = self.voice.as_ref()?.borrow();
        let may = results_may_say(self.prior, r, grades);
        let mut takes = voice.results_takes();
        takes.retain(|(line, _)| may.contains(line));
        self.recorder
            .as_ref()?
            .log(&self.rules.name, voice.made(), takes)
    }

    /// What its lines come of, in a word, for the records and the
    /// debug state: `logged` (a play that may be kept: its log kept),
    /// `stored` (a replay saying its kept play's lines), `told again` (a
    /// replay's stored moments told by the director of the day), `worked
    /// out` (a replay with a log its voice does not tell, made as a
    /// play's, or before its voice said how it was made), else `live`
    /// (`crate::play::PlaySession::announcer_told` says `worked out` of a
    /// replay without a log too).
    pub fn how_told(&self) -> &'static str {
        match self.replay_mode() {
            Some(ReplayMode::Stored) => "stored",
            Some(ReplayMode::Seeded) => "told again",
            Some(ReplayMode::Waiting | ReplayMode::Fresh) => "worked out",
            None if self.recorder.is_some() => "logged",
            None => "live",
        }
    }

    /// How a replay says a kept play's log, as its voice was made (none:
    /// not a replay with a log that tells it).
    fn replay_mode(&self) -> Option<ReplayMode> {
        self.replayed.as_ref()?;
        let voice = self.voice.as_ref().map(|v| v.borrow());
        Some(match voice.as_ref().and_then(|v| v.made()) {
            None => ReplayMode::Waiting,
            Some(Made::Stored | Made::Mended(_)) => ReplayMode::Stored,
            Some(Made::Seeded) => ReplayMode::Seeded,
            Some(Made::Play { .. }) => ReplayMode::Fresh,
        })
    }

    /// A multiplayer stage's (`crate::battle`): opened by `opening` in
    /// place of ready, its battle's moments told in its place
    /// ([`Place::Stage`]). The battle's voice policy is the status
    /// line's (the session keeps it): since round S2a nothing in it
    /// decides what is said.
    pub fn in_stage(mut self, opening: Battle) -> Announcer<B> {
        self.opening = Line::Battle(opening);
        self.stage = Some(Stage {
            opened: None,
            ending: None,
        });
        self.place = Place::Stage;
        self.director = Director::new(self.rules, Place::Stage);
        self
    }

    /// A stage's opening, once the play has begun: the line it was said
    /// with (`None`: nothing was, or nothing speaks). `None` before.
    pub fn opened_with(&self) -> Option<Option<Line>> {
        if !self.speaking() {
            return Some(None);
        }
        self.stage.as_ref().and_then(|s| s.opened)
    }

    /// A quick restart's play (decision 79): `gameplay restart` opens
    /// it, in place of ready.
    pub fn restarted(mut self) -> Announcer<B> {
        self.opening = Line::Restart;
        self
    }

    /// A staged play's (the announcer studio's scenes): `danced`, a note
    /// came before its start (no ready, no here we go: they open a
    /// play), its combo `combo` at the start. It knows nothing of the
    /// chart ahead ([`Announcer::with_ahead`]): a scene's line comes
    /// where it is staged.
    pub fn staged(mut self, danced: bool, combo: u32) -> Announcer<B> {
        self.opened |= danced;
        self.play.combo = combo;
        self
    }

    /// A play of one's own's: the chart `ahead` of it (round S2d), for
    /// the spacing of its remarks: when they may begin, and the lines
    /// expected ahead (the next milestone the voice has a sound for, if
    /// the combo holds; the play's end line). A staged play's: when its
    /// remarks may begin ([`ahead::Ahead::opening`]). Without one (a
    /// stage, a replay: `None`) it makes no remarks.
    pub fn with_ahead(mut self, ahead: impl Into<Option<ahead::Ahead>>) -> Announcer<B> {
        if let Some(ahead) = ahead.into() {
            self.ahead = Some(ahead);
        }
        self
    }

    /// A play that can come back from a near fail (round S3a, O12): the
    /// comeback worked out from the life each frame by `watch` (the
    /// play's notes from its start), raised as a moment where it is
    /// reached.
    pub fn with_comeback(mut self, watch: ddi_voice_director::Watch) -> Announcer<B> {
        self.comeback = Some(watch).filter(ddi_voice_director::Watch::on);
        self
    }

    /// A scene of the announcer studio's for the line `example`: what is
    /// not that example is said quieter ([`scene::example_volume`]).
    pub fn for_example(mut self, example: Option<Line>) -> Announcer<B> {
        self.example = example;
        self
    }

    /// The end's line was raised (or is kept for a stage's).
    pub fn ended(&self) -> bool {
        self.play.ended
    }

    /// The voice's gain from now on (the music's volume changed during
    /// the play: the voice is its share of it); a line being said keeps
    /// its own.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
    }

    /// The sounds to speak with, decoded as they come.
    pub fn set_voice(&mut self, voice: SharedVoice<B>) {
        self.voice = Some(voice);
    }

    /// Whether it has a voice to speak with.
    pub fn speaking(&self) -> bool {
        self.on && self.voice.is_some()
    }

    /// What is speaking at context time `t` ([`Trace::speaking_at`]).
    pub fn speaking_at(&self, t: f64) -> Option<trace::Speaking> {
        self.trace.speaking_at(t)
    }

    /// Decided in `place` from the start (the director study's
    /// scenarios, compared with its run in `ddi-director-study`'s tests).
    #[doc(hidden)]
    pub fn director_in(self, place: Place) -> Announcer<B> {
        self.deciding_in(place)
    }

    /// The director's `moments` of the voice's instant `t`, raised as
    /// they are (the director study's scenarios, compared with its run).
    #[doc(hidden)]
    pub fn raise<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        t: f64,
        moments: &[Raised],
    ) {
        if self.speaking() {
            self.decide(audio, t, moments);
        }
    }

    /// A stage's battle line known to be due at audio time `at` (a step
    /// decided ahead of its boundary): raised with the next frame, no
    /// play line begun that would still speak then.
    pub fn battle_due(&mut self, at: f64) {
        if self.stage.is_some() {
            self.dues.push(at);
        }
    }

    /// What came of entry `id`: `None` while it waits; else the line it
    /// was said with (`None`: it was not said).
    pub fn told(&self, id: usize) -> Option<Option<Line>> {
        if self.director.is_waiting(id) {
            return None;
        }
        if let Some(e) = self.director.entry(id) {
            return Some(
                e.fate
                    .said()
                    .then(|| e.line.as_deref().and_then(Line::parse))
                    .flatten(),
            );
        }
        let e = self.trace.entries().find(|e| e.id == id);
        Some(
            e.and_then(|e| e.speaking())
                .and_then(|s| Line::parse(&s.line)),
        )
    }

    /// The line entry `id` is said with, or waits to be said with
    /// (`None`: dropped, or no entry).
    pub fn said_or_waiting(&self, id: Option<usize>) -> Option<Line> {
        let id = id?;
        match self.told(id) {
            Some(said) => said,
            None => self
                .director
                .entry(id)
                .and_then(|e| e.line.as_deref())
                .and_then(Line::parse),
        }
    }

    /// The entry of moment `i` among those raised from number `first`.
    fn entry_of(&self, first: usize, i: usize) -> Option<usize> {
        self.director
            .entries_from(first)
            .find(|e| e.moment == Some(i))
            .map(|e| e.id)
    }

    /// The trace's entry `e` of the director's, `kind` the line its
    /// moment asked for.
    fn entry(&self, e: &ddi_voice_director::Entry, kind: String) -> Entry {
        let sound = |n: usize| {
            self.sounds
                .iter()
                .find(|(s, _)| *s == n)
                .map_or(0, |(_, id)| *id)
        };
        let steps = e
            .steps
            .iter()
            .filter_map(|s| {
                Some(match s {
                    DStep::Said {
                        at,
                        take,
                        voiced_end,
                        sound_end,
                        sound: n,
                    } => DStep::Said {
                        at: *at,
                        take: *take,
                        voiced_end: *voiced_end,
                        sound_end: *sound_end,
                        sound: sound(*n) as usize,
                    },
                    // Raised at the voice's time, told at the audio
                    // clock's (as the entry).
                    DStep::Dropped { at, reason } => DStep::Dropped {
                        at: at - LEAD,
                        reason: reason.clone(),
                    },
                    DStep::Raised { .. } => return None,
                    s => s.clone(),
                })
            })
            .collect();
        let at = match self.go_raised {
            Some((id, now)) if id == e.id => now,
            _ => e.at - LEAD,
        };
        Entry {
            id: e.id,
            at,
            kind,
            class: e.class,
            sense: e.sense,
            line: e.line.clone(),
            until: e.until,
            subject: e.subject,
            steps,
            fate: e.fate,
            place: e.place.unwrap_or(self.director.started()),
        }
    }

    /// The director's entries that may have changed since the last time
    /// kept in the trace, those from number `first` raised from
    /// `moments`.
    fn sync(&mut self, first: usize, moments: &[Raised]) {
        let mut kept = Vec::new();
        let again = std::mem::take(&mut self.unsettled);
        let ids = again
            .into_iter()
            .filter(|&id| id < self.synced)
            .chain(self.synced..self.director.next_id());
        for e in ids.filter_map(|id| self.director.entry(id)) {
            // A moment the game dropped itself is not numbered: the one
            // moment given.
            let asked = (e.id >= first)
                .then(|| match e.moment {
                    Some(i) => moments.get(i),
                    // (Not one the director raised itself: the retort.)
                    None if moments.len() == 1 => moments.first().filter(|m| m.kind == e.kind),
                    None => None,
                })
                .flatten()
                .and_then(|m| m.line.clone());
            // The spacing's markers by their kind (the line expected is
            // not asked for).
            let kind = if moments::is_marker(&e.kind) {
                e.kind.clone()
            } else {
                asked
                    .or_else(|| self.trace.kind_of(e.id))
                    .or_else(|| e.line.clone())
                    .unwrap_or_else(|| e.kind.clone())
            };
            kept.push(self.entry(e, kind));
        }
        #[cfg(test)]
        {
            self.converted += kept.len();
        }
        for e in kept {
            self.trace.keep(e);
        }
        self.synced = self.director.next_id();
        self.unsettled = self.director.unsettled();
    }
}

impl<B> Announcer<B> {
    /// How long `line`'s next sound is said, if decoded: until its voice
    /// ends ([`voiced_length`]), its tail going on under what follows.
    fn length<A: AudioBackend<Buffer = B>>(&self, audio: &A, line: Line) -> Option<f64> {
        let voice = self.voice.as_ref()?.borrow();
        voice
            .peek_tailed(line)
            .map(|(_, sound, tail)| voiced_length(audio.duration(sound), tail))
    }

    /// Runs the director on to the voice's time `t` and decides the
    /// moments of `t` (the battle lines due raised first): what it says
    /// started on `audio`'s voice bus, what it cuts faded out
    /// ([`AudioBackend::stop`]), its trace kept. The number of the first
    /// of the moments' entries.
    fn decide<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        t: f64,
        moments: &[Raised],
    ) -> usize {
        let aimed = self.aimed.take();
        // A frame that raises nothing while nothing comes due: no work.
        if moments.is_empty() && self.dues.is_empty() && !self.director.changes_by(t) {
            return self.director.next_id();
        }
        let Some(voice) = self.voice.clone() else {
            return self.director.next_id();
        };
        let dues_first = self.director.next_id();
        let mut changed = false;
        let first;
        {
            let mut v = voice.borrow_mut();
            let audio = &*audio;
            let duration = |b: &B| audio.duration(b);
            let mut lines = VoiceLines::of(&mut v, &duration, &mut self.taken);
            if !self.dues.is_empty() {
                let dues: Vec<Raised> = self
                    .dues
                    .drain(..)
                    .map(|d| moments::step_due(t, d))
                    .collect();
                self.director.frame(t, &dues, &mut lines);
                changed = true;
            }
            changed |= self.director.advance(t, &mut lines);
            first = self.director.next_id();
            if !moments.is_empty() {
                self.director.frame(t, moments, &mut lines);
                changed = true;
            }
        }
        // Spot ahead's aim noted on its entry (round S9B).
        if let Some((i, aimed)) = aimed {
            let id = self
                .director
                .entries_from(first)
                .find(|e| e.moment == Some(i))
                .map(|e| e.id);
            if let Some(id) = id {
                self.director
                    .aimed(id, aimed.end, aimed.before, aimed.beats);
            }
        }
        if let Some(r) = self.recorder.as_mut()
            && !moments.is_empty()
        {
            for e in self.director.entries_from(first) {
                if let Some(m) = e.moment.and_then(|i| moments.get(i)) {
                    r.moment(e.id, m, &self.timing);
                } else if e.moment.is_none() && kept::by_director(&e.kind) {
                    // The retort, raised by the director: kept as a
                    // moment, so that its line is kept and a stored
                    // replay says it (round S3b).
                    r.moment(e.id, &kept::of_entry(e), &self.timing);
                }
            }
        }
        if changed {
            self.carry_out(audio, &voice);
            if dues_first < first {
                self.sync(first, &[]);
            }
            self.sync(first, moments);
            self.director.trim(TRACE_ENTRIES);
            for (from, line) in self.remarks_from.iter_mut().zip(COMMENTS) {
                *from = self.director.remarks_from(moments::kind(line));
            }
        }
        first
    }

    /// The gain `line` is said at: the voice's, a studio scene's line
    /// not its example quieter.
    fn volume_of(&self, line: Line) -> f32 {
        match self.example {
            Some(example) => scene::example_volume(example, line, self.volume),
            None => self.volume,
        }
    }

    /// The director's commands carried out: a start, the take the voice
    /// chose played at its time; a cut, its sound faded out.
    fn carry_out<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, voice: &SharedVoice<B>) {
        self.carry_out_claiming(audio, voice, None);
    }

    /// [`Announcer::carry_out`], where a stored replay's line the director
    /// is starting has its sound on the audio clock already (round EA,
    /// A1): `claimed`, its entry and the sound ([`Stored::Started`]).
    fn carry_out_claiming<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        voice: &SharedVoice<B>,
        mut claimed: Option<(usize, SoundId)>,
    ) {
        let commands: Vec<Command> = self.director.commands().collect();
        for c in commands {
            match c {
                Command::Start {
                    sound,
                    at,
                    entry,
                    voiced_end,
                    ..
                } => {
                    if self.taken.is_empty() {
                        continue;
                    }
                    let (line, slot) = self.taken.remove(0);
                    let v = voice.borrow();
                    let Some(d) = v.lines.get(&line).and_then(|s| s.get(slot)) else {
                        continue;
                    };
                    v.started(line, slot);
                    if let Some(r) = self.recorder.as_mut() {
                        r.start(
                            entry,
                            sound,
                            &line.folder(),
                            d.take.as_ref(),
                            (at, voiced_end),
                            &self.timing,
                        );
                    }
                    // On the audio clock already (a stored replay's,
                    // round EA, A1): that sound; else started now. Not
                    // played (the web's node refused): its entry says it
                    // was, on sound 0.
                    let id = match claimed.take_if(|(e, _)| *e == entry) {
                        Some((_, id)) => Ok(id),
                        None => audio.play_voice(&d.buffer, at, self.volume_of(line)),
                    };
                    if let Ok(id) = id {
                        if self.sounds.len() == SOUNDS {
                            self.sounds.pop_front();
                        }
                        self.sounds.push_back((sound, id));
                    }
                }
                Command::Fade {
                    sound, seconds, at, ..
                } => {
                    if let Some(&(_, id)) = self.sounds.iter().find(|(s, _)| *s == sound) {
                        audio.stop(id, seconds);
                    }
                    if let Some(r) = self.recorder.as_mut() {
                        r.cut(sound, at, seconds, &self.timing);
                    }
                }
            }
        }
    }

    /// The play quit, left or quit past its last note at `now` (audio
    /// clock), before its sound is stopped: the director's `stop` (plan
    /// `announcer-revamp`, section 2.21, the study's `end-quit`): the line
    /// speaking faded, every line waiting dropped, so that the play's end
    /// starts none of them over the quit's results and its log keeps none
    /// that was not heard.
    pub fn stop<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, now: f64) {
        if !self.speaking() {
            return;
        }
        self.take_back_ahead(audio);
        let t = now + LEAD;
        self.leave_late(t);
        let stop = Raised {
            place: None,
            ..moments::landing("stop", t, Place::Play)
        };
        self.decide(audio, t, &[stop]);
    }

    /// No frame will run it on (the play's end, the results' lines told):
    /// the lines waiting started as the voice comes free, for the times
    /// ahead, or dropped as their windows pass ([`Director::flush`]).
    pub fn flush<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A) {
        self.take_back_ahead(audio);
        if let Some(t) = self.replayed.as_ref().map(|r| r.frame) {
            self.leave_late(t);
        }
        let Some(voice) = self.voice.clone() else {
            return;
        };
        let changed = {
            let mut v = voice.borrow_mut();
            let audio = &*audio;
            let duration = |b: &B| audio.duration(b);
            let mut lines = VoiceLines::of(&mut v, &duration, &mut self.taken);
            self.director.flush(&mut lines)
        };
        if changed {
            self.carry_out(audio, &voice);
            let first = self.director.next_id();
            self.sync(first, &[]);
            self.director.trim(TRACE_ENTRIES);
        }
    }

    /// The first of `lines` said from `at` (tests: a moment of its own,
    /// the line's chain after it): whether it was said or waits.
    #[cfg(test)]
    pub(crate) fn say<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        lines: &[Line],
        at: f64,
        _now: f64,
    ) -> bool {
        let id = self.decide_one(audio, at, moments::of(lines[0], at));
        self.said_or_waiting(id).is_some()
    }

    /// One moment decided at `t`: its entry.
    fn decide_one<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        t: f64,
        moment: Raised,
    ) -> Option<usize> {
        let first = self.decide(audio, t, std::slice::from_ref(&moment));
        self.entry_of(first, 0)
    }

    /// A moment the announcer itself does not say at `t` (no room before
    /// the first note, the outcome told by the results), for `reason`.
    fn drop_moment<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        moment: Raised,
        reason: ddi_voice_director::Reason,
    ) {
        let t = moment.at;
        self.decide(audio, t, &[]);
        let id = self.director.dropped(t, &moment, reason);
        if let Some(r) = self.recorder.as_mut() {
            r.moment(id, &moment, &self.timing);
        }
        self.sync(id, std::slice::from_ref(&moment));
    }

    /// `gameplay ready` (or `restart`, a stage's opening) as the play
    /// begins and `here we go` ending [`GO_BEFORE`] before the first
    /// note, where the lead-in has room: for both, else for here we go
    /// alone, else for neither (ready alone where the announcer has no
    /// here we go). Placed as today (plan section 2.3: the opening lines
    /// stand outside the classes, placed by the play's start, never
    /// cut); here we go raised as its time comes.
    fn open<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, now: f64) {
        self.opened = true;
        let mut said = None;
        if let Some(first) = self.first_note {
            let start = now + LEAD;
            let by = self.timing.at(first) - GO_BEFORE;
            let ready = self.opening;
            let ready_length = self.length(audio, ready);
            let go = Line::HereWeGo;
            // Ready not said for want of room (`by`: where it would have
            // to end); without its sound it was not tried (no entry).
            let unready = |a: &mut Self, audio: &mut A, by: f64| {
                if ready_length.is_some() {
                    a.drop_moment(
                        audio,
                        moments::of(ready, start),
                        Reason::NoRoom { start, by },
                    );
                }
            };
            match (ready_length, self.length(audio, go)) {
                (Some(r), Some(g)) if start + r <= by - g => {
                    said = self.say_opening(audio, ready, start);
                    self.say_go(audio, by - g, now);
                }
                (_, Some(g)) if by - g >= start => {
                    unready(self, audio, by - g);
                    self.say_go(audio, by - g, now);
                }
                // No room for here we go: nothing.
                (_, Some(g)) => {
                    unready(self, audio, by - g);
                    self.drop_moment(audio, moments::of(go, start), Reason::NoRoom { start, by });
                }
                (Some(r), None) if start + r <= by => {
                    said = self.say_opening(audio, ready, start);
                    // Here we go may be decoded yet, and fit after it.
                    self.go_after = Some(start + r);
                }
                (Some(_), None) => {
                    unready(self, audio, by);
                    self.go_after = Some(start);
                }
                (None, None) => {
                    // Ready due and not there (traced); here we go may
                    // come.
                    self.say_opening(audio, ready, start);
                    self.go_after = Some(start);
                }
            }
        }
        if let (Some(stage), Line::Battle(_)) = (self.stage.as_mut(), self.opening) {
            stage.opened = Some(said);
        }
    }

    /// Here we go, decided now for its start `at` ahead (nothing else is
    /// raised before the first note but a stage's battle moments, which
    /// wait behind it as behind any opening line).
    fn say_go<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, at: f64, now: f64) {
        let first = self.director.next_id();
        self.go_raised = Some((first, now));
        self.decide(audio, at, &[moments::of(Line::HereWeGo, at)]);
    }

    /// The opening's `line` at `start`: the line it was said with.
    fn say_opening<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        line: Line,
        start: f64,
    ) -> Option<Line> {
        let id = self.decide_one(audio, start, moments::of(line, start))?;
        self.told(id).flatten()
    }

    /// Here we go, decoded since the first frame: placed where it still
    /// fits after ready.
    fn place_go<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, now: f64) {
        let (Some(after), Some(first)) = (self.go_after, self.first_note) else {
            return;
        };
        let by = self.timing.at(first) - GO_BEFORE;
        let go = Line::HereWeGo;
        match self.length(audio, go) {
            Some(g) => {
                let at = by - g;
                let start = after.max(now + LEAD);
                if at >= start {
                    self.say_go(audio, at, now);
                } else {
                    self.drop_moment(
                        audio,
                        moments::of(go, now + LEAD),
                        Reason::NoRoom { start, by },
                    );
                }
                self.go_after = None;
            }
            // Never decoded in time: not tried (no entry).
            None if now + LEAD >= by => self.go_after = None,
            None => {}
        }
    }

    /// One frame of the play: its moments ([`moments::Play`]: a life
    /// lost, a milestone or a combo broken, a comment, the play's end)
    /// raised for the voice's time now, the director deciding them and
    /// running on (a line waiting starting, its window passing, a cut).
    /// A stage leaves a play's lives and comments out (its battle's
    /// moments speak instead, [`Announcer::tell`]) and keeps the play's
    /// end until the frame's battle moments are told
    /// ([`Announcer::stage_play_end`]).
    pub fn tick<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, m: &Moment) {
        if !self.speaking() {
            return;
        }
        let t = m.now + LEAD;
        // A replay saying a kept play's log: as its voice was made (none
        // said yet: nothing until it is).
        let replay = self.replay_mode().filter(|m| *m != ReplayMode::Fresh);
        if let Some(mode @ (ReplayMode::Stored | ReplayMode::Seeded)) = replay {
            if let Some(r) = self.replayed.as_mut() {
                // Which stored takes were replaced (round FD), as each is
                // found (round EA, A2).
                if let Some(v) = self.voice.as_ref().map(|v| v.borrow())
                    && let Some(Made::Mended(mended)) = v.made()
                    && mended.replaced.len() != self.trace.replaced.len()
                {
                    self.trace.replaced = mended
                        .replaced
                        .iter()
                        .map(|(l, t)| (l.folder(), t.path.clone()))
                        .collect();
                }
                r.begin(m.now, &self.timing);
            }
            // The stored lines open it as they opened the play.
            self.opened |= mode == ReplayMode::Stored;
        }
        // Not known yet: nothing opens it before it is.
        let waits = replay == Some(ReplayMode::Waiting);
        if !self.opened && !waits {
            self.open(audio, m.now);
        }
        if !waits {
            self.place_go(audio, m.now);
        }
        let in_stage = self.stage.is_some();
        let dancing = !self.play.ended
            && (in_stage || !m.outro)
            && self.first_note.is_some_and(|f| m.song_time >= f);
        let old_combo = self.play.combo;
        // A play's routine moments raised only where its place tells them
        // (none in a battle stage: round EA, B1, `Tag::Routine`).
        let lives_told = self.tells(moments::kind(Line::LifeLost));
        let voice = &self.voice;
        let f = self.play.frame(
            m.combo,
            m.lives,
            dancing,
            m.ended,
            m.failed,
            m.full_combo,
            lives_told,
            |old, new| combo_due(voice.as_ref(), old, new),
        );
        match replay {
            Some(ReplayMode::Stored) => return self.replay_stored(audio, t),
            Some(ReplayMode::Seeded) => return self.replay_moments(audio, t),
            Some(_) => return,
            None => {}
        }
        // The comeback (round S3a): the life as judged by this frame; one
        // reached by it raised now (two in a frame, as one).
        let comeback = self
            .comeback
            .as_mut()
            .is_some_and(|w| !w.life(m.song_time, f64::from(m.life)).is_empty());
        // The trouble spots (round S6b): one gone through clean, one ahead;
        // at the latest at the play's end past its last note (review 5:
        // a spot holding the chart's last step), never after a fail. Spot
        // ahead raised where the take it would be said with, started now,
        // would end its voice by its aim (round S9B; none where the voice
        // has no take of it for the moment now).
        let spots_told = self.tells(moments::kind(Line::SpotAhead));
        let facts = self
            .spots
            .as_ref()
            .filter(|_| dancing && spots_told)
            .map(|_| self.facts_now(m, None));
        let (voice, timing) = (&self.voice, self.timing);
        // The take's length is the same for every spot ahead this frame:
        // asked once, where a spot is ahead.
        let voiced = std::cell::OnceCell::new();
        let spot = match self.spots.as_mut() {
            Some(s) if dancing && spots_told => s.due(m.song_time, |aim| {
                let voiced = *voiced.get_or_init(|| {
                    facts.as_ref().and_then(|f| {
                        voice.as_ref().and_then(|v| {
                            v.borrow()
                                .next_voiced(Line::SpotAhead, f, |b| audio.duration(b))
                        })
                    })
                });
                voiced.is_some_and(|voiced| t + voiced >= aim.end_on(&timing))
            }),
            Some(s) if spots_told && !m.failed && (m.outro || m.ended) => s.ended(),
            _ => spots::Due::default(),
        };
        // A mistake judged by this frame (round S3b): numbered, the
        // subject of its moments (combo stopped, else its marker), so that
        // the director tells it once, by the retort where that is due.
        let mistake = (dancing && m.mistake).then(|| {
            self.mistakes += 1;
            self.mistakes
        });
        // A frame that raises nothing while nothing comes due: no work
        // (the comment's cheap checks first, [`Announcer::comment`]: the
        // spacing's earliest for the comment of the life now, or a comment
        // held back whose state changed).
        let may_comment = dancing
            && !m.ended
            && self.ahead.is_some()
            && match (
                self.director.held(),
                self.comment_line(m)
                    .filter(|&l| self.tells(moments::kind(l))),
            ) {
                // None due: the evaluation's remark waits (round S4b), or
                // none is told here (a battle stage's, round EA, B1).
                (_, None) => false,
                (Some((_, kind)), Some(now)) => {
                    let now = moments::kind(now);
                    kind != now && !(m.lives.is_some() && kind == moments::kind(Line::CommentOni))
                }
                (None, Some(now)) => {
                    let mut from = self.remarks_from[comment_index(now)];
                    if m.lives.is_some() {
                        from = from.min(self.remarks_from[comment_index(Line::CommentOni)]);
                    }
                    t >= from && t >= self.comment_retry
                }
            };
        // The spacing's markers (round S2d): at the first frame; as a
        // milestone is reached, the combo breaks, or the milestone
        // expected passed without coming. Where the place tells them
        // (every marker a routine kind, asked by the first one raised).
        let late = self.rules.spacing.late;
        let marks = self.tells("remarks_open")
            && !self.play.ended
            && self.ahead.is_some()
            && (!self.marked
                || f.combo.is_some_and(|l| l != Line::ComboStopped)
                || m.combo < old_combo
                || self.expected.is_some_and(|(at, _)| t > at + late)
                || self.spot_expected.is_some_and(|at| t > at + late)
                || self
                    .evaluation
                    .as_ref()
                    .is_some_and(|e| e.unsettled() != e.told_unsettled));
        if f.life.is_none()
            && f.combo.is_none()
            && f.ended.is_none()
            && !comeback
            && !spot.any()
            && mistake.is_none()
            && !may_comment
            && !marks
            && self.dues.is_empty()
            && !self.director.changes_by(t)
        {
            return;
        }
        let mut batch = std::mem::take(&mut self.batch);
        batch.clear();
        // What each moment knows, for a pack's `when` (round S7a): the
        // frame's facts; a milestone, said or expected, its count; a
        // combo broken (and a mistake's marker, which the retort
        // answers) the combo it broke at.
        let now = self.facts_now(m, None);
        let broke = (m.combo < old_combo).then_some(old_combo);
        let broken = Facts {
            combo: broke.or(now.combo),
            broke_at: broke,
            ..now
        };
        let of = |l: Line| Raised {
            facts: match l {
                Line::Combo(n) => Facts {
                    combo: Some(n),
                    ..now
                },
                Line::ComboStopped => broken,
                _ => now,
            },
            ..moments::of(l, t)
        };
        if marks {
            self.markers(audio, &mut batch, t, m, now);
        }
        // What the level leaves out is never raised (plan section 2.24):
        // a mistake whose combo line is left out keeps its marker.
        let rules = self.rules;
        let says = |l: &Line| raised(rules, *l);
        batch.extend(f.life.filter(says).map(of));
        match (mistake, f.combo.filter(says)) {
            (Some(n), Some(Line::ComboStopped)) => batch.push(Raised {
                subject: Some(n),
                ..of(Line::ComboStopped)
            }),
            (Some(n), line) => {
                batch.extend(line.map(of));
                batch.push(Raised {
                    facts: broken,
                    ..moments::mistake_of(None, t, n)
                });
            }
            (None, line) => batch.extend(line.map(of)),
        }
        if comeback && says(&Line::Comeback) {
            batch.push(of(Line::Comeback));
        }
        if let Some(line) = spot.clean.filter(says) {
            batch.push(of(line));
        }
        // Spot ahead only where the voice has it (O7: silent where a pack
        // has no line; our own's since round R5D without a switch): its
        // voice aimed to end by its aim (round S9B), and to end before the
        // spot's first note at the latest, where it waits behind another.
        if let Some(aim) = spot.ahead
            && says(&Line::SpotAhead)
            && self
                .voice
                .as_ref()
                .is_some_and(|v| v.borrow().find(Line::SpotAhead).is_some())
        {
            let by = self.timing.at(aim.first_note);
            self.aimed = Some((batch.len(), aim.heard(&self.timing)));
            batch.push(Raised {
                until: Some(by),
                ..of(Line::SpotAhead)
            });
            // No remark from the warning to the spot's end (round FD,
            // proposed).
            batch.push(moments::marker(
                "remarks_quiet",
                t,
                Some(self.timing.at(aim.end)),
                None,
                None,
            ));
        }
        let comment = if may_comment {
            self.comment(audio, &mut batch, t, m, now)
        } else {
            None
        };
        if let Some((failed, full)) = f.ended {
            match self.stage.as_mut() {
                Some(stage) => stage.ending = Some((failed, full, m.lamp)),
                None => batch.extend(
                    moments::end_lines_of(failed, full, m.lamp)
                        .into_iter()
                        .filter(says)
                        .map(of),
                ),
            }
        }
        let first = self.decide(audio, t, &batch);
        if let Some((i, tried)) = comment {
            self.comment = self.entry_of(first, i);
            // Not said for want of a sound, or said already in its stretch
            // (round S9): not raised again until what was tried changes.
            let missing = self
                .comment
                .and_then(|id| self.director.entry(id))
                .is_some_and(|e| {
                    e.unsounded()
                        || e.steps.iter().any(|s| {
                            matches!(
                                s,
                                DStep::Dropped {
                                    reason: Reason::SaidThisStretch { .. },
                                    ..
                                }
                            )
                        })
                });
            self.unsaid = missing.then_some(tried);
        }
        self.batch = batch;
    }

    /// A replay's stored lines due by the voice's time `t` said again as
    /// the kept play said them ([`Made::Stored`]): each started at its
    /// time with its take, cut where it was cut; a take not decoded by
    /// then waits for it a little ([`Announcer::said_late`]). Time run on
    /// to `t` (the results' lines after them decided as after any line).
    fn replay_stored<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, t: f64) {
        let (Some(mut r), Some(voice)) = (self.replayed.take(), self.voice.clone()) else {
            return;
        };
        r.frame = t;
        // The viewer's volume moved reaches what is on the clock and not
        // started yet before this frame claims any of it (review 6, L1).
        if r.ahead_volume != Some(self.volume) {
            r.ahead_volume = Some(self.volume);
            let now = t - LEAD;
            for a in r.ahead.iter().filter(|a| a.at > now) {
                audio.set_volume(a.sound, self.volume, 0.0);
            }
        }
        self.said_late(audio, &mut r, &voice, t, None);
        while let Some(&(at, ref step)) = r.steps.get(r.next_step) {
            let (at, step) = (self.timing.at(at), step.clone());
            if at > t {
                break;
            }
            r.next_step += 1;
            // Never out of order: a line still waiting for its take is
            // left out before the next step.
            self.said_late(audio, &mut r, &voice, t, Some(at));
            let first = self.director.next_id();
            let mut claimed = None;
            match step {
                kept::Step::Cut(i) => {
                    let speaking = self.director.speaking().map(|s| s.entry);
                    let Some(cut) = r.log.lines[i].cut else {
                        continue;
                    };
                    if speaking.is_none() || speaking != r.entries[i] {
                        continue;
                    }
                    self.run_to(audio, &voice, at);
                    self.director.replayed_cut(at, cut.fade);
                }
                kept::Step::Start(i) => {
                    self.run_to(audio, &voice, at);
                    // Its sound put on the audio clock ahead (round EA,
                    // A1): the director's start takes it where it is the
                    // take found now; else it is taken back.
                    #[cfg(test)]
                    {
                        r.work += r.ahead.len();
                    }
                    let ahead = r.ahead.iter().position(|a| a.line == i);
                    let ahead = ahead.map(|k| r.ahead.remove(k));
                    match self.say_stored(audio, &mut r, &voice, i, at, ahead) {
                        Stored::Started(c) => claimed = c,
                        Stored::Gone => self.drop_stored(&r, i, at, at, no_line),
                        // Not decoded yet: it waits (round EA, A2), where
                        // the frame is not later than it may wait.
                        Stored::NotDecoded if t <= at + LATE_AT_MOST => r.late = Some((i, at)),
                        Stored::NotDecoded => self.drop_stored(&r, i, at, at, not_decoded),
                    }
                }
            }
            self.settle(audio, &voice, first, claimed);
        }
        self.start_ahead(audio, &mut r, &voice, t);
        self.replayed = Some(r);
        self.decide(audio, t, &[]);
    }

    /// TESTS: what a stored replay's lines ahead cost so far
    /// ([`kept::Replayed::work`]).
    #[cfg(test)]
    pub(crate) fn replay_work(&self) -> usize {
        self.replayed.as_ref().map_or(0, |r| r.work)
    }

    /// Stored line `i`'s moment raised again at `at` (the audio clock).
    fn stored_moment(&self, r: &kept::Replayed, i: usize, at: f64) -> Raised {
        let l = &r.log.lines[i];
        kept::raised(&r.log.moments[l.moment as usize], at, &self.timing)
    }

    /// Stored line `i`, due at `at` (the audio clock), left out at `when`
    /// for the reason `reason` makes of the folder tried.
    fn drop_stored(
        &mut self,
        r: &kept::Replayed,
        i: usize,
        at: f64,
        when: f64,
        reason: fn(Vec<String>) -> Reason,
    ) {
        let tried = vec![r.log.lines[i].line.clone()];
        let moment = self.stored_moment(r, i, at);
        self.director.dropped(when, &moment, reason(tried));
    }

    /// A stored replay's step settled: what the director said carried out
    /// (`claimed` the sound on the clock for the line it starts, if any),
    /// its entries from `first` converted for the trace, the trace kept
    /// short.
    fn settle<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        voice: &SharedVoice<B>,
        first: usize,
        claimed: Option<(usize, SoundId)>,
    ) {
        self.carry_out_claiming(audio, voice, claimed);
        self.sync(first, &[]);
        self.director.trim(TRACE_ENTRIES);
    }

    /// Stored line `i` said at `at` (the audio clock), the director run on
    /// to `at` already, as the kept play said it: with its take, or the
    /// take that replaces it (round FD, item 6), a replaced take still
    /// speaking past `at` cut first as the rules cut; the sound put on the
    /// clock for it `ahead` taken as its sound where it is that take, else
    /// taken back.
    fn say_stored<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        r: &mut kept::Replayed,
        voice: &SharedVoice<B>,
        i: usize,
        at: f64,
        ahead: Option<kept::Ahead>,
    ) -> Stored {
        let moment = self.stored_moment(r, i, at);
        // A take replaced (round FD, item 6) still speaking where the log
        // starts the next line (its take longer than the play's): cut
        // there as the rules cut, the next line at its time.
        if let Some(by) = r.replacing.take()
            && self
                .director
                .speaking()
                .is_some_and(|s| s.entry == by && s.voiced_end > at)
        {
            self.director.replayed_cut(at, self.rules.cut.fade);
        }
        let mut v = voice.borrow_mut();
        let found = r.sound_of(&v, i);
        let l = &r.log.lines[i];
        let (line, slot, replaced) = match found {
            Some((line, Replacement::AsItWas(slot))) => (line, slot, false),
            Some((line, Replacement::Instead(slot))) => (line, slot, true),
            Some(_) | None => {
                if let Some(a) = ahead {
                    audio.stop(a.sound, 0.0);
                }
                return found.map_or(Stored::NotDecoded, |_| Stored::Gone);
            }
        };
        let d = &v.lines[&line][slot];
        // The take's sense as the play's pack gave it (the takes as they
        // were: the same pack; review 5, S2), and the file said last its
        // (L3).
        let take = v.info(line, d, audio.duration(&d.buffer));
        let (file, id) = (d.file, d.take.clone());
        v.last = file;
        self.taken.push((line, slot));
        let a = &*audio;
        let duration = |b: &B| a.duration(b);
        let mut taken = Vec::new();
        let lines = VoiceLines::of(&mut v, &duration, &mut taken);
        let entry = self.director.replayed(at, &moment, &l.line, take, &lines);
        drop(v);
        r.entries[i] = Some(entry);
        if replaced {
            r.replacing = Some(entry);
            // Nothing on the clock past a replaced take (review 6, L3):
            // put there before its take was found replaced, the next line
            // is started by its frame, which cuts the replacement first.
            for a in r.ahead.extract_if(.., |a| a.line > i) {
                audio.stop(a.sound, 0.0);
            }
            r.looked = r.next_step;
        }
        match ahead {
            Some(a) if a.take == id => Stored::Started(Some((entry, a.sound))),
            Some(a) => {
                audio.stop(a.sound, 0.0);
                Stored::Started(None)
            }
            None => Stored::Started(None),
        }
    }

    /// The stored line waiting for its take (round EA, A2, proposed) at
    /// the voice's time `t`: said now where its take is ready, it is at
    /// most [`LATE_AT_MOST`] late and it would end before the log's next
    /// step (a line started or cut); left out where it no longer can be (the trace
    /// saying it was not decoded in time, or that its line has no take
    /// any more), at the latest as the next stored step comes due (`next`:
    /// that step's time, now).
    fn said_late<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        r: &mut kept::Replayed,
        voice: &SharedVoice<B>,
        t: f64,
        next: Option<f64>,
    ) {
        let Some((i, at)) = r.late else {
            return;
        };
        let first = self.director.next_id();
        let ready = {
            let v = voice.borrow();
            r.sound_of(&v, i).map(|found| match found {
                (line, Replacement::AsItWas(slot) | Replacement::Instead(slot)) => {
                    let d = &v.lines[&line][slot];
                    Some(voiced_length(audio.duration(&d.buffer), d.tail))
                }
                _ => None,
            })
        };
        // The log's next step (a line started, or cut).
        let following =
            (r.steps.get(r.next_step)).map_or(f64::INFINITY, |&(s, _)| self.timing.at(s));
        let mut claimed = None;
        let reason = match (next, ready) {
            (None, Some(Some(voiced))) if t <= at + LATE_AT_MOST && t + voiced <= following => {
                r.late = None;
                self.run_to(audio, voice, t);
                if let Stored::Started(c) = self.say_stored(audio, r, voice, i, t, None) {
                    claimed = c;
                }
                None
            }
            (None, None) if t <= at + LATE_AT_MOST => return,
            (_, Some(None)) => Some(no_line as fn(Vec<String>) -> Reason),
            _ => Some(not_decoded as fn(Vec<String>) -> Reason),
        };
        if let Some(reason) = reason {
            r.late = None;
            let when = next.unwrap_or(t).min(at + LATE_AT_MOST).max(at);
            self.drop_stored(r, i, at, when, reason);
        }
        self.settle(audio, voice, first, claimed);
    }

    /// The stored line waiting for its take left out where the replay
    /// stops being its log at the voice's time `t` (a quit, the end;
    /// review 6, L2): no frame will say it late, so the trace says it was
    /// not decoded in time, as [`Announcer::said_late`] does past its
    /// wait.
    fn leave_late(&mut self, t: f64) {
        let Some(mut r) = self.replayed.take() else {
            return;
        };
        if let Some((i, at)) = r.late.take() {
            let first = self.director.next_id();
            let when = t.min(at + LATE_AT_MOST).max(at);
            self.drop_stored(&r, i, at, when, not_decoded);
            self.sync(first, &[]);
            self.director.trim(TRACE_ENTRIES);
        }
        self.replayed = Some(r);
    }

    /// A stored replay's lines due within [`REPLAY_AHEAD`] of the voice's
    /// time `t` put on the audio clock at their times, each with the take
    /// the frame that reaches it would find (round EA, A1, proposed): the
    /// director is told of none of them before that frame, which takes
    /// its sound ([`Announcer::carry_out`]). None past a stored cut or a
    /// replaced take, whose cut at the next line's start is the frame's:
    /// a cut is carried out as before, in the frame that reaches it. Those
    /// on the clock and not started yet follow the voice's gain
    /// ([`Announcer::replay_stored`]).
    fn start_ahead<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        r: &mut kept::Replayed,
        voice: &SharedVoice<B>,
        t: f64,
    ) {
        if r.replacing.is_some() {
            return;
        }
        let v = voice.borrow();
        // From the first step not on the clock for good (review 6, M1),
        // never more than [`AHEAD_AT_MOST`] looked at or on the clock:
        // a frame's work is bounded whatever the log holds.
        let mut k = r.looked.max(r.next_step);
        r.looked = k;
        let mut settled = true;
        let mut looks = 0;
        while let Some((at, step)) = r.steps.get(k).cloned() {
            let at = self.timing.at(at);
            if at > t + REPLAY_AHEAD || looks == AHEAD_AT_MOST || r.ahead.len() == AHEAD_AT_MOST {
                break;
            }
            let kept::Step::Start(i) = step else {
                break;
            };
            looks += 1;
            #[cfg(test)]
            {
                r.work += 1 + r.ahead.len();
            }
            // One on the clock already with a take replaced: none past
            // it (L3).
            let on = r.ahead.iter().find(|a| a.line == i);
            let mut done = on.is_some();
            let mut replaced = on.is_some_and(|a| a.take.as_ref() != Some(&r.log.lines[i].take));
            if !done {
                match r.sound_of(&v, i) {
                    Some((
                        line,
                        found @ (Replacement::AsItWas(slot) | Replacement::Instead(slot)),
                    )) => {
                        let d = &v.lines[&line][slot];
                        if let Ok(sound) = audio.play_voice(&d.buffer, at, self.volume_of(line)) {
                            r.ahead.push(kept::Ahead {
                                line: i,
                                take: d.take.clone(),
                                sound,
                                at,
                            });
                            done = true;
                        }
                        replaced = matches!(found, Replacement::Instead(_));
                    }
                    // Its line has no take any more: never on the clock.
                    Some(_) => done = true,
                    // Not decoded yet (or no line): looked at again.
                    None => {}
                }
            }
            if settled && done {
                r.looked = k + 1;
            } else {
                settled = false;
            }
            k += 1;
            if replaced {
                break;
            }
        }
    }

    /// What a stored replay put on the audio clock ahead and no frame
    /// started taken back (round EA, A1): the replay stopped or ended
    /// before their times.
    fn take_back_ahead<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A) {
        if let Some(r) = self.replayed.as_mut() {
            for a in r.ahead.drain(..) {
                audio.stop(a.sound, 0.0);
            }
            r.looked = r.next_step;
        }
    }

    /// The director run on to `at` (a line waiting started, a window
    /// passing) and what it said carried out.
    fn run_to<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        voice: &SharedVoice<B>,
        at: f64,
    ) {
        if !self.director.changes_by(at) {
            return;
        }
        let first = self.director.next_id();
        {
            let mut v = voice.borrow_mut();
            let a = &*audio;
            let duration = |b: &B| a.duration(b);
            let mut lines = VoiceLines::of(&mut v, &duration, &mut self.taken);
            self.director.advance(at, &mut lines);
        }
        self.carry_out(audio, voice);
        self.sync(first, &[]);
    }

    /// A replay's stored moments due by the voice's time `t` told by the
    /// director of the day ([`Made::Seeded`]): each instant's together, as
    /// the play raised them, at its time on this play's clock; the
    /// opening placed by the replay's own start (its lengths this
    /// announcer's).
    fn replay_moments<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, t: f64) {
        let Some(mut r) = self.replayed.take() else {
            return;
        };
        let mut batch = std::mem::take(&mut self.batch);
        while let Some(m) = r.log.moments.get(r.next_moment) {
            let song = m.at;
            let at = self.timing.at(song);
            if at > t {
                break;
            }
            batch.clear();
            while let Some(m) = r.log.moments.get(r.next_moment).filter(|m| m.at == song) {
                r.next_moment += 1;
                // The retort is the director's own, raised again by the
                // stored mistakes where the day's director has it due.
                if !kept::opening(&m.kind) && !kept::by_director(&m.kind) {
                    batch.push(kept::raised(m, at, &self.timing));
                }
            }
            if !batch.is_empty() {
                self.decide(audio, at, &batch);
            }
        }
        self.batch = batch;
        self.replayed = Some(r);
        self.decide(audio, t, &[]);
    }

    /// The spacing's markers due at the voice's time `t` (round S2d),
    /// pushed onto `batch`: at the first frame, when the remarks may
    /// begin (never, in a chart too short for it: after its end) and when
    /// the play's end line is due; the next milestone the voice has a
    /// sound for, when it comes if the combo holds, where that changed
    /// (none: no longer one expected). Each knowing the frame's facts
    /// `now`, a milestone expected its count.
    fn markers<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &A,
        batch: &mut Vec<Raised>,
        t: f64,
        m: &Moment,
        now: Facts,
    ) {
        let Some(ahead) = &self.ahead else { return };
        let at = |song: f64| self.timing.at(song) + LEAD;
        let marker = |kind, until, line: Option<Line>, subject| Raised {
            facts: match line {
                Some(Line::Combo(n)) => Facts {
                    combo: Some(n),
                    ..now
                },
                _ => now,
            },
            ..moments::marker(kind, t, until, line, subject)
        };
        if !self.marked {
            self.marked = true;
            // Never (a chart too short, a scene for another line): past
            // any play's end.
            let never = ahead.end().unwrap_or(m.song_time).max(m.song_time) + 86_400.0;
            for (kind, failing) in [("remarks_open", false), ("danger_open", true)] {
                let open = at(ahead.opens(failing).unwrap_or(never));
                batch.push(marker(kind, Some(open), None, None));
                // No comment raised before (to be held back until then).
                for (from, &line) in self.remarks_from.iter_mut().zip(&COMMENTS) {
                    if (line == Line::CommentDanger) == failing {
                        *from = open;
                    }
                }
            }
            if let Some(end) = ahead.end() {
                batch.push(marker(
                    "expected",
                    Some(at(end)),
                    Some(Line::Cleared),
                    Some(ddi_voice_director::EXPECTED_END),
                ));
            }
        }
        let next = self.voice.as_ref().and_then(|v| {
            let most = ahead.most(m.song_time, m.combo);
            let count = v.borrow().next_combo(m.combo, most)?;
            let song = ahead.reaches(m.song_time, m.combo, count)?;
            Some((at(song), Line::Combo(count)))
        });
        if next != self.expected {
            self.expected = next;
            batch.push(marker(
                "expected",
                next.map(|(at, _)| at),
                next.map(|(_, line)| line),
                Some(ddi_voice_director::EXPECTED_MILESTONE),
            ));
        }
        // The next trouble spot's warning, where the voice says it (round
        // FD, proposed): its start (its aim less the take it would say)
        // expected ahead, so that a remark keeps clear of it as of a
        // milestone.
        let spot = self
            .spots
            .as_ref()
            .filter(|_| self.raises(Line::SpotAhead))
            .and_then(|s| s.next_ahead(m.song_time))
            .and_then(|aim| {
                let voiced =
                    self.voice
                        .as_ref()?
                        .borrow()
                        .next_voiced(Line::SpotAhead, &now, |b| audio.duration(b))?;
                Some(aim.end_on(&self.timing) - voiced)
            });
        if spot != self.spot_expected {
            self.spot_expected = spot;
            batch.push(marker(
                "expected",
                spot,
                spot.map(|_| Line::SpotAhead),
                Some(ddi_voice_director::EXPECTED_SPOT),
            ));
        }
        // The evaluation's remarks wait while its last bar does not agree
        // with its form (round S4b, 2.14 item 30): from now, or no longer.
        if let Some(e) = self.evaluation.as_mut() {
            let unsettled = e.unsettled();
            if unsettled != e.told_unsettled {
                e.told_unsettled = unsettled;
                batch.push(marker("remarks_wait", unsettled.then_some(t), None, None));
            }
        }
    }

    /// The comment due at the voice's time `t`, if one is: once the
    /// director's spacing lets one of its state start
    /// ([`Director::remarks_from`]: the play's start, the last line's
    /// end, the last remark), none waiting, the last one not said at
    /// least [`COMMENT_RETRY`] ago; or, while one is held back by the
    /// spacing, a comment of another state, which takes its place (the
    /// state of then). Pushed onto `batch`, knowing the frame's facts
    /// `now`: its place there and what was tried.
    fn comment<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &A,
        batch: &mut Vec<Raised>,
        t: f64,
        m: &Moment,
        now: Facts,
    ) -> Option<(usize, Tried)> {
        let held = self
            .director
            .held()
            .is_some_and(|(id, _)| self.comment == Some(id));
        if !held {
            if let Some(id) = self.comment {
                if self.director.is_waiting(id) {
                    return None;
                }
                self.comment = None;
                // Not said (but for want of a sound, which waits on the
                // voice): not again for a while.
                if let Some(e) = self.director.entry(id)
                    && let Some(at) = e.steps.iter().find_map(|s| match s {
                        DStep::Dropped { at, reason } => (!matches!(
                            reason,
                            Reason::NoLine { .. }
                                | Reason::NotDecoded { .. }
                                | Reason::Replaced { .. }
                                | Reason::SaidThisStretch { .. }
                        ))
                        .then_some(*at),
                        _ => None,
                    })
                {
                    self.comment_retry = at + COMMENT_RETRY;
                }
            }
            if t < self.comment_retry {
                return None;
            }
        }
        // None due: the evaluation's remark waits (round S4b).
        let life = self.comment_line(m)?;
        // On a battery gauge `oni` (5.1's in courses), else the life's
        // line.
        let oni = m.lives.is_some();
        let held_now = self.voice.as_ref()?.borrow().held();
        let stretch = self.stretch_of(life);
        let tried = (oni, life, held_now, stretch);
        if Some(tried) == self.unsaid {
            return None;
        }
        // Oni where the voice has it, or where it lacks the life's line.
        let line = if oni
            && (self.length(audio, Line::CommentOni).is_some()
                || self.length(audio, life).is_none())
        {
            Line::CommentOni
        } else {
            life
        };
        if held {
            // Held back in the same state: it waits on.
            if self
                .director
                .held()
                .is_some_and(|(_, kind)| kind == moments::kind(line))
            {
                return None;
            }
        } else if t < self.remarks_from[comment_index(line)] {
            return None;
        }
        // A comment the level leaves out: never raised (plan section 2.24).
        if !self.raises(line) {
            return None;
        }
        // Read against the usual (round E5b): the trend, what was
        // expected and its spread, in the log.
        if line == life
            && let Some(e) = self.evaluation.as_ref()
        {
            evaluation::log_remark(e, line, t);
        }
        batch.push(Raised {
            facts: now,
            subject: stretch.filter(|_| line == life),
            ..moments::of(line, t)
        });
        Some((batch.len() - 1, tried))
    }

    /// The evaluation's stretch a remark of `line` is of, where its kind
    /// is said once a stretch (round S9, 2.14 item 28: Rough's,
    /// [`ddi_voice_director::Tag::OnceAStretch`]): its moment's subject.
    fn stretch_of(&self, line: Line) -> Option<u32> {
        let e = self.evaluation.as_ref()?;
        self.rules
            .kind(moments::kind(line))?
            .has(ddi_voice_director::Tag::OnceAStretch)
            .then(|| e.stretch())
    }

    /// The results' line as their grade lands ([`Landed`]), by 5.1's
    /// precedence with ours in it ([`results_lines`]: the first the
    /// voice has), and `evaluation cheer` after it for AA or better
    /// ([`cheers`]): the director's results (plan section 2.3: one queue,
    /// the cheer once the line's voice ends; D2 and O17 against the
    /// play's end line still being said; D3, a press that skipped the
    /// reveal, fading what speaks, the cheer left out after it, O18; D4,
    /// Settings over the results, nothing said there). Under DDI
    /// ([`ddi_results_lines`], plan section 2.21): the grade's own line,
    /// then first clear or new record, then near the next letter, then
    /// the cheer, each said in a queue. A stage's: a quit's own line, else
    /// the grade's (the stage's place and standings follow as its
    /// standings show them, [`Announcer::stage_standing`]).
    pub fn results_landed<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        now: f64,
        r: &Ending,
        grades: &GradeTable,
        landed: Landed,
    ) {
        if !self.speaking() {
            return;
        }
        let t = now + LEAD;
        let place = if self.stage.is_some() {
            Place::Stage
        } else {
            Place::Results
        };
        let mut batch = Vec::new();
        match landed {
            Landed::Skipped => batch.push(moments::landing("skip", t, place)),
            Landed::Covered => batch.push(moments::landing("covered", t, place)),
            Landed::Revealed => {}
        }
        if self.stage.is_some() {
            if r.quit {
                batch.push(moments::at_place(Line::Quit, t, Place::Results));
            } else if grades.is_ddi() {
                // The stage's grade, as it lands (decided 2026-12-16).
                let lines = ddi_results_lines(None, r, grades);
                if let Some(&line) = lines.first() {
                    batch.push(Raised {
                        kind: "stage_grade".into(),
                        ..moments::at_place(line, t, place)
                    });
                }
            }
        } else {
            match results_said(self.prior, r, grades) {
                ResultsSaid::Each(lines) => {
                    batch.extend(lines.into_iter().map(|l| moments::at_place(l, t, place)))
                }
                ResultsSaid::FirstOf(lines) => {
                    if let Some(&wanted) = lines.first() {
                        let line = lines
                            .iter()
                            .copied()
                            .find(|&l| self.length(audio, l).is_some())
                            .unwrap_or(wanted);
                        batch.push(moments::at_place(line, t, place));
                        if cheers(r, grades) && self.length(audio, line).is_some() {
                            batch.push(moments::at_place(Line::Cheer, t, place));
                        }
                    }
                }
            }
        }
        for m in &mut batch {
            m.facts = self.known;
        }
        if !batch.is_empty() {
            let first = self.decide(audio, t, &batch);
            if landed == Landed::Skipped {
                self.skipped_by = self.entry_of(first, 0);
            }
        }
        // Nothing runs the results' voice on: the cheer after the line.
        self.flush(audio);
    }

    /// Settings opened over the results at `now` (audio clock) once their
    /// grade has landed (D4 after the landing, review 5, M4): the line
    /// said faded, those after it dropped, nothing more said there.
    pub fn covered<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, now: f64) {
        if !self.speaking() {
            return;
        }
        let t = now + LEAD;
        let place = if self.stage.is_some() {
            Place::Stage
        } else {
            Place::Results
        };
        self.decide(audio, t, &[moments::landing("covered", t, place)]);
        self.flush(audio);
    }

    /// [`Announcer::results_landed`] at the reveal's end.
    pub fn results<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        now: f64,
        r: &Ending,
        grades: &GradeTable,
    ) {
        self.results_landed(audio, now, r, grades, Landed::Revealed);
    }
}

impl<B> Announcer<B> {
    /// A stage's battle moments of one instant `now` (audio clock), each
    /// with the latest time it may start where it has one (an attack
    /// against the player's: its first shock coming into view), decided
    /// by the director as one frame (by class, then order: plan section
    /// 2.3; a line waits behind another as long as it is worth saying,
    /// cuts it, or is dropped, as the class table says). Each one's
    /// entry (`None`: nothing speaks). `knockout`: the stage, of two,
    /// was won by the player's knockout (`crate::battle::Battle::won_by_knockout`):
    /// its last one standing asks for the knockout mark's line in its
    /// place ([`moments::knockout_standing`]).
    pub fn tell<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        now: f64,
        events: &[(Battle, Option<f64>)],
        knockout: bool,
    ) -> Vec<Option<usize>> {
        if !self.speaking() || self.stage.is_none() || events.is_empty() {
            return vec![None; events.len()];
        }
        let t = now + LEAD;
        let batch: Vec<Raised> = events
            .iter()
            .map(|&(e, by)| match e {
                Battle::LastOneStanding if knockout => moments::knockout_standing(t, by),
                e => moments::until(Line::Battle(e), t, by),
            })
            .collect();
        let first = self.decide(audio, t, &batch);
        (0..events.len()).map(|i| self.entry_of(first, i)).collect()
    }

    /// A stage's battle `event` at `now` (audio clock), told alone
    /// ([`Announcer::tell`]): the line said or waiting to be said for
    /// it, if any. It may wait behind a line as long as its window lets
    /// it (plan section 2.3), so a line returned may yet be dropped.
    pub fn battle<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        event: Battle,
        now: f64,
    ) -> Option<Line> {
        self.battle_by(audio, event, now, None)
    }

    /// [`Announcer::battle`] for a moment with a deadline: its line
    /// starts before `by` (audio clock; an attack against the player's:
    /// its first shock coming into view) or is passed over, never said
    /// late.
    pub fn battle_by<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        event: Battle,
        now: f64,
        by: Option<f64>,
    ) -> Option<Line> {
        let id = self.tell(audio, now, &[(event, by)], false)[0];
        self.said_or_waiting(id)
    }

    /// The lines of the player's own play's end in a stage, at `now`
    /// (audio clock), once the frame's battle moments are told
    /// ([`Announcer::tell`]): as a single play says them under DDI (the
    /// lamp's line alone, cleared, failed: [`moments::end_lines_of`];
    /// plan `announcer-revamp`, section 2.21, "A battle stage's end"), the
    /// director deciding them against the battle's lines (the class
    /// table; a play line never begun over a step's line due,
    /// [`Announcer::battle_due`]; cleared and failed not said once a line
    /// said the stage's outcome for the player: `eliminated`, the last
    /// one standing). Since step 2 the results no longer say won, drawn
    /// or not won, so cleared is no longer left to them
    /// (`battle-voice-v3`'s look ahead is gone): the places follow on
    /// the results as their standings show them
    /// ([`Announcer::stage_standing`]).
    pub fn stage_play_end<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, now: f64) {
        self.stage_play_end_marked(audio, now, Vec::new);
    }

    /// [`Announcer::stage_play_end`] with the play's marks (plan
    /// `announcer-revamp`, section 2.23; `crate::battle::marks`), asked
    /// for only as the end is told: under DDI, where the end says cleared
    /// (a plain Clear, Absolute Dito), the highest mark earned in its
    /// place (the core's `end_mark`, its line `battle mark …`, falling
    /// back on cleared where the pack lacks it); with a lamp above Clear
    /// the lamp's line and no mark; failed, none
    /// ([`moments::stage_end_lines`], which the director study's model is
    /// checked against). A debug record says the marks earned and the one
    /// asked for.
    pub fn stage_play_end_marked<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        now: f64,
        marks: impl FnOnce() -> Vec<ddi_library::announcer::BattleMark>,
    ) {
        let Some((failed, full, lamp)) = self.stage.as_mut().and_then(|s| s.ending.take()) else {
            return;
        };
        if !self.speaking() {
            return;
        }
        let t = now + LEAD;
        let (lines, earned) = moments::stage_end_lines(failed, full, lamp, marks);
        if let Some(earned) = earned {
            ddi_log::debug!(
                target: "ddi::announcer",
                earned = %crate::battle::marks::names(&earned),
                asked = earned.first().map_or("none", |m| m.name()),
                "a stage's marks at the play's end"
            );
        }
        let batch: Vec<Raised> = lines.into_iter().map(|l| moments::of(l, t)).collect();
        self.decide(audio, t, &batch);
    }

    /// A battle stage's standing came to a line at `now` (audio clock) on
    /// its results, as the standings' reorder shows it (plan
    /// `announcer-revamp`, section 2.21, "A battle stage's end", and
    /// section 2.14, items 21 to 26): the place in the stage as its
    /// points come in; as the rows slide, the change in the standings
    /// (none where unchanged, or on the match's first stage), or on its
    /// final stage the place in the match; both at once in a queue where
    /// the standings came to their end at once (reduced motion; the room
    /// confirmed the stage after a press); neither where a press skipped
    /// with the places known (dropped, as at the landing, O18); a press
    /// during the reorder fades what is said and drops what waits, and
    /// nothing more is said of it. A shared place is said as that place
    /// (a shared first by its own line, falling back on first's).
    pub fn stage_standing<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        now: f64,
        cue: ddi_ui::screens::results::StandingCue,
        standing: &ddi_ui::screens::results::Standing,
    ) {
        use ddi_ui::screens::results::StandingCue as Cue;
        if !self.speaking() || self.stage.is_none() {
            return;
        }
        let t = now + LEAD;
        let place = moments::at_place(Line::Battle(stage_place(standing)), t, Place::Stage);
        let change =
            standing_change(standing).map(|e| moments::at_place(Line::Battle(e), t, Place::Stage));
        match cue {
            Cue::Points => {
                self.decide(audio, t, &[place]);
            }
            Cue::Rows => {
                if let Some(c) = change {
                    self.decide(audio, t, &[c]);
                }
            }
            Cue::AtOnce => {
                let batch: Vec<Raised> = std::iter::once(place).chain(change).collect();
                self.decide(audio, t, &batch);
            }
            Cue::Skipped => {
                let batch: Vec<Raised> = std::iter::once(place).chain(change).collect();
                match self.skipped_by {
                    // As the landing's lines after the first (O18).
                    Some(by) => {
                        for m in batch {
                            let line = m.line.as_deref().and_then(Line::parse);
                            if line.is_some_and(|l| self.length(audio, l).is_some()) {
                                self.drop_moment(audio, m, Reason::Skipped { by });
                            }
                        }
                    }
                    // Not a press (Settings over the results): the
                    // director silences them.
                    None => {
                        self.decide(audio, t, &batch);
                    }
                }
            }
            Cue::Pressed => {
                self.decide(audio, t, &[moments::landing("skip", t, Place::Stage)]);
            }
        }
        // Nothing runs the results' voice on: what waits, said in turn.
        self.flush(audio);
    }
}

/// The local player's place in a stage, as its line names it: first
/// alone or shared, second, third, fourth or lower (a shared second is
/// second's).
pub fn stage_place(s: &ddi_ui::screens::results::Standing) -> Battle {
    Battle::stage_place(s.place, s.shared)
}

/// What the rows' slide says: on the match's final stage the place in the
/// match; else the change in the standings, none on the match's first
/// stage or where the place is unchanged (up to first: the lead).
pub fn standing_change(s: &ddi_ui::screens::results::Standing) -> Option<Battle> {
    if s.final_stage {
        return Some(Battle::match_place(s.after, s.after_shared));
    }
    Battle::standings(s.before, s.after)
}

/// The results' lines under DDI (plan `announcer-revamp`, section 2.21,
/// decided 2026-12-15 and 2026-12-16), each said in turn: a quit's own
/// line alone; a fail's `evaluation e`; else the grade's own line
/// (`evaluation grade …`, falling back on the folder today's game says
/// for it), then first clear or a new record (`prior`: what the history
/// said before the play; none for autoplay, a replay, a playtest), then
/// near the next letter where it was a note away, then the cheer for SS
/// or better. No full combo's line: the play's end said the lamp.
pub fn ddi_results_lines(prior: Option<Prior>, r: &Ending, grades: &GradeTable) -> Vec<Line> {
    if r.quit {
        return vec![Line::Quit];
    }
    if r.failed {
        return vec![Line::Grade(Grade::E)];
    }
    let mut lines: Vec<Line> = letter(&r.grade)
        .map(Line::Letter)
        .or_else(|| old_grade(grades, &r.grade, false).map(Line::Grade))
        .into_iter()
        .collect();
    if let Some(p) = prior {
        if !p.cleared {
            lines.push(Line::FirstClear);
        } else if p.played && r.score > p.best {
            lines.push(Line::NewRecord);
        }
    }
    if r.near_next {
        lines.push(Line::NearNext);
    }
    if letter(&r.grade).is_some_and(|l| matches!(l, Letter::Absolute | Letter::Sss | Letter::Ss)) {
        lines.push(Line::Cheer);
    }
    lines
}

/// The results' lines of a play ending as `r` ([`results_said`]).
pub(crate) enum ResultsSaid {
    /// Each in turn (DDI's, [`ddi_results_lines`]).
    Each(Vec<Line>),
    /// The first the voice has, the cheer after it where it
    /// [`cheers`] ([`results_lines`]).
    FirstOf(Vec<Line>),
}

/// The results' lines of a play ending as `r`, as the grade lands
/// ([`Announcer::results_landed`]) and as the play's log keeps their
/// takes ([`results_may_say`]): DDI's each in turn, else the first of
/// the others the voice has. `prior`: what the history said before the
/// play.
pub(crate) fn results_said(prior: Option<Prior>, r: &Ending, grades: &GradeTable) -> ResultsSaid {
    if grades.is_ddi() {
        ResultsSaid::Each(ddi_results_lines(prior, r, grades))
    } else {
        ResultsSaid::FirstOf(results_lines(prior, r, grades))
    }
}

/// Every line the results of a play ending as `r` may say, each with
/// the lines it falls back on: [`ddi_results_lines`]'s under DDI, else
/// [`results_lines`]' and the cheer (the play's log keeps their takes,
/// [`Announcer::log_ending`]). `prior`: what the history said before
/// the play.
pub fn results_may_say(prior: Option<Prior>, r: &Ending, grades: &GradeTable) -> BTreeSet<Line> {
    let lines = match results_said(prior, r, grades) {
        ResultsSaid::Each(lines) => lines,
        ResultsSaid::FirstOf(mut lines) => {
            lines.push(Line::Cheer);
            lines
        }
    };
    lines.into_iter().flat_map(Line::chain).collect()
}

/// The results' lines for `r`, in the order [`Announcer::results`] tries
/// them (the first it has a sound for speaks): a quit's own line alone;
/// a first clear; a new record after an earlier play; the full combo;
/// the grade; a first play's record. `prior`: what the history said
/// before the play (`None`: nothing to tell records from).
pub fn results_lines(prior: Option<Prior>, r: &Ending, grades: &GradeTable) -> Vec<Line> {
    if r.quit {
        return vec![Line::Quit];
    }
    let mut lines = Vec::new();
    if let Some(p) = prior {
        if !r.failed && !p.cleared {
            lines.push(Line::FirstClear);
        }
        if p.played && r.score > p.best {
            lines.push(Line::NewRecord);
        }
    }
    if !r.failed {
        let w = match r.full_combo {
            FullCombo::MarvelousFC => Some(1),
            FullCombo::PerfectFC => Some(2),
            FullCombo::GreatFC => Some(3),
            FullCombo::FC if r.combo_w4 => Some(4),
            _ => None,
        };
        lines.extend(w.map(Line::EvaluationFullCombo));
    }
    lines.extend(old_grade(grades, &r.grade, r.failed).map(Line::Grade));
    if prior.is_some_and(|p| !p.played) {
        lines.push(Line::NewRecord);
    }
    lines
}

/// Whether `evaluation cheer` follows the results' line of `r`: AA or
/// better (never after a quit).
pub fn cheers(r: &Ending, grades: &GradeTable) -> bool {
    !r.quit
        && matches!(
            old_grade(grades, &r.grade, r.failed),
            Some(Grade::Aaaa | Grade::Aaa | Grade::Aa)
        )
}

/// A play's grade as one of StepMania's old seven (and failed `e`), for
/// its `evaluation <grade>` line: a table whose grades are those letters
/// (with a `+` or `-`: DDR's) by letter; any other by its place among the
/// table's grades, rescaled onto seven as 5.1's `GradeToOldGrade` does
/// (`lround(i × 6 / (n − 1))`; ITG's seventeen, Dancing☆Onigiri's
/// eleven). `None` for a table with no grades to tell apart (FFR's).
/// DDI's eight go down the seven from the top
/// (plan `ddi-ruleset`, "Normal play"): Absolute Dito (and
/// Absolute Bot) the best tier's lines, SSS the next, and so on down, its
/// C and D both the last.
pub fn old_grade(grades: &GradeTable, grade: &str, failed: bool) -> Option<Grade> {
    const OLD: [Grade; 7] = [
        Grade::Aaaa,
        Grade::Aaa,
        Grade::Aa,
        Grade::A,
        Grade::B,
        Grade::C,
        Grade::D,
    ];
    if failed {
        return Some(Grade::E);
    }
    if grades.is_ddi() {
        use ddi_engine::rules::ddi;
        if grade == ddi::ABSOLUTE_DITO || grade == ddi::ABSOLUTE_BOT {
            return Some(Grade::Aaaa);
        }
        let i = ddi::GRADES.iter().position(|(name, _)| *name == grade)?;
        return OLD.get((i + 1).min(6)).copied();
    }
    // The letters in capitals, DDR's with a `+` or `-`.
    let letter = |name: &str| -> Option<Grade> {
        let name = name.trim_end_matches(['+', '-']);
        OLD.into_iter()
            .find(|g| g.name().to_ascii_uppercase() == name)
    };
    let names = grade_order(grades);
    if names.len() < 2 || !names.contains(&grade) {
        return None;
    }
    if names.iter().all(|n| letter(n).is_some()) {
        return letter(grade);
    }
    let i = names.iter().position(|n| *n == grade)?;
    let old = (i as f64 * 6.0 / (names.len() - 1) as f64).round() as usize;
    OLD.get(old.min(6)).copied()
}

/// `table`'s grade names from best to worst, each once.
pub(crate) fn grade_order(table: &GradeTable) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    for n in table
        .all_w1
        .iter()
        .chain(table.all_w2.iter())
        .map(String::as_str)
        .chain(table.tiers.iter().map(|(n, _)| n.as_str()))
    {
        if !n.is_empty() && !names.contains(&n) {
            names.push(n);
        }
    }
    names
}

#[cfg(test)]
mod tests;
