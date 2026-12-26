//! A stage of a multiplayer match played on this device with CPU
//! opponents (plan `multiplayer-prototype-progress`, M3): the
//! opponents judged beside the play each frame, what the play shows of
//! them, and the stage's outcome as the room's ranking, so that neither
//! shell keeps a copy.
//!
//! What a room shows of a competitor's score and ranks by after life is
//! DDI's score, the sum (round 3b): a CPU's is its own, since it plays the
//! chart a person is given (`cpu-play-v1`, `ddi_engine::cpu::CPU_PLAY`;
//! before it, a tap-only copy's score was put on the chart's scale,
//! `CPU_SCORE_V0`, retired).
//!
//! The battle is [`BattlePreset::GaugeSurvivalV0`] or, where the match's
//! Attacks rule is On, [`BattlePreset::GaugeAttacksV0`] (PROVISIONAL, named
//! in `ddi_room::battle`): each competitor's life is their own gauge under
//! the match's rules (DDI with the match's difficulty and Boos,
//! [`stage_ruleset`]); an empty gauge is out of the stage. The stage is decided once at most
//! one competitor is still in; a local winner then plays on to the song's
//! end with its fail turned off (nothing after changes the result). The
//! CPUs ([`ddi_engine::cpu::Opponent`]) play the chart itself (holds kept,
//! rolls re-tapped, lifts and its mines; `cpu-play-v1`) at an absolute
//! level; battle shocks put into their plays (M8b) are
//! judged by their own players and responded to by level alone
//! (`ddi_engine::cpu::MINE_RESPONSE_V0`); their life is their
//! engine-judged gauge, nothing else.
//!
//! An online room's stage (M5d) is played on each member's own device:
//! the others are not judged here, nor shown during the play in this
//! prototype ([`StageSetup::others`]); nothing is decided on this device,
//! and the stage's outcome carries the local player's own run
//! ([`StageOutcome::mine`]) for the room, which ranks everyone's.
//!
//! The battle's moments as the local player lives them (M4): the stage's
//! opening, life critical, the players left, out, the outcome and the
//! winner's finished song ([`Battle::take_events`]), which the
//! announcer's battle lines speak or the play shows
//! (`crate::announcer::battle`).
//!
//! Each CPU's judged moments feed its miniature field ([`feed`], M6): the
//! chart they play (the chart itself: holds as held or let go, rolls,
//! lifts and its mines), shown on this play's song clock.

pub mod attacks;
pub mod cpus;
pub mod feed;
pub mod live;
pub mod marks;

use std::rc::Rc;

use ddi_chart::Song;
use ddi_engine::cpu::Opponent;
use ddi_engine::judge::JudgeEvent;
use ddi_engine::player::Player;
use ddi_engine::rules::{Ruleset, ScoreView};
use ddi_l10n::msg::room as m;
use ddi_library::announcer::{Battle as Event, SURVIVOR_MILESTONES};
use ddi_room::attacks::{AttackEvent, RosterSeat, SETTLEMENT, Settling, StageRoster};
pub use ddi_room::attacks::{BlockReason, Targeting};
use ddi_room::battle::decided;
use ddi_room::{Entrant, Finisher, ParticipantId, Run, RunDetail, StageId};
use ddi_ui::state::achievements::OwnStage;
pub use ddi_ui::state::room::StageRules;
pub use ddi_ui::state::room::AttackSummary;
pub use ddi_ui::state::room::StageSetup;
use ddi_ui::state::room::{
    CpuSeat, MatchEnd, Refusal, RoomClient, StageOrder, run_detail,
};

/// The policies in the order a press cycles them (D8), and each one's
/// number in a play's log (`ddi_engine::history::PolicyChange`).
pub const POLICIES: [Targeting; 3] = Targeting::ALL;

/// The policy after `t` in the cycle.
pub fn next_policy(t: Targeting) -> Targeting {
    let i = POLICIES.iter().position(|p| *p == t).unwrap_or(0);
    POLICIES[(i + 1) % POLICIES.len()]
}

/// A policy's number in a play's log.
pub fn policy_code(t: Targeting) -> u8 {
    POLICIES.iter().position(|p| *p == t).unwrap_or(0) as u8
}

/// The policy a log's number names (none: one this build does not know).
pub fn policy_of(code: u8) -> Option<Targeting> {
    POLICIES.get(usize::from(code)).copied()
}

/// The ruleset a stage of a match under `rules` (`MatchRules`: D0, DDI
/// with the match's difficulty and Boos) is played with by everyone in
/// it, the CPUs included: `presets::ddi()` with those options, nothing of
/// the player's own (never Practice, whatever their settings say), its
/// fail immediate (an empty life is out of the stage). DDI plays every
/// chart alike, so the chart is not asked.
pub fn stage_ruleset(rules: &StageRules) -> Ruleset {
    rules.build()
}

/// Whether a stage with attacks raises the speed `settings` would play
/// chart `chart` of `song` at (`ddi_ui::state::battle_plan::raised_speed`:
/// D5, an extreme slow setting would read further ahead than an attack
/// may wait): what its prompt says.
pub fn stage_speed_raised(
    song: &Song,
    chart: usize,
    settings: &ddi_ui::state::settings::Settings,
) -> bool {
    let mut options = settings.play_options(None);
    options.scroll.speed = ddi_engine::scroll::speed_for_chart(
        song,
        chart,
        options.scroll.speed,
        settings.speed_source,
    );
    ddi_ui::state::battle_plan::raised_speed(song, chart, &options).is_some()
}

/// DEVELOPMENT ONLY: the first section of battle shocks chart `chart` of
/// `song` has from beat `beat` on under `judge` (`ddi_engine::battle::schedule`,
/// drawn from `seed`), put into `player`'s play: what it put in, if any.
pub fn dev_shocks(
    player: &mut Player,
    song: &Song,
    chart: usize,
    beat: u32,
    seed: u64,
) -> Option<ddi_engine::battle::Section> {
    let schedule = ddi_engine::battle::schedule(song, chart, &player.ruleset().judge, seed);
    let every = ddi_engine::battle::PLACEMENT.every_beats.max(1);
    let first = beat.div_ceil(every) as usize;
    let section = schedule.into_iter().skip(first).flatten().next()?;
    player.add_hazards(&section.cells).ok()?;
    Some(section)
}

/// The seed a stage's battle draws its sections and ties from: the
/// stage's and its CPUs' (the match's profile), so that two stages on the
/// same chart differ.
pub fn battle_seed(setup: &StageSetup) -> u64 {
    setup
        .cpus
        .iter()
        .fold(setup.stage.0.wrapping_mul(0x9E37_79B9_7F4A_7C15), |s, c| {
            s.rotate_left(7) ^ c.seed
        })
}

/// An opponent as the play shows it, in its stable slot.
#[derive(Clone, Debug, PartialEq)]
pub struct OpponentView {
    pub participant: ParticipantId,
    /// "CPU 2", in the UI's language (a roster's name is data); shared
    /// with the battle's seat, so that a frame's views copy no text.
    pub name: Rc<str>,
    /// A CPU's level, from 1 to ten (drawn as stars); none for a person.
    pub level: Option<u8>,
    /// Its gauge's life, `0..=1`.
    pub life: f32,
    /// Out of the stage: its gauge emptied, or it left.
    pub out: bool,
    /// Out because it left the stage (a quit, a connection lost for
    /// good: a live stream's forfeit), not by its life: its field says
    /// so, and it ranks last as the stage ranks a forfeit.
    pub left: bool,
    /// Failed and playing on (Charts: Adaptive's Play on at the easiest
    /// chart, room model revision 15): out for the battle, never
    /// [`OpponentView::out`]; its field dimmed and saying so, its score
    /// still counting.
    pub failed: bool,
    /// Its score as a fraction of the best its notes give (the percent),
    /// and as the room shows it and ranks by it under DDI: the sum (a
    /// CPU's its own: it plays the whole chart); none under another
    /// ruleset. Then its combo.
    pub score: f64,
    pub sum: Option<i64>,
    pub combo: u32,
    /// Its attack power as a share of the bar and whether the bar is
    /// full, where the battle has attacks ([`attacks`]).
    pub power: Option<(f32, bool)>,
}

/// A stage's judged outcome, for the room: its confirmed ranking (best
/// first, groups tied), and whether it was decided before the song's end.
#[derive(Clone, Debug, PartialEq)]
pub struct StageOutcome {
    pub stage: StageId,
    pub ranking: Vec<Vec<Finisher>>,
    pub confirmed_early: bool,
    /// The local player's own run: what an online room is told
    /// (`RoomClient::report_run`); the ranking is this device's alone.
    pub mine: Run,
    /// First shared because the last one in was knocked out while the
    /// stage waited on an attack against them (`SETTLEMENT_V1`; the
    /// results say "Drawn: final attack").
    pub drawn_by_final_attack: bool,
    /// How each competitor judged on this device performed (the local
    /// player, a practice's CPUs), for the stage's standings
    /// (`ddi_ui::state::room::run_detail`): the local player's goes with
    /// its report to an online room, a practice's stay with its client.
    pub details: Vec<(ParticipantId, RunDetail)>,
    /// The local player's attack policy as the play left it (changed in
    /// play or not): what the room keeps as theirs for the next stage
    /// where it had attacks ([`report_outcome`]).
    pub targeting: Targeting,
    /// The local player's attacks of the stage, where it had them: whom
    /// they sent how many, who sent them how many, the shocks they
    /// stepped on, a final attack's draw (the results' battle summary).
    pub summary: Option<AttackSummary>,
    /// The local player was not in the stage (they watched it): `mine`
    /// is then no run of theirs (a forfeit's placeholder, never
    /// reported: a watched stage is a practice's, ranked here), and
    /// `details` are the CPUs' alone.
    pub watched: bool,
    /// Round TW7: why this device's Twitch chat could not show during the
    /// stage, where it could not (`PlaySession::take_stage_outcome` sets
    /// it; one quiet line on the stage's results).
    pub chat: Option<ddi_chat::live::Trouble>,
    /// Round A1: the local player's battle marks, highest first: those
    /// their play's end moment read ([`Battle::read_marks`]) that the play
    /// still has. Kept by their own client for the stage's results, never
    /// reported to the room. None for a play left, failed or watched.
    pub marks: Vec<ddi_library::announcer::BattleMark>,
    /// The local player's own play as the Battle goals read it, beside
    /// what the room confirms (`PlaySession::take_stage_outcome` sets it;
    /// never reported to the room). None where they played none: a stage
    /// watched, or left at its prompt.
    pub own: Option<OwnStage>,
}

/// A moment of the battle for the local player, as its queue holds it
/// ([`Battle::take_events`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleMoment {
    /// An event, said by its own line.
    Event(Event),
    /// The last one standing of a stage of exactly two competitors at its
    /// start (the local player and one other, a person or a CPU), decided
    /// during the play with the local player its winner alone, where the
    /// other's going out was a knockout of theirs (an attack they sent
    /// active on them as they went out: [`marks::knockout`], never
    /// guessed; read once this device knows it, [`KNOCKOUT_WAIT`]):
    /// the knockout mark's line is said in the event's place (proposed
    /// after review 8; the maintainer, 2026-12-20: "Knockout!" on a one
    /// against one).
    KnockoutStanding,
}

impl BattleMoment {
    /// The event it is, whatever line says it.
    pub fn event(self) -> Event {
        match self {
            BattleMoment::Event(e) => e,
            BattleMoment::KnockoutStanding => Event::LastOneStanding,
        }
    }
}

/// An attack against the local player, as its warning shows it
/// (`ddi_shell`'s cue by the field's receptors).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Incoming {
    /// Its shocks (all of them, D4: as many as the match's Shocks per
    /// attack).
    pub shocks: u8,
    /// When it was committed, its first shock and when it clears
    /// (judged song seconds).
    pub committed: f64,
    pub first: f64,
    pub clear: f64,
    /// How many more attacks are placed behind it (a chain, up to the
    /// match's Attacks at once).
    pub behind: u16,
}

/// One of the local player's attack relationships, while its attack is
/// on its way or passing (M8 round 3, S5): an attack they sent to an
/// opponent, or one an opponent sent them. What the play draws large
/// (`ddi_shell::attack_links`: a curve at the commitment, the opponent's
/// miniature outlined); CPU against CPU has none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    /// The attack's number in the stage.
    pub attack: u32,
    /// The opponent at its other end: its seat (its place in
    /// [`Battle::views`] and [`Battle::feeds`]).
    pub seat: usize,
    /// The local player sent it (else it is against them).
    pub outgoing: bool,
    /// When this play learned of its commitment (the judged song second
    /// of the frame that ran its checkpoint: what its curve is timed
    /// from), its first shock and when it clears (judged song seconds).
    pub shown_from: f64,
    pub first: f64,
    pub clear: f64,
    /// It waits behind another attack against the same recipient that
    /// has not cleared yet (a chain): shown quieter.
    pub chained: bool,
}

/// An attack's moment for the local player, as the play tells it (M8
/// round 3, S7): one against them committed, or one of their own. Each
/// has a battle line (`battle attack incoming`, `battle attack
/// launched`: [`AttackMoment::event`]), said under the stage's voice
/// (`crate::announcer::battle`); where it was not said, the status
/// line's words tell it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackMoment {
    Incoming,
    Launched,
}

impl AttackMoment {
    /// The battle's event its line names.
    pub fn event(self) -> Event {
        match self {
            AttackMoment::Incoming => Event::AttackIncoming,
            AttackMoment::Launched => Event::AttackLaunched,
        }
    }
}

/// A full bar of the local player's waiting, as the line under it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub targeting: Targeting,
    pub reason: BlockReason,
}

/// An attack between two competitors as someone watching sees it
/// (`watch-v0`: [`Battle::seen_links`]): the seats at its ends (their
/// places in [`Battle::views`] and [`Battle::feeds`]), and its times as a
/// [`Link`]'s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenLink {
    pub attack: u32,
    pub from: usize,
    pub to: usize,
    pub shown_from: f64,
    pub first: f64,
    pub clear: f64,
    /// It waits behind another attack against the same recipient.
    pub chained: bool,
}

impl SeenLink {
    /// The link as `seat`'s own relationship ([`Link`]: what a play
    /// draws for its player), where it is at one of its ends: what a
    /// watcher following `seat` is shown.
    pub fn of(&self, seat: usize) -> Option<Link> {
        let (other, outgoing) = if self.from == seat {
            (self.to, true)
        } else if self.to == seat {
            (self.from, false)
        } else {
            return None;
        };
        Some(Link {
            attack: self.attack,
            seat: other,
            outgoing,
            shown_from: self.shown_from,
            first: self.first,
            clear: self.clear,
            chained: self.chained,
        })
    }
}

/// A stage's moment as someone watching it is told (`watch-v0`), in the
/// status line: nobody's "you". The seats are places in
/// [`Battle::views`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchMoment {
    /// A competitor's life ran out.
    Out { seat: usize },
    /// The stage is decided: this competitor won it alone.
    Won { seat: usize },
    /// The stage is decided with first place shared.
    Drawn,
    /// An attack committed.
    Attack { from: usize, to: usize },
    /// This competitor is the only one still in, with attacks against
    /// them still to come (`settlement-v1`): the stage is not won until
    /// they have passed. Never told where the win comes at once.
    LastStanding { seat: usize },
}

/// The reading horizon a CPU's lead is reckoned from (D5): the local
/// player's own, so that the shocks on its miniature field, drawn under
/// the local player's scroll, come in from the far end as the player's
/// own would. PROVISIONAL (plan `multiplayer-prototype-progress`,
/// M8b).
pub const CPU_HORIZON: &str = "local-player-horizon-v0";

/// The horizon a stage left at its prompt reckons CPUs' leads from (no
/// play to read it from), seconds.
pub const FORFEIT_HORIZON: f64 = 2.0;

/// The live rules whose lead a practice stage's attacks keep: those a room
/// plays live by today (`ddi_room::live::LIVE_V2`, its network's lead
/// `live-v1`'s 1.25 s).
pub const PRACTICE_LEAD: ddi_room::live::LiveRules = ddi_room::live::LIVE_V2;

/// How soon after its checkpoint an attack may land on a practice
/// stage's target reading `horizon_us` ahead (µs): an online room's lead
/// ([`ddi_room::live::LiveRules::lead_us`]: `LEAD_V0` from the horizon
/// and the network's lead), so that practice's attacks land when online's
/// do (the maintainer, 2026-11-13: "Practice should behave similar to how
/// online works, so that practice is more meaningful"). The player's and
/// the CPUs' alike.
pub fn practice_lead_us(horizon_us: i64) -> i64 {
    PRACTICE_LEAD.lead_us(horizon_us)
}

