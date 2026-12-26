//! Which output sound is on, on a made-up list of outputs: no device is
//! asked for anything.

use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use ddi_platform::storage::{self, MemoryStore};

use super::outputs::Unopened;
use super::*;

/// A made-up output.
#[derive(Clone, Debug)]
pub(crate) struct Out {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) rate: u32,
    /// The latency the system says of it, frames.
    pub(crate) frames: u32,
    /// It is there, and would not open.
    pub(crate) refuses: bool,
    /// Its streams do not call back until [`Made::warm`].
    pub(crate) cold: bool,
    /// The system says nothing of its latency before it plays (as outside
    /// CoreAudio): its first callback does.
    pub(crate) silent: bool,
}

#[derive(Default)]
struct State {
    there: Vec<Out>,
    /// The default's id.
    default: Option<&'static str>,
    moves: bool,
    /// Every stream asked for of an output that is there, every latency
    /// read of one, and how often the outputs were gone through for one
    /// chosen.
    opened: Vec<On>,
    latencies: Vec<On>,
    looked: usize,
    /// The stream opened last, as its audio thread would have it, and
    /// its output.
    last: Option<(Arc<Shared>, Out)>,
}

/// The made-up system.
#[derive(Default)]
pub(crate) struct Made(Mutex<State>);

impl Made {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The stream opened last fails, as an unplugged device's does.
    pub(crate) fn fail(&self) {
        let s = self.state();
        let (last, _) = s.last.as_ref().expect("a stream");
        last.failed.store(true, Ordering::Relaxed);
    }

    /// The stream opened last, of a cold output, calls back for the first
    /// time, and so says its latency.
    pub(crate) fn warm(&self) {
        self.report();
        let s = self.state();
        let (last, _) = s.last.as_ref().expect("a stream");
        assert_eq!(last.callbacks.load(Ordering::Relaxed), 0, "running already");
        made_up_call(last);
    }

    /// The stream opened last, of a silent output, says its latency from
    /// now on.
    pub(crate) fn report(&self) {
        let out = self.state().last.as_ref().expect("a stream").1.clone();
        self.say(f64::from(out.frames) / f64::from(out.rate));
    }

    /// It says none again.
    pub(crate) fn unreport(&self) {
        self.say(0.0);
    }

    /// It says this one (seconds).
    pub(crate) fn say(&self, latency: f64) {
        let s = self.state();
        let (last, _) = s.last.as_ref().expect("a stream");
        let mut r = last.published.read().expect("seeded");
        r.latency_ns = (latency * 1e9) as i64;
        last.published.write(&r);
    }

    /// The system's default is `o` now, and the system has moved the
    /// stream opened last there itself.
    pub(crate) fn reroute(&self, o: &Out) {
        let mut s = self.state();
        (s.default, s.moves) = (Some(o.id), true);
        let (last, _) = s.last.as_ref().expect("a stream");
        last.rerouted.store(true, Ordering::Relaxed);
    }

    /// How many streams were asked for.
    pub(crate) fn opened(&self) -> usize {
        self.state().opened.len()
    }

    /// Whether the stream opened last is still held by someone.
    fn last_is_open(&self) -> bool {
        (self.state().last.as_ref()).is_some_and(|(s, _)| Arc::strong_count(s) > 1)
    }

    pub(crate) fn unplug(&self, o: &Out) {
        self.state().there.retain(|t| t.id != o.id);
    }

    pub(crate) fn plug(&self, o: &Out) {
        self.state().there.push(o.clone());
    }
}

impl State {
    fn at(&self, on: &On) -> Option<&Out> {
        let id = match on {
            On::Default => self.default?,
            On::Chosen(id) => id.as_str(),
        };
        self.there.iter().find(|o| o.id == id)
    }
}

impl System for Made {
    fn list(&self) -> Result<SoundOutputs, String> {
        let s = self.state();
        Ok(SoundOutputs {
            default: s.at(&On::Default).map(|o| o.name.into()),
            list: s.there.iter().map(output).collect(),
        })
    }

