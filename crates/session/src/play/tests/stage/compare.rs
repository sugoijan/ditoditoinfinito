//! The life's comments and the evaluation's remarks, side by side on the
//! same plays (plan `announcer-revamp`, section 2.6, O14: owed before
//! step 4, round S4a; since round S4b the game's own under DDI).
//!
//! Each play is pressed from a generated script (a fixed seed, a profile
//! of how well each note is hit) and run twice through the real session
//! and director, the same presses each time: once with the comments read
//! from the life, as the game had them under DDI before round S4b
//! (`comment hot` at full life, `comment good` below it, `comment danger`
//! in danger: the session's evaluation taken away), and once as the game
//! is, the evaluation ([`ddi_voice_director::EvaluationWatch`], fixed
//! bands) choosing the remark ([`crate::announcer::evaluation`]): Strong
//! `remark strong`, On fire `remark on fire`, Even `remark even` (each
//! `comment hot` or `good` where the voice lacks it), danger still the
//! life's; Rough `remark rough`, which no bundled voice has: not said,
//! and in place of a remark held back (2.14 item 28, decided 2026-12-18).
//! A remark is said only where the last ended bar agrees with the form,
//! else it waits (item 30). The S2d spacing holds for both.
//!
//! [`the_evaluation_chooses_only_the_comment`] checks what the comparison
//! rests on, on a short play with a made-up voice. The comparison itself,
//! over nine plays with the built-in English voice's real takes, is
//! written for the maintainer's page and listening files by
//! [`compare_today_and_the_evaluation`] (ignored; `DDI_S4A_OUT=<file>
//! cargo test -p ddi-session --lib compare_today -- --ignored`).

use super::*;
use crate::announcer::evaluation::{bar_at, points_of, remark_line};
use ddi_engine::judge::{JudgeEvent, JudgeEventKind};
use ddi_engine::player::Player;
use ddi_library::announcer::{Line, Remark};
use ddi_voice_director::{Evaluation, EvaluationPoint, EvaluationWatch, Form, Judged};

/// The lanes' keys of a four-lane chart.
const KEYS: [&str; 4] = ["ArrowLeft", "ArrowDown", "ArrowUp", "ArrowRight"];

/// One sample of the play for the page.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    t: f64,
    life: f64,
    accuracy: Option<f64>,
    trend: Option<f64>,
    form: Option<Form>,
}

/// What the evaluation saw of a play: fed each frame's judgments by the
/// announcer's hook, the comment it chose kept.
#[derive(Debug)]
struct Seen {
    watch: EvaluationWatch,
    points: Vec<EvaluationPoint>,
    samples: Vec<Sample>,
    next_sample: f64,
    /// Every judgment's points and most, summed.
    sums: (i64, i64),
    /// Each judgment's kind, points and most.
    each: Vec<String>,
    /// The remark due at each frame it changed (none: it waits, or no
    /// form yet): song second, line.
    chosen: Vec<(f64, Option<Line>)>,
}

impl Seen {
    fn new() -> Seen {
        Seen {
            watch: EvaluationWatch::new(&Evaluation::default()),
            points: Vec::new(),
            samples: Vec::new(),
            next_sample: f64::NEG_INFINITY,
            sums: (0, 0),
            each: Vec::new(),
            chosen: Vec::new(),
        }
    }

    /// A frame: its judgments, judged to song second `t`.
    fn frame(&mut self, player: &Player, events: &[JudgeEvent], t: f64) {
        for ev in events {
            let (points, most) = points_of(player, ev);
            self.each.push(format!("{:?} {points} {most}", ev.kind));
            if points == 0 && most == 0 {
                continue;
            }
            self.sums.0 += points;
            self.sums.1 += most;
            let j = Judged {
                at: ev.song_time,
                bar: bar_at(player, ev.song_time),
                points,
                most,
            };
            self.points.extend(self.watch.judged(&j));
        }
        self.points
            .extend(self.watch.close_before(bar_at(player, t), t));
        if t >= self.next_sample {
            self.samples.push(Sample {
                t,
                life: f64::from(player.ruleset().gauge.life()),
                accuracy: self.watch.accuracy(),
                trend: self.watch.trend(),
                form: self.watch.form(),
            });
            self.next_sample = (t / SAMPLE).floor() * SAMPLE + SAMPLE;
        }
        let line = self.watch.settled().map(remark_line);
        if self.chosen.last().is_none_or(|&(_, l)| l != line) {
            self.chosen.push((t, line));
        }
    }
}

/// Seconds between the page's samples.
const SAMPLE: f64 = 0.25;

