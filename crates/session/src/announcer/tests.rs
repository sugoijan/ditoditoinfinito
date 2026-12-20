use super::*;

use ddi_engine::rules::presets;
use ddi_platform::{ClockSample, DeviceFingerprint, SoundId};

/// Plays nothing: a buffer is its length in seconds; the voice's starts
/// and gains are kept, and its cuts (the sound and the fade's seconds).
#[derive(Default)]
pub(super) struct Fake {
    pub(super) voiced: Vec<(f64, f64, f32)>,
    pub(super) stopped: Vec<(SoundId, f64)>,
}

impl AudioBackend for Fake {
    type Buffer = f64;
    type Error = String;
    fn sample_rate(&self) -> f64 {
        48_000.0
    }
    fn master_ramp(&mut self, _: Option<f32>, _: f32, _: Option<f64>, _: f64) {}
    fn set_volume(&mut self, _: SoundId, _: f32, _: f64) {}
    fn stop_all(&mut self) {}
    fn stop_music(&mut self) {}
    fn running(&self) -> bool {
        true
    }
    fn buffer_from_pcm(&self, _: Vec<Vec<f32>>, _: f64) -> Result<f64, String> {
        Ok(0.0)
    }
    fn fingerprint(&self) -> Option<DeviceFingerprint> {
        None
    }
    fn now(&self) -> ClockSample {
        ClockSample::default()
    }
    fn play(&mut self, _: &f64, _: f64, _: f64, _: f32) -> Result<SoundId, String> {
        Ok(1)
    }
    fn duration(&self, b: &f64) -> f64 {
        *b
    }
    fn play_voice(&mut self, b: &f64, at: f64, volume: f32) -> Result<SoundId, String> {
        self.voiced.push((*b, at, volume));
        // Each sound its own handle, from 1.
        Ok(self.voiced.len() as SoundId)
    }
    fn stop(&mut self, id: SoundId, seconds: f64) {
        self.stopped.push((id, seconds));
    }
}

/// Song second `t` on the audio clock at `100 + t` (the music started
/// at context time 100).
const TIMING: Timing = Timing {
    start: 100.0,
    offset: 0.0,
    rate: 1.0,
};

/// A voice of `lines`, each one sound `len` seconds long.
fn voice(lines: &[(Line, f64)]) -> SharedVoice<f64> {
    voice_of(lines.iter().map(|&(line, len)| (line, Sound::of(len))))
}

fn announcer(lines: &[(Line, f64)], first_note: f64, prior: Option<Prior>) -> Announcer<f64> {
    let mut a = Announcer::new(true, 0.5, prior, TIMING, Some(first_note));
    a.set_voice(voice(lines));
    a
}

/// The folders spoken, in order.
fn spoken(a: &Announcer<f64>) -> Vec<String> {
    a.trace.spoken().iter().map(|(f, _)| f.clone()).collect()
}

/// The play at song second `t` (the audio clock with it), `dt` after the
/// last frame.
fn at(t: f64, dt: f64) -> Moment {
    Moment {
        now: TIMING.at(t),
        dt,
        song_time: t,
        life: 0.5,
        ..Moment::default()
    }
}

/// Frames every 1/60 s from song second `from` to `to`, `with` giving
/// each its state.
fn run(a: &mut Announcer<f64>, audio: &mut Fake, from: f64, to: f64, with: impl Fn(&mut Moment)) {
    let mut t = from;
    while t < to {
        let mut m = at(t, 1.0 / 60.0);
        with(&mut m);
        a.tick(audio, &m);
        t += 1.0 / 60.0;
    }
}

#[test]
fn shuffles_give_every_sound_once_before_any_again() {
    let mut bags = Shuffles::new(7);
    let line = Line::CommentGood;
    let mut seen = Vec::new();
    for _ in 0..3 {
        let take = bags.take("voice", line, 10, 4);
        assert!(take.iter().all(|&i| i < 10));
        let mut unique = take.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), take.len(), "{take:?}");
        seen.extend(take);
    }
    // Ten in the first two and a half takes: each once.
    let mut first: Vec<usize> = seen[..10].to_vec();
    first.sort();
    assert_eq!(first, (0..10).collect::<Vec<_>>());
    // Fewer sounds than asked for: each of them.
    let mut few = bags.take("voice", Line::Ready, 2, 4);
    few.sort();
    assert_eq!(few, [0, 1]);
    // Bags are an announcer's: another's line starts its own.
    assert_eq!(bags.take("other", line, 1, 4), [0]);
}

/// `n` takes of a line, as files.
fn takes(n: usize) -> Vec<RelPathBuf> {
    (0..n)
        .map(|i| format!("gameplay ready/{i}.ogg").into())
        .collect()
}

/// The run's next `count` takes of `n`'s, each heard in turn: their
/// places, in the order heard.
fn hear(bags: &mut Bags, n: usize, count: usize) -> Vec<usize> {
    let files = takes(n);
    (0..count)
        .map(|_| {
            let next = bags.upcoming("voice", Line::Ready, &files, 1)[0];
            bags.heard("voice", Line::Ready, file_id(files[next].as_str()));
            next
        })
        .collect()
}

/// Round S2d: two takes always take turns.
#[test]
fn two_takes_take_turns() {
    for seed in 0..64 {
        let mut bags = Bags::new(seed);
        let said = hear(&mut bags, 2, 40);
        assert!(said.windows(2).all(|w| w[0] != w[1]), "{seed}: {said:?}");
        // A play decoding both says them in their order, and the next
        // play's first is the other one.
        let files = takes(2);
        let both = bags.upcoming("voice", Line::Ready, &files, 4);
        assert_eq!(both.len(), 2);
        assert_ne!(both[0], *said.last().unwrap());
        for &i in &both {
            bags.heard("voice", Line::Ready, file_id(files[i].as_str()));
        }
        assert_eq!(bags.upcoming("voice", Line::Ready, &files, 1), [both[0]]);
    }
}

/// Round S2d: three takes or more come in rounds, each holding every
/// take once, and none comes twice in a row at a round's seam
/// (`B A C | A C B | C` may be; `B A C | A B C | C` never).
#[test]
fn takes_come_in_rounds_never_twice_in_a_row() {
    for n in 3..=7 {
        for seed in 0..32 {
            let mut bags = Bags::new(seed);
            let said = hear(&mut bags, n, n * 12);
            for round in said.chunks(n) {
                let mut sorted = round.to_vec();
                sorted.sort();
                assert_eq!(sorted, (0..n).collect::<Vec<_>>(), "{n} {seed}: {said:?}");
            }
            assert!(
                said.windows(2).all(|w| w[0] != w[1]),
                "{n} {seed}: {said:?}"
            );
        }
    }
    // A round's first is drawn from all but the take heard last: over
    // the seeds, each of the others is.
    let mut firsts = BTreeSet::new();
    for seed in 0..64 {
        let mut bags = Bags::new(seed);
        let said = hear(&mut bags, 3, 4);
        assert_ne!(said[3], said[2]);
        firsts.insert((said[2], said[3]));
    }
    assert!(firsts.len() >= 6, "{firsts:?}");
}

/// Round S2d: looking at the next takes (a voice decoding them) takes
/// none; only a take heard moves the turn on, and a take of another
/// file, or a line not drawn, moves nothing.
#[test]
fn takes_drawn_but_not_said_move_nothing() {
    let files = takes(5);
    let mut bags = Bags::new(3);
    let first = bags.upcoming("voice", Line::Ready, &files, 4);
    for _ in 0..10 {
        assert_eq!(bags.upcoming("voice", Line::Ready, &files, 4), first);
        assert_eq!(bags.upcoming("voice", Line::Ready, &files, 1), first[..1]);
    }
    bags.heard(
        "voice",
        Line::Ready,
        file_id("gameplay ready/elsewhere.ogg"),
    );
    bags.heard("voice", Line::Cheer, file_id(files[first[0]].as_str()));
    bags.heard("other", Line::Ready, file_id(files[first[0]].as_str()));
    assert_eq!(bags.upcoming("voice", Line::Ready, &files, 4), first);
    // Heard: the rest come next.
    bags.heard("voice", Line::Ready, file_id(files[first[0]].as_str()));
    assert_eq!(bags.upcoming("voice", Line::Ready, &files, 3), first[1..]);
    // A take heard out of turn leaves its round; the others keep theirs.
    bags.heard("voice", Line::Ready, file_id(files[first[2]].as_str()));
    let next = bags.upcoming("voice", Line::Ready, &files, 2);
    assert_eq!(next, [first[1], first[3]]);
}

/// Round S2d: a take heard before its line's turn was drawn (a replay's
/// stored take, the run just begun) is never the next one's first.
#[test]
fn a_take_heard_before_any_draw_does_not_come_next() {
    let files = takes(4);
    for seed in 0..64 {
        let mut fresh = Bags::new(seed);
        let first = fresh.upcoming("voice", Line::Ready, &files, 1)[0];
        let mut bags = Bags::new(seed);
        bags.heard("voice", Line::Ready, file_id(files[first].as_str()));
        let next = bags.upcoming("voice", Line::Ready, &files, 4);
        assert_ne!(next[0], first, "{seed}");
        assert_eq!(next.len(), 4);
    }
}

/// Round S2d: the same seed, the same takes; the run's turns are
/// shuffled apart for each announcer and line.
#[test]
fn the_same_seed_draws_the_same_takes() {
    let a = hear(&mut Bags::new(11), 6, 30);
    let b = hear(&mut Bags::new(11), 6, 30);
    assert_eq!(a, b);
    let others: BTreeSet<Vec<usize>> = (0..8).map(|s| hear(&mut Bags::new(s), 6, 30)).collect();
    assert!(others.len() > 1);
}

/// Round S2d: a voice tells its run each take as its line starts (song
/// select's here); a line asked for that does not start (no sound yet)
/// tells nothing; the next voice drawn starts with the next take.
#[test]
fn a_voice_moves_the_run_on_with_what_it_says() {
    let mut kept = Kept {
        name: "Voice".into(),
        ..Kept::default()
    };
    let intro: Vec<RelPathBuf> = (0..3)
        .map(|i| format!("select music intro/{i}.mp3").into())
        .collect();
    kept.lines
        .insert("select music intro".into(), intro.clone());
    let key = kept.bag_key();
    let bags = Rc::new(RefCell::new(Bags::new(5)));
    let mut said = Vec::new();
    for _ in 0..4 {
        let decoded = menu(&kept, &mut *bags.borrow_mut());
        let voice: SharedVoice<String> = SharedVoice::default();
        {
            let mut v = voice.borrow_mut();
            for (line, files) in &decoded {
                for f in files {
                    v.add_sound(*line, None, Some(f.as_str()), None, f.to_string(), 0.0);
                }
            }
            let (run, key) = (bags.clone(), key.clone());
            v.on_heard(move |line, file| run.borrow_mut().heard(&key, line, file));
        }
        let mut menu_voice = MenuVoice::new("voice".into(), voice);
        // Asked for a line it has no sound for: nothing said.
        let none = menu_voice.ask(
            Line::SelectMusic(ddi_library::announcer::Comment::General),
            0.0,
            |_| 1.0,
        );
        assert!(none.say.is_none());
        said.push(
            menu_voice
                .ask(Line::SelectMusicIntro, 10.0, |_| 1.0)
                .say
                .unwrap()
                .1,
        );
    }
    // Each entering's intro another, every one of three before any
    // again.
    assert!(said.windows(2).all(|w| w[0] != w[1]), "{said:?}");
    let first: BTreeSet<&String> = said[..3].iter().collect();
    assert_eq!(first.len(), 3, "{said:?}");
}

