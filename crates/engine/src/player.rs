//! The orchestrator: clock + judge + rules → frames and results.

use ddi_chart::{Layout, Note, NoteKind, Song, TimingMap};
use ddi_platform::{ClockSample, HostTime};
use serde::{Deserialize, Serialize};

use crate::appearance::Appearance;
use crate::battle::{HAZARD_INDEX_BASE, Hazard, HazardError, HazardHit, HazardJudge};
use crate::clock::{ClockOptions, SongClock};
use crate::cover::{COVER_LABEL_SECONDS, CoverChange, CoverView, LaneCover};
use std::collections::VecDeque;

use crate::frame::{
    Frame, HoldFlash, HoldJudgements, HoldKind, HoldPlace, JudgementFlash, NoteSprite,
    ReceptorState, SkinEvent, SkinEventKind, SpriteKind,
};
use crate::history::{LoggedHazard, LoggedInput, PlayLog};
use crate::input::InputEvent;
use crate::judge::{HoldOutcomes, Judge, JudgeEvent, JudgeEventKind, JudgedNote, NoteState};
use crate::ladder::{ADAPTIVE, AdaptiveRule, Step};
use crate::rules::ddi::{self, DdiResult, Lamp};
use crate::rules::ddi_hint::{Breaker, Course};
use crate::rules::ddr::{DdrClear, flare_points};
use crate::rules::ffr::FfrResult;
use crate::rules::{
    EmptyPress, FailPolicy, FullCombo, Judgement, LifeType, Ruleset, ScoreCtx, ScoreView, Tally,
};
use crate::scroll::{ScrollAction, ScrollOptions, ScrollState};
use crate::transform::{self, TransformOptions};

/// Default [`Frame::visible_range`], in arrow heights.
pub const DEFAULT_VISIBLE_RANGE: f32 = 12.0;

/// A quit play's grade, in place of a letter ([`Results::quit`]).
pub const QUIT_GRADE: &str = "QUIT";

/// The most notes a frame reserves room for at once.
const NOTES_RESERVED: usize = 256;

/// Seconds a judgement or receptor flash is reported in frames.
const FLASH_SECONDS: f32 = 1.0;

/// Silence after the last note before the play finishes (public since
/// round S7b: the announcer studio's bound for a play's end line reads
/// it).
pub const END_MARGIN: f64 = 1.0;
/// Seconds what is judged by time alone (misses, mines passed, holds kept
/// or dropped) lags the clock in a live play ([`Player::update`]). Edges
/// reach the player late: a key or touch carries the time it happened,
/// while a frame updates at the time the frame began, and the browser
/// hands over an edge that happened during the last frame's work after
/// that frame's update (a frame or less, 7–17 ms); an output latency the
/// audio clock reports anew moves the heard time back by its step (8 ms
/// seen). An edge up to this late is judged at its own time, before the
/// time-judged events after it; only those events (a miss, a hold kept)
/// are reported this much later. Later edges count as happening at the
/// time judged ([`Results::late_edges`]). Replays feed judged times and
/// do not depend on it.
pub const JUDGE_LAG: f64 = 0.03;
/// Skin events kept for the renderer to catch up on.
const SKIN_EVENTS: usize = 256;
/// `[Player] BrightGhostComboThreshold` (`Themes/_fallback/metrics.ini`):
/// above this combo explosions are bright.
const BRIGHT_COMBO: u32 = 100;
/// Seconds the arrows still to come are hidden after a shock is stepped
/// on. DDR hides them "for a short time" (RemyWiki's DDR glossary), "a
/// few frames" (Rhythmic Keystrokes); no measured figure is published,
/// so this is an estimate (research note `rules-ddr-itg-dwi`).
pub const SHOCK_BLIND_SECONDS: f64 = 0.2;

/// While a lane is locked (DDI's, `rules::ddi::LANE_LOCK`) its mine's hit
/// effect is set off again this often, song seconds, so the receptor
/// keeps the shock for the whole lock ([`Player::set_lock_effect`]).
pub const LOCK_EFFECT_PERIOD: f64 = 0.25;

#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayOptions {
    pub scroll: ScrollOptions,
    /// Turn and Cut, applied to the chart before judging.
    pub transform: TransformOptions,
    /// Hidden / Sudden / Stealth; drawn only.
    pub appearance: Appearance,
    /// The lane covers as the play starts (Sudden+, Hidden+); drawn only,
    /// changed during play ([`Player::set_cover`]).
    pub cover: LaneCover,
    /// Fixes the Shuffle permutation, so a play can be reproduced.
    pub seed: u64,
    pub clock: ClockOptions,
    /// Arrow heights above the receptor to include in frames.
    pub visible_range: f32,
    /// Draw a note exactly on the receptor in the frame whose presentation
    /// time is closest to the note's arrival (within half a frame), so the
    /// landing is a crisp single-frame event instead of straddling two
    /// frames. Judging is unaffected.
    pub receptor_snap: bool,
}

impl Default for PlayOptions {
    fn default() -> PlayOptions {
        PlayOptions {
            scroll: ScrollOptions::default(),
            transform: TransformOptions::default(),
            appearance: Appearance::Visible,
            cover: LaneCover::default(),
            seed: 0,
            clock: ClockOptions::default(),
            visible_range: DEFAULT_VISIBLE_RANGE,
            receptor_snap: true,
        }
    }
}

/// End-of-play summary.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Results {
    /// Counts per judgement (per row when the ruleset is per-row) and
    /// hold/mine/boo totals.
    pub tally: Tally,
    pub max_combo: u32,
    pub score: ScoreView,
    pub grade: String,
    pub full_combo: FullCombo,
    pub failed: bool,
    /// The player quit: the play was judged to the quit, the notes left
    /// unjudged, and finished there, graded QUIT ([`Player::quit_at`]).
    #[serde(default)]
    pub quit: bool,
    /// Hits early by more than the ruleset's dead zone
    /// ([`JudgeTable::fast_slow`](crate::rules::JudgeTable::fast_slow)).
    pub fast: u32,
    /// Hits late by more than the dead zone.
    pub slow: u32,
    /// Hits counted in the mean and deviation (every hit, fast, slow or
    /// neither).
    #[serde(default)]
    pub hits: u32,
    /// Edges that reached the play later than it had judged by time
    /// ([`JUDGE_LAG`]) and were judged at that later time: should stay 0.
    #[serde(default)]
    pub late_edges: u32,
    /// Mean of hit deltas in seconds (0 when nothing was hit).
    pub mean_delta: f64,
    /// Population standard deviation of hit deltas.
    pub stddev_delta: f64,
    /// The chart transforms played.
    pub transform: TransformOptions,
    /// `take_from[new_lane] = old_lane` of the turn played.
    pub lane_map: Vec<u8>,
    /// The play's seed, which reproduces a Shuffle.
    pub seed: u64,
    pub appearance: Appearance,
    /// The lane covers as the play ended (the last shown, if the play
    /// ended with them toggled off).
    #[serde(default)]
    pub cover: LaneCover,
    pub scroll_action: ScrollAction,
    /// Notes were removed or simplified ([`TransformOptions::is_assist`]).
    pub assist: bool,
    /// Every judgement in play order, as judged (before a per-row
    /// ruleset groups a row): what the results' panels draw (timing
    /// histogram, offsets over the song, lanes).
    #[serde(default)]
    pub timeline: Vec<Judged>,
    /// The life after each change, `[song second, life 0..=1]`, from
    /// the start of play.
    #[serde(default)]
    pub life: Vec<[f32; 2]>,
    /// The song second the gauge first said failed, whatever the fail
    /// policy made of it (a play under fail off or at the end goes on).
    #[serde(default)]
    pub gauge_failed_at: Option<f32>,
    /// The song second the play stopped before the song's end: a quit's
    /// ([`Player::quit_at`]), an immediate fail's; `None` where it ran on
    /// to the end. What the results' life graph ends at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<f32>,
    /// Under DDR A's rules, the gauge, FLARE rank and FLARE SKILL
    /// (plan `rulesets`).
    #[serde(default)]
    pub ddr: Option<DdrClear>,
    /// Under FFR's rules, its flag, total score and raw goods.
    #[serde(default)]
    pub ffr: Option<FfrResult>,
    /// A battle's shocks put into the play (`crate::battle`), stepped on
    /// and avoided; `None` where none were (every single play).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_mines: Option<BattleMines>,
    /// Under DDI's rules, its lamp (`rules::ddi`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ddi: Option<DdiResult>,
    /// The play's steps down to easier charts and up to harder ones
    /// (`crate::ladder`), in order; none in every play without a ladder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    /// Under DDI's rules, the combo as it ran and the holds let go: what
    /// the next letter's hint reads (`rules::ddi_hint`, `next-hint-v1`).
    /// Worked out as the play is scored, the same from its log; never
    /// kept with a play. `None` under the other rules, for a play staged
    /// with a combo given, and in [`Player::results_brief`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub course: Option<Course>,
    /// How the holds and rolls went, by the notes themselves
    /// ([`Judge::holds`]), the same from the play's log. Never written;
    /// `None` for a failed play (the frame it failed in may have judged
    /// notes past that instant) and in [`Player::results_brief`].
    #[serde(skip)]
    pub holds: Option<HoldOutcomes>,
}

/// A play's battle shocks ([`Results::battle_mines`]).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleMines {
    pub hit: u32,
    pub avoided: u32,
}

/// One judgement of a play ([`Results::timeline`]); a tap's offset to
/// the microsecond.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Judged {
    /// Song second it happened at.
    pub time: f32,
    /// The lane played (after a turn).
    pub lane: u8,
    pub kind: JudgeEventKind,
    /// Its note's place in the beat; `None` for a stray press, and where
    /// a record kept from before it was kept does not say.
    #[serde(default)]
    pub beat: Option<ddi_chart::Quantization>,
}

impl Results {
    /// Taps and misses per lane played: `[lane][tier]`, tiers in
    /// [`Judgement::ALL`] order (the best first, misses last).
    pub fn taps_by_lane(&self, lanes: usize) -> Vec<[u32; 6]> {
        let mut out = vec![[0; Judgement::ALL.len()]; lanes];
        for j in &self.timeline {
            if let JudgeEventKind::Tap(t, _) = j.kind
                && let Some(l) = out.get_mut(usize::from(j.lane))
            {
                l[t.index()] += 1;
            }
        }
        out
    }
}

/// Partially judged row (per-row combo grouping).
#[derive(Clone, Debug, Default)]
struct RowAcc {
    judged: u32,
    worst: Option<JudgeEvent>,
}

