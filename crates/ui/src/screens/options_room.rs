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
//!   shown as they are now, the changes gone (`Rejection::Stale`).
//! - **Room settings** and **You** take effect at once.
//! - **When you host**: "Keep as my defaults" copies the room's rules and
//!   settings to the player's defaults.
//!
//! **When you host** ([`host_rows`]) is the settings' `hosting`
//! (`crate::state::hosting`), its rows changed as any setting is.

use std::rc::Rc;

use ddi_l10n::UiText;
use ddi_l10n::msg::{common, options as om, room as m};
use ddi_room::attacks::Targeting;
use ddi_room::{
    AtEasiest, AttacksAtOnce, Capability, Charts, HostLeaves, MatchDifficulty, MatchRules, Phase,
    PointsBias, Repeats, Revision, ShocksPerAttack, SongChoice, StageId, TwitchChat, TwitchMirror,
    WhenFull, WhoAdds,
};

use super::data::{OptionDef, OptionKind, OptionSection};
use super::room::{self as room_screen, RuleGates, rules_diff};
use crate::state::cpu_roster;
use crate::state::hosting::HostDefaults;
use crate::state::room::{Refusal, SharedRoom};
use crate::state::settings::Level;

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
            from: None,
            edited: false,
            awaiting: false,
            problem: None,
            seen: 0,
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
        self.draft = draft;
        self.base = r.revision();
        self.from = r.rules_land_on();
        self.seen = r.version();
        self.edited = false;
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

    /// The room changed (its version moved): the rows made again. With no
    /// change of the player's waiting, the rules are the room's again;
    /// with some, they are kept (as the pop-up kept them), and only where
    /// they would land is read again. Whether the rows changed.
    pub fn refresh(&mut self) -> bool {
        let (version, changed_since, refused) = {
            let r = self.room.borrow();
            (
                r.version(),
                r.rules_changed_since(self.base),
                r.refusal().is_some(),
            )
        };
        // Applied: the rows the room's once it has said them (or refused
        // them), which may be in the very change that sent them.
        if self.awaiting {
            if changed_since || refused {
                self.awaiting = false;
                self.reload();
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
        // Where a change would land moved (a pick, a start): read again;
        // the stage's rules the room's where none of them was changed.
        let now = {
            let r = self.room.borrow();
            r.may_change_stage_rules().then(|| r.rules_land_on()).flatten()
        };
        if now != self.from {
            let (_, stage) = self.pending_ids();
            let ahead = self.room.borrow().rules_ahead();
            if let Some(ahead) = ahead
                && stage.is_empty()
            {
                self.stage_draft = ahead.normalized();
            }
            self.from = now;
        }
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
        let rule = |id: &str,
                    label: UiText,
                    names: Vec<UiText>,
                    (index, was): (usize, usize),
                    description: String|
         -> OptionDef {
            let mut o = choice(&format!("{PREFIX}{id}"), label, names, index, description);
            o.default = Some(was);
            o.locked = !self.row_editable(id);
            if o.locked {
                o.note = lock_note(id);
            }
            o
        };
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
        // Stages: Open, then a count.
        let max = r.state().policy.max_stages.max(1);
        let stage_index = |x: &MatchRules| if x.open_ended { 0 } else { usize::from(x.stages) };
        let mut stages: Vec<String> = vec![m::rules_stages_open().into()];
        stages.extend((1..=max).map(|n| n.to_string()));
        let mut o = row(
            &format!("{PREFIX}stages"),
            m::rules_stages(),
            OptionKind::Stepper(stages.into()),
            stage_index(&draft).min(usize::from(max)),
            if draft.open_ended {
                String::from(m::rules_stages_open_about(max))
            } else {
                String::from(om::room_stages_description())
            },
        );
        o.default = Some(stage_index(&next_base).min(usize::from(max)));
        o.locked = !self.row_editable("stages");
        if o.locked {
            o.note = lock_note("stages");
        }
        out.push(o);
        // Timing difficulty, Stray presses: DDI's, everyone's.
        out.push(rule(
            "difficulty",
            m::rules_difficulty(),
            MatchDifficulty::ALL.iter().map(|d| room_screen::difficulty_name(*d)).collect(),
            (edited.difficulty.index(), base.difficulty.index()),
            m::rules_ruleset_note().into(),
        ));
        out.push(rule(
            "boos",
            m::rules_boos(),
            on_off(),
            (usize::from(edited.boos), usize::from(base.boos)),
            om::room_boos_description().into(),
        ));
        // Attacks, where the room plays them; said unavailable where not.
        if r.attacks_offered() {
            out.push(rule(
                "attacks",
                m::rules_attacks(),
                on_off(),
                (usize::from(edited.attacks()), usize::from(base.attacks())),
                m::rules_battle_note().into(),
            ));
            if edited.attacks() {
                out.push(rule(
                    "shocks",
                    m::rules_shocks(),
                    ShocksPerAttack::ALL
                        .iter()
                        .map(|s| m::rules_shocks_count(s.count() as usize))
                        .collect(),
                    (edited.shocks.index(), base.shocks.index()),
                    m::rules_shocks_about().into(),
                ));
                out.push(rule(
                    "at_once",
                    m::rules_at_once(),
                    AttacksAtOnce::ALL.iter().map(|a| room_screen::at_once_name(*a)).collect(),
                    (edited.at_once.index(), base.at_once.index()),
                    m::rules_at_once_about().into(),
                ));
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
            let mut about: String = room_screen::charts_about(edited.charts).into();
            if edited.charts == Charts::Adaptive && r.picked_ladder() == Some(false) {
                about.push(' ');
                about.push_str(&String::from(m::rules_charts_no_ladder()));
            }
            out.push(rule(
                "charts",
                m::rules_charts(),
                Charts::ALL.iter().map(|c| room_screen::charts_name(*c)).collect(),
                (edited.charts.index(), base.charts.index()),
                about,
            ));
        } else {
            out.push(fixed(
                &format!("{PREFIX}charts"),
                m::rules_charts(),
                m::rules_charts_online(),
                room_screen::charts_about(Charts::AsPicked),
            ));
        }
        out.push(rule(
            "easiest",
            m::rules_life_out(),
            vec![m::rules_life_out_play_on(), m::rules_life_out_out()],
            (edited.life_out().index(), base.life_out().index()),
            match edited.life_out() {
                AtEasiest::PlayOn => m::rules_life_out_about_play_on(),
                AtEasiest::Out => m::rules_life_out_about_out(),
            }
            .into(),
        ));
        // Points: what it favors, that totals shift from a later stage,
        // and that it changes nothing at eight or fewer.
        let roster = cpu_roster::roster_of(&draft, r.humans());
        let mut points: Vec<String> = vec![room_screen::points_about(edited.points).into()];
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
        out.push(rule(
            "points",
            m::rules_points(),
            PointsBias::ALL.iter().map(|p| room_screen::points_name(*p)).collect(),
            (edited.points.index(), base.points.index()),
            points.join("\n"),
        ));
        // Song choice and, under Group, Repeats: a room with a song list.
        if r.has_song_list() {
            out.push(rule(
                "choice",
                m::rules_choice(),
                vec![m::rules_choice_host(), m::rules_choice_group()],
                (edited.choice.index(), base.choice.index()),
                match edited.choice {
                    SongChoice::Host => m::rules_choice_host_about(),
                    SongChoice::Group => m::rules_choice_group_about(),
                }
                .into(),
            ));
            if edited.choice == SongChoice::Group {
                out.push(rule(
                    "repeats",
                    m::rules_repeats(),
                    Repeats::ALL.iter().map(|x| repeats_name(*x)).collect(),
                    (edited.repeats.index(), base.repeats.index()),
                    m::rules_repeats_about(room_screen::repeats_id(edited.repeats)).into(),
                ));
            }
        }
        // Joining during a match: the next match's.
        let mut o = rule(
            "mid_match",
            m::rules_mid_match(),
            on_off(),
            (
                usize::from(draft.mid_match_entry),
                usize::from(next_base.mid_match_entry),
            ),
            m::rules_mid_match_about().into(),
        );
        o.locked = !self.row_editable("mid_match");
        out.push(o);
        // The CPUs (practice's, an online room's that plays live): their
        // roster opened from the card.
        if r.cpus_offered() {
            let mut o = actions(
                CPUS,
                m::rules_cpus(),
                vec![om::room_cpus_change()],
                om::room_cpus_count(roster.len()).into(),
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
            let description = about.join("\n");
            let mut o = actions(APPLY, label, buttons, String::new(), description);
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
            let leaves = r.if_host_leaves();
            let mut o = choice(
                &format!("{PREFIX}host_leaves"),
                m::host_leaves(),
                vec![m::host_leaves_pass(), m::host_leaves_close()],
                usize::from(leaves == HostLeaves::Close),
                host_leaves_about(leaves),
            );
            owner_note(&mut o);
            out.push(o);
            if r.has_song_list() {
                let list = r.song_list_rules();
                let who = r.who_adds();
                let mut o = choice(
                    &format!("{PREFIX}who_adds"),
                    m::host_who_adds(),
                    vec![m::host_who_adds_hosts(), m::host_who_adds_everyone()],
                    usize::from(who == WhoAdds::Everyone),
                    list_note(who, list),
                );
                owner_note(&mut o);
                out.push(o);
                let mut o = list_size_row(&format!("{PREFIX}list_size"), list.size);
                owner_note(&mut o);
                out.push(o);
                let mut o = choice(
                    &format!("{PREFIX}when_full"),
                    m::host_when_full(),
                    vec![m::host_when_full_remove(), m::host_when_full_refuse()],
                    usize::from(list.when_full == WhenFull::Refuse),
                    om::room_when_full_description(),
                );
                owner_note(&mut o);
                out.push(o);
            }
            // Twitch: the owner's, or the one who set it may turn it off.
            let (mirror, chat) = r.twitch_shown();
            let may = r.may_set_twitch();
            let mut whose: Vec<String> = Vec::new();
            if let Some(t) = r.twitch() {
                whose.push(m::host_twitch_whose(UiText::data(&t.login)).into());
            }
            let bans_about = if whose.is_empty() {
                String::from(om::room_twitch_bans_description())
            } else {
                whose.join("\n")
            };
            let mut o = choice(
                &format!("{PREFIX}twitch_bans"),
                m::host_twitch_bans(),
                mirror_names(),
                mirror_index(mirror),
                bans_about,
            );
            o.locked = !may;
            if !may {
                o.note = om::room_owner_only().into();
            }
            out.push(o);
            whose.push(m::host_twitch_chat_about().into());
            let mut o = choice(
                &format!("{PREFIX}twitch_chat"),
                m::host_twitch_chat(),
                chat_names(),
                chat_index(chat),
                whose.join("\n"),
            );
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
            out.push(choice(
                &format!("{PREFIX}policy"),
                m::targeting(),
                Targeting::ALL.iter().map(|t| room_screen::policy_word(*t)),
                Targeting::ALL.iter().position(|x| *x == t).unwrap_or(0),
                room_screen::policy_about(t),
            ));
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
                "host_leaves" => {
                    let p = if i == 1 { HostLeaves::Close } else { HostLeaves::PassOn };
                    Some(r.set_host_leaves(p).map(|_| ()))
                }
                "who_adds" => {
                    let w = if i == 1 { WhoAdds::Everyone } else { WhoAdds::Hosts };
                    Some(r.set_who_adds(w))
                }
                "list_size" | "when_full" => {
                    let mut list = r.song_list_rules();
                    if key == "list_size" {
                        list.size = LIST_SIZES.get(i).copied().unwrap_or(list.size);
                    } else {
                        list.when_full = if i == 1 { WhenFull::Refuse } else { WhenFull::RemoveOldest };
                    }
                    Some(r.set_song_list(list))
                }
                "twitch_bans" | "twitch_chat" => {
                    let (mut mirror, mut chat) = r.twitch_shown();
                    if key == "twitch_bans" {
                        mirror = TwitchMirror::ALL.get(i).copied().unwrap_or(mirror);
                    } else {
                        chat = TwitchChat::ALL.get(i).copied().unwrap_or(chat);
                    }
                    r.choose_twitch(mirror, chat);
                    Some(Ok(()))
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
        if let Some(result) = done {
            // A refusal stays in the room for the shell to say.
            let _ = result;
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
        match key {
            "stages" => {
                if i == 0 {
                    self.draft.open_ended = true;
                } else {
                    self.draft.open_ended = false;
                    self.draft.stages = u16::try_from(i).unwrap_or(max).clamp(1, max);
                }
            }
            "mid_match" => self.draft.mid_match_entry = i == 1,
            "difficulty" => self.edited_mut().difficulty = at(&MatchDifficulty::ALL, i),
            "boos" => self.edited_mut().boos = i == 1,
            "attacks" => self.edited_mut().set_attacks(i == 1),
            "shocks" => self.edited_mut().shocks = at(&ShocksPerAttack::ALL, i),
            "at_once" => self.edited_mut().at_once = at(&AttacksAtOnce::ALL, i),
            "charts" => self.edited_mut().charts = at(&Charts::ALL, i),
            "easiest" => {
                let life_out = at(&AtEasiest::ALL, i);
                self.edited_mut().set_life_out(life_out);
            }
            "points" => self.edited_mut().points = at(&PointsBias::ALL, i),
            "choice" => self.edited_mut().choice = at(&SongChoice::ALL, i),
            "repeats" => self.edited_mut().repeats = at(&Repeats::ALL, i),
            _ => return true,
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

    /// The rules were saved by someone else since the drafts were copied:
    /// the room's rules shown again, and said so (as the pop-up said it).
    fn changed_meanwhile(&mut self) -> bool {
        if !self.room.borrow().rules_changed_since(self.base) {
            return false;
        }
        let base = self.base;
        self.reload();
        self.refused(&Refusal::Room(ddi_room::Rejection::Stale {
            base,
            changed_at: base,
        }));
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
    let s = |t: UiText| String::from(t);
    Some(match key.strip_prefix("rule.")? {
        "charts" => Charts::ALL.iter().map(|c| s(room_screen::charts_about(*c))).collect(),
        "easiest" => vec![s(m::rules_life_out_about_play_on()), s(m::rules_life_out_about_out())],
        "points" => PointsBias::ALL.iter().map(|p| s(room_screen::points_about(*p))).collect(),
        "choice" => vec![s(m::rules_choice_host_about()), s(m::rules_choice_group_about())],
        "repeats" => Repeats::ALL
            .iter()
            .map(|r| s(m::rules_repeats_about(room_screen::repeats_id(*r))))
            .collect(),
        "host_leaves" => vec![host_leaves_about(HostLeaves::PassOn), host_leaves_about(HostLeaves::Close)],
        "who_adds" => {
            // The list's rules this row is about: the room's, else When
            // you host's.
            let list = match &model.room {
                Some(part) => part.room.borrow().song_list_rules(),
                None => model.settings.host_defaults().list,
            };
            vec![list_note(WhoAdds::Hosts, list), list_note(WhoAdds::Everyone, list)]
        }
        "policy" => Targeting::ALL.iter().map(|t| s(room_screen::policy_about(*t))).collect(),
        _ => return None,
    })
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

/// The song list's size row: its sizes (a size off them shown among
/// them, in its place).
fn list_size_row(id: &str, size: u16) -> OptionDef {
    let mut sizes: Vec<u16> = LIST_SIZES.to_vec();
    if !sizes.contains(&size) {
        sizes.push(size);
        sizes.sort_unstable();
    }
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
    let with = |mut o: OptionDef, was: usize| {
        o.default = Some(was);
        o
    };
    let mut out = Vec::new();
    // The most a room takes; an online room's own bound holds it later.
    let max = ddi_room::RoomPolicy::default().max_stages.max(1);
    let mut stages: Vec<String> = vec![m::rules_stages_open().into()];
    stages.extend((1..=max).map(|n| n.to_string()));
    let stage_index = |x: &HostDefaults| if x.open_ended { 0 } else { usize::from(x.stages.min(max)) };
    out.push(with(
        row(
            &format!("{p}stages"),
            m::rules_stages(),
            OptionKind::Stepper(stages.into()),
            stage_index(d),
            if d.open_ended {
                String::from(m::rules_stages_open_about(max))
            } else {
                String::from(om::room_stages_description())
            },
        ),
        stage_index(&base),
    ));
    out.push(with(
        choice(
            &format!("{p}difficulty"),
            m::rules_difficulty(),
            MatchDifficulty::ALL.iter().map(|x| room_screen::difficulty_name(*x)),
            d.difficulty.index(),
            m::rules_ruleset_note(),
        ),
        base.difficulty.index(),
    ));
    out.push(with(
        choice(
            &format!("{p}boos"),
            m::rules_boos(),
            on_off(),
            usize::from(d.boos),
            om::room_boos_description(),
        ),
        usize::from(base.boos),
    ));
    out.push(with(
        choice(
            &format!("{p}attacks"),
            m::rules_attacks(),
            on_off(),
            usize::from(d.attacks),
            m::rules_battle_note(),
        ),
        usize::from(base.attacks),
    ));
    if d.attacks {
        out.push(with(
            choice(
                &format!("{p}shocks"),
                m::rules_shocks(),
                ShocksPerAttack::ALL.iter().map(|s| m::rules_shocks_count(s.count() as usize)),
                d.shocks.index(),
                m::rules_shocks_about(),
            ),
            base.shocks.index(),
        ));
        out.push(with(
            choice(
                &format!("{p}at_once"),
                m::rules_at_once(),
                AttacksAtOnce::ALL.iter().map(|a| room_screen::at_once_name(*a)),
                d.at_once.index(),
                m::rules_at_once_about(),
            ),
            base.at_once.index(),
        ));
    }
    out.push(with(
        choice(
            &format!("{p}charts"),
            m::rules_charts(),
            Charts::ALL.iter().map(|c| room_screen::charts_name(*c)),
            d.charts.index(),
            room_screen::charts_about(d.charts),
        ),
        base.charts.index(),
    ));
    out.push(with(
        choice(
            &format!("{p}easiest"),
            m::rules_life_out(),
            [m::rules_life_out_play_on(), m::rules_life_out_out()],
            d.life_out.index(),
            match d.life_out {
                AtEasiest::PlayOn => m::rules_life_out_about_play_on(),
                AtEasiest::Out => m::rules_life_out_about_out(),
            },
        ),
        base.life_out.index(),
    ));
    out.push(with(
        choice(
            &format!("{p}points"),
            m::rules_points(),
            PointsBias::ALL.iter().map(|x| room_screen::points_name(*x)),
            d.points.index(),
            room_screen::points_about(d.points),
        ),
        base.points.index(),
    ));
    out.push(with(
        choice(
            &format!("{p}choice"),
            m::rules_choice(),
            [m::rules_choice_host(), m::rules_choice_group()],
            d.choice.index(),
            match d.choice {
                SongChoice::Host => m::rules_choice_host_about(),
                SongChoice::Group => m::rules_choice_group_about(),
            },
        ),
        base.choice.index(),
    ));
    if d.choice == SongChoice::Group {
        out.push(with(
            choice(
                &format!("{p}repeats"),
                m::rules_repeats(),
                Repeats::ALL.iter().map(|x| repeats_name(*x)),
                d.repeats.index(),
                m::rules_repeats_about(room_screen::repeats_id(d.repeats)),
            ),
            base.repeats.index(),
        ));
    }
    out.push(with(
        choice(
            &format!("{p}mid_match"),
            m::rules_mid_match(),
            on_off(),
            usize::from(d.mid_match),
            m::rules_mid_match_about(),
        ),
        usize::from(base.mid_match),
    ));
    let roster = d
        .roster
        .as_ref()
        .and_then(|v| cpu_roster::from_kept(v, 0, usize::MAX))
        .map_or(crate::state::room::STARTING_CPUS, |r| r.len());
    out.push(actions(
        HOST_CPUS,
        m::rules_cpus(),
        vec![om::room_cpus_change()],
        om::room_cpus_count(roster).into(),
        om::host_cpus_about(),
    ));
    // Room settings.
    out.push(with(
        choice(
            &format!("{p}host_leaves"),
            m::host_leaves(),
            [m::host_leaves_pass(), m::host_leaves_close()],
            usize::from(d.host_leaves == HostLeaves::Close),
            host_leaves_about(d.host_leaves),
        ),
        usize::from(base.host_leaves == HostLeaves::Close),
    ));
    out.push(with(
        choice(
            &format!("{p}who_adds"),
            m::host_who_adds(),
            [m::host_who_adds_hosts(), m::host_who_adds_everyone()],
            usize::from(d.who_adds == WhoAdds::Everyone),
            list_note(d.who_adds, d.list),
        ),
        usize::from(base.who_adds == WhoAdds::Everyone),
    ));
    let size = list_size_row(&format!("{p}list_size"), d.list.size);
    let was = size
        .values()
        .iter()
        .position(|v| *v == String::from(m::host_list_size_value(base.list.size)))
        .unwrap_or(0);
    out.push(with(size, was));
    out.push(with(
        choice(
            &format!("{p}when_full"),
            m::host_when_full(),
            [m::host_when_full_remove(), m::host_when_full_refuse()],
            usize::from(d.list.when_full == WhenFull::Refuse),
            om::room_when_full_description(),
        ),
        usize::from(base.list.when_full == WhenFull::Refuse),
    ));
    let twitch = d.twitch_or_default();
    let game = crate::state::twitch::HOST_DEFAULT;
    out.push(with(
        choice(
            &format!("{p}twitch_bans"),
            m::host_twitch_bans(),
            mirror_names(),
            mirror_index(twitch.mirror),
            om::room_twitch_bans_description(),
        ),
        mirror_index(game.mirror),
    ));
    out.push(with(
        choice(
            &format!("{p}twitch_chat"),
            m::host_twitch_chat(),
            chat_names(),
            chat_index(twitch.chat),
            m::host_twitch_chat_about(),
        ),
        chat_index(game.chat),
    ));
    out
}

/// When you host's row `id` changed to value `i` in `d`. Whether it was
/// one of them.
pub fn host_change(d: &mut HostDefaults, id: &str, i: usize) -> bool {
    let Some(key) = id.strip_prefix(HOST_PREFIX) else {
        return false;
    };
    let max = ddi_room::RoomPolicy::default().max_stages.max(1);
    match key {
        "stages" => {
            if i == 0 {
                d.open_ended = true;
            } else {
                d.open_ended = false;
                d.stages = u16::try_from(i).unwrap_or(max).clamp(1, max);
            }
        }
        "difficulty" => d.difficulty = at(&MatchDifficulty::ALL, i),
        "boos" => d.boos = i == 1,
        "attacks" => d.attacks = i == 1,
        "shocks" => d.shocks = at(&ShocksPerAttack::ALL, i),
        "at_once" => d.at_once = at(&AttacksAtOnce::ALL, i),
        "charts" => d.charts = at(&Charts::ALL, i),
        "easiest" => d.life_out = at(&AtEasiest::ALL, i),
        "points" => d.points = at(&PointsBias::ALL, i),
        "choice" => d.choice = at(&SongChoice::ALL, i),
        "repeats" => d.repeats = at(&Repeats::ALL, i),
        "mid_match" => d.mid_match = i == 1,
        "host_leaves" => {
            d.host_leaves = if i == 1 { HostLeaves::Close } else { HostLeaves::PassOn };
        }
        "who_adds" => d.who_adds = if i == 1 { WhoAdds::Everyone } else { WhoAdds::Hosts },
        "list_size" => {
            let mut sizes: Vec<u16> = LIST_SIZES.to_vec();
            if !sizes.contains(&d.list.size) {
                sizes.push(d.list.size);
                sizes.sort_unstable();
            }
            d.list.size = sizes.get(i).copied().unwrap_or(d.list.size);
        }
        "when_full" => {
            d.list.when_full = if i == 1 { WhenFull::Refuse } else { WhenFull::RemoveOldest };
        }
        "twitch_bans" | "twitch_chat" => {
            let mut t = d.twitch_or_default();
            if key == "twitch_bans" {
                t.mirror = TwitchMirror::ALL.get(i).copied().unwrap_or(t.mirror);
            } else {
                t.chat = TwitchChat::ALL.get(i).copied().unwrap_or(t.chat);
            }
            d.twitch = Some(t);
        }
        _ => return false,
    }
    true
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

fn on_off() -> Vec<UiText> {
    vec![common::off(), common::on()]
}

fn row(id: &str, label: impl Into<String>, kind: OptionKind, index: usize, description: impl Into<String>) -> OptionDef {
    OptionDef {
        id: id.into(),
        label: label.into(),
        kind,
        index,
        note: String::new(),
        description: description.into(),
        heading: None,
        level: Level::Basic,
        default: None,
        changes: None,
        group: String::new(),
        lead: String::new(),
        also: None,
        locked: false,
    }
}

fn choice(
    id: &str,
    label: impl Into<String>,
    names: impl IntoIterator<Item = UiText>,
    index: usize,
    description: impl Into<String>,
) -> OptionDef {
    row(
        id,
        label,
        OptionKind::Choices(names.into_iter().map(String::from).collect()),
        index,
        description,
    )
}

fn actions(
    id: &str,
    label: impl Into<String>,
    buttons: Vec<UiText>,
    note: String,
    description: impl Into<String>,
) -> OptionDef {
    let mut o = row(
        id,
        label,
        OptionKind::Actions(buttons.into_iter().map(String::from).collect()),
        0,
        description,
    );
    o.note = note;
    o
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
