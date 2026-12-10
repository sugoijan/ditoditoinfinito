//! A room in Settings (round ST3, `docs/plans/ui-levels.md`, section 23):
//! This room, the first section while the player is in a room, and
//! Battle → When you host, what a new room of theirs starts with.
//!
//! **This room** ([`RoomPart`]) reads and writes the room itself, never a
//! copy of it: each card shows the room as it is now (another host's
//! change, a stage beginning, a role lost: [`RoomPart::refresh`]), and a
//! change goes to the room as the room's own screens send it
//! (`RoomClient`'s `save_rules_at`, `change_stage_rules_at`,
//! `restart_match_at`, `set_host_leaves`, `set_who_adds`,
//! `set_song_list`, `choose_twitch`, `set_audience_open`, `set_intent`,
//! `set_targeting`). Who may change what is the room's to say
//! (`ddi_room::can` through `RoomClient::may` and its `may_…`): a card the
//! player may not change is read, never opened ([`OptionDef::locked`]).
//!
//! - **Match rules** are applied together, as the room's Rules pop-up applied
//!   them: changed cards are held here and marked, and the bar under them
//!   says how many wait and where they apply, with Discard and Apply (and
//!   Apply and restart during a match, where the room takes it). During a
//!   match, "Changes apply" chooses a later stage or the next match, and
//!   from a later stage only a stage's own rules change. A save someone
//!   else made meanwhile is said as the pop-up said it: the room's rules
//!   shown as they are now, the changes gone (`Rejection::Stale`). A pick
//!   is no such save (round RHC, the maintainer's decision of 2026-12-10):
//!   the changes stay held where a match starts or a stage begins before
//!   they are applied, moved where they can land now and said so in one
//!   quiet line under the bar ([`Moved`]), as is a group's draw counting
//!   down for the stage they would land on. Nothing of it reaches the
//!   room before Apply.
//! - **Room settings** and **You** take effect at once.
//! - **When you host**: "Keep as my defaults" copies the room's rules and
//!   settings to the player's defaults.
//!
//! **When you host** ([`host_rows`]) is the settings' `hosting`
//! (`crate::state::hosting`), its rows changed as any setting is.

use std::rc::Rc;

use ddi_l10n::UiText;
use ddi_l10n::msg::{options as om, room as m};
use ddi_room::attacks::Targeting;
use ddi_room::{
    AtEasiest, AttacksAtOnce, Capability, Charts, HostLeaves, MatchDifficulty, MatchRules, Phase,
    PointsBias, Repeats, Revision, ShocksPerAttack, SongChoice, StageId, TwitchChat, TwitchMirror,
    WhenFull, WhoAdds,
};

use super::data::{OptionDef, OptionKind, OptionSection};
use super::options_model::{actions, choice, row};
use super::room::{self as room_screen, RuleGates, rules_diff};
use crate::state::cpu_roster;
use crate::state::hosting::HostDefaults;
use crate::state::room::{Refusal, SharedRoom};

/// The tree's section of This room (its id).
pub const SECTION: &str = "Room";
/// This room's rows' ids start so; When you host's so.
pub const PREFIX: &str = "room.";
pub const HOST_PREFIX: &str = "host.";

/// The key Settings' tables know row `id` by: a room's rule and When you
/// host's by `rule.` and their key (`room.boos`, `host.boos`:
/// `rule.boos`); any other row by its id.
pub fn rule_key(id: &str) -> std::borrow::Cow<'_, str> {
    match id
        .strip_prefix(PREFIX)
        .or_else(|| id.strip_prefix(HOST_PREFIX))
    {
        Some(k) => format!("rule.{k}").into(),
        None => id.into(),
    }
}

/// The bar under the match rules (a strip of buttons).
pub const APPLY: &str = "room.apply";
/// The CPU opponents' cards: their buttons open the roster.
pub const CPUS: &str = "room.cpus";
pub const HOST_CPUS: &str = "host.cpus";
/// "Keep as my defaults".
pub const KEEP: &str = "room.keep";

/// The sizes a room's song list steps through (Host options' before).
pub const LIST_SIZES: [u16; 11] = [5, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100];

/// The rules a running match may change from a later stage on
/// (`ddi_room::PlayRules`, Points with them).
const PER_STAGE: [&str; 10] = [
    "difficulty", "boos", "charts", "easiest", "attacks", "at_once", "shocks", "choice", "repeats",
    "points",
];

/// What a press of one of This room's buttons asks of the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomAct {
    /// Done here (the rows changed).
    Done,
    /// Nothing.
    Nothing,
    /// Apply and restart: asked once ("Restart the match?") first.
    Restart,
    /// The CPU opponents' roster: This room's (held with the rules), or
    /// When you host's (CPU practice's, kept at once).
    Roster { host: bool },
}

/// Where the changes held were moved since they were made, by the room
/// moving on before they were applied (round RHC): said under the bar
/// until they are applied or discarded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moved {
    /// A match started (a pick, a draw's pick): they apply to it from its
    /// next stage not begun where all are a stage's own, else to the next
    /// match (or to this one by Apply and restart).
    Started,
    /// The stage they were to apply from (`was`) began: they apply from a
    /// later one.
    Later { was: u16 },
    /// No stage of the match is left for them: the next match's.
    NoStage,
}

/// This room: the room, and the match rules as changed and not applied.
pub struct RoomPart {
    pub room: SharedRoom,
    /// The next match's rules as edited.
    draft: MatchRules,
    /// During a match, the rules of the stage a change lands on as edited.
    stage_draft: MatchRules,
    /// During a match, the edits go to a later stage (else the next match).
    to_stage: bool,
    /// The room's revision the drafts were copied at.
    base: Revision,
    /// The running match when the drafts were copied (none: none ran): a
    /// match started since moves the changes held rather than refusing
    /// them ([`RoomPart::follow_start`]).
    match_at_base: Option<ddi_room::MatchId>,
    /// The next match's rules as the room had them at `base`: a match's
    /// start saves them anew without changing them, someone else's save
    /// changes them.
    base_next: MatchRules,
    /// Where the changes held were moved since they were made.
    moved: Option<Moved>,
    /// The stage a change lands on and its number, when last read.
    from: Option<(StageId, u16)>,
    /// The player changed a rule since the drafts were copied.
    edited: bool,
    /// Applied, the room's answer not here yet (an online room).
    awaiting: bool,
    /// What the room said of the last Apply.
    problem: Option<String>,
    /// The room's version the rows were last made at.
    seen: u64,
    /// This room's rows and changes waiting as last made for the screen
    /// ([`RoomPart::refresh`]), and [`RoomPart::built`] once they were
    /// made: rows made since by anything else may show others.
    shown: Option<(Vec<OptionDef>, usize, u64)>,
    /// How many times Settings' rows were made (`OptionsModel::data_at`,
    /// [`RoomPart::made`]).
    built: std::cell::Cell<u64>,
    /// Draws for the roster's Add random.
    pub draws: u64,
}

impl RoomPart {
    pub fn new(room: SharedRoom) -> RoomPart {
        let draws = room.borrow().now_ms();
        let mut part = RoomPart {
            room,
            draft: MatchRules::hosted(),
            stage_draft: MatchRules::hosted(),
            to_stage: true,
            base: Revision::default(),
            match_at_base: None,
            base_next: MatchRules::hosted(),
            moved: None,
            from: None,
            edited: false,
            awaiting: false,
            problem: None,
            seen: 0,
            shown: None,
            built: std::cell::Cell::new(0),
            draws,
        };
        part.reload();
        part
    }

    /// The drafts copied from the room again, at its revision now.
    fn reload(&mut self) {
        let r = self.room.borrow();
        let draft = r.state().next.rules.clone().normalized();
        self.stage_draft = r
            .rules_ahead()
            .map(MatchRules::normalized)
            .unwrap_or_else(|| draft.clone());
        self.base_next = draft.clone();
        self.draft = draft;
        self.base = r.revision();
        self.match_at_base = r.state().current.as_ref().map(|m| m.id);
        self.from = r.rules_land_on();
        self.seen = r.version();
        self.edited = false;
        self.moved = None;
    }

    /// Where a change of a later stage saved now would land, where the
    /// player may make one.
    fn landing_now(&self) -> Option<(StageId, u16)> {
        let r = self.room.borrow();
        r.may_change_stage_rules().then(|| r.rules_land_on()).flatten()
    }

