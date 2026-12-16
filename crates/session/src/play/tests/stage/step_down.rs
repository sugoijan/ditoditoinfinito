//! A practice stage under adaptive charts (a match's "Charts: Adaptive",
//! `ddi_engine::ladder`): the player and the CPUs step down the song's
//! ladder, the same at any frame rate; their fields draw the chart they
//! are on; those still in rank by the score; the status line says the
//! player's own step; a song without a ladder plays as picked.

use super::*;

/// Beatucada's Hard single: its ladder is Medium, Easy, Beginner.
pub(super) const HARD: usize = 5;

/// A practice room of one stage, `cpus` CPUs at `level`, attacks on,
/// zero life stepping down.
fn step_room(cpus: u16, level: u8, charts: ddi_room::Charts) -> RoomClient {
    let mut room = attacks_room(cpus, level);
    let rules = MatchRules {
        charts,
        // Out on the easiest chart, as these tests were written (Play on,
        // a new room's since revision 15, has its own).
        easiest: ddi_room::AtEasiest::Out,
        ..room.rules().clone()
    };
    room.save_rules(rules).unwrap();
    room
}

/// The stage of `order`, nothing pressed (the player misses every note),
/// at `fps` to its end: the session and its outcome.
fn idle(
    song: &Song,
    order: &StageOrder,
    fps: f64,
) -> (PlaySession<FakeAudio, FakeInputs>, crate::battle::StageOutcome, Vec<f64>) {
    let (mut s, clock) = stage_session(song, order, false, &[]);
    let mut cues = Vec::new();
    loop {
        *clock.borrow_mut() += 1.0 / fps;
        let now = *clock.borrow();
        let (_, event) = s.tick(HostTime(now));
        if let Some((crate::announcer::battle::StageCue::Step { .. }, age)) = s.stage_cue(now)
            && age == 0.0
        {
            cues.push(now);
        }
        if event.is_some() || now > 400.0 {
            break;
        }
    }
    let outcome = s.take_stage_outcome().expect("its outcome");
    (s, outcome, cues)
}

#[test]
fn the_player_and_the_cpus_step_down_alike_at_any_frame_rate() {
    let song = bundled("beatucada");
    assert_eq!(song.charts[HARD].difficulty, ddi_chart::Difficulty::Hard);
    let mut practice = step_room(3, 1, ddi_room::Charts::Adaptive);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, HARD);
    assert!(order.rules.adaptive());
    let (a, oa, cues) = idle(&song, &order, 60.0);
    let (b, ob, _) = idle(&song, &order, 144.0);
    // The player stepped down every rung, then went out on the last.
    let ladder: Vec<usize> = a.battle().unwrap().rungs().iter().map(|r| r.chart).collect();
    assert_eq!(ladder, ddi_engine::ladder::Ladder::of(&song, HARD).rungs());
    let below = ddi_engine::ladder::below(&song, HARD).len();
    let steps = a.player.steps().to_vec();
    assert_eq!(steps.len(), below, "{steps:?}");
    assert_eq!(steps, b.player.steps(), "60 and 144 frames a second");
    assert_eq!(a.player.results().tally, b.player.results().tally);
    assert!(a.player.gauge_failed_at().is_some(), "out on the lowest rung");
    // Its own cue, once a step, in the status line.
    assert_eq!(cues.len(), steps.len(), "{cues:?}");
    assert_eq!(a.steps_told().len(), steps.len());
    // The same ranking either way; the CPUs' steps alike.
    assert_eq!(ids(&oa), ids(&ob));
    let cpu_steps = |s: &PlaySession<FakeAudio, FakeInputs>| -> Vec<Vec<(f64, f64, u8)>> {
        s.battle().unwrap().feeds().map(|f| f.steps().collect()).collect()
    };
    assert_eq!(cpu_steps(&a), cpu_steps(&b));
    // The player's own field steps as their play did.
    let own: Vec<(f64, f64, u8)> = a.battle().unwrap().own_feed().steps().collect();
    assert_eq!(own.len(), steps.len());
    for (f, st) in own.iter().zip(&steps) {
        assert_eq!((f.0, f.1, f.2), (st.at, st.boundary, st.rung));
    }
    // The details name the chart each finished on where they stepped.
    let mine = oa
        .details
        .iter()
        .find(|(p, _)| *p == order.me)
        .map(|(_, d)| d.clone())
        .unwrap();
    assert_eq!(mine.chart.as_deref(), Some("Beginner"));
    for (p, d) in &oa.details {
        let seat = a
            .battle()
            .unwrap()
            .views()
            .iter()
            .position(|v| v.participant == *p);
        if let Some(seat) = seat {
            let field = a.battle().unwrap().feeds().nth(seat).unwrap();
            let n = field.steps().count();
            assert_eq!(d.chart.is_some(), n > 0, "{p:?}");
        }
    }
}