/// One play of one chart.
pub struct Player {
    timing: TimingMap,
    ruleset: Ruleset,
    options: PlayOptions,
    chart_assist: bool,
    /// The chart's meter ([`ScoreCtx::meter`]).
    meter: u32,
    clock: SongClock,
    judge: Judge,
    lanes: u8,
    held: Vec<bool>,
    rows: Vec<RowAcc>,
    ctx: ScoreCtx,
    started: bool,
    song_offset: f64,
    /// Edges judged later than they happened ([`Results::late_edges`]).
    late_edges: u32,
    combo: u32,
    max_combo: u32,
    tally: Tally,
    fast: u32,
    slow: u32,
    /// Early and late hits per tier ([`DdiResult::sides`]).
    sides: [[u32; 2]; 6],
    /// Under DDI, the combo as it ran and the holds let go
    /// ([`Results::course`]); `None` elsewhere, and once a combo is given
    /// rather than played (a staged play).
    course: Option<Course>,
    delta_sum: f64,
    delta_sq_sum: f64,
    delta_count: u32,
    /// The judgment shown last (its `age` unset) and the song second it
    /// was judged at: a tap's, or a Boo's where the ruleset names it.
    last_flash: Option<(JudgementFlash, f64)>,
    /// The last shock stepped on: from when to when the notes to come are
    /// hidden.
    shock_blind: Option<(f64, f64)>,
    /// Every lane's presses judged in this one ([`Player::judge_all_in`]).
    judged_lane: Option<u8>,
    /// While a press is applied with `judged_lane`: the lane pressed,
    /// where its flashes show.
    pressing: Option<u8>,
    /// Per lane `(judgement, song_time)`.
    lane_flash: Vec<Option<(Judgement, f64)>>,
    /// Per lane, a hold's or shock's outcome `(held, song_time)`, and
    /// where they show.
    hold_flash: Vec<Option<(bool, f64)>>,
    hold_place: HoldPlace,
    /// Holds' own outcomes are shown (not with ticked holds: their
    /// checkpoints are their judgement; shocks' still are).
    holds_shown: bool,
    failed: bool,
    /// The player quit ([`Player::quit_at`]).
    quit: bool,
    /// When the gauge first said failed ([`Results::gauge_failed_at`]).
    gauge_failed_at: Option<f64>,
    /// Where the play stopped before the song's end ([`Results::ended_at`]).
    ended_at: Option<f64>,
    finished: bool,
    /// Every press and release judged, at its judged time ([`Player::log`]).
    log: PlayLog,
    /// [`Results::timeline`] and [`Results::life`] as they grow.
    timeline: Vec<Judged>,
    /// Life as it changed (judged song seconds, life): in seconds as
    /// judged, never an `f32`'s, whose spacing is microseconds past 16 s
    /// (a step down's life read just after it, `life_at`); made
    /// [`Results::life`]'s pairs only there.
    life: Vec<(f64, f32)>,
    /// DDI's score as a room shows it (the sum, [`crate::rules::ScoreView::ddi`]'s
    /// `score`) as it changed (judged song seconds, sum), as `life` is
    /// kept: what a battle's checkpoint reads of a competitor's standing
    /// ([`Player::score_at`]). Empty under a ruleset without DDI's score.
    scores: Vec<(f64, i64)>,
    /// Display frame interval in seconds, for receptor snapping.
    frame_interval: f64,
    /// `take_from[new_lane] = old_lane` of the turn.
    lane_map: Vec<u8>,
    /// Displayed beat of each judged note's head and tail (they never
    /// change, and computing them is linear in the scroll segments).
    displayed: Vec<(f64, f64)>,
    /// Per note, where it and the notes before it reach ([`note_reach`]);
    /// `None` on a chart whose frames walk every note.
    reach: Option<Vec<Reach>>,
    /// The (lane, stable note index) pairs of each judged row.
    row_notes: Vec<Vec<(u8, usize)>>,
    /// Notes of each row judged so far, for explosions: in the dance game
    /// StepMania flashes a row once it is completely judged, whatever the
    /// ruleset counts (`m_bCountNotesSeparately`, `GameManager.cpp:506`).
    row_judged: Vec<u32>,
    /// The latest skin events, oldest first.
    skin_events: VecDeque<SkinEvent>,
    /// Per lane, when a locked lane's mine effect is next set off again
    /// ([`LOCK_EFFECT_PERIOD`]); infinite where none is due.
    lock_effect_next: Vec<f64>,
    /// Whether a lock repeats its mine's effect (not under reduced
    /// motion: the one effect of the hit then).
    lock_effect: bool,
    autoplay: bool,
    /// Graded as a bot's ([`Player::set_bot`]).
    bot: bool,
    next_seq: u64,
    /// The lane covers now, the song second they last changed at, and the
    /// last ones shown ([`Results::cover`]).
    cover: LaneCover,
    cover_changed: Option<f64>,
    shown_cover: LaneCover,
    /// A battle's shocks, judged apart from the chart
    /// ([`Player::add_hazards`]).
    hazards: Option<HazardJudge>,
    /// Each shock's displayed beat (`timing.displayed_beat`), as
    /// `displayed` keeps the notes': its frames read it.
    hazard_beats: Vec<f64>,
    /// The easier charts it may step down to (`crate::ladder`), the next
    /// first, and the rule ([`Player::add_rung`]); empty in every play
    /// without a ladder.
    ladder: Vec<Rung>,
    /// The harder charts it may step up to, the next first
    /// ([`Player::add_rung_up`]).
    above: Vec<Rung>,
    /// The stage's chart as it plays it (taken with the first rung), to
    /// step back up to.
    home: Option<Rung>,
    /// The song's chart it plays (the stage's).
    chart_index: usize,
    rule: AdaptiveRule,
    /// The reading horizon the boundaries are reckoned from (taken with
    /// the first rung).
    horizon: f64,
    /// The steps so far.
    steps: Vec<Step>,
    /// A step whose life ran out at this judged second, to be made once
    /// its event is applied.
    stepping: Option<f64>,
    /// The rung it plays from the last step's boundary (its place from
    /// the stage's chart: negative easier).
    level: i8,
    /// A step up whose boundary is still ahead: the place it stepped up
    /// from and the boundary (a step down before it is made from there).
    pending_up: Option<(i8, f64)>,
    /// The places whose life ran out (stepping back up to them takes
    /// [`AdaptiveRule::return_bars`]).
    ran_out: Vec<i8>,
    /// Since when (judged seconds) its life has been full with no miss
    /// and no shock stepped on; `None` while it is not.
    clean_from: Option<f64>,
    /// The taps judged in the bars a step up may still read, each with
    /// its place among the ruleset's judgments (0 the best: W0 under DDI,
    /// W1 where a ruleset has no W0).
    best_taps: Vec<(f64, u8)>,
    /// The next bar line a step up is decided at, once a ladder is set.
    next_bar: Option<ddi_chart::Tick>,
}

/// An easier chart a play may step down to, as it would play it.
#[derive(Clone, Debug)]
struct Rung {
    chart: usize,
    notes: Vec<Note>,
    meter: u32,
}

/// One note's place for [`Player::frame`]'s walk.
#[derive(Copy, Clone, Debug)]
struct Reach {
    /// The note's head: its displayed beat and its second.
    head: (f64, f64),
    /// The farthest of its head and tail and every earlier note's, each
    /// on its own.
    far: (f64, f64),
}

/// The notes' places when they are drawn in order, so that a frame need
/// not walk them all: each no lower than the note before it while the
/// scroll runs forward ([`ScrollState::runs_forward`]). `None` where a
/// note can be drawn out of that order (a `#SCROLLS` running back, a
/// note with a speed of its own).
fn note_reach(notes: &[JudgedNote], displayed: &[(f64, f64)]) -> Option<Vec<Reach>> {
    // Notes a step down took away are never drawn: they keep the place
    // of the note before them.
    let drawn: Vec<(&JudgedNote, &(f64, f64))> = notes
        .iter()
        .zip(displayed)
        .filter(|(n, _)| n.state != NoteState::Removed)
        .collect();
    let in_order = drawn.windows(2).all(|w| {
        let ((a, da), (b, db)) = (w[0], w[1]);
        a.note.tick <= b.note.tick && a.seconds <= b.seconds && da.0 <= db.0
    }) && drawn
        .iter()
        .all(|(n, d)| n.note.speed_mul.is_none() && n.seconds <= n.end_seconds && d.0 <= d.1);
    in_order.then(|| {
        let mut far = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut head = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        notes
            .iter()
            .zip(displayed)
            .map(|(n, d)| {
                if n.state != NoteState::Removed {
                    far = (far.0.max(d.1), far.1.max(n.end_seconds));
                    head = (d.0, n.seconds);
                }
                Reach { head, far }
            })
            .collect()
    })
}

impl Player {
    /// Sets up a play of `song.charts[chart_index]` with the chart
    /// transformed by `options.transform`.
    ///
    /// # Panics
    /// If `chart_index` is out of range.
    pub fn new(
        song: &Song,
        chart_index: usize,
        mut ruleset: Ruleset,
        options: PlayOptions,
    ) -> Player {
        let chart = &song.charts[chart_index];
        // DDI's windows are in real seconds: song seconds at the rate.
        if ruleset.is_ddi() {
            ddi::at_rate(&mut ruleset.judge, options.clock.rate);
        }
        let timing = chart.timing(song).clone();
        let chart_lanes = chart
            .notes
            .iter()
            .map(|n| usize::from(n.lane) + 1)
            .max()
            .unwrap_or(0);
        let layout = song
            .layout_of(chart)
            .unwrap_or_else(|| Layout::generic(chart_lanes));
        let mut transformed =
            transform::apply(&chart.notes, &layout, &options.transform, options.seed);
        if ruleset.judge.shock_rows {
            shock_rows(&mut transformed.notes, layout.lane_count().max(chart_lanes));
        }
        if ruleset.judge.taps_only {
            taps_only(&mut transformed.notes);
        }
        let mut judge = Judge::new(&transformed.notes, &timing, ruleset.judge.clone());
        // Every stray press counts, in a lane without notes too.
        if matches!(
            ruleset.judge.empty_press,
            EmptyPress::Boo | EmptyPress::BooFromFirstNote | EmptyPress::Guarded { .. }
        ) {
            judge = judge.with_lanes(layout.lane_count().max(chart_lanes));
        }
        let lanes = layout
            .lane_count()
            .max(chart_lanes)
            .max(judge.lane_count())
            .min(usize::from(u8::MAX)) as u8;
        let ruleset = ruleset.fresh();
        // StepMania's `HoldJudgment`: one a column in the dance game, none
        // in the pump game (`HoldJudgmentYStandard` −99999 there), and
        // for shocks only with ticked holds (their checkpoints are judged
        // instead); Dancing☆Onigiri shows its freeze judgement beside
        // the tap judgement.
        let holds_shown = !ruleset.judge.hold.is_ticked();
        let hold_place = if layout.id.starts_with("pump") {
            HoldPlace::None
        } else if ruleset.is_danoni() {
            HoldPlace::Centre
        } else {
            HoldPlace::Lanes
        };
        let mut player = Player {
            chart_assist: chart
                .derivation
                .as_ref()
                .is_some_and(ddi_chart::simplify::Derivation::assisted),
            meter: chart.meter,
            timing,
            clock: SongClock::new(options.clock),
            options,
            lanes,
            held: vec![false; usize::from(lanes)],
            rows: Vec::new(),
            ctx: ScoreCtx::default(),
            started: false,
            song_offset: 0.0,
            late_edges: 0,
            combo: 0,
            max_combo: 0,
            tally: Tally::default(),
            fast: 0,
            slow: 0,
            sides: [[0; 2]; 6],
            course: None,
            delta_sum: 0.0,
            delta_sq_sum: 0.0,
            delta_count: 0,
            last_flash: None,
            shock_blind: None,
            judged_lane: None,
            pressing: None,
            lane_flash: vec![None; usize::from(lanes)],
            hold_flash: vec![None; usize::from(lanes)],
            hold_place,
            holds_shown,
            failed: false,
            quit: false,
            gauge_failed_at: None,
            ended_at: None,
            finished: false,
            log: PlayLog::default(),
            timeline: Vec::new(),
            life: Vec::new(),
            scores: Vec::new(),
            frame_interval: 1.0 / 60.0,
            lane_map: transformed.take_from,
            displayed: Vec::new(),
            reach: None,
            row_notes: Vec::new(),
            row_judged: Vec::new(),
            skin_events: VecDeque::new(),
            lock_effect_next: Vec::new(),
            lock_effect: true,
            autoplay: false,
            bot: false,
            next_seq: 0,
            cover: options.cover,
            cover_changed: None,
            shown_cover: options.cover,
            hazards: None,
            hazard_beats: Vec::new(),
            ladder: Vec::new(),
            above: Vec::new(),
            home: None,
            chart_index,
            rule: ADAPTIVE,
            horizon: 0.0,
            steps: Vec::new(),
            stepping: None,
            level: 0,
            pending_up: None,
            ran_out: Vec::new(),
            clean_from: None,
            best_taps: Vec::new(),
            next_bar: None,
            judge,
            ruleset,
        };
        player.row_notes = vec![Vec::new(); player.judge.rows().len()];
        for (index, n) in player.judge.notes().iter().enumerate() {
            if let Some(r) = n.row {
                player.row_notes[r].push((n.note.lane, index));
            }
        }
        player.displayed = player
            .judge
            .notes()
            .iter()
            .map(|n| {
                let at = |t: ddi_chart::Tick| player.timing.displayed_beat(t.beat());
                (at(n.note.tick), at(n.note.end_tick()))
            })
            .collect();
        player.reach = note_reach(player.judge.notes(), &player.displayed);
        player.reset_counts();
        player
    }

    fn reset_counts(&mut self) {
        self.rows = vec![RowAcc::default(); self.judge.rows().len()];
        self.row_judged = vec![0; self.judge.rows().len()];
        self.ctx = self.totals();
        self.ruleset.score.begin(&self.ctx);
        self.ruleset.gauge.begin(&self.ctx);
        self.timeline.clear();
        self.course = self.ruleset.is_ddi().then(Course::new);
        self.life = vec![(self.song_offset, self.ruleset.gauge.life())];
        self.scores.clear();
    }

    /// The chart's totals as the judge has them (what the score and the
    /// gauge are given), no event's own.
    fn totals(&self) -> ScoreCtx {
        ScoreCtx {
            steps: if self.ruleset.combo.per_row {
                self.judge.row_count()
            } else {
                self.judge.judged_note_count()
            },
            holds: self.judge.hold_count(),
            mines: self.judge.mine_count(),
            shocks: self.judge.shock_count(),
            combo: 0,
            ticked: self.ruleset.judge.hold.is_ticked(),
            checkpoints: self.judge.checkpoint_count(),
            w0: false,
            meter: self.meter,
            hold_units: if self.ruleset.is_ddi() {
                self.judge
                    .notes()
                    .iter()
                    .filter(|n| n.judgeable && n.note.kind.is_long())
                    .map(|n| ddi::hold_units(n.end_seconds - n.seconds))
                    .sum()
            } else {
                0
            },
            units: 0,
        }
    }