    /// A match started since the drafts were copied and nothing else
    /// changed the rules meanwhile (round RHC, the maintainer's decision
    /// of 2026-12-10, round DR's refusal undone): the changes held, based
    /// on the room as it is now, and moved where they can land: all a
    /// stage's own, to the match from its next stage not begun (the
    /// room's `rules_land_on`); else on the next match, as made. Whether
    /// they were.
    fn follow_start(&mut self) -> bool {
        if !self.edited || self.awaiting || !self.match_started_since_base() {
            return false;
        }
        let room_next = {
            let r = self.room.borrow();
            let s = r.state();
            let next = s.next.rules.clone().normalized();
            let changed = s.current.as_ref().is_some_and(|m| m.changes_saved_at() > self.base);
            if next != self.base_next || changed {
                return false;
            }
            next
        };
        let (next, _) = self.pending_ids();
        let ahead = self.room.borrow().rules_ahead().map(MatchRules::normalized);
        match ahead {
            Some(mut stage)
                if self.stage_offered()
                    && !next.is_empty()
                    && next.iter().all(|id| PER_STAGE.contains(id)) =>
            {
                for id in &next {
                    stage.set_rule(id, self.draft.rule_index(id));
                }
                self.stage_draft = stage;
                self.draft = room_next.clone();
                self.to_stage = true;
            }
            ahead => {
                if let Some(a) = ahead {
                    self.stage_draft = a;
                }
                self.to_stage = false;
            }
        }
        let r = self.room.borrow();
        self.base = r.revision();
        self.match_at_base = r.state().current.as_ref().map(|m| m.id);
        self.base_next = room_next;
        self.seen = r.version();
        drop(r);
        self.from = self.landing_now();
        self.moved = Some(Moved::Started);
        true
    }