#[test]
fn a_field_draws_the_chart_its_player_is_on() {
    let song = bundled("beatucada");
    let mut practice = step_room(1, 1, ddi_room::Charts::Adaptive);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, HARD);
    let (a, _, _) = idle(&song, &order, 60.0);
    let own = a.battle().unwrap().own_feed();
    let (at, boundary, rung) = own.steps().next().unwrap();
    let track = crate::battle::feed::TapTrack::new(&song, HARD).unwrap();
    let scroll = ddi_engine::ScrollOptions::default();
    // Before the step: the stage chart's notes; in the breather none of
    // a chart's; from the boundary the rung's.
    assert_eq!(own.rung_at(at - 0.5), 0);
    assert_eq!(own.rung_at(at + 0.5), rung);
    let breather = own.frame(&track, scroll, (at + boundary) / 2.0 - 0.5, 1.0);
    assert!(
        breather
            .notes
            .iter()
            .all(|n| n.note_index >= ddi_engine::battle::HAZARD_INDEX_BASE),
        "only shocks: {:?}",
        breather.notes.len()
    );
    let after = own.frame(&track, scroll, boundary + 0.25, 12.0);
    assert!(
        after.notes.iter().all(|n| n.note_index >= 1 << 24),
        "the rung's notes"
    );
}

#[test]
fn those_still_in_rank_by_the_score_and_a_song_without_a_ladder_plays_as_picked() {
    let song = bundled("beatucada");
    // The song with no other single chart to step to: Adaptive is As
    // picked there, exactly.
    let mut alone = song.clone();
    for (i, c) in alone.charts.iter_mut().enumerate() {
        if i != CHART && c.layout == "dance-single" {
            c.notes.clear();
        }
    }
    assert!(ddi_engine::ladder::Ladder::of(&alone, CHART).is_empty());
    let mut now = 0;
    let mut out = step_room(3, 1, ddi_room::Charts::AsPicked);
    let o_out = begin_at(&alone, &mut out, &mut now, CHART);
    let mut step = step_room(3, 1, ddi_room::Charts::Adaptive);
    let o_step = begin_at(&alone, &mut step, &mut now, CHART);
    let (a, oa, _) = idle(&alone, &o_out, 60.0);
    let (b, ob, cues) = idle(&alone, &o_step, 60.0);
    assert!(cues.is_empty() && b.player.steps().is_empty());
    // The same plays (the order of those still in is the rule's own:
    // life first as picked, the score first under Adaptive).
    assert_eq!(a.player.results(), b.player.results());
    assert_eq!(oa.details, ob.details);
    // On Hard: those still in by the score as earned, whatever their
    // steps; those out after.
    let mut practice = step_room(7, 4, ddi_room::Charts::Adaptive);
    let order = begin_at(&song, &mut practice, &mut now, HARD);
    let (_, o, _) = idle(&song, &order, 60.0);
    let score = |p: ddi_room::ParticipantId| {
        o.details.iter().find(|(q, _)| *q == p).and_then(|(_, d)| d.score)
    };
    let mut last: Option<(bool, Option<i64>)> = None;
    for group in &o.ranking {
        for f in group {
            let survived = f.finish == Finish::Survived;
            let s = score(f.participant);
            if let Some((was_in, was)) = last {
                assert!(was_in || !survived, "those in first");
                if was_in && survived {
                    assert!(was >= s, "the score first: {:?}", o.details);
                }
            }
            last = Some((survived, s));
        }
    }
}

#[test]
fn the_claps_follow_the_new_chart_after_a_step() {
    let song = bundled("beatucada");
    let mut practice = step_room(1, 1, ddi_room::Charts::Adaptive);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, HARD);
    let settings = Settings {
        assist_clap: true,
        mine_sound: true,
        ..Settings::default()
    };
    let (mut s, clock) = stage_session_with(&song, &order, false, &[], &settings);
    run_until(&mut s, &clock, 60.0, 400.0);
    let steps = s.player.steps().to_vec();
    assert!(steps.len() >= 2, "{steps:?}");
    let out = s.player.gauge_failed_at().expect("out on the lowest rung");
    // What should be heard: the rows of what is judged now (the old
    // chart's notes taken away at each step are not judgeable any more).
    let rows = crate::sounds::clap_rows(
        s.player
            .judge()
            .notes()
            .iter()
            .map(|n| (n.note.kind, n.judgeable, n.seconds)),
    );
    let clap_len = 0.12;
    let music = s.audio().played[0].0;
    let claps: Vec<f64> = s
        .audio()
        .played
        .iter()
        .zip(&s.audio().sounds)
        .filter(|(_, b)| (b.0 - clap_len).abs() < 1e-9)
        .map(|(p, _)| p.0 - music)
        .collect();
    assert!(!claps.is_empty());
    for &c in &claps {
        let ours = rows.iter().any(|&r| (r - c).abs() < 1e-9);
        // Asked for before the step, at most the lookahead past it.
        let asked = steps
            .iter()
            .any(|st| c > st.at && c <= st.at + crate::sounds::CLAP_LOOKAHEAD + 1e-6);
        assert!(ours || asked, "a clap at {c} of a chart taken away ({steps:?})");
    }
    // Nothing in a breather but those asked for already; every row of
    // each new chart heard until the player went out.
    for st in &steps {
        assert!(
            !claps
                .iter()
                .any(|&c| c > st.at + crate::sounds::CLAP_LOOKAHEAD + 1e-6 && c < st.boundary - 1e-9),
            "a clap in the breather {st:?}"
        );
    }
    let heard = rows
        .iter()
        .filter(|&&r| r >= steps[0].boundary && r < out - 0.5)
        .filter(|&&r| !claps.iter().any(|&c| (c - r).abs() < 1e-9))
        .count();
    assert_eq!(heard, 0, "rows of the new charts not clapped");
    // The mine sound follows what is judged: nothing stepped on here.
    assert_eq!(s.event_sounds().1, 0);
}

