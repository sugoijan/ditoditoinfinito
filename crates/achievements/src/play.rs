//! A Freeplay play as the goals read it, and what makes it count.

use ddi_chart::ChartDigest;
use ddi_chart::Difficulty as Label;
use ddi_engine::rules::ddi::{self, DdiOptions, Lamp};
use ddi_engine::{Appearance, PlayOptions, Results, RulesetKey, Turn};
use ddi_library::bundled_charts;

use crate::goals::{Boos, Goal, GoalId, Group, Rules, timing_at_least};

/// How a play or a stage came about. [`Origin::Played`], a human's own
/// play finished in the game, may earn any goal; [`Origin::Imported`] the
/// counting goals alone ([`Origin::may_earn`]); every other is left out,
/// as is a play judged again later.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    /// Played by the player and finished (cleared, failed or a stage's
    /// end): the only one that counts.
    Played,
    /// A kept play watched again.
    Replay,
    /// Played by the game itself.
    Autoplay,
    /// A kept play judged again (a newer judge, a re-read chart).
    Rejudged,
    /// The chart editor's playtest.
    EditorTest,
    /// A preview, a demo, a picture's staged play.
    Preview,
    /// A bot's or a CPU's play.
    Bot,
    /// Another player's play watched.
    Watched,
    /// A simulation or a study.
    Simulated,
    /// A play brought in from another profile's history, or a kept play
    /// that may be one: nothing kept tells an imported play from one
    /// played here.
    Imported,
}

impl Origin {
    /// Whether a play of this origin may count toward `group`'s goals:
    /// an imported one only toward the counting goals
    /// ([`Group::Exploration`]), never a modifier's or a skill's.
    pub fn may_earn(self, group: Group) -> bool {
        match self {
            Origin::Played => true,
            Origin::Imported => group == Group::Exploration,
            _ => false,
        }
    }
}

/// A finished Freeplay play, as the goals read it.
#[derive(Clone, Debug, PartialEq)]
pub struct FreeplayPlay {
    pub origin: Origin,
    /// The song's stable id (the library's).
    pub song: String,
    /// The digest of the chart as played ([`ddi_chart::Song::chart_digest`]).
    pub chart: ChartDigest,
    /// The ruleset played ([`RulesetKey::id`]).
    pub ruleset: String,
    /// DDI's options as played, under DDI's rules.
    pub ddi: Option<DdiOptions>,
    /// DDI's lamp, under DDI's rules ([`Results::ddi`]).
    pub ddi_lamp: Option<Lamp>,
    /// Cleared: neither failed nor quit, and its life never ran out
    /// (`life_ran_out`), whatever its fail type made of that.
    pub cleared: bool,
    /// [`Results::assist`].
    pub assisted: bool,
    pub max_combo: u32,
    /// Holds and rolls kept to their end, and let go.
    pub holds_kept: u32,
    pub holds_dropped: u32,
    /// Holds and rolls whose head was missed: neither kept nor let go
    /// (under DDI and the StepMania rulesets a missed head leaves its
    /// Miss alone). Not held.
    pub holds_missed: u32,
    /// The turn played.
    pub turn: Turn,
    /// Reverse scrolling as played.
    pub reverse: bool,
    /// What the notes looked like as they came: the play's appearance as
    /// it was played ([`Results::appearance`]), whatever the settings say
    /// later. The lane covers changed during play are not an appearance.
    pub look: Appearance,
    /// The music rate played (song seconds a second: 1.0 the song's own).
    pub rate: f64,
}

impl FreeplayPlay {
    /// The play a finished Freeplay play's results make: its song's id,
    /// the digest of the chart played, its ruleset and options as played,
    /// and `holds`, the holds and rolls of the chart as it was played
    /// (after its turn and cut: `Judge::hold_count` of the play's own
    /// player): those neither kept nor let go had their head missed.
    pub fn of(
        origin: Origin,
        song: &str,
        chart: ChartDigest,
        ruleset: &RulesetKey,
        results: &Results,
        options: &PlayOptions,
        holds: u32,
    ) -> FreeplayPlay {
        let tally = &results.tally;
        FreeplayPlay {
            origin,
            song: song.to_owned(),
            chart,
            ruleset: ruleset.id.clone(),
            ddi: ruleset.ddi.filter(|_| ruleset.id == ddi::ID),
            ddi_lamp: results.ddi.as_ref().map(|d| d.lamp),
            cleared: !results.failed && !results.quit && !life_ran_out(ruleset, results),
            assisted: results.assist,
            max_combo: results.max_combo,
            holds_kept: tally.held,
            holds_dropped: tally.let_go,
            holds_missed: holds.saturating_sub(tally.held.saturating_add(tally.let_go)),
            turn: results.transform.turn,
            reverse: options.scroll.reverse,
            look: results.appearance,
            rate: options.clock.rate,
        }
    }

