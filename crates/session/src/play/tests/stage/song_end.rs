//! "Song ending" (round SE, `crate::play::song_end`): when a play's end
//! line is said and its results open, over the recording platform
//! (`FakeAudio`), for each choice; the fade's ramp; the skip; what the
//! music does after a play ends; and that nothing judged, logged or kept
//! changes with the setting.

use super::*;
use ddi_engine::rules::FullCombo;
use ddi_library::announcer::Line;
use ddi_ui::state::settings::SongEnding;

/// Eight quarter notes at 120 beats a minute, one a lane in turn: the
/// last at 3.5 s.
const QUARTERS: &str = "#TITLE:End;#BPMS:0=120;#NOTES:dance-single::Medium:4:0,0,0,0,0:\n1000\n0100\n0010\n0001\n,\n1000\n0100\n0010\n0001\n;";
const LAST: f64 = 3.5;

/// Seven quarter notes and a hold from 3.5 s to 5 s, last.
const HOLD_LAST: &str = "#TITLE:Hold;#BPMS:0=120;#NOTES:dance-single::Medium:4:0,0,0,0,0:\n1000\n0100\n0010\n0001\n,\n1000\n0100\n0010\n2000\n,\n0000\n0000\n3000\n0000\n;";

/// Eight quarter notes and a mine at 5 s, last.
const MINE_LAST: &str = "#TITLE:Mine;#BPMS:0=120;#NOTES:dance-single::Medium:4:0,0,0,0,0:\n1000\n0100\n0010\n0001\n,\n1000\n0100\n0010\n0001\n,\n0000\n0000\nM000\n0000\n;";

/// Frames a second.
const FPS: f64 = 60.0;

fn song(text: &str) -> Song {
    ddi_chart::formats::sm::parse_sm(text).unwrap()
}

/// Settings with an announcer that speaks, and the song ending given.
fn voiced(ending: SongEnding, fade: f32) -> Settings {
    Settings {
        announcer: Some("voice".into()),
        song_ending: ending,
        song_end_fade: fade,
        ..Settings::default()
    }
}

/// A voice of every line a play says, each a sound of its own length
/// (told apart by it).
fn voice() -> (crate::announcer::SharedVoice<f64>, Vec<(Line, f64)>) {
    let lengths: Vec<(Line, f64)> = Line::all()
        .into_iter()
        .filter(|l| crate::announcer::speaks(*l))
        .enumerate()
        .map(|(i, line)| (line, 0.5 + 0.001 * i as f64))
        .collect();
    let voice = crate::announcer::voice_of(
        lengths
            .iter()
            .map(|&(line, len)| (line, crate::announcer::Sound::of(len))),
    );
    (voice, lengths)
}

/// A play run to its end, frame by frame, and what was seen.
struct Ran {
    s: PlaySession<FakeAudio, FakeInputs>,
    event: SessionEvent,
    /// The context time of the frame the event came in.
    ended: f64,
    /// The context time of the frame the player finished in.
    finished: f64,
    /// The context times of the frames the skip was offered in.
    offered: Vec<f64>,
    lengths: Vec<(Line, f64)>,
}

impl Ran {
    /// The context time line `line` was asked to start at, if said.
    fn said(&self, line: Line) -> Option<f64> {
        let (_, len) = self.lengths.iter().find(|(l, _)| *l == line)?;
        self.s
            .audio()
            .voiced
            .iter()
            .find(|(b, ..)| (b - len).abs() < 1e-9)
            .map(|&(_, at, _)| at)
    }

    /// The line the play's end says (under DDI, the default: the lamp's
    /// alone, cleared for a plain clear and Absolute Dito, plan
    /// `announcer-revamp`, section 2.21).
    fn end_line(&self) -> Line {
        let SessionEvent::Finished { results, .. } = &self.event else {
            panic!("not finished");
        };
        crate::announcer::moments::end_lines_of(
            results.failed,
            results.full_combo,
            results.ddi.as_ref().map(|d| d.lamp),
        )[0]
    }

    /// Context time of song second `t`.
    fn at(&self, t: f64) -> f64 {
        self.s.timing.at(t)
    }

    /// The context times the master's ramps were asked at.
    fn ramps_asked(&self) -> Vec<f64> {
        self.s
            .audio()
            .calls
            .iter()
            .filter(|c| c.contains("master_ramp"))
            .map(|c| c.split(' ').next().unwrap().parse::<f64>().unwrap() + EPOCH)
            .collect()
    }

