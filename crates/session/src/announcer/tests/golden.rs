//! Golden traces of the worked timelines of plan `announcer-revamp`,
//! part 1 (round AV7, step 1 of section 2.16): today's announcer, flaws
//! included, as its trace tells it. Each timeline's comment names the
//! section it is from and the flaw it shows, where part 1 names one; step
//! 2 changes these on purpose.
//!
//! The whole text is compared with `golden.txt` beside this file. Where a
//! change is meant, write it again with `DDI_TRACE_WRITE=1 cargo test -p
//! ddi-session --lib golden_traces` and read `git diff` of it.

use super::*;
use crate::announcer::battle::BATTLE_VOICE_V3;
use ddi_library::announcer::Battle;

/// A voice of `lines`: each `(line, length, tail)`, one sound.
fn tailed_voice(lines: &[(Line, f64, f64)]) -> SharedVoice<f64> {
    let mut v = Voice::default();
    for &(line, len, tail) in lines {
        v.expect([line]);
        v.add_tailed(line, len, tail);
    }
    Rc::new(RefCell::new(v))
}

/// The trace in words: its entries, then what speaks at each of
/// `probes` (context seconds), then the report's views.
fn written(out: &mut String, title: &str, a: &Announcer<f64>, probes: &[f64]) {
    use std::fmt::Write;
    let _ = writeln!(out, "== {title}");
    for e in a.trace.entries() {
        let _ = writeln!(out, "  {}", e.words());
    }
    for &t in probes {
        let now = match a.speaking_at(t) {
            Some(s) if s.voiced_at(t) => format!("{} (#{}), its voice", s.line, s.entry),
            Some(s) => format!("{} (#{}), its tail", s.line, s.entry),
            None => "nothing".into(),
        };
        // The other sounds playing then: lines over each other.
        let under: Vec<String> = a
            .trace
            .entries()
            .filter_map(|e| e.speaking())
            .filter(|s| s.start <= t && t < s.sound_end)
            .filter(|s| a.speaking_at(t).is_none_or(|n| n.entry != s.entry))
            .map(|s| format!("{} (#{})", s.line, s.entry))
            .collect();
        let under = if under.is_empty() {
            String::new()
        } else {
            format!("; under it {}", under.join(", "))
        };
        let _ = writeln!(out, "  speaking at {t:.3}: {now}{under}");
    }
    let said: Vec<String> = a.trace.spoken().into_iter().map(|(f, _)| f).collect();
    let _ = writeln!(
        out,
        "  spoken {said:?}; dropped {}; missing {:?}; absent {:?}",
        a.trace.dropped(),
        a.trace.missing(),
        a.trace.absent()
    );
}

/// A play of one's own from song second `from` to `to` at 60 frames a
/// second, each frame's state by `with(t, moment)`.
fn play(
    a: &mut Announcer<f64>,
    audio: &mut Fake,
    from: f64,
    to: f64,
    with: impl Fn(f64, &mut Moment),
) {
    let mut i = 0u32;
    loop {
        let t = from + f64::from(i) / 60.0;
        if t >= to {
            break;
        }
        let mut m = at(t, 1.0 / 60.0);
        with(t, &mut m);
        a.tick(audio, &m);
        i += 1;
    }
}

/// A stage's announcer opened by `battle stage begin`, `lines` its voice,
/// the first note at song second 10 (context time 110).
fn stage(lines: &[(Line, f64, f64)]) -> Announcer<f64> {
    let mut a = Announcer::new(true, 0.5, None, TIMING, Some(10.0))
        .in_stage(Battle::StageBegin, BATTLE_VOICE_V3);
    a.set_voice(tailed_voice(lines));
    a
}