    fn default_name(&self) -> Option<String> {
        self.state().at(&On::Default).map(|o| o.name.into())
    }

    fn moves_streams(&self) -> bool {
        self.state().moves
    }

    fn latency(&self, on: &On) -> Option<hal::Latency> {
        let mut s = self.state();
        let out = s.at(on).cloned()?;
        s.latencies.push(on.clone());
        (!out.silent).then(|| hal::Latency {
            frames: out.frames,
            rate: f64::from(out.rate),
            safety: 0,
            buffer: BUFFER_FRAMES,
        })
    }

    fn open(
        &self,
        on: &On,
        _master: f32,
        now: ClockSample,
        hal: Option<hal::Latency>,
    ) -> Result<Live, Unopened> {
        let mut s = self.state();
        s.looked += usize::from(*on != On::Default);
        let out = s.at(on).cloned().ok_or(Unopened::Missing)?;
        s.opened.push(on.clone());
        if out.refuses {
            return Err(Unopened::Refused {
                device: out.name.into(),
                why: "busy".into(),
            });
        }
        let how = (!out.cold, !out.silent);
        let live = made_up(out.name, out.rate, now, hal, how);
        s.last = Some((live.shared.clone(), out));
        Ok(live)
    }
}

pub(crate) const SPEAKERS: Out = Out {
    id: "test:speakers",
    name: "Speakers",
    rate: 48_000,
    frames: 480,
    refuses: false,
    cold: false,
    silent: false,
};
pub(crate) const HEADSET: Out = Out {
    id: "test:headset",
    name: "Headset",
    rate: 44_100,
    frames: 8_820,
    refuses: false,
    cold: false,
    silent: false,
};
/// Another headset of the same make.
const TWIN: Out = Out {
    id: "test:twin",
    name: "Headset",
    rate: 96_000,
    frames: 960,
    refuses: false,
    cold: false,
    silent: false,
};

pub(crate) fn output(o: &Out) -> SoundOutput {
    SoundOutput {
        id: o.id.into(),
        name: o.name.into(),
    }
}

fn on(o: &Out) -> On {
    On::Chosen(o.id.into())
}

/// The outputs `there`, the first the system's default, with `choice` in
/// the settings.
pub(crate) fn system(there: &[Out], choice: Option<&Out>) -> Arc<Made> {
    storage::install(Rc::new(MemoryStore::default()));
    choose(choice);
    Arc::new(Made(Mutex::new(State {
        there: there.to_vec(),
        default: there.first().map(|o| o.id),
        ..State::default()
    })))
}

/// The choice in the settings, as Settings stores it.
pub(crate) fn choose(o: Option<&Out>) {
    let mut s = Settings::load();
    s.sound_output = o.map(output);
    s.save();
}

/// A play's output, and the menus'.
pub(crate) fn play(made: &Arc<Made>) -> Audio {
    play_at(made, None)
}

/// [`play`], `clock`, when given, its host clock.
pub(crate) fn play_at(made: &Arc<Made>, clock: Option<HostClock>) -> Audio {
    let mut a = Audio::closed(1.0, made.clone());
    a.run_on(clock);
    a.reopen();
    a
}

pub(crate) fn menus(made: &Arc<Made>) -> Audio {
    let mut a = play(made);
    a.follow();
    a
}

/// A second has gone by: the next tick looks at the output.
pub(crate) fn due(a: &mut Audio) {
    a.checked = None;
}

/// The next second's tick, with whatever it looks for found: whether
/// sound moved.
pub(crate) fn second(a: &mut Audio) -> bool {
    due(a);
    let mut moved = a.tick();
    while a.looking() {
        std::thread::yield_now();
        moved |= a.tick();
    }
    moved
}

/// The device the fingerprint (and so the offset) is of.
fn fingerprint(a: &Audio) -> String {
    a.fingerprint().expect("running").id
}