/// A deterministic generator (SplitMix64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Normal, mean 0, deviation 1 (Box–Muller).
    fn normal(&mut self) -> f64 {
        let u = self.unit().max(1e-12);
        let v = self.unit();
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

/// How a note is hit: the press's deviation from the note (seconds, a
/// normal's), the chance it is missed, the most a press is off (a full
/// combo's player never strays past it), the chance a hold is let go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hit {
    deviation: f64,
    miss: f64,
    most: f64,
    drop: f64,
}

impl Hit {
    const fn new(deviation_ms: f64, miss: f64) -> Hit {
        Hit {
            deviation: deviation_ms / 1000.0,
            miss,
            most: f64::INFINITY,
            drop: miss,
        }
    }
}

/// How a generated player plays a chart: the hit at `progress` (0 at the
/// first note, 1 at the last) for a note in a dense stretch or not.
type Profile = fn(progress: f64, dense: bool) -> Hit;

/// One of the plays compared.
struct Plan {
    /// Its name on the page.
    name: &'static str,
    /// What it is meant to be, in plain words.
    about: &'static str,
    song: &'static str,
    difficulty: ddi_chart::Difficulty,
    seed: u64,
    profile: Profile,
}

/// The plays (the brief's nine), on the four bundled songs.
fn plans() -> Vec<Plan> {
    use ddi_chart::Difficulty as D;
    vec![
        Plan {
            name: "near-perfect",
            about: "near perfect",
            song: "beatucada",
            difficulty: D::Hard,
            seed: 0x5401,
            profile: |_, _| Hit::new(6.0, 0.0),
        },
        Plan {
            name: "steady-good",
            about: "steady and good",
            song: "into-my-dream",
            difficulty: D::Medium,
            seed: 0x5402,
            profile: |_, _| Hit::new(20.0, 0.002),
        },
        Plan {
            name: "steady-middling",
            about: "steady and middling, with full life",
            song: "some-things-must",
            difficulty: D::Medium,
            seed: 0x5403,
            profile: |_, _| Hit::new(44.0, 0.004),
        },
        Plan {
            name: "weak-surviving",
            about: "weak but surviving",
            song: "sweeteners",
            difficulty: D::Medium,
            seed: 0x5404,
            profile: |_, _| Hit::new(60.0, 0.035),
        },
        Plan {
            name: "bad-start-recovers",
            about: "starts badly and recovers",
            song: "into-my-dream",
            difficulty: D::Hard,
            seed: 0x5405,
            profile: |p, _| {
                if p < 0.35 {
                    Hit::new(70.0, 0.06)
                } else {
                    Hit::new(14.0, 0.002)
                }
            },
        },
        Plan {
            name: "good-start-falls-apart",
            about: "starts well and falls apart",
            song: "some-things-must",
            difficulty: D::Hard,
            seed: 0x5406,
            profile: |p, _| {
                if p < 0.5 {
                    Hit::new(12.0, 0.001)
                } else {
                    Hit::new(65.0, 0.05)
                }
            },
        },
        Plan {
            name: "uneven",
            about: "uneven: good on the easy parts, bad on the dense ones",
            song: "sweeteners",
            difficulty: D::Hard,
            seed: 0x5407,
            profile: |_, dense| {
                if dense {
                    Hit::new(70.0, 0.07)
                } else {
                    Hit::new(12.0, 0.001)
                }
            },
        },
        Plan {
            name: "full-combo-middling",
            about: "a full combo at middling accuracy",
            song: "beatucada",
            difficulty: D::Medium,
            seed: 0x5408,
            profile: |_, _| Hit {
                most: 0.085,
                ..Hit::new(48.0, 0.0)
            },
        },
        Plan {
            name: "fail",
            about: "a fail: steady for a while, then lost",
            song: "into-my-dream",
            difficulty: D::Challenge,
            seed: 0x5409,
            profile: |p, _| {
                if p < 0.45 {
                    Hit::new(35.0, 0.01)
                } else {
                    Hit::new(95.0, 0.3)
                }
            },
        },
    ]
}

/// One scripted press: song seconds down and up, its lane.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    down: f64,
    up: f64,
    lane: u8,
}