/// Beatucada's Medium single: Hard and Challenge above it, Easy and
/// Beginner below.
fn medium(song: &Song) -> usize {
    song.charts
        .iter()
        .position(|c| {
            c.layout == "dance-single"
                && c.difficulty == ddi_chart::Difficulty::Medium
                && c.derivation.is_none()
        })
        .unwrap()
}

/// The stage of `order` autoplayed at `fps` to its end, the step cues
/// seen (their host seconds and directions).
fn autoplayed(
    song: &Song,
    order: &StageOrder,
    fps: f64,
) -> (PlaySession<FakeAudio, FakeInputs>, crate::battle::StageOutcome, Vec<(f64, bool)>) {
    let (mut s, clock) = stage_session(song, order, true, &[]);
    let mut cues = Vec::new();
    loop {
        *clock.borrow_mut() += 1.0 / fps;
        let now = *clock.borrow();
        let (_, event) = s.tick(HostTime(now));
        if let Some((crate::announcer::battle::StageCue::Step { up, .. }, age)) = s.stage_cue(now)
            && age == 0.0
        {
            cues.push((now, up));
        }
        if event.is_some() || now > 400.0 {
            break;
        }
    }
    let outcome = s.take_stage_outcome().expect("its outcome");
    (s, outcome, cues)
}

/// The player, autoplayed from Medium, and the strongest CPUs climb the
/// ladder above the stage's chart, the same at any frame rate; the cue
/// says each step up, the fields follow both ways, the Standings mark
/// the chart finished on as harder.
#[test]
fn the_player_and_strong_cpus_step_up_alike_at_any_frame_rate() {
    let song = bundled("beatucada");
    let stage = medium(&song);
    let mut practice = step_room(3, 10, ddi_room::Charts::Adaptive);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, stage);
    let (a, oa, cues) = autoplayed(&song, &order, 60.0);
    let (b, ob, _) = autoplayed(&song, &order, 144.0);
    let steps = a.player.steps().to_vec();
    assert!(steps.iter().any(|s| s.up), "{steps:?}");
    assert!(steps.iter().all(|s| s.up), "a perfect play only climbs: {steps:?}");
    assert_eq!(steps, b.player.steps(), "60 and 144 frames a second");
    assert_eq!(a.player.results().tally, b.player.results().tally);
    assert_eq!(ids(&oa), ids(&ob));
    // Its own cue, once a step, saying up.
    assert_eq!(cues.len(), steps.len(), "{cues:?}");
    assert!(cues.iter().all(|c| c.1));
    // Its own field steps as its play did, drawing the new chart from
    // the boundary and the old one up to it.
    let own = a.battle().unwrap().own_feed();
    let seen: Vec<(f64, f64, u8)> = own.steps().collect();
    assert_eq!(seen.len(), steps.len());
    let first = steps[0];
    assert_eq!(own.rung_at(first.boundary - 0.5), 0, "the old chart to the boundary");
    assert_eq!(own.rung_at(first.boundary + 0.5), first.rung);
    // The CPUs alike either way; the strongest climb too.
    let cpu_steps = |s: &PlaySession<FakeAudio, FakeInputs>| -> Vec<Vec<(f64, f64, u8)>> {
        s.battle().unwrap().feeds().map(|f| f.steps().collect()).collect()
    };
    assert_eq!(cpu_steps(&a), cpu_steps(&b));
    // Round OC (`cpu-start-v0`): five stars start on the hardest chart,
    // their fields from its first note, with nothing above to climb to.
    let ladder = ddi_engine::ladder::Ladder::of(&song, stage);
    let top = ladder.rung_of_chart(*ladder.line().last().unwrap()).unwrap();
    for f in a.battle().unwrap().feeds() {
        assert_eq!(f.start_rung(), top);
        assert_eq!(f.rung_at(0.0), top);
        assert!(f.steps().all(|(_, _, r)| r != top || f.steps().count() > 1));
    }
    // The details: the player finished on a harder chart, marked so.
    let mine = oa.details.iter().find(|(p, _)| *p == order.me).unwrap().1.clone();
    let last = song.charts[steps.last().unwrap().chart].difficulty.name();
    assert_eq!(mine.chart.as_deref(), Some(last));
    assert!(mine.harder);
    // Its score is as earned: its play's own sum, never another scale.
    assert_eq!(
        mine.score,
        a.player.ruleset().score.view().ddi.map(|d| d.score)
    );
}