struct Seat {
    seat: CpuSeat,
    opponent: Opponent,
    name: Rc<str>,
    /// From 1.
    level: u8,
    /// Its moments as its miniature field is fed them.
    feed: feed::FieldFeed,
    /// The stage was decided with it the winner (alone or first shared):
    /// it plays the song out and is never put out after it, whatever its
    /// gauge does (the decision stands; [`Seat::out_at`]).
    plays_on: bool,
    /// Its failure was told its field ([`feed::MomentKind::Failed`]: the
    /// stage plays on failed, revision 15).
    failed_told: bool,
    /// An online room's CPU (`ddi_room::live::cpus`): played alike on
    /// every device, its reports sent to the room ([`cpus::Drive`]); its
    /// run sent once its stream ended.
    drive: Option<cpus::Drive>,
    /// The rung of the stage's ladder it started on (room model revision
    /// 23: under Adaptive by its level, `cpu-start-v0`; 0 the stage's
    /// chart).
    start: u8,
}

impl Seat {
    /// When it went out of the stage: its gauge's first emptying, never
    /// once it plays the song out as the decided winner.
    fn out_at(&self) -> Option<f64> {
        if self.plays_on {
            None
        } else {
            self.opponent.out_at()
        }
    }
}

/// A stage played out ([`Battle::play_out`]) takes a step a checkpoint
/// (and a last one): at most this many, a bound should a step ever fail
/// to move it on.
const PLAY_OUT_STEPS: usize = 10_000;

/// How far past a checkpoint and the judge's lag a step of a stage
/// played out judges the CPUs (seconds): enough that each is judged past
/// the checkpoint, whose run waits for the slowest.
const PLAY_OUT_PAST: f64 = 0.001;

/// How long the win's line of a stage of two waits at most to know
/// whether it was a knockout (song seconds from the decision; PROPOSED):
/// practice for a frame or two only ([`Battle::knockout_known`]), an
/// online stage for the news of the other's going out. The room's
/// decision overtakes the frame that tells it, by up to a tick of the
/// room's, and the checkpoints up to it by up to their reports' deadline
/// (`LiveRules::report_deadline_ms`, 750 ms).
const KNOCKOUT_WAIT: f64 = 1.0;

/// The local player's win of a stage of two, its line not said yet
/// ([`Battle::say_win`]).
#[derive(Clone, Copy)]
struct HeldWin {
    /// The other competitor.
    other: ParticipantId,
    /// When the stage was decided (judged song seconds).
    since: f64,
}

/// The opponents of a stage being played.
pub struct Battle {
    setup: StageSetup,
    seats: Vec<Seat>,
    /// The chart as the fields of people draw it: the chart itself (their
    /// streams, the local player's own field).
    track: Rc<feed::TapTrack>,
    /// The chart as the CPUs play it, as their fields draw it (the chart
    /// itself, `cpu-play-v1`: the same copies), and its ladder's (a
    /// step's).
    cpu_track: Rc<feed::TapTrack>,
    cpu_rungs: Vec<Rc<feed::TapTrack>>,
    /// The stage's chart's name as the song list names it (data).
    stage_name: String,
    /// The stage's chart as song select names it in words ([`chart_shown`]).
    stage_shown: String,
    /// An online room's CPUs' battle plan where this device has none of
    /// its own (one watching the stage): made from the chart and the
    /// stage's seed (`LiveOrder::seed`), what puts the room's shocks in.
    cpu_plan: Option<ddi_room::live::plan::BattlePlan>,
    /// The most the whole chart gives (DDI): what a person's stream's
    /// score is read against.
    most: Option<i64>,
    /// A full combo's part of the whole chart (DDI's, `ddi-percent-v1`):
    /// what a person's percent counts their combo part over.
    max: i64,
    /// The attack ledger, where the battle has attacks (a practice's
    /// only: an online stage's would be the room's).
    attacks: Option<attacks::AttackRunner>,
    /// The local player's policy as they have it now (the ledger takes a
    /// change at its next checkpoint).
    policy: Targeting,
    /// The ranking, once decided before the song's end, and whether a
    /// final attack drew it.
    decided: Option<Vec<Vec<Finisher>>>,
    drawn: bool,
    /// When it was decided (the local player's judged song second).
    decided_at: Option<f64>,
    /// At most one competitor left, waiting on an attack against them
    /// (`SETTLEMENT_V1`).
    settling: Option<Settling>,
    /// When someone became last standing (song seconds, `settlement-v1`),
    /// and when the stage was decided, as this device ran it.
    last_standing_at: Option<f64>,
    settled_at: Option<f64>,
    /// The local player's marks as their play's end moment read them
    /// ([`Battle::read_marks`]); none before it.
    marks_read: Option<Vec<ddi_library::announcer::BattleMark>>,
    /// The win of a stage of two whose line is still to be said, and
    /// whether it was a knockout, read once for the line and the mark
    /// ([`Battle::say_win`]).
    held_win: Option<HeldWin>,
    knockout: Option<bool>,
    /// The commitments since they were last taken, worded for a log.
    log: Vec<String>,
    /// The local player's attack moments since they were last taken
    /// ([`Battle::take_attack_moments`]), each with its attack's first
    /// shock (judged song seconds).
    attack_moments: Vec<(AttackMoment, f64)>,
    /// When this play learned of each attack's commitment (its number,
    /// the judged song second): what the local player's links are timed
    /// from ([`Battle::links`]).
    seen: Vec<(u32, f64)>,
    /// Shocks a play refused (arrived too late: a frame stalled past the
    /// lead).
    refused: u32,
    /// The battle's events since they were last taken, and what tells
    /// them: the competitors still in at the last frame, the local
    /// player's life in danger then, and whether its critical moment and
    /// its going out were told (each once a stage).
    events: Vec<BattleMoment>,
    live: usize,
    danger: Option<bool>,
    critical: bool,
    out: bool,
    /// The local player's judged song second, as of the last frame.
    now: f64,
    /// The host second that song second was judged at
    /// ([`Battle::set_frame_host`]), where the session says it.
    frame_host: Option<f64>,
    /// The local player left the stage's play while still in (a forfeit),
    /// at this judged song second ([`Battle::forfeit_now`]): out of the
    /// stage from then, the rest of it watched.
    forfeit: Option<f64>,
    /// The stage's moments for someone watching, since they were last
    /// taken ([`Battle::take_watch_moments`]), and the seats whose going
    /// out was told.
    watch_moments: Vec<WatchMoment>,
    outs_told: Vec<bool>,
    /// A stage the room plays live: its stream, the others' fields and the
    /// room's ledger as told ([`live::Live`]).
    remote_live: Option<live::Live>,
    /// The local player's own play as a field of the stage, fed from its
    /// judged events as the others' are from their streams: what shows
    /// as their miniature once they are out of the stage and follow a
    /// competitor large ([`Battle::own_feed`]); whether its going out was
    /// put in.
    own: feed::FieldFeed,
    own_out: bool,
    /// The stage's ladder where the charts adapt (a match's "Charts:
    /// Adaptive", [`stage_ladder`]): each rung's chart, its copy as the
    /// fields draw it, its name and whether it is above the stage's
    /// chart; empty where the charts are as picked.
    rungs: Vec<Rung>,
    /// The stage's chart's notes and each rung's as DDI's totals count
    /// them, in an online stage whose charts adapt: what each remote
    /// competitor's percent is worked out against as they step
    /// (`live::Shown`, round Y3); empty otherwise.
    counted: Vec<Rc<live::Counted>>,
    /// The stage's ladder as charts (`ddi_engine::cpu::planned_charts`):
    /// what puts a play's steps on the stage's rung numbers by the chart
    /// it plays (a CPU's play is planned from its own start).
    charts: ddi_engine::ladder::Ladder,
    /// The rung the local player starts on (room model revision 23: their
    /// own chart under Adaptive, [`start_rung`]; 0 the stage's chart).
    my_start: u8,
    /// The rung each chart of the song (by its digest) starts on, as
    /// [`start_rung`] has it: what finds each remote competitor's own
    /// start on the ladder (`live::Live::set_starts`).
    start_keys: std::collections::BTreeMap<String, u8>,
}

/// A rung of the stage's ladder as the battle shows it.
#[derive(Clone, Debug)]
pub struct Rung {
    pub chart: usize,
    pub track: Rc<feed::TapTrack>,
    /// Its name as the song list names it (data).
    pub name: String,
    /// It as song select names it in words, with its meter ("HARD 9",
    /// `ddi_ui::screens::select::chart_shown`): the play's chart line.
    pub shown: String,
    /// Harder than the stage's chart (a rung above it).
    pub up: bool,
}

/// The ladder a stage on chart `chart` of `song` steps on where its
/// rules say so (`StageRules::adaptive`; `ddi_engine::ladder`): the
/// song's easier charts in its style, the next first, then its harder
/// ones, the next first, each way cut at the first one the CPUs cannot
/// plan (so everyone has the same ladder), each planned for them once
/// (`ddi_engine::cpu::planned_ladder`), numbered so from 1. Empty where
/// the charts are as picked, and in a stage played on several devices
/// that is not played live (its contract carries the ladder only live:
/// the battle plan's rung digests, a stream's step moments).
pub fn stage_ladder(song: &Song, chart: usize, setup: &StageSetup) -> Vec<ddi_engine::cpu::PlannedRung> {
    if !setup.rules.adaptive() || (setup.remote() && setup.live.is_none()) {
        return Vec::new();
    }
    ddi_engine::cpu::planned_ladder(song, chart)
}

/// The rung of the stage's ladder `ladder` (a stage on chart `chart` of
/// `song`) chart `key` is (room model revision 23: under Adaptive a
/// competitor's own start, a chart of the song by its digest); 0, the
/// stage's chart, where none is named or one this device does not have;
/// for a chart of the song that is no rung, the rung nearest it. Every
/// device has the same charts, so it is the same everywhere.
pub fn start_rung(
    song: &Song,
    chart: usize,
    ladder: &[ddi_engine::cpu::PlannedRung],
    key: Option<&ddi_room::ChartKey>,
) -> u8 {
    let Some(key) = key else {
        return 0;
    };
    let charts = ddi_engine::cpu::planned_charts(chart, ladder);
    let Some(named) = (0..song.charts.len()).find(|&c| song.chart_digest(c).to_string() == key.as_str())
    else {
        return 0;
    };
    if let Some(r) = charts.rung_of_chart(named) {
        return r;
    }
    // A chart of the song that is no rung (a timing of its own, one the
    // CPUs cannot plan, or of the stage chart's slot): the rung nearest
    // it, by slot then meter, the easier of two as near (never a harder
    // chart than the one chosen because it is not a rung).
    let at = |c: usize| (song.charts[c].difficulty as i32, song.charts[c].meter as i32);
    let (d, m) = at(named);
    let line = charts.line();
    line.iter()
        .enumerate()
        .min_by_key(|&(i, &c)| {
            let (cd, cm) = at(c);
            ((cd - d).abs(), (cm - m).abs(), i)
        })
        .and_then(|(_, &c)| charts.rung_of_chart(c))
        .unwrap_or(0)
}

/// The rung each chart of `song` (by its digest) starts a stage on chart
/// `chart` with ladder `ladder` on, as [`start_rung`] has it (a rung's
/// chart its rung, one that is no rung the rung nearest it): what every
/// device draws a competitor's field from, as their own play starts
/// (round RM: before, the others' fields found a start only among the
/// ladder's charts and drew one that is no rung on the stage's chart).
pub fn start_rungs(
    song: &Song,
    chart: usize,
    ladder: &[ddi_engine::cpu::PlannedRung],
) -> std::collections::BTreeMap<String, u8> {
    (0..song.charts.len())
        .map(|c| {
            let key = song.chart_digest(c).to_string();
            let rung = start_rung(song, chart, ladder, Some(&ddi_room::ChartKey::new(key.clone())));
            (key, rung)
        })
        .collect()
}

/// The rung a CPU of level `level` (an index of the ten) starts a stage
/// on chart `chart` of `song` on, with ladder `ladder`
/// (`ddi_engine::ladder::cpu_start`, `cpu-start-v0`): 0 where the stage
/// has no ladder (As picked).
pub fn cpu_start_rung(
    song: &Song,
    chart: usize,
    ladder: &[ddi_engine::cpu::PlannedRung],
    level: u8,
) -> u8 {
    if ladder.is_empty() {
        return 0;
    }
    let charts = ddi_engine::cpu::planned_charts(chart, ladder);
    ddi_engine::ladder::cpu_start(song, &charts, usize::from(level))
}

/// The stage's ladder `ladder` of `song` as the battle shows it: each
/// rung's chart, its copy as the fields draw it, its name and whether it
/// is above the stage's chart.
pub fn ladder_rungs(
    song: &Song,
    ladder: &[ddi_engine::cpu::PlannedRung],
) -> Result<Vec<Rung>, String> {
    ladder
        .iter()
        .map(|r| {
            Ok(Rung {
                chart: r.chart,
                track: Rc::new(feed::TapTrack::full(song, r.chart)?),
                name: ddi_engine::ladder::rung_name(&song.charts[r.chart]),
                shown: chart_shown(song, r.chart),
                up: r.up,
            })
        })
        .collect()
}

/// Chart `chart` of `song` as song select names it in words, with its
/// meter (`ddi_ui::screens::select::chart_shown`; empty where there is no
/// such chart).
pub fn chart_shown(song: &Song, chart: usize) -> String {
    ddi_ui::screens::data::ChartEntry::of_song(song, chart)
        .map(|c| ddi_ui::screens::select::chart_shown(&c).into())
        .unwrap_or_default()
}

/// What the play's chart line shows ([`Battle::chart_line`]): the rung
/// played now (0 the stage's chart) and, once a step has been made, its
/// direction (up) and the song seconds since its boundary, when the new
/// chart's notes began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartLine {
    pub rung: u8,
    pub step: Option<(bool, f64)>,
}

/// A run's detail's charts where `player` (whose play started on rung
/// `start` of the stage's ladder, `charts`; `rungs` as the battle shows
/// them, the stage's chart named `stage_name`) finished on another than
/// the stage's (its name, and whether it is harder; where it started on
/// one of its own, also the stage's), and where it started on another
/// (room model revision 23).
/// By the chart it plays, so a CPU's play (planned from its own start,
/// its rungs numbered from it) reads as a person's.
fn finished_on(
    (rungs, stage_name): (&[Rung], &str),
    charts: &ddi_engine::ladder::Ladder,
    start: u8,
    detail: &mut RunDetail,
    player: &Player,
) {
    let of = |rung: u8| usize::from(rung).checked_sub(1).and_then(|i| rungs.get(i));
    let end = charts.rung_of_chart(player.chart_now()).unwrap_or(player.rung());
    // Started on a chart of their own: the one finished on is named even
    // where it is the stage's, so that the Standings say both.
    detail.chart = match of(end) {
        Some(r) => Some(r.name.clone()),
        None if start != 0 => Some(stage_name.to_string()),
        None => None,
    };
    detail.harder = of(end).is_some_and(|r| r.up);
    detail.start = of(start).map(|r| r.name.clone());
    detail.start_harder = of(start).is_some_and(|r| r.up);
}

/// A competitor's grade as their run ended (round AC): a forfeit QUIT,
/// in place of a letter, as a quit's results say it; out by life or
/// failed F; else the grade their play earned. Never the letter of the
/// few notes judged before a forfeit.
pub fn graded_as_run(detail: &mut RunDetail, run: &Run) {
    match run {
        Run::Forfeit => detail.grade = ddi_engine::player::QUIT_GRADE.into(),
        Run::Out { .. } | Run::Failed { .. } => {
            detail.grade = ddi_engine::rules::ddi::FAILED.into();
        }
        _ => {}
    }
}

/// How a CPU (`opponent`) performed, as judged by its own play (its own
/// score: it plays the whole chart), with the attacks it `launched` and
/// was sent where the stage has them, and the chart it finished on (a
/// rung of `rungs`, the stage's ladder): what a practice's results and an
/// online room's standings show of it, a person's device's and a bot's
/// alike.
pub fn cpu_detail(
    opponent: &Opponent,
    launched: Option<(u32, u32)>,
    rungs: (&[Rung], &str),
    charts: &ddi_engine::ladder::Ladder,
    start: u8,
) -> RunDetail {
    let player = opponent.player();
    let mut detail = run_detail(&player.results_brief(), player.ruleset(), opponent.life(), launched);
    finished_on(rungs, charts, start, &mut detail, player);
    detail.bounded()
}

/// The most points chart `chart` of `song`, whole, gives under `ruleset`
/// (DDI's: 50 a tap-like note and a hold unit; none under another
/// ruleset).
pub fn chart_most(song: &Song, chart: usize, ruleset: &Ruleset) -> Option<i64> {
    song.charts.get(chart)?;
    let whole = ddi_engine::Player::new(song, chart, ruleset.fresh(), Default::default());
    whole.ruleset().score.view().ddi.map(|d| d.most)
}

