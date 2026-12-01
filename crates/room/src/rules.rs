//! Room policy and match rules. The room's policy holds operational values
//! (the competitor cap, readiness timing); a match's rules are locked when
//! the match starts. The next match's rules are an explicit draft the room
//! keeps beside the running match's (`state::NextMatchDraft`).

use crate::awards::{AwardScheme, PointsBias};
use crate::choice::{Repeats, SongChoice};
use crate::member::OpponentSpec;
use serde::{Deserialize, Serialize};

/// Operational limits and timing for one room. These are policy values,
/// checked in one place each, not array sizes or UI timers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomPolicy {
    /// The competitor cap, humans and CPUs together. 73 (the maintainer,
    /// 2026-11-13: "from 1+8 to 1+72 players"; nine before,
    /// `INITIAL_COMPETITOR_CAP`); nothing else in the model assumes it.
    pub max_competitors: u16,
    /// Room members who are not administrators, watchers included: every
    /// one listed in the room's state, so a bound on what the state and
    /// its writes carry (`DEFAULT_MAX_MEMBERS`, PROVISIONAL). An audience
    /// beyond it is counted and not listed ([`RoomPolicy::audience`]).
    pub max_members: u16,
    /// Extra room for administrators entering to help, so a full room never
    /// shuts them out. Bounded; the real limit is a server-capacity decision.
    pub admin_reserve: u16,
    /// The longest match a rules draft may ask for.
    pub max_stages: u16,
    /// Finished matches kept as records in the room.
    pub history: u16,
    pub readiness: ReadinessPolicy,
    /// When an online stage settles on its members' reports (M5d).
    #[serde(default)]
    pub outcomes: OutcomePolicy,
    /// Live play (`crate::live`, `docs/plans/multiplayer-online-play.md`):
    /// a stage started at one instant on the room's clock, its competitors'
    /// plays streamed, its attacks decided by the room. `None`: local
    /// practice, which judges every play on one device (a hosted room
    /// always plays live: one stored before live play is given it when its
    /// server loads it). Configuration, not a version: practice and a
    /// hosted room differ by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<LivePolicy>,
    /// An audience beyond the members (`crate::audience`,
    /// `docs/plans/multiplayer-audience.md`): people who watch, counted and
    /// not listed, served by relays. `None`: the room has none (local
    /// practice). A client offers the audience's link, count and control
    /// only where it is said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<crate::audience::AudiencePolicy>,
}

/// What a room that plays live tells its clients of how
/// (`crate::live::LiveRules` by name, and when a stage's song begins).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivePolicy {
    /// The live contract's id (`crate::live::LIVE_V1`'s `live-v1`): the
    /// messages and their meaning, which every live build speaks. A build
    /// that knows this id plays live in the room.
    pub id: String,
    /// From a stage's committed start (the countdown's end) to its song's
    /// time zero, on the room's clock: room for every device's own lead-in
    /// (a play is drawn from song second −0.8). PROVISIONAL.
    pub prelude_ms: u64,
    /// The room's timing, where it is not the contract's own
    /// (`crate::live::LIVE_V2`'s `live-v2`: a frame and a batch every
    /// 100 ms, 2026-11-13). ADDITIVE: a build that predates it reads the
    /// id alone and plays live by `live-v1`'s numbers (batches every
    /// 250 ms, its views a second behind), which a room ticking faster
    /// serves as well; a build that knows it follows it. A room without
    /// it (one made before it) runs `live-v1`'s numbers for every build.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<String>,
    /// How often a device pings the room's clock while no stage is
    /// gathering, counting down or playing (round P1b, the maintainer's
    /// of 2026-11-16: "about once a minute"; each ping wakes the room's
    /// object, which is billed, while the socket's keep-alive is answered
    /// by the runtime for free). From a pick on the pings are as before
    /// (`crate::live::LiveRules::idle_ping_ms`, then `ping_ms` while a
    /// stage streams), with a burst at the pick so that the estimate is
    /// fresh for the start. ADDITIVE: a room made before it (none) keeps
    /// pinging every `idle_ping_ms` between stages. PROVISIONAL
    /// ([`LivePolicy::QUIET_PING_V0_MS`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet_ping_ms: Option<u64>,
    /// Who makes a stage's battle plan (room model revision 25, round SP):
    /// the authority, by the rule this names
    /// (`crate::live::plan::AUTHORITY_PLANS_V0`, `authority-plans-v0`),
    /// with the members' offers as its fallback; none, the members'
    /// offers alone (`plan-offers-v2`), as every room made before it.
    /// ADDITIVE: a room stored before it keeps its offers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plans: Option<String>,
}

impl LivePolicy {
    /// `quiet-ping-v0` (PROVISIONAL): a minute between stages.
    pub const QUIET_PING_V0_MS: u64 = 60_000;

    /// `live-v1` (PROVISIONAL): song zero one second after the countdown,
    /// a frame and a batch every 250 ms.
    pub fn v1() -> Self {
        Self {
            id: crate::live::LIVE_V1.id.into(),
            prelude_ms: 1_000,
            timing: None,
            quiet_ping_ms: None,
            plans: None,
        }
    }

    /// `live-v1`'s contract with `live-v2`'s timing (PROVISIONAL, what a
    /// room this build makes plays): a frame and a batch every 100 ms;
    /// since round P1b, a ping a minute between stages
    /// ([`Self::QUIET_PING_V0_MS`]); since room model revision 25 the
    /// authority's battle plans ([`Self::plans`], `authority-plans-v0`).
    pub fn v2() -> Self {
        Self {
            timing: Some(crate::live::LIVE_V2.id.into()),
            quiet_ping_ms: Some(Self::QUIET_PING_V0_MS),
            plans: Some(crate::live::plan::AUTHORITY_PLANS_V0.id.into()),
            ..Self::v1()
        }
    }

    /// The rule of who makes a stage's plan it names, if this build
    /// knows it (none: the members' offers alone).
    pub fn authority_plans(&self) -> Option<crate::live::plan::AuthorityPlans> {
        self.plans.as_deref().and_then(crate::live::plan::authority_plans)
    }

    /// The live rules it names, if this build knows them: its timing's
    /// where it names one this build knows, else its contract's.
    pub fn rules(&self) -> Option<crate::live::LiveRules> {
        let base = crate::live::LiveRules::named(&self.id)?;
        Some(
            self.timing
                .as_deref()
                .and_then(crate::live::LiveRules::named)
                .unwrap_or(base),
        )
    }
}

impl RoomPolicy {
    /// This policy with an audience (`AudiencePolicy::v0`): what an online
    /// room's authority that serves one sets.
    pub fn with_audience(mut self) -> Self {
        self.audience = Some(crate::audience::AudiencePolicy::v0());
        self
    }

    /// This policy with live play (`LivePolicy::v2`): what an online
    /// room's authority that plays live sets.
    pub fn with_live(mut self) -> Self {
        self.live = Some(LivePolicy::v2());
        self
    }
}

impl RoomPolicy {
    /// Whether a room under this policy whose content is `source` can
    /// seat CPUs: practice always (its one device judges them), an online
    /// room where it plays live (its devices compute them alike,
    /// `crate::live::cpus`).
    pub fn seats_cpus(&self, source: ContentSource) -> bool {
        match source {
            ContentSource::LocalLibrary => true,
            ContentSource::Shared => self.live.is_some(),
        }
    }

    /// The operational cap (`docs/plans/multiplayer.md`, "Eight first and
    /// larger parties later"; raised to nine, eight opponents beside the
    /// player, M6b; to 73, 1+72, on 2026-11-13,
    /// `docs/plans/multiplayer-prototype-progress.md`, "Rooms of 1+72
    /// players"). The top-biased award tables go as far
    /// (`crate::TopBiased::MAX_FIELD`).
    pub const INITIAL_COMPETITOR_CAP: u16 = 73;