/// The CPUs' level (from 0) whose plays climb from Medium to Hard and
/// fall back on this song: two stars (three under `cpu-levels-v1`, chosen
/// under `adaptive-v2`; since `cpu-levels-v2`, round V, three stars keep
/// up with Hard once they climb, and one and two stars climb and fall
/// back).
const LEVEL_UP_DOWN: u8 = 1;

/// Two-star CPUs on a Medium stage (since round OC starting on
/// Beginner, the chart their level is at home on): their fields and their
/// plays agree on every step, at any frame rate.

#[test]
fn fields_follow_steps_down_and_back_up() {
    let song = bundled("beatucada");
    let mut practice = step_room(7, LEVEL_UP_DOWN, ddi_room::Charts::Adaptive);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, medium(&song));
    let (a, _, _) = idle(&song, &order, 60.0);
    let (b, _, _) = idle(&song, &order, 144.0);
    let battle = a.battle().unwrap();
    let mut both = false;
    // A CPU's play is planned from its own start (round OC): its steps
    // are put on the stage's rung numbers by the chart they go to.
    let ladder = ddi_engine::ladder::Ladder::of(&song, medium(&song));
    for (seat, field) in battle.feeds().enumerate() {
        let player = battle.opponent_player(seat).unwrap();
        let steps: Vec<(f64, f64, u8)> = player
            .steps()
            .iter()
            .map(|s| (s.at, s.boundary, ladder.rung_of_chart(s.chart).unwrap()))
            .collect();
        let seen: Vec<(f64, f64, u8)> = field.steps().collect();
        assert_eq!(seen, steps, "seat {seat}");
        both |= player.steps().iter().any(|s| s.up) && player.steps().iter().any(|s| !s.up);
    }
    let fields = |s: &PlaySession<FakeAudio, FakeInputs>| -> Vec<Vec<(f64, f64, u8)>> {
        s.battle().unwrap().feeds().map(|f| f.steps().collect()).collect()
    };
    assert_eq!(fields(&a), fields(&b));
    // Since round OC two stars start on Beginner, the chart their level
    // is at home on (`cpu-start-v0`), and climb from there: none falls
    // back on this short song (levels 1 to 8: 4 to 14 steps up, none
    // down). The way down is followed by the step-down tests.
    assert!(!both);
    assert!(
        battle.feeds().any(|f| f.start_rung() != 0 && f.steps().count() > 0),
        "a two-star CPU climbs from its own start"
    );
}

/// A step down that closes the chart it left (the rule's: life ran out
/// there twice; here once, `closed_after: 1`, so that a stage of nothing
/// pressed shows it) is told as staying on the chart below ("Staying on
/// Medium"), not as a step down.
#[test]
fn a_chart_closed_is_told_as_staying_on_the_one_below() {
    let song = bundled("beatucada");
    let mut practice = step_room(1, 1, ddi_room::Charts::Adaptive);
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, HARD);
    let (mut s, clock) = stage_session(&song, &order, false, &[]);
    s.player.set_ladder_rule(ddi_engine::ladder::AdaptiveRule {
        closed_after: 1,
        ..ddi_engine::ladder::ADAPTIVE
    });
    let mut told = None;
    loop {
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        let (_, event) = s.tick(HostTime(now));
        if let Some((cue, 0.0)) = s.stage_cue(now)
            && matches!(
                cue,
                crate::announcer::battle::StageCue::Stay { .. }
                    | crate::announcer::battle::StageCue::Step { .. }
            )
        {
            told = Some(cue);
            break;
        }
        if event.is_some() || now > 400.0 {
            break;
        }
    }
    assert_eq!(
        told,
        Some(crate::announcer::battle::StageCue::Stay { rung: 1 }),
        "{:?}",
        s.player.steps()
    );
    assert!(s.player.steps()[0].closes);
}