/// Presses for `player`'s notes by `profile` from `seed`: each tap-like
/// note pressed off by the profile's deviation (or not at all), holds held
/// to their end (or let go part-way), rolls tapped again every 0.12 s, a
/// note's press never before the lane's last; every press let go before
/// the lane's next press or mine, as the autoplayer does.
fn script(player: &Player, profile: Profile, seed: u64) -> Vec<Press> {
    use ddi_chart::NoteKind;
    let notes = player.judge().notes();
    let mut steps: Vec<&ddi_engine::judge::JudgedNote> = notes
        .iter()
        .filter(|n| n.judgeable && n.note.kind.is_tap_like())
        .collect();
    steps.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    let times: Vec<f64> = steps.iter().map(|n| n.seconds).collect();
    let (first, last) = match (times.first(), times.last()) {
        (Some(&a), Some(&b)) => (a, b),
        _ => return Vec::new(),
    };
    // A note's stretch is dense where the notes within two seconds of it
    // come at least 1.25 times as often as the chart's median stretch.
    let around = |t: f64| {
        let lo = times.partition_point(|&s| s < t - 2.0);
        let hi = times.partition_point(|&s| s <= t + 2.0);
        hi - lo
    };
    let mut counts: Vec<usize> = times.iter().map(|&t| around(t)).collect();
    counts.sort_unstable();
    let median = counts[counts.len() / 2] as f64;
    let mines: Vec<(u8, f64)> = notes
        .iter()
        .filter(|n| n.judgeable && matches!(n.note.kind, NoteKind::Mine | NoteKind::Shock))
        .map(|n| (n.note.lane, n.seconds))
        .collect();
    let mut rng = Rng(seed);
    let mut out: Vec<Press> = Vec::new();
    let mut last_down = [f64::NEG_INFINITY; 16];
    for n in steps {
        let t = n.seconds;
        let lane = n.note.lane;
        let progress = if last > first {
            (t - first) / (last - first)
        } else {
            0.0
        };
        let hit = profile(progress, around(t) as f64 >= 1.25 * median);
        // Drawn alike for every note, so that a profile's change at one
        // note moves no other's draws.
        let (missed, off, dropped, at) = (
            rng.unit() < hit.miss,
            (rng.normal() * hit.deviation).clamp(-hit.most, hit.most),
            rng.unit() < hit.drop,
            rng.unit(),
        );
        if missed {
            continue;
        }
        let slot = &mut last_down[usize::from(lane) % 16];
        let down = (t + off).max(*slot + 0.03);
        *slot = down;
        let mut push = |down: f64, up: f64| out.push(Press { down, up, lane });
        match n.note.kind {
            NoteKind::Lift => push(down - 0.05, down),
            NoteKind::HoldHead { .. } => {
                let end = if dropped {
                    t + (n.end_seconds - t) * at
                } else {
                    n.end_seconds + 0.02
                };
                push(down, end.max(down + 0.04));
            }
            NoteKind::RollHead { .. } => {
                push(down, down + 0.04);
                let mut k = down + 0.12;
                while k < n.end_seconds {
                    push(k, k + 0.04);
                    k += 0.12;
                }
            }
            _ => push(down, down + 0.06),
        }
    }
    out.sort_by(|a, b| a.down.total_cmp(&b.down));
    for i in 0..out.len() {
        let Press { down, lane, .. } = out[i];
        let next_down = out[i + 1..]
            .iter()
            .find(|p| p.lane == lane)
            .map_or(f64::INFINITY, |p| p.down);
        let next_mine = mines
            .iter()
            .filter(|&&(l, m)| l == lane && m > down)
            .map(|&(_, m)| m)
            .fold(f64::INFINITY, f64::min);
        let limit = next_down.min(next_mine);
        let up = &mut out[i].up;
        if *up > limit - 0.002 {
            *up = (limit - 0.002).max(down + (limit - down) / 2.0);
        }
    }
    out
}

/// A chart of `song` by layout and difficulty.
fn chart_of(song: &Song, difficulty: ddi_chart::Difficulty) -> usize {
    song.charts
        .iter()
        .position(|c| c.layout == "dance-single" && c.difficulty == difficulty)
        .unwrap_or_else(|| panic!("no dance-single {difficulty:?}"))
}

/// The settings of every play: DDI as a new player has it, the voice on.
fn settings() -> Settings {
    Settings {
        announcer: Some("bundled:clank".into()),
        volume: 0.5,
        announcer_volume: 1.0,
        ..Settings::default()
    }
}

/// One side of a play: the session at its end, what the evaluation saw
/// (where it chose the remark), the presses' song seconds' host offset.
struct Side {
    session: PlaySession<FakeAudio, FakeInputs>,
    seen: Option<Rc<RefCell<Seen>>>,
    end: SessionEvent,
    /// The host second less the song second (constant: rate 1).
    lead: f64,
    /// The music's position at song second 0, seconds.
    music_zero: f64,
}

/// `song`'s chart `chart` pressed by `profile` from `seed`, with `voice`;
/// the evaluation choosing the remark where `evaluated` (as the game
/// does under DDI), else the life's comments as before round S4b.
fn play_side(
    song: &Song,
    chart: usize,
    profile: Profile,
    seed: u64,
    voice: crate::announcer::SharedVoice<f64>,
    evaluated: bool,
) -> Side {
    play_under(song, chart, profile, seed, voice, evaluated, &settings())
}