    /// The changes of a later stage held, against the rules of the stage
    /// they were to land on (`from`).
    fn stage_changes(&self, from: Option<(StageId, u16)>) -> Vec<&'static str> {
        let Some((stage, _)) = from else {
            return Vec::new();
        };
        if !self.to_stage {
            return Vec::new();
        }
        let Some(rules) = self.room.borrow().rules_for_stage(stage) else {
            return Vec::new();
        };
        rules_diff(
            &rules,
            &self.stage_draft,
            RuleGates {
                stages: false,
                cpus: None,
                ..self.gates()
            },
        )
    }

    /// Nothing held differs from the room's rules now (the room took the
    /// same values meanwhile): the cards follow the room again.
    fn drop_if_none(&mut self) {
        if self.edited && self.pending() == 0 && self.problem.is_none() {
            self.reload();
        }
    }

    /// The changes thrown away: the room's rules shown as they are.
    pub fn discard(&mut self) {
        self.reload();
        self.problem = None;
        self.awaiting = false;
    }

    /// A match is running (its first stage's readiness to its last
    /// stage's end).
    fn running(&self) -> bool {
        let r = self.room.borrow();
        r.state().phase.kind().match_running() && r.locked_rules().is_some()
    }

    /// The edits may go to a later stage of the running match.
    fn stage_offered(&self) -> bool {
        self.running() && self.room.borrow().may_change_stage_rules()
    }

    fn to_stage(&self) -> bool {
        self.to_stage && self.stage_offered()
    }

    /// The player may change the match rules.
    fn editable(&self) -> bool {
        self.room.borrow().may(Capability::EditNextRules)
    }

    /// Rule `id` may be changed now: by who may edit rules, and from a
    /// later stage only a stage's own.
    fn row_editable(&self, id: &str) -> bool {
        self.editable() && (!self.to_stage() || PER_STAGE.contains(&id))
    }

    /// The rules a per-stage card shows and changes.
    fn edited_rules(&self) -> &MatchRules {
        if self.to_stage() {
            &self.stage_draft
        } else {
            &self.draft
        }
    }

    fn edited_mut(&mut self) -> &mut MatchRules {
        if self.to_stage() {
            &mut self.stage_draft
        } else {
            &mut self.draft
        }
    }

    /// What the per-stage cards are compared with: the stage's rules
    /// where the edits go there, else the next match's as the room has
    /// them.
    fn base_rules(&self) -> MatchRules {
        let r = self.room.borrow();
        if self.to_stage() {
            r.rules_ahead().unwrap_or_else(|| r.state().next.rules.clone())
        } else {
            r.state().next.rules.clone()
        }
    }

    fn gates(&self) -> RuleGates {
        let r = self.room.borrow();
        RuleGates {
            stages: true,
            charts: r.adaptive_offered(),
            cpus: r.cpus_offered().then(|| r.humans()),
            attacks: r.attacks_offered(),
            at_once: r.attacks_offered(),
            shocks: r.attacks_offered(),
            points: true,
            choice: r.has_song_list(),
        }
    }

    /// The rules changed and not applied, each where it goes: the next
    /// match's, then a later stage's.
    fn pending_ids(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        if !self.edited || self.awaiting {
            return (Vec::new(), Vec::new());
        }
        let gates = self.gates();
        let next = {
            let r = self.room.borrow();
            rules_diff(&r.state().next.rules, &self.draft, gates)
        };
        let stage = if self.stage_offered() {
            let ahead = self.room.borrow().rules_ahead();
            ahead.map_or_else(Vec::new, |a| {
                rules_diff(
                    &a,
                    &self.stage_draft,
                    RuleGates {
                        stages: false,
                        cpus: None,
                        ..gates
                    },
                )
            })
        } else {
            Vec::new()
        };
        (next, stage)
    }

    /// How many changes wait to be applied.
    pub fn pending(&self) -> usize {
        let (next, stage) = self.pending_ids();
        next.len() + stage.len()
    }

    /// Settings' rows were made (`OptionsModel::data_at`), for the screen
    /// or not.
    pub fn made(&self) {
        self.built.set(self.built.get() + 1);
    }

    /// The rows the screen shows may not be those last made for it (rows
    /// made earlier still to be taken): the next change makes them again.
    pub fn forget_shown(&mut self) {
        self.shown = None;
    }

    /// The room changed (its version moved), and with it This room's rows
    /// or the count of changes waiting: whether to make Settings' rows
    /// again, then made once ([`RoomPart::moved`]). Rows the same as last
    /// made for the screen, nothing made since, are not made again.
    pub fn refresh(&mut self) -> bool {
        if !self.moved() {
            return false;
        }
        let (rows, pending) = (self.rows(), self.pending());
        let built = self.built.get();
        if self
            .shown
            .as_ref()
            .is_some_and(|(r, p, at)| *at == built && *r == rows && *p == pending)
        {
            return false;
        }
        // The rows made for the screen next count one more.
        self.shown = Some((rows, pending, built + 1));
        true
    }

    /// The room changed (its version moved): the rows made again. With no
    /// change of the player's waiting, the rules are the room's again;
    /// with some, they are kept (as the pop-up kept them), and only where
    /// they would land is read again. Whether the rows may have changed.
    fn moved(&mut self) -> bool {
        let (version, changed_since, refused) = {
            let r = self.room.borrow();
            (
                r.version(),
                r.rules_changed_since(self.base),
                r.refusal().is_some(),
            )
        };
        // Applied: the rows the room's once it has said them, which may
        // be in the very change that sent them; refused with no change of
        // the rules (a role lost, a stage picked meanwhile), the edits
        // held again under the bar, where they land read again.
        if self.awaiting {
            if changed_since {
                // Refused as stale because a match started meanwhile, and
                // for nothing else: the changes held and moved, the room's
                // refusal never said (round RHC).
                let stale = matches!(
                    self.room.borrow().refusal(),
                    Some(Refusal::Room(ddi_room::Rejection::Stale { .. }))
                );
                self.awaiting = false;
                if stale && self.follow_start() {
                    self.room.borrow_mut().clear_refusal();
                    self.seen = self.room.borrow().version();
                    self.problem = None;
                    self.drop_if_none();
                    return true;
                }
                self.reload();
                return true;
            }
            if refused {
                self.awaiting = false;
                self.seen = version;
                self.from = self.room.borrow().rules_land_on();
                return true;
            }
            if version == self.seen {
                return false;
            }
            self.seen = version;
            return true;
        }
        if version == self.seen {
            return false;
        }
        self.seen = version;
        if !self.edited {
            self.reload();
            return true;
        }
        // A match started (a pick, a draw's pick): the changes moved where
        // they land now (round RHC).
        if self.follow_start() {
            self.drop_if_none();
            return true;
        }
        // Where a change would land moved (a pick, a start): read again;
        // the stage's rules the room's where none of them was changed.
        let now = self.landing_now();
        if now != self.from {
            let held = self.stage_changes(self.from);
            let (next, stage) = self.pending_ids();
            // A match started with a stage's own rule changed for the
            // next match, and the rules changed meanwhile too: the cards
            // stay on the next match, where that change applies (shown
            // and counted alike), until the player chooses a stage.
            if self.from.is_none() && now.is_some() && next.iter().any(|id| PER_STAGE.contains(id)) {
                self.to_stage = false;
            }
            match (self.from, now) {
                // The stage they were to land on began (round RHC): they
                // land from a later one, said with where they were for.
                (Some((_, was)), Some((_, n))) if !held.is_empty() && n > was => {
                    if self.moved.is_none() {
                        self.moved = Some(Moved::Later { was });
                    }
                }
                // No stage left for them: the next match's, said so.
                (Some(_), None) if !held.is_empty() => {
                    let stage = self.stage_draft.clone();
                    for id in &held {
                        self.draft.set_rule(id, stage.rule_index(id));
                    }
                    self.to_stage = false;
                    self.moved = Some(Moved::NoStage);
                }
                _ => {}
            }
            let ahead = self.room.borrow().rules_ahead();
            if let Some(ahead) = ahead
                && stage.is_empty()
                && held.is_empty()
            {
                self.stage_draft = ahead.normalized();
            }
            self.from = now;
        }
        self.drop_if_none();
        true
    }

    /// The running match's stage the player is on, from 1, and its
    /// stages (0: open-ended).
    fn stage_now(&self) -> (usize, u16) {
        let r = self.room.borrow();
        let stages = r
            .locked_rules()
            .map_or(1, |l| if l.open_ended { 0 } else { l.stages });
        let n = match r.state().phase {
            Phase::Preparing { stage, .. }
            | Phase::Countdown { stage, .. }
            | Phase::Stage { stage }
            | Phase::SongCompletion { stage }
            | Phase::Intermission { next: stage } => room_screen::number_of(&r, stage),
            _ => 1,
        };
        (n, stages)
    }

    /// Apply and restart is offered (during a match, to who may both
    /// save the rules and stop it).
    fn restart_offered(&self) -> bool {
        self.running() && self.room.borrow().may_restart()
    }

    /// The bar's buttons: (Apply and restart,) Discard, Apply.
    fn bar_buttons(&self) -> Vec<(&'static str, UiText)> {
        let mut b = Vec::new();
        if self.restart_offered() {
            b.push(("Restart", m::rules_apply_restart()));
        }
        b.push(("Discard", om::room_discard()));
        b.push(("Apply", m::rules_apply()));
        b
    }

    /// Where the changes waiting went since they were made, said under the
    /// bar until they are applied or discarded (round RHC): `next` and
    /// `stage` the changes waiting of each place, `from` the stage they
    /// land on now (its number).
    fn moved_line(&self, next: &[&str], stage: &[&str], from: u16) -> Option<UiText> {
        let on_stage = self.to_stage() && next.is_empty() && !stage.is_empty();
        // Said of one change or several, as the bar counts them (round R4).
        let count = next.len() + stage.len();
        Some(match self.moved? {
            Moved::Started if on_stage => om::room_moved_started_stage(count, from),
            Moved::Started if next.is_empty() => return None,
            Moved::Started if self.restart_offered() => om::room_moved_started_restart(count),
            Moved::Started => om::room_moved_started_next(count),
            Moved::Later { was } if on_stage && from > was => om::room_moved_later(count, was, from),
            Moved::NoStage if !next.is_empty() => om::room_moved_no_stage(count),
            _ => return None,
        })
    }

    /// A group's draw counting down for the stage the changes waiting
    /// would land on (round RHC): that they land on it where applied now.
    /// Nothing where they are the next match's during a match: the draw's
    /// stage plays under this match's rules. A draw is always for the
    /// stage changes land on (`ddi_room`'s `rules_land_on`: a draw is for
    /// the stage to pick, which has not begun, and goes when that stage
    /// moves on; pinned by `ddi_room`'s test
    /// `a_draw_is_always_for_the_stage_rules_land_on`), so nothing says a
    /// later stage (round DW took that line out); `from` past the draw's
    /// stage says nothing.
    fn draw_line(&self, count: usize, stage: &[&str], from: u16) -> Option<UiText> {
        let r = self.room.borrow();
        let (draw, _) = r.draw_countdown()?;
        if !self.running() {
            // The draw's pick starts the match the changes are for.
            return Some(om::room_draw_on(count, 1));
        }
        if !self.to_stage() || stage.is_empty() {
            return None;
        }
        let drawn = u16::try_from(room_screen::number_of(&r, draw.stage)).unwrap_or(u16::MAX);
        (from <= drawn).then(|| om::room_draw_on(count, drawn))
    }

    /// Applying now would clear readiness (in the lobby, someone readied
    /// or loading for the first stage).
    fn readiness_cleared(&self) -> bool {
        let r = self.room.borrow();
        let s = r.state();
        s.phase == Phase::Lobby
            && s.playlist.iter().any(|st| {
                st.prep
                    .values()
                    .any(|p| p.ready || p.loading != ddi_room::Loading::NotStarted)
            })
    }

    /// The rows of This room, in the tree's order (the tree places them
    /// by id: `super::options_tree`).
    pub fn rows(&self) -> Vec<OptionDef> {
        let mut out = Vec::new();
        let r = self.room.borrow();
        let editable = r.may(Capability::EditNextRules);
        let to_stage = self.to_stage();
        let stage_offered = self.stage_offered();
        let next_base = r.state().next.rules.clone();
        drop(r);
        let base = self.base_rules();
        let edited = self.edited_rules().clone();
        let draft = self.draft.clone();
        let (pending_next, pending_stage) = self.pending_ids();
        let r = self.room.borrow();
        // A card's note where the player may not change it.
        let lock_note = |id: &str| -> String {
            if !editable {
                om::room_hosts_only().into()
            } else if to_stage && !PER_STAGE.contains(&id) {
                m::rules_stage_only_note_points().into()
            } else {
                String::new()
            }
        };
        let list = r.song_list_rules();
        // Rule `key` as `now` has it, `was` as the room has it.
        let rule_of = |key: &str, now: &MatchRules, was: &MatchRules| -> OptionDef {
            let mut o = rule_row(PREFIX, key, now.rule_index(key), list);
            o.default = Some(was.rule_index(key));
            o.locked = !self.row_editable(key);
            if o.locked {
                o.note = lock_note(key);
            }
            o
        };
        // A rule a stage may change: as edited, against its base.
        let rule = |key: &str| rule_of(key, &edited, &base);
        // During a match, where changes apply: from the stage named, or
        // the next match (the only place where none is left or the player
        // may not change them); what the match is on and plays under said
        // with it, as the pop-up said it at its top.
        let from_n = self.from.map_or(0, |(_, n)| n);
        if self.running() {
            let (n, stages) = self.stage_now();
            let now = if stage_offered { r.rules_now() } else { None };
            let locked = r.locked_rules().cloned();
            let mut about: Vec<String> = Vec::new();
            if let Some(l) = now.as_ref().or(locked.as_ref()) {
                about.push(
                    if stage_offered {
                        m::rules_running_stage(n, stages)
                    } else {
                        m::rules_running(n, stages)
                    }
                    .into(),
                );
                about.push(
                    m::rules_locked_line(
                        if l.open_ended { 0 } else { l.stages },
                        cpu_roster::roster_of(l, r.humans()).len(),
                        room_screen::match_rules_words(&r, l),
                    )
                    .into(),
                );
            }
            if stage_offered {
                about.push(m::rules_stage_only_note_points().into());
            } else {
                about.push(m::rules_locked_note().into());
            }
            let values = if stage_offered {
                vec![m::rules_destination_stage(from_n), m::rules_destination_next()]
            } else {
                vec![m::rules_destination_next()]
            };
            let mut o = choice(
                &format!("{PREFIX}dest"),
                m::rules_destination(),
                values,
                usize::from(stage_offered && !to_stage),
                // Each on a line of its own: the statement's last ends in
                // the rules, no full stop.
                about.join("\n"),
            );
            o.locked = !editable || !stage_offered;
            out.push(o);
        }
        // Stages: Open, then a count, up to the room's most.
        let max = r.state().policy.max_stages.max(1);
        let mut o = stages_row(&format!("{PREFIX}stages"), max, draft.open_ended, draft.stages);
        o.default = Some(stages_index(max, next_base.open_ended, next_base.stages));
        o.locked = !self.row_editable("stages");
        if o.locked {
            o.note = lock_note("stages");
        }
        out.push(o);
        // Timing difficulty, Stray presses: DDI's, everyone's.
        out.push(rule("difficulty"));
        out.push(rule("boos"));
        // Attacks, where the room plays them; said unavailable where not.
        if r.attacks_offered() {
            out.push(rule("attacks"));
            if edited.attacks() {
                out.push(rule("shocks"));
                out.push(rule("at_once"));
            }
        } else {
            out.push(fixed(
                &format!("{PREFIX}attacks"),
                m::rules_attacks(),
                m::rules_attacks_online(),
                m::rules_battle_note(),
            ));
        }
        // Charts, where the room plays adaptive charts.
        if r.adaptive_offered() {
            let mut o = rule("charts");
            if edited.charts == Charts::Adaptive && r.picked_ladder() == Some(false) {
                o.description.push(' ');
                o.description.push_str(&String::from(m::rules_charts_no_ladder()));
            }
            out.push(o);
        } else {
            out.push(fixed(
                &format!("{PREFIX}charts"),
                m::rules_charts(),
                m::rules_charts_online(),
                room_screen::charts_about(Charts::AsPicked),
            ));
        }
        out.push(rule("easiest"));
        // Points: what it favors, that totals shift from a later stage,
        // and that it changes nothing at eight or fewer.
        let roster = cpu_roster::roster_of(&draft, r.humans());
        let mut o = rule("points");
        let mut points: Vec<String> = vec![std::mem::take(&mut o.description)];
        if to_stage
            && let Some(before) = r.rules_before_landing().map(|b| b.points)
            && before != edited.points
        {
            points.push(
                m::rules_points_shift(
                    from_n,
                    before.id(),
                    if self.restart_offered() { "yes" } else { "no" },
                )
                .into(),
            );
        }
        if r.humans() + roster.len() <= 8 {
            points.push(m::rules_points_bias_note().into());
        }
        o.description = points.join("\n");
        out.push(o);
        // Song choice and, under Group, Repeats: a room with a song list.
        if r.has_song_list() {
            out.push(rule("choice"));
            if edited.choice == SongChoice::Group {
                out.push(rule("repeats"));
            }
        }
        // Joining during a match: the next match's.
        out.push(rule_of("mid_match", &draft, &next_base));
        // The CPUs (practice's, an online room's that plays live): their
        // roster opened from the card.
        if r.cpus_offered() {
            let mut o = actions(
                CPUS,
                m::rules_cpus(),
                vec![om::room_cpus_change()],
                om::room_cpus_count(roster.len()),
                if roster.is_empty() {
                    String::from(om::room_cpus_description())
                } else {
                    format!("{}\n{}", om::room_cpus_description(), m::rules_level_note())
                },
            );
            o.locked = !self.row_editable("cpus");
            out.push(o);
        }
        // The bar: how many changes wait and where, Discard and Apply;
        // the room's answer where it refused, or why these rules cannot be
        // used.
        let count = pending_next.len() + pending_stage.len();
        let problem = self.problem.clone().or_else(|| {
            (count > 0)
                .then(|| r.check_rules(&draft).err())
                .flatten()
                .map(|p| room_screen::rules_problem(&p).into())
        });
        if count > 0 || problem.is_some() {
            let label: String = match &problem {
                Some(p) => p.clone(),
                None if to_stage && pending_next.is_empty() => {
                    om::room_pending_from(count, from_n).into()
                }
                None => om::room_pending_next(count).into(),
            };
            let mut about: Vec<String> = Vec::new();
            if editable && !self.running() {
                if r.locked_rules().is_some() {
                    about.push(m::rules_locked_note().into());
                } else if self.readiness_cleared() {
                    about.push(m::rules_clears_note().into());
                }
            }
            let buttons: Vec<UiText> = if count > 0 {
                self.bar_buttons().into_iter().map(|(_, t)| t).collect()
            } else {
                Vec::new()
            };
            // What Apply and Discard do (never the bar's own line again),
            // then what applying does now, where it would.
            if count > 0 {
                about.insert(0, om::room_apply_description().into());
            }
            // Where the changes landed since the room moved on, and a
            // draw counting down for the stage they would land on: one
            // quiet line under the bar's own, and in its sentence first.
            let lines: Vec<String> = if count > 0 && problem.is_none() {
                [
                    self.draw_line(count, &pending_stage, from_n),
                    self.moved_line(&pending_next, &pending_stage, from_n),
                ]
                .into_iter()
                .flatten()
                .map(String::from)
                .collect()
            } else {
                Vec::new()
            };
            let note = lines.first().cloned().unwrap_or_default();
            for (k, l) in lines.into_iter().enumerate() {
                about.insert(k, l);
            }
            let description = about.join("\n");
            let mut o = actions(APPLY, label, buttons, note, description);
            o.index = o.values().len().saturating_sub(1);
            out.push(o);
        }
        // Room settings: an online room's, each at once.
        if r.is_online() {
            let owner = r.manages_hosts();
            let owner_note = |o: &mut OptionDef| {
                o.locked = !owner;
                if !owner {
                    o.note = om::room_owner_only().into();
                }
            };
            let now = SettingsNow::of_room(&r);
            let setting = |key: &str| rule_row(PREFIX, key, now.rule_index(key), now.list);
            let mut o = setting("host_leaves");
            owner_note(&mut o);
            out.push(o);
            if r.has_song_list() {
                let mut o = setting("who_adds");
                owner_note(&mut o);
                out.push(o);
                let mut o = list_size_row(&format!("{PREFIX}list_size"), now.list.size);
                owner_note(&mut o);
                out.push(o);
                let mut o = setting("when_full");
                owner_note(&mut o);
                out.push(o);
            }
            // Twitch: the owner's, or the one who set it may turn it off;
            // who set it said in its place.
            let may = r.may_set_twitch();
            let whose: Option<String> = r
                .twitch()
                .map(|t| m::host_twitch_whose(UiText::data(&t.login)).into());
            let mut o = setting("twitch_bans");
            if let Some(whose) = &whose {
                o.description.clone_from(whose);
            }
            o.locked = !may;
            if !may {
                o.note = om::room_owner_only().into();
            }
            out.push(o);
            let mut o = setting("twitch_chat");
            if let Some(whose) = &whose {
                o.description = format!("{whose}\n{}", o.description);
            }
            o.locked = !may;
            if !may {
                o.note = om::room_owner_only().into();
            }
            out.push(o);
            // The audience, where the room has one: how many watch, and
            // its Close or Open.
            if r.has_audience() {
                let open = r.audience().is_none_or(|(_, o)| o);
                let mut o = actions(
                    &format!("{PREFIX}audience"),
                    m::host_audience(),
                    vec![if open {
                        m::audience_close()
                    } else {
                        m::audience_open()
                    }],
                    room_screen::audience_words(&r).map(String::from).unwrap_or_default(),
                    om::room_audience_description(),
                );
                o.locked = !r.may_close_audience();
                out.push(o);
            }
        }
        // You: Play or watch, the attack policy.
        let mut o = choice(
            &format!("{PREFIX}intent"),
            om::room_intent(),
            vec![m::intent_play(), m::intent_watch()],
            usize::from(r.watching()),
            om::room_intent_description(),
        );
        o.locked = !r.may_choose_intent();
        out.push(o);
        if r.attacks_offered() {
            let t = r.my_targeting();
            let index = Targeting::ALL.iter().position(|x| *x == t).unwrap_or(0);
            out.push(rule_row(PREFIX, "policy", index, list));
        }
        // When you host: Keep as my defaults.
        out.push(actions(
            KEEP,
            om::room_keep(),
            vec![om::room_keep_button()],
            String::new(),
            om::room_keep_description(),
        ));
        out
    }

    /// Row `id` changed to value `i`. Whether it was one of This room's.
    pub fn change(&mut self, id: &str, i: usize) -> bool {
        let Some(key) = id.strip_prefix(PREFIX) else {
            return false;
        };
        // At once: the room's settings and the player's own part.
        let done = {
            let mut r = self.room.borrow_mut();
            match key {
                // The sizes the row shows (a size off the room's own
                // among them, in its place), as When you host's.
                "list_size" => {
                    let mut list = r.song_list_rules();
                    list.size = list_sizes(list.size).get(i).copied().unwrap_or(list.size);
                    Some(r.set_song_list(list))
                }
                "host_leaves" | "who_adds" | "when_full" | "twitch_bans" | "twitch_chat" => {
                    let mut now = SettingsNow::of_room(&r);
                    now.set_rule(key, i);
                    Some(match key {
                        "host_leaves" => r.set_host_leaves(now.host_leaves).map(|_| ()),
                        "who_adds" => r.set_who_adds(now.who_adds),
                        "when_full" => r.set_song_list(now.list),
                        _ => {
                            r.choose_twitch(now.mirror, now.chat);
                            Ok(())
                        }
                    })
                }
                "intent" => {
                    let want = if i == 1 {
                        ddi_room::Intent::Watch
                    } else {
                        ddi_room::Intent::Play
                    };
                    Some(r.set_intent(want))
                }
                "policy" => {
                    let t = Targeting::ALL.get(i).copied().unwrap_or_default();
                    Some(r.set_targeting(t))
                }
                _ => None,
            }
        };
        // A refusal stays in the room for the shell to say.
        if done.is_some() {
            return true;
        }
        // The match rules: held until Apply.
        if key == "dest" {
            if self.stage_offered() && self.editable() {
                self.to_stage = i == 0;
            }
            return true;
        }
        if !self.row_editable(key) {
            return true;
        }
        let max = self.room.borrow().state().policy.max_stages.max(1);
        // Stages and Joining during a match: the next match's; the rest
        // a stage's own where the edits go to a later stage.
        let set = match key {
            "stages" => {
                set_stages(&mut self.draft.open_ended, &mut self.draft.stages, i, max);
                true
            }
            "mid_match" => self.draft.set_rule(key, i),
            _ => self.edited_mut().set_rule(key, i),
        };
        if !set {
            return true;
        }
        self.edited = true;
        self.problem = None;
        true
    }

    /// Button `button` of row `id` pressed.
    pub fn action(&mut self, id: &str, button: usize) -> RoomAct {
        match id {
            APPLY => {
                let buttons = self.bar_buttons();
                match buttons.get(button).map(|(n, _)| *n) {
                    Some("Discard") => {
                        self.discard();
                        RoomAct::Done
                    }
                    Some("Apply") => {
                        self.apply();
                        RoomAct::Done
                    }
                    Some("Restart") => {
                        // Checked first: the question only for rules the
                        // room may take.
                        let rules = self.restart_rules();
                        match self.room.borrow().check_rules(&rules) {
                            Ok(()) => RoomAct::Restart,
                            Err(p) => {
                                self.problem = Some(room_screen::rules_problem(&p).into());
                                RoomAct::Done
                            }
                        }
                    }
                    _ => RoomAct::Nothing,
                }
            }
            CPUS if self.row_editable("cpus") => RoomAct::Roster { host: false },
            _ if id == format!("{PREFIX}audience") => {
                let open = self.room.borrow().audience().is_none_or(|(_, o)| o);
                self.room.borrow_mut().set_audience_open(!open);
                RoomAct::Done
            }
            _ => RoomAct::Nothing,
        }
    }

    /// The roster as This room holds it (the next match's draft), and
    /// the room for its limits.
    pub fn roster_draft(&self) -> MatchRules {
        self.draft.clone()
    }

    /// The roster dialog closed on `rules` (the next match's draft with
    /// its CPUs as left).
    pub fn set_roster_draft(&mut self, rules: MatchRules) {
        if rules != self.draft {
            self.draft = rules;
            self.edited = true;
            self.problem = None;
        }
    }

    /// The rules a restart starts the next match under: the next match's
    /// draft, with a stage's own rules as shown where the edits went to a
    /// later stage.
    fn restart_rules(&self) -> MatchRules {
        let draft = self.draft.clone();
        if self.to_stage() {
            let stage = &self.stage_draft;
            let mut rules = draft.with_play(&stage.play_rules());
            rules.points = stage.points;
            rules
        } else {
            draft
        }
    }

    /// A match started since the drafts were copied (the room's start
    /// saves the next match's rules anew: an edit begun before is stale).
    fn match_started_since_base(&self) -> bool {
        let r = self.room.borrow();
        r.state().current.as_ref().is_some_and(|m| Some(m.id) != self.match_at_base)
    }

    /// The rules were saved by someone else since the drafts were copied:
    /// the room's rules shown again, and said so (as the pop-up said it).
    /// A match started meanwhile, and nothing else: the changes followed
    /// it ([`RoomPart::follow_start`]), nothing refused, and nothing
    /// applied before the player has seen where they land now.
    fn changed_meanwhile(&mut self) -> bool {
        if !self.room.borrow().rules_changed_since(self.base) {
            return false;
        }
        if self.follow_start() {
            self.drop_if_none();
            return true;
        }
        let base = self.base;
        let why = Refusal::Room(ddi_room::Rejection::Stale {
            base,
            changed_at: base,
        });
        self.reload();
        self.refused(&why);
        true
    }

    /// The room refused what was asked: said in the bar.
    fn refused(&mut self, why: &Refusal) {
        self.room.borrow_mut().clear_refusal();
        if matches!(why, Refusal::Room(ddi_room::Rejection::Stale { .. })) {
            self.reload();
        }
        self.problem = Some(room_screen::refusal_text(why).into());
    }

    /// Apply: the next match's rules where they changed and, where the
    /// edits may go to a later stage, the stage's where they differ from
    /// that stage's: each where it was made, as the room takes them.
    pub fn apply(&mut self) {
        if !self.editable() {
            return;
        }
        if self.changed_meanwhile() {
            return;
        }
        let base = Some(self.base);
        let (next, _) = self.pending_ids();
        let mut saved = if next.is_empty() {
            Ok(())
        } else {
            let draft = self.draft.clone();
            self.room.borrow_mut().save_rules_at(base, draft)
        };
        if saved.is_ok() && self.stage_offered() {
            let stage = self.stage_draft.clone();
            let ahead = self.room.borrow().rules_ahead();
            let differs = ahead.is_some_and(|a| {
                a.play_rules() != stage.play_rules() || a.points != stage.points
            });
            if differs && let Some((from, _)) = self.from {
                saved = self.room.borrow_mut().change_stage_rules_at(base, from, &stage);
                if saved.is_err() {
                    self.from = self.room.borrow().rules_land_on();
                }
            }
        }
        self.settled(saved);
    }

    /// Apply and restart, its question answered: the rules saved and the
    /// match stopped as one change (a match that ended meanwhile: saved
    /// for the next one, as Apply).
    pub fn restart(&mut self) {
        if !self.editable() || self.changed_meanwhile() {
            return;
        }
        let base = Some(self.base);
        let rules = self.restart_rules();
        let may = self.room.borrow().may_restart();
        let done = if may {
            self.room.borrow_mut().restart_match_at(base, rules)
        } else {
            self.room.borrow_mut().save_rules_at(base, rules)
        };
        self.settled(done);
    }

    /// What the room said of an Apply: taken (its rules shown as soon as
    /// it has them), or refused (said in the bar).
    fn settled(&mut self, done: Result<(), Refusal>) {
        match done {
            Ok(()) => {
                self.problem = None;
                if self.room.borrow().is_online() {
                    // The room says them with its next change.
                    self.awaiting = true;
                    self.seen = self.room.borrow().version();
                } else {
                    self.reload();
                }
            }
            Err(why) => self.refused(&why),
        }
    }
}