    /// The member bound, PROVISIONAL (`member-bound-v0`, 2026-11-13): a
    /// full field and about three hundred members watching it, every one
    /// listed in the state the server writes on each change and sends in
    /// each snapshot (measured: `tests/scale.rs`, `what_a_large_room_costs`;
    /// the server's own load test carried 73 and 300 watchers).
    pub const DEFAULT_MAX_MEMBERS: u16 = 384;

    /// DEVELOPMENT ONLY: a practice room's cap for trying more CPUs
    /// than a match allows (kept for stress runs past 73) (`docs/plans/multiplayer-prototype-progress.md`,
    /// M6b). Never a hosted room's, never reachable from the game's menus.
    pub const DEVELOPMENT_COMPETITOR_CAP: u16 = 129;

    /// DEVELOPMENT ONLY: this policy with the cap raised to
    /// [`RoomPolicy::DEVELOPMENT_COMPETITOR_CAP`].
    pub fn development() -> Self {
        Self {
            max_competitors: Self::DEVELOPMENT_COMPETITOR_CAP,
            ..Self::default()
        }
    }

    /// The most people's rows a room keeps, present or not (round RFa,
    /// 2026-11-22): four times its member bound and administrators'
    /// reserve (1,552 for a room of today's bound); a new person is
    /// refused as a full room once the room keeps this many
    /// ([`crate::Command::Join`]); one who has a row comes back as before.
    /// About 170 bytes a row (up to 430 with the longest names), so the
    /// rows stay well inside the stored room's bound. Since room model
    /// revision 24 a far backstop: the rows of people long gone are
    /// forgotten ([`RoomPolicy::left_rows_kept`]), and only rows something
    /// the room keeps names (a kept match, the list, a co-host's role)
    /// could ever reach it.
    pub fn member_rows(&self) -> usize {
        4 * (usize::from(self.max_members) + usize::from(self.admin_reserve))
    }

    /// The rows of people who left a room keeps where nothing the room
    /// keeps names them (room model revision 24, `forget-v0`,
    /// [`crate::Command::Forget`]): as many as its member bound (384), the
    /// earliest arrivals forgotten first beyond them. Such a row is kept
    /// only so that a person who comes back soon finds their attack
    /// policy as they left it.
    pub fn left_rows_kept(&self) -> usize {
        usize::from(self.max_members)
    }

    /// The one place the competitor cap is checked: reservations, CPU seats
    /// and rules all come through here.
    pub fn check_competitors(&self, requested: usize) -> Result<(), CapExceeded> {
        if requested > usize::from(self.max_competitors) {
            Err(CapExceeded {
                requested: requested.try_into().unwrap_or(u16::MAX),
                cap: self.max_competitors,
            })
        } else {
            Ok(())
        }
    }
}

impl Default for RoomPolicy {
    fn default() -> Self {
        Self {
            max_competitors: Self::INITIAL_COMPETITOR_CAP,
            max_members: Self::DEFAULT_MAX_MEMBERS,
            admin_reserve: 4,
            max_stages: 16,
            history: 8,
            readiness: ReadinessPolicy::default(),
            outcomes: OutcomePolicy::default(),
            live: None,
            audience: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapExceeded {
    pub requested: u16,
    pub cap: u16,
}

/// How a start treats unready people (`docs/plans/multiplayer.md`, "Hosted
/// readiness without an indefinite wait"): a pick (or Start) opens a window
/// when someone eligible is unready; at its deadline the ready and loaded
/// start and the others sit out the stage with zero points. Nobody's
/// unreadiness vetoes the start. `hosted-deadline-v1` (M7b, the maintainer's
/// flow): the window counts from when the song is available to everyone,
/// and the stage starts as soon as every connected player who could still
/// join is ready and loaded (v0 never shortened it). `hosted-deadline-v2`
/// (follow-up round F, the maintainer's of 2026-11-14: "a separate 'grace'
/// for the loading and the ready stays short"): from the song's
/// availability the room first waits for everyone connected who could
/// play to have it loaded, up to [`ReadinessPolicy::loading_grace_ms`],
/// and only then counts the window, the Ready countdown, which ends early
/// once everyone who loaded is ready; whoever is still loading may load,
/// ready and play until its end, and sits the stage out after it.
/// PROVISIONAL: every number here is a working value, not a decided one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadinessPolicy {
    /// Names this policy and its version in records and on the wire.
    pub id: String,
    /// The readiness window (under v2, the Ready countdown after the
    /// loading). 15 s is the studies' test value and the deployed one.
    pub window_ms: u64,
    /// `hosted-deadline-v2`'s loading grace: how long the room waits for
    /// everyone to load before the window counts (0: none, v1's window
    /// from the song's availability). ADDITIVE: left out of the JSON at 0,
    /// read as 0 where missing (a policy stored or sent before v2).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub loading_grace_ms: u64,
    /// The committed start's countdown.
    pub countdown_ms: u64,
    /// Ready and loaded people needed to start (a window or at once).
    pub min_ready_humans: u16,
    /// Competitors needed to start, CPUs included.
    pub min_competitors: u16,
    /// Whether a starter taking Ready back during the countdown to the
    /// start cancels it (round P1b, the maintainer's of 2026-11-16): CPU
    /// practice's, where the player alone readies and the countdown starts
    /// at once, so that Cancel ready can ever work there; the player is
    /// back to not ready in a window opened again. An online room keeps
    /// refusing it once its start is committed (`false`). ADDITIVE: left
    /// out of the JSON when off, read as off where missing.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unready_cancels_countdown: bool,
}

fn is_zero(v: &u64) -> bool {
    *v == 0
}

impl ReadinessPolicy {
    pub const HOSTED_DEADLINE_V1: &'static str = "hosted-deadline-v1";
    pub const HOSTED_DEADLINE_V2: &'static str = "hosted-deadline-v2";
    /// PROVISIONAL (`hosted-deadline-v2`, the maintainer's choice): the
    /// loading grace, 45 s.
    pub const LOADING_GRACE_V2_MS: u64 = 45_000;

    /// `hosted-deadline-v1` (kept by name): the window from the song's
    /// availability, no loading grace.
    pub fn v1() -> Self {
        Self {
            id: Self::HOSTED_DEADLINE_V1.into(),
            loading_grace_ms: 0,
            ..Self::default()
        }
    }

    /// The loading grace, where this policy has one (v2).
    pub fn grace(&self) -> Option<u64> {
        (self.loading_grace_ms > 0).then_some(self.loading_grace_ms)
    }
}

impl Default for ReadinessPolicy {
    fn default() -> Self {
        Self {
            id: Self::HOSTED_DEADLINE_V2.into(),
            // Long enough for a member to download a song not shared ahead
            // (the spotlight's upload usually makes it ready at once). The
            // server configures its own (15 s deployed).
            window_ms: 30_000,
            loading_grace_ms: Self::LOADING_GRACE_V2_MS,
            countdown_ms: 3_000,
            min_ready_humans: 1,
            min_competitors: 2,
            unready_cancels_countdown: false,
        }
    }
}

/// When a stage played on its members' own devices (an online room's: no
/// CPUs) settles: once every starter reported its run
/// (`Command::ReportOutcome`), or at a deadline, those who never reported
/// then counted as forfeits. PROVISIONAL (`self-reported-v0`): the song's
/// length is not the room's to know, so the deadline is a wait after the
/// first report of a song played to its end (each device starts its play
/// on its own Start press after the countdown, so it covers a late press
/// too), and a cap from the start for a stage nobody finished.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutcomePolicy {
    pub id: String,
    /// After the first report of the song played to its end.
    pub after_song_end_ms: u64,
    /// After the stage's start, whatever was reported.
    pub stage_cap_ms: u64,
}

impl OutcomePolicy {
    pub const SELF_REPORTED_V0: &'static str = "self-reported-v0";
}

impl Default for OutcomePolicy {
    fn default() -> Self {
        Self {
            id: Self::SELF_REPORTED_V0.into(),
            after_song_end_ms: 60_000,
            stage_cap_ms: 20 * 60_000,
        }
    }
}

/// Where a stage's content comes from, which decides whether choosing it
/// makes it available at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentSource {
    /// Local practice: the player's own library. Chosen content is available.
    LocalLibrary,
    /// A hosted room: chosen content is pending until the authority confirms
    /// it was shared.
    Shared,
}