/// The play's chart line (`Battle::chart_line`, feedback round J): the
/// stage's chart as song select names it until the first step's
/// boundary (not its decision), each step's chart from its boundary on,
/// its direction and age said, both ways; none on a stage as picked.
#[test]
fn the_chart_line_changes_at_each_boundary_both_ways() {
    let song = bundled("beatucada");
    for (stage, auto, level) in [(HARD, false, 1), (medium(&song), true, 10)] {
        let mut practice = step_room(3, level, ddi_room::Charts::Adaptive);
        let mut now = 0;
        let order = begin_at(&song, &mut practice, &mut now, stage);
        let s = if auto {
            autoplayed(&song, &order, 60.0).0
        } else {
            idle(&song, &order, 60.0).0
        };
        let b = s.battle().unwrap();
        let steps = s.player.steps().to_vec();
        assert!(!steps.is_empty());
        let pairs: Vec<(f64, u8)> = steps.iter().map(|st| (st.boundary, st.rung)).collect();
        let line = |t: f64| b.chart_line(0, pairs.iter().copied(), t).expect("a ladder");
        // The stage's chart, named as song select names it.
        let name = crate::battle::chart_shown(&song, stage);
        assert_eq!(b.chart_shown(0), Some(name.as_str()));
        assert!(name.starts_with(&song.charts[stage].difficulty.name().to_uppercase()), "{name}");
        assert!(name.ends_with(&song.charts[stage].meter.to_string()), "{name}");
        let first = steps[0];
        assert!(first.at < first.boundary);
        assert_eq!(line(first.at + 0.01).rung, 0, "decided, not there yet");
        assert_eq!(line(first.boundary - 0.01).rung, 0);
        let mut previous = 0;
        for st in &steps {
            let at = line(st.boundary);
            assert_eq!(at.rung, st.rung);
            assert_eq!(at.step, Some((st.up, 0.0)), "{st:?}");
            let later = line(st.boundary + 1.0);
            assert_eq!(later.rung, st.rung);
            assert!(later.step.is_some_and(|(up, age)| up == st.up && (age - 1.0).abs() < 1e-9));
            assert_ne!(b.chart_shown(st.rung), b.chart_shown(previous));
            let chart = &song.charts[st.chart];
            assert!(
                b.chart_shown(st.rung)
                    .is_some_and(|n| n.starts_with(&chart.difficulty.name().to_uppercase())),
                "{:?}",
                b.chart_shown(st.rung)
            );
            previous = st.rung;
        }
    }
    // As picked: no ladder, no line.
    let mut picked = step_room(1, 1, ddi_room::Charts::AsPicked);
    let mut now = 0;
    let order = begin_at(&song, &mut picked, &mut now, HARD);
    let (s, _) = stage_session(&song, &order, false, &[]);
    assert_eq!(s.battle().unwrap().chart_line(0, [], 10.0), None);
}

/// `battle-voice-v1`: the player's steps told at their boundaries, each
/// said by its own line where the pack has it (`battle step down`), the
/// status line then quiet about it but for a closed chart's "Staying";
/// a pack without it says nothing in its place and the status line shows
/// the step.
#[test]
fn a_step_is_said_at_its_boundary_or_shown_where_the_pack_lacks_its_line() {
    use ddi_library::announcer::{Battle, Line};
    let song = bundled("beatucada");
    for with_line in [true, false] {
        let mut practice = step_room(3, 1, ddi_room::Charts::Adaptive);
        let mut now = 0;
        let order = begin_at(&song, &mut practice, &mut now, HARD);
        let pack: &[&str] = if with_line {
            &["battle step down", "battle step up"]
        } else {
            &["gameplay ready"]
        };
        let (s, said) = play_voiced(
            &song,
            &Settings::default(),
            &mut practice,
            &order,
            false,
            Some(voice_of(pack)),
        );
        let steps = s.player.steps().to_vec();
        let told = s.steps_told().to_vec();
        assert!(!steps.is_empty());
        assert_eq!(told.len(), steps.len(), "every step told");
        for (st, t) in steps.iter().zip(&told) {
            assert_eq!((t.rung, t.up, t.closes), (st.rung, st.up, st.closes));
            let line = Line::Battle(if st.up { Battle::StepUp } else { Battle::StepDown });
            if with_line {
                assert_eq!(t.said, Some(line), "{t:?}");
            } else {
                assert_eq!(t.said, None, "no fallback: {t:?}");
            }
            // Told among the battle's moments, at the same second.
            assert!(s
                .battle_told()
                .iter()
                .any(|b| Line::Battle(b.event) == line && b.at == t.at && b.said == t.said));
        }
        let lines = said.iter().filter(|f| f.starts_with("battle step")).count();
        assert_eq!(lines, if with_line { steps.len() } else { 0 }, "{said:?}");
        // The status line, frame by frame: the step where it was not said.
        let (mut live, clock) = stage_session(&song, &order, false, &[]);
        live.set_voice(voice_of(pack));
        let mut cues = 0;
        loop {
            *clock.borrow_mut() += 1.0 / 60.0;
            let now = *clock.borrow();
            let (_, event) = live.tick(HostTime(now));
            if let Some((crate::announcer::battle::StageCue::Step { .. }, age)) = live.stage_cue(now)
                && age == 0.0
            {
                cues += 1;
            }
            if event.is_some() || now > 400.0 {
                break;
            }
        }
        assert_eq!(live.steps_told().len(), steps.len());
        assert_eq!(cues, if with_line { 0 } else { steps.len() }, "{with_line}");
    }
}

