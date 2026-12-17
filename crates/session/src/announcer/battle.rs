//! The announcer in a multiplayer stage (plan `multiplayer`,
//! "Announcer events implied by the mechanism" and "Conflicts and
//! freshness"; plan `multiplayer-prototype-progress`, M4): what
//! a stage's play decodes and speaks of the battle's lines
//! (`ddi_library::announcer::Battle`, folders `battle …`), which moment
//! wins when two meet, and which moments show on screen instead where the
//! pack has no line for them. An attack's two moments
//! (`crate::battle::AttackMoment`) are battle lines as the rest: one
//! against the player said at its commitment, which is before its shocks
//! can be seen, or not at all (its deadline, [`Announcer::battle_by`]),
//! one of their own at the lowest priority in play; each shown in the
//! status line where it was not said.
//!
//! [`Announcer::battle_by`]: super::Announcer::battle_by
//!
//! What is said when two moments meet is the director's since round S2a
//! (`ddi_voice_director`, plan `announcer-revamp`, section 2.3): each
//! moment's class (an attack against the player, the player out, life
//! critical: urgent; the stage's and the match's outcomes: outcome; a
//! step, who is left, an attack of the player's own, the opening: event;
//! the combo lines: remark) and the class table decide whether a line
//! waits behind another, cuts it or is dropped, each with its window; a
//! step's line due ahead keeps a play line from beginning over it
//! (`step_due`); cleared and failed are not said once a line said the
//! stage's outcome for the player (out of it, the win). Kept from the
//! policy of `battle-voice-v3` (decisions round D4, the maintainer,
//! 2026-11-15: "Skip 'Cleared' when an outcome follows"): cleared and
//! failed are not said where the voice has the lines the stage's results
//! will say of its outcome for the player, whichever way it goes
//! ([`Announcer::stage_play_end`]); the full combo's line is said either
//! way. The policy ([`BATTLE_VOICE_V3`]) keeps what the screen shows:
//! which moments show in the status line where their line was not said,
//! for how long, and in what order. Judging, the clock and the music
//! never wait for any of it.
//!
//! [`Announcer::stage_play_end`]: super::Announcer::stage_play_end

use ddi_library::announcer::{Battle as Event, Kept, Line, Spoken};
use ddi_library::path::RelPathBuf;

use super::{Draw, speaks, take};
use crate::battle::AttackMoment;

/// What a stage shows of its battle's moments where their lines were not
/// said: how they rank in the status line and how long each shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoicePolicy {
    /// Its name, for the progress note and the debug state.
    pub id: &'static str,
    /// Seconds a moment shows on screen where its line was not said.
    pub cue_seconds: f64,
    /// The cue's fade in and out, seconds (none under reduced motion).
    pub cue_fade: f64,
    /// Seconds within which a second attack against the player is not
    /// told again, by line or by cue (a chained attack right behind the
    /// first: the warning by the receptors says it).
    pub incoming_again: f64,
}

/// The battle voice of the prototype (`battle-voice-v3`, decisions round
/// D4, 2026-11-15; its lines' timing the director's since round S2a):
/// in the status line, outcomes over an attack against the player over
/// the player's own life over a step of the player's own over who is
/// left over an attack of the player's own over the stage's opening and
/// the winner's finished song; moments shown 2.5 s; a second attack
/// against the player within 6 s not told again.
pub const BATTLE_VOICE_V3: VoicePolicy = VoicePolicy {
    id: "battle-voice-v3",
    cue_seconds: 2.5,
    cue_fade: 0.25,
    incoming_again: 6.0,
};

impl VoicePolicy {
    /// How much `event` matters in the status line: the higher shows.
    /// The design's order: terminal local states and confirmed outcomes,
    /// then an attack against the player, then critical life, then a step
    /// of the player's own, then milestones, then feedback (an attack of
    /// the player's own just under the milestones).
    pub fn priority(&self, event: Event) -> u8 {
        match event {
            Event::Eliminated
            | Event::StageWon
            | Event::StageNotWon
            | Event::StageDrawn
            | Event::MatchWon
            | Event::MatchNotWon
            | Event::MatchDrawn
            | Event::LastOneStanding
            | Event::StageFirst
            | Event::StageFirstShared
            | Event::StageSecond
            | Event::StageThird
            | Event::StagePlaced
            | Event::StandingsLead
            | Event::StandingsUp
            | Event::StandingsDown
            | Event::MatchFirst
            | Event::MatchFirstShared
            | Event::MatchSecond
            | Event::MatchThird
            | Event::MatchPlaced => 40,
            Event::AttackIncoming => 30,
            Event::LifeCritical => 20,
            Event::StepUp | Event::StepDown => 12,
            Event::Survivors(_) => 10,
            Event::AttackLaunched => 8,
            Event::MatchBegin | Event::StageBegin | Event::FinalStage | Event::SongFinished => 5,
        }
    }

    /// How much an attack's moment matters among the battle's
    /// ([`VoicePolicy::priority`]'s scale): one against the player just
    /// under the outcomes (the 30 the design kept for it), one of their
    /// own just under the milestones.
    pub fn attack_priority(&self, moment: AttackMoment) -> u8 {
        self.priority(moment.event())
    }

    /// Whether the play shows `event` beside the field where no battle
    /// line said it: the moments of the play itself. The stage won early
    /// shows already ("Stage won", for the rest of the song); the
    /// results' moments show on the results and in the room. An attack's
    /// moments are told apart ([`AttackTold`], [`StageCue::Attack`]).
    pub fn shows(&self, event: Event) -> bool {
        matches!(
            event,
            Event::MatchBegin
                | Event::StageBegin
                | Event::FinalStage
                | Event::LifeCritical
                | Event::Survivors(_)
                | Event::Eliminated
                | Event::StageDrawn
        )
    }

    /// How opaque a cue `age` seconds old is, `0..=1` (gone past
    /// [`VoicePolicy::cue_seconds`]): faded in and out, or on and off
    /// under reduced motion.
    pub fn cue_alpha(&self, age: f64, reduced: bool) -> f32 {
        if !(0.0..self.cue_seconds).contains(&age) {
            return 0.0;
        }
        if reduced || self.cue_fade <= 0.0 {
            return 1.0;
        }
        let edge = age.min(self.cue_seconds - age) / self.cue_fade;
        edge.clamp(0.0, 1.0) as f32
    }
}

/// Whether `line` is one of the player's own play's end, which a stage
/// speaks below its battle lines (`battle-voice-v2`): the full combo's
/// (`gameplay full combo`, and its kinds `w1` to `w3`), `gameplay
/// cleared` and `gameplay failed`. Not the mid-song comments, a life lost
/// or the last life, nor the results' lines.
pub fn end_line(line: Line) -> bool {
    matches!(
        line,
        Line::FullCombo | Line::FullComboW(_) | Line::Cleared | Line::Failed
    )
}