/// Heard time goes on with the host's from `before`.
#[track_caller]
fn goes_on(before: ClockSample, a: &Audio) {
    let after = a.now();
    let heard = |s: ClockSample| s.context_time - s.output_latency - s.host_time.0;
    let off = heard(after) - heard(before);
    // To a frame of either stream.
    assert!(off.abs() < 1e-4, "{before:?} then {after:?}");
    assert!(after.context_time > 0.0);
}

#[test]
fn with_none_chosen_sound_is_on_the_systems_default_and_follows_it() {
    let made = system(&[SPEAKERS, HEADSET], None);
    let mut a = menus(&made);
    assert_eq!(fingerprint(&a), "audio:Test:Speakers:48000:15");
    assert!(!second(&mut a));
    // The default is another output now: opened again there.
    made.state().default = Some(HEADSET.id);
    let before = a.now();
    assert!(second(&mut a));
    goes_on(before, &a);
    assert_eq!(fingerprint(&a), "audio:Test:Headset:44100:205");
    assert!(!second(&mut a));
    // Where the system moves the stream itself, it is only named anew.
    let mut a = {
        let mut s = made.state();
        (s.default, s.moves) = (Some(SPEAKERS.id), true);
        drop(s);
        menus(&made)
    };
    made.state().default = Some(HEADSET.id);
    a.live
        .as_ref()
        .unwrap()
        .shared
        .rerouted
        .store(true, Ordering::Relaxed);
    assert!(!second(&mut a));
    assert_eq!(a.info().unwrap().device, "Headset");
    let s = made.state();
    assert!(
        s.opened
            .iter()
            .chain(&s.latencies)
            .all(|on| *on == On::Default)
    );
    assert_eq!((s.opened.len(), s.looked), (3, 0));
}

#[test]
fn a_chosen_output_is_opened_with_its_own_latency_whatever_the_default_does() {
    for moves in [false, true] {
        let made = system(&[SPEAKERS, HEADSET], Some(&HEADSET));
        made.state().moves = moves;
        for mut a in [play(&made), menus(&made)] {
            assert_eq!(fingerprint(&a), "audio:Test:Headset:44100:205");
            // The system's default moves about: nothing to it.
            for default in [None, Some(HEADSET.id), Some(SPEAKERS.id)] {
                made.state().default = default;
                a.live
                    .as_ref()
                    .unwrap()
                    .shared
                    .rerouted
                    .store(true, Ordering::Relaxed);
                assert!(!second(&mut a));
                assert_eq!(a.info().unwrap().device, "Headset");
                assert_eq!(a.hal.unwrap().frames, HEADSET.frames);
            }
            assert_eq!(fingerprint(&a), "audio:Test:Headset:44100:205");
        }
        // No other output's latency is ever read.
        let s = made.state();
        assert_eq!(s.opened, [on(&HEADSET), on(&HEADSET)]);
        assert!(s.latencies.len() >= 8);
        assert!(s.latencies.iter().all(|l| *l == on(&HEADSET)));
    }
}

/// The offsets are kept by the fingerprint: the one of a stream that has
/// not called back is the one it has once it runs, or there is none.
#[test]
fn a_stream_opened_is_known_before_it_runs_as_it_is_then_or_not_at_all() {
    for out in [SPEAKERS, HEADSET, TWIN] {
        let cold = Out { cold: true, ..out };
        let made = system(&[SPEAKERS, HEADSET, TWIN], Some(&cold));
        made.state().there = vec![cold.clone()];
        let a = play(&made);
        assert!(!a.running() && !a.has_run() && a.fingerprint().is_none());
        let before = a.opened_fingerprint().expect("its latency is known");
        made.warm();
        assert!(a.running() && a.has_run());
        assert_eq!(a.fingerprint(), Some(before.clone()));
        assert_eq!(a.opened_fingerprint(), Some(before));
        // Elsewhere only playing says it: nothing before, though the
        // clock goes on at the latency of the output it left.
        let made = system(&[SPEAKERS], Some(&out));
        let mut a = menus(&made);
        a.live.as_ref().unwrap().shared.published.write(&Reading {
            frame: 48_000,
            heard_ns: crate::clock::now_ns() as i64,
            latency_ns: 70_000_000,
            rate: 48_000,
        });
        let silent = Out {
            silent: true,
            ..cold
        };
        made.state().there = vec![silent];
        made.fail();
        assert!(second(&mut a));
        assert_eq!(a.on, on(&out));
        assert!((a.now().output_latency - 0.07).abs() < 1e-6);
        assert!(!a.running() && a.opened_fingerprint().is_none());
        made.warm();
        let bucket = (f64::from(out.frames) / f64::from(out.rate) * 200.0).round() * 5.0;
        assert_eq!(
            fingerprint(&a),
            format!("audio:Test:{}:{}:{bucket}", out.name, out.rate)
        );
        assert_eq!(a.opened_fingerprint(), a.fingerprint());
    }
}