#[test]
fn a_play_decodes_the_lines_it_can_speak_a_few_sounds_each() {
    let mut kept = Kept {
        name: "Voice".into(),
        ..Kept::default()
    };
    let files = |dir: &str, n: usize| -> Vec<RelPathBuf> {
        (0..n).map(|i| format!("{dir}/{i}.ogg").into()).collect()
    };
    for (folder, n) in [
        ("gameplay ready", 3),
        ("gameplay comment good", 9),
        ("gameplay combo stopped", 5),
        ("gameplay 100 combo", 1),
        ("gameplay 500 combo", 1),
        ("gameplay combo overflow", 3),
        ("evaluation aa", 2),
        // Song select's: not a play's.
        ("select music intro", 2),
        ("gameplay restart", 2),
        // DDI's own (step 2): under DDI alone.
        ("gameplay lamp full combo", 1),
        ("evaluation grade sss", 1),
        ("evaluation near next", 1),
    ] {
        kept.lines.insert(folder.into(), files(folder, n));
    }
    let ddi_own = [
        Line::Lamp(ddi_library::announcer::Lamp::FullCombo),
        Line::Letter(ddi_library::announcer::Letter::Sss),
        Line::NearNext,
    ];
    let other: Vec<Line> = wanted(&kept, 300, false, &mut Bags::new(1))
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    assert!(!other.iter().any(|l| ddi_own.contains(l)), "{other:?}");
    let ddi: Vec<Line> = wanted(&kept, 300, true, &mut Bags::new(1))
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    assert!(ddi_own.iter().all(|l| ddi.contains(l)), "{ddi:?}");
    for l in ddi_own {
        kept.lines.remove(&l.folder());
    }
    let mut bags = Bags::new(1);
    let got: BTreeMap<String, usize> = wanted(&kept, 300, true, &mut bags)
        .into_iter()
        .map(|(line, files)| (line.folder(), files.len()))
        .collect();
    let expected: BTreeMap<String, usize> = [
        ("evaluation aa", 1),
        ("gameplay 100 combo", 1),
        ("gameplay combo stopped", 2),
        ("gameplay comment good", 4),
        ("gameplay ready", 1),
        ("gameplay restart", 1),
    ]
    .into_iter()
    .map(|(f, n)| (f.to_string(), n))
    .collect();
    assert_eq!(got, expected);
    // The opening's first, as they are said first.
    let order: Vec<Line> = wanted(&kept, 300, true, &mut bags)
        .into_iter()
        .map(|(line, _)| line)
        .collect();
    assert_eq!(&order[..2], [Line::Ready, Line::Restart]);
    // A chart past 1000: the overflow and every hundred.
    let long = wanted(&kept, 1500, true, &mut bags);
    assert!(long.iter().any(|(l, _)| *l == Line::ComboOverflow));
    assert!(long.iter().any(|(l, _)| *l == Line::Combo(500)));
    // Song select's: its intro, each of its sounds (up to eight).
    let first = menu(&kept, &mut bags);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].0, Line::SelectMusicIntro);
    assert_eq!(first[0].1.len(), 2);
    // The shells' one choice of whose sounds: the same as each call, on
    // bags shuffled alike.
    for of in [
        For::Play {
            notes: 300,
            ddi: true,
        },
        For::Play {
            notes: 300,
            ddi: false,
        },
        For::Stage,
        For::Menu,
    ] {
        let (mut a, mut b) = (Bags::new(9), Bags::new(9));
        let direct = match of {
            For::Play { notes, ddi } => wanted(&kept, notes, ddi, &mut a),
            For::Stage => battle::wanted(&kept, &mut a),
            For::Menu => menu(&kept, &mut a),
        };
        assert_eq!(of.wanted(&kept, &mut b), direct, "{of:?}");
    }
}

/// Round D (2026-11-14): entering song select again says another of the
/// intro's sounds, not the same one: song select decodes its lines'
/// sounds once for the session and speaks each line's in turn. (With one
/// sound a line, as before, every entering said the same sound, heard as
/// "the line twice".)
#[test]
fn song_select_says_another_intro_each_entering() {
    let mut kept = Kept {
        name: "Voice".into(),
        ..Kept::default()
    };
    let intro: Vec<RelPathBuf> = (0..6)
        .map(|i| format!("select music intro/{i}.mp3").into())
        .collect();
    kept.lines.insert("select music intro".into(), intro);
    let many: Vec<RelPathBuf> = (0..30)
        .map(|i| format!("select music comment general/{i}.mp3").into())
        .collect();
    kept.lines.insert("select music comment general".into(), many);
    let mut bags = Bags::new(3);
    let decoded = menu(&kept, &mut bags);
    let count = |line| decoded.iter().find(|(l, _)| *l == line).unwrap().1.len();
    assert_eq!(count(Line::SelectMusicIntro), 6, "every one of six");
    assert_eq!(
        count(Line::SelectMusic(ddi_library::announcer::Comment::General)),
        MENU_VARIANTS,
        "eight of thirty"
    );
    // The session's voice: each entering's intro differs from the last
    // until all six were said.
    let voice: SharedVoice<String> = SharedVoice::default();
    for (line, files) in &decoded {
        for f in files {
            voice.borrow_mut().add(*line, f.to_string());
        }
    }
    let mut menu_voice = MenuVoice::new("voice".into(), voice);
    let said: Vec<String> = (0..6)
        .map(|k| {
            menu_voice
                .ask(Line::SelectMusicIntro, f64::from(k), |_| 1.0)
                .say
                .unwrap()
                .1
        })
        .collect();
    let distinct: std::collections::BTreeSet<&String> = said.iter().collect();
    assert_eq!(distinct.len(), 6, "{said:?}");
}

/// Round S5b: song select's comments of ours are asked with StepMania's
/// comment for the chart; a pack with StepMania's folders alone says
/// that one, a pack with ours says ours, and a pack with neither says
/// nothing (the comment's own chain: no general in its place).
#[test]
fn a_comment_of_ours_falls_back_on_stepmanias_for_the_chart() {
    use ddi_library::announcer::{Asked, Comment};
    let pack = |lines: &[Comment]| {
        let voice: SharedVoice<String> = SharedVoice::default();
        for c in lines {
            voice
                .borrow_mut()
                .add(Line::SelectMusic(*c), Line::SelectMusic(*c).folder());
        }
        MenuVoice::new("voice".into(), voice)
    };
    let asked = |c, or| Asked {
        line: Line::SelectMusic(c),
        or: Some(Line::SelectMusic(or)),
    };
    let said = |m: &mut MenuVoice<String>, a: Asked| m.ask(a, 0.0, |_| 1.0).say.map(|s| s.1);
    let stepmania = [
        Comment::New,
        Comment::Repeat,
        Comment::Hard,
        Comment::General,
    ];
    for (ours, or) in [
        (Comment::Stretch, Comment::Hard),
        (Comment::Comfortable, Comment::New),
        (Comment::Chasing, Comment::Repeat),
        (Comment::Favorite, Comment::General),
    ] {
        assert_eq!(
            said(&mut pack(&stepmania), asked(ours, or)),
            Some(Line::SelectMusic(or).folder()),
            "{ours:?}"
        );
        let all: Vec<Comment> = stepmania.into_iter().chain([ours]).collect();
        assert_eq!(
            said(&mut pack(&all), asked(ours, or)),
            Some(Line::SelectMusic(ours).folder())
        );
        // Asked alone (no chart's comment after it): silent without it.
        assert_eq!(
            said(&mut pack(&stepmania), Line::SelectMusic(ours).into()),
            None
        );
    }
    // StepMania's hard where a pack has no hard says nothing, as today.
    assert_eq!(
        said(
            &mut pack(&[Comment::General]),
            asked(Comment::Stretch, Comment::Hard)
        ),
        None
    );
}

#[test]
fn a_voice_gives_each_lines_sounds_in_turn_and_follows_the_chains() {
    let mut v: Voice<f64> = Voice::default();
    v.add(Line::Ready, 1.0);
    v.add(Line::Ready, 2.0);
    assert_eq!(v.peek(Line::Ready), Some((Line::Ready, &1.0)));
    assert_eq!(v.next(Line::Ready), Some((Line::Ready, &1.0)));
    assert_eq!(v.next(Line::Restart), Some((Line::Ready, &2.0)));
    assert_eq!(v.next(Line::Ready), Some((Line::Ready, &1.0)));
    assert_eq!(v.next(Line::Cleared), None);
}

#[test]
fn a_voice_speaks_sounds_decoded_out_of_order_in_their_ranks() {
    let mut v: Voice<f64> = Voice::default();
    v.add_sound(Line::Ready, Some(2), None, None, 3.0, 0.0);
    v.add_sound(Line::Ready, Some(0), None, None, 1.0, 0.0);
    v.add_sound(Line::Ready, Some(1), None, None, 2.0, 0.0);
    let spoken: Vec<f64> = (0..4).map(|_| *v.next(Line::Ready).unwrap().1).collect();
    assert_eq!(spoken, [1.0, 2.0, 3.0, 1.0]);
}

#[test]
fn a_sound_decoded_late_does_not_repeat_the_one_spoken() {
    let mut v: Voice<f64> = Voice::default();
    v.add_sound(Line::Ready, Some(1), None, None, 2.0, 0.0);
    assert_eq!(v.next(Line::Ready), Some((Line::Ready, &2.0)));
    v.add_sound(Line::Ready, Some(0), None, None, 1.0, 0.0);
    assert_eq!(v.next(Line::Ready), Some((Line::Ready, &1.0)));
}

#[test]
fn ready_and_here_we_go_fit_the_lead_in_or_give_way() {
    let lines = [(Line::Ready, 1.0), (Line::HereWeGo, 1.5)];
    // Room for both: ready at once, here we go ending half a second
    // before the first note (song second 5, context time 105).
    let mut audio = Fake::default();
    let mut a = announcer(&lines, 5.0, None);
    a.tick(&mut audio, &at(-0.8, 0.0));
    assert_eq!(spoken(&a), ["gameplay ready", "gameplay here we go normal"]);
    let go = a.trace.spoken()[1].1;
    assert!((go + 1.5 - (105.0 - GO_BEFORE)).abs() < 1e-9, "{go}");
    assert_eq!(audio.voiced[0].2, 0.5);
    // Room for here we go alone.
    let mut a = announcer(&lines, 1.5, None);
    a.tick(&mut audio, &at(-0.8, 0.0));
    assert_eq!(spoken(&a), ["gameplay here we go normal"]);
    // None at all.
    let mut a = announcer(&lines, 0.5, None);
    a.tick(&mut audio, &at(-0.8, 0.0));
    assert!(spoken(&a).is_empty());
    // An announcer with no here we go: ready alone.
    let mut a = announcer(&[(Line::Ready, 1.0)], 5.0, None);
    a.tick(&mut audio, &at(-0.8, 0.0));
    assert_eq!(spoken(&a), ["gameplay ready"]);
    // Here we go decoded only later: still placed, after ready.
    let v = voice(&[(Line::Ready, 1.0)]);
    v.borrow_mut().expect([Line::HereWeGo]);
    let mut a = Announcer::new(true, 0.5, None, TIMING, Some(5.0));
    a.set_voice(v.clone());
    a.tick(&mut audio, &at(-0.8, 0.0));
    v.borrow_mut().add(Line::HereWeGo, 1.5);
    a.tick(&mut audio, &at(-0.7, 0.1));
    assert_eq!(spoken(&a), ["gameplay ready", "gameplay here we go normal"]);
}

/// The chart ahead of a play: a note every `every` seconds from song
/// second `first`, `n` of them, each adding one to the combo.
fn ahead_of(first: f64, every: f64, n: u32) -> ahead::Ahead {
    let notes: Vec<f64> = (0..n).map(|i| first + every * f64::from(i)).collect();
    let steps: Vec<(f64, u32)> = notes.iter().map(|&t| (t, 1)).collect();
    ahead::Ahead::from_steps(&steps, &notes, notes.last().copied(), rules())
}