    /// The calls that play no voice (the music's, its ramps and stops).
    fn music_calls(&self) -> Vec<&String> {
        self.s
            .audio()
            .calls
            .iter()
            .filter(|c| !c.contains("play_voice"))
            .collect()
    }
}

/// Host second of song second `t` in a play started at host second
/// `start` (no latency, no offset).
fn host_of(start: f64, t: f64) -> f64 {
    start + START_LOOKAHEAD + t
}

/// Plays `song`'s first chart with `settings` (autoplayed or not, the
/// edges `keys` queued), its music `music` seconds long, `setup` over its
/// config, at `fps` frames a second, until its event.
fn play(
    song: &Song,
    settings: &Settings,
    auto: bool,
    music: f64,
    fps: f64,
    keys: impl FnOnce(&mut FakeInputs),
    setup: impl FnOnce(&mut SessionConfig),
) -> Ran {
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut inputs = FakeInputs::new(&clock);
    keys(&mut inputs);
    inputs
        .queued
        .sort_by(|a, b| a.host_time.0.total_cmp(&b.host_time.0));
    let mut config = SessionConfig::from_settings(settings, auto, None);
    config.seed = 7;
    setup(&mut config);
    let mut s = PlaySession::start(
        song,
        0,
        settings,
        config,
        FakeAudio::new(&clock, 0.0),
        music,
        inputs,
    )
    .unwrap();
    let (v, lengths) = voice();
    s.set_voice(v);
    let mut finished = None;
    let mut offered = Vec::new();
    for _ in 0..(fps * 300.0) as usize {
        *clock.borrow_mut() += 1.0 / fps;
        let now = *clock.borrow();
        let (_, event) = s.tick(HostTime(now));
        let ctx = now + EPOCH;
        if s.player.finished() && finished.is_none() {
            finished = Some(ctx);
        }
        if s.outro_skip() {
            offered.push(ctx);
        }
        if let Some(event) = event {
            return Ran {
                s,
                event,
                ended: ctx,
                finished: finished.expect("finished"),
                offered,
                lengths,
            };
        }
    }
    panic!("the play never ended");
}