/// Settings' Diagnostics says the delay's parts and what the clock takes
/// off, and before the output has played that it is not measured yet; the
/// copied text has the line as it is shown.
#[test]
fn diagnostics_say_the_delay_s_parts_and_what_is_taken_off() {
    use ddi_ui::screens::options_diagnostics::{copy_text, report, shown};
    let line = |a: &Audio| {
        ddi_l10n::set_language("en");
        let facts = crate::diagnostics::facts(Some(a));
        let r = report(&Settings::default(), &[], facts, &Default::default());
        let shown: Vec<String> = shown(&r).into_iter().map(String::from).collect();
        assert_eq!(shown.join("\n"), copy_text(&r));
        let mut lines = shown.into_iter().filter(|l| l.starts_with("Delay parts"));
        let line = lines.next();
        assert_eq!(lines.next(), None);
        line
    };
    const UNMEASURED: &str = "Delay parts: not measured yet";
    let cold = Out {
        cold: true,
        ..SPEAKERS
    };
    // CoreAudio's: the parts the system says, and the clock's own figure
    // beside them, not their sum.
    let made = system(std::slice::from_ref(&cold), None);
    let a = play(&made);
    assert_eq!(line(&a).as_deref(), Some(UNMEASURED));
    made.warm();
    let clock = &a.live.as_ref().unwrap().shared.published;
    clock.write(&Reading {
        latency_ns: 15_100_000,
        ..clock.read().unwrap()
    });
    assert_eq!(
        line(&a).as_deref(),
        Some("Delay parts: buffer 5.3 ms · safety 0 ms · device 10 ms · taken off 15.1 ms")
    );
    // Elsewhere: the one figure the clock has.
    let made = system(
        &[Out {
            silent: true,
            ..cold
        }],
        None,
    );
    let a = play(&made);
    assert_eq!(line(&a).as_deref(), Some(UNMEASURED));
    made.warm();
    assert_eq!(
        line(&a).as_deref(),
        Some("Delay parts: output 10 ms · taken off 10 ms")
    );
    // No output: nothing to say of one.
    assert_eq!(line(&Audio::silent(1.0)), None);
}

/// A stream whose latency nothing says yet is told from another output's
/// by its device and its rate.
#[test]
fn a_stream_that_has_not_run_is_known_to_be_on_an_output_seen_before() {
    let outs = [SPEAKERS, HEADSET, TWIN];
    let seen = outs.clone().map(|o| {
        let a = play(&system(&[o], None));
        a.fingerprint().expect("running")
    });
    for (i, out) in outs.into_iter().enumerate() {
        let cold = Out {
            cold: true,
            silent: true,
            ..out
        };
        let a = play(&system(&[cold], None));
        assert!(a.opened_fingerprint().is_none());
        for (j, seen) in seen.iter().enumerate() {
            assert_eq!(a.is_on(seen), i == j, "{seen:?}");
        }
    }
    assert!(!Audio::silent(1.0).is_on(&seen[0]));
}

#[test]
fn two_outputs_of_one_name_are_opened_by_their_ids() {
    let made = system(&[SPEAKERS, HEADSET, TWIN], Some(&TWIN));
    let a = play(&made);
    assert_eq!((a.sample_rate(), a.on.clone()), (96_000, on(&TWIN)));
}