/// Feedback round AA (room model revision 15): under Adaptive with On the
/// easiest chart: Play on, a new room's, the player whose life runs out
/// on the ladder's lowest rung is failed and plays the song to its end,
/// scoring; out for the battle from then (nothing placed in their play,
/// no attacks sent); ranked under every competitor who did not fail,
/// graded F; the same at any frame rate.
#[test]
fn a_player_failed_on_the_easiest_chart_plays_on_and_ranks_under_the_survivors() {
    let song = bundled("beatucada");
    let mut practice = attacks_room(3, 4);
    let rules = MatchRules {
        charts: ddi_room::Charts::Adaptive,
        easiest: ddi_room::AtEasiest::PlayOn,
        ..practice.rules().clone()
    };
    practice.save_rules(rules).unwrap();
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, HARD);
    assert!(order.rules.plays_on_failed());
    let (a, oa, _) = idle(&song, &order, 60.0);
    let (b, ob, _) = idle(&song, &order, 144.0);
    // Down every rung, failed on the last, and played on to its end.
    let failed_at = a.player.gauge_failed_at().expect("failed on the lowest rung");
    assert_eq!(a.player.steps().len(), ddi_engine::ladder::below(&song, HARD).len());
    assert!(a.player.failed());
    let last = a.player.judge().last_time().unwrap();
    assert!(last > failed_at + 10.0, "judged on after failing: {failed_at} to {last}");
    assert_eq!(a.player.results().tally, b.player.results().tally, "any frame rate");
    // Out for the battle: their run failed, below every survivor.
    assert!(matches!(oa.mine, ddi_room::Run::Failed { .. }), "{:?}", oa.mine);
    assert_eq!(ids(&oa), ids(&ob));
    let me = order.me.0;
    let groups = ids(&oa);
    let mine = groups.iter().position(|g| g.iter().any(|(p, _)| *p == me)).unwrap();
    assert!(groups[mine].iter().all(|(_, f)| *f == Finish::Failed));
    assert!(
        groups[..mine]
            .iter()
            .flatten()
            .all(|(_, f)| *f == Finish::Survived),
        "{groups:?}"
    );
    // Graded F, as the results and the Standings say it.
    let detail = oa.details.iter().find(|(p, _)| p.0 == me).unwrap().1.clone();
    assert_eq!(detail.grade, ddi_engine::rules::ddi::FAILED);
    assert!(a.battle().unwrap().failed_playing_on(&a.player));
}

/// Round AC (revision 16): When life runs out: Play on applies under
/// Charts: As picked too. Idle on the picked chart, the player fails at
/// zero life and plays the song to its end, scoring; out for the battle;
/// ranked under every competitor who did not fail; graded F; the same at
/// any frame rate.
#[test]
fn under_as_picked_a_failed_player_plays_on_and_ranks_under_the_survivors() {
    let song = bundled("beatucada");
    let mut practice = attacks_room(3, 4);
    let mut rules = MatchRules {
        charts: ddi_room::Charts::AsPicked,
        ..practice.rules().clone()
    };
    rules.set_life_out(ddi_room::AtEasiest::PlayOn);
    practice.save_rules(rules).unwrap();
    let mut now = 0;
    let order = begin_at(&song, &mut practice, &mut now, HARD);
    assert!(!order.rules.adaptive());
    assert!(order.rules.plays_on_failed());
    let (a, oa, _) = idle(&song, &order, 60.0);
    let (b, ob, _) = idle(&song, &order, 144.0);
    let failed_at = a.player.gauge_failed_at().expect("failed on the picked chart");
    assert!(a.player.steps().is_empty(), "no ladder under As picked");
    assert!(a.player.failed());
    let last = a.player.judge().last_time().unwrap();
    assert!(last > failed_at + 10.0, "judged on after failing: {failed_at} to {last}");
    assert_eq!(a.player.results().tally, b.player.results().tally, "any frame rate");
    assert!(matches!(oa.mine, ddi_room::Run::Failed { .. }), "{:?}", oa.mine);
    assert_eq!(ids(&oa), ids(&ob));
    let me = order.me.0;
    let groups = ids(&oa);
    let mine = groups.iter().position(|g| g.iter().any(|(p, _)| *p == me)).unwrap();
    assert!(groups[mine].iter().all(|(_, f)| *f == Finish::Failed));
    assert!(
        groups[..mine]
            .iter()
            .flatten()
            .all(|(_, f)| *f == Finish::Survived),
        "{groups:?}"
    );
    let detail = oa.details.iter().find(|(p, _)| p.0 == me).unwrap().1.clone();
    assert_eq!(detail.grade, ddi_engine::rules::ddi::FAILED);
    assert_eq!(detail.percent, Some(0), "never below 0 % as reported");
    assert!(a.battle().unwrap().failed_playing_on(&a.player));
}