/// Room access: future admission only. Changing it never removes members,
/// changes match rules or clears readiness.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    pub admission: Admission,
    /// Bumped to replace the invite; the authority keeps the secret itself.
    pub invite_generation: u32,
}

impl Default for Access {
    fn default() -> Self {
        Self {
            admission: Admission::Open,
            invite_generation: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Admission {
    /// Newcomers with the invite may enter.
    Open,
    /// No new members; present and returning members are unaffected,
    /// but one who was kicked comes back as a newcomer would and is kept
    /// out (room model revision 24, `Member::kicked`).
    Closed,
}

/// One match's rules, locked from its start to its end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchRules {
    /// Songs in the match. Four is a working default, not a limit. Read
    /// only where the match is counted: an open-ended match
    /// ([`MatchRules::open_ended`]) keeps it as the count Rules shows
    /// should its host turn Open off again.
    pub stages: u16,
    /// Stages: Open (room model revision 15, feedback round AA: "an
    /// option to have open-ended matches, where there isn't a pre-set
    /// count of stages, but a song could be picked as 'last song'"): the
    /// match goes on stage by stage as songs are picked until one picked
    /// as its last song (`crate::state::Stage::last`) settles, its
    /// operator ends it between stages (`crate::Command::EndMatch`), or
    /// it reaches the room's `RoomPolicy::max_stages`, whose stage is its
    /// last by itself (`crate::state::Match::is_last`). ADDITIVE: left
    /// out of the JSON while off (a counted match, every match before),
    /// read as off where missing, so revision 14's reading of `stages`
    /// is untouched.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open_ended: bool,
    /// Playing seats, humans and CPUs. At most the room's competitor cap.
    pub seats: u16,
    pub cpu: CpuRules,
    /// Everyone returns at the next stage after an elimination (default).
    /// Off: elimination, a forfeit or a missed stage ends the match for them.
    pub return_each_stage: bool,
    /// Joining during a match (room model revision 15, feedback round AA:
    /// "Players should be able to join mid-match and still play the
    /// upcoming song as long as it hasn't started yet"): someone who
    /// joins while the match runs, or a watcher who chooses Play, is
    /// seated for its next stage whose play has not started (at once
    /// where it is being prepared, its song to load like anyone's; at the
    /// next pick where one is being played), with no points for the
    /// stages they missed; seated up to the room's competitor cap
    /// (`RoomPolicy::check_competitors`), never in a CPU's place
    /// (`RoomState::late_places`). On for a new room
    /// ([`MatchRules::hosted`], [`MatchRules::practice`]); always
    /// written, and read Off where missing (rules from before revision
    /// 15 always said it, Off, which a stored room keeps).
    #[serde(default)]
    pub mid_match_entry: bool,
    /// The battle preset, opaque to the room (attacks, defense, gauge): the
    /// Attacks rule chooses it ([`MatchRules::attacks`],
    /// [`MatchRules::set_attacks`]).
    pub battle: String,
    pub awards: AwardScheme,
    /// The ruleset everyone plays the match's stages under (the
    /// maintainer, 2026-11-11, D0; DDI alone since the DDI ruleset's round
    /// 3, `docs/plans/ddi-ruleset.md`), AS STORED OR RECEIVED: an id of
    /// [`MatchRules::RULESETS`], or one a room could be played under before
    /// ([`MatchRules::LEGACY_RULESETS`]), kept as it came so that rules sent
    /// back to an authority one build behind are ones it knows. Read it
    /// through [`MatchRules::ruleset_id`]: every one of them is DDI now.
    /// Never a player's own Options ruleset.
    #[serde(default = "MatchRules::default_ruleset")]
    pub ruleset: String,
    /// DDI's difficulty for the match, everyone's (Normal by default): the
    /// timing grid and what a loss costs. A plain value; the stage's runner
    /// builds the engine's rules from it (`ddi_session::battle::stage_ruleset`).
    /// ADDITIVE: left out of the JSON while Normal, read as Normal where
    /// missing (an authority one build behind drops it).
    #[serde(default, skip_serializing_if = "MatchDifficulty::is_normal")]
    pub difficulty: MatchDifficulty,
    /// DDI's Boos for the match (Off by default): a press matched to no
    /// note counts against everyone alike. ADDITIVE, as `difficulty`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub boos: bool,
    /// How strongly a field of nine and more favors its top places
    /// (Strong by default; a field of eight or fewer never reads it).
    /// ADDITIVE, as `difficulty`: left out while Strong, read as Strong
    /// where missing; an authority that predates it drops it and awards
    /// by its own rule (`RoomPolicy::points_bias` says which).
    #[serde(default, skip_serializing_if = "PointsBias::is_strong")]
    pub points: PointsBias,
    /// The charts a stage is played on: the picked chart alone, zero life
    /// out of the stage (As picked); or Adaptive, each competitor stepping
    /// down the song's ladder at zero life and up it after full bars
    /// (`ddi_engine::ladder`, PROVISIONAL `adaptive-v1`), a stage then
    /// ranked by the score as earned ([`RankBy::Score`]). A new room's
    /// rules start Adaptive where the room honors it (the maintainer,
    /// 2026-11-14: [`MatchRules::practice`], [`MatchRules::hosted_for`]);
    /// [`MatchRules::hosted`] alone, the base, is As picked. ADDITIVE, as
    /// `difficulty`: left out while As picked, read as As picked where
    /// missing, so rules stored or sent before Adaptive became the
    /// default keep their meaning (they named Adaptive when it was
    /// chosen); the "At zero life" rule it replaces (`at_zero`, "out" and
    /// "step_down") is read as it (Step down as Adaptive). Offered where
    /// [`RoomPolicy::adaptive`] says so.
    #[serde(
        default,
        alias = "at_zero",
        skip_serializing_if = "Charts::is_as_picked"
    )]
    pub charts: Charts,
    /// When life runs out ([`AtEasiest`]; read it through
    /// [`MatchRules::life_out`]): Play on, a new room's (the competitor is
    /// failed, plays the song to its end scoring, is out for the battle
    /// and ranked under every survivor, the failed by score), or Out (as
    /// before): under Charts: As picked at zero life, under Adaptive at
    /// zero life on the easiest chart (the ladder's lowest rung, or a
    /// song's only chart; its steps down come first). Room model revision
    /// 15 (feedback round AA) read it under Adaptive alone, as "On the
    /// easiest chart"; revision 16 (round AC, the maintainer, 2026-11-19:
    /// "Both") under both chart rules, where
    /// [`MatchRules::life_out_any_chart`] says so. ADDITIVE: left out of
    /// the JSON while Out, read as Out where missing (rules from before
    /// it, which a stored room keeps).
    #[serde(default, skip_serializing_if = "AtEasiest::is_out")]
    pub easiest: AtEasiest,
    /// `easiest` is the rule When life runs out under both chart rules
    /// (room model revision 16): true for every rule set made since
    /// ([`MatchRules::hosted`], [`MatchRules::normalized`], which the
    /// Rules pop-up and the reducer apply to what they save). False in
    /// rules stored or sent before it, whose `easiest` is read under
    /// Adaptive alone, As picked out at zero life as it was then
    /// ([`MatchRules::life_out`]). ADDITIVE: left out of the JSON while
    /// false, read as false where missing.
    #[serde(default, skip_serializing_if = "is_false")]
    pub life_out_any_chart: bool,
    /// How many attacks may stand placed (not yet passed) against one
    /// player at once (Three by default; `attacks-v3`, the maintainer's
    /// decision of 2026-11-13): a player at the limit is not a valid
    /// target, the sender's policy going on to its next choice. Read only
    /// where the Attacks rule is On. ADDITIVE, as `difficulty`: left out
    /// while Three, read as Three where missing. Offered where
    /// [`RoomPolicy::at_once`] says so.
    #[serde(default, skip_serializing_if = "AttacksAtOnce::is_default")]
    pub at_once: AttacksAtOnce,
    /// How many shocks an attack has (feedback round N2, the maintainer's
    /// of 2026-11-16 after playing with 5 to 15 people: "8 shock arrows
    /// per attack … a lot, I think it should be a configurable rule,
    /// maybe 4 by default"): Four for a new room
    /// ([`MatchRules::hosted`], [`MatchRules::practice`]); an attack was
    /// always eight before. Read only where the Attacks rule is On.
    /// Always written; unlike the rules above what is missing is not the
    /// new default: a match's rules stored or sent before the rule read
    /// as Eight (a match running when its room's authority is updated
    /// plays on with eight, every stage of it), while the next match's
    /// draft stored before it reads as Four (`crate::state::NextMatchDraft`,
    /// [`draft_rules`]: nobody chose eight, it was the only count, so a
    /// room's next match takes the new default, and its host sees four
    /// in Rules).
    #[serde(default = "ShocksPerAttack::before_the_rule")]
    pub shocks: ShocksPerAttack,
    /// Song choice (room model revision 22, round RL4, [`crate::choice`]):
    /// the picker picks (Host, the default) or the players choose and a
    /// draw takes one choice (Group, where the room has a song list).
    /// A per-stage rule. ADDITIVE: left out of the JSON while Host, read
    /// as Host where missing (every room stored before).
    #[serde(default, skip_serializing_if = "SongChoice::is_host")]
    pub choice: SongChoice,
    /// Repeats under Song choice: Group ([`Repeats`]; Allowed by
    /// default). ADDITIVE, as `choice`.
    #[serde(default, skip_serializing_if = "Repeats::is_allowed")]
    pub repeats: Repeats,
}