    /// The bundled chart this play's chart is an original of, if any:
    /// found in the compiled-in list under the play's song id with the
    /// digest played. An edited chart, a bundled chart under another
    /// song's id and an imported song are not.
    pub fn original(&self, rules: &Rules) -> Option<&'static bundled_charts::BundledChart> {
        bundled_charts::find(&self.song, self.chart)
            .filter(|c| rules.generated_versions_are_original || c.derivation.is_none())
    }
}

/// Whether the play's life ran out at some point
/// ([`Results::gauge_failed_at`]): a play under Fail: Off, or under Fail
/// at end whose bar came back by the end, goes on and is not failed, yet
/// it is no clear for a goal. Only where [`life_counts`].
pub fn life_ran_out(ruleset: &RulesetKey, results: &Results) -> bool {
    results.gauge_failed_at.is_some() && life_counts(ruleset)
}

/// Whether life run out during a play under `ruleset` keeps it from being
/// a clear. Not under Dancing☆Onigiri: its gauge's word "failed" means
/// life under the gauge's border (most start under it), not life run out,
/// and the play is checked at its end: left to the play's own word, an
/// open question.
pub fn life_counts(ruleset: &RulesetKey) -> bool {
    ruleset.id != "danoni"
}

/// Why a play or a stage does not earn a goal.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Miss {
    /// Not a play that may earn the goal ([`Origin::may_earn`]).
    NotEligible,
    /// The goal is a Battle one, or a Freeplay one.
    OtherMode,
    NotCleared,
    Assisted,
    NotOriginalBundled,
    /// Neither Hard nor Challenge.
    Label,
    NotDdi,
    /// DDI's timing difficulty easier than the goal's least.
    Timing,
    /// Boos off where the goal asks for them on.
    Boos,
    /// Played below the song's own music rate, or at a rate that is not a
    /// finite number, where the goal asks for the song's own or faster.
    Slowed,
    /// Short of the goal's number, or not the goal's modifier or lamp.
    Short,
    /// Archived goals are not granted.
    Archived,
    /// Not a confirmed placement, a forfeit, or no opponent.
    NoPlacement,
    /// Out before the stage's end.
    Out,
    /// Attacks were off.
    NoAttacks,
    /// A shock stepped on.
    ShockHit,
    /// Not first, or first with another.
    NotOutrightFirst,
}

/// Whether `play` earns `goal` by itself (a counting goal: whether it
/// adds to it, [`crate::Progress`] counts).
pub fn check(rules: &Rules, goal: &Goal, play: &FreeplayPlay) -> Result<(), Miss> {
    if goal.archived {
        return Err(Miss::Archived);
    }
    if !play.origin.may_earn(goal.group) {
        return Err(Miss::NotEligible);
    }
    if goal.group == Group::Battle {
        return Err(Miss::OtherMode);
    }
    if !play.cleared {
        return Err(Miss::NotCleared);
    }
    if goal.unassisted && play.assisted {
        return Err(Miss::Assisted);
    }
    // What is not a finite number is no rate: any doubt is no.
    if goal.full_rate && !(play.rate.is_finite() && play.rate >= 1.0) {
        return Err(Miss::Slowed);
    }
    let original = play.original(rules);
    if goal.original_bundled && original.is_none() {
        return Err(Miss::NotOriginalBundled);
    }
    if goal.ddi_only {
        let Some(options) = play.ddi else {
            return Err(Miss::NotDdi);
        };
        if let Some(least) = goal.min_timing
            && !timing_at_least(options.difficulty, least)
        {
            return Err(Miss::Timing);
        }
        if goal.boos == Boos::On && !options.boos {
            return Err(Miss::Boos);
        }
    }
    let short = |ok: bool| if ok { Ok(()) } else { Err(Miss::Short) };
    match goal.id {
        GoalId::FreeplayClear
        | GoalId::SongVariety
        | GoalId::SameSongVariety
        | GoalId::RulesetVariety
        | GoalId::ChartVariety => Ok(()),
        GoalId::MirrorClear => short(play.turn == Turn::Mirror),
        GoalId::ReverseClear => short(play.reverse),
        GoalId::HiddenSudden => short(rules.hidden(play.look) || rules.sudden(play.look)),
        GoalId::StealthClear => short(play.look == Appearance::Stealth),
        GoalId::ComboMilestone => short(play.max_combo >= goal.target),
        GoalId::HoldStreak => short(
            play.holds_kept >= goal.target && play.holds_dropped == 0 && play.holds_missed == 0,
        ),
        GoalId::HardClear => match original {
            Some(c) if matches!(c.difficulty, Label::Hard | Label::Challenge) => Ok(()),
            _ => Err(Miss::Label),
        },
        GoalId::DdiFullCombo => short(play.ddi_lamp.is_some_and(|l| l >= Lamp::FullCombo)),
        GoalId::DdiAmazingFc => short(play.ddi_lamp.is_some_and(|l| l >= Lamp::AmazingFullCombo)),
        GoalId::BattleFinish
        | GoalId::BattleSurvive
        | GoalId::BattleDodge
        | GoalId::BattleFirst => Err(Miss::OtherMode),
    }
}