/// Each value's sentence of a room's rule or setting, or When you host's,
/// by its key (`rule.charts`), in its values' order: the words its row
/// says under it for that value (the Rules pop-up's lines), for the
/// Explained chooser (round ST5, `super::options_explained`); `None` for a
/// key without them.
pub fn explains(model: &super::options_model::OptionsModel, key: &str) -> Option<Vec<String>> {
    let rule = rule_said_each(key)?;
    let Said::Each(sentence) = rule.said else {
        return None;
    };
    let list = list_rules(model);
    Some((0..(rule.names)().len()).map(|i| sentence(i, list)).collect())
}

/// The list's rules Who can add songs is about: the room's, else When
/// you host's.
pub fn list_rules(model: &super::options_model::OptionsModel) -> ddi_room::ListRules {
    match &model.room {
        Some(part) => part.room.borrow().song_list_rules(),
        None => model.settings.host_defaults().list,
    }
}

/// The index rule `key` (`charts`) has now where row `id` shows it: When
/// you host's, else the room's as edited (round PX-H: a rule's pictures
/// read the rules beside it, as When life runs out reads Charts).
pub fn rule_now(model: &super::options_model::OptionsModel, id: &str, key: &str) -> usize {
    match &model.room {
        Some(part) if !id.starts_with(HOST_PREFIX) => part.edited_rules().rule_index(key),
        _ => model.settings.host_defaults().rule_index(key),
    }
}