/// The next match's draft as stored or sent (`crate::state::NextMatchDraft`):
/// [`MatchRules`], its Shocks per attack Four where it names none (stored
/// before the rule), where a match's own rules read Eight.
pub(crate) fn draft_rules<'de, D>(d: D) -> Result<MatchRules, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error as _;
    let mut v = serde_json::Value::deserialize(d)?;
    if let Some(o) = v.as_object_mut() {
        o.entry("shocks")
            .or_insert_with(|| serde_json::json!(ShocksPerAttack::Four));
    }
    serde_json::from_value(v).map_err(D::Error::custom)
}

/// The rules each stage is played under on its own (2026-11-13): those of
/// a match's rules that may change from a later stage of a running match
/// (`crate::Command::ChangeStageRules`, `state::Match::changes`): Timing
/// difficulty, Boos, Attacks (the battle preset), At zero life and the
/// award curve's bias (`points`, the maintainer's decision of the same
/// day: totals then sum stages awarded on different curves, which the
/// host is told). The stage count, the seats and the CPUs and the
/// ruleset stay the match's: they say who is seated. Its fields are
/// [`MatchRules`]'s, read and written as there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayRules {
    #[serde(default, skip_serializing_if = "MatchDifficulty::is_normal")]
    pub difficulty: MatchDifficulty,
    #[serde(default, skip_serializing_if = "is_false")]
    pub boos: bool,
    /// The battle preset's id ([`MatchRules::battle`]).
    pub battle: String,
    #[serde(
        default,
        alias = "at_zero",
        skip_serializing_if = "Charts::is_as_picked"
    )]
    pub charts: Charts,
    /// [`MatchRules::easiest`].
    #[serde(default, skip_serializing_if = "AtEasiest::is_out")]
    pub easiest: AtEasiest,
    /// [`MatchRules::life_out_any_chart`].
    #[serde(default, skip_serializing_if = "is_false")]
    pub life_out_any_chart: bool,
    /// [`MatchRules::at_once`].
    #[serde(default, skip_serializing_if = "AttacksAtOnce::is_default")]
    pub at_once: AttacksAtOnce,
    /// [`MatchRules::shocks`] (always written; a stage's rules stored
    /// before the rule read as Eight, as the match's).
    #[serde(default = "ShocksPerAttack::before_the_rule")]
    pub shocks: ShocksPerAttack,
    /// The award curve's bias for these stages ([`MatchRules::points`]),
    /// `None` for the match's own: a change that names none keeps the
    /// match's. Kept `None` wherever it equals the match's
    /// (`state::Match::play_rules_of`), so a match whose Points nobody
    /// changed sends and stores what it did before: left out of the JSON
    /// while `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<PointsBias>,
    /// [`MatchRules::choice`] (revision 22).
    #[serde(default, skip_serializing_if = "SongChoice::is_host")]
    pub choice: SongChoice,
    /// [`MatchRules::repeats`] (revision 22).
    #[serde(default, skip_serializing_if = "Repeats::is_allowed")]
    pub repeats: Repeats,
}

impl PlayRules {
    /// When life runs out, as these rules are played
    /// ([`MatchRules::life_out`]).
    pub fn life_out(&self) -> AtEasiest {
        life_out(self.easiest, self.life_out_any_chart, self.charts)
    }

    /// These rules as revision 16 writes them ([`MatchRules::normalized`]).
    pub fn normalized(mut self) -> PlayRules {
        self.easiest = self.life_out();
        self.life_out_any_chart = true;
        self
    }

    /// The Attacks rule ([`MatchRules::attacks`]).
    pub fn attacks(&self) -> bool {
        crate::battle::BattlePreset::parse(&self.battle)
            .is_some_and(crate::battle::BattlePreset::attacks)
    }

    /// Whether a room can play them: a battle's id of a sane length (the
    /// room keeps it opaque, as the match's).
    pub fn check(&self) -> Result<(), RulesProblem> {
        if self.battle.is_empty() || self.battle.len() > 64 {
            return Err(RulesProblem::BattleId);
        }
        Ok(())
    }
}

/// The match rule Attacks at once ([`MatchRules::at_once`]): how many
/// attacks may stand placed against one player at a time.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum AttacksAtOnce {
    One,
    Two,
    #[default]
    Three,
    NoLimit,
}