/// The outputs are gone through once for one opening, there or not (it is
/// done on the window's thread as a prompt opens).
#[test]
fn a_chosen_output_is_looked_up_once_for_an_opening() {
    for (there, opened) in [
        (vec![SPEAKERS, HEADSET], vec![on(&HEADSET)]),
        (vec![SPEAKERS], vec![On::Default]),
    ] {
        let made = system(&there, Some(&HEADSET));
        let mut a = menus(&made);
        assert_eq!(made.state().looked, 1);
        assert_eq!(made.state().opened, opened);
        // And as it opens again.
        a.force_reopen();
        assert_eq!(made.state().looked, 2);
    }
}

/// One chosen before such ways of opening a card left the list is missing,
/// as Settings says, though the system would still open it: it is not
/// asked for, and stays the player's choice.
#[test]
fn a_chosen_output_that_is_not_listed_is_missing() {
    const HARDWARE: Out = Out {
        id: "alsa:hw:CARD=PCH,DEV=0",
        ..HEADSET
    };
    let made = system(&[SPEAKERS, HARDWARE], Some(&HARDWARE));
    for mut a in [play(&made), menus(&made)] {
        for _ in 0..2 * LOOK_AGAIN {
            assert!(!second(&mut a));
        }
        assert_eq!(a.on, On::Default);
    }
    // Chosen while sound is on another, too.
    choose(Some(&SPEAKERS));
    let mut a = menus(&made);
    choose(Some(&HARDWARE));
    assert!(second(&mut a));
    assert_eq!(a.on, On::Default);
    let s = made.state();
    assert!(!s.opened.contains(&on(&HARDWARE)));
    assert!(!s.latencies.contains(&on(&HARDWARE)));
    assert_eq!(Settings::load().sound_output, Some(output(&HARDWARE)));
}

#[test]
fn missing_at_the_start_the_default_plays_until_it_is_there() {
    let made = system(&[SPEAKERS], Some(&HEADSET));
    let mut a = menus(&made);
    assert_eq!(a.info().unwrap().device, "Speakers");
    assert_eq!(a.hal.unwrap().frames, SPEAKERS.frames);
    for _ in 0..10 {
        assert!(!second(&mut a));
    }
    // Looked for every few checks, and nothing opened for it.
    {
        let s = made.state();
        assert_eq!(s.opened, [On::Default]);
        assert!((3..=5).contains(&s.looked), "{}", s.looked);
    }
    made.plug(&HEADSET);
    let before = a.now();
    let moved = (0..LOOK_AGAIN).filter(|_| second(&mut a)).count();
    assert_eq!(moved, 1, "taken once it is there");
    goes_on(before, &a);
    assert_eq!(fingerprint(&a), "audio:Test:Headset:44100:205");
    assert_eq!(Settings::load().sound_output, Some(output(&HEADSET)));
}

#[test]
fn unplugged_during_a_play_it_plays_on_the_default_and_the_next_play_is_back() {
    let made = system(&[SPEAKERS, HEADSET], Some(&HEADSET));
    let mut a = play(&made);
    a.hold();
    assert!(!second(&mut a));
    made.unplug(&HEADSET);
    made.fail();
    let before = a.now();
    // Told, so the play stops as interrupted; the timeline goes on.
    assert!(second(&mut a));
    goes_on(before, &a);
    assert_eq!(fingerprint(&a), "audio:Test:Speakers:48000:15");
    // Back while the play still runs: not taken, not even looked for,
    // nor where the default's own stream fails.
    made.plug(&HEADSET);
    let looked = made.state().looked;
    for _ in 0..10 {
        assert!(!second(&mut a));
    }
    made.fail();
    assert!(second(&mut a));
    assert_eq!(a.info().unwrap().device, "Speakers");
    assert_eq!(made.state().looked, looked);
    // The next play.
    assert_eq!(play(&made).info().unwrap().device, "Headset");
}