/// A full combo's part of chart `chart` of `song`, whole, under `ruleset`
/// (DDI's `ddi::full_combo_points` of its tap-like notes, what its
/// percent counts the combo part over, `ddi-percent-v1`; 0 under another
/// ruleset).
pub fn chart_max(song: &Song, chart: usize, ruleset: &Ruleset) -> i64 {
    if song.charts.get(chart).is_none() {
        return 0;
    }
    let whole = ddi_engine::Player::new(song, chart, ruleset.fresh(), Default::default());
    whole.ruleset().score.view().ddi.map_or(0, |d| d.max)
}

/// A score as its percent is shown, a fraction: DDI's percent
/// (`ddi-percent-v1`, the combo in it), else what [`accuracy`] reads.
/// What a miniature and the ladder show of a competitor.
pub fn percent_shown(view: &ScoreView) -> f64 {
    match &view.ddi {
        Some(d) => d.fraction(),
        None => accuracy(view),
    }
}

/// Chart `chart` of `song` as the CPUs play it and their fields draw it:
/// the chart itself where they play it whole (`cpu-play-v1`,
/// [`ddi_engine::cpu::CPU_PLAY`]), its tap-only copy else.
pub fn cpu_track(song: &Song, chart: usize) -> Result<feed::TapTrack, String> {
    match ddi_engine::cpu::CPU_PLAY {
        ddi_engine::cpu::CpuPlay::FullV1 => feed::TapTrack::full(song, chart),
        ddi_engine::cpu::CpuPlay::TapsV0 => feed::TapTrack::new(song, chart),
    }
}

/// A score as a fraction of the chart's best: DDI's accuracy (its
/// proportional part, points over the most the notes played give; not
/// its percent since `ddi-percent-v1`, [`percent_shown`]), else the
/// ruleset's percent, else its money or EX over their most. What CPUs
/// are measured by.
pub fn accuracy(view: &ScoreView) -> f64 {
    if let Some(d) = &view.ddi {
        return d.ratio as f64 / 1_000_000.0;
    }
    view.percent
        .or(view.money.map(|m| m as f64 / 1_000_000.0))
        .or(match (view.ex, view.max_ex) {
            (Some(ex), Some(max)) if max > 0 => Some(f64::from(ex) / f64::from(max)),
            _ => None,
        })
        .or(view.ex_percent)
        .unwrap_or(0.0)
}

/// Where participant `p` is among a stage's fields ([`Battle::views`]'
/// order): a CPU computed here (`seats`), then another device's
/// competitor of a live stage (`live`).
fn seat_in(seats: &[Seat], live: Option<&live::Live>, p: ParticipantId) -> Option<usize> {
    seats.iter().position(|s| s.seat.participant == p).or_else(|| {
        live?
            .seats
            .iter()
            .position(|s| s.participant == p)
            .map(|i| seats.len() + i)
    })
}

/// The CPU computed here that is participant `p`.
fn cpu_in(seats: &[Seat], p: ParticipantId) -> Option<&Seat> {
    seats.iter().find(|s| s.seat.participant == p)
}

impl Battle {
    /// Where participant `p` is among the fields ([`seat_in`]).
    fn seat_of(&self, p: ParticipantId) -> Option<usize> {
        seat_in(&self.seats, self.remote_live.as_ref(), p)
    }