    /// The audio was scheduled from `song_offset` seconds into the song at
    /// `start_context_time` on the audio clock. Notes before the offset are
    /// skipped.
    pub fn start(&mut self, start_context_time: f64, song_offset: f64) {
        self.clock.start(start_context_time, song_offset);
        self.started = true;
        self.song_offset = song_offset;
        self.log = PlayLog {
            start: song_offset,
            ..PlayLog::default()
        };
        if song_offset > 0.0 {
            self.judge.skip_before(song_offset);
            self.reset_counts();
        }
    }

    /// [`Player::start`] at `song_offset` of a play staged as though played
    /// from the song's start (the announcer studio's scenes,
    /// plan `announcer-studio`, step 4): `past`, lane edges at
    /// judged song seconds in time order (`autoplay::edges`), is judged at
    /// once up to `song_offset`, so the tally, the combo, the life, the
    /// lives and the score are what those presses made them; the combo is
    /// then at least `combo` (one past what the chart's notes before
    /// `song_offset` can make, given). Presentation only: such a play is
    /// never kept. Edges at or after `song_offset` are the live play's.
    pub fn start_staged(
        &mut self,
        start_context_time: f64,
        song_offset: f64,
        past: &[(f64, u8, bool)],
        combo: u32,
    ) {
        self.started = true;
        self.song_offset = 0.0;
        self.log = PlayLog::default();
        let song_offset = song_offset.max(0.0);
        for &(t, lane, pressed) in past.iter().filter(|e| e.0 < song_offset) {
            self.update_at(t);
            self.input_at(lane, pressed, t);
        }
        self.update_at(song_offset);
        self.clock.start(start_context_time, song_offset);
        self.song_offset = song_offset;
        self.log.start = song_offset;
        if !self.failed {
            // A combo given is no combo played: the next letter's hint
            // has no course to read.
            if combo > self.combo {
                self.course = None;
            }
            self.combo = self.combo.max(combo);
            self.max_combo = self.max_combo.max(self.combo);
            self.ctx.combo = self.combo;
            // A combo given, not played: the score's combo part counts on
            // from it (`ddi::DdiScore::restep`).
            self.ruleset.score.restep(&self.ctx);
            self.note_score(song_offset);
        }
    }

    pub fn clock_sample(&mut self, s: ClockSample) {
        self.clock.update(s);
    }

    pub fn clock(&self) -> &SongClock {
        &self.clock
    }

    /// Replace the calibration offsets and rate mid-play (used by the
    /// calibration flow to apply a measured correction and keep measuring).
    pub fn set_clock_options(&mut self, options: crate::clock::ClockOptions) {
        self.clock.set_options(options);
    }

    /// Tell the player how long a display frame lasts (seconds); drives
    /// receptor snapping.
    pub fn set_frame_interval(&mut self, seconds: f64) {
        if seconds.is_finite() && seconds > 0.0 {
            self.frame_interval = seconds;
        }
    }

    pub fn judge(&self) -> &Judge {
        &self.judge
    }

    pub fn ruleset(&self) -> &Ruleset {
        &self.ruleset
    }

    pub fn options(&self) -> &PlayOptions {
        &self.options
    }

    pub fn timing(&self) -> &TimingMap {
        &self.timing
    }

    pub fn lanes(&self) -> u8 {
        self.lanes
    }

    /// `take_from[new_lane] = old_lane` of the turn played.
    pub fn lane_map(&self) -> &[u8] {
        &self.lane_map
    }

    pub fn started(&self) -> bool {
        self.started
    }

    pub fn finished(&self) -> bool {
        self.finished
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    /// When the gauge first said failed (judged song seconds), whatever
    /// the fail policy did then ([`Results::gauge_failed_at`]).
    pub fn gauge_failed_at(&self) -> Option<f64> {
        self.gauge_failed_at
    }

    /// The fail policy from now on: a battle's confirmed winner plays on
    /// to the song's end whatever its gauge does (`FailPolicy::Off`). A
    /// fail that happened stays.
    pub fn set_fail(&mut self, fail: FailPolicy) {
        self.ruleset.fail = fail;
    }

    pub fn combo(&self) -> u32 {
        self.combo
    }

    pub fn max_combo(&self) -> u32 {
        self.max_combo
    }

    pub fn tally(&self) -> &Tally {
        &self.tally
    }

    /// Chart totals fed to the score and gauge.
    pub fn score_ctx(&self) -> ScoreCtx {
        self.ctx
    }

    /// Song second after which the play finishes: last note end + 1 s
    /// (later while a hold's or shock's outcome still shows,
    /// [`Player::end_time`]).
    pub fn song_end_time(&self) -> f64 {
        self.judge.last_end_seconds().unwrap_or(self.song_offset) + END_MARGIN
    }

    /// When the play finishes as far as is known now: at
    /// [`Player::song_end_time`], or once the last O.K. or N.G. has been
    /// shown, so the last hold's outcome is not cut short (StepMania keeps
    /// drawing judgements through its out transition).
    pub fn end_time(&self) -> f64 {
        self.song_end_time().max(self.flashes_end())
    }

    /// When the holds' and shocks' outcomes shown so far are over.
    fn flashes_end(&self) -> f64 {
        self.hold_flash
            .iter()
            .flatten()
            .map(|&(held, at)| at + f64::from(self.hold_place.seconds(held)))
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// Heard song time of a host timestamp, shifted by the judge offset: a
    /// positive offset means the notes are expected later, so the press
    /// counts as earlier (see [`crate::rules::JudgeTable::judge_offset`]).
    pub fn judge_time(&self, host: HostTime) -> f64 {
        self.clock.song_time_at_host(host) - self.ruleset.judge.judge_offset
    }

    /// Judges a press in any lane as one in `lane` (calibration by ear:
    /// any key for the one lane), while the receptors show the lane really
    /// pressed. `None`: each lane its own.
    pub fn judge_all_in(&mut self, lane: Option<u8>) {
        self.judged_lane = lane.filter(|&l| usize::from(l) < self.held.len());
    }

    /// The presses and releases judged so far, at the song time each was
    /// judged at ([`Player::input`]), and where the play started: what
    /// [`crate::history::replay`] judges again. Every edge that reached a
    /// started play before it ended is there, also those it ignored (a
    /// lane it does not have, a key already down). Not under
    /// [`Player::judge_all_in`], which a replay does not know.
    pub fn log(&self) -> &PlayLog {
        &self.log
    }

    /// The lane covers now.
    pub fn cover(&self) -> LaneCover {
        self.cover
    }

    /// Changes the lane covers at host time `host` (a key during play):
    /// drawn from the next frame, kept in the log at the song second it
    /// is judged at. Nothing judged changes.
    pub fn set_cover(&mut self, cover: LaneCover, host: HostTime) {
        let t = self.judge_time(host);
        self.set_cover_at(cover, t);
    }

    /// [`Player::set_cover`] at a judged song second (what a replay
    /// feeds). Ignored before the start, after the end, or when nothing
    /// changes.
    pub fn set_cover_at(&mut self, cover: LaneCover, song_time: f64) {
        if !self.started || self.finished || !song_time.is_finite() || cover == self.cover {
            return;
        }
        let time = to_microsecond(song_time);
        self.cover = cover;
        self.cover_changed = Some(time);
        if cover.is_on() {
            self.shown_cover = cover;
        }
        self.log.covers.push(CoverChange { time, cover });
    }

    /// A battle's attack policy changed at a judged song second (a key
    /// during a stage's play): kept in the log ([`PlayLog::policies`]) so
    /// the stage judged again from it launches its attacks alike. The
    /// number is the battle's own; nothing judged changes. Ignored before
    /// the start or after the end. The second it was kept at: never
    /// before the time the play was last judged at, as an edge's.
    pub fn set_policy_at(&mut self, policy: u8, song_time: f64) -> Option<f64> {
        if !self.started || self.finished || !song_time.is_finite() {
            return None;
        }
        let judged = self.judge.last_time().unwrap_or(f64::NEG_INFINITY);
        let time = to_microsecond(song_time.max(judged));
        self.log
            .policies
            .push(crate::history::PolicyChange { time, policy });
        Some(time)
    }

    /// Feeds a lane edge. Returns the per-note judge events it caused.
    ///
    /// It is judged at its heard song time, to the microsecond (what the
    /// log keeps exactly), and never before the time the play was last
    /// judged at: judging only moves forward ([`Judge::update`]). Updates
    /// judge [`JUDGE_LAG`] behind the clock, so an edge that reaches the
    /// player up to that late is judged at its own time; a later one
    /// counts as happening at the time judged ([`Results::late_edges`]).
    pub fn input(&mut self, ev: InputEvent) -> Vec<JudgeEvent> {
        if !self.started || self.finished {
            return Vec::new();
        }
        let t = self.judge_time(ev.host_time);
        self.input_at(ev.lane, ev.pressed, t)
    }

    /// Puts a battle's shocks into the play (`crate::battle`): judged
    /// beside the chart in [`crate::battle::INJECTED_MINE_V0`]'s window,
    /// drawn as the skin's mines. Under DDI a shock is a mine: stepped on,
    /// it counts, scores and costs life as a chart's and locks its lane
    /// ([`Player::shock_is_mine`]); under a ruleset without the lock a hit
    /// costs the ruleset's miss to the gauge and nothing else. Each must
    /// arrive before its window and after the shocks already in; kept in
    /// the log ([`PlayLog::hazards`]) so a replay has them.
    pub fn add_hazards(&mut self, cells: &[Hazard]) -> Result<(), HazardError> {
        let window = crate::battle::INJECTED_MINE_V0.window(&self.ruleset.judge);
        let lanes = usize::from(self.lanes);
        let judged = self.judge.last_time();
        let mines: Vec<(Hazard, f64)> = cells
            .iter()
            .map(|c| (*c, self.timing.seconds_at(c.tick)))
            .collect();
        let hazards = self
            .hazards
            .get_or_insert_with(|| HazardJudge::new(window, lanes));
        hazards.add(&mines, judged)?;
        let added = &hazards.mines()[self.hazard_beats.len()..];
        self.hazard_beats.extend(
            added
                .iter()
                .map(|m| self.timing.displayed_beat(m.tick.beat())),
        );
        self.log.hazards.extend(cells.iter().map(|c| LoggedHazard {
            tick: c.tick.0,
            lane: c.lane,
        }));
        Ok(())
    }

    /// Adds an easier chart to the play's ladder (`crate::ladder`, a
    /// match's "Charts: Adaptive"): chart `chart` of `song` (the stage's
    /// song, or a CPU's tap-only copy of it), played with the play's own
    /// options, the rung below those added before. Before the start only,
    /// under DDI's rules (its gauge is given back and its most taken
    /// again), on the play's own timing (the boundary and the breather
    /// are measured on one).
    pub fn add_rung(&mut self, song: &Song, chart: usize) -> Result<(), &'static str> {
        let rung = self.rung_of(song, chart)?;
        self.ladder.push(rung);
        Ok(())
    }

    /// Adds a harder chart to the play's ladder, the rung above those
    /// added before, as [`Player::add_rung`] adds an easier one.
    pub fn add_rung_up(&mut self, song: &Song, chart: usize) -> Result<(), &'static str> {
        let rung = self.rung_of(song, chart)?;
        self.above.push(rung);
        Ok(())
    }

