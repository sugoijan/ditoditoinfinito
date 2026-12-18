//! Round S9 (plan `announcer-revamp`, 2.14 item 28, decided by the
//! maintainer 2026-12-18): Rough's remark said once a rough stretch, in
//! the real session over scripted plays, with a made-up voice that has
//! the line ([`with_rough`]) or not ([`made_up_voice`]).

use std::collections::BTreeMap;

use super::*;
use crate::announcer::trace::{Entry, Reason, Step};

/// [`made_up_voice`] with Rough's remark too: two takes, as its others.
fn with_rough() -> crate::announcer::SharedVoice<f64> {
    let v = made_up_voice();
    {
        let mut b = v.borrow_mut();
        let line = Line::Remark(Remark::Rough);
        b.expect([line]);
        for k in 0..2u8 {
            let path = format!("en/{}/{k}.mp3", line.folder());
            let take = crate::announcer::TakeId::of(&path, &[0xaa, k]);
            b.add_take(line, take, 1.1 + 0.1 * f64::from(k), 0.2);
        }
    }
    v
}

/// A play of `song`'s `difficulty` chart pressed by `profile` from
/// `seed` with `voice`, as the game plays it under DDI: every trace
/// entry kept as it goes, the settled form's changes (song second,
/// settled form, stretch), the session at its end.
struct Played {
    session: PlaySession<FakeAudio, FakeInputs>,
    entries: BTreeMap<usize, Entry>,
    settled: Vec<(f64, Option<Form>, u32)>,
}

fn played(
    song: &str,
    difficulty: ddi_chart::Difficulty,
    profile: Profile,
    seed: u64,
    voice: crate::announcer::SharedVoice<f64>,
) -> Played {
    let song = bundled(song);
    let chart = chart_of(&song, difficulty);
    let settings = settings();
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(&settings, false, None);
    config.seed = 7;
    let mut s = PlaySession::start(
        &song,
        chart,
        &settings,
        config,
        FakeAudio::new(&clock, 0.0),
        1000.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    s.set_voice(voice);
    s.announcer.keep_log();
    let host = 200.0;
    let lead = host - s.player.clock().song_time_at_host(HostTime(host));
    for p in script(&s.player, profile, seed) {
        let key = KEYS[usize::from(p.lane) % 4];
        s.inputs.key(p.down + lead, key, true);
        s.inputs.key(p.up + lead, key, false);
    }
    let mut entries = BTreeMap::new();
    let mut settled: Vec<(f64, Option<Form>, u32)> = Vec::new();
    let start = *clock.borrow();
    let mut frame = 0u64;
    loop {
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        let (_, event) = s.tick(HostTime(now));
        frame += 1;
        if let Some(e) = s.announcer.evaluation.as_ref() {
            let at = (e.watch().settled(), e.stretch());
            if settled.last().is_none_or(|&(_, f, n)| (f, n) != at) {
                settled.push((s.player.judge_time(HostTime(now)), at.0, at.1));
            }
        }
        if frame.is_multiple_of(30) || event.is_some() {
            for e in s.announcer_trace().entries() {
                entries.insert(e.id, e.clone());
            }
        }
        if event.is_some() {
            break;
        }
        assert!(now - start < 600.0, "no end");
    }
    Played {
        session: s,
        entries,
        settled,
    }
}

impl Played {
    /// The entries of a rough remark.
    fn roughs(&self) -> Vec<&Entry> {
        self.entries
            .values()
            .filter(|e| e.kind == "gameplay remark rough")
            .collect()
    }

    /// The rough remarks said, by their stretch.
    fn roughs_said(&self) -> Vec<Option<u32>> {
        self.roughs()
            .into_iter()
            .filter(|e| e.fate.said())
            .map(|e| e.subject)
            .collect()
    }

    /// The rough remarks dropped as said already in their stretch.
    fn already_said(&self) -> Vec<&Entry> {
        self.roughs()
            .into_iter()
            .filter(|e| matches!(e.dropped(), Some(Reason::SaidThisStretch { .. })))
            .collect()
    }

    /// The stretches of Rough the play went through.
    fn rough_stretches(&self) -> Vec<u32> {
        let mut out: Vec<u32> = self
            .settled
            .iter()
            .filter(|(_, f, _)| *f == Some(Form::Rough))
            .map(|&(_, _, n)| n)
            .collect();
        out.dedup();
        out
    }

    fn report(&self) -> String {
        let roughs: Vec<String> = self.roughs().iter().map(|e| e.words()).collect();
        format!("settled {:?}\nroughs:\n{}", self.settled, roughs.join("\n"))
    }
}

/// One rough stretch from the chart's first fifth to its end:
/// beatucada's Medium chart, pressed well, then off and missing.
fn one_long_stretch(voice: crate::announcer::SharedVoice<f64>) -> Played {
    played(
        "beatucada",
        ddi_chart::Difficulty::Medium,
        |p, _| {
            if p < 0.15 {
                Hit::new(10.0, 0.0)
            } else {
                Hit::new(75.0, 0.06)
            }
        },
        0x5901,
        voice,
    )
}

/// Two rough stretches with Even (and Strong) settled between them:
/// into-my-dream's Medium chart, off and missing at its start and end.
fn two_stretches(voice: crate::announcer::SharedVoice<f64>) -> Played {
    played(
        "into-my-dream",
        ddi_chart::Difficulty::Medium,
        |p, _| {
            if !(0.35..=0.62).contains(&p) {
                Hit::new(75.0, 0.06)
            } else {
                Hit::new(15.0, 0.0)
            }
        },
        0x5901,
        voice,
    )
}

/// The game's rules without the rule of round S9 (Rough's remark said
/// once a stretch), as they were before it.
fn rules_before() -> &'static ddi_voice_director::Rules {
    let mut r = crate::announcer::rules().clone();
    for k in &mut r.kinds {
        k.tags
            .retain(|t| *t != ddi_voice_director::Tag::OnceAStretch);
    }
    Box::leak(Box::new(r))
}