impl AttacksAtOnce {
    pub const ALL: [AttacksAtOnce; 4] = [Self::One, Self::Two, Self::Three, Self::NoLimit];

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Its place in [`AttacksAtOnce::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The limit, `None` for No limit (`crate::attacks::AttackRules::with_at_once`).
    pub fn limit(self) -> Option<u32> {
        match self {
            Self::One => Some(1),
            Self::Two => Some(2),
            Self::Three => Some(3),
            Self::NoLimit => None,
        }
    }

    /// The setting of a limit (`None`: No limit; past three, No limit).
    pub fn of_limit(limit: Option<u32>) -> AttacksAtOnce {
        match limit {
            Some(0 | 1) => Self::One,
            Some(2) => Self::Two,
            Some(3) => Self::Three,
            _ => Self::NoLimit,
        }
    }
}

/// The match rule Shocks per attack ([`MatchRules::shocks`]): how many
/// shocks an attack puts into its recipient's field
/// (`ddi_engine::battle::Placement::with_shocks`, the battle plan's
/// `shocks`, [`crate::attacks::AttackRules::with_shocks`]).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ShocksPerAttack {
    Two,
    /// A new room's (the maintainer, 2026-11-16).
    #[default]
    Four,
    Six,
    /// What every attack had before the rule, and what rules that name
    /// none are read as ([`ShocksPerAttack::before_the_rule`]).
    Eight,
}

impl ShocksPerAttack {
    pub const ALL: [ShocksPerAttack; 4] = [Self::Two, Self::Four, Self::Six, Self::Eight];

    /// What rules stored or sent before the rule mean: eight.
    pub fn before_the_rule() -> ShocksPerAttack {
        Self::Eight
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Its place in [`ShocksPerAttack::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The shocks an attack has.
    pub fn count(self) -> u32 {
        match self {
            Self::Two => 2,
            Self::Four => 4,
            Self::Six => 6,
            Self::Eight => 8,
        }
    }

    /// The setting of a count (the nearest it offers, eight at most).
    pub fn of_count(count: u32) -> ShocksPerAttack {
        match count {
            0..=2 => Self::Two,
            3..=4 => Self::Four,
            5..=6 => Self::Six,
            _ => Self::Eight,
        }
    }
}

/// The charts a stage is played on ([`MatchRules::charts`]).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Charts {
    /// The picked chart alone; zero life is out of the stage (as ever).
    #[default]
    #[serde(alias = "out")]
    AsPicked,
    /// Each competitor steps down the song's ladder at zero life and up
    /// it after full bars, out at zero on the lowest rung; the stage
    /// ranked by the score as earned (`adaptive-v0`; "Step down" before
    /// it, `step_down`, read as this). Since room model revision 23
    /// (round OC) the pick or the draw names the song (its chart the
    /// stage's own, what one who chose none starts on) and each
    /// competitor starts on their own chart of it
    /// ([`crate::Command::SetStart`], [`crate::RoomState::start_of`]).
    #[serde(alias = "step_down")]
    Adaptive,
}

impl Charts {
    pub const ALL: [Charts; 2] = [Self::AsPicked, Self::Adaptive];

    pub fn is_as_picked(&self) -> bool {
        *self == Self::AsPicked
    }

    /// Its place in [`Charts::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::AsPicked => "as_picked",
            Self::Adaptive => "adaptive",
        }
    }

    /// How a stage under it ranks those still in
    /// ([`crate::battle::rank`]).
    pub fn rank_by(self) -> RankBy {
        match self {
            Self::AsPicked => RankBy::Life,
            Self::Adaptive => RankBy::Score,
        }
    }
}

/// What zero life does where it would end a competitor's play: When
/// life runs out ([`MatchRules::easiest`], [`MatchRules::life_out`]; room
/// model revision 15 under Charts: Adaptive on the easiest chart alone,
/// revision 16 under both chart rules).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum AtEasiest {
    /// Out of the stage, as ever (and as rules from before revision 15
    /// read).
    #[default]
    Out,
    /// Failed: played on to the song's end and scoring, out for the
    /// battle (no attacks sent or placed from then, out for its
    /// settlement), ranked under every competitor who did not fail and
    /// among the failed by the score as earned (`crate::battle::rank`,
    /// [`crate::battle::Run::Failed`]); graded F. A new room's, under
    /// both chart rules.
    PlayOn,
}

impl AtEasiest {
    pub const ALL: [AtEasiest; 2] = [Self::PlayOn, Self::Out];

    pub fn is_out(&self) -> bool {
        *self == Self::Out
    }

    /// Its place in [`AtEasiest::ALL`].
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|a| *a == self).unwrap_or(0)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Out => "out",
            Self::PlayOn => "play_on",
        }
    }
}

/// When life runs out under rules whose `easiest` is `easiest`, read
/// under both chart rules where `any_chart` (revision 16), else under
/// Adaptive alone (revision 15's reading: As picked was out).
fn life_out(easiest: AtEasiest, any_chart: bool, charts: Charts) -> AtEasiest {
    if any_chart || charts == Charts::Adaptive {
        easiest
    } else {
        AtEasiest::Out
    }
}

impl MatchRules {
    /// When life runs out under these rules, as they are played: their
    /// `easiest` where it is read under both chart rules (revision 16,
    /// [`MatchRules::life_out_any_chart`]), else under Adaptive alone and
    /// Out under As picked (rules stored before revision 16 read as they
    /// were).
    pub fn life_out(&self) -> AtEasiest {
        life_out(self.easiest, self.life_out_any_chart, self.charts)
    }

    /// Sets When life runs out, under both chart rules from now on.
    pub fn set_life_out(&mut self, life_out: AtEasiest) {
        self.easiest = life_out;
        self.life_out_any_chart = true;
    }

    /// These rules as revision 16 writes them, played as they were: When
    /// life runs out as it reads ([`MatchRules::life_out`]), under both
    /// chart rules from now on. What the Rules pop-up edits and the
    /// reducer saves, so that a rule set stored before revision 16 and
    /// edited after it plays what its Rules row shows.
    pub fn normalized(mut self) -> MatchRules {
        self.easiest = self.life_out();
        self.life_out_any_chart = true;
        self
    }

    /// A stage under these rules plays on to the song's end once life
    /// runs out where it would end the play (When life runs out: Play
    /// on): under As picked at zero life, under Adaptive on the easiest
    /// chart; every other is out at zero life there.
    pub fn plays_on_failed(&self) -> bool {
        self.life_out() == AtEasiest::PlayOn
    }
}

/// How a stage ranks those still in ([`crate::battle::rank`]): by life,
/// then the score (As picked, as ever); or by the score as earned, life
/// only breaking a tie (Adaptive: those on harder charts earn more, which
/// is their edge, and a step costs nothing else).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RankBy {
    #[default]
    Life,
    Score,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// DDI's difficulty as a match rule (`MatchRules::difficulty`): the room
/// carries the choice, never the engine's type.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MatchDifficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl MatchDifficulty {
    pub const ALL: [MatchDifficulty; 3] = [Self::Easy, Self::Normal, Self::Hard];

    pub fn is_normal(&self) -> bool {
        *self == Self::Normal
    }

    /// Its place in [`MatchDifficulty::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }
}

impl MatchRules {
    pub const PROVISIONAL_BATTLE: &'static str = "provisional-standard";

    /// A room's ruleset: DDI, our own (D0).
    pub const DEFAULT_RULESET: &'static str = "ddi";

    /// The rulesets a match may be played under: DDI alone
    /// (`docs/plans/ddi-ruleset.md`, "What it means for multiplayer").
    pub const RULESETS: [&'static str; 1] = ["ddi"];

    /// The ids a room's rules could name before DDI was the only one
    /// (M8a's list): still read, from a stored room or an authority one
    /// build behind, and played as DDI ([`MatchRules::ruleset_id`]).
    pub const LEGACY_RULESETS: [&'static str; 7] = [
        "itg",
        "itg-fa+",
        "sm5",
        "ddr-a",
        "ddr-x",
        "ddr-extreme",
        "ffr",
    ];

    fn default_ruleset() -> String {
        Self::DEFAULT_RULESET.into()
    }

    /// The ruleset the match is played under, by the engine's id: DDI,
    /// whatever older id the rules carry.
    pub fn ruleset_id(&self) -> &'static str {
        Self::DEFAULT_RULESET
    }

    /// The Attacks rule: the stage's battle has attack power, launches
    /// and shocks ([`crate::BattlePreset::GaugeAttacksV0`]). On by default
    /// where attacks are offered, which is CPU practice
    /// ([`MatchRules::practice`]; the maintainer, 2026-11-12); a hosted
    /// room's rules name no such battle ([`MatchRules::hosted`]), so an
    /// online room, whoever made it, has none until online attacks exist.
    pub fn attacks(&self) -> bool {
        crate::battle::BattlePreset::parse(&self.battle)
            .is_some_and(crate::battle::BattlePreset::attacks)
    }

    /// The rules a stage is played under on its own ([`PlayRules`]), the
    /// points' bias as these rules' own (`None`): against a running
    /// match's, `state::Match::play_rules_of`.
    pub fn play_rules(&self) -> PlayRules {
        PlayRules {
            difficulty: self.difficulty,
            boos: self.boos,
            battle: self.battle.clone(),
            charts: self.charts,
            easiest: self.easiest,
            life_out_any_chart: self.life_out_any_chart,
            at_once: self.at_once,
            shocks: self.shocks,
            points: None,
            choice: self.choice,
            repeats: self.repeats,
        }
    }