/// Whether rule `key` (`rule.charts`) says a sentence of its own for each
/// value ([`explains`]): its row's description is then that value's
/// sentence, and what follows it.
pub fn says_each(key: &str) -> bool {
    rule_said_each(key).is_some()
}

fn rule_said_each(key: &str) -> Option<&'static Rule> {
    let rule = rule_def(key.strip_prefix("rule.")?)?;
    matches!(rule.said, Said::Each(_)).then_some(rule)
}

/// What a rule's row says under it.
#[derive(Clone, Copy)]
enum Said {
    /// One sentence, whatever the value.
    One(fn() -> UiText),
    /// A sentence for each value (an Explained chooser's tiles say them
    /// all), from the song list's rules where it needs them.
    Each(fn(usize, ddi_room::ListRules) -> String),
}

/// A room's rule or setting, as This room and When you host show it: its
/// key (its rows' ids are `room.` and `host.` and the key), its label, its
/// values' names and what it says. Stages and the song list's size, a
/// number each, are rows of their own ([`stages_row`], [`list_size_row`]).
struct Rule {
    key: &'static str,
    label: fn() -> UiText,
    names: fn() -> Vec<UiText>,
    said: Said,
}

/// Every rule and setting [`Rule`] describes: the match rules, the room's
/// settings, and the player's attack policy (This room's alone).
const RULES: &[Rule] = &[
    Rule {
        key: "difficulty",
        label: m::rules_difficulty,
        names: || MatchDifficulty::ALL.iter().map(|d| room_screen::difficulty_name(*d)).collect(),
        said: Said::One(m::rules_ruleset_note),
    },
    Rule {
        key: "boos",
        label: m::rules_boos,
        names: || super::options_model::on_off().to_vec(),
        said: Said::One(om::room_boos_description),
    },
    Rule {
        key: "attacks",
        label: m::rules_attacks,
        names: || super::options_model::on_off().to_vec(),
        said: Said::One(m::rules_battle_note),
    },
    Rule {
        key: "shocks",
        label: m::rules_shocks,
        names: || {
            ShocksPerAttack::ALL
                .iter()
                .map(|s| m::rules_shocks_count(s.count() as usize))
                .collect()
        },
        said: Said::One(m::rules_shocks_about),
    },
    Rule {
        key: "at_once",
        label: m::rules_at_once,
        names: || AttacksAtOnce::ALL.iter().map(|a| room_screen::at_once_name(*a)).collect(),
        said: Said::One(m::rules_at_once_about),
    },
    Rule {
        key: "charts",
        label: m::rules_charts,
        names: || Charts::ALL.iter().map(|c| room_screen::charts_name(*c)).collect(),
        said: Said::Each(|i, _| room_screen::charts_about(at(&Charts::ALL, i)).into()),
    },
    Rule {
        key: "easiest",
        label: m::rules_life_out,
        names: || vec![m::rules_life_out_play_on(), m::rules_life_out_out()],
        said: Said::Each(|i, _| {
            match at(&AtEasiest::ALL, i) {
                AtEasiest::PlayOn => m::rules_life_out_about_play_on(),
                AtEasiest::Out => m::rules_life_out_about_out(),
            }
            .into()
        }),
    },
    Rule {
        key: "points",
        label: m::rules_points,
        names: || PointsBias::ALL.iter().map(|p| room_screen::points_name(*p)).collect(),
        said: Said::Each(|i, _| room_screen::points_about(at(&PointsBias::ALL, i)).into()),
    },
    Rule {
        key: "choice",
        label: m::rules_choice,
        names: || vec![m::rules_choice_host(), m::rules_choice_group()],
        said: Said::Each(|i, _| {
            match at(&SongChoice::ALL, i) {
                SongChoice::Host => m::rules_choice_host_about(),
                SongChoice::Group => m::rules_choice_group_about(),
            }
            .into()
        }),
    },
    Rule {
        key: "repeats",
        label: m::rules_repeats,
        names: || Repeats::ALL.iter().map(|x| repeats_name(*x)).collect(),
        said: Said::Each(|i, _| {
            m::rules_repeats_about(room_screen::repeats_id(at(&Repeats::ALL, i))).into()
        }),
    },
    Rule {
        key: "mid_match",
        label: m::rules_mid_match,
        names: || super::options_model::on_off().to_vec(),
        said: Said::One(m::rules_mid_match_about),
    },
    Rule {
        key: "host_leaves",
        label: m::host_leaves,
        names: || vec![m::host_leaves_pass(), m::host_leaves_close()],
        said: Said::Each(|i, _| host_leaves_about(host_leaves_at(i))),
    },
    Rule {
        key: "who_adds",
        label: m::host_who_adds,
        names: || vec![m::host_who_adds_hosts(), m::host_who_adds_everyone()],
        said: Said::Each(|i, list| list_note(who_adds_at(i), list)),
    },
    Rule {
        key: "when_full",
        label: m::host_when_full,
        names: || vec![m::host_when_full_remove(), m::host_when_full_refuse()],
        said: Said::One(om::room_when_full_description),
    },
    Rule {
        key: "twitch_bans",
        label: m::host_twitch_bans,
        names: mirror_names,
        said: Said::One(om::room_twitch_bans_description),
    },
    Rule {
        key: "twitch_chat",
        label: m::host_twitch_chat,
        names: chat_names,
        said: Said::One(m::host_twitch_chat_about),
    },
    Rule {
        key: "policy",
        label: m::targeting,
        names: || Targeting::ALL.iter().map(|t| room_screen::policy_word(*t)).collect(),
        said: Said::Each(|i, _| room_screen::policy_about(at(&Targeting::ALL, i)).into()),
    },
];