/// `song`'s chart `chart` started as the comparisons play it, under
/// `settings` (the session's seed 7, its config then `edit`ed), with
/// `voice`, and pressed by `profile` from `seed` (the presses queued, no
/// frame run yet): the session, its clock, and the host second less the
/// song second. Each caller runs its own frames.
fn scripted(
    song: &Song,
    chart: usize,
    settings: &Settings,
    edit: impl FnOnce(&mut SessionConfig),
    voice: crate::announcer::SharedVoice<f64>,
    profile: Profile,
    seed: u64,
) -> (PlaySession<FakeAudio, FakeInputs>, Clock, f64) {
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(settings, false, None);
    config.seed = 7;
    edit(&mut config);
    let mut s = PlaySession::start(
        song,
        chart,
        settings,
        config,
        FakeAudio::new(&clock, 0.0),
        1000.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    s.set_voice(voice);
    let host = 200.0;
    let lead = host - s.player.clock().song_time_at_host(HostTime(host));
    for p in script(&s.player, profile, seed) {
        let key = KEYS[usize::from(p.lane) % 4];
        s.inputs.key(p.down + lead, key, true);
        s.inputs.key(p.up + lead, key, false);
    }
    (s, clock, lead)
}

/// [`play_side`] under `settings`' rules.
fn play_under(
    song: &Song,
    chart: usize,
    profile: Profile,
    seed: u64,
    voice: crate::announcer::SharedVoice<f64>,
    evaluated: bool,
    settings: &Settings,
) -> Side {
    let (mut s, clock, lead) = scripted(song, chart, settings, |_| {}, voice, profile, seed);
    s.announcer.keep_log();
    assert_eq!(
        s.announcer.evaluation.is_some(),
        settings.ruleset == ddi_engine::rules::ddi::ID,
        "the game's under DDI alone"
    );
    if !evaluated {
        s.announcer.evaluation = None;
    }
    let seen = evaluated.then(|| Rc::new(RefCell::new(Seen::new())));
    if let Some(seen) = &seen {
        let seen = seen.clone();
        s.announcer.observe = Some(Box::new(move |player, events, t| {
            seen.borrow_mut().frame(player, events, t)
        }));
    }
    // The music's position at song second 0: it was asked to start at
    // context second `at` from `offset`; a context second is the host's
    // plus the fake's epoch.
    let (at, offset, _) = s.audio().played[0];
    let music_zero = offset + (lead + EPOCH) - at;
    let end = run(&mut s, &clock, 60.0, 600.0).expect("the play ends");
    Side {
        session: s,
        seen,
        end,
        lead,
        music_zero,
    }
}

/// A made-up voice: every line a play says, each two takes of lengths of
/// their own, Rough's left out (as no bundled voice has it).
fn made_up_voice() -> crate::announcer::SharedVoice<f64> {
    voice_where(|_| true)
}

/// [`made_up_voice`]'s lines that `keep` keeps.
fn voice_where(keep: fn(Line) -> bool) -> crate::announcer::SharedVoice<f64> {
    let mut v = crate::announcer::Voice::default();
    for (i, line) in Line::all()
        .into_iter()
        .filter(|l| crate::announcer::speaks(*l) && *l != Line::Remark(Remark::Rough))
        .chain([Line::Combo(100), Line::Combo(200), Line::Combo(300)])
        .enumerate()
    {
        if !keep(line) {
            continue;
        }
        v.expect([line]);
        for k in 0..2 {
            let path = format!("en/{}/{k}.mp3", line.folder());
            let take = crate::announcer::TakeId::of(&path, &[i as u8, k]);
            v.add_take(line, take, 0.8 + 0.01 * i as f64 + 0.1 * f64::from(k), 0.2);
        }
    }
    v.set_made(crate::announcer::Made::Play {
        id: "bundled:clank".into(),
        choice: "en".into(),
        seed: 0x54a,
    });
    Rc::new(RefCell::new(v))
}

/// A line said in play: its start, the moment's kind, its folder.
fn said(s: &PlaySession<FakeAudio, FakeInputs>) -> Vec<(f64, String, String)> {
    let log = s.announcer_log().expect("a log");
    log.lines
        .iter()
        .map(|l| {
            (
                l.start,
                log.moments[l.moment as usize].kind.clone(),
                l.line.clone(),
            )
        })
        .collect()
}

/// What the comparison rests on, on a middling play of beatucada's
/// Medium chart: the same presses judge alike on both sides; the
/// evaluation's points are DDI's; its remarks follow its form where the
/// last bar agrees with it (nothing said while Rough, while they differ,
/// or before a form) while the life's comments follow the life; every
/// other line's rules are the director's on both.
#[test]
fn the_evaluation_chooses_only_the_comment() {
    let song = bundled("beatucada");
    let chart = chart_of(&song, ddi_chart::Difficulty::Medium);
    let profile: Profile = |p, _| {
        if p < 0.5 {
            Hit::new(10.0, 0.0)
        } else {
            Hit::new(55.0, 0.02)
        }
    };
    let today = play_side(&song, chart, profile, 0x54a1, made_up_voice(), false);
    let eval = play_side(&song, chart, profile, 0x54a1, made_up_voice(), true);
    // The script is the seed's alone.
    assert_eq!(
        script(&today.session.player, profile, 0x54a1),
        script(&eval.session.player, profile, 0x54a1)
    );
    let results = |e: &SessionEvent| match e {
        SessionEvent::Finished { results, facts, .. } => {
            (format!("{results:?}"), format!("{:?}", facts.log))
        }
        _ => panic!("not finished"),
    };
    let (a, b) = (results(&today.end), results(&eval.end));
    assert_eq!(a, b, "the same presses judge alike");
    let p = &eval.session.player;
    let tally = p.tally();
    assert!(
        tally.taps[0] > 0 && tally.taps[2..].iter().any(|&n| n > 0),
        "{tally:?}"
    );
    // The evaluation's sums are DDI's points and most.
    let seen = eval.seen.as_ref().unwrap().borrow();
    let ddi = p.results_brief().score.ddi.expect("DDI's score");
    assert_eq!(seen.sums, (ddi.points, ddi.most));
    // Each judgment's points and most as pinned (cleanup 7: DDI's points
    // asked of the engine).
    let each = seen.each.join("\n");
    let hash = ddi_voice_director::log::TakeId::of("", each.as_bytes()).hash;
    assert_eq!(
        (seen.each.len(), format!("{hash:032x}")),
        (246, "3594d994ac9a0add7d9f67389d031fa4".to_string()),
        "{each}"
    );
    // And every kind of judgment, of no note, of a tap and of a hold
    // (its head missed, held, let go half way).
    let notes = p.judge().notes();
    let tap = notes.iter().position(|n| !n.note.kind.is_long());
    let hold = notes.iter().position(|n| n.note.kind.is_long());
    assert!(tap.is_some() && hold.is_some());
    let mut kinds: Vec<JudgeEventKind> = ddi_engine::rules::Judgement::ALL
        .into_iter()
        .map(|j| JudgeEventKind::Tap(j, 0.0))
        .collect();
    kinds.extend([
        JudgeEventKind::Held,
        JudgeEventKind::LetGo,
        JudgeEventKind::HitMine,
        JudgeEventKind::AvoidShock,
        JudgeEventKind::HitShock,
        JudgeEventKind::Boo,
        JudgeEventKind::Checkpoint {
            held: 1,
            missed: 1,
            lanes: 3,
        },
    ]);
    let mut every = Vec::new();
    for note_index in [None, tap, hold] {
        for &kind in &kinds {
            let song_time = note_index.map_or(0.0, |i| {
                let n = &notes[i];
                (n.seconds + n.end_seconds) / 2.0
            });
            let ev = JudgeEvent {
                note_index,
                lane: 0,
                tick: ddi_chart::Tick::ZERO,
                kind,
                song_time,
            };
            every.push(format!("{note_index:?} {kind:?} {:?}", points_of(p, &ev)));
        }
    }
    let every = every.join("\n");
    let hash = ddi_voice_director::log::TakeId::of("", every.as_bytes()).hash;
    assert_eq!(
        format!("{hash:032x}"),
        "07010d75e439e1091024d873a5143a29",
        "{every}"
    );
    // Its form moved: On fire or Strong at first, lower once it fell
    // apart.
    let forms: Vec<Option<Form>> = seen.points.iter().map(|q| q.form).collect();
    assert!(forms.contains(&Some(Form::OnFire)) || forms.contains(&Some(Form::Strong)));
    assert!(
        forms
            .iter()
            .any(|f| matches!(f, Some(Form::Even | Form::Rough))),
        "{forms:?}"
    );
    // Its remarks are its settled form's at the frame they were raised.
    let log = eval.session.announcer_log().unwrap();
    let chosen_at = |t: f64| {
        seen.chosen
            .iter()
            .take_while(|&&(at, _)| at <= t + 1e-9)
            .last()
            .and_then(|&(_, l)| l)
    };
    let mut comments = 0;
    for m in &log.moments {
        assert!(
            !matches!(m.kind.as_str(), "comment_hot" | "comment_good" | "oni"),
            "{m:?}"
        );
        let line = match m.kind.as_str() {
            "remark_rough" => Line::Remark(Remark::Rough),
            "remark_even" => Line::Remark(Remark::Even),
            "remark_strong" => Line::Remark(Remark::Strong),
            "remark_on_fire" => Line::Remark(Remark::OnFire),
            _ => continue,
        };
        comments += 1;
        // Raised a frame's look-ahead after the frame's song second.
        assert!(
            [m.at, m.at - 0.1]
                .into_iter()
                .any(|t| chosen_at(t) == Some(line)),
            "{} at {:.2}: {:?}",
            m.kind,
            m.at,
            seen.chosen
        );
    }
    assert!(comments > 0);
    // Rough is never said (the made-up voice has no line for it; once a
    // stretch where a voice has it: `compare::rough`).
    assert!(
        said(&eval.session)
            .iter()
            .all(|(_, kind, _)| kind != "remark_rough")
    );
    // Today's hot comments come at full life, as the game has them.
    for (t, kind, _) in said(&today.session) {
        if kind == "comment_hot" {
            let life = today.session.player.life_at(t);
            assert!(life >= 0.999, "hot at {t:.2} with life {life}");
        }
    }
    // Every line other than a comment is raised alike on both sides
    // (whether it is said may differ: a comment said holds the voice).
    let raised = |s: &PlaySession<FakeAudio, FakeInputs>| {
        let log = s.announcer_log().unwrap();
        log.moments
            .iter()
            .filter(|m| {
                !matches!(m.kind.as_str(), "comment_hot" | "comment_good" | "oni")
                    && !m.kind.starts_with("remark_")
            })
            .map(|m| (m.kind.clone(), m.line.clone(), (m.at * 1e3).round() as i64))
            .collect::<Vec<_>>()
    };
    let (ra, rb) = (raised(&today.session), raised(&eval.session));
    let marker = |k: &str| crate::announcer::moments::is_marker(k);
    let plain = |r: &[(String, Option<String>, i64)]| {
        r.iter()
            .filter(|(k, ..)| !marker(k) && k != "retort" && k != "mistake")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(plain(&ra), plain(&rb));
    assert!(today.lead > 0.0 && today.music_zero.is_finite());
}

/// The kinds of the remarks and comments said in `s`'s play, each with
/// the folder said for it.
fn remarks_said(s: &PlaySession<FakeAudio, FakeInputs>) -> Vec<(String, String)> {
    said(s)
        .into_iter()
        .filter(|(_, kind, _)| {
            kind.starts_with("remark_") || matches!(kind.as_str(), "comment_hot" | "comment_good")
        })
        .map(|(_, kind, line)| (kind, line))
        .collect()
}

/// A voice of StepMania's own lines alone (no line of ours: no remarks).
fn stepmania_voice() -> crate::announcer::SharedVoice<f64> {
    voice_where(|l| l.origin() == ddi_library::announcer::Origin::StepMania)
}

/// Round S4b (the switch, O14, 2.14 items 28 to 31): under DDI a play of
/// one's own says the evaluation's remarks, never the life's hot and good
/// comments; a pack without the remarks' folders says `comment hot` for
/// Strong and On fire and `comment good` for Even (O2's chains); Rough
/// says nothing; another ruleset says the life's comments as before, and
/// tells the director nothing of the evaluation.
#[test]
fn under_ddi_the_remarks_are_the_evaluation_s() {
    let song = bundled("beatucada");
    let chart = chart_of(&song, ddi_chart::Difficulty::Medium);
    // Good, then falling apart.
    let profile: Profile = |p, _| {
        if p < 0.4 {
            Hit::new(10.0, 0.0)
        } else if p < 0.7 {
            Hit::new(45.0, 0.01)
        } else {
            Hit::new(70.0, 0.08)
        }
    };
    let ours = play_side(&song, chart, profile, 0x54b1, made_up_voice(), true);
    let said = remarks_said(&ours.session);
    assert!(!said.is_empty());
    for (kind, line) in &said {
        let form = kind.strip_prefix("remark_").expect(kind);
        assert_eq!(*line, format!("gameplay remark {}", form.replace('_', " ")));
    }
    assert!(said.iter().any(|(k, _)| k == "remark_even"), "{said:?}");
    assert!(
        said.iter()
            .any(|(k, _)| k == "remark_on_fire" || k == "remark_strong"),
        "{said:?}"
    );
    let log = ours.session.announcer_log().unwrap();
    assert!(log.moments.iter().any(|m| m.kind == "remarks_wait"));
    // Rough raised, never said (the made-up voice has no line for it).
    assert!(
        log.moments.iter().any(|m| m.kind == "remark_rough"),
        "{:?}",
        log.moments.iter().map(|m| &m.kind).collect::<Vec<_>>()
    );
    assert!(said.iter().all(|(k, _)| k != "remark_rough"), "{said:?}");
    // A pack of StepMania's folders alone: the same moments, today's
    // lines said for them.
    let sm = play_side(&song, chart, profile, 0x54b1, stepmania_voice(), true);
    let fell_back = remarks_said(&sm.session);
    assert!(!fell_back.is_empty());
    for (kind, line) in &fell_back {
        let want = match kind.as_str() {
            "remark_even" => "gameplay comment good",
            "remark_strong" | "remark_on_fire" => "gameplay comment hot",
            k => panic!("{k}"),
        };
        assert_eq!(line, want, "{fell_back:?}");
    }
    // Under ITG: the life's, as before, and no marker of the evaluation.
    let itg = Settings {
        ruleset: "itg".into(),
        ..settings()
    };
    let theirs = play_under(&song, chart, profile, 0x54b1, made_up_voice(), true, &itg);
    let said = remarks_said(&theirs.session);
    assert!(!said.is_empty());
    assert!(
        said.iter().all(|(k, _)| k.starts_with("comment_")),
        "{said:?}"
    );
    let log = theirs.session.announcer_log().unwrap();
    assert!(
        log.moments
            .iter()
            .all(|m| !m.kind.starts_with("remark_") && m.kind != "remarks_wait")
    );
}

/// The built-in English voice for the comparison: each line's takes as a
/// play decodes them (the first four of its folder by name, as round
/// S3b's listening files had them), each its decoded length and its tail.
fn clank() -> crate::announcer::SharedVoice<f64> {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/announcers/Clank/en");
    let mut v = crate::announcer::Voice::default();
    let mut folders: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    folders.sort();
    for d in folders {
        let folder = d.file_name().unwrap().to_string_lossy().into_owned();
        let Some(line) = Line::parse(&folder) else {
            continue;
        };
        v.expect([line]);
        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&d)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "mp3"))
            .collect();
        files.sort();
        for f in files.into_iter().take(4) {
            let bytes = std::fs::read(&f).unwrap();
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            let take = crate::announcer::TakeId::of(&format!("en/{folder}/{name}"), &bytes);
            let audio = ddi_platform::decode_all::decode(&bytes, Some("mp3")).unwrap();
            let length = audio.frames() as f64 / f64::from(audio.sample_rate);
            let tail = ddi_library::announcer::tail::tail(&audio.channels, audio.sample_rate);
            v.add_take(line, take, length, tail);
        }
    }
    v.set_made(crate::announcer::Made::Play {
        id: "bundled:clank".into(),
        choice: "en".into(),
        seed: 0x54a,
    });
    Rc::new(RefCell::new(v))
}