/// Whether a stage speaks `line`: the battle's lines and those spoken in
/// their place, the play's here we go, the combo lines
/// ([`Line::is_combo`], `battle-voice-v1`), the lines of the play's end
/// ([`end_line`], `battle-voice-v2`; DDI's lamps since step 2, and what
/// they fall back on), a quit's results and since step 2 the grade's
/// line on the results (DDI's letters and what they fall back on, a
/// fail's `evaluation e`; plan `announcer-revamp`, section 2.21), and
/// since step 3 the retort, against the player's own combo lines (round
/// S3b). The rest of a play's lines are left out of a stage.
pub fn stage_speaks(line: Line) -> bool {
    use ddi_library::announcer::{Grade, Lamp, Letter};
    match line {
        Line::Battle(_) | Line::HereWeGo | Line::Quit | Line::Retort => true,
        Line::Lamp(_) | Line::Letter(_) | Line::Grade(Grade::E) => true,
        l if l.is_combo() || end_line(l) => true,
        _ => Event::ALL
            .iter()
            .map(|&e| Line::Battle(e))
            .chain(Lamp::ALL.map(Line::Lamp))
            .chain(Letter::ALL.map(Line::Letter))
            .chain([Line::Grade(Grade::E)])
            .any(|l| l.chain().contains(&line)),
    }
}

/// Whether a stage leaves `line` out: a play's line no battle moment
/// falls back on.
pub fn routine(line: Line) -> bool {
    matches!(line.spoken(), Spoken::Play | Spoken::Results) && !stage_speaks(line)
}

/// The sounds a stage's play decodes ([`super::wanted`]'s for a stage):
/// those of the lines it speaks ([`stage_speaks`]), up to
/// [`super::variants`] of each, its opening's first.
pub fn wanted(kept: &Kept, bags: &mut dyn Draw) -> Vec<(Line, Vec<RelPathBuf>)> {
    let mut lines = take(kept, bags, |line| {
        stage_speaks(line) && (speaks(line) || line.spoken() == Spoken::Battle)
    });
    lines.sort_by_key(|(line, _)| match line {
        Line::Battle(e) if e.opens() => 0,
        Line::Ready => 1,
        Line::HereWeGo => 2,
        _ => 3,
    });
    lines
}

/// A battle's moment as the play told it: the event, the line said for
/// it (one of its chain: `None`, nothing was), and when (host seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Told {
    pub event: Event,
    pub said: Option<Line>,
    pub at: f64,
}

impl Told {
    /// Its own line said it (one in its place, as ready or `battle stage
    /// begin` for the final stage, does not name the moment).
    pub fn spoken(&self) -> bool {
        self.said == Some(Line::Battle(self.event))
    }

    /// Whether the play shows it beside the field under `policy`.
    pub fn shown(&self, policy: &VoicePolicy) -> bool {
        !self.spoken() && policy.shows(self.event)
    }
}

/// An attack's moment as the play told it: its line where it was said
/// (`None`: it was not, and the status line shows it), and when (host
/// seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackTold {
    pub moment: AttackMoment,
    pub said: Option<Line>,
    pub at: f64,
}

impl AttackTold {
    /// Its line said it (so the status line does not).
    pub fn spoken(&self) -> bool {
        self.said.is_some()
    }
}

/// What a stage's status line shows: a battle's moment no line said, or
/// an attack's no line said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageCue {
    Event(Event),
    Attack(AttackMoment),
    /// The player steps to this rung of the stage's ladder (a match's
    /// "Charts: Adaptive"): down where their life ran out, up after full
    /// bars; no line says it, the status line does ("Stepping down:
    /// Medium", "Stepping up: Challenge").
    Step { rung: u8, up: bool },
    /// The player's life ran out on a chart a second time, so it is
    /// closed to them for the stage (`adaptive-v1`): they stay on this
    /// rung's chart ("Staying on Hard"), said once instead of the step
    /// down.
    Stay { rung: u8 },
}