/// A stage's frames as the session runs them (its own lines, then the
/// battle's moments by `tell`, then the lines of the play's end), from
/// song second `from` to `to` at 60 a second.
fn stage_play(
    a: &mut Announcer<f64>,
    audio: &mut Fake,
    from: f64,
    to: f64,
    with: impl Fn(f64, &mut Moment),
    mut tell: impl FnMut(f64, &mut Announcer<f64>, &mut Fake),
) {
    let mut i = 0u32;
    loop {
        let t = from + f64::from(i) / 60.0;
        if t >= to {
            break;
        }
        let mut m = at(t, 1.0 / 60.0);
        m.life = 1.0;
        with(t, &mut m);
        a.tick(audio, &m);
        tell(t, a, audio);
        a.stage_play_end(audio, m.now);
        i += 1;
    }
}

/// Whether frame time `t` is the frame of `moment` (the nearest).
fn on(t: f64, moment: f64) -> bool {
    (t - moment).abs() < 0.5 / 60.0
}

fn golden() -> String {
    let mut out = String::new();

    // Section 1.3.2, the opening: ready at once, here we go placed to end
    // GO_BEFORE before the first note (song second 5, context 105); with
    // a lead-in too short for both, here we go alone; too short for it,
    // neither.
    for (title, first) in [
        ("1.3.2 the opening: both fit", 5.0),
        ("1.3.2 the opening: here we go alone", 1.5),
        ("1.3.2 the opening: no room for here we go, so neither", 0.5),
    ] {
        let mut audio = Fake::default();
        let mut a = Announcer::new(true, 0.5, None, TIMING, Some(first));
        a.set_voice(tailed_voice(&[
            (Line::Ready, 1.0, 0.0),
            (Line::HereWeGo, 1.5, 0.0),
        ]));
        a.tick(&mut audio, &at(-0.8, 0.0));
        written(&mut out, title, &a, &[99.5, 100.5, 103.2]);
    }

    // Sections 1.3.2, 1.6 and 1.7: the combo's milestones and its break.
    // The play starts ten seconds before the first note, so the first
    // comment is due at it (1.3.2: `since` counts from the play's start)
    // and is said at 10. The combo climbs 60 a second from there: 100 at
    // 11.67, DROPPED inside the shared gap of the comment's start (1.3.2:
    // "a comment said 1 s before the combo reaches 100 drops the 100
    // combo line"); 200 at 13.33, said. The combo breaks at 14 from 240:
    // inside the gap of the 200 line's start, `combo stopped` is DROPPED
    // (1.7: a break inside a milestone's voice is dropped; nothing ties
    // it to the line being said). It climbs again: 100 at 15.67, said;
    // 200 at 17.35, DROPPED inside that line's gap; broken at 18 from 240,
    // past the gap, said.
    {
        let mut audio = Fake::default();
        let mut a = Announcer::new(true, 0.5, None, TIMING, Some(10.0));
        a.set_voice(tailed_voice(&[
            (Line::Ready, 1.0, 0.0),
            (Line::HereWeGo, 1.0, 0.0),
            (Line::Combo(100), 2.0, 0.6),
            (Line::Combo(200), 2.0, 0.6),
            (Line::ComboStopped, 1.0, 0.0),
            (Line::CommentGood, 1.8, 0.5),
        ]));
        let combo = |t: f64| -> u32 {
            if t < 10.0 {
                0
            } else if t < 14.0 {
                ((t - 10.0) * 60.0) as u32
            } else if t < 18.0 {
                ((t - 14.0) * 60.0) as u32
            } else {
                0
            }
        };
        play(&mut a, &mut audio, 0.0, 19.0, |t, m| m.combo = combo(t));
        written(
            &mut out,
            "1.3.2, 1.6, 1.7 the combo's milestones and its break",
            &a,
            &[110.5, 113.5, 114.1, 118.1],
        );
    }

    // Section 1.9, item 2: `last life` is said whatever the gap and
    // resets it. On a battery of three lives: one lost at 12 (said, the
    // gap open), the last left at 12.5 (said over it: both play), and the
    // combo of 60 broken at 13: DROPPED, inside the gap `last life`
    // reset.
    {
        let mut audio = Fake::default();
        let mut a = Announcer::new(true, 0.5, None, TIMING, Some(10.0));
        a.set_voice(tailed_voice(&[
            (Line::LifeLost, 1.2, 0.3),
            (Line::LastLife, 1.4, 0.3),
            (Line::ComboStopped, 1.0, 0.0),
        ]));
        play(&mut a, &mut audio, 9.0, 14.0, |t, m| {
            m.lives = Some(if t < 12.0 {
                3
            } else if t < 12.5 {
                2
            } else {
                1
            });
            m.combo = if (10.0..13.0).contains(&t) { 60 } else { 0 };
        });
        written(
            &mut out,
            "1.9 item 2 the last life resets the gap",
            &a,
            &[112.1, 112.6, 113.1],
        );
    }

    // Sections 1.3.2 and 1.3.4: the play's end and the results' line. The
    // last note keeps a W1 full combo: its line at once, cleared at its
    // voice's end (over its tail). The results open 3 s later: their line
    // (the full combo's, first of their order the voice has), and the
    // cheer CHEER_DELAY after its START, whatever its length: over the
    // results' line still being voiced (1.3.7: "Cheer: 2.5 s after the
    // line's start; no check").
    {
        let mut audio = Fake::default();
        let mut a = Announcer::new(true, 0.5, None, TIMING, Some(10.0));
        a.set_voice(tailed_voice(&[
            (Line::FullComboW(1), 2.0, 0.5),
            (Line::Cleared, 1.2, 0.4),
            (Line::EvaluationFullCombo(1), 3.5, 0.6),
            (Line::Cheer, 1.5, 0.3),
        ]));
        play(&mut a, &mut audio, 11.0, 20.0, |t, m| {
            if t >= 19.9 {
                m.ended = true;
                m.full_combo = FullCombo::MarvelousFC;
            }
        });
        let now = TIMING.at(23.0);
        a.results(
            &mut audio,
            now,
            &ending("AAA", FullCombo::MarvelousFC, 0.99),
            &presets::sm5().grades,
            false,
        );
        written(
            &mut out,
            "1.3.2, 1.3.4 the play's end and the results' line",
            &a,
            &[121.6, 123.2, 125.6],
        );
    }

    // Section 1.2, "Decoding" (and 1.3.7): a line due before its sound is
    // decoded is not said (missing), the comment tried again once the
    // voice holds more; a line the pack lacks is not said (absent).
    {
        let mut audio = Fake::default();
        let v = tailed_voice(&[(Line::Ready, 1.0, 0.0)]);
        v.borrow_mut().expect([Line::CommentGood]);
        let mut a = Announcer::new(true, 0.5, None, TIMING, Some(1.0));
        a.set_voice(v.clone());
        play(&mut a, &mut audio, 0.0, 10.5, |_, _| {});
        v.borrow_mut().add(Line::CommentGood, 1.5);
        play(&mut a, &mut audio, 10.5, 11.0, |t, m| {
            m.ended = t >= 10.9;
        });
        written(
            &mut out,
            "1.2 a line not decoded yet, then said; one the pack lacks",
            &a,
            &[110.6],
        );
    }

    // Section 1.3.3: a battle stage's lines waiting and dropped.
    // - The combo reaches 100 at 15 (said; a priority-0 line).
    // - `battle survivors 2` (10) at 15.5: it WAITS for the combo line's
    //   voiced end, with no window (1.9 item 3: the code delays a battle
    //   line behind a combo line, its doc comment says never).
    // - `battle attack incoming` (30) at 17.2, its first shock showing at
    //   19: over `survivors 2` (strictly higher), both playing.
    // - `battle life critical` (20) at 17.5: OUTRANKED by the attack
    //   line speaking, dropped, never queued.
    // - `battle step up` at 17.8: waits for the attack line's voice to
    //   end, within its second (step_window).
    // - The combo reaches 200 at 20, a step due at 20.5 (registered
    //   ahead): dropped, a battle line due over it.
    // - `battle step up` at 25.2, behind the 300 combo line (said at 25)
    //   ending more than a second later: dropped.
    // - `battle attack incoming` at 26 behind that line, its first shock
    //   showing at 26.5: its deadline passes while it would wait,
    //   dropped.
    {
        let mut audio = Fake::default();
        let mut a = stage(&[
            (Line::Battle(Battle::StageBegin), 1.0, 0.0),
            (Line::HereWeGo, 1.0, 0.0),
            (Line::Combo(100), 2.0, 0.4),
            (Line::Combo(200), 1.0, 0.0),
            (Line::Combo(300), 2.0, 0.4),
            (Line::Battle(Battle::Survivors(2)), 1.6, 0.3),
            (Line::Battle(Battle::AttackIncoming), 1.5, 0.3),
            (Line::Battle(Battle::LifeCritical), 1.0, 0.0),
            (Line::Battle(Battle::StepUp), 1.0, 0.0),
        ]);
        stage_play(
            &mut a,
            &mut audio,
            0.0,
            27.0,
            |t, m| {
                m.combo = if t < 10.0 {
                    0
                } else {
                    ((t - 10.0) * 20.0) as u32
                }
            },
            |t, a, audio| {
                let now = TIMING.at(t);
                if on(t, 15.5) {
                    a.battle(audio, Battle::Survivors(2), now);
                }
                if on(t, 17.2) {
                    a.battle_by(audio, Battle::AttackIncoming, now, Some(TIMING.at(19.0)));
                }
                if on(t, 17.5) {
                    a.battle(audio, Battle::LifeCritical, now);
                }
                if on(t, 17.8) {
                    a.battle_patient(audio, Battle::StepUp, now);
                }
                if on(t, 19.0) {
                    a.battle_due(TIMING.at(20.5));
                }
                if on(t, 25.2) {
                    a.battle_patient(audio, Battle::StepUp, now);
                }
                if on(t, 26.0) {
                    a.battle_by(audio, Battle::AttackIncoming, now, Some(TIMING.at(26.5)));
                }
            },
        );
        written(
            &mut out,
            "1.3.3, 1.9 item 3 a stage's battle lines waiting and dropped",
            &a,
            &[115.6, 117.3, 117.9, 126.1],
        );
    }

    // Section 1.3.3, the play's end in a stage and the stage's results:
    // the full combo's line at once; cleared NOT said, the voice holding
    // every line the stage's results will say of its outcome
    // (`battle-voice-v3`); the room confirms the stage half a second
    // later: `battle stage won`, which waits for the full combo's line to
    // end (never over a priority-0 line).
    {
        let mut audio = Fake::default();
        let mut a = stage(&[
            (Line::FullCombo, 2.0, 0.5),
            (Line::Cleared, 1.0, 0.0),
            (Line::Battle(Battle::StageWon), 1.5, 0.3),
            (Line::Battle(Battle::StageDrawn), 1.5, 0.3),
            (Line::Battle(Battle::StageNotWon), 1.5, 0.3),
        ])
        .results_say(true, false);
        stage_play(
            &mut a,
            &mut audio,
            19.0,
            20.0,
            |t, m| {
                if t >= 19.9 {
                    m.ended = true;
                    m.full_combo = FullCombo::FC;
                }
            },
            |_, _, _| {},
        );
        a.stage_end(Some(Battle::StageWon));
        a.stage_results(&mut audio, TIMING.at(20.4), None);
        written(
            &mut out,
            "1.3.3 a stage's end and its results' outcome",
            &a,
            &[120.0, 121.6, 122.2],
        );
    }
    out
}

/// The traces against `golden.txt`; run three times over, the same.
#[test]
fn golden_traces_are_as_written() {
    let made = golden();
    assert_eq!(made, golden(), "the same each time");
    if std::env::var_os("DDI_TRACE_WRITE").is_some() {
        let path = format!(
            "{}/src/announcer/tests/golden.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::write(&path, &made).unwrap_or_else(|e| panic!("{path}: {e}"));
        eprintln!("{path} written: read its diff");
        return;
    }
    let kept = include_str!("golden.txt").replace("\r\n", "\n");
    if made != kept {
        for (i, (m, k)) in made.lines().zip(kept.lines()).enumerate() {
            if m != k {
                eprintln!("golden.txt:{}\n  written: {k}\n  now:     {m}", i + 1);
            }
        }
        panic!("a golden trace moved (above): see this module's header");
    }
}