/// The comments by the life, spaced by the director's spacing (round
/// S2d): none before 15 s of notes and 40 of them or 20 s; each 5 s after the
/// last line's voice at least, 20 s after the last remark (10 s in
/// another state); a remark about failing by its own numbers.
#[test]
fn comments_are_spaced_by_the_life() {
    let s = rules().spacing.clone();
    let lines = [
        (Line::CommentHot, 1.0),
        (Line::CommentGood, 1.0),
        (Line::CommentDanger, 1.0),
    ];
    let mut audio = Fake::default();
    let mut a = announcer(&lines, 2.0, None).with_ahead(ahead_of(2.0, 0.25, 400));
    let said = |a: &Announcer<f64>| -> Vec<f64> {
        a.trace
            .spoken()
            .iter()
            .map(|(_, at)| at - TIMING.start)
            .collect()
    };
    run(&mut a, &mut audio, 0.0, 16.9, |_| {});
    assert!(spoken(&a).is_empty());
    run(&mut a, &mut audio, 16.9, 17.5, |_| {});
    assert_eq!(spoken(&a), ["gameplay comment good"]);
    // At full life from 17.5: hot, another state, 10 s after good began.
    run(&mut a, &mut audio, 17.5, 30.0, |m| m.life = 1.0);
    // In danger: at once (its own space after the voice, 2 s).
    run(&mut a, &mut audio, 30.0, 39.0, |m| {
        m.life = 0.1;
        m.danger = true;
    });
    // In danger without failing (fail off): good, 10 s after danger.
    run(&mut a, &mut audio, 39.0, 41.0, |m| m.life = 0.1);
    // Danger again: its own space after good's voice (a remark of
    // another state does not hold it back).
    run(&mut a, &mut audio, 41.0, 51.0, |m| {
        m.life = 0.1;
        m.danger = true;
    });
    assert_eq!(
        spoken(&a),
        [
            "gameplay comment good",
            "gameplay comment hot",
            "gameplay comment danger",
            "gameplay comment good",
            "gameplay comment danger",
        ]
    );
    let at = said(&a);
    let want = [
        17.0 + LEAD,
        17.0 + LEAD + s.between_changed,
        30.0 + LEAD,
        30.0 + LEAD + s.between_changed,
        30.0 + 2.0 * LEAD + s.between_changed + 1.0 + s.danger.after_line,
    ];
    for (at, want) in at.iter().zip(want) {
        assert!((at - want).abs() < 0.05, "{at} {want}");
    }
    // A chart too short for the start's notes: no comment at all.
    let mut a = announcer(&lines, 2.0, None).with_ahead(ahead_of(2.0, 0.5, 30));
    run(&mut a, &mut audio, 0.0, 20.0, |_| {});
    assert!(spoken(&a).is_empty());
    // On a battery gauge: `oni`, else the life's line.
    let mut a =
        announcer(&[(Line::CommentOni, 1.0)], 0.0, None).with_ahead(ahead_of(0.0, 0.25, 400));
    run(&mut a, &mut audio, 0.0, 15.5, |m| m.lives = Some(3));
    assert_eq!(spoken(&a), ["gameplay comment oni"]);
    let mut a = announcer(&lines, 0.0, None).with_ahead(ahead_of(0.0, 0.25, 400));
    run(&mut a, &mut audio, 0.0, 15.5, |m| m.lives = Some(3));
    assert_eq!(spoken(&a), ["gameplay comment good"]);
}

/// A comment held back by the spacing (a milestone expected ahead:
/// 200, the 200th note at 16.915) says the state of when it is said:
/// the life changed while it waited, the newer line takes its place,
/// said after the milestone and the space after it; the combo broken,
/// the milestone no longer expected, it is said at once; a play that
/// ends with it still held says none.
#[test]
fn a_held_comment_says_the_state_of_then() {
    let s = rules().spacing.clone();
    let lines = [
        (Line::CommentHot, 1.0),
        (Line::CommentGood, 1.0),
        (Line::Combo(200), 1.0),
    ];
    let every = 0.085;
    let combo = |t: f64| (t / every).floor() as u32 + 1;
    // Whether the good comment has a step `which` says.
    let good = |a: &Announcer<f64>, which: fn(&DStep) -> bool| {
        a.director
            .entries_from(0)
            .any(|e| e.kind == "comment_good" && e.steps.iter().any(which))
    };
    let ahead_held = |s: &DStep| {
        matches!(
            s,
            DStep::Held {
                why: ddi_voice_director::Hold::Ahead { .. },
                ..
            }
        )
    };
    let replaced = |s: &DStep| {
        matches!(
            s,
            DStep::Dropped {
                reason: Reason::Replaced { .. },
                ..
            }
        )
    };
    let at_end = |s: &DStep| {
        matches!(
            s,
            DStep::Dropped {
                reason: Reason::HeldAtEnd { .. },
                ..
            }
        )
    };
    let mut audio = Fake::default();
    let mut a = announcer(&lines, 0.0, None).with_ahead(ahead_of(0.0, every, 400));
    run(&mut a, &mut audio, 0.0, 16.0, |m| {
        m.combo = combo(m.song_time)
    });
    assert!(spoken(&a).is_empty());
    assert!(good(&a, ahead_held));
    run(&mut a, &mut audio, 16.0, 30.0, |m| {
        m.combo = combo(m.song_time);
        m.life = 1.0;
    });
    assert_eq!(spoken(&a), ["gameplay 200 combo", "gameplay comment hot"]);
    assert!(good(&a, replaced));
    let said = a.trace.spoken();
    let want = said[0].1 + 1.0 + s.after_line;
    assert!((said[1].1 - want).abs() < 1e-6, "{said:?}");
    // The combo broken at 16: said at once.
    let mut a = announcer(&lines, 0.0, None).with_ahead(ahead_of(0.0, every, 400));
    run(&mut a, &mut audio, 0.0, 16.0, |m| {
        m.combo = combo(m.song_time)
    });
    run(&mut a, &mut audio, 16.0, 16.5, |m| m.combo = 0);
    assert_eq!(spoken(&a), ["gameplay comment good"]);
    let said = a.trace.spoken()[0].1;
    assert!((said - TIMING.at(16.0 + LEAD)).abs() < 0.02, "{said}");
    // The play ends at 16.5, the comment still held.
    let mut a = announcer(&lines, 0.0, None).with_ahead(ahead_of(0.0, every, 400));
    run(&mut a, &mut audio, 0.0, 16.5, |m| {
        m.combo = combo(m.song_time)
    });
    run(&mut a, &mut audio, 16.5, 20.0, |m| {
        m.combo = combo(m.song_time);
        m.ended = true;
    });
    assert!(spoken(&a).iter().all(|l| !l.contains("comment")));
    assert!(good(&a, at_end));
}

#[test]
fn a_comment_not_decoded_when_due_is_said_once_it_is() {
    let mut audio = Fake::default();
    let v = voice(&[]);
    v.borrow_mut().expect([Line::CommentGood]);
    let mut a =
        Announcer::new(true, 1.0, None, TIMING, Some(0.0)).with_ahead(ahead_of(0.0, 0.25, 400));
    a.set_voice(v.clone());
    // Due from fifteen seconds, its sound not there yet: missing.
    run(&mut a, &mut audio, 0.0, 16.0, |m| m.life = 0.5);
    assert!(spoken(&a).is_empty());
    assert_eq!(a.trace.missing(), ["gameplay comment good"]);
    // Decoded: said at the next frame.
    v.borrow_mut().add(Line::CommentGood, 1.0);
    run(&mut a, &mut audio, 16.0, 16.05, |m| m.life = 0.5);
    assert_eq!(spoken(&a), ["gameplay comment good"]);
    let said = a.trace.spoken()[0].1;
    assert!((said - TIMING.at(16.0)).abs() < 0.05, "{said}");
}

/// The director in place of 5.1's shared gap (round S2a, plan
/// `announcer-revamp`, section 2.3): a milestone due while another speaks
/// waits for its voice within its window; a combo broken from 50 or more
/// says `combo stopped`, cutting a milestone (urgent over remark); the
/// comments come by the spacing whatever the combo said (round S2d).
#[test]
fn combos_wait_for_the_voice_and_a_break_cuts_them() {
    let lines = [
        (Line::Combo(100), 1.0),
        (Line::Combo(200), 1.0),
        (Line::ComboOverflow, 1.0),
        (Line::ComboStopped, 1.0),
        (Line::CommentGood, 1.0),
    ];
    let mut audio = Fake::default();
    let mut a = announcer(&lines, 0.0, None).with_ahead(ahead_of(0.0, 0.25, 400));
    run(&mut a, &mut audio, 0.0, 3.0, |m| m.combo = 99);
    run(&mut a, &mut audio, 3.0, 3.1, |m| m.combo = 100);
    // 200 while 100 speaks: at its end.
    run(&mut a, &mut audio, 3.1, 4.5, |m| m.combo = 200);
    // Broken from above 50 while 200 speaks: combo stopped cuts it.
    run(&mut a, &mut audio, 4.5, 4.6, |m| m.combo = 0);
    assert_eq!(
        spoken(&a),
        [
            "gameplay 100 combo",
            "gameplay 200 combo",
            "gameplay combo stopped"
        ]
    );
    assert_eq!(a.trace.dropped(), 0);
    let said = a.trace.spoken();
    assert!((said[1].1 - (said[0].1 + 1.0)).abs() < 1e-9, "{said:?}");
    let cut = a.trace.entries().find(|e| e.kind == "gameplay 200 combo");
    assert_eq!(cut.map(|e| e.fate), Some(trace::Fate::SaidThenCut));
    // The comment fifteen seconds into the notes.
    run(&mut a, &mut audio, 4.6, 14.9, |m| m.combo = 0);
    assert_eq!(spoken(&a).len(), 3);
    run(&mut a, &mut audio, 14.9, 15.5, |m| m.combo = 0);
    // Raised once the play's start lets it.
    assert_eq!(spoken(&a)[3], "gameplay comment good");
    let said = a.trace.spoken()[3].1;
    assert!((said - TIMING.at(15.0 + LEAD)).abs() < 0.02, "{said}");
    // Past 1000: the pack's hundred, else the overflow (the play
    // staged at 1050: no count reached before it).
    let mut a = announcer(&lines, 0.0, None).staged(false, 1050);
    run(&mut a, &mut audio, 0.0, 3.0, |m| m.combo = 1050);
    run(&mut a, &mut audio, 3.0, 3.1, |m| m.combo = 1100);
    assert_eq!(spoken(&a), ["gameplay combo overflow"]);
    // Broken from 49: nothing; from 50, its line (decided: at least
    // 50, plan `announcer-revamp`, section 2.3; 5.1 said it above 50).
    for (from, said) in [(49, false), (50, true)] {
        let mut a = announcer(&lines, 0.0, None);
        run(&mut a, &mut audio, 0.0, 3.0, |m| m.combo = from);
        run(&mut a, &mut audio, 3.0, 3.1, |m| m.combo = 0);
        assert_eq!(!spoken(&a).is_empty(), said, "{from}");
    }
}

/// The retort (plan `announcer-revamp`, section 2.9, round S3b): a
/// mistake while praise is said cuts it, and the mistake is told once
/// (combo stopped told by the retort); a pack without the line says
/// combo stopped where it is due, else nothing; none in the play's first
/// 10 s, nor within 60 s of the last one; a mistake breaking no combo
/// said for (its marker) draws it too.
#[test]
fn a_mistake_under_praise_draws_the_retort_which_cuts_it() {
    let with = [
        (Line::Combo(20), 1.5),
        (Line::Combo(100), 1.5),
        (Line::Combo(200), 1.5),
        (Line::ComboStopped, 1.0),
        (Line::Retort, 1.0),
    ];
    let without = &with[..4];
    // The combo reaching `n` at song second `at`, then a mistake `after`
    // seconds later (the combo 0 from there), in a play from 0; each
    // sound with a tail of 0.6 s after its voice, as our packs' have.
    let play = |lines: &[(Line, f64)], plays: &[(f64, u32, f64)]| {
        let mut audio = Fake::default();
        let mut v = Voice::default();
        for &(line, voiced) in lines {
            v.expect([line]);
            v.add_tailed(line, voiced + 0.6, 0.6);
        }
        let mut a =
            Announcer::new(true, 0.5, None, TIMING, Some(0.0)).with_ahead(ahead_of(0.0, 0.25, 800));
        a.set_voice(Rc::new(RefCell::new(v)));
        let mut from = 0.0;
        let mut before = 0;
        for &(at, n, after) in plays {
            run(&mut a, &mut audio, from, at, |m| m.combo = before);
            run(&mut a, &mut audio, at, at + after, |m| m.combo = n);
            let miss = at + after;
            run(&mut a, &mut audio, miss, miss + 1.0 / 60.0, |m| {
                m.combo = 0;
                m.mistake = true;
            });
            from = miss + 1.0 / 60.0;
            before = 0;
        }
        run(&mut a, &mut audio, from, from + 3.0, |m| m.combo = 0);
        (a, audio)
    };
    let (a, audio) = play(&with, &[(20.0, 100, 0.5)]);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay retort"]);
    let fate =
        |a: &Announcer<f64>, kind: &str| a.trace.entries().find(|e| e.kind == kind).map(|e| e.fate);
    assert_eq!(
        fate(&a, "gameplay 100 combo"),
        Some(trace::Fate::SaidThenCut)
    );
    assert_eq!(fate(&a, "gameplay combo stopped"), Some(trace::Fate::Told));
    assert_eq!(audio.stopped, [(1, CUT_FADE)]);
    // The retort starts as the cut does: once half the praise's 1.5 s
    // voice is heard (round S3c), the miss 0.5 s into it; a miss later
    // than that, at once.
    let said = a.trace.spoken();
    assert!((said[1].1 - (said[0].1 + 0.75)).abs() < 1e-9, "{said:?}");
    let (a, _) = play(&with, &[(20.0, 100, 1.0)]);
    let said = a.trace.spoken();
    assert!(
        (said[1].1 - TIMING.at(21.0 + LEAD)).abs() < 0.02,
        "{said:?}"
    );
    // Within 0.4 s after the praise's voice: still drawn; later, combo
    // stopped alone.
    let (a, _) = play(&with, &[(20.0, 100, 1.8)]);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay retort"]);
    let (a, _) = play(&with, &[(20.0, 100, 2.2)]);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay combo stopped"]);
    // A pack without it: combo stopped cuts the praise, as before.
    let (a, _) = play(without, &[(20.0, 100, 0.5)]);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay combo stopped"]);
    assert_eq!(
        fate(&a, "gameplay 100 combo"),
        Some(trace::Fate::SaidThenCut)
    );
    // In the play's first 10 s: combo stopped.
    let (a, _) = play(&with, &[(5.0, 100, 0.5)]);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay combo stopped"]);
    // Twice a play at most, 60 s apart.
    let (a, _) = play(
        &with,
        &[
            (20.0, 100, 0.5),
            (40.0, 100, 0.5),
            (90.0, 100, 0.5),
            (160.0, 200, 0.5),
        ],
    );
    assert_eq!(
        spoken(&a),
        [
            "gameplay 100 combo",
            "gameplay retort",
            "gameplay 100 combo",
            "gameplay combo stopped",
            "gameplay 100 combo",
            "gameplay retort",
            "gameplay 200 combo",
            "gameplay combo stopped",
        ]
    );
    // A combo of 20 broken: no combo stopped, the mistake's marker draws
    // it; without the line, nothing is said for it.
    let (a, _) = play(&with, &[(20.0, 20, 0.5)]);
    assert_eq!(spoken(&a), ["gameplay 20 combo", "gameplay retort"]);
    let (a, _) = play(without, &[(20.0, 20, 0.5)]);
    assert_eq!(spoken(&a), ["gameplay 20 combo"]);
    let marker = a.trace.entries().find(|e| e.kind == "mistake");
    assert_eq!(marker.map(|e| e.fate), Some(trace::Fate::Noted));
}