/// A long rough stretch, long enough for three remarks by the spacing
/// (20 s from one to the next of the same state), says its remark once;
/// the next raised in it is dropped as already said, and none is raised
/// again in it after that.
#[test]
fn a_long_rough_stretch_says_its_remark_once() {
    let p = one_long_stretch(with_rough());
    assert_eq!(p.rough_stretches().len(), 1, "{}", p.report());
    let stretch = p.rough_stretches()[0];
    let (from, to) = (
        p.settled
            .iter()
            .find(|s| s.2 == stretch)
            .map(|s| s.0)
            .unwrap(),
        p.settled.last().map(|s| s.0).unwrap(),
    );
    let between = crate::announcer::rules().spacing.between;
    assert!(to - from > 2.0 * between + 5.0, "{from} to {to}");
    assert_eq!(p.roughs_said(), [Some(stretch)], "{}", p.report());
    let again = p.already_said();
    assert_eq!(again.len(), 1, "{}", p.report());
    assert!(again[0].words().contains("already said this stretch"));
    // As it was before the rule: said again and again.
    let before = crate::announcer::with_rules(rules_before(), || one_long_stretch(with_rough()));
    assert!(before.roughs().iter().filter(|e| e.fate.said()).count() >= 3);
}

/// Two rough stretches with another band settled between them say the
/// remark twice, once in each.
#[test]
fn two_rough_stretches_say_it_twice() {
    let p = two_stretches(with_rough());
    let stretches = p.rough_stretches();
    assert_eq!(stretches.len(), 2, "{}", p.report());
    assert!(
        p.settled
            .iter()
            .any(|&(_, f, n)| f == Some(Form::Even) && n > stretches[0] && n < stretches[1]),
        "{:?}",
        p.settled
    );
    assert_eq!(
        p.roughs_said(),
        stretches.iter().map(|&n| Some(n)).collect::<Vec<_>>(),
        "{}",
        p.report()
    );
    assert_eq!(p.already_said().len(), 2, "{}", p.report());
    let before = crate::announcer::with_rules(rules_before(), || two_stretches(with_rough()));
    assert!(before.roughs().iter().filter(|e| e.fate.said()).count() > 2);
}

/// A voice without Rough's remark hears nothing of the rule: every line
/// said, its take and its time, and every moment raised, as before the
/// rule (but the rough remark's stretch, which its moment now names);
/// nothing held back or dropped for a rough remark never said.
#[test]
fn a_voice_without_the_rough_line_says_what_it_said() {
    for play in [one_long_stretch, two_stretches] {
        let now = play(made_up_voice());
        let before = crate::announcer::with_rules(rules_before(), || play(made_up_voice()));
        assert!(!now.roughs().is_empty());
        assert!(now.roughs().iter().all(|e| !e.fate.said()));
        assert!(now.already_said().is_empty());
        let (a, b) = (
            now.session.announcer_log().unwrap(),
            before.session.announcer_log().unwrap(),
        );
        assert_eq!(a.lines, b.lines);
        let moments = |l: &crate::announcer::AnnouncerLog| -> Vec<_> {
            l.moments
                .iter()
                .map(|m| crate::announcer::log::LogMoment {
                    subject: m.subject.filter(|_| m.kind != "remark_rough"),
                    ..m.clone()
                })
                .collect()
        };
        assert_eq!(moments(&a), moments(&b));
        assert!(
            a.moments
                .iter()
                .filter(|m| m.kind == "remark_rough")
                .all(|m| m.subject.is_some())
        );
        let steps = |p: &Played| -> Vec<(usize, String, Vec<Step>)> {
            p.entries
                .values()
                .map(|e| (e.id, e.kind.clone(), e.steps.clone()))
                .collect()
        };
        assert_eq!(steps(&now), steps(&before));
    }
}

/// The rough remark is bad news: no retort ever answers it (the retort
/// answers praise alone), though mistakes come while it is said.
#[test]
fn no_retort_follows_the_rough_remark() {
    let mut under = 0;
    for p in [one_long_stretch(with_rough()), two_stretches(with_rough())] {
        let spans: Vec<(f64, f64)> = p
            .roughs()
            .iter()
            .filter_map(|e| {
                e.steps.iter().find_map(|s| match s {
                    Step::Said { at, sound_end, .. } => Some((*at, *sound_end)),
                    _ => None,
                })
            })
            .collect();
        assert!(!spans.is_empty());
        for e in p.roughs() {
            assert_eq!(e.sense, Some(ddi_voice_director::Sense::BadNews));
            assert!(!e.steps.iter().any(|s| matches!(s, Step::Cut { .. })));
        }
        let retorts: Vec<f64> = p
            .entries
            .values()
            .filter(|e| e.kind == "gameplay retort")
            .map(|e| e.at)
            .collect();
        for (from, to) in &spans {
            assert!(
                retorts.iter().all(|t| t < from || t > to),
                "a retort over the rough remark {from}..{to}: {retorts:?}"
            );
        }
        // Mistakes came while one was said, and the voice has the retort.
        under += p
            .entries
            .values()
            .filter(|e| e.kind == "mistake" || e.kind == "gameplay combo stopped")
            .filter(|e| spans.iter().any(|(from, to)| (*from..=*to).contains(&e.at)))
            .count();
    }
    assert!(under > 0);
    assert!(crate::announcer::speaks(Line::Retort));
}