/// Round OC (room model revision 23): under Adaptive everyone starts on
/// their own chart from the first note: the player on the Easy they
/// usually play (told the room by their device once the song is known,
/// read back from the room as the play starts), five-star CPUs on
/// Challenge (`cpu-start-v0`), the stage's chart Hard. The player's play
/// is Easy's notes from the first, their own field and the CPUs' drawn on
/// their charts from the first frame; the autoplayed player climbs from
/// Easy; the details name where each started; the stage ranks those still
/// in by the score as earned. The same at 60 and 144 frames a second.
#[test]
fn everyone_starts_on_their_own_chart_from_the_first_note() {
    use ddi_chart::Difficulty;
    let song = bundled("beatucada");
    let single = |d: Difficulty| {
        song.charts
            .iter()
            .position(|c| c.layout == "dance-single" && c.difficulty == d && c.derivation.is_none())
            .unwrap()
    };
    let (easy, challenge) = (single(Difficulty::Easy), single(Difficulty::Challenge));
    let ladder = ddi_engine::ladder::Ladder::of(&song, HARD);
    let (easy_rung, top) = (
        ladder.rung_of_chart(easy).unwrap(),
        ladder.rung_of_chart(challenge).unwrap(),
    );
    let mut practice = step_room(2, 9, ddi_room::Charts::Adaptive);
    practice.set_preferred(Difficulty::Easy);
    // The song as the library lists it: every chart (the start's line).
    let entry = SongEntry {
        id: "beatucada".into(),
        title: "Beatucada".into(),
        charts: (0..song.charts.len())
            .filter_map(|i| {
                let mut c = ChartEntry::of_song(&song, i)?;
                c.digest = Some(song.chart_digest(i));
                Some(c)
            })
            .collect(),
        ..SongEntry::default()
    };
    let stage_chart = entry.charts.iter().find(|c| c.index == HARD).unwrap().clone();
    practice.pick(&entry, &stage_chart).unwrap();
    let mut order = practice.take_stage_order().expect("its prompt");
    for job in practice.take_load_jobs() {
        let checked = check_chart(&song, job.chart, job.digest, &mut |e| panic!("{e}"));
        practice.finish_load(&job, checked);
    }
    // What the player starts on before Ready: their Easy, of the song's
    // single charts.
    let line: Vec<Difficulty> = practice.start_charts(order.stage).iter().map(|c| c.difficulty).collect();
    assert_eq!(
        line,
        [Difficulty::Beginner, Difficulty::Easy, Difficulty::Medium, Difficulty::Hard, Difficulty::Challenge]
    );
    assert_eq!(
        practice.start_shown(order.stage, order.me).map(|c| c.index),
        Some(easy)
    );
    practice.set_ready(true).unwrap();
    practice.tick(3_000);
    assert!(practice.stage_started(order.stage));
    // Told the room with the pick (the song known here), and read back
    // from the room as the play starts.
    assert_eq!(order.setup.start, practice.start_for(&order));
    order.setup.start = practice.start_for(&order);
    assert_eq!(
        order.setup.start.as_ref().map(|k| k.as_str().to_string()),
        Some(song.chart_digest(easy).to_string())
    );
    let (a, oa, _) = autoplayed(&song, &order, 60.0);
    let (b, ob, _) = autoplayed(&song, &order, 144.0);
    assert_eq!(a.player.steps(), b.player.steps(), "60 and 144 frames a second");
    assert_eq!(ids(&oa), ids(&ob));
    // Easy's notes from the first: the play's first notes are Easy's.
    let first_easy = song.charts[easy].notes.iter().map(|n| n.tick).min().unwrap();
    let first_played = a.player.judge().notes().iter().map(|n| n.note.tick).min().unwrap();
    assert_eq!(first_played, first_easy);
    let battle = a.battle().unwrap();
    assert_eq!(battle.my_start(), easy_rung);
    assert_eq!(battle.own_feed().start_rung(), easy_rung);
    assert_eq!(battle.own_feed().rung_at(0.0), easy_rung);
    for f in battle.feeds() {
        assert_eq!(f.start_rung(), top, "a five-star CPU on Challenge");
        assert_eq!(f.rung_at(0.0), top);
    }
    // Perfect from Easy: up, never down, each step from where it was.
    let steps = a.player.steps();
    assert!(!steps.is_empty() && steps.iter().all(|s| s.up), "{steps:?}");
    assert_eq!(steps[0].from, easy_rung);
    assert_eq!(steps[0].rung, ladder.rung_of_chart(single(Difficulty::Medium)).unwrap());
    // Its own field and its stream say the same steps on the stage's
    // numbers.
    let own: Vec<u8> = battle.own_feed().steps().map(|s| s.2).collect();
    assert_eq!(own, steps.iter().map(|s| s.rung).collect::<Vec<_>>());
    // Round LO: the results' title line names the chart the player
    // started on and the one they finished on, never the stage's Hard.
    let end = a.player.chart_now();
    assert_eq!(a.charts_played(), Some((easy, end)));
    assert_ne!(end, easy, "climbed");
    let line = ddi_ui::screens::prompt::chart_line_played(&song, (easy, end), "Single");
    let named = |i: usize| {
        let number = ddi_ui::state::ratings::shown_number(&song, i).unwrap_or_else(|| song.charts[i].meter.to_string());
        format!("{} {number}", song.charts[i].difficulty.name())
    };
    assert_eq!(line, format!("{} → {} · Single", named(easy), named(end)));
    assert!(!line.contains(&named(HARD)) || end == HARD, "{line}");
    // The details say where each started.
    for (p, d) in &oa.details {
        if *p == order.me {
            assert_eq!(d.start.as_deref(), Some("Easy"));
            assert!(!d.start_harder);
        } else {
            assert_eq!(d.start.as_deref(), Some("Challenge"), "{p:?}");
            assert!(d.start_harder);
        }
    }
    // Ranked by the score as earned among those still in.
    let score = |p: ddi_room::ParticipantId| oa.details.iter().find(|(q, _)| *q == p).and_then(|(_, d)| d.score);
    let still_in: Vec<i64> = oa
        .ranking
        .iter()
        .flatten()
        .filter(|f| f.finish == Finish::Survived)
        .filter_map(|f| score(f.participant))
        .collect();
    assert!(still_in.windows(2).all(|w| w[0] >= w[1]), "{still_in:?}");
}