#[test]
fn a_pack_counting_its_own_way_speaks_its_counts() {
    // Powers of two, and More combo.
    let lines = [
        (Line::Combo(64), 1.0),
        (Line::Combo(128), 1.0),
        (Line::Combo(1024), 1.0),
        (Line::ComboOverflow, 1.0),
    ];
    let mut audio = Fake::default();
    let mut a = announcer(&lines, 0.0, None);
    let mut combo = 0;
    let mut t = 0.0;
    // A note every 0.2 s up to 1150 (the nth from 0.2 × (n − 1) s): 64
    // at 12.6 s, then 128 and 1024, More combo for 1100 (no line of its
    // own).
    while combo < 1150 {
        combo += 1;
        t += 0.2;
        run(&mut a, &mut audio, t - 0.2, t, |m| m.combo = combo);
    }
    assert_eq!(
        spoken(&a),
        [
            "gameplay 64 combo",
            "gameplay 128 combo",
            "gameplay 1024 combo",
            "gameplay combo overflow"
        ]
    );
    let said = a.trace.spoken()[0].1;
    assert!((said - TIMING.at(12.6)).abs() < 0.05, "{said}");
    // Hundreds it has no line for are only reported.
    assert!(a.trace.absent().contains(&"gameplay 100 combo".to_string()));
    // Two counts in one frame: the higher.
    let mut a = announcer(&lines, 0.0, None);
    run(&mut a, &mut audio, 0.0, 3.0, |m| m.combo = 60);
    run(&mut a, &mut audio, 3.0, 3.1, |m| m.combo = 130);
    assert_eq!(spoken(&a), ["gameplay 128 combo"]);
}

#[test]
fn the_end_is_cleared_or_failed_once() {
    let lines = [(Line::Cleared, 1.0), (Line::Failed, 1.0)];
    let mut audio = Fake::default();
    let mut a = announcer(&lines, 0.0, None);
    run(&mut a, &mut audio, 0.0, 1.0, |m| m.ended = true);
    assert_eq!(spoken(&a), ["gameplay cleared"]);
    let mut a = announcer(&lines, 0.0, None);
    run(&mut a, &mut audio, 0.0, 1.0, |m| {
        m.ended = true;
        m.failed = true;
    });
    assert_eq!(spoken(&a), ["gameplay failed"]);
}

#[test]
fn a_restart_opens_with_its_own_line_or_ready() {
    let mut audio = Fake::default();
    let mut a = announcer(&[(Line::Ready, 1.0), (Line::Restart, 1.2)], 5.0, None).restarted();
    a.tick(&mut audio, &at(-0.8, 0.0));
    assert_eq!(spoken(&a), ["gameplay restart"]);
    // A pack without it: ready.
    let mut a = announcer(&[(Line::Ready, 1.0)], 5.0, None).restarted();
    a.tick(&mut audio, &at(-0.8, 0.0));
    assert_eq!(spoken(&a), ["gameplay ready"]);
}

#[test]
fn a_full_combo_is_said_as_the_last_note_is_judged_then_cleared() {
    let lines = [
        (Line::FullComboW(1), 0.7),
        (Line::FullCombo, 0.9),
        (Line::Cleared, 1.0),
    ];
    let end = |a: &mut Announcer<f64>, audio: &mut Fake, full_combo: FullCombo| {
        run(a, audio, 0.0, 0.1, |m| {
            m.ended = true;
            m.full_combo = full_combo;
        });
        // The play's end: cleared waits for the full combo's voice.
        a.flush(audio);
    };
    let mut audio = Fake::default();
    // Its kind's line, cleared once it is said.
    let mut a = announcer(&lines, 0.0, None);
    end(&mut a, &mut audio, FullCombo::MarvelousFC);
    assert_eq!(spoken(&a), ["gameplay full combo w1", "gameplay cleared"]);
    let (fc, cleared) = (a.trace.spoken()[0].1, a.trace.spoken()[1].1);
    assert!((cleared - fc - 0.7).abs() < 1e-9);
    // A kind the pack lacks: the plain line; a plain full combo too.
    for kind in [FullCombo::PerfectFC, FullCombo::FC] {
        let mut a = announcer(&lines, 0.0, None);
        end(&mut a, &mut audio, kind);
        assert_eq!(spoken(&a), ["gameplay full combo", "gameplay cleared"]);
    }
    // None of them: cleared alone, at once.
    let mut a = announcer(&[(Line::Cleared, 1.0)], 0.0, None);
    end(&mut a, &mut audio, FullCombo::GreatFC);
    assert_eq!(spoken(&a), ["gameplay cleared"]);
    // No full combo: cleared.
    let mut a = announcer(&lines, 0.0, None);
    end(&mut a, &mut audio, FullCombo::None);
    assert_eq!(spoken(&a), ["gameplay cleared"]);
}

#[test]
fn a_battery_gauges_lives_lost_are_said_the_last_whatever_the_gate() {
    let lines = [
        (Line::LifeLost, 0.5),
        (Line::LastLife, 0.5),
        (Line::ComboStopped, 0.5),
        (Line::Failed, 0.5),
    ];
    let mut audio = Fake::default();
    let mut a = announcer(&lines, 0.0, None);
    run(&mut a, &mut audio, 0.0, 3.0, |m| {
        m.lives = Some(4);
        m.combo = 80;
    });
    // A life lost breaking the combo: its line, not `combo stopped`.
    run(&mut a, &mut audio, 3.0, 3.1, |m| m.lives = Some(3));
    // Another within two seconds: dropped; the last one left: said.
    run(&mut a, &mut audio, 3.1, 3.2, |m| m.lives = Some(2));
    run(&mut a, &mut audio, 3.2, 3.3, |m| m.lives = Some(1));
    // The one that fails the play: the fail's line.
    run(&mut a, &mut audio, 6.0, 6.1, |m| {
        m.lives = Some(0);
        m.failed = true;
        m.ended = true;
    });
    assert_eq!(
        spoken(&a),
        [
            "gameplay life lost",
            "gameplay last life",
            "gameplay failed"
        ]
    );
    assert_eq!(a.trace.dropped(), 1);
}

fn ending(grade: &str, full_combo: FullCombo, score: f64) -> Ending {
    Ending {
        quit: false,
        failed: false,
        grade: grade.to_string(),
        full_combo,
        score,
        near_next: false,
        combo_w4: false,
    }
}

#[test]
fn the_results_say_one_line_by_precedence_and_cheer() {
    let sm5 = presets::sm5().grades;
    let all = [
        (Line::Quit, 1.0),
        (Line::FirstClear, 1.0),
        (Line::NewRecord, 1.0),
        (Line::EvaluationFullCombo(1), 1.0),
        (Line::EvaluationFullCombo(4), 1.0),
        (Line::Grade(Grade::Aa), 1.0),
        (Line::Grade(Grade::B), 1.0),
        (Line::Grade(Grade::F), 1.0),
        (Line::Cheer, 1.0),
    ];
    let line = |prior: Option<Prior>, e: &Ending, w4: bool| {
        let mut audio = Fake::default();
        let mut a = announcer(&all, 0.0, prior);
        let e = Ending {
            combo_w4: w4,
            ..e.clone()
        };
        a.results(&mut audio, 200.0, &e, &sm5);
        spoken(&a)
    };
    let before = Prior {
        played: true,
        cleared: true,
        best: 0.9,
    };
    // A quit: its line alone.
    let quit = Ending {
        quit: true,
        ..ending("AA", FullCombo::None, 0.95)
    };
    assert_eq!(line(Some(before), &quit, false), ["evaluation quit"]);
    // The first clear, even of a record; then cheered.
    let first = Prior {
        played: true,
        cleared: false,
        best: 0.5,
    };
    assert_eq!(
        line(Some(first), &ending("AA", FullCombo::None, 0.95), false),
        ["evaluation first clear", "evaluation cheer"]
    );
    // A new best after an earlier play.
    assert_eq!(
        line(Some(before), &ending("B", FullCombo::None, 0.95), false),
        ["evaluation new record"]
    );
    // Not a best: the full combo, then the grade.
    assert_eq!(
        line(
            Some(before),
            &ending("AAAA", FullCombo::MarvelousFC, 0.8),
            false
        ),
        ["evaluation full combo w1", "evaluation cheer"]
    );
    assert_eq!(
        line(Some(before), &ending("B", FullCombo::None, 0.8), false),
        ["evaluation b"]
    );
    // A plain full combo is W4's only where the combo keeps on it.
    assert_eq!(
        line(Some(before), &ending("B", FullCombo::FC, 0.8), true),
        ["evaluation full combo w4"]
    );
    assert_eq!(
        line(Some(before), &ending("B", FullCombo::FC, 0.8), false),
        ["evaluation b"]
    );
    // A missing full combo line gives way to the grade (5.1 says nothing).
    assert_eq!(
        line(Some(before), &ending("AA", FullCombo::GreatFC, 0.8), false),
        ["evaluation aa", "evaluation cheer"]
    );
    // Failed: `e`, read as Etterna's `f`; no cheer.
    let failed = Ending {
        failed: true,
        ..ending("F", FullCombo::None, 0.3)
    };
    assert_eq!(line(Some(before), &failed, false), ["evaluation f"]);
    // A first play: a first clear, else the grade; its record only where
    // nothing else speaks.
    let none = Prior::default();
    assert_eq!(
        line(Some(none), &failed, false),
        ["evaluation f"],
        "a failed first play is no first clear"
    );
    let mut audio = Fake::default();
    let mut a = announcer(&[(Line::NewRecord, 1.0)], 0.0, Some(none));
    a.results(&mut audio, 200.0, &failed, &sm5);
    assert_eq!(spoken(&a), ["evaluation new record"]);
    // Autoplay or a replay (nothing known before): no clear, no record.
    assert_eq!(
        line(None, &ending("AA", FullCombo::None, 0.95), false),
        ["evaluation aa", "evaluation cheer"]
    );
    // The cheer once the line's voice ends (the director's results
    // queue, plan `announcer-revamp`, section 2.3), not 5.1's 2.5 s
    // after it.
    let mut audio = Fake::default();
    let mut a = announcer(&all, 0.0, None);
    a.results(
        &mut audio,
        200.0,
        &ending("AA", FullCombo::None, 0.9),
        &sm5,
    );
    assert!((a.trace.spoken()[1].1 - a.trace.spoken()[0].1 - 1.0).abs() < 1e-9);
}