fn rule_def(key: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.key == key)
}

/// Rule `key`'s row, its id `prefix` and the key, at value `index`
/// (`list`: the song list's rules, for what Who can add songs says).
fn rule_row(prefix: &str, key: &str, index: usize, list: ddi_room::ListRules) -> OptionDef {
    let rule = rule_def(key).unwrap_or_else(|| panic!("no rule {key}"));
    let description: String = match rule.said {
        Said::One(said) => said().into(),
        Said::Each(said) => said(index, list),
    };
    choice(&format!("{prefix}{key}"), (rule.label)(), (rule.names)(), index, description)
}

/// The values of the rules and settings [`RULES`] describes, read and set
/// by their key: the room's match rules ([`MatchRules`]), When you host's
/// ([`HostDefaults`]) and the room's settings ([`SettingsNow`]). Setting a
/// key it does not hold changes nothing and says so.
trait RuleValues {
    fn rule_index(&self, key: &str) -> usize;
    fn set_rule(&mut self, key: &str, i: usize) -> bool;
}

impl RuleValues for MatchRules {
    fn rule_index(&self, key: &str) -> usize {
        match key {
            "difficulty" => self.difficulty.index(),
            "boos" => usize::from(self.boos),
            "attacks" => usize::from(self.attacks()),
            "shocks" => self.shocks.index(),
            "at_once" => self.at_once.index(),
            "charts" => self.charts.index(),
            "easiest" => self.life_out().index(),
            "points" => self.points.index(),
            "choice" => self.choice.index(),
            "repeats" => self.repeats.index(),
            "mid_match" => usize::from(self.mid_match_entry),
            _ => 0,
        }
    }