/// A stream that fails with its output still there (its rate changed) is
/// opened on it again.
#[test]
fn a_chosen_output_still_there_is_opened_again() {
    let made = system(&[SPEAKERS, HEADSET], Some(&HEADSET));
    let mut a = play(&made);
    a.hold();
    made.state().there[1].rate = 48_000;
    made.fail();
    assert!(second(&mut a));
    assert_eq!(fingerprint(&a), "audio:Test:Headset:48000:190");
}

#[test]
fn the_menus_leave_a_missing_output_and_come_back_but_not_during_a_play() {
    let made = system(&[SPEAKERS, HEADSET], Some(&HEADSET));
    let mut a = menus(&made);
    // Its failure while a play runs: on the default, nothing looked for.
    a.set_quiet(true);
    made.unplug(&HEADSET);
    made.fail();
    assert!(second(&mut a));
    assert_eq!(a.info().unwrap().device, "Speakers");
    made.plug(&HEADSET);
    for _ in 0..10 {
        assert!(!second(&mut a));
    }
    assert_eq!(made.state().opened.len(), 2);
    // The play over.
    a.set_quiet(false);
    let moved = (0..LOOK_AGAIN).filter(|_| second(&mut a)).count();
    assert_eq!((moved, a.info().unwrap().device.as_str()), (1, "Headset"));
}

/// An output chosen just before a play starts, still looked for as it does
/// (or found away long before): the play stays off it, whatever becomes of
/// the default meanwhile, and that it is not used is said once.
#[test]
fn an_output_chosen_as_a_play_starts_is_not_the_play_s() {
    const NOT_USED: &str = "the chosen sound output is not used";
    let cap = ddi_log::testing::capture("info");
    for away_before in [false, true] {
        let made = system(&[SPEAKERS, HEADSET], None);
        if away_before {
            made.unplug(&HEADSET);
            choose(Some(&HEADSET));
        }
        let mut a = menus(&made);
        if away_before {
            made.plug(&HEADSET);
        } else {
            choose(Some(&HEADSET));
        }
        a.checked = None;
        a.tick();
        assert!(a.looking());
        a.hold();
        assert!(!a.looking());
        // Its own stream, not whichever was opened last.
        let fail = |a: &Audio| {
            let live = a.live.as_ref().expect("a stream");
            live.shared.failed.store(true, Ordering::Relaxed);
        };
        // The default's stream fails, and is there again at once.
        fail(&a);
        assert!(second(&mut a));
        assert_eq!((a.on.clone(), a.live.is_some()), (On::Default, true));
        // It goes, and comes back.
        made.unplug(&SPEAKERS);
        fail(&a);
        for _ in 0..3 {
            second(&mut a);
            assert_eq!((a.on.clone(), a.live.is_some()), (On::Default, false));
        }
        made.plug(&SPEAKERS);
        assert!(second(&mut a));
        assert_eq!(a.info().unwrap().device, "Speakers");
        let said = said(&cap);
        let told = said.iter().filter(|l| l.contains(NOT_USED)).count();
        assert_eq!(told, 1, "{away_before}: {said:?}");
    }
}

/// A play's output held before its device is open is not away from the
/// chosen one: nothing is said, and it opens there.
#[test]
fn a_play_held_before_its_first_opening_is_on_the_chosen_output() {
    let cap = ddi_log::testing::capture("info");
    for on_a_thread in [true, false] {
        let made = system(&[SPEAKERS, HEADSET], Some(&HEADSET));
        let mut a = Audio::closed(1.0, made.clone());
        let opened = on_a_thread.then(|| {
            let (tx, rx) = std::sync::mpsc::channel();
            a.opening = Some(rx);
            tx
        });
        a.hold();
        assert!(!a.away && said(&cap).is_empty());
        if let Some(tx) = opened {
            let choice = a.choice.clone();
            let opened = outputs::open_wanted(&*made, choice.as_ref(), 1.0, a.now());
            assert!(tx.send(opened).is_ok());
        }
        assert!(second(&mut a));
        assert_eq!((a.on.clone(), a.away), (on(&HEADSET), false));
        let said = said(&cap);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("sound device opened"), "{said:?}");
        assert_eq!(made.state().opened, [on(&HEADSET)]);
    }
}