    /// Chart `chart` of `song` as this play would play it, refused as
    /// [`Player::add_rung`] says; the first one takes the stage's chart
    /// and the reading horizon with it.
    fn rung_of(&mut self, song: &Song, chart: usize) -> Result<Rung, &'static str> {
        if self.started {
            return Err("a ladder is set before the start");
        }
        if !self.ruleset.is_ddi() {
            return Err("a ladder needs DDI's rules");
        }
        let c = song.charts.get(chart).ok_or("no such chart")?;
        if !crate::ladder::same_timing(c.timing(song), &self.timing) {
            return Err("a rung is on the stage chart's timing");
        }
        let chart_lanes = c
            .notes
            .iter()
            .map(|n| usize::from(n.lane) + 1)
            .max()
            .unwrap_or(0);
        let layout = song
            .layout_of(c)
            .unwrap_or_else(|| Layout::generic(chart_lanes));
        if layout.lane_count().max(chart_lanes) > usize::from(self.lanes) {
            return Err("a rung has the stage chart's lanes");
        }
        let mut t = transform::apply(&c.notes, &layout, &self.options.transform, self.options.seed);
        if self.ruleset.judge.shock_rows {
            shock_rows(&mut t.notes, layout.lane_count().max(chart_lanes));
        }
        if self.ruleset.judge.taps_only {
            taps_only(&mut t.notes);
        }
        if self.home.is_none() {
            self.horizon = self.reading_horizon();
            self.home = Some(Rung {
                chart: self.chart_index,
                notes: self.judge.notes().iter().map(|n| n.note.clone()).collect(),
                meter: self.meter,
            });
        }
        Ok(Rung {
            chart,
            notes: t.notes,
            meter: c.meter,
        })
    }

    /// The ladder rule the play follows ([`crate::ladder::ADAPTIVE`];
    /// tests and the studies may give a variant of it: shorter bars, no
    /// accuracy asked).
    pub fn set_ladder_rule(&mut self, rule: AdaptiveRule) {
        self.rule = rule;
    }

    /// Its rungs as [`crate::ladder::Ladder::rungs`] numbers them: the
    /// charts it may step down to, the next first, then those it may step
    /// up to (their places in the song).
    pub fn ladder(&self) -> Vec<usize> {
        self.ladder.iter().chain(&self.above).map(|r| r.chart).collect()
    }

    /// Its steps so far ([`Results::steps`]).
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The rung it plays from the last step's boundary on, numbered as
    /// [`Step::rung`]: 0 the stage's chart.
    pub fn rung(&self) -> u8 {
        crate::ladder::rung_of(self.ladder.len(), self.level)
    }

    /// Starts the play on rung `rung` of its ladder (numbered as
    /// [`Step::rung`]; 0 the stage's chart) instead of the stage's chart:
    /// a match's "Charts: Adaptive" since room model revision 23 (round
    /// OC), where each competitor starts on their own chart of the song.
    /// That chart's notes are the play's from its first, its meter and
    /// reading horizon its own; the rungs keep their numbers, so its steps
    /// go on from there as from any rung, and no step is kept for it.
    /// Before the start, once the ladder is set; refused for a rung it
    /// does not have.
    pub fn start_on(&mut self, rung: u8) -> Result<(), &'static str> {
        if self.started {
            return Err("a play's starting chart is set before the start");
        }
        if rung == 0 {
            return Ok(());
        }
        let level = crate::ladder::level_of(self.ladder.len(), rung);
        let next = self.rung_at(level).cloned().ok_or("no such rung")?;
        let mut judge = Judge::new(&next.notes, &self.timing, self.ruleset.judge.clone());
        if matches!(
            self.ruleset.judge.empty_press,
            EmptyPress::Boo | EmptyPress::BooFromFirstNote | EmptyPress::Guarded { .. }
        ) {
            judge = judge.with_lanes(usize::from(self.lanes));
        }
        self.judge = judge;
        self.meter = next.meter;
        self.level = level;
        self.row_notes = vec![Vec::new(); self.judge.rows().len()];
        for (index, n) in self.judge.notes().iter().enumerate() {
            if let Some(r) = n.row {
                self.row_notes[r].push((n.note.lane, index));
            }
        }
        let timing = &self.timing;
        self.displayed = self
            .judge
            .notes()
            .iter()
            .map(|n| {
                let at = |t: ddi_chart::Tick| timing.displayed_beat(t.beat());
                (at(n.note.tick), at(n.note.end_tick()))
            })
            .collect();
        self.reach = note_reach(self.judge.notes(), &self.displayed);
        self.reset_counts();
        self.horizon = self.reading_horizon();
        Ok(())
    }

    /// The stage's chart (its place in the song): rung 0 of its ladder,
    /// whatever chart the play started on ([`Player::start_on`]).
    pub fn stage_chart(&self) -> usize {
        self.chart_index
    }

    /// The chart it plays from the last step's boundary on (its place in
    /// the song): its starting chart's ([`Player::start_on`]) before any
    /// step.
    pub fn chart_now(&self) -> usize {
        match self.steps.last() {
            Some(s) => s.chart,
            None => self.rung_at(self.level).map_or(self.chart_index, |r| r.chart),
        }
    }

    /// From when to when it is in a step down's breather (judged
    /// seconds): the old chart taken away, the new one's notes from the
    /// second.
    pub fn breather(&self) -> Option<(f64, f64)> {
        self.steps.last().filter(|s| !s.up).map(|s| (s.at, s.boundary))
    }

    /// Whether judged song second `t` is in a breather.
    fn breathing(&self, t: f64) -> bool {
        self.breather().is_some_and(|(at, until)| t >= at && t < until)
    }

    /// The place it plays at judged second `at`: a step up whose
    /// boundary is still ahead not yet.
    fn level_at(&self, at: f64) -> i8 {
        match self.pending_up {
            Some((from, boundary)) if at < boundary => from,
            _ => self.level,
        }
    }

    /// Whether a rung is left below the one it plays at `at`.
    fn can_step(&self, at: f64) -> bool {
        !self.ladder.is_empty() && i32::from(self.level_at(at)) > -(self.ladder.len() as i32)
    }

    /// The rung at place `level` (0 the stage's chart).
    fn rung_at(&self, level: i8) -> Option<&Rung> {
        match level {
            0 => self.home.as_ref(),
            l if l < 0 => self.ladder.get(usize::from(l.unsigned_abs()) - 1),
            l => self.above.get(usize::from(l.unsigned_abs()) - 1),
        }
    }

    /// The step down whose life ran out at judged second `at`: the old
    /// chart's notes not judged by then taken away, `taken` too (those
    /// judged past `at` in the same update), the next rung's from the
    /// boundary put in, the play's totals and tables made again.
    fn step_down(&mut self, at: f64, taken: &[usize]) {
        let from = self.level_at(at);
        let to = from - 1;
        let Some(next) = self.rung_at(to).cloned() else {
            return;
        };
        // The breather: the step down's own lead past the horizon.
        let (tick, boundary) = self.rule.boundary(true, &self.timing, at, self.horizon);
        let incoming: Vec<Note> = next.notes.iter().filter(|n| n.tick >= tick).cloned().collect();
        let rows = self.row_progress();
        self.judge.step_down(at, taken, &incoming, &self.timing);
        self.ran_out.push(from);
        self.pending_up = None;
        // Closed by this time its life ran out there.
        let ran_out = self.ran_out.iter().filter(|&&p| p == from).count();
        let closes = self.rule.closed_after > 0 && ran_out == self.rule.closed_after as usize;
        self.finish_step(rows, &next, (from, to), (at, boundary, tick), closes);
        self.note_score(at);
    }

    /// What a step down and a step up end alike with: the play's tables
    /// made again, the rung's meter, the level, and the step kept.
    fn finish_step(
        &mut self,
        rows: std::collections::BTreeMap<ddi_chart::Tick, (RowAcc, u32)>,
        next: &Rung,
        (from, to): (i8, i8),
        (at, boundary, tick): (f64, f64, ddi_chart::Tick),
        closes: bool,
    ) {
        self.after_step(rows);
        self.meter = next.meter;
        self.level = to;
        self.clean_from = None;
        let below = self.ladder.len();
        self.steps.push(Step {
            at,
            boundary,
            tick,
            rung: crate::ladder::rung_of(below, to),
            chart: next.chart,
            up: to > from,
            from: crate::ladder::rung_of(below, from),
            closes,
            early: false,
        });
    }

    /// The step up decided at the bar line `at` (judged seconds): the old
    /// chart's notes from the boundary on taken away (none judged yet),
    /// those before it played on (a hold crossing it to its end), the
    /// next harder rung's from the boundary put in, except in a lane such
    /// a hold still runs in; life as it is.
    fn step_up(&mut self, at: f64, early: bool) {
        let from = self.level;
        let to = from + 1;
        let Some(next) = self.rung_at(to).cloned() else {
            return;
        };
        let (tick, boundary) = self.rule.boundary(false, &self.timing, at, self.horizon);
        // The old chart's holds that cross the boundary: their lanes are
        // theirs to their ends.
        let mut busy = vec![ddi_chart::Tick(i64::MIN); usize::from(self.lanes)];
        for n in self.judge.notes() {
            if n.state != NoteState::Removed && n.note.tick < tick && n.note.end_tick() >= tick {
                let l = usize::from(n.note.lane);
                if l < busy.len() {
                    busy[l] = busy[l].max(n.note.end_tick());
                }
            }
        }
        let incoming: Vec<Note> = next
            .notes
            .iter()
            .filter(|n| {
                n.tick >= tick && busy.get(usize::from(n.lane)).is_none_or(|&end| n.tick > end)
            })
            .cloned()
            .collect();
        let rows = self.row_progress();
        self.judge.step_up(tick, &incoming, &self.timing);
        self.pending_up = Some((from, boundary));
        self.finish_step(rows, &next, (from, to), (at, boundary, tick), false);
        if let Some(s) = self.steps.last_mut() {
            s.early = early;
        }
        self.note_score(at);
    }

    /// Each row's progress by its tick, before the judge's notes change.
    fn row_progress(&self) -> std::collections::BTreeMap<ddi_chart::Tick, (RowAcc, u32)> {
        self.judge
            .rows()
            .iter()
            .zip(self.rows.iter().cloned().zip(self.row_judged.iter().copied()))
            .map(|(r, acc)| (r.tick, acc))
            .collect()
    }

    /// The play's tables made again after the judge's notes changed (a
    /// row all taken away goes), and its totals: what it was shown.
    fn after_step(&mut self, rows: std::collections::BTreeMap<ddi_chart::Tick, (RowAcc, u32)>) {
        let (accs, judged): (Vec<RowAcc>, Vec<u32>) = self
            .judge
            .rows()
            .iter()
            .map(|r| rows.get(&r.tick).cloned().unwrap_or_default())
            .unzip();
        self.rows = accs;
        self.row_judged = judged;
        self.row_notes = vec![Vec::new(); self.judge.rows().len()];
        for (index, n) in self.judge.notes().iter().enumerate() {
            if let Some(r) = n.row {
                self.row_notes[r].push((n.note.lane, index));
            }
        }
        let timing = &self.timing;
        self.displayed = self
            .judge
            .notes()
            .iter()
            .map(|n| {
                let at = |t: ddi_chart::Tick| timing.displayed_beat(t.beat());
                (at(n.note.tick), at(n.note.end_tick()))
            })
            .collect();
        self.reach = note_reach(self.judge.notes(), &self.displayed);
        // What it was shown: the notes judged before and the new chart's.
        let (combo, units, w0) = (self.ctx.combo, self.ctx.units, self.ctx.w0);
        self.ctx = ScoreCtx {
            combo,
            units,
            w0,
            ..self.totals()
        };
        self.ruleset.score.restep(&self.ctx);
    }

    /// Whether it may step up at all: a ladder with a rung above some
    /// place and a rule that steps up.
    fn climbs(&self) -> bool {
        self.home.is_some() && self.rule.up_bars > 0
    }

    /// The bar lines up to judged second `t` (a step up is decided at
    /// each): judged to each before it is decided, so that what is
    /// decided reads only what was judged by then whatever the frames;
    /// the events judged on the way, applied.
    fn judge_to_bars(&mut self, t: f64) -> Vec<JudgeEvent> {
        let mut out = Vec::new();
        if !self.climbs() {
            return out;
        }
        let bar = i64::from(self.rule.bar_beats.max(1)) * ddi_chart::TICKS_PER_BEAT;
        loop {
            if self.finished {
                return out;
            }
            let tick = *self
                .next_bar
                .get_or_insert(ddi_chart::Tick(bar));
            let b = self.timing.seconds_at(tick);
            if !b.is_finite() || b > t {
                return out;
            }
            if self.judge.last_time().is_none_or(|j| j < b) {
                let mut events = self.advance_judges(b);
                self.apply(&mut events);
                out.extend(events);
            }
            if !self.finished {
                self.decide_up(tick, b);
            }
            self.next_bar = Some(ddi_chart::Tick(tick.0 + bar));
        }
    }

    /// At the bar line `tick` (judged second `b`): a step up where life
    /// has been full, with no miss and no shock stepped on, for the
    /// rule's bars since the last step's boundary.
    fn decide_up(&mut self, tick: ddi_chart::Tick, b: f64) {
        if self.failed || self.quit || self.stepping.is_some() {
            return;
        }
        let to = self.level + 1;
        if self.rung_at(to).is_none() {
            return;
        }
        if self.steps.last().is_some_and(|s| s.boundary > b) {
            return;
        }
        // A rung closed to them (life ran out there too often): never
        // again, nor past it.
        if self.closed(to) {
            return;
        }
        let rule = self.rule;
        let back = self.ran_out.contains(&to);
        // The bars `bars` back from this bar line: their start, where they
        // are all past the last step's boundary and at full life with no
        // miss since; and whether `share` of their taps are in the
        // `best` best judgments.
        let start_of = |bars: u32| {
            let span = i64::from(bars) * i64::from(rule.bar_beats.max(1)) * ddi_chart::TICKS_PER_BEAT;
            self.timing.seconds_at(ddi_chart::Tick(tick.0 - span))
        };
        let clean = |start: f64| {
            !self.steps.last().is_some_and(|s| start < s.boundary)
                && self.clean_from.is_some_and(|c| c <= start)
        };
        let accurate = |start: f64, best: u8, share: f64| {
            let (good, all) = self
                .best_taps
                .iter()
                .filter(|&&(t, _)| t >= start && t <= b)
                .fold((0usize, 0usize), |(n, a), &(_, rank)| (n + usize::from(rank < best), a + 1));
            share <= 0.0 || all == 0 || good as f64 >= share * all as f64
        };
        // The taps any of them may read again at a later bar line.
        let kept = start_of(rule.up_bars.max(rule.normal_bars).max(rule.return_bars));
        // Back to a rung whose life ran out: its longer bars, by either
        // kind's accuracy over them.
        let up = if back {
            let start = start_of(rule.return_bars);
            (clean(start)
                && (accurate(start, rule.early_best, rule.accuracy)
                    || (rule.normal_bars > 0 && accurate(start, rule.normal_best, rule.normal_accuracy))))
            .then_some(false)
        } else {
            // Early: the strict rule's few bars; else normal: more bars,
            // a lower floor.
            let early = start_of(rule.up_bars);
            let normal = start_of(rule.normal_bars);
            if clean(early) && accurate(early, rule.early_best, rule.accuracy) {
                Some(true)
            } else if rule.normal_bars > 0
                && clean(normal)
                && accurate(normal, rule.normal_best, rule.normal_accuracy)
            {
                Some(false)
            } else {
                None
            }
        };
        self.best_taps.retain(|&(t, _)| t >= kept);
        if let Some(early) = up {
            self.step_up(b, early);
        }
    }

    /// Whether the rung at place `place` is closed to this play: its life
    /// ran out there [`AdaptiveRule::closed_after`] times.
    fn closed(&self, place: i8) -> bool {
        self.rule.closed_after > 0
            && self.ran_out.iter().filter(|&&p| p == place).count()
                >= self.rule.closed_after as usize
    }

    /// After event `ev`: whether life is full with nothing missed since
    /// ([`Player::clean_from`]).
    fn track_clean(&mut self, ev: &JudgeEvent) {
        if !self.climbs() {
            return;
        }
        let broke = match ev.kind {
            JudgeEventKind::Tap(j, _) => j.is_miss(),
            JudgeEventKind::HitMine | JudgeEventKind::HitShock | JudgeEventKind::LetGo => true,
            JudgeEventKind::Checkpoint { missed, .. } => missed > 0,
            _ => false,
        };
        let full = self.ruleset.gauge.life() >= 1.0 - 1e-6;
        if broke || !full {
            self.clean_from = None;
        } else if self.clean_from.is_none() {
            self.clean_from = Some(ev.song_time);
        }
        // Each tap, and its place among the ruleset's judgments (0: W0
        // where the ruleset has one, else W1), for a step up's accuracy.
        if (self.rule.accuracy > 0.0 || self.rule.normal_accuracy > 0.0)
            && let JudgeEventKind::Tap(j, delta) = ev.kind
        {
            let rank = match self.ruleset.judge.is_w0(j, delta) {
                Some(true) => 0,
                Some(false) => j.index() + 1,
                None => j.index(),
            };
            self.best_taps.push((ev.song_time, u8::try_from(rank).unwrap_or(u8::MAX)));
        }
    }

    /// How far ahead this play reads (`crate::battle::reading_horizon`):
    /// the longest a note is shown before it is judged under its options,
    /// over the chart's whole length, seconds.
    pub fn reading_horizon(&self) -> f64 {
        let first = self
            .judge
            .notes()
            .iter()
            .map(|n| n.seconds)
            .fold(f64::INFINITY, f64::min);
        crate::battle::reading_horizon(
            &self.options,
            &self.timing,
            first.min(self.song_offset) - 2.0,
            self.end_time(),
        )
    }

    /// Life as it was just before judged song second `t` (its record:
    /// the same whatever the frames).
    pub fn life_at(&self, t: f64) -> f32 {
        let i = self.life.partition_point(|l| l.0 < t);
        i.checked_sub(1)
            .and_then(|i| self.life.get(i))
            .or(self.life.first())
            .map_or_else(|| self.ruleset.gauge.life(), |l| l.1)
    }

    /// DDI's score as a room shows it (the sum) as it was just before
    /// judged song second `t` (its record, as [`Player::life_at`]: the
    /// same whatever the frames); 0 before anything counted and under a
    /// ruleset without DDI's score.
    pub fn score_at(&self, t: f64) -> i64 {
        let i = self.scores.partition_point(|s| s.0 < t);
        i.checked_sub(1)
            .and_then(|i| self.scores.get(i))
            .map_or(0, |s| s.1)
    }

    /// The score's record ([`Player::score_at`]) after something changed
    /// it at judged song second `at`.
    fn note_score(&mut self, at: f64) {
        let Some(sum) = self.ruleset.score.view().ddi.map(|d| d.score) else {
            return;
        };
        if self.scores.last().map_or(0, |s| s.1) != sum {
            // In time order, as the life's record.
            let at = at.max(self.scores.last().map_or(f64::MIN, |s| s.0));
            self.scores.push((at, sum));
        }
    }

    /// The battle's shocks put into the play, as judged so far.
    pub fn hazards(&self) -> Option<&HazardJudge> {
        self.hazards.as_ref()
    }

    /// Whether a battle's shock is judged as a chart's mine: where the
    /// rules lock a lane a mine is stepped on in (DDI's,
    /// `JudgeTable::lock`). Then a shock stepped on counts in the tally,
    /// the points, the life, the combo, the floors and the lamp as a
    /// mine, locks its lane, and is chosen by a press against the chart's
    /// nearest note as a mine is.
    pub fn shock_is_mine(&self) -> bool {
        self.ruleset.judge.lock.is_some()
    }

    /// A shock's hit as a judge event of its own ([`HAZARD_INDEX_BASE`]).
    fn hazard_judge_event(&self, hit: HazardHit) -> Option<JudgeEvent> {
        let m = self.hazards.as_ref()?.mines().get(hit.index).copied()?;
        Some(JudgeEvent {
            note_index: Some(HAZARD_INDEX_BASE + hit.index),
            lane: m.lane,
            tick: m.tick,
            kind: JudgeEventKind::HitMine,
            song_time: hit.at,
        })
    }

    /// The chart and the battle's shocks judged up to song second `at`
    /// with no press or release on the way. Where a shock is a mine
    /// ([`Player::shock_is_mine`]) the two are judged in step: the chart
    /// up to each shock's second, the shock stepped on there where its
    /// lane is held across it (as the chart's judge has the lane: a
    /// locked lane's key counts as released), its lane locked from that
    /// instant, and on from there; so what is judged does not depend on
    /// how time is cut into calls. Elsewhere each is judged by itself.
    fn advance_judges(&mut self, at: f64) -> Vec<JudgeEvent> {
        let (Some(lock), true) = (self.ruleset.judge.lock, self.hazards.is_some()) else {
            let mut events = self.judge.update(at);
            let hits = self
                .hazards
                .as_mut()
                .map_or_else(Vec::new, |h| h.update(at));
            self.merge_hazards(&mut events, hits);
            return events;
        };
        let mut events = Vec::new();
        while let Some((index, mine)) = self.hazards.as_ref().and_then(|h| h.next_crossing(at)) {
            events.extend(self.judge.update(mine.seconds));
            let held = self.judge.is_down(mine.lane);
            let hit = self.hazards.as_mut().and_then(|h| h.cross(index, held));
            if let Some(hit) = hit {
                self.judge.lock_lane(mine.lane, hit.at, lock);
                events.extend(self.hazard_judge_event(hit));
            }
        }
        events.extend(self.judge.update(at));
        if let Some(h) = self.hazards.as_mut() {
            h.settle(at);
        }
        events
    }

    /// Merges the shocks' `hits` into `events`, in time order (the chart's
    /// first at the same instant), as events of their own
    /// ([`HAZARD_INDEX_BASE`]).
    fn merge_hazards(&self, events: &mut Vec<JudgeEvent>, hits: Vec<HazardHit>) {
        if self.hazards.is_none() || hits.is_empty() {
            return;
        }
        events.extend(hits.into_iter().filter_map(|hit| self.hazard_judge_event(hit)));
        events.sort_by(|a, b| a.song_time.total_cmp(&b.song_time));
    }

    /// [`Player::input`] at a judged song time (already after the clock,
    /// the latency and the offsets): what a replay feeds.
    pub fn input_at(&mut self, lane: u8, pressed: bool, song_time: f64) -> Vec<JudgeEvent> {
        if !self.started || self.finished || !song_time.is_finite() {
            return Vec::new();
        }
        let at = to_microsecond(song_time);
        let judged = self.judge.last_time().unwrap_or(f64::NEG_INFINITY);
        if at < judged {
            self.late_edges += 1;
        }
        let t = at.max(judged);
        // The bar lines before the edge decided first (a step up).
        let mut before = self.judge_to_bars(t);
        if self.finished {
            return before;
        }
        // With a ladder, everything before the edge judged and applied
        // first, a step down made where its life ran out, as a CPU's play
        // is fed (`Opponent::advance`): the edge is judged against the
        // chart the step left, whatever the frames (review finding
        // engine-3). Without one, as ever (the press judges to it).
        if !self.ladder.is_empty() {
            let mut due = self.advance_judges(t);
            self.apply(&mut due);
            before.extend(due);
            if self.finished {
                return before;
            }
        }
        if self.judged_lane.is_none() {
            self.log.inputs.push(LoggedInput {
                time: t,
                lane,
                pressed,
            });
        }
        if usize::from(lane) >= self.held.len() {
            return Vec::new();
        }
        self.held[usize::from(lane)] = pressed;
        let target = self.judged_lane.unwrap_or(lane);
        let held_on = !pressed && self.judged_lane.is_some() && self.held.iter().any(|&h| h);
        // Where a shock is a mine, the chart and the shocks are judged in
        // step: everything before the edge, then a press steps on the
        // nearer of the chart's note or mine and the shock in its reach.
        let in_step = self.shock_is_mine() && self.hazards.is_some();
        let mut events = if in_step {
            let mut events = self.advance_judges(t);
            if pressed {
                let beside = self.hazards.as_ref().and_then(|h| h.nearest(target, t));
                let (judged, stepped) =
                    self.judge
                        .press_beside(target, t, beside.map(|(_, far)| far));
                events.extend(judged);
                if let (true, Some((index, _))) = (stepped, beside) {
                    let hit = self.hazards.as_mut().and_then(|h| h.step_on(index, t));
                    events.extend(hit.and_then(|hit| self.hazard_judge_event(hit)));
                }
            } else if !held_on {
                events.extend(self.judge.release(target, t));
            }
            events
        } else if pressed {
            self.judge.press(target, t)
        } else if held_on {
            // Another lane still holds the judged one down.
            Vec::new()
        } else {
            self.judge.release(target, t)
        };
        // A battle's shocks, beside the chart: a press that steps on one
        // is not also a stray press (`Boo`) of the chart's.
        let hits = match self.hazards.as_mut() {
            _ if in_step => Vec::new(),
            Some(h) if pressed => h.press(target, t),
            Some(h) if !held_on => h.release(target, t),
            _ => Vec::new(),
        };
        // Nor under DDI's rules a press near any of them.
        let near_shock = match (self.ruleset.judge.empty_press, self.hazards.as_ref()) {
            (EmptyPress::Guarded { near_mine, .. }, Some(h)) if pressed => {
                // The shocks are in time order: those a second clear of
                // the guard either way are passed over.
                let mines = h.mines();
                let from = mines.partition_point(|m| m.seconds < t - near_mine - 1.0);
                mines[from..]
                    .iter()
                    .take_while(|m| m.seconds <= t + near_mine + 1.0)
                    .any(|m| (m.seconds - t).abs() <= near_mine)
            }
            _ => false,
        };
        if near_shock || hits.iter().any(|hit| hit.at == t) {
            events.retain(|e| !(e.kind == JudgeEventKind::Boo && e.song_time == t));
        }
        self.merge_hazards(&mut events, hits);
        if pressed {
            // `ReceptorArrow::Step` plays the press's score at once; `Press`
            // comes from the next draw (`ReceptorArrow::DrawPrimitives`).
            // An older note missed on the way (`Judge::press` expires first)
            // is not the press's.
            let step = events
                .iter()
                .filter(|e| e.lane == target)
                .find_map(|e| match e.kind {
                    JudgeEventKind::Tap(j, _) if !j.is_miss() => Some(SkinEventKind::Step(Some(j))),
                    JudgeEventKind::HitMine | JudgeEventKind::HitShock => {
                        Some(SkinEventKind::StepMine)
                    }
                    _ => None,
                })
                .unwrap_or(SkinEventKind::Step(None));
            self.skin_event(lane, step, t);
            self.skin_event(lane, SkinEventKind::Press, t);
        } else {
            self.skin_event(lane, SkinEventKind::Lift, t);
        }
        self.pressing = self.judged_lane.map(|_| lane);
        self.apply(&mut events);
        self.pressing = None;
        if before.is_empty() {
            events
        } else {
            let mut all = before;
            all.extend(events);
            all
        }
    }

    /// Whether a locked lane's receptor keeps its mine's hit effect for
    /// the whole lock (set off again every [`LOCK_EFFECT_PERIOD`]; the
    /// default) or shows it once, as under reduced motion. Presentation
    /// only: nothing judged reads it.
    pub fn set_lock_effect(&mut self, repeats: bool) {
        self.lock_effect = repeats;
    }

    /// The mine effects due up to song second `t` in the lanes still
    /// locked, each at its own time (the same at any frame rate).
    fn repeat_lock_effects(&mut self, t: f64) {
        for lane in 0..self.lock_effect_next.len() {
            let until = self.judge.locked_until(lane as u8);
            loop {
                let next = self.lock_effect_next[lane];
                if !until.is_some_and(|u| next < u) {
                    self.lock_effect_next[lane] = f64::INFINITY;
                    break;
                }
                if next > t {
                    break;
                }
                if self.lock_effect {
                    self.skin_event(lane as u8, SkinEventKind::HitMine, next);
                }
                self.lock_effect_next[lane] = next + LOCK_EFFECT_PERIOD;
            }
        }
    }

    fn skin_event(&mut self, lane: u8, kind: SkinEventKind, song_time: f64) {
        if self.skin_events.len() >= SKIN_EVENTS {
            self.skin_events.pop_front();
        }
        self.skin_events.push_back(SkinEvent {
            seq: self.next_seq,
            lane,
            kind,
            song_time,
            autoplay: self.autoplay,
            danoni_judgments: self.ruleset.is_danoni(),
            note: None,
            dim: false,
        });
        self.next_seq += 1;
    }

    /// The skin events numbered `seq` and on still kept, oldest first.
    pub fn skin_events_since(&self, seq: u64) -> impl Iterator<Item = &SkinEvent> {
        self.skin_events.iter().filter(move |e| e.seq >= seq)
    }

    /// Noteskin presentation hint, and under DDI's rules an Absolute Dito
    /// graded Absolute Bot (`rules::ddi::ABSOLUTE_BOT`; [`Self::set_bot`]
    /// for the grade alone). Input timestamps, judgments, scores and
    /// replay logs follow the same path in both modes.
    pub fn set_autoplay(&mut self, autoplay: bool) {
        self.autoplay = autoplay;
        self.bot = autoplay;
    }

    /// The play is graded as a bot's (DDI's Absolute Bot) with nothing
    /// else of an autoplay's: the replay of a record kept as autoplayed,
    /// whose log does not say who played (one judged at once from its log
    /// is given the grade by `rules::ddi::bot_grade`).
    pub fn set_bot(&mut self, bot: bool) {
        self.bot = bot;
    }

    /// Explosions are bright above a combo of 100.
    fn bright(&self) -> bool {
        self.combo > BRIGHT_COMBO
    }

    /// Advances to `host_now`: misses, hold life, fail and finish checks,
    /// judged [`JUDGE_LAG`] behind it. What is judged does not depend on
    /// how often this is called ([`Judge::update`]).
    pub fn update(&mut self, host_now: HostTime) -> Vec<JudgeEvent> {
        if !self.started || self.finished {
            return Vec::new();
        }
        let t = self.judge_time(host_now);
        self.update_at(t)
    }

    /// [`Player::update`] to a judged song time: what a replay calls (it
    /// too judges [`JUDGE_LAG`] behind; the play finishes once `song_time`
    /// passes [`Player::end_time`], every note judged).
    pub fn update_at(&mut self, song_time: f64) -> Vec<JudgeEvent> {
        if !self.started || self.finished || !song_time.is_finite() {
            return Vec::new();
        }
        let t = to_microsecond(song_time);
        let at = to_microsecond(t - JUDGE_LAG);
        let mut events = self.judge_to_bars(at);
        if self.finished {
            return events;
        }
        let mut more = self.advance_judges(at);
        self.apply(&mut more);
        events.extend(more);
        self.repeat_lock_effects(t);
        if !self.finished && t >= self.end_time() && self.judge.all_resolved() {
            self.finish();
        }
        events
    }

    /// The player quit at judged song time `song_time`: the notes left are
    /// left unjudged, as an immediate fail leaves them (the counts and
    /// the timing are of what was played; the gauge stays as it was, so
    /// a quit never reads as a fail), the play is finished, and its
    /// results say so ([`Results::quit`], graded QUIT). The log keeps the time ([`PlayLog::end`]), so a replay quits
    /// there. Nothing changes once the play finished: a quit in a fail's
    /// hold keeps the fail.
    pub fn quit_at(&mut self, song_time: f64) {
        if !self.started || self.finished || !song_time.is_finite() {
            return;
        }
        self.quit = true;
        self.log.end = Some(to_microsecond(song_time));
        self.ended_at = self.log.end;
        // Judged to the quit: a note whose window ran out by then is a
        // miss, the notes left are not judged at all (as an immediate
        // fail leaves them), so the counts and the timing are of what
        // was played.
        let at = to_microsecond(song_time);
        let mut events = self.advance_judges(at);
        self.apply(&mut events);
        self.finished = true;
    }

    fn finish(&mut self) {
        self.finished = true;
        if let FailPolicy::EndOfSong { min_life } = self.ruleset.fail
            && match min_life {
                Some(min) => self.ruleset.gauge.fails_at_end(min),
                None => self.ruleset.gauge.failed(),
            }
        {
            self.failed = true;
        }
    }

    /// Routes raw judge events through row grouping into combo/score/gauge.
    /// Those after the play ended (an immediate fail) are not judged, and
    /// are dropped from `events`.
    fn apply(&mut self, events: &mut Vec<JudgeEvent>) {
        let mut i = 0;
        while i < events.len() {
            let ev = &{ events[i] };
            if self.finished {
                events.truncate(i);
                return;
            }
            // A stray press in a step's breather counts for nothing.
            if ev.kind == JudgeEventKind::Boo && self.breathing(ev.song_time) {
                events.remove(i);
                continue;
            }
            self.apply_one(ev);
            // Its life ran out with a rung below: the step down, made
            // here so that the chart's events judged past it in the same
            // update are not the play's (their notes are taken away too);
            // a battle's shocks are judged on.
            if let Some(at) = self.stepping.take() {
                let rest: Vec<JudgeEvent> = events.drain(i + 1..).collect();
                let (kept, gone): (Vec<JudgeEvent>, Vec<JudgeEvent>) = rest
                    .into_iter()
                    .partition(|e| e.note_index.is_some_and(|n| n >= HAZARD_INDEX_BASE));
                let taken: Vec<usize> = gone.iter().filter_map(|e| e.note_index).collect();
                self.step_down(at, &taken);
                events.extend(kept);
            }
            i += 1;
        }
    }

    /// One event of [`Player::apply`].
    fn apply_one(&mut self, ev: &JudgeEvent) {
        {
            // A battle's shock: a mine where the rules lock its lane (it
            // goes on as any mine's event), else the ruleset's miss to the
            // gauge alone.
            if ev.note_index.is_some_and(|n| n >= HAZARD_INDEX_BASE) && !self.shock_is_mine() {
                self.hazard_event(ev);
                return;
            }
            // The offset to the microsecond, as a record keeps it
            // ([`crate::history::PlayTiming`]).
            let kind = match ev.kind {
                JudgeEventKind::Tap(j, delta) => JudgeEventKind::Tap(j, to_microsecond(delta)),
                other => other,
            };
            self.timeline.push(Judged {
                time: ev.song_time as f32,
                lane: ev.lane,
                kind,
                beat: ev.note_index.map(|_| ev.tick.quantization()),
            });
            if let JudgeEventKind::Tap(j, delta) = ev.kind
                && j != Judgement::Miss
            {
                match self.ruleset.judge.fast_slow(delta) {
                    Some(true) => {
                        self.fast += 1;
                        self.sides[j.index()][0] += 1;
                    }
                    Some(false) => {
                        self.slow += 1;
                        self.sides[j.index()][1] += 1;
                    }
                    None => {}
                }
                self.delta_sum += delta;
                self.delta_sq_sum += delta * delta;
                self.delta_count += 1;
                let shown = self.pressing.unwrap_or(ev.lane);
                self.lane_flash[usize::from(shown)] = Some((j, ev.song_time));
            }
            // `FlashGhostRow` runs before the row's score raises the combo.
            let bright = self.bright();
            let row = match (self.ruleset.combo.per_row, ev.kind, ev.note_index) {
                (true, JudgeEventKind::Tap(..), Some(idx)) => {
                    self.judge.note(idx).and_then(|n| n.row)
                }
                _ => None,
            };
            match row {
                Some(r) => {
                    let size = self.judge.rows()[r].size;
                    let acc = &mut self.rows[r];
                    acc.judged += 1;
                    let worse = match (&acc.worst, ev.kind) {
                        (Some(w), JudgeEventKind::Tap(j, _)) => {
                            !matches!(w.kind, JudgeEventKind::Tap(wj, _) if wj >= j)
                        }
                        _ => true,
                    };
                    if worse {
                        acc.worst = Some(*ev);
                    }
                    if acc.judged >= size
                        && let Some(worst) = acc.worst.take()
                    {
                        self.score_event(&worst);
                    }
                }
                None => self.score_event(ev),
            }
            self.flash(ev, bright);
        }
    }

    fn skin_note(&self, index: usize, song_time: f64) -> Option<crate::frame::SkinNote> {
        let n = self.judge.note(index)?;
        let &(beat, _) = self.displayed.get(index)?;
        let scroll = ScrollState::at(
            self.options.scroll,
            &self.timing,
            song_time + self.clock.options().visual_offset,
        );
        Some(crate::frame::SkinNote {
            index,
            y: scroll.y_displayed(beat, n.seconds) * n.note.speed_mul.unwrap_or(1.0),
        })
    }

    /// The explosions an event sets off (`Player::Step`, `FlashGhostRow`,
    /// `Player.cpp:2555-2575,2834-2856`).
    fn flash(&mut self, ev: &JudgeEvent, bright: bool) {
        match ev.kind {
            JudgeEventKind::Tap(j, delta) => {
                // DDI: a W1 outside W0 shines a little less than a W0.
                let dim =
                    self.ruleset.is_ddi() && self.ruleset.judge.is_w0(j, delta) == Some(false);
                let Some(r) = ev
                    .note_index
                    .and_then(|i| self.judge.note(i))
                    .and_then(|n| n.row)
                else {
                    return;
                };
                if !j.is_miss() {
                    let hit = ev
                        .note_index
                        .and_then(|index| self.skin_note(index, ev.song_time));
                    self.skin_event(
                        self.pressing.unwrap_or(ev.lane),
                        SkinEventKind::NoteTap {
                            judgement: j,
                            bright,
                        },
                        ev.song_time,
                    );
                    if let Some(event) = self.skin_events.back_mut() {
                        event.note = hit;
                        event.dim = dim;
                    }
                }
                self.row_judged[r] += 1;
                // Every lane of the row with the last judgement, once the
                // row is completely judged by a press: a row that ends on a
                // miss (judged by time) does not flash.
                if self.row_judged[r] >= self.judge.rows()[r].size && !j.is_miss() {
                    // With `judged_lane`, where the press was.
                    let lanes = match self.pressing {
                        Some(lane) => vec![lane],
                        None => self.row_notes[r].iter().map(|(lane, _)| *lane).collect(),
                    };
                    for lane in lanes {
                        let note = self.row_notes[r]
                            .iter()
                            .find(|(l, _)| *l == lane)
                            .map(|(_, i)| *i)
                            .or(ev.note_index);
                        let hit = note.and_then(|index| {
                            let n = self.judge.note(index)?;
                            let at = match n.state {
                                NoteState::Hit { delta, .. } => n.seconds + delta,
                                _ => ev.song_time,
                            };
                            self.skin_note(index, at)
                        });
                        self.skin_event(
                            lane,
                            SkinEventKind::Tap {
                                judgement: j,
                                bright,
                            },
                            ev.song_time,
                        );
                        if let Some(event) = self.skin_events.back_mut() {
                            event.note = hit;
                            event.dim = dim;
                        }
                    }
                }
            }
            JudgeEventKind::Held => {
                if self.holds_shown {
                    self.hold_flash[usize::from(ev.lane)] = Some((true, ev.song_time));
                }
                self.skin_event(ev.lane, SkinEventKind::Held { bright }, ev.song_time)
            }
            JudgeEventKind::LetGo => {
                if self.holds_shown {
                    self.hold_flash[usize::from(ev.lane)] = Some((false, ev.song_time));
                }
            }
            // A shock row's outcome shows in each of its lanes.
            JudgeEventKind::AvoidShock => {
                for lane in self.shock_lanes(ev.tick) {
                    self.hold_flash[usize::from(lane)] = Some((true, ev.song_time));
                }
            }
            JudgeEventKind::HitMine => {
                self.skin_event(ev.lane, SkinEventKind::HitMine, ev.song_time);
                // DDI: the lane is locked from here, its effect kept up.
                if self.ruleset.judge.lock.is_some() {
                    let lane = usize::from(ev.lane);
                    if self.lock_effect_next.len() <= lane {
                        self.lock_effect_next.resize(lane + 1, f64::INFINITY);
                    }
                    self.lock_effect_next[lane] = ev.song_time + LOCK_EFFECT_PERIOD;
                }
            }
            // A shock goes off in every lane, and hides what comes next.
            JudgeEventKind::HitShock => {
                for lane in self.shock_lanes(ev.tick) {
                    self.hold_flash[usize::from(lane)] = Some((false, ev.song_time));
                    self.skin_event(lane, SkinEventKind::HitMine, ev.song_time);
                }
                self.shock_blind = Some((ev.song_time, ev.song_time + SHOCK_BLIND_SECONDS));
            }
            // `CheckpointsFlashOnHold` (pump): every hold of a row kept
            // flashes as a completed hold, by the combo after the row.
            JudgeEventKind::Checkpoint {
                missed: 0, lanes, ..
            } => {
                let bright = self.bright();
                for lane in (0..64u8).filter(|l| lanes & (1 << l) != 0) {
                    self.skin_event(lane, SkinEventKind::Held { bright }, ev.song_time);
                }
            }
            JudgeEventKind::Boo | JudgeEventKind::Checkpoint { .. } => {}
        }
    }

    /// The judgment shown at song second `song_time` ([`Frame::judgement`]):
    /// the last tap's, or the last Boo's where the ruleset names it
    /// (`JudgeNames::boo`), for as long as it shows.
    pub fn judgement_flash(&self, song_time: f64) -> Option<JudgementFlash> {
        self.last_flash
            .map(|(flash, at)| JudgementFlash {
                age: (song_time - at).max(0.0) as f32,
                ..flash
            })
            .filter(|f| f.age < FLASH_SECONDS)
    }

    /// The lanes of the shock row at `tick`.
    fn shock_lanes(&self, tick: ddi_chart::Tick) -> Vec<u8> {
        self.judge
            .notes()
            .iter()
            .filter(|n| n.note.kind == NoteKind::Shock && n.note.tick == tick)
            .map(|n| n.note.lane)
            .collect()
    }

    /// One scored event (a note, or a whole row when per-row).
    fn score_event(&mut self, ev: &JudgeEvent) {
        let combo = &self.ruleset.combo;
        // `#COMBOS` (StepMania 5.1's `ScoreKeeperNormal`): a row or
        // checkpoint row that continues the combo adds the segment's combo
        // to it and counts its judgement that many times, one that breaks
        // it counts as the segment's miss combo; dance points and the
        // holds', mines' and shocks' own outcomes are unchanged. A
        // StepMania rule, so not under Dancing☆Onigiri's or FFR's.
        let (hit_times, miss_times) = if self.ruleset.takes_chart_combos() {
            self.timing.combo_at(ev.tick)
        } else {
            (1, 1)
        };
        let mut times = 1;
        // A hit inside the FA+ window: counted, and weighed apart by the
        // EX score.
        let is_w0 = match ev.kind {
            JudgeEventKind::Tap(j, delta) => self.ruleset.judge.is_w0(j, delta),
            _ => None,
        };
        let w0 = is_w0 == Some(true);
        // DDI: the units a hold earned, by its outcome (`rules::ddi`), and
        // those one let go lost.
        let mut lost = None;
        self.ctx.units = match (ev.kind, ev.note_index.and_then(|i| self.judge.note(i))) {
            (JudgeEventKind::Held | JudgeEventKind::LetGo, Some(n)) if self.ruleset.is_ddi() => {
                let dropped = (ev.kind == JudgeEventKind::LetGo).then_some(ev.song_time);
                let earned = ddi::units_earned(n.seconds, n.end_seconds, dropped);
                if dropped.is_some() {
                    lost = Some(ddi::hold_units(n.end_seconds - n.seconds) - earned);
                }
                earned
            }
            _ => 0,
        };
        self.tally.hold_units += self.ctx.units;
        let combo_before = self.combo;
        match ev.kind {
            JudgeEventKind::Tap(j, _) => {
                if combo.neutral == Some(j) {
                    // Neither adds to nor breaks the combo.
                } else if j <= combo.continue_min {
                    // A jump adds one a note where the ruleset says so.
                    let notes = if combo.per_row && combo.jumps_add_each {
                        ev.note_index
                            .and_then(|i| self.judge.note(i)?.row)
                            .map_or(1, |r| self.judge.rows()[r].size)
                    } else {
                        1
                    };
                    self.combo += hit_times * notes;
                    times = hit_times;
                } else {
                    self.combo = 0;
                    times = miss_times;
                }
            }
            JudgeEventKind::Held => {
                if combo.held_increments {
                    self.combo += 1;
                }
            }
            JudgeEventKind::LetGo => {
                if combo.let_go_breaks {
                    self.combo = 0;
                }
            }
            JudgeEventKind::HitMine => {
                if combo.mine_breaks {
                    self.combo = 0;
                }
            }
            // DDR: "avoided shock arrows ... increment the combo by one";
            // stepping on one breaks it (X onwards).
            JudgeEventKind::AvoidShock => self.combo += 1,
            JudgeEventKind::HitShock => self.combo = 0,
            JudgeEventKind::Boo => {}
            // `HandleComboInternal`: the holds kept add to the combo (one
            // under per-row combo), a missed one breaks it.
            JudgeEventKind::Checkpoint { held, missed, .. } => {
                if missed > 0 {
                    self.combo = 0;
                    times = miss_times;
                } else if combo.per_row {
                    self.combo += hit_times;
                    times = hit_times;
                } else {
                    self.combo += u32::from(held) * hit_times;
                    times = hit_times;
                }
            }
        }
        self.max_combo = self.max_combo.max(self.combo);
        self.follow_course(ev, combo_before, lost);
        self.tally.record_times(&ev.kind, times);
        if w0 {
            self.tally.w0 += times;
        }
        self.ctx.combo = self.combo;
        self.ctx.w0 = w0;
        self.ruleset.score.on_event(ev, &self.ctx);
        self.note_score(ev.song_time);
        self.gauge_event(ev);
        let flash = match ev.kind {
            JudgeEventKind::Tap(j, delta) => Some((j, if j.is_miss() { 0.0 } else { delta })),
            // A stray press counted (here, with the tally and the score,
            // so a replay shows it where the play did): its word where
            // the ruleset has one.
            JudgeEventKind::Boo if self.ruleset.names.boo.is_some() => Some((Judgement::Miss, 0.0)),
            _ => None,
        };
        if let Some((judgement, delta_seconds)) = flash {
            self.last_flash = Some((
                JudgementFlash {
                    judgement,
                    delta_seconds,
                    age: 0.0,
                    combo_at: self.combo,
                    w0: is_w0,
                    boo: ev.kind == JudgeEventKind::Boo,
                },
                ev.song_time,
            ));
        }
    }

    /// [`Player::course`] after a scored event under DDI (`combo_before`
    /// the combo before it, `lost` the units a hold let go lost): a note
    /// in combo, a break, a hold let go. Anything else the course does not
    /// know, or a combo that does not follow it, leaves no course (no
    /// hint is then made of it).
    fn follow_course(&mut self, ev: &JudgeEvent, combo_before: u32, lost: Option<u32>) {
        let Some(course) = &mut self.course else {
            return;
        };
        let known = match ev.kind {
            JudgeEventKind::Tap(j, _)
                if self.combo == combo_before + 1 && j <= self.ruleset.combo.continue_min =>
            {
                course.continued();
                true
            }
            JudgeEventKind::Tap(j, _) if self.combo == 0 && j > self.ruleset.combo.continue_min => {
                // A Miss on a hold's or a roll's head: the hold neither
                // kept nor let go (what the next letter's hint reads).
                let head = j == Judgement::Miss
                    && ev.note_index.and_then(|i| self.judge.notes().get(i)).is_some_and(|n| {
                        matches!(n.note.kind, NoteKind::HoldHead { .. } | NoteKind::RollHead { .. })
                    });
                if head {
                    course.broke_on_head();
                } else {
                    course.broke(Breaker::Tap(j));
                }
                true
            }
            JudgeEventKind::HitMine if self.combo == 0 => {
                course.broke(Breaker::Mine);
                true
            }
            JudgeEventKind::LetGo => lost.map(|l| course.let_go(l)).is_some(),
            JudgeEventKind::Held | JudgeEventKind::Boo => true,
            _ => false,
        };
        if !known || course.combo() != self.combo {
            self.course = None;
        }
    }

    /// A battle shock stepped on under a ruleset without the lane lock
    /// (`crate::battle`, D1 and D3; under DDI it is a mine,
    /// [`Player::shock_is_mine`]): the ruleset's miss to the gauge, the
    /// combo broken where the ruleset's mines break it; never the score,
    /// the counts or the timeline.
    fn hazard_event(&mut self, ev: &JudgeEvent) {
        self.skin_event(ev.lane, SkinEventKind::HitMine, ev.song_time);
        if self.ruleset.combo.mine_breaks {
            self.combo = 0;
            self.ctx.combo = 0;
        }
        let miss = JudgeEvent {
            note_index: None,
            kind: JudgeEventKind::Tap(Judgement::Miss, 0.0),
            ..*ev
        };
        self.gauge_event(&miss);
    }

    /// `ev` to the gauge, and what follows from its life: the life's
    /// record, the gauge's first fail, the fail policy.
    fn gauge_event(&mut self, ev: &JudgeEvent) {
        // A player failed and playing on gets no life back (StepMania's
        // `LifeMeterBar::ChangeLife`: "no point in letting them fill up
        // the bar again").
        if !self.failed && !self.quit {
            self.ruleset.gauge.on_event(ev, &self.ctx);
        }
        // A step's breather: never below its floor until the boundary.
        if self.breathing(ev.song_time) && self.ruleset.gauge.life() < self.rule.floor {
            self.ruleset.gauge.set_life(self.rule.floor);
        }
        // Life out with a rung below: not out, a step down (made once the
        // event is applied, [`Player::apply`]), the life given back.
        if self.stepping.is_none()
            && !self.failed
            && !self.quit
            && self.can_step(ev.song_time)
            && self.ruleset.gauge.failed()
            && self.ruleset.gauge.set_life(self.rule.life)
        {
            self.stepping = Some(ev.song_time);
        }
        let life = self.ruleset.gauge.life();
        if self.life.last().is_none_or(|l| l.1 != life) {
            // In time order: a press judged after a miss in the same
            // update may be stamped a little before it.
            let at = ev.song_time.max(self.life.last().map_or(f64::MIN, |l| l.0));
            self.life.push((at, life));
        }
        self.track_clean(ev);
        if self.gauge_failed_at.is_none() && self.ruleset.gauge.failed() {
            self.gauge_failed_at = Some(ev.song_time);
        }
        if !self.failed && !self.quit && self.ruleset.gauge.failed() {
            match self.ruleset.fail {
                FailPolicy::Immediate => {
                    self.failed = true;
                    self.finished = true;
                    self.ended_at = Some(ev.song_time);
                }
                FailPolicy::ImmediateContinue => self.failed = true,
                FailPolicy::EndOfSong { .. } | FailPolicy::Off => {}
            }
        }
    }

    /// The notes a frame has to look at, in chart order: every note whose
    /// span can reach the field, every note not over yet (an active hold
    /// rides the receptor, a held-back note may snap to it), and every
    /// note a press may have struck already.
    fn notes_to_walk(&self, scroll: &ScrollState, song_time: f64) -> std::ops::Range<usize> {
        let whole = 0..self.judge.notes().len();
        let Some(reach) = self.reach.as_deref().filter(|_| scroll.runs_forward()) else {
            return whole;
        };
        let passed = reach.partition_point(|r| scroll.y_displayed(r.far.0, r.far.1) < -2.0);
        let start = passed.min(self.judge.first_open());
        // Past the top: the notes no press has reached and none is about
        // to snap onto the receptor from up there.
        let not_yet = (song_time + self.frame_interval / 2.0).max(self.judge.struck_until());
        let end = reach.partition_point(|r| {
            r.head.1 <= not_yet
                || scroll.y_displayed(r.head.0, r.head.1) <= self.options.visible_range
        });
        start..end.max(start)
    }

    /// Render snapshot for a frame presented at `predicted_present`.
    pub fn frame(&self, predicted_present: HostTime) -> Frame {
        let song_time = self.clock.render_time(predicted_present);
        let scroll = ScrollState::at(self.options.scroll, &self.timing, song_time);
        let beat = scroll.beat();
        let visible_range = self.options.visible_range;
        let age = |at: f64| (song_time - at).max(0.0) as f32;

        let walked = self.notes_to_walk(&scroll, song_time);
        let mut notes = Vec::with_capacity(walked.len().min(NOTES_RESERVED));
        let mut holding = vec![None; usize::from(self.lanes)];
        // After an immediate fail nothing is judged any more, so draw nothing:
        // the field goes blank while the shell fades the music out.
        let field_cleared = self.failed && matches!(self.ruleset.fail, FailPolicy::Immediate);
        let blind = self
            .shock_blind
            .filter(|&(from, until)| song_time >= from && song_time < until);
        for (note_index, n, &(head_beat, tail_beat)) in
            walked.map(|i| (i, &self.judge.notes()[i], &self.displayed[i]))
        {
            if field_cleared {
                break;
            }
            // A shock stepped on: the notes still to come vanish a moment.
            if blind.is_some() && n.state == NoteState::Pending {
                continue;
            }
            // Taken away by a step down.
            if n.state == NoteState::Removed {
                continue;
            }
            let kind = match n.note.kind {
                NoteKind::Tap => match n.state {
                    NoteState::Hit { .. } => continue,
                    _ => SpriteKind::Tap,
                },
                NoteKind::Lift => match n.state {
                    NoteState::Hit { .. } => continue,
                    _ => SpriteKind::Lift,
                },
                NoteKind::HoldHead { .. } | NoteKind::RollHead { .. } => {
                    if n.state == NoteState::Held {
                        continue;
                    }
                    // A boosted hold moves as a whole, tail included
                    // (danoniplus scales the freeze bar too).
                    let tail_y = scroll.y_displayed(tail_beat, n.end_seconds)
                        * n.note.speed_mul.unwrap_or(1.0);
                    let active = matches!(n.state, NoteState::HoldActive { .. });
                    let dropped = matches!(n.state, NoteState::LetGo | NoteState::Missed);
                    if let NoteState::HoldActive { life } = n.state
                        && life > 0.0
                        && let Some(h) = holding.get_mut(usize::from(n.note.lane))
                    {
                        *h = Some(if matches!(n.note.kind, NoteKind::RollHead { .. }) {
                            HoldKind::Roll
                        } else {
                            HoldKind::Hold
                        });
                    }
                    if matches!(n.note.kind, NoteKind::HoldHead { .. }) {
                        SpriteKind::HoldHead {
                            tail_y,
                            active,
                            dropped,
                        }
                    } else {
                        SpriteKind::RollHead {
                            tail_y,
                            active,
                            dropped,
                        }
                    }
                }
                NoteKind::Mine => match n.state {
                    NoteState::MineHit => continue,
                    _ => SpriteKind::Mine,
                },
                NoteKind::Shock => match n.state {
                    NoteState::MineHit => continue,
                    _ => SpriteKind::Shock,
                },
                NoteKind::Fake => SpriteKind::Fake,
                NoteKind::Dummy => SpriteKind::Dummy,
                NoteKind::AutoKeysound => continue,
            };
            let mut y = scroll.y_displayed(head_beat, n.seconds);
            if let Some(m) = n.note.speed_mul {
                y *= m;
            }
            // Receptor snap: the frame closest to the note's arrival shows it
            // exactly on the receptor.
            if self.options.receptor_snap
                && n.state == NoteState::Pending
                && (n.seconds - song_time).abs() < self.frame_interval / 2.0
            {
                y = 0.0;
            }
            let (top, bottom) = match kind {
                SpriteKind::HoldHead { tail_y, active, .. }
                | SpriteKind::RollHead { tail_y, active, .. } => {
                    if active {
                        y = y.max(0.0);
                    }
                    (y.max(tail_y), y.min(tail_y))
                }
                _ => (y, y),
            };
            // Skip only when the whole span is off screen: a hold whose head is
            // visible must be drawn even while its tail is still above the top.
            if top < -2.0 || bottom > visible_range {
                continue;
            }
            let beat_pos = n.note.tick.beat();
            let (alpha, glow) = self.options.appearance.visibility(y);
            let hold_life = match n.state {
                NoteState::HoldActive { life } => life,
                NoteState::LetGo | NoteState::Missed => 0.0,
                _ => 1.0,
            };
            notes.push(NoteSprite {
                note_index,
                lane: n.note.lane,
                y,
                kind,
                quantization: n.note.tick.quantization(),
                beat_frac: (beat_pos - beat_pos.floor()) as f32,
                color: n.note.color,
                alpha,
                glow,
                beat: beat_pos as f32,
                hold_life,
            });
        }

        // A battle's shocks, as the skin's mines: those not stepped on,
        // hidden as the notes are.
        if let Some(h) = self.hazards.as_ref().filter(|_| !field_cleared) {
            for (i, m) in h.mines().iter().enumerate() {
                if m.state == crate::battle::HazardState::Hit
                    || (blind.is_some() && m.state == crate::battle::HazardState::Pending)
                {
                    continue;
                }
                let y = scroll.y_displayed(self.hazard_beats[i], m.seconds);
                if !(-2.0..=visible_range).contains(&y) {
                    continue;
                }
                let (alpha, glow) = self.options.appearance.visibility(y);
                let beat_pos = m.tick.beat();
                notes.push(NoteSprite {
                    note_index: HAZARD_INDEX_BASE + i,
                    lane: m.lane,
                    y,
                    kind: SpriteKind::Mine,
                    quantization: m.tick.quantization(),
                    beat_frac: (beat_pos - beat_pos.floor()) as f32,
                    color: None,
                    alpha,
                    glow,
                    beat: beat_pos as f32,
                    hold_life: 1.0,
                });
            }
        }

        let receptors = (0..usize::from(self.lanes))
            .map(|lane| ReceptorState {
                pressed: self.held[lane],
                holding: holding[lane],
                mine: None,
                flash: self.lane_flash[lane]
                    .map(|(j, at)| (j, age(at)))
                    .filter(|(_, a)| *a < FLASH_SECONDS),
            })
            .collect();

        let judgement = self.judgement_flash(song_time);

        let mut flashes: Vec<HoldFlash> = match self.hold_place {
            HoldPlace::None => Vec::new(),
            _ => self
                .hold_flash
                .iter()
                .enumerate()
                .filter_map(|(lane, f)| {
                    let (held, at) = (*f)?;
                    Some(HoldFlash {
                        lane: lane as u8,
                        held,
                        age: age(at),
                    })
                })
                .filter(|f| f.age < self.hold_place.seconds(f.held))
                .collect(),
        };
        if self.hold_place == HoldPlace::Centre {
            // The latest only.
            flashes.sort_by(|a, b| a.age.total_cmp(&b.age));
            flashes.truncate(1);
        }

        Frame {
            song_time,
            beat,
            note_motion: scroll.note_motion(&self.timing),
            roll_window_seconds: self.ruleset.judge.roll_window_seconds(),
            lanes: self.lanes,
            receptors,
            notes,
            judgement,
            holds: HoldJudgements {
                place: self.hold_place,
                flashes,
            },
            combo: self.combo,
            score: self.ruleset.score.view(),
            life: self.ruleset.gauge.life(),
            danger: self.ruleset.gauge.danger(),
            failed: self.failed && self.finished,
            finished: self.finished,
            visible_range,
            appearance: self.options.appearance,
            cover: CoverView {
                cover: self.cover,
                changed: self
                    .cover_changed
                    .map(age)
                    .filter(|&a| a < COVER_LABEL_SECONDS),
            },
        }
    }

    /// Summary of the play so far (final once `finished()`).
    pub fn results(&self) -> Results {
        let mut r = self.results_brief();
        r.timeline = self.timeline.clone();
        r.course = self.course.clone();
        r.holds = (!self.failed).then(|| self.judge.holds());
        r.life = self.life.iter().map(|&(at, life)| [at as f32, life]).collect();
        r
    }

    /// [`Player::results`] without the timeline and the life (which it
    /// would copy) and the holds (which it would count): for what reads
    /// them every frame.
    pub fn results_brief(&self) -> Results {
        let score = self.ruleset.score.view();
        let n = f64::from(self.delta_count);
        let mean_delta = if n > 0.0 { self.delta_sum / n } else { 0.0 };
        let variance = if n > 0.0 {
            (self.delta_sq_sum / n - mean_delta * mean_delta).max(0.0)
        } else {
            0.0
        };
        let mut grade = if self.quit {
            QUIT_GRADE.into()
        } else {
            self.ruleset.grades.grade(&score, &self.tally, self.failed)
        };
        if self.bot && self.ruleset.is_ddi() {
            grade = ddi::bot_grade(&grade).into();
        }
        let battle_mines = self.hazards.as_ref().map(|h| {
            let (hit, avoided) = h.counts();
            BattleMines { hit, avoided }
        });
        Results {
            tally: self.tally,
            max_combo: self.max_combo,
            score,
            grade,
            full_combo: FullCombo::evaluate(&self.tally, &self.ruleset.combo),
            failed: self.failed,
            quit: self.quit,
            fast: self.fast,
            slow: self.slow,
            hits: self.delta_count,
            late_edges: self.late_edges,
            mean_delta,
            stddev_delta: variance.sqrt(),
            transform: self.options.transform,
            lane_map: self.lane_map.clone(),
            seed: self.options.seed,
            appearance: self.options.appearance,
            cover: self.shown_cover,
            scroll_action: self.options.scroll.scroll_action,
            assist: self.assisted(),
            timeline: Vec::new(),
            life: Vec::new(),
            gauge_failed_at: self.gauge_failed_at.map(|t| t as f32),
            ended_at: self.ended_at.map(|t| t as f32),
            ddr: self.ddr_clear(),
            ffr: self
                .ruleset
                .is_ffr()
                .then(|| FfrResult::of(&self.tally, self.max_combo, self.ctx.steps)),
            battle_mines,
            // A shock stepped on is in the tally's mines already where it
            // is one.
            ddi: self.ruleset.is_ddi().then(|| DdiResult {
                lamp: Lamp::of(
                    &self.tally,
                    self.failed,
                    battle_mines
                        .filter(|_| !self.shock_is_mine())
                        .map_or(0, |b| b.hit),
                ),
                sides: self.sides,
            }),
            steps: self.steps.clone(),
            course: None,
            holds: None,
        }
    }

    /// Whether the play is assisted ([`Results::assist`]): its chart, or
    /// its transform.
    fn assisted(&self) -> bool {
        self.chart_assist || self.options.transform.is_assist()
    }

    /// [`Results::ddr`]: under DDR A's rules with a bar, the rank kept by
    /// a play whose gauge never emptied, and its points unless assisted.
    fn ddr_clear(&self) -> Option<DdrClear> {
        let rules = &self.ruleset;
        if !rules.takes_ddr_gauge() || rules.stepmania.life_type != LifeType::Bar {
            return None;
        }
        let cleared = !self.failed && self.gauge_failed_at.is_none();
        let flare = cleared.then(|| rules.gauge.flare_rank().unwrap_or(0));
        let assist = self.assisted();
        Some(DdrClear {
            gauge: rules.stepmania.gauge,
            flare,
            points: flare
                .filter(|_| !assist)
                .and_then(|rank| flare_points(self.meter, rank)),
        })
    }
}