/// The comments counted as contradicting how the play was going, on
/// both sides alike: `comment hot`, `remark strong` and `on fire` (praise)
/// started while the accuracy over the last eight bars was under Strong's
/// edge, `comment good` and `remark even` while it was under Even's (the
/// bands, [`ddi_voice_director::Bands`]).
fn contradicts(kind: &str, trend: Option<f64>) -> bool {
    let bands = ddi_voice_director::Bands::default();
    match (kind, trend) {
        ("comment_hot" | "remark_strong" | "remark_on_fire", Some(t)) => t < bands.strong,
        ("comment_good" | "remark_even", Some(t)) => t < bands.even,
        _ => false,
    }
}

/// The comparison, written as JSON to `DDI_S4A_OUT` for the maintainer's
/// page and listening files: each play's chart and outcome, its samples
/// (life, accuracy so far, the trend, the form), the evaluation at each
/// bar, and for each side every line said in play (start, voiced end,
/// cut, kind, folder, take) and every comment raised; the music's
/// position at song second 0 for the listening files.
#[test]
#[ignore]
fn compare_today_and_the_evaluation() {
    use serde_json::json;
    let out = std::env::var_os("DDI_S4A_OUT").expect("DDI_S4A_OUT: where to write");
    let form_name = |f: Option<Form>| f.map(Form::name);
    let mut plays = Vec::new();
    for plan in plans() {
        let song = bundled(plan.song);
        let chart = chart_of(&song, plan.difficulty);
        let today = play_side(&song, chart, plan.profile, plan.seed, clank(), false);
        let eval = play_side(&song, chart, plan.profile, plan.seed, clank(), true);
        let SessionEvent::Finished { results, facts, .. } = &eval.end else {
            panic!("{}: not finished", plan.name);
        };
        let SessionEvent::Finished {
            results: r2,
            facts: f2,
            ..
        } = &today.end
        else {
            panic!("{}: not finished", plan.name);
        };
        assert_eq!(format!("{results:?}"), format!("{r2:?}"), "{}", plan.name);
        assert_eq!(format!("{:?}", facts.log), format!("{:?}", f2.log));
        let seen = eval.seen.as_ref().unwrap().borrow();
        let p = &eval.session.player;
        let ddi = results.score.ddi.expect("DDI's score");
        if !results.failed {
            assert_eq!(seen.sums, (ddi.points, ddi.most), "{}", plan.name);
        }
        let notes: Vec<f64> = p
            .judge()
            .notes()
            .iter()
            .filter(|n| n.judgeable && n.note.kind.is_tap_like())
            .map(|n| n.seconds)
            .collect();
        let first = notes.iter().copied().fold(f64::INFINITY, f64::min);
        let last = notes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        // The accuracy so far at song second `t`: the last sample's; the
        // trend and the form: the last bar's ended by then (they move
        // only as a bar ends).
        let at = |t: f64| {
            let sample = seen.samples.iter().take_while(|s| s.t <= t + 1e-9).last();
            let bar = seen.points.iter().take_while(|q| q.at <= t + 1e-9).last();
            (
                sample.and_then(|s| s.accuracy),
                bar.map(|q| q.trend),
                bar.and_then(|q| q.form),
            )
        };
        let side = |s: &PlaySession<FakeAudio, FakeInputs>| {
            let log = s.announcer_log().expect("a log");
            let lines: Vec<serde_json::Value> = log
                .lines
                .iter()
                .map(|l| {
                    let kind = &log.moments[l.moment as usize].kind;
                    let here = at(l.start);
                    json!({
                        "start": l.start,
                        "end": l.end,
                        "cut": l.cut.map(|c| c.at),
                        "kind": kind,
                        "line": l.line,
                        "take": l.take.path,
                        "trend": here.1,
                        "accuracy": here.0,
                        "form": form_name(here.2),
                        "life": f64::from(s.player.life_at(l.start)),
                        "contradicts": contradicts(kind, here.1),
                    })
                })
                .collect();
            let said: std::collections::BTreeSet<u32> =
                log.lines.iter().map(|l| l.moment).collect();
            let unsaid: Vec<serde_json::Value> = log
                .moments
                .iter()
                .enumerate()
                .filter(|(i, m)| {
                    !said.contains(&(*i as u32))
                        && (matches!(
                            m.kind.as_str(),
                            "comment_hot" | "comment_good" | "danger" | "oni"
                        ) || m.kind.starts_with("remark_"))
                })
                .map(|(_, m)| json!({"at": m.at, "kind": m.kind}))
                .collect();
            json!({"lines": lines, "unsaid": unsaid})
        };
        let samples: Vec<serde_json::Value> = seen
            .samples
            .iter()
            .map(|s| {
                json!({
                    "t": s.t, "life": s.life, "accuracy": s.accuracy,
                    "trend": s.trend, "form": form_name(s.form),
                })
            })
            .collect();
        let bars: Vec<serde_json::Value> = seen
            .points
            .iter()
            .map(|q| {
                json!({
                    "at": q.at, "bar": q.bar, "accuracy": q.accuracy,
                    "trend": q.trend, "form": form_name(q.form),
                })
            })
            .collect();
        let c = &song.charts[chart];
        plays.push(json!({
            "name": plan.name,
            "about": plan.about,
            "song": song.title,
            "song_id": plan.song,
            "chart": format!("{:?} {}", c.difficulty, c.meter),
            "seed": plan.seed,
            "notes": notes.len(),
            "first_note": first,
            "last_note": last,
            "end": eval.session.player.judge_time(HostTime(*eval.session.audio().clock.borrow())),
            "music_zero": eval.music_zero,
            "results": {
                "accuracy": ddi.accuracy as f64 / 100.0,
                "percent": ddi.percent as f64 / 100.0,
                "grade": results.grade,
                "lamp": results.ddi.as_ref().map(|d| format!("{:?}", d.lamp)),
                "failed": results.failed,
                "max_combo": results.max_combo,
                "taps": results.tally.taps,
                "let_go": results.tally.let_go,
            },
            "samples": samples,
            "bars": bars,
            "today": side(&today.session),
            "evaluation": side(&eval.session),
        }));
        assert_eq!(today.lead, eval.lead);
    }
    let doc = json!({
        "evaluation": ddi_voice_director::EVALUATION,
        "rules": ddi_voice_director::RULES,
        "bands": Evaluation::default().bands,
        "bars": Evaluation::default().bars,
        "hold": Evaluation::default().hold,
        "plays": plays,
    });
    std::fs::write(&out, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
}

mod levels;
mod prior;
mod rough;