/// Found just before a play starts: let go, its stream closed whether it
/// was open by then or not, and found again once the play is over.
#[test]
fn an_output_found_as_a_play_starts_is_let_go_until_its_end() {
    for open_by_then in [true, false] {
        let made = system(&[SPEAKERS], Some(&HEADSET));
        let mut a = menus(&made);
        made.plug(&HEADSET);
        a.checked = None;
        a.tick();
        assert!(a.looking());
        while open_by_then && made.opened() < 2 {
            std::thread::yield_now();
        }
        a.set_quiet(true);
        // Nothing to wake for, and nothing beside the play's stream.
        assert!(!a.looking());
        while made.opened() < 2 || made.last_is_open() {
            std::thread::yield_now();
        }
        for _ in 0..5 {
            assert!(!second(&mut a));
            a.set_quiet(true);
        }
        assert_eq!(made.opened(), 2);
        assert_eq!(a.info().unwrap().device, "Speakers");
        a.set_quiet(false);
        assert!(second(&mut a));
        assert_eq!(a.info().unwrap().device, "Headset");
    }
}

#[test]
fn one_that_will_not_open_leaves_the_default_alone() {
    let busy = Out {
        refuses: true,
        ..HEADSET
    };
    let made = system(&[SPEAKERS, busy], Some(&HEADSET));
    let mut a = menus(&made);
    assert_eq!(made.state().opened, [on(&HEADSET), On::Default]);
    // Tried once more, then left for a while; the default's stream is
    // never opened again for it.
    for _ in 0..REFUSED_AGAIN {
        assert!(!second(&mut a));
    }
    assert_eq!(
        made.state().opened,
        [on(&HEADSET), On::Default, on(&HEADSET)]
    );
    made.state().there[1].refuses = false;
    let moved = (0..REFUSED_AGAIN).filter(|_| second(&mut a)).count();
    assert_eq!((moved, a.on.clone()), (1, on(&HEADSET)));
}

#[test]
fn a_choice_made_in_settings_moves_the_menus_and_no_play() {
    let made = system(&[SPEAKERS, HEADSET, TWIN], None);
    let (mut m, mut p) = (menus(&made), play(&made));
    p.hold();
    for (choice, want) in [
        (Some(&HEADSET), on(&HEADSET)),
        (Some(&TWIN), on(&TWIN)),
        (None, On::Default),
    ] {
        choose(choice);
        // Due at once, not at the next second.
        m.settings_changed();
        p.settings_changed();
        assert!(m.checked.is_none() && p.checked.is_some());
        let before = m.now();
        assert!(second(&mut m), "{want:?}");
        goes_on(before, &m);
        assert_eq!(m.on, want);
        assert!(!second(&mut p));
        assert_eq!(p.on, On::Default);
    }
    // Any other setting: nothing due.
    m.checked = Some(Instant::now());
    m.settings_changed();
    assert!(m.checked.is_some());
    // From a chosen output to one that is gone by then: the default.
    choose(Some(&HEADSET));
    assert!(second(&mut m));
    made.unplug(&TWIN);
    choose(Some(&TWIN));
    assert!(second(&mut m));
    assert_eq!(m.on, On::Default);
}

/// What was found for a choice changed since is let go.
#[test]
fn a_choice_changed_while_it_is_looked_for_wins() {
    let made = system(&[SPEAKERS, HEADSET, TWIN], Some(&HEADSET));
    made.unplug(&HEADSET);
    let mut a = menus(&made);
    made.plug(&HEADSET);
    a.checked = None;
    a.tick();
    assert!(a.looking());
    choose(Some(&TWIN));
    assert!(second(&mut a) || second(&mut a));
    assert_eq!(a.on, on(&TWIN));
}