    fn set_rule(&mut self, key: &str, i: usize) -> bool {
        match key {
            "difficulty" => self.difficulty = at(&MatchDifficulty::ALL, i),
            "boos" => self.boos = i == 1,
            "attacks" => self.set_attacks(i == 1),
            "shocks" => self.shocks = at(&ShocksPerAttack::ALL, i),
            "at_once" => self.at_once = at(&AttacksAtOnce::ALL, i),
            "charts" => self.charts = at(&Charts::ALL, i),
            "easiest" => self.set_life_out(at(&AtEasiest::ALL, i)),
            "points" => self.points = at(&PointsBias::ALL, i),
            "choice" => self.choice = at(&SongChoice::ALL, i),
            "repeats" => self.repeats = at(&Repeats::ALL, i),
            "mid_match" => self.mid_match_entry = i == 1,
            _ => return false,
        }
        true
    }
}

impl RuleValues for HostDefaults {
    fn rule_index(&self, key: &str) -> usize {
        match key {
            "difficulty" => self.difficulty.index(),
            "boos" => usize::from(self.boos),
            "attacks" => usize::from(self.attacks),
            "shocks" => self.shocks.index(),
            "at_once" => self.at_once.index(),
            "charts" => self.charts.index(),
            "easiest" => self.life_out.index(),
            "points" => self.points.index(),
            "choice" => self.choice.index(),
            "repeats" => self.repeats.index(),
            "mid_match" => usize::from(self.mid_match),
            _ => SettingsNow::of_hosting(self).rule_index(key),
        }
    }

    fn set_rule(&mut self, key: &str, i: usize) -> bool {
        match key {
            "difficulty" => self.difficulty = at(&MatchDifficulty::ALL, i),
            "boos" => self.boos = i == 1,
            "attacks" => self.attacks = i == 1,
            "shocks" => self.shocks = at(&ShocksPerAttack::ALL, i),
            "at_once" => self.at_once = at(&AttacksAtOnce::ALL, i),
            "charts" => self.charts = at(&Charts::ALL, i),
            "easiest" => self.life_out = at(&AtEasiest::ALL, i),
            "points" => self.points = at(&PointsBias::ALL, i),
            "choice" => self.choice = at(&SongChoice::ALL, i),
            "repeats" => self.repeats = at(&Repeats::ALL, i),
            "mid_match" => self.mid_match = i == 1,
            _ => {
                let mut now = SettingsNow::of_hosting(self);
                if !now.set_rule(key, i) {
                    return false;
                }
                self.host_leaves = now.host_leaves;
                self.who_adds = now.who_adds;
                self.list = now.list;
                if matches!(key, "twitch_bans" | "twitch_chat") {
                    let mut t = self.twitch_or_default();
                    t.mirror = now.mirror;
                    t.chat = now.chat;
                    self.twitch = Some(t);
                }
            }
        }
        true
    }
}

/// A room's settings as their rows read them: an online room's, or When
/// you host's.
struct SettingsNow {
    host_leaves: HostLeaves,
    who_adds: WhoAdds,
    list: ddi_room::ListRules,
    mirror: TwitchMirror,
    chat: TwitchChat,
}

impl SettingsNow {
    fn of_room(r: &crate::state::room::RoomClient) -> SettingsNow {
        let (mirror, chat) = r.twitch_shown();
        SettingsNow {
            host_leaves: r.if_host_leaves(),
            who_adds: r.who_adds(),
            list: r.song_list_rules(),
            mirror,
            chat,
        }
    }

    fn of_hosting(d: &HostDefaults) -> SettingsNow {
        let twitch = d.twitch_or_default();
        SettingsNow {
            host_leaves: d.host_leaves,
            who_adds: d.who_adds,
            list: d.list,
            mirror: twitch.mirror,
            chat: twitch.chat,
        }
    }
}

impl RuleValues for SettingsNow {
    fn rule_index(&self, key: &str) -> usize {
        match key {
            "host_leaves" => usize::from(self.host_leaves == HostLeaves::Close),
            "who_adds" => usize::from(self.who_adds == WhoAdds::Everyone),
            "when_full" => usize::from(self.list.when_full == WhenFull::Refuse),
            "twitch_bans" => mirror_index(self.mirror),
            "twitch_chat" => chat_index(self.chat),
            _ => 0,
        }
    }

    /// The song list's size steps among its sizes with a size off them in
    /// its place (When you host's; This room's steps the sizes alone).
    fn set_rule(&mut self, key: &str, i: usize) -> bool {
        match key {
            "host_leaves" => self.host_leaves = host_leaves_at(i),
            "who_adds" => self.who_adds = who_adds_at(i),
            "list_size" => self.list.size = list_sizes(self.list.size).get(i).copied().unwrap_or(self.list.size),
            "when_full" => {
                self.list.when_full = if i == 1 {
                    WhenFull::Refuse
                } else {
                    WhenFull::RemoveOldest
                };
            }
            "twitch_bans" => self.mirror = TwitchMirror::ALL.get(i).copied().unwrap_or(self.mirror),
            "twitch_chat" => self.chat = TwitchChat::ALL.get(i).copied().unwrap_or(self.chat),
            _ => return false,
        }
        true
    }
}

fn host_leaves_at(i: usize) -> HostLeaves {
    if i == 1 { HostLeaves::Close } else { HostLeaves::PassOn }
}

fn who_adds_at(i: usize) -> WhoAdds {
    if i == 1 { WhoAdds::Everyone } else { WhoAdds::Hosts }
}

/// Stages' row: Open, then a count up to `max` (the room's most, or any
/// room's for When you host).
fn stages_row(id: &str, max: u16, open_ended: bool, stages: u16) -> OptionDef {
    let mut names: Vec<String> = vec![m::rules_stages_open().into()];
    names.extend((1..=max).map(|n| n.to_string()));
    row(
        id,
        m::rules_stages(),
        OptionKind::Stepper(names.into()),
        stages_index(max, open_ended, stages),
        if open_ended {
            String::from(m::rules_stages_open_about(max))
        } else {
            String::from(om::room_stages_description())
        },
    )
}

/// Stages' value: 0 Open, else the count (at most `max`).
fn stages_index(max: u16, open_ended: bool, stages: u16) -> usize {
    if open_ended {
        0
    } else {
        usize::from(stages.min(max))
    }
}

/// Stages set to value `i` of [`stages_row`].
fn set_stages(open_ended: &mut bool, stages: &mut u16, i: usize, max: u16) {
    if i == 0 {
        *open_ended = true;
    } else {
        *open_ended = false;
        *stages = u16::try_from(i).unwrap_or(max).clamp(1, max);
    }
}

/// What the room does when its host leaves, in a sentence.
fn host_leaves_about(p: HostLeaves) -> String {
    match p {
        HostLeaves::PassOn => m::host_leaves_pass_about(),
        HostLeaves::Close => m::host_leaves_close_about(),
    }
    .into()
}

/// Who may add songs, and what that allows, in a sentence.
fn list_note(who: WhoAdds, list: ddi_room::ListRules) -> String {
    match who {
        WhoAdds::Hosts => m::host_list_note_hosts(),
        WhoAdds::Everyone => m::host_list_note(u32::try_from(list.per_person()).unwrap_or(u32::MAX)),
    }
    .into()
}

/// The sizes the song list's row shows: [`LIST_SIZES`], with `size` in
/// its place where it is off them.
fn list_sizes(size: u16) -> Vec<u16> {
    let mut sizes: Vec<u16> = LIST_SIZES.to_vec();
    if !sizes.contains(&size) {
        sizes.push(size);
        sizes.sort_unstable();
    }
    sizes
}

/// The sizes a song list's size row shows, by its values' words (its
/// dial's stops: a size off [`LIST_SIZES`] among them).
pub(super) fn sizes_shown(values: &[String]) -> Vec<u16> {
    values
        .iter()
        .map(|v| {
            (1..=ddi_room::songs::MAX_SONGS)
                .find(|s| String::from(m::host_list_size_value(*s)) == *v)
                .unwrap_or(0)
        })
        .collect()
}