    /// These rules with a stage's own `play` rules in place of theirs (the
    /// bias these rules' where `play` names none).
    pub fn with_play(&self, play: &PlayRules) -> MatchRules {
        MatchRules {
            difficulty: play.difficulty,
            boos: play.boos,
            battle: play.battle.clone(),
            charts: play.charts,
            easiest: play.easiest,
            life_out_any_chart: play.life_out_any_chart,
            at_once: play.at_once,
            shocks: play.shocks,
            points: play.points.unwrap_or(self.points),
            choice: play.choice,
            repeats: play.repeats,
            ..self.clone()
        }
    }

    /// The stages a match under these rules is made with: its count, or
    /// an open-ended match's first (the next ones made as it goes on).
    pub fn planned_stages(&self) -> u16 {
        if self.open_ended { 1 } else { self.stages }
    }

    /// Sets the Attacks rule: the battle with attacks, or survival alone.
    pub fn set_attacks(&mut self, on: bool) {
        let preset = crate::battle::BattlePreset::with_attacks(on);
        self.battle = preset.id().into();
    }

    /// Local CPU practice: one player and three CPUs, four stages, the
    /// battle the practice stages are played under (PROVISIONAL:
    /// `BattlePreset::GaugeAttacksV0`, the Attacks rule On: anyone turns
    /// it Off in Rules, [`MatchRules::set_attacks`]), Charts Adaptive.
    pub fn practice(opponent: OpponentSpec) -> Self {
        Self {
            stages: 4,
            seats: 4,
            cpu: CpuRules {
                mode: CpuMode::Fixed { count: 3 },
                opponent,
                roster: Vec::new(),
            },
            battle: crate::battle::BattlePreset::GAUGE_ATTACKS_V0.into(),
            charts: Charts::Adaptive,
            ..Self::hosted()
        }
    }

    /// A hosted room's starting rules: four stages, a seat for each of the
    /// cap's competitors, no CPUs.
    pub fn hosted() -> Self {
        Self {
            stages: 4,
            open_ended: false,
            seats: RoomPolicy::INITIAL_COMPETITOR_CAP,
            cpu: CpuRules {
                mode: CpuMode::Off,
                opponent: OpponentSpec {
                    level: 0,
                    seed: 0,
                    personality: None,
                    name: None,
                    targeting: None,
                },
                roster: Vec::new(),
            },
            return_each_stage: true,
            mid_match_entry: true,
            battle: Self::PROVISIONAL_BATTLE.into(),
            awards: AwardScheme::PlacementPointsV1,
            ruleset: Self::DEFAULT_RULESET.into(),
            difficulty: MatchDifficulty::Normal,
            boos: false,
            points: PointsBias::Strong,
            charts: Charts::AsPicked,
            easiest: AtEasiest::PlayOn,
            life_out_any_chart: true,
            at_once: AttacksAtOnce::Three,
            shocks: ShocksPerAttack::Four,
            choice: SongChoice::Host,
            repeats: Repeats::Allowed,
        }
    }

    /// A hosted room's starting rules under `policy`, and what Rules'
    /// Reset restores there: [`MatchRules::hosted`], with the Attacks rule
    /// On where the room plays live (`RoomPolicy::live`: its authority
    /// runs the attack ledger), as practice has it (the maintainer,
    /// 2026-11-13: "Attacks should be on by default on private rooms"),
    /// and Charts Adaptive where the room plays live (the maintainer,
    /// 2026-11-14: "I think we can also make Adaptive the default"). Off
    /// and As picked where it does not, which plays neither whatever the
    /// rules say. Only a new
    /// room starts so: a room's stored rules stay as its host left them.
    pub fn hosted_for(policy: &RoomPolicy) -> Self {
        let mut rules = Self::hosted();
        // An authority one build behind seats fewer (nine).
        rules.seats = rules.seats.min(policy.max_competitors);
        if policy.live.is_some() {
            rules.set_attacks(true);
            rules.charts = Charts::Adaptive;
        }
        rules
    }

    /// How many CPUs a match with `humans` admitted people would seat.
    pub fn cpu_seats(&self, humans: usize) -> usize {
        match self.cpu.mode {
            CpuMode::Off => 0,
            CpuMode::Fixed { count } => usize::from(count),
            CpuMode::Fill => usize::from(self.seats).saturating_sub(humans),
            CpuMode::Roster => self.cpu.roster.len(),
        }
    }

    /// The `ordinal`th CPU seat's profile (from 1): the roster's entry, or
    /// the common profile with its own seed.
    pub fn cpu_for_seat(&self, ordinal: u16) -> OpponentSpec {
        match self.cpu.mode {
            CpuMode::Roster => self
                .cpu
                .roster
                .get(usize::from(ordinal).saturating_sub(1))
                .cloned()
                .unwrap_or_else(|| self.cpu.opponent.for_seat(ordinal)),
            _ => self.cpu.opponent.for_seat(ordinal),
        }
    }