#[test]
fn grades_become_the_old_seven_by_letter_or_by_place() {
    let g = |grades: &GradeTable, name: &str| old_grade(grades, name, false);
    // SM5's are the old seven.
    let sm5 = presets::sm5().grades;
    assert_eq!(g(&sm5, "AAAA"), Some(Grade::Aaaa));
    assert_eq!(g(&sm5, "D"), Some(Grade::D));
    assert_eq!(old_grade(&sm5, "F", true), Some(Grade::E));
    // DDI's eight from the top: Absolute Dito (a bot's too) the best
    // tier's lines, SSS the next, and so on down; its C and D the last.
    let ddi = presets::ddi().grades;
    let down: Vec<Option<Grade>> = [
        "Absolute Dito",
        "Absolute Bot",
        "SSS",
        "SS",
        "S",
        "A",
        "B",
        "C",
        "D",
    ]
    .iter()
    .map(|n| g(&ddi, n))
    .collect();
    assert_eq!(
        down,
        [
            Some(Grade::Aaaa),
            Some(Grade::Aaaa),
            Some(Grade::Aaa),
            Some(Grade::Aa),
            Some(Grade::A),
            Some(Grade::B),
            Some(Grade::C),
            Some(Grade::D),
            Some(Grade::D),
        ]
    );
    assert_eq!(old_grade(&ddi, "F", true), Some(Grade::E));
    assert_eq!(g(&ddi, "AAA"), None);
    // DDR's by letter.
    let ddr = presets::ddr_a().grades;
    assert_eq!(g(&ddr, "AAA"), Some(Grade::Aaa));
    assert_eq!(g(&ddr, "AA-"), Some(Grade::Aa));
    assert_eq!(g(&ddr, "D+"), Some(Grade::D));
    // ITG's seventeen by place, rounded as 5.1 does.
    let itg = presets::itg().grades;
    let by_place: Vec<Option<Grade>> = [
        "★★★★",
        "★★★",
        "★★",
        "★",
        "S+",
        "S-",
        "A+",
        "B",
        "B-",
        "C-",
        "D",
    ]
    .iter()
    .map(|n| g(&itg, n))
    .collect();
    assert_eq!(
        by_place,
        [
            Some(Grade::Aaaa),
            Some(Grade::Aaaa),
            Some(Grade::Aaa),
            Some(Grade::Aaa),
            Some(Grade::Aa),
            Some(Grade::Aa),
            Some(Grade::A),
            Some(Grade::B),
            Some(Grade::C),
            Some(Grade::D),
            Some(Grade::D),
        ]
    );
    // Dancing☆Onigiri's eleven, AP first.
    let danoni = presets::danoni().grades;
    assert_eq!(g(&danoni, "AP"), Some(Grade::Aaaa));
    assert_eq!(g(&danoni, "SS"), Some(Grade::Aaa));
    assert_eq!(g(&danoni, "D"), Some(Grade::D));
    // FFR has none.
    assert_eq!(g(&presets::ffr().grades, ""), None);
}

#[test]
fn what_is_not_there_is_reported_and_an_announcer_off_says_nothing() {
    let mut audio = Fake::default();
    // Being decoded, not yet: missing; never there: absent.
    let v = voice(&[]);
    v.borrow_mut().expect([Line::Cleared]);
    let mut a = Announcer::new(true, 1.0, None, TIMING, Some(0.0));
    a.set_voice(v);
    run(&mut a, &mut audio, 0.0, 0.1, |m| m.ended = true);
    a.results(
        &mut audio,
        200.0,
        &ending("B", FullCombo::None, 0.5),
        &presets::sm5().grades,
    );
    assert_eq!(a.trace.missing(), ["gameplay cleared"]);
    assert_eq!(a.trace.absent(), ["gameplay ready", "evaluation b"]);
    // Off (calibration), or without a voice: nothing at all.
    let mut a = Announcer::new(false, 1.0, None, TIMING, Some(0.0));
    a.set_voice(voice(&[(Line::Cleared, 1.0)]));
    run(&mut a, &mut audio, 0.0, 0.1, |m| m.ended = true);
    let mut b: Announcer<f64> = Announcer::new(true, 1.0, None, TIMING, Some(0.0));
    run(&mut b, &mut audio, 0.0, 0.1, |m| m.ended = true);
    assert!(a.trace.is_empty() && b.trace.is_empty());
    assert!(audio.voiced.is_empty());
}

#[test]
fn a_menu_line_waits_for_its_sound_while_it_is_due() {
    let v: SharedVoice<f64> = Rc::new(RefCell::new(Voice::default()));
    let mut m = MenuVoice::new("bundled:x".into(), v.clone());
    let len = |b: &f64| *b;
    let said = |s: MenuSaid<f64>| s.say;
    // Not decoded yet: it waits.
    assert_eq!(said(m.ask(Line::SelectMusicIntro, 10.0, len)), None);
    assert!(m.waiting());
    assert_eq!(said(m.poll(10.5, len)), None);
    // Decoded while due: spoken once.
    v.borrow_mut().add(Line::SelectMusicIntro, 2.0);
    assert_eq!(said(m.poll(11.0, len)), Some((Line::SelectMusicIntro, 2.0)));
    assert!(!m.waiting());
    assert_eq!(said(m.poll(11.1, len)), None);
    // There at once: spoken, nothing waits.
    assert_eq!(
        said(m.ask(Line::SelectMusicIntro, 20.0, len)),
        Some((Line::SelectMusicIntro, 2.0))
    );
    assert!(!m.waiting());
    // Decoded too late: dropped.
    let comment = Line::SelectMusic(ddi_library::announcer::Comment::New);
    assert_eq!(said(m.ask(comment, 30.0, len)), None);
    v.borrow_mut().add(comment, 1.0);
    assert_eq!(said(m.poll(30.0 + MENU_WAIT + 0.01, len)), None);
    assert!(!m.waiting());
    // A line asked for replaces the one waiting.
    let hard = Line::SelectMusic(ddi_library::announcer::Comment::Hard);
    assert_eq!(said(m.ask(hard, 40.0, len)), None);
    assert_eq!(said(m.ask(comment, 40.5, len)), Some((comment, 1.0)));
    assert!(!m.waiting());
    v.borrow_mut().add(hard, 1.0);
    assert_eq!(said(m.poll(41.0, len)), None);
}

/// In a scene, the example is said at the voice's volume and what is
/// said around it quieter, whichever comes first.
#[test]
fn a_scenes_example_stands_out() {
    let lines = [(Line::Ready, 0.5), (Line::HereWeGo, 0.5)];
    let volumes = |example: Option<Line>| {
        let mut a = announcer(&lines, 10.0, None).for_example(example);
        let mut audio = Fake::default();
        a.say(&mut audio, &[Line::Ready], 1.0, 1.0);
        a.say(&mut audio, &[Line::HereWeGo], 2.0, 2.0);
        audio.voiced.iter().map(|v| v.2).collect::<Vec<_>>()
    };
    let around = 0.5 * scene::AROUND_EXAMPLE;
    assert_eq!(volumes(None), [0.5, 0.5]);
    assert_eq!(volumes(Some(Line::Ready)), [0.5, around]);
    assert_eq!(volumes(Some(Line::HereWeGo)), [around, 0.5]);
    assert_eq!(volumes(Some(Line::Combo(100))), [around, around]);
}

/// What speaks in the place of a line with no recording is its example.
#[test]
fn what_stands_in_is_the_example() {
    let mut a = announcer(&[(Line::Ready, 0.5)], 10.0, None).for_example(Some(Line::Restart));
    let mut audio = Fake::default();
    a.say(&mut audio, &Line::Restart.chain(), 1.0, 1.0);
    assert_eq!(audio.voiced[0].2, 0.5);
}

/// A take a pack says for several lines (reuse) is never said twice in a
/// row through two of them: the line's next take comes first, the one
/// passed over after it; sounds of no file told are as before.
#[test]
fn a_take_of_two_lines_is_not_said_twice_in_a_row() {
    let mut v: Voice<&str> = Voice::default();
    v.add_sound(
        Line::Combo(100),
        None,
        Some("shared/awesome.ogg"),
        None,
        "awesome",
        0.0,
    );
    v.add_sound(
        Line::Cheer,
        None,
        Some("shared/awesome.ogg"),
        None,
        "awesome",
        0.0,
    );
    v.add_sound(Line::Cheer, None, Some("cheer/yes.ogg"), None, "yes", 0.0);
    assert_eq!(v.next(Line::Combo(100)), Some((Line::Combo(100), &"awesome")));
    assert_eq!(v.peek(Line::Cheer), Some((Line::Cheer, &"yes")));
    assert_eq!(v.next(Line::Cheer), Some((Line::Cheer, &"yes")));
    assert_eq!(v.next(Line::Cheer), Some((Line::Cheer, &"awesome")));
    // Its only take is said again, there being no other.
    assert_eq!(v.next(Line::Combo(100)), Some((Line::Combo(100), &"awesome")));
    let mut plain: Voice<&str> = Voice::default();
    plain.add(Line::Ready, "a");
    plain.add(Line::Ready, "b");
    assert_eq!(plain.next(Line::Ready), Some((Line::Ready, &"a")));
    assert_eq!(plain.next(Line::Ready), Some((Line::Ready, &"b")));
    assert_eq!(plain.next(Line::Ready), Some((Line::Ready, &"a")));
}

/// A resolved announcer's lines take turns apart from another choice's.
#[test]
fn each_language_has_shuffles_of_its_own() {
    use ddi_library::announcer::Kept;
    let mut kept = Kept {
        name: "Two".into(),
        ..Kept::default()
    };
    kept.lines.insert(
        "gameplay ready".into(),
        (0..6).map(|i| format!("gameplay ready/{i}.ogg").into()).collect(),
    );
    let en = Kept {
        choice: "en".into(),
        ..kept.clone()
    };
    let mut bags = Bags::new(7);
    assert_eq!(wanted(&en, 10, true, &mut bags).len(), 1);
    // The other language's bag is its own.
    let ja = Kept {
        choice: "ja".into(),
        ..kept
    };
    assert_eq!(wanted(&ja, 10, true, &mut bags).len(), 1);
    assert_eq!(
        (en.bag_key().as_str(), ja.bag_key().as_str()),
        ("two#en", "two#ja")
    );
    let keys: BTreeSet<&str> = bags.turns.keys().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, BTreeSet::from(["two#en", "two#ja"]));
}

/// A sound made here as an announcer's line with a reverb: `voice`
/// seconds of a voice (two tones at 0.5 and 0.05) at 48 kHz, then `tail`
/// seconds of it falling from 26 dB under the voice by 40 dB a second;
/// its length and its tail as `ddi_library::announcer::tail` measures it
/// from the samples (`voice-tail-v0`).
pub(super) fn tailed_sound(voice: f64, tail: f64) -> (f64, f64) {
    let rate = 48_000u32;
    let n = |s: f64| (s * f64::from(rate)).round() as usize;
    let tone = |i: usize| {
        let t = i as f64 / f64::from(rate);
        0.5 * (t * 220.0 * std::f64::consts::TAU).sin()
            + 0.05 * (t * 1_310.0 * std::f64::consts::TAU).sin()
    };
    let mut samples: Vec<f32> = (0..n(voice)).map(|i| tone(i) as f32).collect();
    for k in 0..n(tail) {
        let db = -26.0 - 40.0 * k as f64 / f64::from(rate);
        samples.push((tone(n(voice) + k) * 10f64.powf(db / 20.0)) as f32);
    }
    let length = samples.len() as f64 / f64::from(rate);
    (length, ddi_library::announcer::tail::tail(&[samples], rate))
}

/// `voice-tail-v0` in a play: the full combo's line said with a tail,
/// cleared follows at the end of its voice, over its tail; a sound
/// without one (a StepMania pack's) as before, at its end.
#[test]
fn cleared_follows_the_full_combo_s_voice_not_its_tail() {
    let sound = tailed_sound(1.0, 0.7);
    assert!((sound.1 - 0.7).abs() <= 0.01, "{sound:?}");
    for (tail, after) in [(sound.1, sound.0 - sound.1), (0.0, sound.0)] {
        let mut v = Voice::default();
        for line in [Line::FullComboW(1), Line::Cleared] {
            v.expect([line]);
            v.add_tailed(line, sound.0, tail);
        }
        let mut a = Announcer::new(true, 0.5, None, TIMING, Some(1.0));
        a.set_voice(Rc::new(RefCell::new(v)));
        let mut audio = Fake::default();
        let mut m = at(5.0, 1.0 / 60.0);
        m.ended = true;
        m.full_combo = FullCombo::MarvelousFC;
        a.tick(&mut audio, &m);
        a.flush(&mut audio);
        assert_eq!(spoken(&a), ["gameplay full combo w1", "gameplay cleared"]);
        let starts: Vec<f64> = a.trace.spoken().iter().map(|(_, t)| *t).collect();
        assert!((starts[1] - starts[0] - after).abs() < 1e-9, "{starts:?}");
    }
}