/// DDR's shock arrows as StepMania-format charts write them, a mine in
/// every lane of a row ("only full lines of four or eight Shock Arrows
/// appear", RemyWiki's DDR glossary): those rows become shocks.
fn shock_rows(notes: &mut [Note], lanes: usize) {
    if lanes == 0 {
        return;
    }
    let mut start = 0;
    while start < notes.len() {
        let tick = notes[start].tick;
        let end = start + notes[start..].iter().take_while(|n| n.tick == tick).count();
        let mut mined = vec![false; lanes];
        for n in &notes[start..end] {
            if n.kind == NoteKind::Mine
                && let Some(m) = mined.get_mut(usize::from(n.lane))
            {
                *m = true;
            }
        }
        if mined.iter().all(|&m| m) {
            for n in &mut notes[start..end] {
                if n.kind == NoteKind::Mine {
                    n.kind = NoteKind::Shock;
                }
            }
        }
        start = end;
    }
}

/// Only taps, as FFR's rules play a chart
/// ([`JudgeTable::taps_only`](crate::rules::JudgeTable::taps_only)): a
/// hold's or roll's head a tap, the rest left out.
fn taps_only(notes: &mut Vec<Note>) {
    notes.retain_mut(|n| match n.kind {
        NoteKind::Tap => true,
        NoteKind::HoldHead { .. } | NoteKind::RollHead { .. } => {
            n.kind = NoteKind::Tap;
            true
        }
        NoteKind::Mine
        | NoteKind::Lift
        | NoteKind::Fake
        | NoteKind::Shock
        | NoteKind::AutoKeysound
        | NoteKind::Dummy => false,
    });
}

/// `seconds` to the nearest microsecond, as the input log keeps it
/// ([`crate::history::PlayLog::encode`]).
pub(crate) fn to_microsecond(seconds: f64) -> f64 {
    if seconds.is_finite() {
        (seconds * 1e6).round() / 1e6
    } else {
        seconds
    }
}

#[cfg(test)]
mod tests;