/// Round S2b, item 9: a step's boundary is a bar line, as the attacks'
/// checkpoints are, and a checkpoint runs `JUDGE_LAG` behind the song.
/// A step whose boundary is a checkpoint is told in the frame that
/// checkpoint runs, after what it commits, so the order decides between
/// their lines: no attack moment is told a frame or two after a step's,
/// and no step's line is begun and cut a moment on. Over the autoplayed
/// player's climbs from Medium against CPUs of every level, and the long
/// chart as picked; the lines begun and cut within 0.2 s are printed
/// for the round's report.
#[test]
fn a_step_at_an_attack_s_checkpoint_is_told_in_the_frame_it_runs() {
    use crate::announcer::trace::Step;
    let song = bundled("beatucada");
    let stage = medium(&song);
    let folders: Vec<String> = ddi_library::announcer::Line::all()
        .into_iter()
        .filter(|l| crate::announcer::battle::stage_speaks(*l))
        .map(|l| l.folder())
        .collect();
    let folders: Vec<&str> = folders.iter().map(String::as_str).collect();
    let mut together = 0;
    // Each level under Adaptive from Medium, then as picked on the long
    // chart (no steps: the milestones and the attacks alone).
    let runs = (0..=10)
        .map(|l| (l, ddi_room::Charts::Adaptive, stage))
        .chain((0..=10).map(|l| (l, ddi_room::Charts::AsPicked, super::LONG)));
    for (level, charts, chart) in runs {
        let mut practice = step_room(3, level, charts);
        let mut now = 0;
        let order = begin_at(&song, &mut practice, &mut now, chart);
        let (s, _) = play_voiced(
            &song,
            &Settings::default(),
            &mut practice,
            &order,
            true,
            Some(voice_of(&folders)),
        );
        let checkpoints = s
            .battle()
            .unwrap()
            .attacks()
            .unwrap()
            .ledger()
            .checkpoints_us()
            .to_vec();
        for (st, told) in s.player.steps().iter().zip(s.steps_told()) {
            let at_checkpoint = checkpoints
                .iter()
                .any(|&cp| (cp as f64 / 1e6 - st.boundary).abs() < 1e-6);
            for a in s.attacks_told() {
                let apart = a.at - told.at;
                if at_checkpoint && apart.abs() < 0.1 {
                    assert_eq!(apart, 0.0, "level {level}: {st:?} {told:?} {a:?}");
                    together += 1;
                }
            }
        }
        let trace = s.announcer_trace();
        for e in trace.entries() {
            let said = e.steps.iter().find_map(|s| match s {
                Step::Said { at, .. } => Some(*at),
                _ => None,
            });
            let cut = e.steps.iter().find_map(|s| match s {
                Step::Cut { at, by, .. } => Some((*at, *by)),
                _ => None,
            });
            if let (Some(said), Some((cut, by))) = (said, cut)
                && cut - said < 0.2
            {
                let by = trace.kind_of(by).unwrap_or_default();
                eprintln!(
                    "level {level} {charts:?}: {} begun at {said:.3}, cut at {cut:.3} by {by}",
                    e.kind
                );
                assert!(
                    !e.kind.starts_with("battle step"),
                    "level {level}: {} cut by {by} {:.3} s on",
                    e.kind,
                    cut - said
                );
            }
        }
    }
    eprintln!("steps told with an attack moment of their checkpoint: {together}");
    assert!(together > 0, "a step and an attack at one checkpoint");
}