    /// Check these rules for a match of the `humans` people who want to
    /// play. Run when the draft is saved, again at the match boundary and
    /// at the start, since reservations change in between.
    pub fn validate(&self, policy: &RoomPolicy, humans: usize) -> Result<(), RulesProblem> {
        // An open-ended match's count is only what Rules shows should
        // Open be turned off: its bound is the policy's, by itself.
        if self.stages == 0 || (!self.open_ended && self.stages > policy.max_stages) {
            return Err(RulesProblem::StageCount {
                stages: self.stages,
                max: policy.max_stages,
            });
        }
        if let Err(cap) = policy.check_competitors(self.seats.into()) {
            return Err(RulesProblem::OverCap(cap));
        }
        if self.seats < policy.readiness.min_competitors {
            return Err(RulesProblem::TooFewSeats {
                seats: self.seats,
                min: policy.readiness.min_competitors,
            });
        }
        if !self.return_each_stage && self.mid_match_entry {
            return Err(RulesProblem::EliminationWithLateEntry);
        }
        if !self.cpu.opponent.fits() || !self.cpu.roster.iter().all(OpponentSpec::fits) {
            return Err(RulesProblem::CpuText);
        }
        // Bounded whatever the CPU mode (round RFa: the roster was read
        // only under `CpuMode::Roster`, so any number of entries could be
        // kept in a draft): never more CPUs than the room's competitors,
        // a client's roster at most the cap less the one who plays.
        if let Err(cap) = policy.check_competitors(self.cpu.roster.len()) {
            return Err(RulesProblem::OverCap(cap));
        }
        // The battle's id as a stage's rules bound it (`PlayRules::check`;
        // the presets' ids are under 20 bytes).
        if self.battle.len() > 64 {
            return Err(RulesProblem::BattleId);
        }
        let id = self.ruleset.as_str();
        if !Self::RULESETS.contains(&id) && !Self::LEGACY_RULESETS.contains(&id) {
            return Err(RulesProblem::UnknownRuleset);
        }
        let seats = usize::from(self.seats);
        if humans > seats {
            return Err(RulesProblem::HumansExceedSeats {
                humans: humans.try_into().unwrap_or(u16::MAX),
                seats: self.seats,
            });
        }
        let cpus = self.cpu_seats(humans);
        if humans + cpus > seats {
            return Err(RulesProblem::CpusExceedSeats {
                humans: humans.try_into().unwrap_or(u16::MAX),
                cpus: cpus.try_into().unwrap_or(u16::MAX),
                seats: self.seats,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuRules {
    pub mode: CpuMode,
    /// The common profile of the match's CPUs; each seat gets its own seed.
    pub opponent: OpponentSpec,
    /// [`CpuMode::Roster`]'s CPUs, each its own profile (M7b's named CPUs),
    /// in seat order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roster: Vec<OpponentSpec>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpuMode {
    Off,
    Fixed {
        count: u16,
    },
    /// Fill the seats people leave open at the roster's lock.
    Fill,
    /// The CPUs [`CpuRules::roster`] lists, each its own (M7b).
    Roster,
}

/// Why a set of rules cannot be used (now).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RulesProblem {
    StageCount {
        stages: u16,
        max: u16,
    },
    OverCap(CapExceeded),
    TooFewSeats {
        seats: u16,
        min: u16,
    },
    /// Persistent elimination and mid-match entry cannot be combined: a
    /// late entrant would skip the elimination that defines the format.
    EliminationWithLateEntry,
    /// More people want to play than the rules seat.
    HumansExceedSeats {
        humans: u16,
        seats: u16,
    },
    /// A fixed CPU count leaves no room for the people who want to play.
    CpusExceedSeats {
        humans: u16,
        cpus: u16,
        seats: u16,
    },
    /// A CPU's name or personality is too long.
    CpuText,
    /// Neither one of [`MatchRules::RULESETS`] nor an id read as one
    /// ([`MatchRules::LEGACY_RULESETS`]).
    UnknownRuleset,
    /// A stage's rules ([`PlayRules`]) name no battle, or one too long.
    BattleId,
    /// CPUs in a room that cannot seat them: an online room that does not
    /// play live ([`RoomPolicy::seats_cpus`]).
    CpusNotHonored,
    /// Song choice: Group in a room with no song list (CPU practice picks
    /// from the player's own library): room model revision 22.
    GroupNeedsList,
    /// A problem only an authority before revision 9 named (a rule its
    /// policy said it did not honor), as a server's stored record of a
    /// refusal may still hold it: read, never made.
    #[serde(other)]
    Retired,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Adaptive by default (2026-11-14) where the room honors it, and
    /// stored or received rules keep their meaning: rules that name no
    /// chart rule were As picked and still read so; Adaptive is written
    /// out, so a new room's rules read as Adaptive by every build.
    #[test]
    fn adaptive_is_a_new_rooms_default_and_old_rules_keep_their_meaning() {
        let practice = MatchRules::practice(OpponentSpec {
            level: 4,
            seed: 1,
            personality: None,
            name: None,
            targeting: None,
        });
        assert_eq!(practice.charts, Charts::Adaptive);
        let json = serde_json::to_value(&practice).unwrap();
        assert_eq!(json["charts"], "adaptive");
        assert_eq!(serde_json::from_value::<MatchRules>(json.clone()).unwrap(), practice);
        // Stored before (no chart rule named): As picked, as it was.
        let mut stored = json;
        stored.as_object_mut().unwrap().remove("charts");
        let read: MatchRules = serde_json::from_value(stored).unwrap();
        assert_eq!(read.charts, Charts::AsPicked);
        // As picked chosen now is written as it always was (left out) and
        // read back as As picked.
        let mut picked = practice.clone();
        picked.charts = Charts::AsPicked;
        let json = serde_json::to_value(&picked).unwrap();
        assert!(json.get("charts").is_none());
        assert_eq!(serde_json::from_value::<MatchRules>(json).unwrap(), picked);
    }

    #[test]
    fn charts_is_an_additive_match_rule_read_from_the_step_down_before_it() {
        // As picked by default, left out of the JSON then, read as As
        // picked where missing (rules from an authority that predates it).
        let rules = MatchRules::hosted();
        assert_eq!(rules.charts, Charts::AsPicked);
        let json = serde_json::to_value(&rules).unwrap();
        assert!(json.get("charts").is_none());
        let mut on = rules.clone();
        on.charts = Charts::Adaptive;
        let json = serde_json::to_value(&on).unwrap();
        assert_eq!(json["charts"], "adaptive");
        assert_eq!(serde_json::from_value::<MatchRules>(json.clone()).unwrap(), on);
        // The rule it replaces: "At zero life: Step down" reads as
        // Adaptive, Out as As picked, in the match's rules and a stage's.
        let mut old = json.clone();
        let o = old.as_object_mut().unwrap();
        o.remove("charts");
        o.insert("at_zero".into(), "step_down".into());
        assert_eq!(serde_json::from_value::<MatchRules>(old.clone()).unwrap(), on);
        old["at_zero"] = "out".into();
        assert_eq!(serde_json::from_value::<MatchRules>(old).unwrap(), rules);
        let play: PlayRules =
            serde_json::from_value(serde_json::json!({"battle": "gauge-survival-v0", "at_zero": "step_down"}))
                .unwrap();
        assert_eq!(play.charts, Charts::Adaptive);
        assert_eq!(Charts::Adaptive.rank_by(), RankBy::Score);
        assert_eq!(Charts::AsPicked.rank_by(), RankBy::Life);
        assert_eq!(play.check(), Ok(()));
        // A refusal only an authority before revision 9 made reads, as a
        // server's stored record of it may hold it.
        for retired in [
            "step_down_not_honored",
            "adaptive_not_honored",
            "points_not_honored",
            "at_once_not_honored",
        ] {
            let r: RulesProblem = serde_json::from_value(retired.into()).unwrap();
            assert_eq!(r, RulesProblem::Retired, "{retired}");
        }
    }

    #[test]
    fn attacks_at_once_is_an_additive_match_rule_three_by_default() {
        let rules = MatchRules::practice(spec());
        assert_eq!(rules.at_once, AttacksAtOnce::Three);
        assert_eq!(rules.at_once.limit(), Some(3));
        let json = serde_json::to_value(&rules).unwrap();
        assert!(json.get("at_once").is_none(), "left out at its default");
        let mut one = rules.clone();
        one.at_once = AttacksAtOnce::One;
        let json = serde_json::to_value(&one).unwrap();
        assert_eq!(json["at_once"], "one");
        assert_eq!(serde_json::from_value::<MatchRules>(json).unwrap(), one);
        let mut none = rules.clone();
        none.at_once = AttacksAtOnce::NoLimit;
        assert_eq!(serde_json::to_value(&none).unwrap()["at_once"], "no_limit");
        assert_eq!(none.at_once.limit(), None);
        // Per stage: a later stage's rules carry it, and give it back.
        let play = one.play_rules();
        assert_eq!(play.at_once, AttacksAtOnce::One);
        assert_eq!(rules.with_play(&play).at_once, AttacksAtOnce::One);
        for a in AttacksAtOnce::ALL {
            assert_eq!(AttacksAtOnce::of_limit(a.limit()), a);
            assert_eq!(AttacksAtOnce::ALL[a.index()], a);
        }
        assert_eq!(play.check(), Ok(()));
    }

    /// Shocks per attack (feedback round N2): four for a new room, always
    /// written; a match's rules that name none (stored or sent before the
    /// rule) are eight, the next match's draft four; per stage as Attacks
    /// at once.
    #[test]
    fn shocks_per_attack_is_four_for_new_rooms_and_eight_where_rules_name_none() {
        for rules in [
            MatchRules::practice(spec()),
            MatchRules::hosted(),
            MatchRules::hosted_for(&RoomPolicy::default().with_live()),
        ] {
            assert_eq!(rules.shocks, ShocksPerAttack::Four);
            let json = serde_json::to_value(&rules).unwrap();
            assert_eq!(json["shocks"], "four");
            assert_eq!(serde_json::from_value::<MatchRules>(json.clone()).unwrap(), rules);
            // From before the rule: a match's eight, written out; the next
            // match's draft four.
            let mut stored = json;
            stored.as_object_mut().unwrap().remove("shocks");
            let read: MatchRules = serde_json::from_value(stored.clone()).unwrap();
            assert_eq!(read.shocks, ShocksPerAttack::Eight);
            assert_eq!(serde_json::to_value(&read).unwrap()["shocks"], "eight");
            let draft: crate::state::NextMatchDraft = serde_json::from_value(serde_json::json!({
                "rules": stored, "saved_at": 0, "review": null
            }))
            .unwrap();
            assert_eq!(draft.rules.shocks, ShocksPerAttack::Four);
            let mut eight = draft.clone();
            eight.rules.shocks = ShocksPerAttack::Eight;
            let back: crate::state::NextMatchDraft =
                serde_json::from_value(serde_json::to_value(&eight).unwrap()).unwrap();
            assert_eq!(back, eight, "a draft of eight chosen stays eight");
            // Per stage: a later stage's rules carry it, and give it back.
            let mut two = rules.clone();
            two.shocks = ShocksPerAttack::Two;
            let play = two.play_rules();
            assert_eq!(play.shocks, ShocksPerAttack::Two);
            assert_eq!(rules.with_play(&play).shocks, ShocksPerAttack::Two);
            assert_eq!(serde_json::to_value(&play).unwrap()["shocks"], "two");
            assert_eq!(play.check(), Ok(()));
        }
        // A stage's rules stored before the rule: eight.
        let play: PlayRules =
            serde_json::from_value(serde_json::json!({"battle": "gauge-attacks-v0"})).unwrap();
        assert_eq!(play.shocks, ShocksPerAttack::Eight);
        assert_eq!(serde_json::to_value(&play).unwrap()["shocks"], "eight");
        assert_eq!(ShocksPerAttack::ALL.map(ShocksPerAttack::count), [2, 4, 6, 8]);
        for s in ShocksPerAttack::ALL {
            assert_eq!(ShocksPerAttack::of_count(s.count()), s);
            assert_eq!(ShocksPerAttack::ALL[s.index()], s);
        }
        assert_eq!(ShocksPerAttack::default(), ShocksPerAttack::Four);
    }

    #[test]
    fn ddi_is_the_only_ruleset_and_old_values_read_as_it() {
        assert_eq!(MatchRules::RULESETS, ["ddi"]);
        assert_eq!(MatchRules::hosted().ruleset, "ddi");
        assert_eq!(MatchRules::practice(spec()).ruleset, "ddi");
        assert_eq!(MatchRules::hosted().ruleset_id(), "ddi");
        // Rules kept before the ruleset was a rule.
        let mut json = serde_json::to_value(MatchRules::hosted()).unwrap();
        json.as_object_mut().unwrap().remove("ruleset");
        let old: MatchRules = serde_json::from_value(json).unwrap();
        assert_eq!(old, MatchRules::hosted());
        // Every id a room could name before is read, valid, kept as it
        // came (an authority one build behind knows it) and played as DDI.
        for id in MatchRules::LEGACY_RULESETS {
            let mut json = serde_json::to_value(MatchRules::hosted()).unwrap();
            json["ruleset"] = id.into();
            let r: MatchRules = serde_json::from_value(json).unwrap();
            assert_eq!(r.ruleset, id);
            assert_eq!(r.ruleset_id(), "ddi", "{id}");
            assert!(r.validate(&RoomPolicy::default(), 1).is_ok(), "{id}");
            assert_eq!(serde_json::to_value(&r).unwrap()["ruleset"], id);
        }
    }

    #[test]
    fn difficulty_and_boos_are_additive_match_rules() {
        let rules = MatchRules::hosted();
        assert_eq!(rules.difficulty, MatchDifficulty::Normal);
        assert!(!rules.boos);
        // The defaults are left out: the rules are on the wire what they
        // were, so an authority or a client one build behind reads them.
        let json = serde_json::to_value(&rules).unwrap();
        assert!(json.get("difficulty").is_none() && json.get("boos").is_none());
        let mut set = rules.clone();
        set.difficulty = MatchDifficulty::Hard;
        set.boos = true;
        let json = serde_json::to_value(&set).unwrap();
        assert_eq!(json["difficulty"], "hard");
        assert_eq!(json["boos"], true);
        assert_eq!(serde_json::from_value::<MatchRules>(json).unwrap(), set);
        assert!(set.validate(&RoomPolicy::default(), 1).is_ok());
        assert_eq!(
            MatchDifficulty::ALL.map(MatchDifficulty::index),
            [0, 1, 2]
        );
    }

    #[test]
    fn the_points_bias_is_an_additive_match_rule() {
        let rules = MatchRules::hosted();
        assert_eq!(rules.points, PointsBias::Strong);
        let json = serde_json::to_value(&rules).unwrap();
        assert!(json.get("points").is_none(), "left out at Strong");
        let mut set = rules.clone();
        set.points = PointsBias::Mild;
        let json = serde_json::to_value(&set).unwrap();
        assert_eq!(json["points"], "mild");
        assert_eq!(serde_json::from_value::<MatchRules>(json).unwrap(), set);
    }

    #[test]
    fn attacks_are_a_match_rule_that_chooses_the_battle() {
        // On by default where attacks are offered: CPU practice.
        let mut rules = MatchRules::practice(spec());
        assert!(rules.attacks(), "on by default in practice");
        assert_eq!(rules.battle, "gauge-attacks-v0");
        rules.set_attacks(false);
        assert!(!rules.attacks());
        assert_eq!(rules.battle, "gauge-survival-v0");
        rules.set_attacks(true);
        assert!(rules.attacks());
        assert_eq!(rules.battle, "gauge-attacks-v0");
        // A hosted room's battle is not one with attacks, whoever made
        // the room (an older client's and an older server's rules name
        // the same battle).
        assert!(!MatchRules::hosted().attacks());
        assert_eq!(MatchRules::hosted().battle, MatchRules::PROVISIONAL_BATTLE);
    }

    fn spec() -> OpponentSpec {
        OpponentSpec {
            level: 2,
            seed: 1,
            personality: None,
            name: None,
            targeting: None,
        }
    }

    #[test]
    fn the_cap_is_one_policy_check() {
        let policy = RoomPolicy::default();
        assert!(policy.check_competitors(73).is_ok());
        assert_eq!(
            policy.check_competitors(74),
            Err(CapExceeded {
                requested: 74,
                cap: 73
            })
        );
        let mut rules = MatchRules::hosted();
        rules.seats = 74;
        assert_eq!(
            rules.validate(&policy, 1),
            Err(RulesProblem::OverCap(CapExceeded {
                requested: 74,
                cap: 73
            }))
        );
        // A larger policy is a value, not an architecture change.
        let large = RoomPolicy {
            max_competitors: 128,
            ..RoomPolicy::default()
        };
        assert!(rules.validate(&large, 1).is_ok());
    }

    #[test]
    fn rules_are_checked_against_the_people_who_want_to_play() {
        let policy = RoomPolicy::default();
        let practice = MatchRules::practice(spec());
        assert!(practice.validate(&policy, 1).is_ok());
        assert_eq!(
            practice.validate(&policy, 2),
            Err(RulesProblem::CpusExceedSeats {
                humans: 2,
                cpus: 3,
                seats: 4
            })
        );
        let mut fill = MatchRules::hosted();
        fill.cpu.mode = CpuMode::Fill;
        fill.seats = 4;
        assert_eq!(fill.cpu_seats(3), 1);
        assert_eq!(
            fill.validate(&policy, 5),
            Err(RulesProblem::HumansExceedSeats {
                humans: 5,
                seats: 4
            })
        );
        let mut both = MatchRules::hosted();
        both.return_each_stage = false;
        both.mid_match_entry = true;
        assert_eq!(
            both.validate(&policy, 1),
            Err(RulesProblem::EliminationWithLateEntry)
        );
        let mut odd = MatchRules::hosted();
        odd.ruleset = "danoni".into();
        assert_eq!(odd.validate(&policy, 1), Err(RulesProblem::UnknownRuleset));
        let mut none = MatchRules::hosted();
        none.stages = 0;
        assert!(matches!(
            none.validate(&policy, 1),
            Err(RulesProblem::StageCount { .. })
        ));
    }
}