/// How a match ended for the local player, as the room confirmed it: its
/// line on the match's last stage's results.
pub fn match_event(end: ddi_ui::state::room::MatchEnd) -> Event {
    use ddi_ui::state::room::MatchEnd;
    match end {
        MatchEnd::Won => Event::MatchWon,
        MatchEnd::Drawn => Event::MatchDrawn,
        MatchEnd::NotWon => Event::MatchNotWon,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_priorities_follow_the_design_s_order() {
        let p = BATTLE_VOICE_V3;
        assert!(p.priority(Event::Eliminated) > p.priority(Event::LifeCritical));
        assert!(p.priority(Event::StageWon) > p.priority(Event::LifeCritical));
        assert!(p.priority(Event::LifeCritical) > p.priority(Event::Survivors(2)));
        assert!(p.priority(Event::Survivors(4)) > p.priority(Event::SongFinished));
        assert_eq!(
            p.priority(Event::MatchWon),
            p.priority(Event::StageWon),
            "both outcomes"
        );
        // An attack against the player: under the outcomes, over their
        // life; one of their own: under the milestones, over the openings.
        assert_eq!(p.priority(Event::AttackIncoming), 30);
        assert_eq!(p.priority(Event::AttackLaunched), 8);
        assert!(p.priority(Event::Eliminated) > p.priority(Event::AttackIncoming));
        assert!(p.priority(Event::AttackIncoming) > p.priority(Event::LifeCritical));
        assert!(p.priority(Event::Survivors(2)) > p.priority(Event::AttackLaunched));
        assert!(p.priority(Event::AttackLaunched) > p.priority(Event::StageBegin));
        // A step of the player's own: under an attack against them and
        // their life, over who is left; the combo lines under every one.
        for step in [Event::StepUp, Event::StepDown] {
            assert!(p.priority(Event::AttackIncoming) > p.priority(step));
            assert!(p.priority(Event::StageWon) > p.priority(step));
            assert!(p.priority(step) > p.priority(Event::Survivors(2)));
            assert!(p.priority(step) > p.priority(Event::AttackLaunched));
        }
        assert_eq!(p.id, "battle-voice-v3");
        for m in [AttackMoment::Incoming, AttackMoment::Launched] {
            assert_eq!(p.attack_priority(m), p.priority(m.event()));
        }
    }

    #[test]
    fn a_stage_keeps_the_battle_lines_and_their_fallbacks_alone() {
        for line in Line::all() {
            let kept = stage_speaks(line);
            let expected = matches!(
                line,
                Line::Battle(_)
                    | Line::Ready
                    | Line::HereWeGo
                    | Line::CommentDanger
                    | Line::Failed
                    | Line::Cleared
                    | Line::Quit
                    | Line::Combo(_)
                    | Line::ComboOverflow
                    | Line::ComboStopped
                    | Line::FullCombo
                    | Line::FullComboW(_)
                    // Step 2's: DDI's lamps at the play's end, the
                    // grade's line on the results, and what they fall
                    // back on.
                    | Line::Lamp(_)
                    | Line::Letter(_)
                    | Line::Grade(_)
                    | Line::EvaluationFullCombo(1..=3)
                    // Step 3's retort, against the player's own combo
                    // lines (round S3b).
                    | Line::Retort
            );
            assert_eq!(kept, expected, "{line:?}");
        }
        // The lines of the play's end came back (`battle-voice-v2`):
        // exactly these.
        let ends: Vec<Line> = Line::all().into_iter().filter(|l| end_line(*l)).collect();
        assert_eq!(
            ends.iter().map(|l| l.folder()).collect::<Vec<_>>(),
            [
                "gameplay full combo",
                "gameplay full combo w1",
                "gameplay full combo w2",
                "gameplay full combo w3",
                "gameplay cleared",
                "gameplay failed",
            ],
        );
        for end in ends {
            assert!(!routine(end) && stage_speaks(end), "{end:?}");
        }
        // The combo lines came back (`battle-voice-v1`).
        for combo in [Line::Combo(100), Line::Combo(64), Line::ComboOverflow, Line::ComboStopped] {
            assert!(!routine(combo) && stage_speaks(combo), "{combo:?}");
        }
        for routine_line in [
            Line::CommentHot,
            Line::CommentGood,
            Line::CommentOni,
            Line::EvaluationFullCombo(4),
            Line::LifeLost,
            Line::LastLife,
            Line::Restart,
            Line::Cheer,
            Line::NewRecord,
            Line::FirstClear,
            Line::NearNext,
        ] {
            assert!(routine(routine_line), "{routine_line:?}");
        }
        assert!(!routine(Line::SelectMusicIntro));
    }

    #[test]
    fn a_stage_decodes_its_lines_its_opening_first() {
        let mut kept = Kept::default();
        for folder in [
            "gameplay 100 combo",
            "gameplay here we go normal",
            "gameplay ready",
            "battle final stage",
            "battle stage won",
            "evaluation aa",
        ] {
            kept.lines.insert(folder.into(), vec!["a.ogg".into()]);
        }
        let mut bags = crate::announcer::Bags::new(1);
        let lines: Vec<Line> = wanted(&kept, &mut bags)
            .into_iter()
            .map(|(l, _)| l)
            .collect();
        assert_eq!(
            lines,
            [
                Line::Battle(Event::FinalStage),
                Line::Ready,
                Line::HereWeGo,
                Line::Battle(Event::StageWon),
                // The grade's line's fallback (step 2).
                Line::Grade(ddi_library::announcer::Grade::Aa),
                Line::Combo(100)
            ]
        );
        // A play of one's own decodes none of the battle's.
        let solo: Vec<Line> = super::super::wanted(&kept, 300, true, &mut bags)
            .into_iter()
            .map(|(l, _)| l)
            .collect();
        assert!(
            !solo.iter().any(|l| matches!(l, Line::Battle(_))),
            "{solo:?}"
        );
    }

    #[test]
    fn a_cue_fades_in_and_out_or_not_at_all_under_reduced_motion() {
        let p = BATTLE_VOICE_V3;
        assert_eq!(p.cue_alpha(-0.1, false), 0.0);
        assert!(p.cue_alpha(0.05, false) < 1.0);
        assert_eq!(p.cue_alpha(1.0, false), 1.0);
        assert!(p.cue_alpha(p.cue_seconds - 0.05, false) < 1.0);
        assert_eq!(p.cue_alpha(p.cue_seconds, false), 0.0);
        assert_eq!(p.cue_alpha(0.0, true), 1.0);
        assert_eq!(p.cue_alpha(p.cue_seconds - 0.01, true), 1.0);
        assert_eq!(p.cue_alpha(p.cue_seconds + 0.01, true), 0.0);
    }

    /// A stage's announcer opened by `opening`, its voice `lines` each
    /// `len` seconds long, the first note at song second 10 (on the audio
    /// clock at 110).
    fn stage(lines: &[&str], len: f64) -> super::super::Announcer<f64> {
        use super::super::{Announcer, Timing, Voice};
        let mut v = Voice::default();
        for f in lines {
            let line = Line::parse(f).unwrap();
            v.expect([line]);
            v.add(line, len);
        }
        let timing = Timing {
            start: 100.0,
            offset: 0.0,
            rate: 1.0,
        };
        let mut a = Announcer::new(true, 0.5, None, timing, Some(10.0))
            .in_stage(Event::StageBegin, BATTLE_VOICE_V3);
        a.set_voice(std::rc::Rc::new(std::cell::RefCell::new(v)));
        a
    }

    /// One line at a time, by the class table (plan `announcer-revamp`,
    /// section 2.3; the director in place of `battle-voice-v3`'s
    /// priorities, round S2a): an event due while an urgent line speaks
    /// waits for its voice within its window, else is dropped; an urgent
    /// line due then waits too, and goes first as the voice comes free;
    /// an urgent line due while an event speaks cuts it; once a line is
    /// over, anything speaks at once.
    #[test]
    fn a_battle_line_waits_cuts_or_is_dropped_by_its_class() {
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(
            &[
                "battle life critical",
                "battle survivors 2",
                "battle eliminated",
            ],
            2.0,
        );
        let critical = Line::Battle(Event::LifeCritical);
        assert_eq!(
            a.battle(&mut audio, Event::LifeCritical, 120.0),
            Some(critical)
        );
        // Two left, while life critical speaks: it waits (a line said or
        // waiting to be).
        let two = Line::Battle(Event::Survivors(2));
        assert_eq!(a.battle(&mut audio, Event::Survivors(2), 121.0), Some(two));
        // Out, while it speaks: an urgent line of a higher order cuts it
        // (the rules' `higher_order_cuts`).
        let out = Line::Battle(Event::Eliminated);
        assert_eq!(a.battle(&mut audio, Event::Eliminated, 121.5), Some(out));
        a.flush(&mut audio);
        let said = spoken(&a);
        assert_eq!(said.len(), 2, "{}", words(&a));
        assert_eq!(said[1].0, "battle eliminated");
        assert!((said[1].1 - 121.53).abs() < 1e-9, "{}", words(&a));
        assert_eq!(audio.stopped, [(1, super::super::CUT_FADE)]);
        // Two left's window passed while it spoke.
        assert_eq!(a.trace.dropped(), 1, "{}", words(&a));
        // Over, anything speaks at once; an urgent line cuts an event.
        assert_eq!(a.battle(&mut audio, Event::Survivors(2), 125.0), Some(two));
        assert_eq!(
            a.battle(&mut audio, Event::LifeCritical, 125.5),
            Some(critical)
        );
        let said = spoken(&a);
        assert!((said[3].1 - 125.53).abs() < 1e-9, "{}", words(&a));
        let cut = a
            .trace
            .entries()
            .filter(|e| e.fate == super::super::trace::Fate::SaidThenCut);
        assert_eq!(cut.count(), 2, "{}", words(&a));
        assert_eq!(audio.stopped.len(), 2);
    }

    /// A stage's play `moments` frames of half a second from song second
    /// 10 (the audio clock at 110), the combo `combo(i)` at frame `i`, and
    /// `each(i, a, audio)` before its frame.
    fn run(
        a: &mut super::super::Announcer<f64>,
        audio: &mut super::super::tests::Fake,
        frames: u32,
        combo: impl Fn(u32) -> u32,
        mut each: impl FnMut(u32, &mut super::super::Announcer<f64>, &mut super::super::tests::Fake),
    ) {
        use super::super::Moment;
        let mut m = Moment {
            dt: 0.5,
            life: 1.0,
            ..Moment::default()
        };
        for i in 0..frames {
            m.now = 110.0 + f64::from(i) * 0.5;
            m.song_time = 10.0 + f64::from(i) * 0.5;
            m.combo = combo(i);
            m.ended = i + 1 == frames;
            each(i, a, audio);
            a.tick(audio, &m);
            a.stage_play_end(audio, m.now);
        }
        // The play's end: what waits starts as the voice comes free.
        a.flush(audio);
    }

    /// A stage's play as the session runs a frame (the play's own lines,
    /// then the battle's moments, then the lines of the play's end):
    /// `frames` of half a second from song second 10 (the audio clock at
    /// 110), ending on the last one `failed` or with `full` kept, and
    /// `tell(i, a, audio)` the battle's moments of frame `i`.
    fn play_out(
        a: &mut super::super::Announcer<f64>,
        audio: &mut super::super::tests::Fake,
        frames: u32,
        end: (bool, ddi_engine::rules::FullCombo),
        tell: impl FnMut(u32, &mut super::super::Announcer<f64>, &mut super::super::tests::Fake),
    ) {
        play_out_lamp(a, audio, frames, end, None, tell);
    }

    /// [`play_out`], the play's DDI lamp `lamp` at its end.
    fn play_out_lamp(
        a: &mut super::super::Announcer<f64>,
        audio: &mut super::super::tests::Fake,
        frames: u32,
        (failed, full): (bool, ddi_engine::rules::FullCombo),
        lamp: Option<ddi_engine::rules::ddi::Lamp>,
        mut tell: impl FnMut(u32, &mut super::super::Announcer<f64>, &mut super::super::tests::Fake),
    ) {
        use super::super::Moment;
        let mut m = Moment {
            dt: 0.5,
            life: 1.0,
            ..Moment::default()
        };
        for i in 0..frames {
            let last = i + 1 == frames;
            m.now = 110.0 + f64::from(i) * 0.5;
            m.song_time = 10.0 + f64::from(i) * 0.5;
            m.ended = last;
            m.failed = last && failed;
            m.full_combo = if last {
                full
            } else {
                ddi_engine::rules::FullCombo::None
            };
            m.lamp = if last { lamp } else { None };
            a.tick(audio, &m);
            tell(i, a, audio);
            a.stage_play_end(audio, m.now);
        }
        // The play's end: what waits starts as the voice comes free.
        a.flush(audio);
    }

    /// The trace's words, for a failure's message.
    fn words(a: &super::super::Announcer<f64>) -> String {
        a.trace
            .entries()
            .map(|e| e.words())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn spoken(a: &super::super::Announcer<f64>) -> Vec<(&str, f64)> {
        a.trace
            .entries()
            .filter_map(|e| Some((e.line.as_deref()?, e.speaking()?.start)))
            .collect()
    }

    /// `battle-voice-v2` (decisions round D2): the lines of the player's
    /// own play's end come back into a stage: the full combo's (its
    /// kind's, else the plain one) as the last note is judged and cleared
    /// after it, as a single play says them; failed where the play fails
    /// and nothing said they are out. The comments stay out.
    #[test]
    fn a_stage_says_the_full_combo_and_cleared_as_the_play_ends() {
        use ddi_engine::rules::FullCombo;
        let none = |_: u32, _: &mut super::super::Announcer<f64>, _: &mut super::super::tests::Fake| {};
        let pack = [
            "gameplay full combo",
            "gameplay full combo w1",
            "gameplay cleared",
            "gameplay failed",
            "gameplay comment hot",
        ];
        // The last frame is the 20th: the audio clock at 119.5.
        for (full, lines) in [
            (FullCombo::None, vec![("gameplay cleared", 119.53)]),
            (
                FullCombo::FC,
                vec![("gameplay full combo", 119.53), ("gameplay cleared", 120.03)],
            ),
            (
                FullCombo::MarvelousFC,
                vec![("gameplay full combo w1", 119.53), ("gameplay cleared", 120.03)],
            ),
            // A kind the pack has no line for: the plain one.
            (
                FullCombo::GreatFC,
                vec![("gameplay full combo", 119.53), ("gameplay cleared", 120.03)],
            ),
        ] {
            let mut audio = super::super::tests::Fake::default();
            let mut a = stage(&pack, 0.5);
            play_out(&mut a, &mut audio, 20, (false, full), none);
            let said = spoken(&a);
            assert_eq!(said.len(), lines.len(), "{full:?}: {said:?}");
            for ((f, t), (want, at)) in said.iter().zip(&lines) {
                assert_eq!(f, want, "{full:?}");
                assert!((t - at).abs() < 1e-9, "{full:?}: {said:?}");
            }
            one_at_a_time(&audio, 0.5);
            assert_eq!(a.trace.dropped(), 0);
        }
        // Cleared follows a full combo's line however long that is (it
        // is not late for it).
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["gameplay full combo", "gameplay cleared"], 2.5);
        play_out(&mut a, &mut audio, 20, (false, FullCombo::FC), none);
        let said = spoken(&a);
        assert_eq!(said.len(), 2, "{said:?}");
        assert!((said[1].1 - (119.53 + 2.5)).abs() < 1e-9, "{said:?}");
        // Failed with nothing said of it (a pack without `battle
        // eliminated` whose moment was not told): the play's own line.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&pack, 0.5);
        play_out(&mut a, &mut audio, 20, (true, FullCombo::None), none);
        assert_eq!(spoken(&a), [("gameplay failed", 119.53)]);
        // Said once: the end is not told again on later frames.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&pack, 0.5);
        play_out(&mut a, &mut audio, 20, (false, FullCombo::None), none);
        let m = super::super::Moment {
            now: 125.0,
            dt: 0.5,
            ended: true,
            ..Default::default()
        };
        a.tick(&mut audio, &m);
        a.stage_play_end(&mut audio, 125.0);
        assert_eq!(spoken(&a).len(), 1);
    }

    /// The stage's own end wins: out of the stage, `battle eliminated`
    /// (or failed in its place, once) and no failed after it; the win
    /// said before the song's end, no cleared after it (the full combo's
    /// line still says what the win did not).
    #[test]
    fn a_line_that_said_the_stages_outcome_is_not_followed_by_the_routine_end() {
        use ddi_engine::rules::FullCombo;
        for (pack, want) in [
            (
                &["battle eliminated", "gameplay failed"][..],
                "battle eliminated",
            ),
            (&["gameplay failed"][..], "gameplay failed"),
        ] {
            let mut audio = super::super::tests::Fake::default();
            let mut a = stage(pack, 1.5);
            play_out(&mut a, &mut audio, 20, (true, FullCombo::None), |i, a, audio| {
                if i == 19 {
                    a.battle(audio, Event::Eliminated, 119.5);
                }
            });
            assert_eq!(spoken(&a), [(want, 119.53)], "{pack:?}");
            assert_eq!(audio.voiced.len(), 1);
        }
        // Won before the song's end, the song played on to a full combo.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(
            &["battle stage won", "gameplay full combo", "gameplay cleared"],
            0.5,
        );
        play_out(&mut a, &mut audio, 20, (false, FullCombo::FC), |i, a, audio| {
            if i == 10 {
                a.battle(audio, Event::StageWon, 115.0);
            }
        });
        assert_eq!(
            spoken(&a),
            [("battle stage won", 115.03), ("gameplay full combo", 119.53)]
        );
        // The win confirmed as the last note is judged: the win alone.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["battle stage won", "gameplay cleared"], 0.5);
        play_out(&mut a, &mut audio, 20, (false, FullCombo::None), |i, a, audio| {
            if i == 19 {
                a.battle(audio, Event::StageWon, 119.5);
            }
        });
        assert_eq!(spoken(&a), [("battle stage won", 119.53)]);
    }

    /// The play's end in a stage says what a single play's says (plan
    /// `announcer-revamp`, section 2.21, "A battle stage's end", step 2):
    /// `battle-voice-v3`'s look ahead to the results' outcome is gone (the
    /// results no longer say won, drawn or not won), so cleared and failed
    /// are said whatever lines the voice has; under DDI the lamp's line
    /// alone, cleared for a plain clear.
    #[test]
    fn a_stage_s_end_says_the_lamp_or_cleared_as_a_play_does() {
        use ddi_engine::rules::FullCombo;
        use ddi_engine::rules::ddi::Lamp;
        let none =
            |_: u32, _: &mut super::super::Announcer<f64>, _: &mut super::super::tests::Fake| {};
        let lines = [
            "battle stage won",
            "battle stage drawn",
            "battle stage not won",
            "battle match won",
            "gameplay cleared",
            "gameplay failed",
            "gameplay full combo",
            "gameplay lamp full combo",
            "gameplay lamp great flag",
        ];
        let at = |l: &'static str| vec![(l, 119.53)];
        for (end, lamp, want) in [
            ((false, FullCombo::None), None, at("gameplay cleared")),
            ((true, FullCombo::None), None, at("gameplay failed")),
            // Another ruleset's full combo: its line, then cleared.
            (
                (false, FullCombo::FC),
                None,
                vec![
                    ("gameplay full combo", 119.53),
                    ("gameplay cleared", 120.33),
                ],
            ),
            (
                (false, FullCombo::None),
                Some(Lamp::Clear),
                at("gameplay cleared"),
            ),
            (
                (false, FullCombo::FC),
                Some(Lamp::FullCombo),
                at("gameplay lamp full combo"),
            ),
            (
                (false, FullCombo::FC),
                Some(Lamp::GreatFlag),
                at("gameplay lamp great flag"),
            ),
            // Absolute Dito: cleared (its grade's line says it).
            (
                (false, FullCombo::FC),
                Some(Lamp::AbsoluteDito),
                at("gameplay cleared"),
            ),
            // A lamp the voice lacks: its chain, to the full combo's.
            (
                (false, FullCombo::FC),
                Some(Lamp::GloriousFlag),
                at("gameplay full combo"),
            ),
            (
                (true, FullCombo::None),
                Some(Lamp::Failed),
                at("gameplay failed"),
            ),
        ] {
            let mut audio = super::super::tests::Fake::default();
            let mut a = stage(&lines, 0.8);
            play_out_lamp(&mut a, &mut audio, 20, end, lamp, none);
            assert_eq!(spoken(&a), want, "{lamp:?}: {}", words(&a));
        }
    }

    /// The lines of the play's end are outcomes (plan `announcer-revamp`,
    /// section 2.3): they wait for a battle line being said, however long
    /// (an outcome has no window); dropped where a step's line is due
    /// before they would be over (round S2a: `step_due`); a battle line
    /// due while one speaks waits for its end (an event, within its
    /// window), as the results' outcome does. Never two voices at once.
    #[test]
    fn the_end_lines_wait_for_a_battle_line_and_never_talk_over_one() {
        use ddi_engine::rules::FullCombo;
        // Held: a milestone of 0.8 s told half a second before the end.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["battle survivors 2", "gameplay cleared"], 0.8);
        play_out(&mut a, &mut audio, 20, (false, FullCombo::None), |i, a, audio| {
            if i == 18 {
                a.battle(audio, Event::Survivors(2), 119.0);
            }
        });
        let said = spoken(&a);
        assert_eq!(said[0], ("battle survivors 2", 119.03));
        assert_eq!(said[1].0, "gameplay cleared");
        assert!((said[1].1 - (119.03 + 0.8)).abs() < 1e-9, "at its end: {said:?}");
        one_at_a_time(&audio, 0.8);
        // Held however long the battle line goes on: no window.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(
            &[
                "battle survivors 2",
                "gameplay full combo",
                "gameplay cleared",
            ],
            2.0,
        );
        play_out(
            &mut a,
            &mut audio,
            20,
            (false, FullCombo::FC),
            |i, a, audio| {
                if i == 19 {
                    a.battle(audio, Event::Survivors(2), 119.5);
                }
            },
        );
        let said = spoken(&a);
        assert_eq!(
            said.iter().map(|s| s.0).collect::<Vec<_>>(),
            [
                "battle survivors 2",
                "gameplay full combo",
                "gameplay cleared"
            ],
            "{}",
            words(&a)
        );
        assert!((said[1].1 - 121.53).abs() < 1e-9 && (said[2].1 - 123.53).abs() < 1e-9);
        one_at_a_time(&audio, 2.0);
        // Dropped: a step's line due while it would speak.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["battle step up", "gameplay cleared"], 0.8);
        a.battle_due(120.0);
        play_out(
            &mut a,
            &mut audio,
            20,
            (false, FullCombo::None),
            |_, _, _| {},
        );
        assert!(a.trace.spoken().is_empty(), "{}", words(&a));
        // A milestone told while cleared speaks: at its end.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["battle survivors 2", "gameplay cleared"], 0.8);
        play_out(&mut a, &mut audio, 20, (false, FullCombo::None), |_, _, _| {});
        a.battle(&mut audio, Event::Survivors(2), 119.9);
        a.flush(&mut audio);
        let said = spoken(&a);
        assert_eq!(said[0], ("gameplay cleared", 119.53));
        assert_eq!(said[1].0, "battle survivors 2", "{}", words(&a));
        assert!((said[1].1 - (119.53 + 0.8)).abs() < 1e-9, "{said:?}");
        one_at_a_time(&audio, 0.8);
        // The stage's place on its results, its points coming in while
        // cleared speaks: at its end; once it is over, at once.
        let standing = ddi_ui::screens::results::Standing {
            place: 3,
            shared: false,
            before: None,
            after: 3,
            after_shared: false,
            final_stage: false,
        };
        for (at, want) in [(119.9, 119.53 + 0.8), (125.0, 125.03)] {
            let mut audio = super::super::tests::Fake::default();
            let mut a = stage(&["battle stage third", "gameplay cleared"], 0.8);
            play_out(
                &mut a,
                &mut audio,
                20,
                (false, FullCombo::None),
                |_, _, _| {},
            );
            a.stage_standing(
                &mut audio,
                at,
                ddi_ui::screens::results::StandingCue::Points,
                &standing,
            );
            let said = spoken(&a);
            assert_eq!(said[1].0, "battle stage third");
            assert!((said[1].1 - want).abs() < 1e-9, "{said:?}");
            one_at_a_time(&audio, 0.8);
        }
    }

    /// No two lines at once: each said line's start is at or after the end
    /// of the one before (`len` seconds each).
    fn one_at_a_time(audio: &super::super::tests::Fake, len: f64) {
        let mut at: Vec<f64> = audio.voiced.iter().map(|v| v.1).collect();
        at.sort_by(f64::total_cmp);
        for w in at.windows(2) {
            assert!(w[1] >= w[0] + len - 1e-9, "two voices at once: {at:?}");
        }
    }

    /// `battle-voice-v1`: a combo line is said in a quiet moment of a
    /// stage; the other routine lines stay out (no comment) whatever the
    /// play does, but those of its end (`battle-voice-v2`: cleared).
    #[test]
    fn a_stage_says_its_combo_in_a_quiet_moment_and_no_other_routine_line() {
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(
            &[
                "gameplay 100 combo",
                "gameplay 200 combo",
                "gameplay combo stopped",
                "gameplay comment hot",
                "gameplay cleared",
            ],
            0.5,
        );
        // The combo up by five a frame to 245, then broken (5.1's gap of
        // two seconds between combo lines counts a frame a quarter second
        // at most).
        run(&mut a, &mut audio, 60, |i| if i < 50 { i * 5 } else { 0 }, |_, _, _| {});
        let spoken = a.trace.spoken();
        let said: Vec<&str> = spoken.iter().map(|(f, _)| f.as_str()).collect();
        assert_eq!(
            said,
            [
                "gameplay 100 combo",
                "gameplay 200 combo",
                "gameplay combo stopped",
                "gameplay cleared"
            ]
        );
        // Said at once: the combo reached 100 at frame 20 (audio 120).
        assert!((a.trace.spoken()[0].1 - 120.03).abs() < 1e-9);
        one_at_a_time(&audio, 0.5);
    }

    /// A combo line is a remark (plan `announcer-revamp`, section 2.3):
    /// held while an event line speaks and said at its end within its
    /// window; dropped while an urgent line speaks; cut by an urgent line
    /// due while it speaks, the new line starting at the cut; dropped
    /// where a battle line is due before it would be over; an event due
    /// while it speaks waits for its end. Never two voices at once but
    /// for a cut's fade.
    #[test]
    fn a_combo_line_waits_for_an_event_and_gives_way_to_an_urgent_line() {
        // Held: two left, 0.8 s at 119.53, the combo at 120.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["gameplay 100 combo", "battle survivors 2"], 0.8);
        run(
            &mut a,
            &mut audio,
            30,
            |i| i * 5,
            |i, a, audio| {
                if i == 19 {
                    a.battle(audio, Event::Survivors(2), 119.5);
                }
            },
        );
        let said = spoken(&a);
        assert_eq!(said.len(), 2, "{}", words(&a));
        assert_eq!(said[1].0, "gameplay 100 combo");
        assert!((said[1].1 - (119.53 + 0.8)).abs() < 1e-9, "at its end: {said:?}");
        one_at_a_time(&audio, 0.8);
        // Dropped: the event line longer than the combo's window.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["gameplay 100 combo", "battle survivors 2"], 2.0);
        run(
            &mut a,
            &mut audio,
            30,
            |i| i * 5,
            |i, a, audio| {
                if i == 19 {
                    a.battle(audio, Event::Survivors(2), 119.5);
                }
            },
        );
        let said: Vec<&str> = spoken(&a).iter().map(|s| s.0).collect();
        assert_eq!(said, ["battle survivors 2"], "its moment passed");
        assert_eq!(a.trace.dropped(), 1);
        // Dropped: an urgent line speaking (an attack against the player).
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["gameplay 100 combo", "battle attack incoming"], 0.8);
        run(
            &mut a,
            &mut audio,
            30,
            |i| i * 5,
            |i, a, audio| {
                if i == 19 {
                    a.battle_by(audio, Event::AttackIncoming, 119.5, Some(130.0));
                }
            },
        );
        let said: Vec<&str> = spoken(&a).iter().map(|s| s.0).collect();
        assert_eq!(said, ["battle attack incoming"], "{}", words(&a));
        // Cut: the attack due while the combo line speaks.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["gameplay 100 combo", "battle attack incoming"], 0.8);
        run(
            &mut a,
            &mut audio,
            30,
            |i| i * 5,
            |i, a, audio| {
                if i == 21 {
                    a.battle_by(audio, Event::AttackIncoming, 120.5, Some(130.0));
                }
            },
        );
        let said = spoken(&a);
        assert_eq!(said[0], ("gameplay 100 combo", 120.03), "{}", words(&a));
        assert_eq!(said[1].0, "battle attack incoming");
        assert!(
            (said[1].1 - 120.53).abs() < 1e-9,
            "at the cut: {}",
            words(&a)
        );
        assert_eq!(audio.stopped, [(1, super::super::CUT_FADE)]);
        // Dropped: a step's line due while it would speak.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["gameplay 100 combo", "battle step up"], 0.8);
        a.battle_due(120.4);
        run(&mut a, &mut audio, 30, |i| i * 5, |_, _, _| {});
        assert!(a.trace.spoken().is_empty(), "{}", words(&a));
        // A battle line due while a combo line speaks: at its end.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(&["gameplay 100 combo", "battle survivors 2"], 0.8);
        run(
            &mut a,
            &mut audio,
            30,
            |i| i * 5,
            |i, a, audio| {
                if i == 21 {
                    a.battle(audio, Event::Survivors(2), 120.5);
                }
            },
        );
        let said = spoken(&a);
        assert_eq!(said[0].0, "gameplay 100 combo");
        assert_eq!(said[1].0, "battle survivors 2");
        assert!((said[1].1 - (120.03 + 0.8)).abs() < 1e-9, "{said:?}");
        one_at_a_time(&audio, 0.8);
    }

    /// A step's line is an event: it never talks over a line being said,
    /// said at once, or at the end of the line speaking where that is
    /// within its window, else passed over. A pack without it says
    /// nothing for it (no fallback).
    #[test]
    fn a_step_line_waits_up_to_a_second_never_over_a_line() {
        let up = Line::Battle(Event::StepUp);
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(
            &["battle step up", "battle step down", "battle life critical"],
            0.8,
        );
        assert_eq!(a.battle(&mut audio, Event::StepUp, 120.0), Some(up));
        // Life critical (urgent) cuts it.
        assert!(a.battle(&mut audio, Event::LifeCritical, 120.2).is_some());
        // A step down while life critical speaks (until 121.03): at its end.
        assert_eq!(
            a.battle(&mut audio, Event::StepDown, 120.5),
            Some(Line::Battle(Event::StepDown))
        );
        a.flush(&mut audio);
        let spoken = a.trace.spoken();
        let last = spoken.last().unwrap();
        assert_eq!(last.0, "battle step down", "{}", words(&a));
        assert!((last.1 - 121.03).abs() < 1e-9, "{last:?}");
        // A line of two seconds: a step more than a second behind it is
        // passed over.
        let mut long = stage(&["battle step up", "battle life critical"], 2.0);
        long.battle(&mut audio, Event::LifeCritical, 130.0);
        long.battle(&mut audio, Event::StepUp, 130.2);
        long.flush(&mut audio);
        assert_eq!(long.trace.dropped(), 1, "{}", words(&long));
        // A pack without the step lines: nothing in their place.
        let mut plain = stage(&["gameplay ready", "battle attack launched"], 1.0);
        assert_eq!(plain.battle(&mut audio, Event::StepUp, 150.0), None);
        assert_eq!(plain.trace.absent(), ["battle step up"]);
    }

    /// An attack against the player is urgent: it waits for another
    /// urgent line (their life running low, their going out) and cuts an
    /// event or a remark, and starts only before its deadline (its shocks
    /// coming into view): past it nothing is said late. One of their own
    /// is an event: it waits within its window. Neither falls back on
    /// another line.
    #[test]
    fn the_attack_lines_speak_by_their_class_and_deadline() {
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage(
            &[
                "battle attack incoming",
                "battle attack launched",
                "battle life critical",
                "battle survivors 2",
                "battle eliminated",
            ],
            1.2,
        );
        let incoming = Line::Battle(Event::AttackIncoming);
        let launched = Line::Battle(Event::AttackLaunched);
        // Their life low, then an attack against them: it cuts it (a
        // higher order among the urgent lines).
        a.battle(&mut audio, Event::LifeCritical, 120.0);
        assert_eq!(
            a.battle_by(&mut audio, Event::AttackIncoming, 120.5, Some(124.0)),
            Some(incoming)
        );
        // Their own attack while that speaks: at its end, in its window.
        assert_eq!(
            a.battle(&mut audio, Event::AttackLaunched, 121.0),
            Some(launched)
        );
        a.flush(&mut audio);
        let said = spoken(&a);
        assert_eq!(said[1], ("battle attack incoming", 120.53), "{}", words(&a));
        assert!((said[2].1 - 121.73).abs() < 1e-9, "{}", words(&a));
        assert_eq!(a.trace.dropped(), 0, "{}", words(&a));
        // Two left, then an attack against them: it cuts two left.
        a.battle(&mut audio, Event::Survivors(2), 130.0);
        a.battle_by(&mut audio, Event::AttackIncoming, 130.5, Some(134.0));
        let said = spoken(&a);
        assert_eq!(said[4], ("battle attack incoming", 130.53), "{}", words(&a));
        assert_eq!(audio.stopped.len(), 2);
        // Past its deadline (its shocks in view already): never late.
        assert_eq!(
            a.battle_by(&mut audio, Event::AttackIncoming, 140.0, Some(140.0)),
            None
        );
        assert_eq!(a.trace.dropped(), 1);
        assert_eq!(
            a.battle_by(&mut audio, Event::AttackIncoming, 140.0, Some(140.5)),
            Some(incoming)
        );
        // A pack without them stays silent for them: nothing in their
        // place, though it has the play's lines.
        let mut plain = stage(&["gameplay ready", "gameplay comment danger"], 1.0);
        assert_eq!(
            plain.battle_by(&mut audio, Event::AttackIncoming, 150.0, Some(155.0)),
            None
        );
        assert_eq!(plain.battle(&mut audio, Event::AttackLaunched, 151.0), None);
        assert_eq!(
            plain.trace.absent(),
            ["battle attack incoming", "battle attack launched"]
        );
    }

    #[test]
    fn only_the_moment_s_own_line_counts_as_said() {
        let told = |said| Told {
            event: Event::FinalStage,
            said,
            at: 0.0,
        };
        let p = BATTLE_VOICE_V3;
        assert!(told(Some(Line::Battle(Event::FinalStage))).spoken());
        assert!(!told(Some(Line::Battle(Event::StageBegin))).spoken());
        assert!(told(Some(Line::Battle(Event::StageBegin))).shown(&p));
        assert!(told(Some(Line::Ready)).shown(&p), "ready names no stage");
        assert!(told(None).shown(&p));
        let won = Told {
            event: Event::StageWon,
            said: None,
            at: 0.0,
        };
        assert!(!won.shown(&p), "Stage won shows already");
    }

    /// A stage's announcer as [`stage`]'s, its voice `lines` each the
    /// sound `sound`: `(length, tail)` seconds.
    fn stage_tailed(lines: &[&str], (len, tail): (f64, f64)) -> super::super::Announcer<f64> {
        use super::super::{Announcer, Timing, Voice};
        let mut v = Voice::default();
        for f in lines {
            let line = Line::parse(f).unwrap();
            v.expect([line]);
            v.add_tailed(line, len, tail);
        }
        let timing = Timing {
            start: 100.0,
            offset: 0.0,
            rate: 1.0,
        };
        let mut a = Announcer::new(true, 0.5, None, timing, Some(10.0))
            .in_stage(Event::StageBegin, BATTLE_VOICE_V3);
        a.set_voice(std::rc::Rc::new(std::cell::RefCell::new(v)));
        a
    }

    /// `voice-tail-v0`: a line counts as said until its voice ends, its
    /// reverb's tail not. A sound made here (1.4 s of voice, then a tail
    /// falling from 26 dB under it for 0.6 s) measures its tail from its
    /// samples; a line due during the first line's voice waits for its
    /// end; due during its tail, it is said at once, over the tail, which
    /// plays on under it to the sound's end (the voice's report: the
    /// first's voice ended before the second began, its sound after).
    #[test]
    fn a_line_due_over_another_s_tail_is_said_over_it() {
        let sound = super::super::tests::tailed_sound(1.4, 0.6);
        assert!((sound.1 - 0.6).abs() <= 0.01, "{sound:?}");
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage_tailed(&["battle attack incoming", "battle attack launched"], sound);
        let incoming = Line::Battle(Event::AttackIncoming);
        let launched = Line::Battle(Event::AttackLaunched);
        assert_eq!(
            a.battle_by(&mut audio, Event::AttackIncoming, 119.0, Some(130.0)),
            Some(incoming)
        );
        let voiced = 119.03 + sound.0 - sound.1;
        // During its voice: at its voice's end.
        assert_eq!(
            a.battle(&mut audio, Event::AttackLaunched, voiced - 0.1),
            Some(launched)
        );
        a.flush(&mut audio);
        let said = spoken(&a);
        assert_eq!(said[1].0, "battle attack launched");
        assert!((said[1].1 - voiced).abs() < 1e-9, "{said:?}");
        // During its tail: said at once.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage_tailed(&["battle attack incoming", "battle attack launched"], sound);
        a.battle_by(&mut audio, Event::AttackIncoming, 119.0, Some(130.0));
        assert_eq!(
            a.battle(&mut audio, Event::AttackLaunched, voiced + 0.05),
            Some(launched)
        );
        let said = spoken(&a);
        assert_eq!(said[1].0, "battle attack launched");
        assert!((said[1].1 - (voiced + 0.08)).abs() < 1e-9, "{said:?}");
        // Both played whole: the first sound still going as the second
        // begins.
        assert_eq!(audio.voiced.len(), 2);
        let (first_len, first_at, _) = audio.voiced[0];
        assert!(first_at + first_len > audio.voiced[1].1, "{:?}", audio.voiced);
        let ends = &a.trace.ends();
        assert!((ends[0].0 - voiced).abs() < 1e-9 && (ends[0].1 - (119.03 + sound.0)).abs() < 1e-9);
        // Untailed, the same moment waits for the whole sound (as every
        // StepMania pack's is said).
        let mut audio = super::super::tests::Fake::default();
        let lines = ["battle attack incoming", "battle attack launched"];
        let mut a = stage_tailed(&lines, (sound.0, 0.0));
        a.battle_by(&mut audio, Event::AttackIncoming, 119.0, Some(130.0));
        a.battle(&mut audio, Event::AttackLaunched, voiced + 0.05);
        a.flush(&mut audio);
        let said = spoken(&a);
        assert!((said[1].1 - (119.03 + sound.0)).abs() < 1e-9, "{said:?}");
        assert_eq!(a.trace.ends()[0].0, a.trace.ends()[0].1);
    }

    /// The lines that wait for quiet wait for a voice's end, not its
    /// tail's: a step's line ([`super::super::Announcer::battle`])
    /// due during a battle line's tail is said at once, during its voice
    /// at its voice's end; a combo line held for an event line at that
    /// line's voice's end; the stage's place on its results at the end of
    /// cleared's voice.
    #[test]
    fn the_lines_that_wait_for_quiet_wait_for_the_voice_not_its_tail() {
        use ddi_engine::rules::FullCombo;
        let sound = (2.0, 0.6);
        // A step's line: during the tail, at once; during the voice, at
        // its end.
        for (at, want) in [(120.5, 120.53), (119.5, 120.43)] {
            let mut audio = super::super::tests::Fake::default();
            let mut a = stage_tailed(&["battle attack incoming", "battle step up"], sound);
            a.battle_by(&mut audio, Event::AttackIncoming, 119.0, Some(130.0));
            assert_eq!(
                a.battle(&mut audio, Event::StepUp, at),
                Some(Line::Battle(Event::StepUp))
            );
            a.flush(&mut audio);
            assert!((spoken(&a)[1].1 - want).abs() < 1e-9, "{}", words(&a));
        }
        // A combo line held for an event line said at 119.53: at the end
        // of its voice (120.93), not its sound (121.53).
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage_tailed(&["gameplay 100 combo", "battle survivors 2"], sound);
        run(
            &mut a,
            &mut audio,
            30,
            |i| i * 5,
            |i, a, audio| {
                if i == 19 {
                    a.battle(audio, Event::Survivors(2), 119.5);
                }
            },
        );
        let said = spoken(&a);
        assert_eq!(said[1].0, "gameplay 100 combo");
        assert!((said[1].1 - 120.93).abs() < 1e-9, "{said:?}");
        // The stage's place after cleared: at cleared's voice's end.
        let mut audio = super::super::tests::Fake::default();
        let mut a = stage_tailed(&["battle stage placed", "gameplay cleared"], sound);
        play_out(
            &mut a,
            &mut audio,
            20,
            (false, FullCombo::None),
            |_, _, _| {},
        );
        a.stage_standing(
            &mut audio,
            119.9,
            ddi_ui::screens::results::StandingCue::Points,
            &ddi_ui::screens::results::Standing {
                place: 5,
                shared: false,
                before: Some(2),
                after: 4,
                after_shared: false,
                final_stage: false,
            },
        );
        let said = spoken(&a);
        assert_eq!(said[0], ("gameplay cleared", 119.53));
        assert!((said[1].1 - (119.53 + 1.4)).abs() < 1e-9, "{said:?}");
    }
}