/// Round BT2: the web loader's failures are records as desktop's: the
/// kind alone; ours named with the file that failed, the game's own; an
/// imported announcer neither by its name nor by its file, the person's.
#[test]
fn an_announcer_s_failures_say_a_file_of_ours_and_nothing_of_the_person_s() {
    let cap = ddi_log::testing::capture("info");
    not_read(
        "bundled:clank",
        "not decoded",
        Some("en/gameplay ready/said.ogg"),
    );
    not_read("my own voice", "not read", Some("Secret Folder/ready.ogg"));
    not_read("my own voice", "not opened", None);
    sample_not_played("my own voice", "not played");
    script_stopped("my own voice", &"announcer.lua:3: boom");
    script_stopped("bundled:clank", &"announcer.lua:3: boom");
    let records = cap.records();
    assert_eq!(records.len(), 6, "{records:#?}");
    for r in &records {
        assert_eq!(
            (r.level, r.target.as_ref()),
            (ddi_log::Level::Warn, "ddi::announcer")
        );
    }
    let text = |r: &ddi_log::Record, f: &str| match r.field(f) {
        Some(ddi_log::Value::Str(s)) => Some(s.to_string()),
        None => None,
        other => panic!("{other:?}"),
    };
    let ours = &records[0];
    assert_eq!(ours.message, "the announcer's sounds were not read");
    assert_eq!(text(ours, "announcer").as_deref(), Some("bundled:clank"));
    assert_eq!(text(ours, "kind").as_deref(), Some("not decoded"));
    assert_eq!(
        text(ours, "file").as_deref(),
        Some("en/gameplay ready/said.ogg")
    );
    let kinds: Vec<_> = records[1..4]
        .iter()
        .map(|r| text(r, "kind").unwrap())
        .collect();
    assert_eq!(kinds, ["not read", "not opened", "not played"]);
    assert_eq!(records[3].message, "the announcer's sample was not played");
    // Round LG2: a script's stop the same way, both shells.
    assert_eq!(records[4].message, "its script stopped: its folders speak");
    assert_eq!(text(&records[5], "announcer").as_deref(), Some("bundled:clank"));
    let records = &records[..5];
    for r in &records[1..] {
        assert_eq!(text(r, "announcer").as_deref(), Some("imported"));
        assert_eq!(text(r, "file"), None);
        let all = format!("{r:?}");
        assert!(!all.contains("Secret") && !all.contains("my own"), "{all}");
    }
}

mod ends;
mod held;
mod golden;
mod marks;

/// The shells fade a cut line over the rules' fade (`AudioBackend::stop`
/// asked for [`CUT_FADE`]).
#[test]
fn the_cut_fade_is_the_rules() {
    assert_eq!(CUT_FADE, rules().cut.fade);
    const { assert!(CUT_FADE >= ddi_voice_director::MIN_FADE) };
}

/// A pack with only StepMania's folders (round S2a: other packs never
/// worse) speaks through each kind of play: a play's opening, combo
/// lines, break, comment and end (cleared where it has no full combo
/// line of ours); a quick restart opening with ready; a stage, opened
/// with ready, its combo lines and cleared; the results' grade and
/// cheer; song select's intro, cut by the start's comment. Under DDI
/// (round S2b) the lamp's line falls back on StepMania's full combo
/// folders,
/// the grade's on today's letters, and a stage's places, lines of ours
/// alone, say nothing.
#[test]
fn a_stepmania_pack_speaks_through_each_kind_of_play() {
    use ddi_library::announcer::Origin;
    let lines: Vec<(Line, f64)> = Line::all()
        .into_iter()
        .filter(|l| l.origin() == Origin::StepMania)
        .map(|l| (l, 1.0))
        .collect();
    assert!(
        lines
            .iter()
            .all(|(l, _)| !matches!(l, Line::FullCombo | Line::Restart))
    );
    let theirs = |said: &[String]| {
        said.iter()
            .all(|f| Line::parse(f).is_some_and(|l| l.origin() == Origin::StepMania))
    };
    // A play of one's own.
    let mut audio = Fake::default();
    let mut a = announcer(&lines, 5.0, None).with_ahead(ahead_of(5.0, 0.25, 400));
    run(&mut a, &mut audio, -0.8, 5.0, |_| {});
    run(&mut a, &mut audio, 5.0, 8.0, |m| m.combo = 100);
    run(&mut a, &mut audio, 8.0, 9.0, |m| m.combo = 0);
    run(&mut a, &mut audio, 9.0, 21.0, |m| m.combo = 30);
    run(&mut a, &mut audio, 21.0, 21.1, |m| {
        m.combo = 30;
        m.ended = true;
        m.full_combo = FullCombo::FC;
    });
    a.flush(&mut audio);
    let said = spoken(&a);
    assert_eq!(
        said,
        [
            "gameplay ready",
            "gameplay here we go normal",
            "gameplay 100 combo",
            "gameplay combo stopped",
            "gameplay comment good",
            "gameplay cleared"
        ]
    );
    assert!(a.trace.missing().is_empty());
    // A quick restart: ready in its place.
    let mut a = announcer(&lines, 5.0, None).restarted();
    a.tick(&mut audio, &at(-0.8, 0.0));
    assert_eq!(spoken(&a)[0], "gameplay ready");
    // A stage: ready for its opening, its combo lines, cleared.
    let mut a = announcer(&lines, 5.0, None).in_stage(ddi_library::announcer::Battle::StageBegin);
    run(&mut a, &mut audio, -0.8, 5.0, |_| {});
    run(&mut a, &mut audio, 5.0, 8.0, |m| m.combo = 100);
    run(&mut a, &mut audio, 8.0, 8.1, |m| {
        m.combo = 100;
        m.ended = true;
    });
    a.stage_play_end(&mut audio, TIMING.at(8.1));
    a.flush(&mut audio);
    let said = spoken(&a);
    assert_eq!(
        said,
        [
            "gameplay ready",
            "gameplay here we go normal",
            "gameplay 100 combo",
            "gameplay cleared"
        ]
    );
    assert!(theirs(&said));
    // The results.
    let mut a = announcer(&lines, 0.0, None);
    a.results(
        &mut audio,
        200.0,
        &ending("AA", FullCombo::None, 0.95),
        &presets::sm5().grades,
    );
    assert_eq!(spoken(&a), ["evaluation aa", "evaluation cheer"]);
    // Under DDI: a lamp's line, StepMania's results folder of its full
    // combo in its place (the play's full combo lines are ours)…
    use ddi_engine::rules::ddi::Lamp as DdiLamp;
    for (lamp, full, said) in [
        (DdiLamp::GloriousFullCombo, FullCombo::PerfectFC, "evaluation full combo w2"),
        (DdiLamp::BreakFlag, FullCombo::None, "gameplay cleared"),
        (DdiLamp::AbsoluteDito, FullCombo::MarvelousFC, "gameplay cleared"),
    ] {
        let mut a = announcer(&lines, 5.0, None);
        run(&mut a, &mut audio, 5.0, 5.1, |m| {
            m.combo = 30;
            m.ended = true;
            m.full_combo = full;
            m.lamp = Some(lamp);
        });
        a.flush(&mut audio);
        assert_eq!(spoken(&a).last().map(String::as_str), Some(said), "{lamp:?}");
    }
    // …the grade's line, today's letter (Absolute Dito's `aaaa`, the
    // `aaaaa` before it being Etterna's)…
    let ddi = presets::ddi().grades;
    for (grade, said) in [("S", "evaluation a"), (ddi_engine::rules::ddi::ABSOLUTE_DITO, "evaluation aaaa")] {
        let mut a = announcer(&lines, 0.0, None);
        a.results(&mut audio, 200.0, &ending(grade, FullCombo::None, 0.9), &ddi);
        assert_eq!(spoken(&a).first().map(String::as_str), Some(said), "{grade}");
    }
    // …and a stage's standings nothing.
    let mut a = announcer(&lines, 0.0, None).in_stage(ddi_library::announcer::Battle::StageBegin);
    let standing = ddi_ui::screens::results::Standing {
        place: 2,
        shared: false,
        before: Some(3),
        after: 2,
        after_shared: false,
        final_stage: true,
    };
    a.stage_standing(&mut audio, 200.0, ddi_ui::screens::results::StandingCue::AtOnce, &standing);
    assert!(spoken(&a).is_empty(), "{:?}", spoken(&a));
    // Song select: the intro, cut by the start's comment.
    let menu: SharedVoice<f64> = voice(&lines);
    let mut m = MenuVoice::new("x".into(), menu);
    let len = |b: &f64| *b;
    let intro = m.ask(Line::SelectMusicIntro, 10.0, len);
    assert_eq!(intro.say.map(|s| s.0), Some(Line::SelectMusicIntro));
    m.started(7);
    let general = Line::SelectMusic(ddi_library::announcer::Comment::General);
    let comment = m.ask(general, 10.4, len);
    assert_eq!(comment.cut, Some((7, CUT_FADE)));
    assert_eq!(comment.say.map(|s| s.0), Some(general));
}

/// The game's fallbacks are one table, the library's chains
/// (`Line::chain`): the director's draft (`ddi_voice_director::
/// draft_fallbacks`, which the study reads) names only the lines that have
/// none there (round EA, B2): step 5's comments (round S5b), which fall
/// back on the chart's own comment by StepMania's rule (`Asked`) and which
/// the draft, with no chart, stands in for with general. (The marks left
/// it in round MK2, once the library knew them.)
#[test]
fn the_draft_s_fallbacks_are_only_for_lines_without_a_chain() {
    let drafted: Vec<String> = ddi_voice_director::draft_fallbacks()
        .into_keys()
        .filter_map(|folder| {
            let line = Line::parse(&folder)?;
            assert_eq!(line.chain(), [line], "{folder}");
            Some(folder)
        })
        .collect();
    assert_eq!(
        drafted,
        [
            "select music comment chasing",
            "select music comment comfortable",
            "select music comment favorite",
            "select music comment stretch",
        ]
    );
    for folder in &drafted {
        assert!(
            matches!(Line::parse(folder), Some(Line::SelectMusic(c)) if !c.stepmanias()),
            "{folder}"
        );
    }
}