/// The song list's size row: its sizes (a size off them shown among
/// them, in its place).
fn list_size_row(id: &str, size: u16) -> OptionDef {
    let sizes = list_sizes(size);
    let names: Vec<String> = sizes
        .iter()
        .map(|s| m::host_list_size_value(*s).into())
        .collect();
    row(
        id,
        m::host_list_size(),
        OptionKind::Stepper(names.into()),
        sizes.iter().position(|s| *s == size).unwrap_or(0),
        om::room_list_size_description(),
    )
}

fn mirror_names() -> Vec<UiText> {
    vec![
        m::host_twitch_off(),
        m::host_twitch_bans_only(),
        m::host_twitch_bans_blocks(),
    ]
}

fn mirror_index(mirror: TwitchMirror) -> usize {
    TwitchMirror::ALL.iter().position(|x| *x == mirror).unwrap_or(0)
}

fn chat_names() -> Vec<UiText> {
    vec![
        m::host_twitch_off(),
        m::host_twitch_emotes(),
        m::host_twitch_messages(),
    ]
}

fn chat_index(chat: TwitchChat) -> usize {
    TwitchChat::ALL.iter().position(|x| *x == chat).unwrap_or(0)
}

fn repeats_name(r: Repeats) -> UiText {
    match r {
        Repeats::Allowed => m::rules_repeats_allowed(),
        Repeats::NotInARow => m::rules_repeats_not_in_a_row(),
        Repeats::NotInAMatch => m::rules_repeats_not_in_a_match(),
    }
}

/// Battle → When you host's rows: the match rules, then the room
/// settings, from `d` (each marked where it differs from the game's).
pub fn host_rows(d: &HostDefaults) -> Vec<OptionDef> {
    let base = HostDefaults::default();
    let p = HOST_PREFIX;
    // Rule `key` as `d` has it, against the game's.
    let rule = |key: &str| {
        let mut o = rule_row(p, key, d.rule_index(key), d.list);
        o.default = Some(base.rule_index(key));
        o
    };
    let mut out = Vec::new();
    // The most a room takes; an online room's own bound holds it later.
    let max = ddi_room::RoomPolicy::default().max_stages.max(1);
    let mut o = stages_row(&format!("{p}stages"), max, d.open_ended, d.stages);
    o.default = Some(stages_index(max, base.open_ended, base.stages));
    out.push(o);
    out.push(rule("difficulty"));
    out.push(rule("boos"));
    out.push(rule("attacks"));
    if d.attacks {
        out.push(rule("shocks"));
        out.push(rule("at_once"));
    }
    out.push(rule("charts"));
    out.push(rule("easiest"));
    out.push(rule("points"));
    out.push(rule("choice"));
    if d.choice == SongChoice::Group {
        out.push(rule("repeats"));
    }
    out.push(rule("mid_match"));
    let roster = d
        .roster
        .as_ref()
        .and_then(|v| cpu_roster::from_kept(v, 0, usize::MAX))
        .map_or(crate::state::room::STARTING_CPUS, |r| r.len());
    out.push(actions(
        HOST_CPUS,
        m::rules_cpus(),
        vec![om::room_cpus_change()],
        om::room_cpus_count(roster),
        om::host_cpus_about(),
    ));
    // Room settings.
    out.push(rule("host_leaves"));
    out.push(rule("who_adds"));
    let mut size = list_size_row(&format!("{p}list_size"), d.list.size);
    size.default = Some(
        size.values()
            .iter()
            .position(|v| *v == String::from(m::host_list_size_value(base.list.size)))
            .unwrap_or(0),
    );
    out.push(size);
    out.push(rule("when_full"));
    out.push(rule("twitch_bans"));
    out.push(rule("twitch_chat"));
    out
}

/// When you host's row `id` changed to value `i` in `d`. Whether it was
/// one of them.
pub fn host_change(d: &mut HostDefaults, id: &str, i: usize) -> bool {
    let Some(key) = id.strip_prefix(HOST_PREFIX) else {
        return false;
    };
    if key == "stages" {
        let max = ddi_room::RoomPolicy::default().max_stages.max(1);
        set_stages(&mut d.open_ended, &mut d.stages, i, max);
        return true;
    }
    d.set_rule(key, i)
}

/// A section of the rows `rows` (a part the tree takes rows from).
pub fn part(id: &str, rows: Vec<OptionDef>) -> OptionSection {
    OptionSection {
        id: id.into(),
        name: id.into(),
        options: rows,
        ..OptionSection::default()
    }
}

/// A rule or setting the room does not offer here: its value alone,
/// read.
fn fixed(id: &str, label: UiText, value: UiText, description: UiText) -> OptionDef {
    let mut o = choice(id, label, vec![value], 0, description);
    o.locked = true;
    o
}

fn at<T: Copy>(all: &[T], i: usize) -> T {
    all[i.min(all.len() - 1)]
}

/// The roster dialog over Settings is shared by This room and When you
/// host: where its rules come from and go back to.
pub type RosterDone = Rc<dyn Fn(MatchRules, &mut crate::screen::Cx)>;

/// TESTS: the card of row `id` on the Settings section shown (its name,
/// `Option{i}`), as the screen last published its rows.
#[cfg(test)]
pub(crate) fn card_of(env: &super::Env, id: &str) -> String {
    let i = env
        .state
        .borrow()
        .option_rows
        .iter()
        .position(|r| r == id)
        .unwrap_or_else(|| panic!("no card {id}"));
    format!("Option{i}")
}

/// TESTS: row `id`'s place on the Settings section shown.
#[cfg(test)]
pub(crate) fn card_index(env: &super::Env, id: &str) -> usize {
    env.state
        .borrow()
        .option_rows
        .iter()
        .position(|r| r == id)
        .unwrap_or_else(|| panic!("no card {id}: {:?}", env.state.borrow().option_rows))
}

/// TESTS: driving This room's cards by keys, as a person would.
#[cfg(test)]
pub(crate) mod testing {
    use crate::testing::Harness;

    /// The id of the card focused on the section shown.
    pub fn focused(env: &super::super::Env) -> String {
        env.state.borrow().option_id.clone()
    }

    /// Along the cards (Right, then Left) to row `id`'s card, from
    /// anywhere on the cards (Down to them from the header).
    pub fn card(h: &mut Harness, env: &super::super::Env, id: &str) {
        if h.ui.focused() != Some("RowsClip") {
            h.key("ArrowDown", "ArrowDown");
            h.run(0.05);
        }
        for key in ["ArrowRight", "ArrowLeft"] {
            for _ in 0..80 {
                if focused(env) == id {
                    return;
                }
                h.key(key, key);
            }
        }
        panic!("no card {id}: {:?}", env.state.borrow().option_rows);
    }

    /// Row `id`'s card a step up (`by` 1) or down: minus or plus.
    pub fn step(h: &mut Harness, env: &super::super::Env, id: &str, by: i32) {
        card(h, env, id);
        for _ in 0..by.unsigned_abs() {
            if by > 0 {
                h.key("NumpadAdd", "+");
            } else {
                h.key("NumpadSubtract", "-");
            }
            h.run(0.05);
        }
    }

    /// The value row `id`'s card says now (its words).
    pub fn value(h: &mut Harness, env: &super::super::Env, id: &str) -> String {
        h.run(0.05);
        let i = super::card_index(env, id);
        match &h.actor(&format!("Option{i}.Value")).kind {
            ddi_actor::Kind::Text(t) => t.text().to_string(),
            _ => panic!("{id}'s value is not text"),
        }
    }

    /// What row `id`'s card says under its value (its note: why it is
    /// read alone, how many CPUs).
    pub fn value_note(h: &mut Harness, env: &super::super::Env, id: &str) -> String {
        h.run(0.05);
        let i = super::card_index(env, id);
        for part in ["Foot", "Note"] {
            if let Some(a) = h.ui.actor(&format!("Option{i}.{part}"))
                && let ddi_actor::Kind::Text(t) = &a.kind
            {
                return t.text().to_string();
            }
        }
        String::new()
    }

    /// Whether row `id` is on the section shown.
    pub fn has(env: &super::super::Env, id: &str) -> bool {
        env.state.borrow().option_rows.iter().any(|r| r == id)
    }

    /// Button `button` of row `id`'s card pressed (tapped).
    pub fn press(h: &mut Harness, env: &super::super::Env, id: &str, button: usize) {
        let i = super::card_index(env, id);
        h.tap(
            crate::PointerKind::Mouse,
            &format!("Option{i}.Button{button}"),
        );
        h.run(0.2);
    }
}