/// The log says that the chosen output is away once, and no name or id
/// beyond the opened device's own record.
#[test]
fn the_log_names_no_output_but_the_one_opened() {
    let cap = ddi_log::testing::capture("trace");
    let made = system(&[SPEAKERS], Some(&HEADSET));
    let mut a = menus(&made);
    for _ in 0..10 {
        second(&mut a);
    }
    let said = said(&cap);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("sound device opened") && said[0].contains("device=Speakers"));
    assert!(said[1].contains("the chosen sound output is not used"));
    assert!(
        !said
            .iter()
            .any(|l| l.contains("Headset") || l.contains("test:")),
        "{said:?}"
    );
}

/// The records since asked last, as lines.
fn said(cap: &ddi_log::testing::Capture) -> Vec<String> {
    (cap.take().iter())
        .map(|r| {
            let line = ddi_log::testing::plain_line(r);
            // Its time and target left out.
            line.trim_start_matches(|c: char| !c.is_ascii_uppercase())
                .replace("ddi::audio: ", "")
        })
        .collect()
}

/// Outputs that are there and refuse, tried again every second: each said
/// once, by which it is, until it refuses for another reason or sound was
/// back where it belongs.
#[test]
fn outputs_that_refuse_are_said_once_each() {
    let cap = ddi_log::testing::capture("info");
    let refusing = |o: Out| Out { refuses: true, ..o };
    let made = system(&[refusing(SPEAKERS), refusing(HEADSET)], Some(&HEADSET));
    let mut a = menus(&made);
    for _ in 0..10 {
        second(&mut a);
    }
    assert_eq!(made.opened(), 22, "both tried again each second");
    let once = [
        "WARN  the chosen sound output did not open error=busy",
        "WARN  no sound device opened error=\"Speakers: busy\"",
        "INFO  the chosen sound output is not used: the system's default is, until it can be",
    ];
    assert_eq!(said(&cap), once);
    // The default plays: the chosen one tried every minute, no news.
    made.state().there[0].refuses = false;
    for _ in 0..3 * REFUSED_AGAIN {
        second(&mut a);
    }
    let tried = made.opened();
    let news = said(&cap);
    assert!(tried > 24 && news.len() == 1, "{tried} {news:?}");
    assert!(news[0].starts_with("INFO  sound device opened") && news[0].contains("Speakers"));
    // Sound was on it, and it refuses again: news.
    made.state().there[1].refuses = false;
    while a.on != on(&HEADSET) {
        second(&mut a);
    }
    said(&cap);
    made.state().there[1].refuses = true;
    made.fail();
    assert!(second(&mut a));
    assert_eq!(said(&cap)[0], once[0]);
}

/// The system's default that refuses is said as itself, not as the chosen
/// one.
#[test]
fn which_of_the_two_refused_is_said() {
    let made = system(&[SPEAKERS, HEADSET, TWIN], Some(&HEADSET));
    let mut a = menus(&made);
    made.state().there[0].refuses = true;
    made.state().there[2].refuses = true;
    let cap = ddi_log::testing::capture("info");
    // Another one chosen, and nothing but the old one opens.
    choose(Some(&TWIN));
    second(&mut a);
    let refused = [
        "WARN  the chosen sound output did not open error=busy",
        "WARN  the system's default sound output did not open error=busy",
    ];
    assert_eq!(said(&cap), refused);
    // Back to the system's default, which still refuses: nothing new.
    choose(None);
    for _ in 0..2 * REFUSED_AGAIN {
        second(&mut a);
    }
    assert_eq!((said(&cap), a.on.clone()), (vec![], on(&HEADSET)));
}

/// Without a device to open (`--silent`, tests) there is nothing to list
/// or look for, whatever is chosen.
#[test]
fn a_silent_output_asks_for_nothing() {
    storage::install(Rc::new(MemoryStore::default()));
    choose(Some(&HEADSET));
    for mut a in [Audio::silent(1.0), Audio::headless(1.0, None)] {
        a.follow();
        a.settings_changed();
        assert!(!a.tick() && !a.looking());
        assert!(a.lister().is_none() && !a.has_choice());
    }
}