/// Under DDI the results say a queue (plan `announcer-revamp`, section
/// 2.21, round S2b): the grade's own line as it lands, then first clear
/// or new record, then near the next letter, then the cheer for SS or
/// better, each as the one before ends; a fail `evaluation e` alone, a
/// quit its own line alone. A press that skips the reveal says the first
/// at once and drops the rest (O18). A pack of StepMania's folders alone
/// hears the grade by StepMania's seven.
#[test]
fn under_ddi_the_results_say_the_grade_then_what_follows_it() {
    use ddi_library::announcer::Letter;
    let ddi = presets::ddi().grades;
    let all = [
        (Line::Quit, 1.0),
        (Line::FirstClear, 1.0),
        (Line::NewRecord, 1.0),
        (Line::NearNext, 1.0),
        (Line::EvaluationFullCombo(1), 1.0),
        (Line::Letter(Letter::Ss), 1.0),
        (Line::Letter(Letter::B), 1.0),
        (Line::Letter(Letter::Absolute), 1.0),
        (Line::Grade(Grade::Aa), 1.0),
        (Line::Grade(Grade::E), 1.0),
        (Line::Cheer, 1.0),
    ];
    let said = |lines: &[(Line, f64)], prior: Option<Prior>, e: &Ending, landed: Landed| {
        let mut audio = Fake::default();
        let mut a = announcer(lines, 0.0, prior);
        a.results_landed(&mut audio, 200.0, e, &ddi, landed);
        let starts: Vec<f64> = audio.voiced.iter().map(|v| v.1).collect();
        (spoken(&a), starts)
    };
    let before = Prior {
        played: true,
        cleared: true,
        best: 0.9,
    };
    let near = |grade, score| Ending {
        near_next: true,
        ..ending(grade, FullCombo::None, score)
    };
    // A record near the next letter: each in turn, a second apart.
    let (lines, starts) = said(&all, Some(before), &near("B", 0.95), Landed::Revealed);
    assert_eq!(
        lines,
        [
            "evaluation grade b",
            "evaluation new record",
            "evaluation near next"
        ]
    );
    assert_eq!(starts.len(), 3);
    for w in starts.windows(2) {
        assert!((w[1] - w[0] - 1.0).abs() < 1e-9, "{starts:?}");
    }
    // A first clear of SS, a full combo among it: no full combo's line
    // (the play's end said the lamp), the cheer last.
    let first = Prior {
        played: false,
        cleared: false,
        best: 0.0,
    };
    let (lines, _) = said(
        &all,
        Some(first),
        &ending("SS", FullCombo::MarvelousFC, 0.97),
        Landed::Revealed,
    );
    assert_eq!(
        lines,
        [
            "evaluation grade ss",
            "evaluation first clear",
            "evaluation cheer"
        ]
    );
    // Autoplay and replays (no prior): the grade and the cheer.
    let (lines, _) = said(
        &all,
        None,
        &ending(
            ddi_engine::rules::ddi::ABSOLUTE_BOT,
            FullCombo::MarvelousFC,
            1.0,
        ),
        Landed::Revealed,
    );
    assert_eq!(lines, ["evaluation grade absolute", "evaluation cheer"]);
    // A fail, a quit: one line.
    let failed = Ending {
        failed: true,
        near_next: false,
        ..ending("F", FullCombo::None, 0.3)
    };
    assert_eq!(
        said(&all, Some(before), &failed, Landed::Revealed).0,
        ["evaluation e"]
    );
    let quit = Ending {
        quit: true,
        ..ending("B", FullCombo::None, 0.95)
    };
    assert_eq!(
        said(&all, Some(before), &quit, Landed::Revealed).0,
        ["evaluation quit"]
    );
    // Skipped: the first, the rest dropped as skipped.
    let mut audio = Fake::default();
    let mut a = announcer(&all, 0.0, Some(before));
    a.results_landed(
        &mut audio,
        200.0,
        &near("B", 0.95),
        &ddi,
        Landed::Skipped,
    );
    assert_eq!(spoken(&a), ["evaluation grade b"]);
    assert_eq!(a.trace.dropped(), 2, "{:?}", a.trace);
    // StepMania's folders alone: the letters by StepMania's seven, no
    // near next (no folder), the cheer.
    let sm_only: Vec<(Line, f64)> = all
        .iter()
        .copied()
        .filter(|(l, _)| !matches!(l, Line::Letter(_) | Line::NearNext))
        .collect();
    let (lines, _) = said(&sm_only, Some(before), &near("SS", 0.8), Landed::Revealed);
    assert_eq!(lines, ["evaluation aa", "evaluation cheer"]);
}

/// A battle stage's places on its results, as its standings show them
/// (plan `announcer-revamp`, section 2.21 and section 2.14, items 21 to
/// 26): the place as the points come in, the change as the rows slide,
/// both in turn at once, none where a press skipped with the places
/// known, nothing more after a press during the slide; a pack of today's
/// battle lines alone hears won, not won and drawn in their place.
#[test]
fn a_stage_s_places_are_said_as_its_standings_show_them() {
    use ddi_ui::screens::results::{Standing, StandingCue as Cue};
    let lines = [
        (Line::Letter(ddi_library::announcer::Letter::S), 1.0),
        (Line::Battle(Battle::StageSecond), 1.0),
        (Line::Battle(Battle::StandingsUp), 1.0),
        (Line::Battle(Battle::MatchFirstShared), 1.0),
        (Line::Battle(Battle::StageWon), 1.0),
        (Line::Battle(Battle::StageNotWon), 1.0),
        (Line::Battle(Battle::MatchDrawn), 1.0),
    ];
    let stage = |lines: &[(Line, f64)]| {
        let mut a = Announcer::new(true, 0.5, None, TIMING, Some(1.0)).in_stage(Battle::StageBegin);
        a.set_voice(voice(lines));
        a
    };
    let middle = Standing {
        place: 2,
        shared: false,
        before: Some(3),
        after: 2,
        after_shared: false,
        final_stage: false,
    };
    let last = Standing {
        place: 1,
        shared: false,
        before: Some(2),
        after: 1,
        after_shared: true,
        final_stage: true,
    };
    // Points, then rows: each at its cue.
    let mut audio = Fake::default();
    let mut a = stage(&lines);
    a.stage_standing(&mut audio, 300.0, Cue::Points, &middle);
    a.stage_standing(&mut audio, 302.0, Cue::Rows, &middle);
    assert_eq!(spoken(&a), ["battle stage second", "battle standings up"]);
    assert!((audio.voiced[1].1 - audio.voiced[0].1 - 2.0).abs() < 1e-9);
    // The final stage: the match's place; a shared first by its own line.
    let mut audio = Fake::default();
    let mut a = stage(&lines);
    a.stage_standing(&mut audio, 300.0, Cue::AtOnce, &last);
    assert_eq!(
        spoken(&a),
        ["battle stage won", "battle match first shared"]
    );
    assert!(
        (audio.voiced[1].1 - audio.voiced[0].1 - 1.0).abs() < 1e-9,
        "in turn"
    );
    // Unchanged, or the first stage: no change said.
    for before in [Some(2), None] {
        let mut audio = Fake::default();
        let mut a = stage(&lines);
        a.stage_standing(
            &mut audio,
            300.0,
            Cue::AtOnce,
            &Standing { before, ..middle },
        );
        assert_eq!(spoken(&a), ["battle stage second"], "{before:?}");
    }
    // Skipped with the places known: dropped by the press.
    let mut audio = Fake::default();
    let mut a = stage(&lines);
    let skipped = Ending {
        near_next: false,
        ..ending("S", FullCombo::None, 0.9)
    };
    a.results_landed(
        &mut audio,
        299.0,
        &skipped,
        &presets::ddi().grades,
        Landed::Skipped,
    );
    a.stage_standing(&mut audio, 299.0, Cue::Skipped, &middle);
    assert_eq!(spoken(&a), ["evaluation grade s"]);
    assert_eq!(a.trace.dropped(), 2, "{:?}", a.trace);
    // A press during the slide: the place fades, nothing more.
    let mut audio = Fake::default();
    let mut a = stage(&lines);
    a.stage_standing(&mut audio, 300.0, Cue::Points, &middle);
    a.stage_standing(&mut audio, 300.4, Cue::Pressed, &middle);
    assert_eq!(spoken(&a), ["battle stage second"]);
    assert_eq!(audio.stopped.len(), 1, "faded");
    // Today's battle lines alone: not won for a second place.
    let today: Vec<(Line, f64)> = lines
        .iter()
        .copied()
        .filter(|(l, _)| {
            matches!(
                l,
                Line::Battle(Battle::StageWon | Battle::StageNotWon | Battle::MatchDrawn)
            )
        })
        .collect();
    let mut audio = Fake::default();
    let mut a = stage(&today);
    a.stage_standing(&mut audio, 300.0, Cue::AtOnce, &middle);
    assert_eq!(spoken(&a), ["battle stage not won"]);
}

/// A ten-minute play's frames (60 a second) on announcer `a`: the combo
/// rising a note every quarter second and broken every forty seconds,
/// the life wandering; the nanoseconds a frame, the lines said.
fn ten_minutes(a: &mut Announcer<f64>) -> (f64, usize) {
    let mut audio = Fake::default();
    let frames = 600 * 60;
    let started = std::time::Instant::now();
    for k in 0..frames {
        let t = k as f64 / 60.0;
        let mut m = at(t, 1.0 / 60.0);
        m.combo = ((t % 40.0) * 4.0) as u32;
        m.life = 0.5 + 0.4 * (t / 37.0).sin() as f32;
        m.danger = m.life < 0.2;
        a.tick(&mut audio, &m);
    }
    let ns = started.elapsed().as_nanos() as f64 / frames as f64;
    (ns, a.trace.spoken().len())
}

/// A frame's cost (round S2c: the announcer log), by hand, never
/// asserted on: a play as before, one keeping its log, its replays
/// saying the stored lines and telling the stored moments again.
/// `cargo test -p ddi-session --lib frame_cost -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, by hand"]
fn frame_cost() {
    let lines: Vec<(Line, f64)> = Line::all()
        .into_iter()
        .filter(|l| speaks(*l))
        .enumerate()
        .map(|(i, l)| (l, 0.6 + 0.01 * i as f64))
        .collect();
    let made = |made: Made| {
        let mut v = Voice::default();
        for (i, &(line, len)) in lines.iter().enumerate() {
            v.expect([line]);
            let path = format!("{}/{i}.ogg", line.folder());
            v.add_take(line, TakeId::of(&path, path.as_bytes()), len, 0.0);
        }
        v.set_made(made);
        Rc::new(RefCell::new(v))
    };
    for round in 0..3 {
        // The chart ahead: a note every quarter second from 2 s.
        let ahead = || ahead_of(2.0, 0.25, 2392);
        let began = std::time::Instant::now();
        let _ = ahead();
        println!(
            "{round}: the chart ahead read: {:.1} µs",
            began.elapsed().as_nanos() as f64 / 1000.0
        );
        let mut before = announcer(&lines, 2.0, None).with_ahead(ahead());
        let (ns, said) = ten_minutes(&mut before);
        println!("{round}: as before: {ns:.0} ns a frame, {said} lines");
        let mut logged = Announcer::new(true, 0.5, None, TIMING, Some(2.0))
            .logged()
            .with_ahead(ahead());
        logged.set_voice(made(Made::Play {
            id: "voice".into(),
            choice: "en".into(),
            seed: 1,
        }));
        let (ns, said) = ten_minutes(&mut logged);
        let log = logged.log().unwrap();
        println!(
            "{round}: logged: {ns:.0} ns a frame, {said} lines; log {} moments, {} lines, {} bytes",
            log.moments.len(),
            log.lines.len(),
            log.pack().len()
        );
        let began = std::time::Instant::now();
        let text = log.to_text();
        let read = AnnouncerLog::read(&text).unwrap();
        println!(
            "{round}: kept and read back: {:.1} µs",
            began.elapsed().as_nanos() as f64 / 1000.0
        );
        for (name, m) in [("stored", Made::Stored), ("told again", Made::Seeded)] {
            let mut r = Announcer::new(true, 0.5, None, TIMING, Some(2.0)).replaying(read.clone());
            r.set_voice(made(m));
            let (ns, said) = ten_minutes(&mut r);
            println!("{round}: replay, {name}: {ns:.0} ns a frame, {said} lines");
        }
    }
}