    /// The CPUs of `setup` on chart `chart` of `song` (as played), under
    /// `ruleset` (the player's, its fail immediate: out of the stage),
    /// started at song second `song_offset`; `horizon`, how far ahead the
    /// local player reads (`Player::reading_horizon`, seconds: every
    /// competitor's lead is reckoned from it, [`CPU_HORIZON`]). Refused,
    /// with the engine's reason, where the CPUs cannot plan the chart.
    pub fn new(
        setup: StageSetup,
        song: &Song,
        chart: usize,
        ruleset: &Ruleset,
        song_offset: f64,
        horizon: f64,
        ladder: &[ddi_engine::cpu::PlannedRung],
    ) -> Result<Battle, String> {
        let levels = ddi_engine::cpu::LEVELS;
        let rungs = ladder_rungs(song, ladder)?;
        // People play the chart itself, and so do the CPUs
        // (`cpu-play-v1`): one copy of each chart for both.
        let track = Rc::new(feed::TapTrack::full(song, chart)?);
        let (cpu_track, cpu_rungs) = match ddi_engine::cpu::CPU_PLAY {
            ddi_engine::cpu::CpuPlay::FullV1 => (
                Rc::clone(&track),
                rungs.iter().map(|r| Rc::clone(&r.track)).collect(),
            ),
            ddi_engine::cpu::CpuPlay::TapsV0 => (
                Rc::new(cpu_track(song, chart)?),
                ladder
                    .iter()
                    .map(|r| self::cpu_track(song, r.chart).map(Rc::new))
                    .collect::<Result<Vec<_>, String>>()?,
            ),
        };
        // An online room's CPUs are played alike on every device
        // (`cpus::Drive`, made with the stage's plan in `with_live`), from
        // one song time, under the match's rules alone.
        let online = setup.live.is_some();
        let mut home = None;
        // Each CPU starts on the chart its level is at home on (room
        // model revision 23, `cpu-start-v0`), its play planned from there
        // (the stage's ladder seen from its own rung), the same on every
        // device; each start's plan made once.
        let mut around: Vec<(u8, cpus::Around)> = Vec::new();
        let seats = setup
            .cpus
            .iter()
            .map(|seat| {
                let level = usize::from(seat.level).min(levels - 1);
                let home = cpus::home(&mut home, song, chart)?;
                let start = cpu_start_rung(song, chart, ladder, seat.level);
                let mut opponent = cpus::opponent_from(&mut around, home, ruleset, seat, ladder, start)?;
                if !online {
                    opponent.start(song_offset);
                }
                let mut feed = feed::FieldFeed::new(&cpu_track, opponent.life(), feed::LOCAL_DELAY);
                if let Some(track) = usize::from(start).checked_sub(1).and_then(|i| cpu_rungs.get(i)) {
                    feed.start_on(start, Rc::clone(track));
                }
                // A shock stepped on locks its lane where the rules do
                // (DDI): its miniature shows the lock.
                feed.set_lock(opponent.player().ruleset().judge.lock);
                Ok(Seat {
                    seat: seat.clone(),
                    opponent,
                    // A roster's name is data, the same in every language.
                    name: match &seat.name {
                        Some(n) => n.as_str().into(),
                        None => String::from(m::cpu_name(seat.ordinal)).into(),
                    },
                    level: u8::try_from(level + 1).unwrap_or(u8::MAX),
                    feed,
                    plays_on: false,
                    failed_told: false,
                    drive: None,
                    start,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let live = seats.len() + usize::from(!setup.watching) + usize::from(setup.others);
        let attacks = (setup.battle.attacks() && !setup.remote()).then(|| {
            let lead = practice_lead_us(attacks::micros(horizon));
            let roster = StageRoster {
                // A watcher has no seat: neither a sender nor a target.
                seats: (!setup.watching)
                    .then_some(RosterSeat {
                        participant: setup.me,
                        targeting: setup.targeting,
                        lead_us: lead,
                    })
                    .into_iter()
                .chain(seats.iter().map(|s| RosterSeat {
                    participant: s.seat.participant,
                    targeting: s.seat.targeting,
                    lead_us: lead,
                }))
                .collect(),
                seed: battle_seed(&setup),
            };
            // Its sections placed over every rung at once: safe whatever
            // chart its recipient is on.
            let charts: Vec<usize> = ladder.iter().map(|r| r.chart).collect();
            let placed;
            let over = if charts.is_empty() {
                song
            } else {
                placed = ddi_engine::ladder::merged(song, chart, &charts);
                &placed
            };
            attacks::AttackRunner::new(
                over,
                chart,
                &setup.rules.ruleset,
                &ruleset.judge,
                roster,
                setup.rules.at_once.limit(),
                setup.rules.shocks.count(),
            )
        });
        let charts = ddi_engine::cpu::planned_charts(chart, ladder);
        let my_start = if setup.watching {
            0
        } else {
            start_rung(song, chart, ladder, setup.start.as_ref())
        };
        let mut own = feed::FieldFeed::new(&track, 1.0, feed::LOCAL_DELAY);
        if let Some(r) = usize::from(my_start).checked_sub(1).and_then(|i| rungs.get(i)) {
            own.start_on(my_start, Rc::clone(&r.track));
        }
        let counted = if online && !rungs.is_empty() && ruleset.is_ddi() {
            std::iter::once(chart)
                .chain(rungs.iter().map(|r| r.chart))
                .map(|c| Rc::new(live::Counted::of(song, c, ruleset)))
                .collect()
        } else {
            Vec::new()
        };
        // A device watching an online stage with CPUs and attacks makes
        // the stage's plan itself (a player's comes with its preparation).
        let cpu_plan = match (&setup.live, setup.battle.attacks() && !seats.is_empty()) {
            (Some(order), true) if order.prep.as_ref().and_then(|p| p.plan.as_ref()).is_none() => {
                order
                    .seed
                    .map(|seed| ddi_ui::state::battle_plan::plan(song, chart, &setup.rules, seed))
            }
            _ => None,
        };
        Ok(Battle {
            policy: setup.targeting,
            setup,
            seats,
            own,
            own_out: false,
            track,
            cpu_track,
            cpu_rungs,
            cpu_plan,
            stage_name: song
                .charts
                .get(chart)
                .map(ddi_engine::ladder::rung_name)
                .unwrap_or_default(),
            stage_shown: chart_shown(song, chart),
            most: chart_most(song, chart, ruleset),
            max: chart_max(song, chart, ruleset),
            attacks,
            decided: None,
            drawn: false,
            decided_at: None,
            settling: None,
            last_standing_at: None,
            settled_at: None,
            marks_read: None,
            held_win: None,
            knockout: None,
            log: Vec::new(),
            attack_moments: Vec::new(),
            seen: Vec::new(),
            refused: 0,
            events: Vec::new(),
            live,
            danger: None,
            critical: false,
            out: false,
            now: f64::NEG_INFINITY,
            frame_host: None,
            forfeit: None,
            watch_moments: Vec::new(),
            outs_told: Vec::new(),
            remote_live: None,
            rungs,
            counted,
            charts,
            my_start,
            start_keys: start_rungs(song, chart, ladder),
        })
    }

    /// The rung the local player starts on ([`Battle::new`]'s
    /// [`start_rung`]: 0 the stage's chart).
    pub fn my_start(&self) -> u8 {
        self.my_start
    }


    /// The stage's ladder ([`stage_ladder`]), numbered from 1 as
    /// `Ladder::rungs`: empty where the charts are as picked.
    pub fn rungs(&self) -> &[Rung] {
        &self.rungs
    }

    /// The name of the chart a competitor on rung `rung` plays (none on
    /// the stage's chart).
    pub fn rung_name(&self, rung: u8) -> Option<&str> {
        usize::from(rung)
            .checked_sub(1)
            .and_then(|i| self.rungs.get(i))
            .map(|r| r.name.as_str())
    }

    /// The name of the chart rung `rung` is, the stage's for 0 (a cue's).
    pub fn chart_name(&self, rung: u8) -> Option<&str> {
        match rung {
            0 => Some(self.stage_name.as_str()),
            r => self.rung_name(r),
        }
    }

    /// The chart rung `rung` is (the stage's for 0) as song select names
    /// it in words, with its meter: the play's chart line
    /// (`ddi_shell::battle_cue::draw_chart`).
    pub fn chart_shown(&self, rung: u8) -> Option<&str> {
        match rung {
            0 => Some(self.stage_shown.as_str()),
            r => usize::from(r)
                .checked_sub(1)
                .and_then(|i| self.rungs.get(i))
                .map(|r| r.shown.as_str()),
        }
    }

    /// Where rung `rung` stands among the stage's charts, from the easiest
    /// (negative: below the stage's chart, 0 it, positive above): a step
    /// to a rung standing higher is a step up.
    pub fn rung_height(&self, rung: u8) -> i32 {
        let Some(i) = usize::from(rung).checked_sub(1) else {
            return 0;
        };
        let below = self.rungs.iter().filter(|r| !r.up).count();
        if i < below {
            -(i as i32 + 1)
        } else {
            (i - below) as i32 + 1
        }
    }

    /// The chart line of a competitor who started on rung `start` and
    /// whose steps are `steps` (each its boundary and the rung stepped
    /// to, in order) at song second `t`:
    /// the rung they play from the last boundary passed, and that step's
    /// direction and age. `None` where the stage has no ladder (as
    /// picked, or a song with no other chart to step to).
    pub fn chart_line(
        &self,
        start: u8,
        steps: impl IntoIterator<Item = (f64, u8)>,
        t: f64,
    ) -> Option<ChartLine> {
        if self.rungs.is_empty() {
            return None;
        }
        // From the chart they started on (their own, revision 23).
        let mut line = ChartLine {
            rung: start,
            step: None,
        };
        for (boundary, rung) in steps {
            if boundary > t {
                break;
            }
            let up = self.rung_height(rung) > self.rung_height(line.rung);
            line = ChartLine {
                rung,
                step: Some((up, t - boundary)),
            };
        }
        Some(line)
    }

    /// Whether rung `rung` is above the stage's chart.
    pub fn rung_up(&self, rung: u8) -> bool {
        usize::from(rung)
            .checked_sub(1)
            .and_then(|i| self.rungs.get(i))
            .is_some_and(|r| r.up)
    }


    /// A field's steps not put in yet, from `player`'s (its `field`'s):
    /// each its rung's chart (`stage`, the stage's chart's, for rung 0)
    /// from the boundary and a moment with the life then.
    fn feed_steps(
        stage: &Rc<feed::TapTrack>,
        rungs: &[Rc<feed::TapTrack>],
        charts: &ddi_engine::ladder::Ladder,
        field: &mut feed::FieldFeed,
        player: &Player,
    ) {
        let known = field.steps().count();
        for st in player.steps().iter().skip(known) {
            // On the stage's numbers, by the chart it steps to (a CPU's
            // play numbers its rungs from its own start).
            let to = charts.rung_of_chart(st.chart).unwrap_or(st.rung);
            let rung = match usize::from(to).checked_sub(1) {
                None => stage,
                Some(i) => match rungs.get(i) {
                    Some(r) => r,
                    None => continue,
                },
            };
            field.step(Rc::clone(rung), (st.at, st.boundary, st.tick), to, st.up);
            let life = player.life_at(st.at + 1e-6).clamp(0.0, 1.0);
            field.push(
                rung,
                feed::Moment {
                    at: st.at,
                    tick: st.tick,
                    lane: 0,
                    kind: feed::MomentKind::Step(to),
                    life,
                    combo: player.combo(),
                    out: false,
                    offset: 0.0,
                    w0: None,
                    score: player.ruleset().score.view(),
                },
            );
        }
    }

    /// The stage played live (its setup's [`StageSetup::live`]) through
    /// `handle`, the room's client: the play's stream sent, the others'
    /// fields and the room's attacks read from its frames (`lock`: the
    /// seconds a shock stepped on locks a lane under the stage's rules;
    /// `life`: the life their gauge starts at, the others' fields' until
    /// their streams say).
    pub fn with_live(mut self, handle: live::LiveHandle, lock: Option<f64>, life: f32) -> Battle {
        let Some(order) = self.setup.live.clone() else {
            return self;
        };
        let prep = live::prep_now(&handle, self.setup.stage, &order);
        let (most, max) = (self.most, self.max);
        let attacks = self.setup.battle.attacks();
        let plan = prep
            .as_ref()
            .and_then(|p| p.plan.clone())
            .or_else(|| self.cpu_plan.clone())
            .filter(|_| attacks);
        let streams = self.competes() && prep.is_some();
        // The stage's CPUs, played as every other device plays them.
        let fails_on = self.setup.rules.plays_on_failed();
        for s in &mut self.seats {
            let mut drive = cpus::Drive::new(
                ddi_room::live::cpus::ONLINE_CPUS_V0,
                s.seat.participant,
                plan.as_ref().map(|p| p.checkpoints_us.clone()),
                &mut s.opponent,
            );
            drive.set_fails_on(fails_on);
            s.drive = Some(drive);
        }
        self.remote_live = Some(live::Live::new(
            handle,
            self.setup.stage,
            self.setup.me,
            streams,
            plan,
            prep.map_or(0, |p| p.horizon_us),
            &order.people,
            &self.track,
            lock,
            life,
        ));
        if let Some(l) = self.remote_live.as_mut() {
            l.set_fails_on(fails_on);
            l.set_most(most, max);
            l.set_rungs(self.rungs.iter().map(|r| (Rc::clone(&r.track), r.up)).collect());
            l.set_counted(self.counted.clone());
            l.set_starts(self.start_keys.clone(), self.charts.clone());
            l.said(self.seats.len());
            self.log.push(l.describe());
            if !self.seats.is_empty() {
                self.log.push(format!(
                    "live: stage {}: {} CPUs computed here ({})",
                    self.setup.stage.0,
                    self.seats.len(),
                    ddi_room::live::cpus::ONLINE_CPUS_V0.id
                ));
            }
        }
        self
    }

    /// TESTS: each online CPU as this device computed it (its stream's
    /// end, the attacks put into its play, the song µs it is judged to,
    /// its score and tally): what every device must have alike.
    #[cfg(test)]
    pub(crate) fn cpu_states(&self) -> Vec<String> {
        self.seats
            .iter()
            .map(|s| {
                let d = s.drive.as_ref();
                format!(
                    "{:?} end {:?} applied {:?} late {} score {:?} tally {:?}",
                    s.seat.participant,
                    d.and_then(|d| d.end()),
                    d.map(|d| d.applied().to_vec()),
                    d.map_or(0, |d| d.late),
                    s.opponent.score().ddi.map(|x| x.score),
                    s.opponent.player().tally(),
                )
            })
            .collect()
    }

    /// TESTS: the song µs each online CPU computed here is judged to.
    #[cfg(test)]
    pub(crate) fn cpu_at_us(&self) -> Vec<i64> {
        self.seats
            .iter()
            .filter_map(|s| s.drive.as_ref().map(cpus::Drive::at_us))
            .collect()
    }

    /// Each remote competitor's song clock against the room's as its taps
    /// say it (µs; `live::RemoteSeat::shift_us`), in seat order.
    #[cfg(test)]
    pub(crate) fn remote_shift_us(&self) -> Vec<i64> {
        self.remote_live
            .as_ref()
            .map_or_else(Vec::new, |l| l.seats.iter().map(|s| s.shift_us).collect())
    }

    /// The live stage's own part as this play has it (the debug state's):
    /// whether it streams, whether it has the battle plan, its horizon and
    /// what became of each attack against it.
    pub fn live_state(&self) -> Option<live::LiveState<'_>> {
        self.remote_live.as_ref().map(live::Live::state)
    }

    /// The stage is played live here (`with_live`).
    pub fn is_live(&self) -> bool {
        self.remote_live.is_some()
    }

    /// The room lost the stage's live part (it restarted): the play goes
    /// on unstreamed and its run is reported at its end.
    pub fn live_lost(&self) -> bool {
        self.remote_live.as_ref().is_some_and(live::Live::lost)
    }

    /// Why the seat this stage is watched through (with a room's
    /// audience) ended during it, once it did: its view stops and says
    /// why, with the way back.
    pub fn seat_end(&self) -> Option<&ddi_ui::state::room::SeatEnd> {
        self.remote_live.as_ref().and_then(live::Live::seat_end)
    }

    /// The live stage's seats whose stream is behind (marked stale on
    /// their fields), by their places in [`Battle::views`].
    pub fn stale_seats(&self) -> Vec<usize> {
        let Some(l) = &self.remote_live else {
            return Vec::new();
        };
        let base = self.seats.len();
        l.seats
            .iter()
            .enumerate()
            .filter(|(_, s)| l.stale(s, self.now))
            .map(|(i, _)| base + i)
            .collect()
    }

    /// Its live part this frame: the room's client ticked, the local
    /// play's moments streamed (`human`, while it plays), the room's news
    /// read and what it committed delivered, the stage's decision as the
    /// room confirmed it.
    fn advance_live(&mut self, t: f64, human: Option<&mut Player>, judged: &[JudgeEvent]) -> Option<bool> {
        let me = self.setup.me;
        let mut human = human;
        let in_now = human.as_deref().is_some_and(|h| self.me_in(h));
        let mut l = self.remote_live.take()?;
        self.log.extend(l.sync(t, self.frame_host));
        if let Some(h) = human.as_deref() {
            l.send(t, h, judged);
        }
        l.tick_room();
        let got = match human.as_deref_mut().filter(|_| in_now) {
            Some(h) => {
                let mut deliver = |cells: &[ddi_engine::battle::Hazard]| h.add_hazards(cells).is_ok();
                l.receive(&self.track, t, Some(&mut deliver))
            }
            None => l.receive(&self.track, t, None),
        };
        self.log.extend(got.log);
        // The CPUs computed here, to the room's song time now.
        self.step_online_cpus(&l, &got.others, l.room_now_us(t) + l.cpu_lead_us());
        let base = self.seats.len();
        for (attack, sender, recipient, first_us, delivered) in got.committed {
            let first = first_us as f64 / 1e6;
            if self.competes() && in_now {
                if recipient == me && delivered {
                    self.attack_moments.push((AttackMoment::Incoming, first));
                } else if sender == me {
                    self.attack_moments.push((AttackMoment::Launched, first));
                }
            } else if delivered {
                let seat = |p: ParticipantId| seat_in(&self.seats, Some(&l), p);
                if let (Some(from), Some(to)) = (seat(sender), seat(recipient)) {
                    self.watch_moments.push(WatchMoment::Attack { from, to });
                }
            }
            self.seen.push((attack, t));
        }
        if !self.competes() || !in_now {
            for p in got.outs {
                if let Some(seat) = l.seats.iter().position(|s| s.participant == p && s.out()) {
                    self.watch_moments.push(WatchMoment::Out { seat: base + seat });
                }
            }
        }
        let settling = l.settling;
        self.remote_live = Some(l);
        self.settling = settling.or(self.settling);
        self.note_last_standing();
        self.settle_live(human.as_deref())
    }

    /// The room's decision, once it confirmed the stage: what the local
    /// player is told, as practice's own decision tells it.
    fn settle_live(&mut self, human: Option<&Player>) -> Option<bool> {
        if self.decided.is_some() {
            self.say_win(false);
            return None;
        }
        let human = human.filter(|_| self.competes());
        let decision = self.remote_live.as_ref().and_then(live::Live::decision);
        let Some((ranking, _)) = decision.filter(|(_, early)| *early) else {
            self.tell(human, false);
            return None;
        };
        self.tell(human, true);
        let drawn = self.settling.is_some() && ranking.first().is_some_and(|g| g.len() > 1);
        Some(self.conclude(ranking, drawn, human))
    }

    /// The stage decided during the play with `ranking` (`drawn`: by a
    /// final attack's knockout), as practice decides it and as the room
    /// confirmed it live: what the local player (`human`, competing) is
    /// told, won alone or first shared (out, the elimination told it);
    /// who won it, or that first is shared, for someone watching; the
    /// winners playing on. Whether the local player won it.
    fn conclude(&mut self, ranking: Vec<Vec<Finisher>>, drawn: bool, human: Option<&Player>) -> bool {
        self.settled_at = Some(self.clock());
        let me = self.setup.me;
        let won = human.is_some()
            && ranking.first().is_some_and(|g| {
                g.len() == 1 && g[0].participant == me && g[0].finish == ddi_room::Finish::Survived
            });
        let shared = human.is_some()
            && ranking
                .first()
                .is_some_and(|g| g.len() > 1 && g.iter().any(|f| f.participant == me));
        // Won alone during the play: the last one standing (plan
        // `announcer-revamp`, section 2.21, in place of stage won since
        // step 2, its chain falling back on it); in a stage of two the
        // knockout's line where it was one ([`Battle::say_win`]).
        if won {
            let mut others = ranking.iter().flatten().filter(|f| f.participant != me);
            if let (Some(other), None) = (others.next(), others.next()) {
                self.held_win = Some(HeldWin {
                    other: other.participant,
                    since: self.now,
                });
                self.say_win(false);
            } else {
                self.events
                    .push(BattleMoment::Event(Event::LastOneStanding));
            }
        } else if shared {
            self.events.retain(|m| m.event() != Event::Eliminated);
            self.events.push(BattleMoment::Event(Event::StageDrawn));
        }
        match ranking.first().map(Vec::as_slice) {
            Some([one]) => {
                if let Some(seat) = self.seat_of(one.participant) {
                    self.watch_moments.push(WatchMoment::Won { seat });
                }
            }
            Some([_, _, ..]) => self.watch_moments.push(WatchMoment::Drawn),
            _ => {}
        }
        self.decide(ranking, drawn);
        self.decided_at = match human {
            Some(h) => h.judge().last_time(),
            None => Some(self.now),
        };
        won
    }

    /// The line of the local player's win of a stage of two, where it is
    /// still to be said: the knockout's in the last one standing's place
    /// where it was one, by the knockout mark's own rule, read once for
    /// both ([`Battle::marks_now`]). It waits until this device knows
    /// ([`Battle::knockout_known`]: practice within the judge's lag of
    /// the decision, as a rule in its frame), [`KNOCKOUT_WAIT`] at most,
    /// or is said now with what is known (`last`); once the marks are read
    /// ([`Battle::read_marks`]) it goes by them and waits for nothing.
    fn say_win(&mut self, last: bool) {
        let Some(win) = self.held_win else {
            return;
        };
        let known = last || self.knockout.is_some() || self.knockout_known(win.other);
        if !known && self.now - win.since < KNOCKOUT_WAIT {
            return;
        }
        self.held_win = None;
        let knockout = self
            .knockout
            .unwrap_or_else(|| marks::knockout(&self.sent()));
        self.knockout = Some(knockout);
        self.events.push(if knockout {
            BattleMoment::KnockoutStanding
        } else {
            BattleMoment::Event(Event::LastOneStanding)
        });
    }

    /// Whether this device knows all that says if `other`, out of the
    /// stage as it was decided, was knocked out: when they went out
    /// ([`Battle::out_us_of`]: under Play on known while they play on) and
    /// every attack committed up to then, or that they ended without going
    /// out. In practice, judged here, only a checkpoint up to then may
    /// still have to run ([`Battle::checkpoint_due_by`]). Always where the
    /// stage has no attacks.
    fn knockout_known(&self, other: ParticipantId) -> bool {
        let out = self.out_us_of(other);
        let Some(l) = self.live_attacks() else {
            return out.is_none_or(|out| !self.checkpoint_due_by(out as f64 / 1e6));
        };
        match (out, cpu_in(&self.seats, other)) {
            (Some(out), _) => l.knows_attacks_to(out),
            (None, Some(s)) => s.drive.as_ref().is_some_and(|d| d.end().is_some()),
            (None, None) => l
                .seats
                .iter()
                .any(|r| r.participant == other && r.end.is_some()),
        }
    }

    /// The stage decided with `ranking` (`drawn`: by a final attack's
    /// knockout): kept, its winners playing on.
    fn decide(&mut self, ranking: Vec<Vec<Finisher>>, drawn: bool) {
        self.drawn = drawn;
        self.winners_play_on(&ranking);
        self.decided = Some(ranking);
    }

    /// The local player competes in the stage (they do not watch it).
    pub fn competes(&self) -> bool {
        !self.setup.watching
    }

    /// The local player failed and plays on (revision 15): the stage
    /// plays on failed, their gauge emptied on the easiest chart, still
    /// competing and not left.
    pub fn failed_playing_on(&self, human: &Player) -> bool {
        self.setup.rules.plays_on_failed()
            && self.competes()
            && self.forfeit.is_none()
            && human.gauge_failed_at().is_some()
    }

    /// The local player is still in the stage: competing, their gauge
    /// not emptied and not left ([`Battle::forfeit_now`]).
    pub fn me_in(&self, human: &Player) -> bool {
        self.competes() && self.forfeit.is_none() && human.gauge_failed_at().is_none()
    }

    /// How many competitors are still in (`me`: the local player is; a
    /// local CPU whose gauge has not emptied): a [`Run::Live`] each in
    /// [`Battle::entrants_as`].
    fn still_in(&self, me: bool) -> usize {
        usize::from(me) + self.seats.iter().filter(|s| s.out_at().is_none()).count()
    }

    /// The local player's battle goes on: still in, the stage not won.
    fn me_battling(&self, human: &Player) -> bool {
        !self.won() && self.me_in(human)
    }

    /// The local player leaves the stage's play while still in, at
    /// judged song second `at` (their quit: a forfeit, ranked as one):
    /// out of the stage from then, a target and a sender of attacks no
    /// more; the stage goes on between the others, watched. Whether it
    /// was one (not for a watcher, once out, or after the stage was
    /// decided).
    pub fn forfeit_now(&mut self, at: f64, human: &Player) -> bool {
        if self.decided.is_some() || !self.me_in(human) {
            return false;
        }
        self.forfeit = Some(at);
        if let Some(a) = self.attacks.as_mut() {
            a.out_at(self.setup.me, at);
        }
        if let Some(l) = self.remote_live.as_mut() {
            l.end(ddi_room::live::StreamEnd::Forfeit, at);
        }
        true
    }

    /// The local player left the stage's play while still in.
    pub fn forfeited(&self) -> bool {
        self.forfeit.is_some()
    }

    /// When the local player left the stage's play (judged song second).
    pub fn forfeited_at(&self) -> Option<f64> {
        self.forfeit
    }

    /// Whether anything is left to watch of a stage the local player is
    /// not in (or no longer in): it is not decided and a competitor is
    /// still playing it.
    pub fn goes_on(&self) -> bool {
        if let Some(l) = &self.remote_live {
            return self.decided.is_none()
                && (l.seats.iter().any(|s| s.end.is_none())
                    || self.seats.iter().any(|s| s.out_at().is_none() && !s.opponent.finished()));
        }
        self.decided.is_none()
            && !self.setup.remote()
            && self
                .seats
                .iter()
                .any(|s| s.out_at().is_none() && !s.opponent.finished())
    }

    /// Whether someone is still playing the stage's song as it is shown
    /// here, decided or not (`watch-v1`, the maintainer, 2026-11-13: a
    /// watched stage ends when the winner finishes): a CPU neither out nor
    /// done with the chart; another device's competitor whose stream has
    /// not ended, or whose end its field (drawn the view's delay behind)
    /// has not reached yet. The local player's own play is not counted:
    /// whoever asks is watching.
    pub fn still_playing(&self) -> bool {
        let fails_on = self.setup.rules.plays_on_failed();
        if let Some(l) = &self.remote_live {
            return l.seats.iter().any(|s| match (s.end, s.through_us) {
                (None, _) => true,
                (Some(_), Some(end_us)) => !l.shown_to(end_us, self.now),
                (Some(_), None) => false,
            }) || self.seats.iter().any(|s| {
                (s.out_at().is_none() || fails_on)
                    && s.drive.as_ref().is_some_and(|d| d.end().is_none())
            });
        }
        // A failed CPU plays on to the song's end (revision 15).
        !self.setup.remote()
            && self
                .seats
                .iter()
                .any(|s| (s.out_at().is_none() || fails_on) && !s.opponent.finished())
    }

    pub fn setup(&self) -> &StageSetup {
        &self.setup
    }

    /// DEVELOPMENT ONLY (`--mp-dev-mines`): `section`'s shocks put into
    /// every CPU's play too, at song second `at` (the play's start), and
    /// shown on their fields.
    pub fn dev_shocks(&mut self, section: &ddi_engine::battle::Section, at: f64) {
        for s in &mut self.seats {
            if s.opponent.receive_hazards(&section.cells).is_ok() {
                s.feed.add_hazards(&self.track, &section.cells, at);
            }
        }
    }

    /// The opponents judged to judged song second `t`, beside `human`
    /// judged to it too (`judged`: what it was judged since the last
    /// call); the attack checkpoints everyone has been judged past run,
    /// their commitments delivered (into `human`'s play, a CPU's and its
    /// field). `Some(true)` the moment the stage is decided with the local
    /// player the winner (the session lets them finish the song whatever
    /// their gauge does), `Some(false)` the moment it is decided
    /// otherwise.
    pub fn advance(&mut self, t: f64, human: &mut Player, judged: &[JudgeEvent]) -> Option<bool> {
        if !self.competes() {
            return self.advance_watched(t);
        }
        self.now = t;
        self.feed_own(human, judged);
        if self.remote_live.is_some() {
            return self.advance_live(t, Some(human), judged);
        }
        // The decided winner finishing the song stays in, their gauge
        // emptied or not, as a CPU that won does ([`Seat::out_at`]): a
        // checkpoint still due from before the decision runs.
        let won = self.won();
        if let Some(a) = self.attacks.as_mut() {
            a.judged(self.setup.me, judged);
            if let Some(at) = human.gauge_failed_at().filter(|_| !won) {
                a.out_at(self.setup.me, at);
            }
        }
        self.step_cpus(t);
        // Out of the stage (by life, or left): nothing more is put into
        // their play.
        if won || self.me_in(human) {
            self.run_attacks(Some(human));
        } else {
            self.run_attacks(None);
        }
        self.settle(Some(human))
    }

    /// The local player's judged events as moments of their own field
    /// ([`Battle::own_feed`]): taps with their early or late and inner
    /// window, holds' ends, mines and shocks stepped on, Boos; their
    /// going out (their gauge, or the forfeit) once.
    fn feed_own(&mut self, human: &Player, judged: &[JudgeEvent]) {
        let rungs: Vec<Rc<feed::TapTrack>> = if human.steps().len() > self.own.steps().count() {
            self.rungs.iter().map(|r| Rc::clone(&r.track)).collect()
        } else {
            Vec::new()
        };
        Self::feed_steps(&self.track, &rungs, &self.charts, &mut self.own, human);
        let judge = &human.ruleset().judge;
        let (life, combo) = (human.ruleset().gauge.life().clamp(0.0, 1.0), human.combo());
        let score = human.ruleset().score.view();
        let gone = human.gauge_failed_at().or(self.forfeit);
        for e in judged {
            if let Some(m) = feed::Moment::judged(e, judge, (life, combo, false), score) {
                self.own.push(&self.track, m);
            }
        }
        if let Some(at) = gone
            && !self.own_out
        {
            self.own_out = true;
            self.own.push(
                &self.track,
                feed::Moment {
                    at,
                    tick: ddi_chart::Tick(0),
                    lane: 0,
                    kind: if self.forfeit.is_some() {
                        feed::MomentKind::Left
                    } else {
                        feed::MomentKind::Mark
                    },
                    life: 0.0,
                    combo,
                    out: true,
                    offset: 0.0,
                    w0: None,
                    score,
                },
            );
        }
    }

    /// The local player's own field's place among the fields someone
    /// watching is shown ([`Battle::feeds`]' count: after everyone
    /// else's), where they compete in the stage; none for a watcher.
    pub fn own_seat(&self) -> Option<usize> {
        self.competes().then(|| self.feeds().count())
    }

    /// TESTING ONLY: the fields of a stage judged on this device (CPU
    /// practice: the CPUs') drawn `seconds` behind the song from now, as
    /// a network's streams are ([`feed::FieldFeed::set_delay`]), so that
    /// a test without a room's server sees a delayed field. A live
    /// stage's fields take their delay from the room every frame.
    pub fn delay_fields_for_tests(&mut self, seconds: f64) {
        for s in &mut self.seats {
            s.feed.set_delay(seconds);
        }
    }

    /// The local player's own field as a stream draws it (their judged
    /// play, their going out): their miniature among the others' once
    /// they are out of the stage and follow a competitor large.
    pub fn own_feed(&self) -> &feed::FieldFeed {
        &self.own
    }

    /// The local player as a miniature's opponent (`name`: "You"), as
    /// their own field shows them now.
    pub fn own_view(&self, human: &Player, name: String) -> OpponentView {
        let shown = self.own.shown(self.now);
        let view = human.ruleset().score.view();
        OpponentView {
            participant: self.setup.me,
            name: name.into(),
            level: None,
            life: shown.life,
            out: shown.out,
            left: shown.out && self.own.left(),
            failed: false,
            score: percent_shown(&view),
            sum: view.ddi.map(|d| d.score),
            combo: shown.combo,
            power: None,
        }
    }

    /// The host second (`ddi_platform::HostTime`) the next
    /// [`Battle::advance`]'s song second is judged at: a live stage reads
    /// the room's clock at that time, however long after it the advance
    /// runs (`live::Live::sync`).
    pub fn set_frame_host(&mut self, host: f64) {
        self.frame_host = Some(host);
    }

    /// [`Battle::advance`] for a stage the local player is not in (a
    /// watcher's): its competitors judged to song second `t`, the attacks
    /// between them run and delivered, the stage settled as it comes.
    /// `Some(false)` the moment it is decided.
    pub fn advance_watched(&mut self, t: f64) -> Option<bool> {
        self.now = t;
        if self.remote_live.is_some() {
            return self.advance_live(t, None, &[]);
        }
        self.step_cpus(t);
        self.run_attacks(None);
        self.settle(None)
    }

    /// Each CPU judged to `t`, its judgments to the ledger and to its
    /// field.
    fn step_cpus(&mut self, t: f64) {
        let fails_on = self.setup.rules.plays_on_failed();
        for s in &mut self.seats {
            s.opponent.advance(t);
            let events = s.opponent.take_judged();
            if let Some(a) = self.attacks.as_mut() {
                a.judged(s.seat.participant, &events);
                if let Some(at) = s.out_at() {
                    a.out_at(s.seat.participant, at);
                }
            }
            Self::feed_cpu(&self.cpu_track, &self.cpu_rungs, &self.charts, s, events, fails_on);
        }
    }

    /// A CPU's judgments `events` as moments of its stream: what its field
    /// shows (its steps down drawing the rung's chart).
    fn feed_cpu(
        track: &Rc<feed::TapTrack>,
        rungs: &[Rc<feed::TapTrack>],
        charts: &ddi_engine::ladder::Ladder,
        s: &mut Seat,
        events: Vec<JudgeEvent>,
        fails_on: bool,
    ) {
        Self::feed_steps(track, rungs, charts, &mut s.feed, s.opponent.player());
        let (life, combo, out_at) = (s.opponent.life(), s.opponent.combo(), s.out_at());
        // Its score as the room shows it, for its field shown large.
        let score = s.opponent.score();
        let judge = &s.opponent.player().ruleset().judge;
        // Failed and playing on (revision 15): told once, its field fed
        // on (never out by life).
        if fails_on {
            if let Some(at) = out_at.filter(|_| !s.failed_told) {
                s.failed_told = true;
                s.feed.push(
                    track,
                    feed::Moment {
                        at,
                        tick: ddi_chart::Tick(0),
                        lane: 0,
                        kind: feed::MomentKind::Failed,
                        life: 0.0,
                        combo,
                        out: false,
                        offset: 0.0,
                        w0: None,
                        score,
                    },
                );
            }
            for e in events {
                if let Some(m) = feed::Moment::judged(&e, judge, (life, combo, false), score) {
                    s.feed.push(track, m);
                }
            }
            return;
        }
        for e in events {
            // Nothing after it went out: an online CPU plays on after its
            // gauge emptied (alike on every device), a practice's stops
            // there; either way its field shows it out from then.
            if out_at.is_some_and(|o| e.song_time > o + 1e-6) {
                continue;
            }
            let out = out_at.is_some_and(|o| o <= e.song_time);
            if let Some(m) = feed::Moment::judged(&e, judge, (life, combo, out), score) {
                s.feed.push(track, m);
            }
        }
    }

    /// An online room's CPUs computed here (`cpus::Drive`), with `l`'s
    /// news read this frame (`got`: the shocks against them): the shocks
    /// put in at the song time every device does, their plays judged on
    /// to the room's song time now as this device has it (`limit_us`),
    /// their fields fed and drawn the view's delay behind as the others'
    /// are, their reports and ends to the room, and their runs once
    /// ended.
    fn step_online_cpus(
        &mut self,
        l: &live::Live,
        others: &[(ParticipantId, usize, u32, Vec<ddi_engine::battle::Hazard>)],
        limit_us: i64,
    ) {
        if self.seats.is_empty() {
            return;
        }
        for (cpu, k, attack, cells) in others {
            let Some(s) = self.seats.iter_mut().find(|s| s.seat.participant == *cpu) else {
                continue;
            };
            let Some(d) = s.drive.as_mut() else { continue };
            let at = d.checkpoint_us(*k).unwrap_or(0) as f64 / 1e6;
            if !d.commit(*k, *attack, cells.clone()) {
                ddi_log::debug!(
                    target: "ddi::room",
                    attack = *attack,
                    "an attack on a CPU came after its song time"
                );
                self.log.push(format!(
                    "live: attack {attack} against {} came after its song time: put in at once (this device's copy may differ)",
                    s.name
                ));
            }
            s.feed.add_hazards(&self.cpu_track, cells, at);
        }
        let known = l.known_checkpoints();
        let stage = self.setup.stage;
        let room = &l.handle().room;
        for i in 0..self.seats.len() {
            let s = &mut self.seats[i];
            let Some(d) = s.drive.as_mut() else { continue };
            let (events, ended) = cpus::step(d, &mut s.opponent, room, stage, (known, limit_us));
            s.feed.set_delay(l.field_delay_s(s.seat.participant));
            let fails_on = d.fails_on();
            Self::feed_cpu(&self.cpu_track, &self.cpu_rungs, &self.charts, s, events, fails_on);
            if ended {
                // The ledger is `l`'s, taken out of the battle meanwhile.
                let p = self.seats[i].seat.participant;
                let s = &self.seats[i];
                let detail = cpu_detail(&s.opponent, self.launched_in(Some(l), p), (&self.rungs, &self.stage_name), &self.charts, s.start);
                let s = &self.seats[i];
                if let Some(d) = &s.drive {
                    cpus::report_run(room, stage, d, &s.opponent, detail);
                }
            }
        }
    }

    /// The attack checkpoints every competitor still in has been judged
    /// past (the slowest judge decides, whatever the frames; one whose
    /// play is over has been judged to its end), and their commitments
    /// delivered: into `human`'s play where it is given (while they are
    /// in: not once out, nor after the play), into a CPU's and onto its
    /// field.
    fn run_attacks(&mut self, mut human: Option<&mut Player>) {
        let Some(a) = self.attacks.as_mut() else {
            return;
        };
        let me = self.setup.me;
        let judged_to = |p: &Player| {
            if p.finished() {
                f64::INFINITY
            } else {
                p.judge().last_time().unwrap_or(f64::NEG_INFINITY)
            }
        };
        let until = human
            .as_deref()
            .map(judged_to)
            .into_iter()
            .chain(
                self.seats
                    .iter()
                    .filter(|s| s.out_at().is_none())
                    .map(|s| judged_to(s.opponent.player())),
            )
            .reduce(f64::min);
        let Some(until) = until else {
            return;
        };
        let seats = &self.seats;
        let human_ref = human.as_deref();
        let standing = |p: ParticipantId, at: f64| -> (u32, i64) {
            let player = if p == me {
                human_ref
            } else {
                cpu_in(seats, p).map(|s| s.opponent.player())
            };
            player.map_or((0, 0), |pl| (attacks::life_ppm(pl.life_at(at)), pl.score_at(at)))
        };
        let events = a.run_due(until, &standing);
        for (at, e) in events {
            let AttackEvent::Committed {
                attack,
                sender,
                recipient,
            } = e
            else {
                continue;
            };
            let Some(attack) = a.ledger().attack(attack) else {
                continue;
            };
            let cells = attacks::hazards(attack);
            let committed = at as f64 / 1e6;
            self.seen.push((attack.id, self.now.max(committed)));
            let delivered = if recipient == me {
                human
                    .as_deref_mut()
                    .is_some_and(|h| h.add_hazards(&cells).is_ok())
            } else if let Some(s) = self
                .seats
                .iter_mut()
                .find(|s| s.seat.participant == recipient)
            {
                let ok = s.opponent.receive_hazards(&cells).is_ok();
                if ok {
                    s.feed.add_hazards(&self.track, &cells, committed);
                }
                ok
            } else {
                false
            };
            if !delivered {
                self.refused += 1;
            }
            // The local player's own moments (while they play).
            if human.is_some() {
                let first = attack.cells.first().map_or(at, |c| c.at_us) as f64 / 1e6;
                if recipient == me && delivered {
                    self.attack_moments.push((AttackMoment::Incoming, first));
                } else if sender == me {
                    self.attack_moments.push((AttackMoment::Launched, first));
                }
            } else if delivered {
                // Watched: who attacks whom, nobody's "you".
                let seat = |p: ParticipantId| seat_in(&self.seats, None, p);
                if let (Some(from), Some(to)) = (seat(sender), seat(recipient)) {
                    self.watch_moments.push(WatchMoment::Attack { from, to });
                }
            }
            // As a record (round QL): who by their part alone, never a
            // name (a person's, or a CPU's of the roster).
            let part = |p: ParticipantId| {
                if p == me {
                    "you"
                } else if cpu_in(&self.seats, p).is_some() {
                    "a cpu"
                } else {
                    "a person"
                }
            };
            ddi_log::debug!(
                target: "ddi::room",
                from = part(sender),
                to = part(recipient),
                at_s = (committed * 100.0).round() / 100.0,
                shocks = cells.len(),
                first_s = (attack.cells.first().map_or(0.0, |c| c.at_us as f64 / 1e6) * 100.0).round() / 100.0,
                delivered,
                "an attack committed"
            );
            let name = |p: ParticipantId| {
                if p == me {
                    "you".to_string()
                } else {
                    cpu_in(&self.seats, p).map_or_else(|| format!("{p:?}"), |s| s.name.to_string())
                }
            };
            self.log.push(format!(
                "attack: committed {}→{} at {committed:.2} s, {} shocks from {:.2} s{}",
                name(sender),
                name(recipient),
                cells.len(),
                attack.cells.first().map_or(0.0, |c| c.at_us as f64 / 1e6),
                if delivered {
                    ""
                } else {
                    " (refused: too late)"
                },
            ));
        }
    }

    /// Whether the stage is decided now (`SETTLEMENT_V1`): at most one
    /// competitor in and no attack against anyone still in outstanding;
    /// the ranking then, and what it tells. `human`: the local player's
    /// play (none: a watcher's stage, the CPUs alone).
    fn settle(&mut self, human: Option<&Player>) -> Option<bool> {
        if self.decided.is_some() {
            self.say_win(false);
            return None;
        }
        let human = human.filter(|_| self.competes());
        // Others play on their own devices: nothing is decided here.
        if self.setup.remote() {
            self.tell(human, false);
            return None;
        }
        // Two or more still in: nothing decided and nobody last standing
        // (`SETTLEMENT.decided` and the settling both ask for at most
        // one), without working out everyone's run.
        if self.still_in(human.is_some_and(|h| self.me_in(h))) >= 2 {
            self.note_last_standing();
            self.tell(human, false);
            return None;
        }
        let entrants = self.entrants_as(human.map(|h| self.my_run(h, false)));
        let decided_now = SETTLEMENT.decided(&entrants, &self.outstanding(human));
        if !decided_now {
            self.note_settling(&entrants);
            self.note_last_standing();
        }
        self.tell(human, decided_now);
        if !decided_now {
            return None;
        }
        let (ranking, drawn) = self.rank_now(&entrants);
        Some(self.conclude(ranking, drawn, human))
    }

    /// The attacks still to clear against those in (`human`: the local
    /// player's play; none, a watcher's stage or a play over): an attack
    /// clears once its recipient's play is judged past it.
    fn outstanding(&self, human: Option<&Player>) -> Vec<ParticipantId> {
        let me = self.setup.me;
        self.attacks.as_ref().map_or_else(Vec::new, |a| {
            a.ledger()
                .outstanding()
                .filter(|(p, clear)| {
                    let judged = if *p == me {
                        human.and_then(|h| h.judge().last_time())
                    } else {
                        cpu_in(&self.seats, *p).and_then(|s| s.opponent.player().judge().last_time())
                    };
                    judged.is_none_or(|t| attacks::micros(t) <= *clear)
                })
                .map(|(p, _)| p)
                .collect()
        })
    }

    /// At most one left of `entrants`, an attack against them still to
    /// come: the stage waits for it (`settlement-v1`), from the first
    /// time it does.
    fn note_settling(&mut self, entrants: &[Entrant]) {
        if !decided(entrants) || self.settling.is_some() {
            return;
        }
        let survivor = entrants
            .iter()
            .find(|e| matches!(e.run, Run::Live { .. }))
            .map(|e| e.participant);
        let last_out = entrants
            .iter()
            .filter_map(|e| match e.run {
                Run::Out { at } => Some(attacks::micros(at)),
                _ => None,
            })
            .max();
        if let (Some(survivor), Some(last_out_us)) = (survivor, last_out) {
            self.settling = Some(Settling {
                survivor,
                last_out_us,
            });
        }
    }

    /// `entrants` ranked now (`SETTLEMENT_V1`, over the stage's
    /// checkpoints), and whether a final attack drew it.
    fn rank_now(&self, entrants: &[Entrant]) -> (Vec<Vec<Finisher>>, bool) {
        let checkpoints = self
            .attacks
            .as_ref()
            .map_or(&[][..], |a| a.ledger().checkpoints_us());
        SETTLEMENT.rank(entrants, checkpoints, self.settling, self.setup.rules.rank_by())
    }

    /// The stage's ranking with the local player's run `me` (none: a
    /// watcher's): the one decided during it, else everyone ranked now;
    /// and whether a final attack drew it.
    fn final_ranking(&self, me: Option<Run>) -> (Vec<Vec<Finisher>>, bool) {
        match &self.decided {
            // Under Play on (revision 15) the decision among those still
            // in stands, the failed placed by their scores at the end: the
            // same ranking worked out now (the winner plays the song out,
            // never put out after it; the settling as it was).
            Some(_) if self.failed_play_on(me.as_ref()) => {
                let (ranking, _) = self.rank_now(&self.entrants_as(me));
                (ranking, self.drawn)
            }
            Some(r) => (r.clone(), self.drawn),
            None => self.rank_now(&self.entrants_as(me)),
        }
    }

    /// The stage plays on failed (revision 15) and someone failed (the
    /// local player's run `me`, or a CPU): their places wait for their
    /// scores at the song's end.
    fn failed_play_on(&self, me: Option<&Run>) -> bool {
        self.setup.rules.plays_on_failed()
            && (me.is_some_and(|r| matches!(r, Run::Failed { .. }))
                || self.seats.iter().any(|s| s.out_at().is_some()))
    }

    /// The local player out of the play (out, or `quit` while in: a
    /// forfeit at its judged time): the CPUs and the attacks between them
    /// played out a checkpoint at a time to the song's end, as they would
    /// have gone on (nothing they do depends on the player any more),
    /// the stage settled as it comes.
    pub fn play_out(&mut self, human: &Player, quit: bool) {
        if !self.competes() {
            return self.play_out_as(None);
        }
        if let Some(a) = self.attacks.as_mut() {
            let at = human
                .gauge_failed_at()
                .or(self.forfeit)
                .or_else(|| quit.then(|| human.judge().last_time().unwrap_or(f64::NEG_INFINITY)));
            if let Some(at) = at {
                a.out_at(self.setup.me, at);
            }
        }
        let me = self.my_run(human, quit);
        self.play_out_as(Some(me));
    }

    /// [`Battle::play_out`] with the local player's run `me` (out, or a
    /// forfeit) already given to the ledger; none: a watcher's stage.
    fn play_out_as(&mut self, me: Option<Run>) {
        let mut steps = 0;
        while self.decided.is_none() && steps < PLAY_OUT_STEPS {
            steps += 1;
            let Some(next) = self.attacks.as_ref().and_then(|a| a.next_checkpoint()) else {
                break;
            };
            if self.seats.iter().all(|s| s.out_at().is_some()) {
                break;
            }
            let before = self.attacks.as_ref().map(|a| a.checkpoints().0);
            self.step_cpus(next + ddi_engine::player::JUDGE_LAG + PLAY_OUT_PAST);
            self.run_attacks(None);
            self.settle_quietly(me);
            if self.attacks.as_ref().map(|a| a.checkpoints().0) == before
                && self
                    .seats
                    .iter()
                    .all(|s| s.opponent.finished() || s.out_at().is_some())
            {
                break;
            }
        }
        for s in &mut self.seats {
            // An online room's CPU goes on with the shocks still to come
            // on the devices still playing (`ddi_room::live::cpus`).
            if s.drive.is_none() {
                s.opponent.finish();
            }
        }
    }

    /// [`Battle::settle`] for a play over: decided as it comes, nothing
    /// told (the player's results are on their way).
    fn settle_quietly(&mut self, me: Option<Run>) {
        if self.decided.is_some() || self.setup.remote() {
            return;
        }
        let entrants = self.entrants_as(me);
        if !SETTLEMENT.decided(&entrants, &self.outstanding(None)) {
            self.note_settling(&entrants);
            self.note_last_standing();
            return;
        }
        // Only once the attacks matter: without them a stage played out
        // is ranked at the song's end, as before (a watcher's is decided
        // as it comes either way, as it is while they watch).
        if self.attacks.is_none() && me.is_some() {
            return;
        }
        let (ranking, drawn) = self.rank_now(&entrants);
        self.decide(ranking, drawn);
        self.settled_at = Some(self.clock());
    }

    /// The song second this device's stage stands at: the play's, or past
    /// it the last checkpoint run (a stage played out).
    fn clock(&self) -> f64 {
        let ran = self.attacks.as_ref().and_then(|a| {
            let (run, _) = a.checkpoints();
            a.ledger()
                .checkpoints_us()
                .get(run.checked_sub(1)?)
                .map(|&c| c as f64 / 1e6)
        });
        ran.map_or(self.now, |r| r.max(self.now))
    }

    /// The one left in became last standing (`settlement-v1`): when, once;
    /// told to someone watching ([`WatchMoment::LastStanding`]); the
    /// player's own shows in the status line while it lasts
    /// ([`Battle::last_standing_me`]).
    fn note_last_standing(&mut self) {
        if self.last_standing_at.is_some() || self.decided.is_some() {
            return;
        }
        let Some(s) = self.settling else {
            return;
        };
        self.last_standing_at = Some(self.clock());
        if s.survivor == self.setup.me && self.competes() {
            return;
        }
        if let Some(seat) = self.seat_of(s.survivor) {
            self.watch_moments.push(WatchMoment::LastStanding { seat });
        }
    }

    /// The stage decided with `ranking`: its CPU winners (alone, or first
    /// shared, and still in) play the song out without being put out,
    /// whatever their gauges do after it (the decision stands), as a
    /// person who wins has their fail turned off.
    fn winners_play_on(&mut self, ranking: &[Vec<Finisher>]) {
        let Some(first) = ranking.first() else {
            return;
        };
        for s in &mut self.seats {
            if s.opponent.out_at().is_none()
                && first.iter().any(|f| {
                    f.participant == s.seat.participant && f.finish == ddi_room::Finish::Survived
                })
            {
                s.plays_on = true;
                match s.drive.as_mut() {
                    // Online: its play is the same everywhere whenever the
                    // decision came (it plays on past an emptied gauge
                    // already); only its end is not an out any more.
                    Some(d) => d.plays_on(),
                    None => s.opponent.set_fail(ddi_engine::FailPolicy::Off),
                }
            }
        }
    }

    /// The moments of this frame (before the stage is decided): the local
    /// player's life entering danger while still in (once), going out
    /// (once; it silences the same frame's critical life and players
    /// left), and the players still in becoming one of
    /// [`SURVIVOR_MILESTONES`] (only the count reached, never one passed
    /// over; not at one: that decides the stage; told to someone watching
    /// too, a spectator or a player out of the stage: it is nobody's
    /// "you"). For someone watching, each competitor's going out as well
    /// ([`WatchMoment::Out`]).
    fn tell(&mut self, human: Option<&Player>, decided: bool) {
        let out = human.is_some_and(|h| h.gauge_failed_at().is_some());
        let in_stage = human.is_some_and(|h| self.me_in(h));
        let danger = human.is_some_and(|h| {
            let rules = h.ruleset();
            in_stage && rules.gauge.danger() && !matches!(rules.fail, ddi_engine::FailPolicy::Off)
        });
        let live = usize::from(in_stage)
            + self
                .remote_live
                .as_ref()
                .map_or(usize::from(self.setup.others), live::Live::others_in)
            + self
                .seats
                .iter()
                .filter(|s| s.out_at().is_none())
                .count();
        let milestone = |live: usize, before: usize| {
            (live < before && !decided)
                .then(|| u8::try_from(live).ok())
                .flatten()
                .filter(|n| SURVIVOR_MILESTONES.contains(n))
        };
        if out && !self.out {
            self.out = true;
            self.events.push(BattleMoment::Event(Event::Eliminated));
        } else if in_stage {
            // Entering danger, not in it from the start (a gauge of one
            // life is in danger throughout: nothing crosses).
            if danger && self.danger == Some(false) && !self.critical && !decided {
                self.critical = true;
                self.events.push(BattleMoment::Event(Event::LifeCritical));
            }
            if let Some(n) = milestone(live, self.live) {
                self.events.push(BattleMoment::Event(Event::Survivors(n)));
            }
        } else if let Some(n) = milestone(live, self.live) {
            // Watching (never in, or out of it since an earlier frame).
            self.events.push(BattleMoment::Event(Event::Survivors(n)));
        }
        // Who went out, for someone watching.
        if !in_stage {
            self.outs_told.resize(self.seats.len(), false);
            for (seat, s) in self.seats.iter().enumerate() {
                if s.out_at().is_some() && !self.outs_told[seat] {
                    self.outs_told[seat] = true;
                    self.watch_moments.push(WatchMoment::Out { seat });
                }
            }
        } else {
            // Told once they watch: only what happens from then.
            self.outs_told.clear();
            self.outs_told
                .extend(self.seats.iter().map(|s| s.out_at().is_some()));
        }
        self.danger = Some(danger);
        self.live = live;
    }

    /// The stage's moments for someone watching since the last call
    /// ([`WatchMoment`]), in the order they came.
    pub fn take_watch_moments(&mut self) -> Vec<WatchMoment> {
        std::mem::take(&mut self.watch_moments)
    }

    /// The local player's attack moments since the last call (an attack
    /// against them committed, one of their own launched), in order,
    /// each with its attack's first shock (judged song seconds).
    pub fn take_attack_moments(&mut self) -> Vec<(AttackMoment, f64)> {
        std::mem::take(&mut self.attack_moments)
    }

    /// The battle's events since the last call, in the order they came.
    pub fn take_events(&mut self) -> Vec<BattleMoment> {
        std::mem::take(&mut self.events)
    }

    /// Decided before the song's end.
    pub fn decided(&self) -> bool {
        self.decided.is_some()
    }

    /// The local player won the stage before the song's end and finishes
    /// it.
    pub fn won(&self) -> bool {
        self.decided.as_ref().is_some_and(|r| {
            r.first()
                .is_some_and(|g| g.len() == 1 && g[0].participant == self.setup.me)
        })
    }

    /// The attack ledger, where the battle has attacks.
    pub fn attacks(&self) -> Option<&attacks::AttackRunner> {
        self.attacks.as_ref()
    }

    /// Whether a checkpoint of the attacks this device runs (CPU
    /// practice's; a live room's come from the room) at or before song
    /// second `at` has still to run: it runs once every competitor still
    /// in is judged past it, [`ddi_engine::player::JUDGE_LAG`] behind the
    /// song, so what it commits comes that much after a moment of the
    /// player's own at the same time (round S2b, item 9).
    pub fn checkpoint_due_by(&self, at: f64) -> bool {
        self.remote_live.is_none()
            && self
                .attacks
                .as_ref()
                .and_then(attacks::AttackRunner::next_checkpoint)
                .is_some_and(|cp| attacks::micros(cp) <= attacks::micros(at))
    }

    /// The local player's power bar (its share and whether full), where
    /// the battle has attacks: none once the stage is won or they are
    /// out (plan `multiplayer-ui`: a confirmed winner's power
    /// stops).
    pub fn my_power(&self, human: &Player) -> Option<(f32, bool)> {
        let read = self.attack_read()?;
        self.me_battling(human).then(|| read.bar(self.setup.me))
    }

    /// The live stage's part, where it has attacks (the room's ledger).
    fn live_attacks(&self) -> Option<&live::Live> {
        self.remote_live.as_ref().filter(|_| self.setup.battle.attacks())
    }

    /// Where the stage's attacks are read from, where it has them: the
    /// room's ledger in a live stage, the local runner otherwise.
    fn attack_read(&self) -> Option<AttackRead<'_>> {
        match self.live_attacks() {
            Some(l) => Some(AttackRead::Live(l)),
            None => self.attacks.as_ref().map(AttackRead::Local),
        }
    }

    /// The attack against the local player on its way or passing, as its
    /// warning shows it (none once out or after a confirmed win): the
    /// nearer where more are placed behind it (a chain: said by
    /// `behind`), the next once the first's last shock has passed, none
    /// once every one has (there is no recovery to wait for).
    pub fn incoming(&self, human: &Player) -> Option<Incoming> {
        if !self.me_battling(human) {
            return None;
        }
        self.incoming_of(self.setup.me)
    }

    /// The attack against the competitor in `seat` on its way or passing,
    /// as a watcher following them is shown it ([`Battle::incoming`] for
    /// that competitor): none once they are out or the stage is decided.
    pub fn incoming_for(&self, seat: usize) -> Option<Incoming> {
        if let Some(l) = self.live_attacks() {
            if let Some(s) = self.seats.get(seat) {
                if self.decided.is_some() || s.out_at().is_some() {
                    return None;
                }
                return self.incoming_of(s.seat.participant);
            }
            let r = l.seats.get(seat.checked_sub(self.seats.len())?)?;
            if self.decided.is_some() || r.gone() {
                return None;
            }
            return self.incoming_of(r.participant);
        }
        let s = self.seats.get(seat)?;
        if self.decided.is_some() || s.out_at().is_some() {
            return None;
        }
        self.incoming_of(s.seat.participant)
    }

    fn incoming_of(&self, participant: ParticipantId) -> Option<Incoming> {
        let now = attacks::micros(self.now);
        let read = self.attack_read()?;
        // Another competitor's field in a live stage is drawn the view's
        // delay behind the song: its attack's times are said on the
        // song's clock where that field shows them.
        let d = read.delay_s(participant, self.setup.me);
        let mut all = read.attacks().iter().filter(|x| {
            x.recipient == participant
                && x.state == ddi_room::attacks::AttackState::Active
                && x.clear_us >= now - attacks::micros(d)
        });
        let attack = all.next()?;
        let behind = all.count().min(usize::from(u16::MAX)) as u16;
        Some(Incoming {
            shocks: attack.cells.len().min(usize::from(u8::MAX)) as u8,
            committed: read.committed(attack) + d,
            first: attack.cells.first().map_or(0, |c| c.at_us) as f64 / 1e6 + d,
            clear: attack.clear_us as f64 / 1e6 + d,
            behind,
        })
    }

    /// The local player's attack relationships now ([`Link`]): each attack
    /// they sent or were sent that has not cleared yet, in the order
    /// committed; none once out or after a confirmed win (as the bar and
    /// the warning).
    pub fn links(&self, human: &Player) -> Vec<Link> {
        if !self.me_battling(human) {
            return Vec::new();
        }
        self.attack_links()
            .iter()
            .filter_map(|x| x.of(usize::MAX))
            .collect()
    }

    /// The seats a stage keeps in view where the opponents take turns
    /// (beyond the cap: `ddi_shell::opponents::rotate`): the senders of
    /// the attacks against the local player, then the recipient of their
    /// latest attack, while those attacks last and `after` seconds more
    /// (one rotation turn).
    pub fn kept_seats(&self, human: &Player, after: f64) -> Vec<usize> {
        let Some(a) = self.attacks.as_ref() else {
            return Vec::new();
        };
        if !self.me_battling(human) {
            return Vec::new();
        }
        let me = self.setup.me;
        let now = self.now;
        let lasts = |x: &&ddi_room::attacks::Attack| {
            x.state != ddi_room::attacks::AttackState::Expired
                && x.clear_us as f64 / 1e6 + after >= now
        };
        let seat = |p: ParticipantId| seat_in(&self.seats, None, p);
        let mut kept: Vec<usize> = Vec::new();
        let all = a.ledger().attacks();
        for x in all.iter().filter(|x| x.recipient == me).filter(lasts) {
            if let Some(s) = seat(x.sender).filter(|s| !kept.contains(s)) {
                kept.push(s);
            }
        }
        if let Some(x) = all.iter().rev().find(|x| x.sender == me).filter(lasts)
            && let Some(s) = seat(x.recipient).filter(|s| !kept.contains(s))
        {
            kept.push(s);
        }
        kept
    }

    /// Who attacks whom among the competitors, as someone watching sees
    /// it (`watch-v0`): each attack between two of them that has not
    /// cleared yet, in the order committed; none once the stage is
    /// decided, none against a recipient who went out. The same for
    /// every way of watching (a member who chose Watch, a player out of
    /// the stage, an audience's seat; the maintainer, 2026-11-13): a
    /// player out of the stage is one of the fields too, at
    /// [`Battle::own_seat`], their attacks still on their way from it.
    pub fn seen_links(&self) -> Vec<SeenLink> {
        if self.decided.is_some() {
            return Vec::new();
        }
        let own = self.own_seat();
        self.attack_links()
            .into_iter()
            // Never against the player out of it (an attack on them
            // ends with their going out).
            .filter(|x| x.to != usize::MAX)
            .filter_map(|mut x| {
                if x.from == usize::MAX {
                    x.from = own?;
                }
                Some(x)
            })
            .collect()
    }

    /// The stage's attacks between its competitors not cleared yet, in
    /// the order committed, as [`SeenLink`]s (the local player's seat
    /// `usize::MAX`: what [`SeenLink::of`] of it makes their own
    /// [`Link`]s), none against a competitor out since (the local
    /// player's own going out aside: their callers say). A practice's
    /// from its ledger, timed from when this play learned of each (else
    /// its checkpoint); a live stage's from the room's, each on the
    /// song's clock where its recipient's field shows it (another's: the
    /// view's delay behind).
    fn attack_links(&self) -> Vec<SeenLink> {
        let me = self.setup.me;
        let seat = |p: ParticipantId| {
            if p == me {
                Some(usize::MAX)
            } else {
                self.seat_of(p)
            }
        };
        let base = self.seats.len();
        let gone = |to: usize| match to.checked_sub(base) {
            _ if to == usize::MAX => false,
            None => self.seats[to].out_at().is_some(),
            Some(i) => self.remote_live.as_ref().is_some_and(|l| l.seats[i].gone()),
        };
        // Each attack, when this play learned of it (song seconds) and how
        // far behind the song its recipient's field is drawn (µs).
        let Some(read) = self.attack_read() else {
            return Vec::new();
        };
        let timed: Vec<(&ddi_room::attacks::Attack, f64, i64)> = read
            .attacks()
            .iter()
            .map(|x| {
                let learned = read.learned(x, &self.seen);
                (x, learned, attacks::micros(read.delay_s(x.recipient, me)))
            })
            .collect();
        let now = attacks::micros(self.now);
        let live: Vec<&(&ddi_room::attacks::Attack, f64, i64)> = timed
            .iter()
            .filter(|(x, _, delay)| {
                x.state == ddi_room::attacks::AttackState::Active && x.clear_us >= now - delay
            })
            .collect();
        live.iter()
            .filter_map(|&&(x, learned, delay)| {
                let (from, to) = (seat(x.sender)?, seat(x.recipient)?);
                if gone(to) {
                    return None;
                }
                let d = delay as f64 / 1e6;
                Some(SeenLink {
                    attack: x.id,
                    from,
                    to,
                    shown_from: learned + d,
                    first: x.cells.first().map_or(0, |c| c.at_us) as f64 / 1e6 + d,
                    clear: x.clear_us as f64 / 1e6 + d,
                    chained: live
                        .iter()
                        .any(|(y, _, _)| y.recipient == x.recipient && y.id < x.id),
                })
            })
            .collect()
    }

    /// The local player's full bar waiting, and why (none once out or
    /// after a confirmed win).
    pub fn waiting(&self, human: &Player) -> Option<Waiting> {
        let read = self.attack_read()?;
        if !self.me_battling(human) {
            return None;
        }
        read.waiting(self.setup.me, self.policy)
            .map(|(targeting, reason)| Waiting { targeting, reason })
    }

    /// The stage is played with attacks.
    pub fn has_attacks(&self) -> bool {
        self.setup.battle.attacks()
    }

    /// The local player's attack policy as they have it now, where the
    /// battle has attacks: what the label by the power bar says (none
    /// once out or after a confirmed win, as the bar).
    pub fn policy(&self, human: &Player) -> Option<Targeting> {
        self.attack_read()?;
        self.me_battling(human).then_some(self.policy)
    }

    /// The local player changes their policy to `targeting` at judged
    /// song second `at` (D8: Tab, a pad's View, a tap on the label): the
    /// ledger launches by it from the next checkpoint. Whether it changed
    /// (nothing does without attacks, once out or after a confirmed win).
    pub fn set_targeting(&mut self, targeting: Targeting, at: f64, human: &Player) -> bool {
        if self.policy(human).is_none_or(|p| p == targeting) {
            return false;
        }
        self.retarget(targeting, at);
        true
    }

    /// A policy change as a log kept it (a stage judged again from its
    /// log): given to the ledger whatever the play's state.
    pub fn retarget(&mut self, targeting: Targeting, at: f64) {
        self.policy = targeting;
        if let Some(a) = self.attacks.as_mut() {
            a.retarget(self.setup.me, at, targeting);
        }
        if let Some(l) = self.remote_live.as_mut() {
            l.retarget(at, targeting);
        }
    }

    /// The commitments since the last call, worded for a log (English).
    pub fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }

    /// A live stage's attacks committed against the local player, as each
    /// came (taken, or refused and why).
    pub fn live_incoming(&self) -> &[live::Incoming] {
        self.remote_live.as_ref().map_or(&[], |l| &l.incoming)
    }

    /// Shocks a play refused so far (a frame stalled past the lead).
    pub fn refused(&self) -> u32 {
        self.refused + self.remote_live.as_ref().map_or(0, |l| l.refused)
    }

    /// Decided by a final attack's knockout (`SETTLEMENT_V1`).
    pub fn drawn_by_final_attack(&self) -> bool {
        self.drawn
    }

    /// Waiting on an attack against the last one in.
    pub fn settling(&self) -> Option<Settling> {
        self.settling.filter(|_| self.decided.is_none())
    }

    /// The one competitor still in while attacks against them are still
    /// to come (`settlement-v1`): last standing, not yet the winner.
    pub fn last_standing(&self) -> Option<ParticipantId> {
        self.settling().map(|s| s.survivor)
    }

    /// The local player is last standing (`settlement-v1`): the status
    /// line says so until the stage is won (or they go out).
    pub fn last_standing_me(&self, human: &Player) -> bool {
        self.competes()
            && self.me_in(human)
            && self.last_standing() == Some(self.setup.me)
    }

    /// When someone became last standing and when the stage was decided
    /// (song seconds, as this device ran it; the attack-rate study).
    pub fn last_standing_span(&self) -> (Option<f64>, Option<f64>) {
        (self.last_standing_at, self.settled_at)
    }

    /// The stage waited for an attack against the last one in before it
    /// was decided (`SETTLEMENT_V1`).
    pub fn waited_to_settle(&self) -> bool {
        self.settling.is_some()
    }

    /// When the stage was decided during the play (the local player's
    /// judged song second).
    pub fn decided_at(&self) -> Option<f64> {
        self.decided_at
    }

    /// The chart as people's fields draw it (the chart itself).
    pub fn track(&self) -> &feed::TapTrack {
        &self.track
    }

    /// The chart as seat `seat`'s field draws it ([`Battle::feeds`]'
    /// order): as a CPU plays it ([`cpu_track`]), or the chart people play.
    pub fn track_of(&self, seat: usize) -> &feed::TapTrack {
        if seat < self.seats.len() {
            &self.cpu_track
        } else {
            &self.track
        }
    }

    /// Each opponent's field's stream, in their stable slots' order.
    /// The `i`th CPU's play (read only; none past the CPUs).
    pub fn opponent_player(&self, i: usize) -> Option<&Player> {
        self.seats.get(i).map(|s| s.opponent.player())
    }

    pub fn feeds(&self) -> impl Iterator<Item = &feed::FieldFeed> {
        self.seats.iter().map(|s| &s.feed).chain(
            self.remote_live
                .iter()
                .flat_map(|l| l.seats.iter().map(|s| &s.feed)),
        )
    }

    /// The opponents in their stable slots (the order the room seated
    /// them in).
    pub fn views(&self) -> Vec<OpponentView> {
        let remote = self.remote_live.iter().flat_map(|l| {
            l.seats.iter().map(|s| {
                // As the view shows them: a delay behind.
                let shown = s.feed.shown(self.now);
                let view = s.feed.shown_score(self.now);
                OpponentView {
                    participant: s.participant,
                    name: s.name.clone(),
                    level: None,
                    life: shown.life,
                    out: shown.out,
                    left: shown.out && s.feed.left(),
                    failed: false,
                    // The stream tells DDI's sum alone: the percent is
                    // worked out from it, the W0s it told, its combo part
                    // and the chart's most and full combo's part
                    // (`live::ddi_of_sum`); none without a most.
                    score: match (view.and_then(|v| v.ddi), self.most) {
                        // `percent_shown` of a DDI view.
                        (Some(d), Some(_)) if d.most > 0 => d.fraction(),
                        (None, Some(_)) => 0.0,
                        _ => f64::NAN,
                    },
                    sum: Some(view.and_then(|v| v.ddi).map_or(0, |d| d.score)),
                    combo: shown.combo,
                    power: self
                        .live_attacks()
                        .filter(|_| !s.gone())
                        .map(|l| l.ledger.bar(s.participant)),
                }
            })
        });
        let mut views: Vec<OpponentView> = self
            .seats
            .iter()
            .map(|s| match &self.remote_live {
                // An online room's CPU, as its field shows it: the view's
                // delay behind, as the others' are.
                Some(l) if s.drive.is_some() => {
                    let shown = s.feed.shown(self.now);
                    let view = s.feed.shown_score(self.now);
                    OpponentView {
                        participant: s.seat.participant,
                        name: s.name.clone(),
                        level: Some(s.level),
                        life: shown.life,
                        out: shown.out,
                        left: false,
                        failed: false,
                        score: view.as_ref().map_or(0.0, percent_shown),
                        sum: Some(view.and_then(|v| v.ddi).map_or(0, |d| d.score)),
                        combo: shown.combo,
                        power: self
                            .live_attacks()
                            .filter(|_| s.out_at().is_none())
                            .map(|_| l.ledger.bar(s.seat.participant)),
                    }
                }
                _ => {
                    let score = s.opponent.score();
                    OpponentView {
                        participant: s.seat.participant,
                        name: s.name.clone(),
                        level: Some(s.level),
                        life: s.opponent.life(),
                        out: s.out_at().is_some(),
                        left: false,
                        failed: false,
                        score: percent_shown(&score),
                        sum: score.ddi.map(|d| d.score),
                        combo: s.opponent.combo(),
                        power: self
                            .attacks
                            .as_ref()
                            .filter(|_| s.out_at().is_none())
                            .map(|a| a.bar(s.seat.participant)),
                    }
                }
            })
            .collect();
        views.extend(remote);
        views
    }

    /// The stage's outcome now the play is over: the ranking decided
    /// during the song, else the opponents and the attacks between them
    /// played out ([`Battle::play_out`]: nothing they do depends on the
    /// player any more) and everyone ranked (`SETTLEMENT_V1`); `quit`,
    /// the local player left while still in (a forfeit; never after the
    /// stage was decided).
    pub fn outcome(&mut self, human: &Player, quit: bool) -> StageOutcome {
        let watched = !self.competes();
        // The marks go by `quit` as given (the play left or interrupted),
        // before a forfeit widens it.
        let marked = !quit && !watched;
        let quit = quit || self.forfeit.is_some();
        // A live stage's stream ends before the run reported with it.
        if let Some(l) = self.remote_live.as_mut()
            && !watched
        {
            let at = human.judge().last_time().unwrap_or(0.0);
            // Failed and played on (revision 15): no end by life; a quit
            // a forfeit, the song's end finished.
            let fails_on = self.setup.rules.plays_on_failed();
            let end = match human.gauge_failed_at().filter(|_| !fails_on) {
                Some(out) => ddi_room::live::StreamEnd::Out {
                    at_us: attacks::micros(out),
                },
                None if quit => ddi_room::live::StreamEnd::Forfeit,
                None => ddi_room::live::StreamEnd::Finished,
            };
            l.end(end, at);
        }
        let mine = if watched {
            Run::Forfeit
        } else {
            self.my_run(human, quit)
        };
        // The CPUs computed here judged as far as the room's news allows
        // (to their ends, where the stage's last checkpoints came), their
        // news sent before this device's play goes.
        if let Some(l) = self.remote_live.take() {
            self.step_online_cpus(&l, &[], i64::MAX);
            l.tick_room();
            self.remote_live = Some(l);
        }
        if self.decided.is_none() {
            self.play_out(human, quit);
        } else if self.setup.rules.plays_on_failed() {
            // Decided, the failed CPUs still playing: to their ends, for
            // their final scores (revision 15).
            for s in &mut self.seats {
                if s.drive.is_none() && s.out_at().is_some() {
                    s.opponent.finish();
                }
            }
        }
        let mut details = Vec::new();
        if !watched {
            // Their score as earned, whatever charts it stepped to (as the
            // room compares it under adaptive charts).
            let results = human.results_brief();
            let mut detail = run_detail(
                &results,
                human.ruleset(),
                human.ruleset().gauge.life(),
                self.launched(self.setup.me),
            );
            finished_on((&self.rungs, &self.stage_name), &self.charts, self.my_start, &mut detail, human);
            graded_as_run(&mut detail, &mine);
            details.push((self.setup.me, detail.bounded()));
        }
        details.extend(self.cpu_details());
        let summary = if watched {
            None
        } else {
            self.attack_summary(human)
        };
        let marks = if marked {
            self.marks_kept(human)
        } else {
            Vec::new()
        };
        if self.decided.is_some() {
            // Under Play on (revision 15) the failed placed by their
            // final scores ([`Battle::final_ranking`]).
            let (ranking, _) = self.final_ranking((!watched).then_some(mine));
            return StageOutcome {
                stage: self.setup.stage,
                ranking,
                confirmed_early: true,
                mine,
                drawn_by_final_attack: self.drawn,
                details,
                targeting: self.policy,
                summary,
                watched,
                chat: None,
                marks,
                own: None,
            };
        }
        let (ranking, drawn) = self.rank_now(&self.entrants_as((!watched).then_some(mine)));
        StageOutcome {
            stage: self.setup.stage,
            ranking,
            confirmed_early: false,
            mine,
            drawn_by_final_attack: drawn,
            details,
            targeting: self.policy,
            summary: summary.map(|mut s| {
                s.drawn_by_final_attack = drawn;
                s
            }),
            watched,
            chat: None,
            marks,
            own: None,
        }
    }

    /// The attacks `participant` launched and those sent against it,
    /// where the battle has attacks.
    fn launched(&self, participant: ParticipantId) -> Option<(u32, u32)> {
        self.launched_in(self.remote_live.as_ref(), participant)
    }

    /// [`Battle::launched`] with the live stage's part `live` (where it
    /// is taken out of the battle while it is advanced).
    fn launched_in(&self, live: Option<&live::Live>, participant: ParticipantId) -> Option<(u32, u32)> {
        if let Some(l) = live.filter(|_| self.setup.battle.attacks()) {
            return Some(l.ledger.launched(participant));
        }
        self.attacks.as_ref().map(|a| {
            let s = a.stats(participant);
            (s.launched, s.received)
        })
    }

    /// The local player's attacks of the stage so far, where it has
    /// them ([`AttackSummary`]): every attack committed by them, by
    /// recipient, and against them, by sender (those that expired
    /// included: they were launched), in the order first committed.
    pub fn attack_summary(&self, human: &Player) -> Option<AttackSummary> {
        let me = self.setup.me;
        let read = self.attack_read()?;
        let mut summary = AttackSummary {
            shocks: human.results_brief().battle_mines.map_or(0, |b| b.hit),
            drawn_by_final_attack: self.drawn,
            ..AttackSummary::default()
        };
        for x in read.attacks() {
            let (list, other) = if x.sender == me {
                (&mut summary.sent, x.recipient)
            } else if x.recipient == me {
                (&mut summary.taken, x.sender)
            } else {
                continue;
            };
            match list.iter_mut().find(|(q, _)| *q == other) {
                Some((_, n)) => *n += 1,
                None => list.push((other, 1)),
            }
        }
        Some(summary)
    }

    /// The local player's battle marks now ([`marks`], the highest first),
    /// from their own play `human`: none where they do not compete (a
    /// watched stage), where the play failed (as its end tells it: its
    /// fail, DDI's Failed lamp), or outside DDI (no lamp to tell). The one
    /// way to ask who has which: [`marks::earned`] reads the feats alone.
    pub fn marks_now(&self, human: &Player) -> Vec<ddi_library::announcer::BattleMark> {
        use ddi_engine::rules::ddi::Lamp;
        let has_any = self.competes()
            && !human.failed()
            && human
                .results_brief()
                .ddi
                .is_some_and(|d| d.lamp != Lamp::Failed);
        if has_any {
            marks::earned(&self.mark_facts(human))
        } else {
            Vec::new()
        }
    }

    /// Reads the local player's marks ([`Battle::marks_now`]) at their
    /// play's end moment, once: what the announcer's end is told with
    /// ([`Battle::marks_read`]) and, of them, what the stage's outcome
    /// keeps. A win's line still waiting is said now; where the stage is
    /// not decided yet, its line will go by the knockout read here.
    pub fn read_marks(&mut self, human: &Player) {
        use ddi_library::announcer::BattleMark;
        self.say_win(true);
        let marks = self.marks_now(human);
        self.knockout
            .get_or_insert(marks.contains(&BattleMark::Knockout));
        self.marks_read = Some(marks);
    }

    /// The marks as the play's end moment read them ([`Battle::read_marks`];
    /// none before it).
    pub fn marks_read(&self) -> Option<&[ddi_library::announcer::BattleMark]> {
        self.marks_read.as_deref()
    }

    /// Of the marks read at the play's end moment (none where it never
    /// came), those the play still has as its outcome is made: one that
    /// failed or stepped down after they were read, inside its last
    /// second, keeps none it lost there, and none won there is added.
    fn marks_kept(&self, human: &Player) -> Vec<ddi_library::announcer::BattleMark> {
        let still = self.marks_now(human);
        let mut marks = self.marks_read.clone().unwrap_or_default();
        marks.retain(|m| still.contains(m));
        marks
    }

    /// What the local player's marks are read from at their play's end
    /// ([`marks`], plan `announcer-revamp`, section 2.23): their own play
    /// `human` (its steps, its battle shocks, its life), the attacks they
    /// sent as this device has them (the ledger run here in practice, the
    /// room's as its news came online) and when each recipient went out
    /// where this device knows it ([`Battle::out_us_of`]).
    pub fn mark_facts(&self, human: &Player) -> marks::Facts {
        let sent = self.sent();
        let climb = (!self.rungs.is_empty()).then(|| marks::Climb {
            start: self.rung_height(self.my_start),
            steps: human
                .steps()
                .iter()
                .map(|s| (s.up, self.rung_height(s.rung)))
                .collect(),
        });
        let shocks = human
            .hazards()
            .filter(|h| !h.mines().is_empty())
            .map(|h| {
                let (hit, avoided) = h.counts();
                marks::Shocks {
                    hit,
                    avoided,
                    pending: (h.mines().len() as u32).saturating_sub(hit + avoided),
                    due: marks::may_land(human),
                }
            });
        // The life's record, from the play's start; a step down or an
        // emptied gauge (played on) touched zero, which the record leaves
        // out (the life given back is what it keeps).
        let emptied = human.gauge_failed_at().is_some() || human.steps().iter().any(|s| !s.up);
        let lowest_life = if emptied {
            0.0
        } else {
            human
                .results()
                .life
                .iter()
                .map(|l| l[1])
                .fold(human.ruleset().gauge.life(), f32::min)
        };
        marks::Facts {
            sent,
            knockout: self.knockout,
            climb,
            shocks,
            lowest_life,
        }
    }

    /// The attacks the local player sent as this device has them now,
    /// each with when its recipient went out where it knows that: what
    /// the knockout reads ([`Battle::mark_facts`], [`Battle::say_win`]).
    fn sent(&self) -> Vec<marks::Sent> {
        let me = self.setup.me;
        self.attack_read().map_or_else(Vec::new, |read| {
            read.attacks()
                .iter()
                .filter(|x| x.sender == me)
                .filter_map(|x| {
                    Some(marks::Sent {
                        committed_us: read.checkpoint_us(x)?,
                        clear_us: x.clear_us,
                        out_us: self.out_us_of(x.recipient),
                    })
                })
                .collect()
        })
    }

    /// When competitor `p` went out of the stage (their gauge first
    /// emptied: out of the battle, or failed and playing on), on the
    /// clock the attacks are timed on (song µs: the ledger's, the room's
    /// online), where this device knows it: a CPU judged here, exactly; a
    /// person by their live stream's end (`StreamEnd::Out`, on the
    /// room's clock) or, under Play on, its failed moment (on the same),
    /// none while their stream has not said either. A forfeit or a dropped
    /// connection is not going out.
    fn out_us_of(&self, p: ParticipantId) -> Option<i64> {
        use attacks::micros;
        if let Some(s) = cpu_in(&self.seats, p) {
            return s.out_at().map(micros);
        }
        let r = self
            .remote_live
            .as_ref()?
            .seats
            .iter()
            .find(|r| r.participant == p)?;
        match r.end {
            Some(ddi_room::live::StreamEnd::Out { at_us }) => Some(at_us),
            _ => r.failed_us,
        }
    }

    /// How each CPU performed, as judged by its own play.
    fn cpu_details(&self) -> Vec<(ParticipantId, RunDetail)> {
        (0..self.seats.len())
            .map(|i| (self.seats[i].seat.participant, self.cpu_detail(i)))
            .collect()
    }

    /// How the `i`th CPU performed, as judged by its own play.
    fn cpu_detail(&self, i: usize) -> RunDetail {
        let s = &self.seats[i];
        cpu_detail(&s.opponent, self.launched(s.seat.participant), (&self.rungs, &self.stage_name), &self.charts, s.start)
    }

    /// The local player's run now: a forfeit where they left while in
    /// (`quit`, or [`Battle::forfeit_now`]), else out or still in.
    fn my_run(&self, human: &Player, quit: bool) -> Run {
        // A quit is a forfeit while still in, and (revision 15) while
        // failed and playing on: their play ended before the song did.
        let fails_on = self.setup.rules.plays_on_failed();
        if (quit || self.forfeit.is_some()) && (human.gauge_failed_at().is_none() || fails_on) {
            Run::Forfeit
        } else {
            run_as(
                fails_on,
                human.gauge_failed_at(),
                human.ruleset().gauge.life(),
                &human.ruleset().score.view(),
                human.steps().len(),
            )
        }
    }

    /// Every competitor's run, the local player's `me` first (none: a
    /// watcher's stage, the CPUs alone).
    fn entrants_as(&self, me: Option<Run>) -> Vec<Entrant> {
        let mut out: Vec<Entrant> = me
            .map(|run| Entrant {
                participant: self.setup.me,
                run,
            })
            .into_iter()
            .collect();
        let fails_on = self.setup.rules.plays_on_failed();
        out.extend(self.seats.iter().map(|s| Entrant {
            participant: s.seat.participant,
            run: run_as(
                fails_on,
                s.out_at(),
                s.opponent.life(),
                &s.opponent.score(),
                s.opponent.player().steps().len(),
            ),
        }));
        out
    }
}

/// A stage's outcome reported to `room`, the room that handed the stage
/// over: in practice as its authority (its ranking confirmed, the song
/// ended), in an online room the player's own run, which the room ranks
/// with the others'; the shells' one report. The policy the play left
/// the player with is theirs for the next stage wherever the stage had
/// attacks, practice or online. Whether the room took it, and how the match ended for the player where
/// that was its last stage (an online room's is not known yet: `None`).
/// A refusal is said here, one record for both shells
/// (`records::outcome_refused`, round S6C).
pub fn report_outcome(room: &mut RoomClient, outcome: StageOutcome) -> Reported {
    let reported = report_quietly(room, outcome);
    if let Err(why) = &reported.taken {
        ddi_ui::state::room::records::outcome_refused(why);
    }
    reported
}

/// [`report_outcome`] with its refusal left for the caller to say.
fn report_quietly(room: &mut RoomClient, outcome: StageOutcome) -> Reported {
    // Its battle as the room handed it over (`StageOrder::battle`).
    let attacks = room
        .rules_for_stage(outcome.stage)
        .is_some_and(|r| room.attacks_played(&r));
    room.set_stage_summary(outcome.stage, outcome.summary);
    room.set_chat_trouble(outcome.stage, outcome.chat);
    room.set_stage_marks(outcome.stage, outcome.marks);
    if let Some(own) = outcome.own {
        room.set_own_stage(outcome.stage, own);
    }
    let taken = room.saying_refusal(|room| {
        room.report_played(
            outcome.stage,
            outcome.mine,
            outcome.ranking,
            outcome.confirmed_early,
            outcome.details,
        )
    });
    if attacks {
        room.played_targeting(outcome.targeting);
    }
    Reported {
        taken,
        ending: room.match_end(),
    }
}

/// What [`report_outcome`] came to.
#[derive(Debug)]
pub struct Reported {
    /// The room took the outcome, or why not.
    pub taken: Result<(), Refusal>,
    /// How the match ended for the player, where this was its last stage.
    pub ending: Option<MatchEnd>,
}

/// A stage's prompt left (its Back; the shells' one way, each keeping
/// its own guard for a stage watched with a room's audience): before the
/// room started it the player withdraws (`RoomClient::leave_prompt`: not
/// ready, the picker's pick reopened); once it is on with them, a
/// forfeit: an online room's reported as the player's own run (the room
/// decides the stage from everyone's reports), a practice's CPUs played
/// to their end on `song` as read ([`forfeit`]) and the stage reported
/// ([`report_outcome`]); without the song or its chart to play them on,
/// or where that failed, the match stops (`RoomClient::stage_lost`).
/// A refused forfeit and a lost match are said here, one record for
/// both shells (round S6C).
pub fn leave_prompt(room: &mut RoomClient, order: &StageOrder, song: Option<&Song>) -> LeftPrompt {
    use ddi_ui::state::room::records;
    let left = left_prompt(room, order, song);
    match &left {
        LeftPrompt::Forfeited(Err(why)) => records::forfeit_refused(why),
        LeftPrompt::Lost(Some(e)) => records::prompt_lost(order.number, e),
        _ => {}
    }
    left
}

/// [`leave_prompt`] with what it came to left for it to say.
fn left_prompt(room: &mut RoomClient, order: &StageOrder, song: Option<&Song>) -> LeftPrompt {
    if room.leave_prompt(order.stage) == ddi_ui::state::room::PromptExit::Withdraw {
        return LeftPrompt::Withdrawn;
    }
    if room.is_online() {
        return LeftPrompt::Forfeited(
            room.saying_refusal(|room| room.report_run(order.stage, Run::Forfeit, None)),
        );
    }
    let chart = order.chart.index;
    let rules = stage_ruleset(&order.rules);
    let outcome = song
        .filter(|s| s.charts.get(chart).is_some())
        .map(|song| forfeit(order.setup.clone(), song, chart, &rules));
    match outcome {
        Some(Ok(o)) => LeftPrompt::Forfeited(report_quietly(room, o).taken),
        other => {
            room.stage_lost();
            LeftPrompt::Lost(other.and_then(Result::err))
        }
    }
}

/// What leaving a stage's prompt came to ([`leave_prompt`]).
#[derive(Debug)]
pub enum LeftPrompt {
    /// Before the room started it: withdrawn.
    Withdrawn,
    /// The player's forfeit reported: whether the room took it (a
    /// refusal said by [`leave_prompt`]).
    Forfeited(Result<(), Refusal>),
    /// The match stopped: no song to play the CPUs on, or why their play
    /// failed (said by [`leave_prompt`]).
    Lost(Option<String>),
}

/// A stage left before its play began (its prompt's Back): the local
/// player forfeits; the CPUs are played to their end as they would have
/// been (on chart `chart` of `song`, under `ruleset`), and ranked.
pub fn forfeit(
    setup: StageSetup,
    song: &Song,
    chart: usize,
    ruleset: &Ruleset,
) -> Result<StageOutcome, String> {
    let b = played_out_forfeit(setup, song, chart, ruleset)?;
    let me = b.competes().then_some(Run::Forfeit);
    let (ranking, drawn) = b.final_ranking(me);
    Ok(StageOutcome {
        stage: b.setup.stage,
        ranking,
        confirmed_early: false,
        mine: Run::Forfeit,
        drawn_by_final_attack: drawn,
        details: b.cpu_details(),
        targeting: b.policy,
        // Left at the prompt: nothing of their own to sum up.
        summary: None,
        watched: me.is_none(),
        chat: None,
        marks: Vec::new(),
        own: None,
    })
}

/// [`forfeit`]'s stage: its CPUs (on chart `chart` of `song`, under
/// `ruleset`) played to their end without the local player, who forfeits
/// at its start (nobody, where they watched it).
fn played_out_forfeit(
    setup: StageSetup,
    song: &Song,
    chart: usize,
    ruleset: &Ruleset,
) -> Result<Battle, String> {
    let ladder = stage_ladder(song, chart, &setup);
    let mut b = Battle::new(setup, song, chart, ruleset, 0.0, FORFEIT_HORIZON, &ladder)?;
    // A watcher left it: the CPUs alone, nobody forfeits.
    let me = b.competes().then_some(Run::Forfeit);
    if me.is_some()
        && let Some(a) = b.attacks.as_mut()
    {
        a.out_at(b.setup.me, f64::NEG_INFINITY);
    }
    b.play_out_as(me);
    Ok(b)
}

/// A competitor's run as the room ranks it: out at `out_at`, else still
/// in with `life` and `score`: the score shown under DDI (the sum, what
/// the room ranks by after life; a room plays DDI alone, 0 under another
/// ruleset). `steps`, the steps it made on the song's ladder (a match's
/// "Charts: Adaptive").
pub fn run_of(out_at: Option<f64>, life: f32, score: &ScoreView, steps: usize) -> Run {
    run_as(false, out_at, life, score, steps)
}

/// [`run_of`] where the stage plays on failed (`fails_on`: Charts:
/// Adaptive's Play on at the easiest chart, room model revision 15): out
/// at `out_at` is failed there, with the score as earned to the song's
/// end (or to now, where the stage is ranked before it).
pub fn run_as(
    fails_on: bool,
    out_at: Option<f64>,
    life: f32,
    score: &ScoreView,
    steps: usize,
) -> Run {
    let sum = score.ddi.as_ref().map_or(0, |d| d.score);
    match out_at {
        Some(at) if fails_on => Run::Failed { at, score: sum },
        Some(at) => Run::Out { at },
        None => Run::Live {
            life: f64::from(life),
            score: sum,
            steps: u8::try_from(steps).unwrap_or(u8::MAX),
        },
    }
}

/// Where a stage's attacks are read from ([`Battle::attack_read`]).
enum AttackRead<'a> {
    /// A live stage's: the room's ledger as its records said it.
    Live(&'a live::Live),
    /// Practice's: the ledger run on this device.
    Local(&'a attacks::AttackRunner),
}

impl AttackRead<'_> {
    /// Every attack committed so far.
    fn attacks(&self) -> &[ddi_room::attacks::Attack] {
        match self {
            AttackRead::Live(l) => &l.ledger.attacks,
            AttackRead::Local(a) => a.ledger().attacks(),
        }
    }

    /// `p`'s bar: its share and whether it is full.
    fn bar(&self, p: ParticipantId) -> (f32, bool) {
        match self {
            AttackRead::Live(l) => l.ledger.bar(p),
            AttackRead::Local(a) => a.bar(p),
        }
    }

    /// When the attack `x` was committed (song seconds): when this
    /// device learned of it from the room in a live stage, its
    /// checkpoint's time in practice.
    fn committed(&self, x: &ddi_room::attacks::Attack) -> f64 {
        match self {
            AttackRead::Live(l) => l
                .learned
                .iter()
                .find(|(id, _)| *id == x.id)
                .map_or(0.0, |(_, t)| *t),
            AttackRead::Local(a) => {
                let ledger = a.ledger();
                ledger.checkpoints_us().get(x.checkpoint).copied().unwrap_or(0) as f64 / 1e6
            }
        }
    }

    /// The attack `x`'s checkpoint's time (song µs): when it was
    /// committed, by the stage's battle plan online, by the ledger run here
    /// in practice; none where this device has no such checkpoint.
    fn checkpoint_us(&self, x: &ddi_room::attacks::Attack) -> Option<i64> {
        match self {
            AttackRead::Live(l) => l.checkpoint_us(x.checkpoint),
            AttackRead::Local(a) => a.ledger().checkpoints_us().get(x.checkpoint).copied(),
        }
    }

    /// When this play learned of the attack `x` (song seconds): in
    /// practice as `seen` says, else its commitment.
    fn learned(&self, x: &ddi_room::attacks::Attack, seen: &[(u32, f64)]) -> f64 {
        match self {
            AttackRead::Live(_) => self.committed(x),
            AttackRead::Local(_) => seen
                .iter()
                .find(|(id, _)| *id == x.id)
                .map_or_else(|| self.committed(x), |(_, t)| *t),
        }
    }

    /// How far behind the song `p`'s field is drawn (seconds): the view's
    /// delay for another competitor of a live stage, else none.
    fn delay_s(&self, p: ParticipantId, me: ParticipantId) -> f64 {
        match self {
            AttackRead::Live(l) if p != me => l.field_delay_s(p),
            _ => 0.0,
        }
    }

    /// Why `p`'s full bar waits, if it does, with the policy it goes by
    /// (a live stage's ledger knows none of its own: `policy`, the
    /// player's).
    fn waiting(&self, p: ParticipantId, policy: Targeting) -> Option<(Targeting, BlockReason)> {
        match self {
            AttackRead::Live(l) => l.ledger.waiting(p).map(|reason| (policy, reason)),
            AttackRead::Local(a) => a.waiting(p),
        }
    }
}

#[cfg(test)]
mod study;

#[cfg(test)]
mod adaptive_study;

#[cfg(test)]
mod combo_study;


#[cfg(test)]
mod tests {
    #[test]
    fn an_extreme_slow_speed_is_raised_to_fit_the_lead() {
        let song = crate::test_songs::bundled("beatucada");
        let mut o = ddi_engine::player::PlayOptions::default();
        o.scroll.speed = ddi_engine::scroll::SpeedMod::XMod(2.5);
        let raised_speed = ddi_ui::state::battle_plan::raised_speed;
        assert_eq!(raised_speed(&song, 4, &o), None);
        o.scroll.speed = ddi_engine::scroll::SpeedMod::XMod(0.25);
        let raised = raised_speed(&song, 4, &o).expect("raised");
        let mut r = o;
        r.scroll.speed = raised;
        let timing = song.charts[4].timing(&song);
        let h = ddi_engine::battle::reading_horizon(&r, timing, 0.0, 60.0);
        assert!(h <= ddi_room::attacks::LEAD_V0.horizon_cap_us() as f64 / 1e6, "{h}");
    }
}