/// Whether `ctx` is the first frame's context time at or after `target`
/// at `fps` frames a second (a frame's clock sums its steps, so a target
/// on a frame's time may land on the next).
fn just_after(ctx: f64, target: f64, fps: f64) -> bool {
    ctx >= target - 1e-9 && ctx < target + 1.0 / fps + 1e-6
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The defaults: the end line the first frame past the last note's own
/// time, the results as the player finishes (as ever), and the music
/// neither faded nor stopped: the session hands it on still playing.
#[test]
fn with_the_defaults_the_line_comes_past_the_last_note_and_the_music_plays_on() {
    let song = song(QUARTERS);
    let r = play(
        &song,
        &voiced(SongEnding::AfterLastNote, 0.0),
        true,
        20.0,
        FPS,
        |_| {},
        |_| {},
    );
    let SessionEvent::Finished { results, .. } = &r.event else {
        panic!("not finished");
    };
    assert!(results.full_combo != FullCombo::None);
    let first = r.end_line();
    let line = r.said(first).expect("the end's line");
    // Said (a few hundredths ahead) on the first frame past the note.
    assert!(
        line > r.at(LAST) && line < r.at(LAST) + 1.0 / FPS + 0.1,
        "{line}"
    );
    // Under DDI the lamp's line alone (cleared for Absolute Dito).
    assert!(r.said(Line::FullCombo).is_none() || first == Line::FullCombo);
    // The results as the player finishes, a second after the last note.
    assert_eq!(r.ended, r.finished);
    assert!(
        just_after(r.ended, r.at(LAST + 1.0), FPS),
        "{} {}",
        r.ended,
        r.at(LAST + 1.0)
    );
    assert!(r.offered.is_empty() && r.s.end_moment().is_none());
    // The music: started once, never ramped or stopped, and handed on so.
    let music = r.music_calls();
    assert_eq!(music.len(), 1, "{music:?}");
    assert!(music[0].contains(" play 20.0 "), "{music:?}");
    let sound = r.s.into_sound();
    assert_eq!((sound.stopped, sound.music_stopped), (0, 0));
    assert!(sound.ramps.is_empty());
}

/// A fade: the music ramped from the frame past the last note's end to
/// silence at its end on the audio clock, the line there, the results a
/// second later; silence holds on the results.
#[test]
fn a_fade_ramps_the_music_out_from_the_last_note_and_the_play_ends_with_it() {
    let song = song(QUARTERS);
    for fade in [1.0f32, 2.0, 3.0, 5.0, 10.0] {
        let r = play(
            &song,
            &voiced(SongEnding::AfterLastNote, fade),
            true,
            30.0,
            FPS,
            |_| {},
            |_| {},
        );
        let fade = f64::from(fade);
        assert!(matches!(r.event, SessionEvent::Finished { .. }));
        let ramps = &r.s.audio().ramps;
        assert_eq!(ramps.len(), 1, "{fade}: {ramps:?}");
        let (from, to, at, seconds) = ramps[0];
        assert_eq!((from, to, at), (None, 0.0, None));
        // Asked on the first frame past the last note, ending at the
        // fade's end exactly.
        let asked = r.ramps_asked()[0];
        assert!(just_after(asked, r.at(LAST), FPS), "{fade}: {asked}");
        assert!(
            close(asked + seconds, r.at(LAST + fade)),
            "{fade}: {asked} {seconds}"
        );
        // The end moment: the fade's end, never before the finish.
        let end = r.s.end_moment().expect("the end moment");
        assert!(
            just_after(end, r.at(LAST + fade).max(r.finished), FPS),
            "{fade}: {end}"
        );
        let line = r.said(r.end_line()).expect("the line");
        assert!(line >= end && line < end + 0.1, "{fade}: {line} {end}");
        assert!(
            just_after(r.ended, end + 1.0, FPS),
            "{fade}: {} {end}",
            r.ended
        );
        // Nothing stops it: the shell keeps the silent sound.
        assert!(r.music_calls().iter().all(|c| !c.contains("stop")));
        assert!(r.offered.is_empty());
    }
}

/// When the music ends: no ramp, the line at the music's end, the results
/// a second later; the skip offered from the last note's end to it.
#[test]
fn when_the_music_ends_the_play_ends_with_it() {
    let song = song(QUARTERS);
    let r = play(
        &song,
        &voiced(SongEnding::MusicEnds, 0.0),
        true,
        9.0,
        FPS,
        |_| {},
        |_| {},
    );
    assert!(matches!(r.event, SessionEvent::Finished { .. }));
    assert!(r.s.audio().ramps.is_empty());
    let end = r.s.end_moment().expect("the end moment");
    assert!(just_after(end, r.at(9.0), FPS), "{end}");
    let line = r.said(r.end_line()).expect("the line");
    assert!(line >= end && line < end + 0.1);
    assert!(just_after(r.ended, end + 1.0, FPS));
    let first = *r.offered.first().expect("offered");
    assert!(just_after(first, r.at(LAST) + 1e-6, FPS), "{first}");
    assert!(r.offered.iter().all(|&c| c < end));
    // The fade's row has no say here.
    let r = play(
        &song,
        &voiced(SongEnding::MusicEnds, 5.0),
        true,
        9.0,
        FPS,
        |_| {},
        |_| {},
    );
    assert!(r.s.audio().ramps.is_empty());
    assert!(close(r.s.end_moment().unwrap(), end));
}

/// The skip: Enter (no lane's) or a tap on the skip's plate after the last
/// note goes to the end moment at once (at the player's finish where that
/// comes later); before the last note it skips nothing.
#[test]
fn a_skip_after_the_last_note_goes_to_the_end_moment() {
    let song = song(QUARTERS);
    let settings = voiced(SongEnding::MusicEnds, 0.0);
    let touch = |at: f64| RawInput {
        device: DeviceId::Touch,
        control: TOUCH_SKIP_CONTROL.into(),
        pressed: true,
        host_time: HostTime(at),
        slot: 0,
    };
    for (name, at) in [("Enter", 6.0), ("tap", 6.0), ("Enter early", 4.0)] {
        let r = play(
            &song,
            &settings,
            true,
            60.0,
            FPS,
            |i| {
                // Before the last note: the lane cover's Start, no skip.
                i.key(host_of(100.0, 2.0), "Enter", true);
                i.key(host_of(100.0, 2.05), "Enter", false);
                i.queued.push(touch(host_of(100.0, 2.1)));
                if name == "tap" {
                    i.queued.push(touch(host_of(100.0, at)));
                } else {
                    i.key(host_of(100.0, at), "Enter", true);
                    i.key(host_of(100.0, at + 0.05), "Enter", false);
                }
            },
            |_| {},
        );
        assert!(matches!(r.event, SessionEvent::Finished { .. }), "{name}");
        let end = r.s.end_moment().expect("the end moment");
        // At the press, or at the finish where the press came first.
        if r.finished > r.at(at) {
            assert!(close(end, r.finished), "{name}: {end} {}", r.finished);
        } else {
            assert!(just_after(end, r.at(at), FPS), "{name}: {end}");
        }
        assert!(just_after(r.ended, end + 1.0, FPS), "{name}");
        let line = r.said(r.end_line()).expect("the line");
        assert!(line >= end && line < end + 0.1, "{name}");
        assert!(!r.s.outro_skip());
    }
}

/// DDI with Boos (the lamp's claim is DDI's alone): a last note hit early
/// and a stray press after it, before the note's own time (a Boo) or after
/// it (none): the end line comes past the note's time, after the Boo, and
/// says the lamp the results give.
#[test]
fn under_ddi_the_end_line_says_the_lamp_the_results_give() {
    let song = song(QUARTERS);
    let layout = song.layout_of(&song.charts[0]).unwrap();
    let key = |lane: usize| layout.lanes[lane].default_keys[0].clone();
    let mut settings = voiced(SongEnding::AfterLastNote, 0.0);
    settings.ddi.boos = true;
    // A thousand frames a second: the early hit, the stray press and the
    // note's time each a frame of their own.
    let fps = 1000.0;
    for (stray, boo) in [(LAST - 0.004, 1), (LAST + 0.2, 0)] {
        let r = play(
            &song,
            &settings,
            false,
            20.0,
            fps,
            |i| {
                for n in 0..8 {
                    let t = n as f64 * 0.5;
                    // The last 8 ms early, inside the best window.
                    let t = if n == 7 { t - 0.008 } else { t };
                    i.key(host_of(100.0, t), &key(n % 4), true);
                    i.key(host_of(100.0, t + 0.1), &key(n % 4), false);
                }
                i.key(host_of(100.0, stray), &key(0), true);
                i.key(host_of(100.0, stray + 0.05), &key(0), false);
            },
            |_| {},
        );
        let SessionEvent::Finished { results, .. } = &r.event else {
            panic!("{stray}: not finished");
        };
        assert_eq!(results.tally.boo, boo, "{stray}");
        // The Boo costs the top lamp (Absolute Dito), and nothing else
        // of the full combo.
        assert_eq!(
            ddi_engine::rules::ddi::absolute(&results.tally),
            boo == 0,
            "{stray}"
        );
        // The lamp's own line, or cleared for Absolute Dito; never a
        // full combo's of the other rulesets.
        let lamp = results.ddi.as_ref().map(|d| d.lamp).unwrap();
        let want = crate::announcer::moments::lamp_line(lamp).unwrap_or(Line::Cleared);
        assert_eq!(r.end_line(), want, "{stray}: {lamp:?}");
        assert_eq!(
            lamp == ddi_engine::rules::ddi::Lamp::AbsoluteDito,
            boo == 0,
            "{stray}"
        );
        for l in [
            Line::FullComboW(1),
            Line::FullComboW(2),
            Line::FullComboW(3),
            Line::FullCombo,
        ] {
            assert!(r.said(l).is_none(), "{stray}: {l:?}");
        }
        // Said past the note's own time, so after a Boo before it (and
        // before the second press, which is no Boo, past the last note).
        let line = r.said(want).expect("the end's line");
        assert!(line > r.at(LAST), "{stray}: {line}");
        if boo == 1 {
            assert!(line > r.at(stray), "{stray}: {line}");
        }
    }
}

/// A hold last: with no fade the line once it is judged (its end), with a
/// fade of a second its outcome shown first (the player's finish), the
/// results a second after either's end moment.
#[test]
fn a_hold_last_ends_once_judged_and_shown() {
    let song = song(HOLD_LAST);
    let end = 5.0;
    let r = play(
        &song,
        &voiced(SongEnding::AfterLastNote, 0.0),
        true,
        20.0,
        FPS,
        |_| {},
        |_| {},
    );
    let line = r.said(r.end_line()).expect("the line");
    assert!(
        line > r.at(end) && line < r.at(end) + 1.0 / FPS + 0.1,
        "{line}"
    );
    assert_eq!(r.ended, r.finished);
    let r = play(
        &song,
        &voiced(SongEnding::AfterLastNote, 1.0),
        true,
        20.0,
        FPS,
        |_| {},
        |_| {},
    );
    let moment = r.s.end_moment().unwrap();
    assert!(
        moment >= r.finished && moment >= r.at(end + 1.0),
        "{moment}"
    );
    assert!(just_after(r.ended, moment + 1.0, FPS));
}

/// A mine last: the end waits for its time, with or without a fade.
#[test]
fn a_mine_last_ends_after_its_time() {
    let song = song(MINE_LAST);
    let mine = 5.0;
    let r = play(
        &song,
        &voiced(SongEnding::AfterLastNote, 0.0),
        true,
        20.0,
        FPS,
        |_| {},
        |_| {},
    );
    let line = r.said(Line::Cleared).expect("cleared");
    assert!(line > r.at(mine), "{line}");
    let r = play(
        &song,
        &voiced(SongEnding::AfterLastNote, 2.0),
        true,
        20.0,
        FPS,
        |_| {},
        |_| {},
    );
    let moment = r.s.end_moment().unwrap();
    assert!(just_after(moment, r.at(mine + 2.0), FPS), "{moment}");
}

/// A play of one's own has no second in which a mine makes its end line
/// wrong (a stage's shocks had): its mines are its chart's notes, and the
/// end moment waits until every one is judged. A mine last, stepped on as
/// late as its window allows: the line comes after it and says the lamp it
/// left.
#[test]
fn a_last_mine_stepped_on_late_is_in_the_lamp_the_line_says() {
    let song = song(MINE_LAST);
    let layout = song.layout_of(&song.charts[0]).unwrap();
    let key = layout.lanes[0].default_keys[0].clone();
    let window = ddi_engine::rules::presets::ddi()
        .judge
        .mine_window_seconds();
    let press = 5.0 + window - 0.005;
    let r = play(
        &song,
        &voiced(SongEnding::AfterLastNote, 0.0),
        false,
        20.0,
        1000.0,
        |i| {
            for n in 0..8 {
                let k = &layout.lanes[n % 4].default_keys[0];
                i.key(host_of(100.0, n as f64 * 0.5), k, true);
                i.key(host_of(100.0, n as f64 * 0.5 + 0.1), k, false);
            }
            i.key(host_of(100.0, press), &key, true);
            i.key(host_of(100.0, press + 0.05), &key, false);
        },
        |_| {},
    );
    let SessionEvent::Finished { results, .. } = &r.event else {
        panic!("not finished");
    };
    let lamp = results.ddi.as_ref().map(|d| d.lamp).unwrap();
    assert_eq!(lamp, ddi_engine::rules::ddi::Lamp::BreakFlag);
    let line = r.said(r.end_line()).expect("the lamp's line");
    assert!(line > r.at(press) && line < r.finished, "{line}");
    assert!(r.said(Line::Cleared).is_none());
}

/// Music shorter than the fade (or than the chart): the end moment is the
/// music's end, never before the last note (nor the finish).
#[test]
fn a_short_music_ends_the_fade_never_before_the_last_note() {
    let song = song(QUARTERS);
    let r = play(
        &song,
        &voiced(SongEnding::AfterLastNote, 10.0),
        true,
        5.0,
        FPS,
        |_| {},
        |_| {},
    );
    let (_, _, _, seconds) = r.s.audio().ramps[0];
    let asked = r.ramps_asked()[0];
    assert!(close(asked + seconds, r.at(5.0)), "{seconds}");
    assert!(just_after(r.s.end_moment().unwrap(), r.at(5.0), FPS));
    // Music ending before the last note: at the player's finish.
    for ending in [SongEnding::MusicEnds, SongEnding::AfterLastNote] {
        let r = play(&song, &voiced(ending, 3.0), true, 2.0, FPS, |_| {}, |_| {});
        assert!(close(r.s.end_moment().unwrap(), r.finished), "{ending:?}");
        assert!(r.s.audio().ramps.iter().all(|&(.., s)| s >= 0.0));
    }
}

/// A Dancing☆Onigiri work's own fade (scheduled as the play starts) is the
/// music's end, for both choices: the fade from the last note ends with
/// it.
#[test]
fn a_works_own_fade_is_the_musics_end() {
    let mut song = song(QUARTERS);
    song.charts[0].danoni = Some(ddi_chart::DanoniChart {
        fade: Some((6.0, 2.0)),
        ..Default::default()
    });
    let r = play(
        &song,
        &voiced(SongEnding::MusicEnds, 0.0),
        true,
        30.0,
        FPS,
        |_| {},
        |_| {},
    );
    // The work's own, as ever.
    assert_eq!(r.s.audio().ramps.len(), 1, "{:?}", r.s.audio().ramps);
    assert!(just_after(r.s.end_moment().unwrap(), r.at(8.0), FPS));
    let r = play(
        &song,
        &voiced(SongEnding::AfterLastNote, 10.0),
        true,
        30.0,
        FPS,
        |_| {},
        |_| {},
    );
    let ramps = &r.s.audio().ramps;
    assert_eq!(ramps.len(), 2, "{ramps:?}");
    let asked = r.ramps_asked()[1];
    assert!(close(asked + ramps[1].3, r.at(8.0)), "{ramps:?}");
    assert!(just_after(r.s.end_moment().unwrap(), r.at(8.0), FPS));
}

/// A stage ends as ever whatever the setting: no end moment held, no
/// ramp, its results as the player finishes.
#[test]
fn a_stage_ends_as_ever_whatever_the_setting() {
    let song = bundled("beatucada");
    let mut now = 0;
    let mut practice = room(1, 3, 2);
    let order = begin(&song, &mut practice, &mut now);
    for (ending, fade) in [
        (SongEnding::MusicEnds, 0.0),
        (SongEnding::AfterLastNote, 5.0),
    ] {
        let settings = voiced(ending, fade);
        let clock: Clock = Rc::new(RefCell::new(0.0));
        let mut config = SessionConfig::from_settings(&settings, true, None);
        assert!(config.song_ending.is_some());
        config.opponents = Some(order.setup.clone());
        let mut s = PlaySession::start(
            &song,
            order.chart.index,
            &settings,
            config,
            FakeAudio::new(&clock, 0.0),
            110.0,
            FakeInputs::new(&clock),
        )
        .unwrap();
        assert!(s.song_end.is_none());
        let mut finished = None;
        let ended = loop {
            *clock.borrow_mut() += 1.0 / FPS;
            let now = *clock.borrow();
            let (_, event) = s.tick(HostTime(now));
            if s.player.finished() && finished.is_none() {
                finished = Some(now);
            }
            if event.is_some() {
                break now;
            }
            assert!(now < 300.0);
        };
        assert_eq!(Some(ended), finished);
        assert!(s.audio().ramps.is_empty());
        assert!(!s.outro_skip());
    }
}

/// The same presses give the same results, log and kept facts whatever
/// the setting, under DDI and FFR: presses after the player's finish,
/// during the outro, reach no judgment, no log and no device; FFR's stray
/// press between the last note and its finish is its Boo either way.
#[test]
fn presses_in_the_outro_change_nothing_kept() {
    let song = song(QUARTERS);
    let layout = song.layout_of(&song.charts[0]).unwrap();
    let key = |lane: usize| layout.lanes[lane].default_keys[0].clone();
    for ruleset in ["ddi", "ffr"] {
        let mut kept = Vec::new();
        for (ending, fade) in [
            (SongEnding::AfterLastNote, 0.0),
            (SongEnding::AfterLastNote, 3.0),
            (SongEnding::MusicEnds, 0.0),
        ] {
            let settings = Settings {
                ruleset: ruleset.into(),
                ..voiced(ending, fade)
            };
            let r = play(
                &song,
                &settings,
                false,
                12.0,
                FPS,
                |i| {
                    for n in 0..8 {
                        let t = n as f64 * 0.5 + 0.01;
                        i.key(host_of(100.0, t), &key(n % 4), true);
                        i.key(host_of(100.0, t + 0.1), &key(n % 4), false);
                    }
                    // A stray press before the finish, and presses in the
                    // outro (lanes, a gesture's key).
                    for t in [3.9, 5.0, 6.0, 7.5] {
                        i.key(host_of(100.0, t), &key(1), true);
                        i.key(host_of(100.0, t + 0.05), &key(1), false);
                    }
                    i.key(host_of(100.0, 5.5), "KeyR", true);
                    i.key(host_of(100.0, 5.55), "KeyR", false);
                },
                |_| {},
            );
            let SessionEvent::Finished { results, facts, .. } = r.event else {
                panic!("{ruleset} {ending:?} {fade}");
            };
            kept.push((
                results,
                facts.log,
                facts.inputs,
                facts.options,
                facts.output_latency,
                facts.latency_min,
                facts.latency_max,
            ));
        }
        assert_eq!(
            kept[0].0.tally.boo,
            u32::from(ruleset == "ffr"),
            "{ruleset}"
        );
        assert!(kept.iter().all(|k| *k == kept[0]), "{ruleset}");
    }
}