/// Round S10: each level's rules as the game runs them, serialized, byte
/// for byte as pinned; Normal's are [`the_rules_serialize_as_pinned`]'s.
#[test]
fn the_levels_rules_serialize_as_pinned() {
    use ddi_voice_director::Level;
    assert!(std::ptr::eq(rules_at(Level::Normal), rules()));
    // Each with its pin now, before round EA's routine tag (B1), before
    // its restart tag (B5), before its B3 (the study's switches gone), and
    // before round FD's quiet marker (proposed), which alone moved them.
    let pins = [
        (
            Level::None,
            (14374, "ddd331ea87837e3c7d741e67d3380610"),
            (14167, "dc50ae85d6ba3cf586e8ad60674ca78b"),
            (14148, "d298a3cb0cd496cbc6bd860dbe46ff6f"),
            (14551, "039c76eea5c850540575279bcefa6922"),
            "672c1d8d763c9543ee1813c88165e7c3",
        ),
        (
            Level::Sparse,
            (14433, "6f9a2425d13fd6264dcd68c9205cc3de"),
            (14226, "2c0e2c3b3a18b0c22ae0d9fe82843029"),
            (14207, "dce904b28ba3285d90404a92befd6935"),
            (14610, "6b5925a7894bad17fcd25107aef2dcda"),
            "4acc9a3ac08b9be7c6275f8230b4b1cb",
        ),
        (
            Level::Noisy,
            (14373, "0f08dadb4895ea02a51ff259128f2ffa"),
            (14166, "7b3e23d5ae41210663787e7a803a110d"),
            (14147, "cca0c949bc6653fc0c037ff6c18f28f9"),
            (14550, "964d8c58564c5430d4e26bc65dc7dc18"),
            "45051abb6e5d27293a20e8eb31452b11",
        ),
    ];
    let quiet = untagged(&serde_json::to_string(rules().kind("remarks_quiet").unwrap()).unwrap());
    // Review 8: the mark tagged as the play's own outcome, 15 bytes more,
    // nothing else.
    let review8 = [
        (Level::None, (14389, "99191edd02577467b9e9bdc15bcbb993")),
        (Level::Sparse, (14448, "3db99fa369ab30a371ec4a876fa56d3d")),
        (Level::Noisy, (14388, "4b121f17b506aa319212efc7e3594339")),
    ];
    // Review 8's follow-up: the kind `knockout_standing`, 197 bytes more,
    // nothing else.
    let knockout = [
        (Level::None, (14586, "6c32ca5bcd5bc5f7511484d15b810c0a")),
        (Level::Sparse, (14645, "87723731580e033eff85fcac5be39508")),
        (Level::Noisy, (14585, "8ac9655f0bd9fb87bd7f0fcc15f23b5c")),
    ];
    for (((level, now, b1, b3, (len, hash), before), (_, pin)), (_, ko)) in
        pins.into_iter().zip(review8).zip(knockout)
    {
        let json = serde_json::to_string(rules_at(level)).unwrap();
        let h = TakeId::of("", json.as_bytes()).hash;
        assert_eq!(
            (json.len(), format!("{h:032x}")),
            (ko.0, ko.1.to_string()),
            "{level:?}"
        );
        let json = without_knockout_standing(&json, rules_at(level));
        let h = TakeId::of("", json.as_bytes()).hash;
        assert_eq!(
            (json.len(), format!("{h:032x}")),
            (pin.0, pin.1.to_string()),
            "{level:?} before review 8's follow-up"
        );
        let json = without_mark_outcome(&json);
        let h = TakeId::of("", json.as_bytes()).hash;
        assert_eq!(
            (json.len(), format!("{h:032x}")),
            (now.0, now.1.to_string()),
            "{level:?} before review 8's mark tag"
        );
        let json = untagged(&json);
        let h = TakeId::of("", json.as_bytes()).hash;
        assert_eq!(
            (json.len(), format!("{h:032x}")),
            (b1.0, b1.1.to_string()),
            "{level:?} before round EA's routine tag"
        );
        let json = without_restart_tag(&json);
        let h = TakeId::of("", json.as_bytes()).hash;
        assert_eq!(
            (json.len(), format!("{h:032x}")),
            (b3.0, b3.1.to_string()),
            "{level:?} before round EA's restart tag"
        );
        // Before round EA, B3: the study's switches back, and nothing
        // else.
        let json = with_study_switches(&json);
        let h = TakeId::of("", json.as_bytes()).hash;
        assert_eq!(
            (json.len(), format!("{h:032x}")),
            (len, hash.to_string()),
            "{level:?} before round EA"
        );
        let was = json.replacen(&format!(",{quiet}"), "", 1);
        let h = TakeId::of("", was.as_bytes()).hash;
        assert_eq!(format!("{h:032x}"), before, "{level:?} before round FD");
    }
}

/// The switches only the study read are gone from the rules (round EA,
/// B3): O21's results' shape, O20's end's full combo and Absolute Dito's
/// end, decided as the game says them (the lamp at the play's end;
/// cleared for Absolute Dito), and their markers, which only their
/// earlier proposals raised. Rules written with them still read.
/// A quick restart's opening is the one kind tagged so (round EA, B5),
/// at every level: a kept play that opened with it is replayed as one.
#[test]
fn a_quick_restart_is_the_one_kind_tagged_restart() {
    use ddi_voice_director::{Level, Tag};
    for level in [Level::None, Level::Sparse, Level::Normal, Level::Noisy] {
        let tagged: Vec<&str> = rules_at(level)
            .kinds
            .iter()
            .filter(|k| k.has(Tag::Restart))
            .map(|k| k.id.as_str())
            .collect();
        assert_eq!(tagged, ["restart"], "{level:?}");
    }
}

/// A battle stage tells none of a play's routine kinds, which the game
/// raised nowhere in a stage before (four `!in_stage` guards: the lives'
/// lines, the trouble spots', the comments and remarks, the spacing's
/// markers; the comeback, by the stage's rule) and asks of the rules now
/// (round EA, B1): exactly these, told in a play, at every level.
#[test]
fn a_stage_tells_none_of_a_play_s_routine_kinds() {
    use ddi_voice_director::Group;
    for level in [Level::None, Level::Sparse, Level::Normal, Level::Noisy] {
        let r = rules_at(level);
        let routine: Vec<&str> = r
            .kinds
            .iter()
            .filter(|k| k.group == Group::Play && !r.told_in(k, Place::Stage))
            .map(|k| k.id.as_str())
            .collect();
        assert_eq!(
            routine,
            [
                "life_lost",
                "last_life",
                "danger",
                "oni",
                "comment_hot",
                "comment_good",
                "remark_rough",
                "remark_even",
                "remark_strong",
                "remark_on_fire",
                "spot_clean",
                "spot_clean_first",
                "spot_ahead",
                "comeback",
                "expected",
                "remarks_open",
                "danger_open",
                "remarks_wait",
                "remarks_quiet",
            ],
            "{level:?}"
        );
        for id in routine {
            assert!(
                r.told_in(r.kind(id).unwrap(), Place::Play),
                "{level:?} {id}"
            );
        }
    }
}

#[test]
fn the_rules_keep_no_switch_only_the_study_read() {
    let r = ddi_voice_director::Rules::default();
    let json = serde_json::to_value(&r).unwrap();
    for gone in ["results_shape", "end_full_combo", "absolute_end"] {
        assert!(json["choices"].get(gone).is_none(), "{gone}");
    }
    for gone in ["end_silent", "full_combo_waits", "lamp_told"] {
        assert!(r.kind(gone).is_none(), "{gone}");
    }
    let mut old = json.clone();
    old["choices"]["results_shape"] = "lamp_then_grade".into();
    old["choices"]["end_full_combo"] = "both".into();
    old["choices"]["absolute_end"] = "silent".into();
    let read: ddi_voice_director::Rules = serde_json::from_value(old).unwrap();
    assert_eq!(read, r);
}

/// Serialized rules as they were before round EA's routine tag (B1): the
/// tag taken off every kind, and the battle stage's rule leaving out the
/// comeback alone again.
fn untagged(json: &str) -> String {
    json.replace(r#""without":["routine"]"#, r#""without":["comeback"]"#)
        .replace(r#","tags":["routine"]"#, "")
        .replace(r#","routine""#, "")
}

/// Serialized rules as they were before review 8's follow-up gave a stage
/// of two won by a knockout its kind, `knockout_standing` (proposed), and
/// nothing else: `rules`' kind of that id taken out.
fn without_knockout_standing(json: &str, rules: &ddi_voice_director::Rules) -> String {
    let kind = serde_json::to_string(rules.kind("knockout_standing").expect("its kind")).unwrap();
    let out = json.replacen(&format!(",{kind}"), "", 1);
    assert_eq!(out.len() + kind.len() + 1, json.len(), "taken out once");
    out
}

/// Serialized rules as they were before review 8 tagged a stage's mark
/// as the play's own outcome (dropped where cleared is).
fn without_mark_outcome(json: &str) -> String {
    let at = json.find(r#""id":"end_mark""#).expect("the mark's kind");
    let (head, tail) = json.split_at(at);
    let tail = tail.replacen(r#""tags":["end","play_outcome"]"#, r#""tags":["end"]"#, 1);
    format!("{head}{tail}")
}

/// Serialized rules as they were before round EA's restart tag (B5).
fn without_restart_tag(json: &str) -> String {
    json.replacen(
        r#""line":"gameplay restart","tags":["restart"]"#,
        r#""line":"gameplay restart""#,
        1,
    )
}

/// Serialized rules as they were before round EA, B3: the choices' three
/// switches only the study read, at their decided values, and the three
/// markers only their earlier proposals raised, each in its place.
fn with_study_switches(json: &str) -> String {
    let outcome = |id: &str, group: &str, tags: &str| {
        format!(
            r#"{{"id":"{id}","group":"{group}","origin":"draft","class":"outcome","sense":"neutral","order":0{tags}}}"#
        )
    };
    let lamp = r#"{"id":"lamp","group":"results","origin":"draft","class":"outcome","sense":"praise","order":0,"tags":["lamp"]}"#;
    json.replacen(
        r#""results_at_most":null}"#,
        r#""results_at_most":null,"results_shape":"lamp_at_end","end_full_combo":"lamp_waits","absolute_end":"cleared"}"#,
        1,
    )
    .replacen(
        r#""tags":["end","lamp"]}"#,
        &format!(r#""tags":["end","lamp"]}},{}"#, outcome("end_silent", "play", "")),
        1,
    )
    .replacen(
        lamp,
        &format!(
            "{lamp},{},{}",
            outcome("full_combo_waits", "play", ""),
            outcome("lamp_told", "results", r#","tags":["lamp"]"#)
        ),
        1,
    )
}

/// The director's rules as the game runs them, serialized (the study's
/// and the debug state's form): byte for byte as pinned (cleanup 7: the
/// kinds' table rewritten by a builder, the tags given in it; round S9:
/// Rough's remark tagged `once_a_stretch`, 17 bytes more, nothing else;
/// round S9B: the spots' clean lines tagged `done`, 32 bytes more, nothing
/// else; round FD: the marker `remarks_quiet`, 116 bytes more, nothing
/// else; review 8: the mark `end_mark` tagged `play_outcome`, 15 bytes
/// more, nothing else; review 8's follow-up: the kind
/// `knockout_standing`, 197 bytes more, nothing else).
#[test]
fn the_rules_serialize_as_pinned() {
    let json = serde_json::to_string(rules()).unwrap();
    let hash = TakeId::of("", json.as_bytes()).hash;
    assert_eq!(
        (json.len(), format!("{hash:032x}")),
        (14566, "f8b6bba433143ef293e9579522b24d29".to_string())
    );
    let json = without_knockout_standing(&json, rules());
    let hash = TakeId::of("", json.as_bytes()).hash;
    assert_eq!(
        (json.len(), format!("{hash:032x}")),
        (14369, "884811d23e7558d0a1a16230f8d1fd7e".to_string())
    );
    let json = without_mark_outcome(&json);
    let hash = TakeId::of("", json.as_bytes()).hash;
    assert_eq!(
        (json.len(), format!("{hash:032x}")),
        (14354, "57677cca762d83bfc607558bfc1ca5bb".to_string())
    );
    // Round EA, B1: the routine kinds' tag and the stage's rule leaving
    // them out by it, and nothing else; rules written before it still
    // read, as the rules they were.
    let json = untagged(&json);
    let hash = TakeId::of("", json.as_bytes()).hash;
    assert_eq!(
        (json.len(), format!("{hash:032x}")),
        (14147, "f4a08d4e92eb26d8700f3b042a9cff52".to_string())
    );
    let old: ddi_voice_director::Rules = serde_json::from_str(&json).unwrap();
    assert_eq!(serde_json::to_string(&old).unwrap(), json);
    // Round EA, B5: a quick restart's tag, and nothing else.
    let json = without_restart_tag(&json);
    let hash = TakeId::of("", json.as_bytes()).hash;
    assert_eq!(
        (json.len(), format!("{hash:032x}")),
        (14128, "5bb6060559559a2e75823e4333ca0f98".to_string())
    );
    // Round EA, B3: the three switches only the study read and their
    // three markers, and nothing else.
    let json = with_study_switches(&json);
    let hash = TakeId::of("", json.as_bytes()).hash;
    assert_eq!(
        (json.len(), format!("{hash:032x}")),
        (14531, "7a9782b9c333dfa455102ee031d91a27".to_string())
    );
    // Round FD (proposed): the quiet marker's kind, and nothing else.
    let quiet = untagged(&serde_json::to_string(rules().kind("remarks_quiet").unwrap()).unwrap());
    let s9b = json.replacen(&format!(",{quiet}"), "", 1);
    assert_eq!(
        (
            s9b.len(),
            format!("{:032x}", TakeId::of("", s9b.as_bytes()).hash)
        ),
        (14415, "efa4df4486ad0b713acf4d6ad00385c6".to_string())
    );
    let s9 = s9b.replace(r#","tags":["done"]"#, "");
    assert_eq!(
        (
            s9.len(),
            format!("{:032x}", TakeId::of("", s9.as_bytes()).hash)
        ),
        (14383, "40638d5d6f46fe27f9b7a30206142d1a".to_string())
    );
    let before = s9.replacen(r#","once_a_stretch""#, "", 1);
    assert_eq!(
        format!("{:032x}", TakeId::of("", before.as_bytes()).hash),
        "017d214936380c5d25d9ae05b9128ddf"
    );
}
