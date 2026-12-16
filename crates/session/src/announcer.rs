//! The announcer in play and on the results (plan `announcers`,
//! step 4): when each line speaks, as StepMania 5.1's `ScreenGameplay`
//! and `ScreenEvaluation` have it (research note `announcers`,
//! sections 2.2 and 2.3), over what the play already knows each frame.
//! The shells decode the sounds ([`wanted`]: the lines the play can
//! speak, a few of each from the line's shuffle, [`Bags`]) into a
//! [`Voice`] and hand it to the session; the [`Announcer`] plays them on
//! the voice's bus ([`AudioBackend::play_voice`]). Presentation only: it
//! never touches judging, the clock or a play's log, and a line not
//! decoded when it is due is left out (Start never waits for it).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use ddi_engine::player::Results;
use ddi_engine::rules::{FullCombo, GradeTable};
use ddi_engine::transform::SplitMix64;
use ddi_library::announcer::{Battle, Grade, Kept, Line, Spoken};
use ddi_library::path::RelPathBuf;
use ddi_platform::AudioBackend;

pub mod battle;
pub mod scene;
pub mod trace;

pub use trace::Trace;
use trace::{Entry, Reason, SHARED_GAP, Step};

pub use ddi_library::announcer::{CHEER_DELAY, COMBO_GAP, COMMENT_GAP, GO_BEFORE};
/// A combo above this broken says `combo stopped` (`ComboStoppedAt`).
pub const COMBO_STOPPED_AT: u32 = 50;
/// A line starts this far ahead of now on the audio clock, so its start
/// is never in the past by the time it is scheduled.
const LEAD: f64 = 0.03;

/// The lines a play speaks: in play and on its results.
pub fn speaks(line: Line) -> bool {
    matches!(line.spoken(), Spoken::Play | Spoken::Results)
}

/// How many of a line's sounds a play decodes (decision 8: at most
/// four): the comments, the combo past 1000 and a battle's attacks speak
/// again and again, a broken combo and a stage's steps now and then, the
/// rest once a play.
pub fn variants(line: Line) -> usize {
    match line {
        Line::CommentHot
        | Line::CommentGood
        | Line::CommentDanger
        | Line::CommentOni
        | Line::ComboOverflow
        | Line::Battle(Battle::AttackIncoming | Battle::AttackLaunched) => 4,
        Line::ComboStopped | Line::Battle(Battle::StepUp | Battle::StepDown) => 2,
        _ => 1,
    }
}

/// The shuffle each line's sounds are taken in, for the whole run of the
/// game (StepMania 5.1's `g_DirSoundOrder`): none comes again until each
/// has, so a line of a hundred sounds is heard whole over the plays.
#[derive(Clone, Debug)]
pub struct Bags {
    bags: HashMap<(String, Line), Vec<usize>>,
    seed: u64,
}

impl Bags {
    pub fn new(seed: u64) -> Bags {
        Bags {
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

/// The sounds a play of a chart of `notes` notes decodes: those of the
/// lines it can speak ([`speaks`]; no combo it cannot reach), up to
/// [`variants`] of each, the next of each line's bag, its opening's
/// first.
pub fn wanted(kept: &Kept, notes: u32, bags: &mut Bags) -> Vec<(Line, Vec<RelPathBuf>)> {
    take(kept, bags, |line| {
        speaks(line)
            && match line {
                Line::Combo(n) => n <= notes,
                Line::ComboOverflow => notes > 1000,
                _ => true,
            }
    })
}

/// Song select's sounds to decode: up to [`MENU_VARIANTS`] of each of
/// its lines, the next of each line's bag, its intro's first. Song select
/// keeps them for the session and speaks each line's in turn
/// ([`Voice::next`]), so entering it again says another of the intro's
/// sounds (round D, 2026-11-14: with one sound a line, as before, every
/// entering said the same sound, heard as the line said twice).
pub fn menu(kept: &Kept, bags: &mut Bags) -> Vec<(Line, Vec<RelPathBuf>)> {
    take_each(kept, bags, |line| line.spoken() == Spoken::Menu, |_| MENU_VARIANTS)
}

/// Whose sounds a shell decodes: a play's (of a chart of `notes` notes,
/// [`wanted`]), a multiplayer stage's ([`battle::wanted`]) or song
/// select's ([`menu`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    Play { notes: u32 },
    Stage,
    Menu,
}

impl For {
    /// Its sounds of announcer `kept`, the next of each line's bag in
    /// `bags`.
    pub fn wanted(self, kept: &Kept, bags: &mut Bags) -> Vec<(Line, Vec<RelPathBuf>)> {
        match self {
            For::Play { notes } => wanted(kept, notes, bags),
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

/// [`variants`] of each of `kept`'s lines `which` keeps, from their bags,
/// those said first first: a play's opening, then here we go; song
/// select's intro.
fn take(
    kept: &Kept,
    bags: &mut Bags,
    which: impl Fn(Line) -> bool,
) -> Vec<(Line, Vec<RelPathBuf>)> {
    take_each(kept, bags, which, variants)
}

/// [`take`], `count(line)` of each line's sounds.
fn take_each(
    kept: &Kept,
    bags: &mut Bags,
    which: impl Fn(Line) -> bool,
    count: impl Fn(Line) -> usize,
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
            let picks = bags.take(&key, line, files.len(), count(line));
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

/// A sound's file, as the voice tells two apart ([`Voice::add_ranked_from`]).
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
    tail: f64,
    buffer: B,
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
    /// The next of each line's sounds.
    cursor: BTreeMap<Line, usize>,
}

impl<B> Default for Voice<B> {
    fn default() -> Voice<B> {
        Voice {
            lines: BTreeMap::new(),
            last: None,
            expected: BTreeSet::new(),
            cursor: BTreeMap::new(),
        }
    }
}

impl<B> Voice<B> {
    /// The lines to be decoded ([`wanted`]'s).
    pub fn expect(&mut self, lines: impl IntoIterator<Item = Line>) {
        self.expected.extend(lines);
    }

    /// A sound of `line`, decoded (its tail unmeasured: none).
    pub fn add(&mut self, line: Line, buffer: B) {
        self.add_file(line, None, buffer, 0.0);
    }

    /// A sound of `line` with a `tail` of that many seconds after its
    /// voice ends (`ddi_library::announcer::tail::tail`).
    pub fn add_tailed(&mut self, line: Line, buffer: B, tail: f64) {
        self.add_file(line, None, buffer, tail);
    }

    /// A sound of `line` from file `path` (of the announcer's), decoded,
    /// with its `tail` as measured.
    pub fn add_from(&mut self, line: Line, path: &str, buffer: B, tail: f64) {
        self.add_file(line, Some(file_id(path)), buffer, tail);
    }

    fn add_file(&mut self, line: Line, file: Option<u64>, buffer: B, tail: f64) {
        let sounds = self.lines.entry(line).or_default();
        let rank = sounds.len();
        sounds.push(Decoded {
            rank,
            file,
            tail: tail.max(0.0),
            buffer,
        });
    }

    /// A sound of `line`, the `rank`th of those asked for, decoded in
    /// any order: it is spoken in its place among them, and what was
    /// spoken already stays behind the line's next sound.
    pub fn add_ranked(&mut self, line: Line, rank: usize, buffer: B) {
        self.add_ranked_file(line, rank, None, buffer, 0.0);
    }

    /// [`Voice::add_ranked`], from file `path` (of the announcer's), with
    /// its `tail` as measured ([`Voice::add_from`]).
    pub fn add_ranked_from(&mut self, line: Line, rank: usize, path: &str, buffer: B, tail: f64) {
        self.add_ranked_file(line, rank, Some(file_id(path)), buffer, tail);
    }

    fn add_ranked_file(
        &mut self,
        line: Line,
        rank: usize,
        file: Option<u64>,
        buffer: B,
        tail: f64,
    ) {
        let sounds = self.lines.entry(line).or_default();
        let at = sounds.partition_point(|d| d.rank < rank);
        sounds.insert(
            at,
            Decoded {
                rank,
                file,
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

    /// The sounds decoded so far.
    pub fn decoded(&self) -> usize {
        self.lines.values().map(Vec::len).sum()
    }

    /// The line of `line`'s chain that has sounds.
    fn find(&self, line: Line) -> Option<Line> {
        line.chain()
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

    fn expects(&self, line: Line) -> bool {
        line.chain().iter().any(|l| self.expected.contains(l))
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
        let sounds = &self.lines[&found];
        let next = self.cursor.get(&found).copied().unwrap_or(0);
        if self.last.is_some() {
            for skip in 0..sounds.len() {
                if sounds[(next + skip) % sounds.len()].file != self.last {
                    return next + skip;
                }
            }
        }
        next
    }

    /// The sound `line` (or the first of its chain decoded) speaks next.
    pub fn peek(&self, line: Line) -> Option<(Line, &B)> {
        self.peek_tailed(line).map(|(found, b, _)| (found, b))
    }

    /// [`Voice::peek`], with the sound's tail (seconds).
    pub fn peek_tailed(&self, line: Line) -> Option<(Line, &B, f64)> {
        let found = self.find(line)?;
        let sounds = &self.lines[&found];
        let d = &sounds[self.pick(found) % sounds.len()];
        Some((found, &d.buffer, d.tail))
    }

    /// [`Voice::peek`], the line's next sound then the one after.
    pub fn next(&mut self, line: Line) -> Option<(Line, &B)> {
        self.next_tailed(line).map(|(found, b, _)| (found, b))
    }

    /// [`Voice::next`], with the sound's tail (seconds).
    pub fn next_tailed(&mut self, line: Line) -> Option<(Line, &B, f64)> {
        self.next_take(line)
            .map(|(found, b, tail, _)| (found, b, tail))
    }

    /// [`Voice::next_tailed`], with the sound's take: its rank among the
    /// sounds of its line asked for (the trace's).
    fn next_take(&mut self, line: Line) -> Option<(Line, &B, f64, usize)> {
        let found = self.find(line)?;
        let at = self.pick(found);
        self.cursor.insert(found, at + 1);
        let sounds = &self.lines[&found];
        let d = &sounds[at % sounds.len()];
        self.last = d.file;
        Some((found, &d.buffer, d.tail, d.rank))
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
/// line asked for before its sound came, spoken if it comes while due.
/// The times are seconds on any clock the shell keeps.
pub struct MenuVoice<B> {
    key: String,
    pub voice: SharedVoice<B>,
    /// A line asked for before its sound was decoded, and when.
    pending: Option<(Line, f64)>,
}

impl<B: Clone> MenuVoice<B> {
    /// Announcer `key`'s, its sounds decoded into `voice`.
    pub fn new(key: String, voice: SharedVoice<B>) -> MenuVoice<B> {
        MenuVoice {
            key,
            voice,
            pending: None,
        }
    }

    /// The announcer's key.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// `line` asked for at `now`: the line found for it and its sound,
    /// to speak now; else it waits for its sound ([`MenuVoice::poll`]),
    /// in place of any line waiting.
    pub fn ask(&mut self, line: Line, now: f64) -> Option<(Line, B)> {
        let found = self.next(line);
        self.pending = found.is_none().then_some((line, now));
        found
    }

    /// The line waiting, at `now`: its sound to speak once decoded, while
    /// it is due ([`MENU_WAIT`]); dropped once it is not.
    pub fn poll(&mut self, now: f64) -> Option<(Line, B)> {
        let (line, at) = self.pending?;
        if now - at > MENU_WAIT {
            self.pending = None;
            return None;
        }
        let found = self.next(line);
        if found.is_some() {
            self.pending = None;
        }
        found
    }

    /// A line waits for its sound.
    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    fn next(&self, line: Line) -> Option<(Line, B)> {
        let mut voice = self.voice.borrow_mut();
        voice.next(line).map(|(found, b)| (found, b.clone()))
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
    pub fn before(
        history: &ddi_ui::state::history::History,
        song: &ddi_chart::Song,
        chart: usize,
        settings: &ddi_ui::state::settings::Settings,
    ) -> Prior {
        Prior::of(history.best_of_play(song, chart, settings).as_ref())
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
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ending<'a> {
    pub quit: bool,
    pub failed: bool,
    /// The ruleset's grade name (`""`: none).
    pub grade: &'a str,
    pub full_combo: FullCombo,
    /// [`ddi_ui::state::history::score_value`].
    pub score: f64,
}

impl<'a> Ending<'a> {
    pub fn of(r: &'a Results) -> Ending<'a> {
        Ending {
            quit: r.quit,
            failed: r.failed,
            grade: &r.grade,
            full_combo: r.full_combo,
            score: ddi_ui::state::history::score_value(&r.score),
        }
    }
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
}

/// When each line speaks in a play and on its results.
pub struct Announcer<B> {
    voice: Option<SharedVoice<B>>,
    /// The voice's gain ([`ddi_ui::state::settings::Settings::voice_volume`]).
    volume: f32,
    /// `None`: nothing to tell first clears and records from (autoplay,
    /// a replay, a playtest).
    prior: Option<Prior>,
    /// Off in calibration (nothing may cue the player).
    on: bool,
    timing: Timing,
    /// The first note's song second.
    first_note: Option<f64>,
    /// The line a scene of the announcer studio's is for: what is not it
    /// is said quieter.
    example: Option<Line>,
    /// What opens the play: `gameplay ready`, or after a quick restart
    /// `gameplay restart` (ours, ready where the pack lacks it).
    opening: Line,
    /// Ready and here we go: decided at the first frame.
    opened: bool,
    /// Here we go still to place (its sound not decoded at the first
    /// frame), and where it may not start before (ready's end).
    go_after: Option<f64>,
    /// Seconds since the last gated line, counted from the play's start
    /// until its end (5.1's `m_fTimeSinceLastDancingComment`, counted
    /// from the dancing state, which begins as the music does); lines
    /// speak only from the first note.
    since: f64,
    combo: u32,
    /// The lives at the last frame, where the gauge counts them.
    lives: Option<u32>,
    /// `gameplay cleared` or `failed` said.
    ended: bool,
    /// The comment last due that had no sound (on a battery gauge, and
    /// the life's line), and what the voice held then: not tried again
    /// each frame until one of them changes.
    unsaid: Option<(bool, Line, (usize, usize))>,
    /// A multiplayer stage's voice ([`battle`]): its opening is the
    /// battle's, its routine lines left out, its battle lines one at a
    /// time.
    stage: Option<battle::StageVoice>,
    /// The trace's entry of the line the stage's voice is busy with
    /// (`battle::StageVoice::busy`), and of the line that said the
    /// stage's outcome for the player.
    busy_entry: Option<usize>,
    outcome_entry: Option<usize>,
    /// What it did, for the record and the tests (`__DDI_DEBUG.announcer`,
    /// desktop's records, the studio's scenes): every moment's entry and
    /// the line last started ([`trace`]).
    pub trace: Trace,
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
        Announcer {
            voice: None,
            volume,
            prior,
            on,
            timing,
            first_note,
            example: None,
            opening: Line::Ready,
            opened: false,
            go_after: None,
            since: 0.0,
            combo: 0,
            lives: None,
            ended: false,
            unsaid: None,
            stage: None,
            busy_entry: None,
            outcome_entry: None,
            trace: Trace::default(),
        }
    }

    /// A multiplayer stage's (`crate::battle`): opened by `opening` in
    /// place of ready, spoken under `policy` ([`battle`]).
    pub fn in_stage(mut self, opening: Battle, policy: battle::VoicePolicy) -> Announcer<B> {
        self.opening = Line::Battle(opening);
        self.stage = Some(battle::StageVoice::new(policy));
        self
    }

    /// What the stage's results will say of its outcome
    /// ([`Announcer::stage_results`]), which the lines of the play's end
    /// look ahead to ([`Announcer::stage_play_end`]): the stage's own end
    /// for a player still in at the song's end (`stage`: one ranked on
    /// this device; an online room's is the room's and is not told), and
    /// the match's (`last`: its last stage).
    pub fn results_say(mut self, stage: bool, last: bool) -> Announcer<B> {
        if let Some(voice) = self.stage.as_mut() {
            voice.ranked = stage;
            voice.last = last;
        }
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
    /// play), its combo `combo` at the start and `since` seconds since
    /// the last gated line.
    pub fn staged(mut self, danced: bool, combo: u32, since: f64) -> Announcer<B> {
        self.opened |= danced;
        self.combo = combo;
        self.since = since.max(0.0);
        self
    }

    /// A scene of the announcer studio's for the line `example`: what is
    /// not that example is said quieter ([`scene::example_volume`]).
    pub fn for_example(mut self, example: Option<Line>) -> Announcer<B> {
        self.example = example;
        self
    }

    /// The end's line was said (or due).
    pub fn ended(&self) -> bool {
        self.ended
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

    /// How long `line`'s next sound is said, if decoded: until its voice
    /// ends ([`voiced_length`]), its tail going on under what follows.
    fn length<A: AudioBackend<Buffer = B>>(&self, audio: &A, line: Line) -> Option<f64> {
        let voice = self.voice.as_ref()?.borrow();
        voice
            .peek_tailed(line)
            .map(|(_, sound, tail)| voiced_length(audio.duration(sound), tail))
    }

    /// Speaks the first of `lines` it has a sound for at `at`, for the
    /// moment raised at `now`; whether one spoke. What it lacks is traced,
    /// under the first line's name.
    fn say<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        lines: &[Line],
        at: f64,
        now: f64,
    ) -> bool {
        let entry = raised(now, lines);
        self.say_found(audio, lines, at, entry).is_some()
    }

    /// [`Announcer::say`] for the moment `entry` (raised, with what came
    /// before its saying), the line found and spoken (of the first's
    /// chain, or a later one's). Its entry kept in the trace, said or
    /// not (nothing where `lines` is empty).
    fn say_found<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        lines: &[Line],
        at: f64,
        mut entry: Entry,
    ) -> Option<Line> {
        let voice = self.voice.clone()?;
        let mut voice = voice.borrow_mut();
        for &line in lines {
            let Some((found, sound, tail, take)) = voice.next_take(line) else {
                continue;
            };
            let volume = match self.example {
                Some(example) => scene::example_volume(example, found, self.volume),
                None => self.volume,
            };
            if let Ok(id) = audio.play_voice(sound, at, volume) {
                let length = audio.duration(sound);
                let wanted = lines[0];
                if found != wanted {
                    entry.steps.push(Step::FellBack {
                        wanted: wanted.folder(),
                        said: found.folder(),
                    });
                }
                entry.fate = if entry.steps.iter().any(|s| matches!(s, Step::Waited { .. })) {
                    trace::Fate::WaitedThenSaid
                } else {
                    trace::Fate::Said
                };
                entry.line = Some(found.folder());
                entry.steps.push(Step::Said {
                    at,
                    take,
                    voiced_end: at + voiced_length(length, tail),
                    sound_end: at + length,
                    sound: id,
                });
                self.trace.push(entry);
                return Some(found);
            }
        }
        if !lines.is_empty() {
            let decoding = lines.iter().any(|&l| voice.expects(l));
            drop(voice);
            self.unsaid(entry, lines, decoding);
        }
        None
    }

    /// `entry`, due with no sound of any of `lines`: being decoded
    /// (`decoding`) or not in the pack.
    fn unsaid(&mut self, entry: Entry, lines: &[Line], decoding: bool) {
        let mut tried: Vec<String> = Vec::new();
        for l in lines.iter().flat_map(|l| l.chain()) {
            let f = l.folder();
            if !tried.contains(&f) {
                tried.push(f);
            }
        }
        let reason = if decoding {
            Reason::NotDecoded { tried }
        } else {
            Reason::NoLine { tried }
        };
        self.drop_entry(entry, reason);
    }

    /// `entry` dropped for `reason`, as it was raised.
    fn drop_entry(&mut self, mut entry: Entry, reason: Reason) {
        entry.steps.push(Step::Dropped {
            at: entry.at,
            reason,
        });
        entry.fate = trace::Fate::Dropped;
        self.trace.push(entry);
    }

    /// The entry of the line last said.
    fn said_entry(&self) -> Option<usize> {
        self.trace.now_speaking().map(|s| s.entry)
    }

    /// What is speaking at context time `t` ([`Trace::speaking_at`]).
    pub fn speaking_at(&self, t: f64) -> Option<trace::Speaking> {
        self.trace.speaking_at(t)
    }

    /// The combo line due as the combo goes from `old` to `new`: the
    /// highest count reached that the voice has a line for (any count:
    /// `gameplay 64 combo`), else the hundred crossed (StepMania's to
    /// 1000; past it, `combo overflow` where the pack has no line of its
    /// own, as in 5.1).
    fn combo_due(&self, old: u32, new: u32) -> Option<Line> {
        if new <= old {
            return None;
        }
        let own = self
            .voice
            .as_ref()
            .and_then(|v| v.borrow().combo_within(old, new));
        own.or_else(|| (new / 100 > old / 100 && new >= 100).then_some(new / 100 * 100))
            .map(Line::Combo)
    }

    /// A gated line: spoken when `gap` seconds have passed since the last
    /// one (which it then is), else dropped.
    fn gated<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        lines: &[Line],
        gap: f64,
        now: f64,
    ) {
        if self.since < gap {
            let until = now + (gap - self.since);
            self.drop_entry(
                raised(now, lines),
                Reason::Cooldown {
                    family: SHARED_GAP.into(),
                    until,
                },
            );
            return;
        }
        if self.say(audio, lines, now + LEAD, now) {
            self.since = 0.0;
        }
    }

    /// `gameplay ready` (or `restart`) as the play begins and `here we
    /// go` ending [`GO_BEFORE`] before the first note, where the lead-in
    /// has room: for both, else for here we go alone, else for neither
    /// (ready alone where the announcer has no here we go).
    fn open<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, now: f64) {
        self.opened = true;
        // What the opening was said with, and until when (a stage's).
        let mut said = None;
        if let Some(first) = self.first_note {
            let start = now + LEAD;
            let by = self.timing.at(first) - GO_BEFORE;
            let ready = self.opening;
            let ready_length = self.length(audio, ready);
            let go = Line::HereWeGo;
            // Ready not said for want of room (`by`: where it would have
            // to end); without its sound it was not tried (no entry, as a
            // line not tried never had one).
            let unready = |a: &mut Self, by: f64| {
                if ready_length.is_some() {
                    a.drop_entry(raised(now, &[ready]), Reason::NoRoom { start, by });
                }
            };
            match (ready_length, self.length(audio, go)) {
                (Some(r), Some(g)) if start + r <= by - g => {
                    said = self
                        .say_found(audio, &[ready], start, raised(now, &[ready]))
                        .map(|l| (l, start + r, self.said_entry()));
                    self.say(audio, &[go], by - g, now);
                }
                (_, Some(g)) if by - g >= start => {
                    unready(self, by - g);
                    self.say(audio, &[go], by - g, now);
                }
                // No room for here we go: nothing.
                (_, Some(g)) => {
                    unready(self, by - g);
                    self.drop_entry(raised(now, &[go]), Reason::NoRoom { start, by });
                }
                (Some(r), None) if start + r <= by => {
                    said = self
                        .say_found(audio, &[ready], start, raised(now, &[ready]))
                        .map(|l| (l, start + r, self.said_entry()));
                    // Here we go may be decoded yet, and fit after it.
                    self.go_after = Some(start + r);
                }
                (Some(_), None) => {
                    unready(self, by);
                    self.go_after = Some(start);
                }
                (None, None) => {
                    // Ready due and not there (traced); here we go may
                    // come.
                    self.say(audio, &[ready], start, now);
                    self.go_after = Some(start);
                }
            }
        }
        if let (Some(stage), Line::Battle(opening)) = (self.stage.as_mut(), self.opening) {
            stage.opened = Some(said.map(|(l, _, _)| l));
            if let Some((_, until, entry)) = said {
                stage.busy = Some((until, stage.policy.priority(opening)));
                self.busy_entry = entry;
            }
        }
    }

    /// One frame of the play.
    pub fn tick<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, m: &Moment) {
        if !self.speaking() {
            return;
        }
        if !self.opened {
            self.open(audio, m.now);
        }
        // Here we go, decoded since: where it still fits after ready.
        if let (Some(after), Some(first)) = (self.go_after, self.first_note) {
            let by = self.timing.at(first) - GO_BEFORE;
            let go = Line::HereWeGo;
            match self.length(audio, go) {
                Some(g) => {
                    let at = by - g;
                    let start = after.max(m.now + LEAD);
                    if at >= start {
                        self.say(audio, &[go], at, m.now);
                    } else {
                        self.drop_entry(raised(m.now, &[go]), Reason::NoRoom { start, by });
                    }
                    self.go_after = None;
                }
                // Never decoded in time: not tried (no entry).
                None if m.now + LEAD >= by => self.go_after = None,
                None => {}
            }
        }
        // A stage leaves a play's routine lines out but its combo lines
        // (`battle-voice-v1`, [`Announcer::stage_combo`]) and the lines
        // of the play's end (`battle-voice-v2`, kept here until the
        // frame's battle moments are told, [`Announcer::stage_play_end`]):
        // its battle's moments speak instead ([`Announcer::battle`]).
        if self.stage.is_some() {
            if !self.ended {
                self.since += m.dt.clamp(0.0, 0.25);
            }
            let dancing = !self.ended && self.first_note.is_some_and(|f| m.song_time >= f);
            let (old, new) = (self.combo, m.combo);
            if dancing {
                let line = self.combo_due(old, new).or(
                    (old > COMBO_STOPPED_AT && new < COMBO_STOPPED_AT).then_some(Line::ComboStopped),
                );
                if let Some(line) = line {
                    self.stage_combo(audio, line, m.now);
                }
            }
            self.combo = m.combo;
            self.lives = m.lives;
            if m.ended
                && !self.ended
                && let Some(stage) = self.stage.as_mut()
            {
                stage.ending = Some((m.failed, m.full_combo));
            }
            self.ended |= m.ended;
            return;
        }
        if !self.ended {
            self.since += m.dt.clamp(0.0, 0.25);
        }
        let dancing = !self.ended && !m.outro && self.first_note.is_some_and(|f| m.song_time >= f);
        if dancing {
            // A battery gauge's life lost (ours): the last one left said
            // whatever the gate (once a play, and the one that matters),
            // the others behind it; the life that fails the play is the
            // fail's line. It takes the frame from `combo stopped`.
            let mut lost = false;
            if let (Some(old), Some(new)) = (self.lives, m.lives)
                && new < old
                && new > 0
            {
                lost = true;
                if new == 1 {
                    if self.say(audio, &[Line::LastLife], m.now + LEAD, m.now) {
                        self.since = 0.0;
                    }
                } else {
                    self.gated(audio, &[Line::LifeLost], COMBO_GAP, m.now);
                }
            }
            // The combo reaching a count the pack has a line for, or
            // crossing a hundred, one line a frame; a combo of more than
            // 50 broken.
            let (old, new) = (self.combo, m.combo);
            if lost {
            } else if let Some(line) = self.combo_due(old, new) {
                self.gated(audio, &[line], COMBO_GAP, m.now);
            } else if old > COMBO_STOPPED_AT && new < COMBO_STOPPED_AT {
                self.gated(audio, &[Line::ComboStopped], COMBO_GAP, m.now);
            }
            if self.since >= COMMENT_GAP && !m.ended {
                let life = if m.life >= 1.0 {
                    Line::CommentHot
                } else if m.danger {
                    Line::CommentDanger
                } else {
                    Line::CommentGood
                };
                // On a battery gauge `oni` (5.1's in courses), else the
                // life's line.
                let both = [Line::CommentOni, life];
                let oni = m.lives.is_some();
                let lines = if oni { &both[..] } else { &both[1..] };
                let held = self.voice.as_ref().map(|v| v.borrow().held());
                let tried = held.map(|h| (oni, life, h));
                if tried != self.unsaid {
                    if self.say(audio, lines, m.now + LEAD, m.now) {
                        self.since = 0.0;
                        self.unsaid = None;
                    } else {
                        self.unsaid = tried;
                    }
                }
            }
        }
        self.combo = m.combo;
        self.lives = m.lives;
        if m.ended && !self.ended {
            self.ended = true;
            let at = m.now + LEAD;
            if m.failed {
                self.say(audio, &[Line::Failed], at, m.now);
                return;
            }
            // The full combo kept as the last note is judged (ours, the
            // moment DDR says it: its kind's line, else the plain one),
            // then cleared once it has been said.
            let full = full_combo_line(m.full_combo);
            let mut cleared = at;
            if let Some(line) = full {
                let len = self.length(audio, line);
                if self.say(audio, &[line], at, m.now) {
                    cleared += len.unwrap_or(0.0);
                }
            }
            self.say(audio, &[Line::Cleared], cleared, m.now);
        }
    }

    /// The results' line as they open, by 5.1's precedence with ours in
    /// it (a quit's own line alone; a first clear; a new record after an
    /// earlier play; the full combo; the grade; a first play's record
    /// only where nothing else speaks), and `evaluation cheer`
    /// [`CHEER_DELAY`] later for AA or better. `combo_w4`: the ruleset
    /// keeps the combo on the fourth judgment (a plain full combo is
    /// then W4's).
    pub fn results<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        now: f64,
        r: &Ending,
        grades: &GradeTable,
        combo_w4: bool,
    ) {
        if !self.speaking() {
            return;
        }
        let at = now + LEAD;
        // A stage's results: a quit's own line; the rest is the battle's,
        // once the room has confirmed the stage ([`Announcer::stage_results`]).
        if self.stage.is_some() {
            if r.quit {
                self.say(audio, &[Line::Quit], at, now);
            }
            return;
        }
        let lines = results_lines(self.prior, r, grades, combo_w4);
        if lines.is_empty() {
            return;
        }
        let spoke = self.say(audio, &lines, at, now);
        if spoke && cheers(r, grades) {
            self.say(audio, &[Line::Cheer], at + CHEER_DELAY, now);
        }
    }
}

impl<B> Announcer<B> {
    /// A stage's battle `event` at `now` (audio clock): its line (or what
    /// speaks in its place) said at once where the policy lets it, else
    /// passed over, never delayed. The line said, if one was.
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
        if !self.speaking() {
            return None;
        }
        let at = now + LEAD;
        let stage = self.stage.as_ref()?;
        let mut entry = raised(now, &[Line::Battle(event)]);
        entry.priority = Some(stage.policy.priority(event));
        entry.until = by;
        let Some(start) = stage.start(event, at) else {
            let priority = stage.busy.map_or(0, |(_, p)| p);
            let by = self.busy_entry;
            self.drop_entry(entry, Reason::Outranked { by, priority });
            return None;
        };
        if let Some(by) = by.filter(|&by| start >= by) {
            let behind = (start > at).then_some(self.busy_entry).flatten();
            self.drop_entry(
                entry,
                Reason::WindowPassed {
                    until: by,
                    free_at: start,
                    behind,
                },
            );
            return None;
        }
        self.speak_battle(audio, event, at, start, entry)
    }

    /// A stage's battle `event` that never talks over a line being said
    /// (a step's, `battle-voice-v1`), its moment `now` (audio clock): said
    /// at once, or at the end of the line being said where that is within
    /// [`battle::VoicePolicy::step_window`] of it, else passed over. The
    /// line said, if one was.
    pub fn battle_patient<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        event: Battle,
        now: f64,
    ) -> Option<Line> {
        if !self.speaking() {
            return None;
        }
        let at = now + LEAD;
        let stage = self.stage.as_mut()?;
        // Its moment has come: no longer a line due over the combo lines.
        stage.due.retain(|&d| d > now + stage.policy.step_window);
        let start = stage.after_busy(at);
        let until = at + stage.policy.step_window;
        let mut entry = raised(now, &[Line::Battle(event)]);
        entry.priority = Some(stage.policy.priority(event));
        entry.until = Some(until);
        if start > until {
            let behind = self.busy_entry;
            self.drop_entry(
                entry,
                Reason::WindowPassed {
                    until,
                    free_at: start,
                    behind,
                },
            );
            return None;
        }
        self.speak_battle(audio, event, at, start, entry)
    }

    /// Says `event`'s line at `start` (audio clock; due at `at`, waiting
    /// behind the line being said until then), the voice busy with it
    /// until its end; its moment `entry`.
    fn speak_battle<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        event: Battle,
        at: f64,
        start: f64,
        mut entry: Entry,
    ) -> Option<Line> {
        let stage = self.stage.as_ref()?;
        let priority = stage.policy.priority(event);
        let line = Line::Battle(event);
        let length = self.length(audio, line).unwrap_or(0.0);
        if start > at {
            entry.steps.push(Step::Waited {
                at,
                behind: self.busy_entry,
                until: entry.until,
            });
        }
        let said = self.say_found(audio, &[line], start, entry)?;
        let id = self.said_entry();
        if let Some(stage) = self.stage.as_mut() {
            stage.busy = Some((start + length, priority));
            self.busy_entry = id;
            // The stage's outcome for the player, said: cleared and
            // failed do not follow it ([`Announcer::stage_play_end`]).
            if priority >= stage.policy.priority(Battle::Eliminated) {
                stage.outcome_said = true;
                self.outcome_entry = id;
            }
        }
        Some(said)
    }

    /// A stage's battle line known to be due at audio time `at` (a step
    /// decided ahead of its boundary): no combo line is begun that would
    /// still speak then.
    pub fn battle_due(&mut self, at: f64) {
        if let Some(stage) = self.stage.as_mut() {
            stage.due.push(at);
        }
    }

    /// A stage's combo `line` due at `now` (audio clock), under
    /// `battle-voice-v1`: kept to 5.1's gap between combo lines
    /// ([`COMBO_GAP`]); said at once where nothing speaks, else at the end
    /// of what does where that is within
    /// [`battle::VoicePolicy::combo_window`]; dropped where it would be
    /// later, or where a battle line is due before it would be over.
    fn stage_combo<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, line: Line, now: f64) {
        let mut entry = raised(now, &[line]);
        entry.priority = Some(battle::COMBO_PRIORITY);
        if self.since < COMBO_GAP {
            let until = now + (COMBO_GAP - self.since);
            let family = SHARED_GAP.into();
            self.drop_entry(entry, Reason::Cooldown { family, until });
            return;
        }
        let at = now + LEAD;
        let Some(stage) = self.stage.as_ref() else {
            return;
        };
        let start = stage.after_busy(at);
        let length = self.length(audio, line).unwrap_or(0.0);
        let until = at + stage.policy.combo_window;
        entry.until = Some(until);
        if start > until {
            let behind = self.busy_entry;
            self.drop_entry(
                entry,
                Reason::WindowPassed {
                    until,
                    free_at: start,
                    behind,
                },
            );
            return;
        }
        if let Some(due) = stage.first_due(start, start + length) {
            self.drop_entry(entry, Reason::DueOver { due });
            return;
        }
        if start > at {
            entry.steps.push(Step::Waited {
                at,
                behind: self.busy_entry,
                until: Some(until),
            });
        }
        if self.say_found(audio, &[line], start, entry).is_some() {
            self.since = 0.0;
            let id = self.said_entry();
            if let Some(stage) = self.stage.as_mut() {
                stage.busy = Some((start + length, battle::COMBO_PRIORITY));
                self.busy_entry = id;
            }
        }
    }

    /// The lines of the player's own play's end in a stage, under
    /// `battle-voice-v2`, at `now` (audio clock), once the frame's battle
    /// moments are told ([`Announcer::battle`]): failed, or the full
    /// combo's line and cleared after it, as a single play says them, but
    /// below every battle line: said at once where nothing speaks, else
    /// at the end of what does where that is within
    /// [`battle::VoicePolicy::end_window`]; dropped where they would be
    /// later, or where a battle line is due before they would be over
    /// (cleared alone then goes: the full combo's is said where it fits
    /// by itself). Cleared and failed are not said where a line already
    /// said the stage's outcome for the player (out of it, with `battle
    /// eliminated` or failed in its place; the win): that line wins. Nor
    /// (`battle-voice-v3`) where the voice has a line the stage's results
    /// will say of its outcome ([`Announcer::results_say`]). The outcome
    /// is not known yet as the last note is judged, so the voice must
    /// have a line for it whichever way it goes: the stage's own end for
    /// a player still in (won, drawn, not won), or on the match's last
    /// stage the match's; a voice with only some of them could have none
    /// for this player, and keeps the routine line. The full combo's line
    /// is said either way.
    pub fn stage_play_end<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A, now: f64) {
        let Some((failed, full, outcome_said, ranked, last)) =
            self.stage.as_mut().and_then(|stage| {
                let (failed, full) = stage.ending.take()?;
                Some((failed, full, stage.outcome_said, stage.ranked, stage.last))
            })
        else {
            return;
        };
        if !self.speaking() {
            return;
        }
        let has = |events: [Battle; 3]| {
            events
                .into_iter()
                .all(|e| self.length(audio, Line::Battle(e)).is_some())
        };
        let outcome_follows = (last
            && has([Battle::MatchWon, Battle::MatchDrawn, Battle::MatchNotWon]))
            || (ranked
                && !failed
                && has([Battle::StageWon, Battle::StageDrawn, Battle::StageNotWon]));
        let outcome_said = outcome_said || outcome_follows;
        let mut lines = Vec::new();
        if failed {
            lines.push(Line::Failed);
        } else {
            lines.extend(full_combo_line(full));
            lines.push(Line::Cleared);
        }
        let at = now + LEAD;
        let (mut start, until) = match self.stage.as_ref() {
            Some(stage) => (stage.after_busy(at), at + stage.policy.end_window),
            None => return,
        };
        // Late by how long the line being said goes on (cleared after
        // the full combo's line is not late for it).
        let late = start > until;
        let (free_at, behind) = (start, self.busy_entry);
        // The outcome told: by the line that said it, else (it follows)
        // by the results.
        let told = self.outcome_entry;
        for line in lines {
            let routine_end = matches!(line, Line::Cleared | Line::Failed);
            let length = self.length(audio, line).unwrap_or(0.0);
            let Some(stage) = self.stage.as_ref() else {
                return;
            };
            let mut entry = raised(now, &[line]);
            entry.priority = Some(battle::COMBO_PRIORITY);
            entry.until = Some(until);
            let due = stage.first_due(start, start + length);
            if (routine_end && outcome_said) || late || due.is_some() {
                // What the pack has no sound for is no line passed over
                // (nor tried: no entry).
                if self.length(audio, line).is_none() {
                    continue;
                }
                let reason = if routine_end && outcome_said {
                    Reason::OutcomeTold { by: told }
                } else if late {
                    Reason::WindowPassed {
                        until,
                        free_at,
                        behind,
                    }
                } else {
                    Reason::DueOver {
                        due: due.unwrap_or(start),
                    }
                };
                self.drop_entry(entry, reason);
                continue;
            }
            if start > at {
                entry.steps.push(Step::Waited {
                    at,
                    behind: self.busy_entry,
                    until: Some(until),
                });
            }
            if self.say_found(audio, &[line], start, entry).is_some() {
                start += length;
                let id = self.said_entry();
                if let Some(stage) = self.stage.as_mut() {
                    stage.busy = Some((start, battle::COMBO_PRIORITY));
                    self.busy_entry = id;
                }
            }
        }
    }

    /// A stage's end as its results will tell it (`crate::battle::Battle::
    /// end_event`), kept until the room has confirmed it.
    pub fn stage_end(&mut self, event: Option<Battle>) {
        if let Some(stage) = self.stage.as_mut() {
            stage.end = event;
        }
    }

    /// The stage's results' line once the room has confirmed it, at `now`
    /// (audio clock): on a match's last stage the match's `ending` (where
    /// the pack has it: one outcome, never two stacked), else the stage's
    /// end kept. The line said, if one was.
    pub fn stage_results<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        now: f64,
        ending: Option<Battle>,
    ) -> Option<Line> {
        let end = self.stage.as_mut()?.end.take();
        if !self.speaking() {
            return None;
        }
        let lines: Vec<Line> = ending.into_iter().chain(end).map(Line::Battle).collect();
        if lines.is_empty() {
            return None;
        }
        // Never over a line of the play's end still being said (its
        // cleared): at its end, as a battle line after a combo line.
        let at = now + LEAD;
        let start = match self.stage.as_ref().and_then(|s| s.busy) {
            Some((until, battle::COMBO_PRIORITY)) if at < until => until,
            _ => at,
        };
        let mut entry = raised(now, &lines);
        entry.priority = self.stage.as_ref().map(|s| match lines[0] {
            Line::Battle(e) => s.policy.priority(e),
            _ => battle::COMBO_PRIORITY,
        });
        if start > at {
            entry.steps.push(Step::Waited {
                at,
                behind: self.busy_entry,
                until: None,
            });
        }
        self.say_found(audio, &lines, start, entry)
    }
}

/// A moment raised at `now` (audio clock) for `lines`, by the first's
/// folder (none: an empty name).
fn raised(now: f64, lines: &[Line]) -> Entry {
    Entry::raised(now, lines.first().map(|l| l.folder()).unwrap_or_default())
}

/// The line of the full combo kept as a play's last note is judged: its
/// kind's (which falls back to the plain one), none without one.
fn full_combo_line(full: FullCombo) -> Option<Line> {
    match full {
        FullCombo::MarvelousFC => Some(Line::FullComboW(1)),
        FullCombo::PerfectFC => Some(Line::FullComboW(2)),
        FullCombo::GreatFC => Some(Line::FullComboW(3)),
        FullCombo::FC => Some(Line::FullCombo),
        FullCombo::None => None,
    }
}

/// The results' lines for `r`, in the order [`Announcer::results`] tries
/// them (the first it has a sound for speaks): a quit's own line alone;
/// a first clear; a new record after an earlier play; the full combo;
/// the grade; a first play's record. `prior`: what the history said
/// before the play (`None`: nothing to tell records from).
pub fn results_lines(
    prior: Option<Prior>,
    r: &Ending,
    grades: &GradeTable,
    combo_w4: bool,
) -> Vec<Line> {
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
            FullCombo::FC if combo_w4 => Some(4),
            _ => None,
        };
        lines.extend(w.map(Line::EvaluationFullCombo));
    }
    lines.extend(old_grade(grades, r.grade, r.failed).map(Line::Grade));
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
            old_grade(grades, r.grade, r.failed),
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
    if grades.rule == Some(ddi_engine::rules::GradeRule::Ddi) {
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
