//! The loader's rule on a fake clock: frames every 16 ms.

use super::*;

const FRAME: f64 = 16.0;

fn waiting(requested: usize) -> Report {
    Report {
        decoded: 0,
        fonts: false,
        ..ready(requested)
    }
}

fn ready(requested: usize) -> Report {
    Report {
        fonts: true,
        requested,
        decoded: requested,
        settled: true,
        pipelines: true,
        skin: true,
        drawn: true,
        play_view: true,
        history: true,
        library: true,
        window_wanted: false,
        window: true,
        playing: false,
    }
}

/// Runs `loader` from `from` to `to` on `report`, every frame; the frames.
fn run(loader: &mut Loader, from: f64, to: f64, report: &Report) -> Vec<(f64, Frame)> {
    let mut out = Vec::new();
    let mut t = from;
    while t < to {
        out.push((t, loader.step(t, report)));
        t += FRAME;
    }
    out
}

/// A quick start: ready before the threshold, never a bar; the screens
/// come in once on the frame after the first shown, and nothing comes in
/// before a frame is shown, ready or not.
#[test]
fn a_quick_start_shows_no_bar_and_comes_in_once() {
    for _ in 0..3 {
        let mut l = Loader::new(Expected::default(), false);
        // Prepared under a hidden window: ready, nothing comes in.
        assert_eq!(l.step(0.0, &ready(2)), Frame::default());
        assert!(l.waiting());
        l.presented(30.0);
        let f = l.step(46.0, &ready(2));
        assert!(f.reveal && f.done && f.bar.is_none());
        assert!(!l.waiting());
        for (_, f) in run(&mut l, 62.0, 1000.0, &ready(2)) {
            assert!(!f.reveal && f.bar.is_none());
        }
    }
}

/// A slow start: no bar before the threshold, then one fading in that
/// never goes back while the reports come in (more images asked on the
/// way too), fills once ready, then the screens come in and the bar
/// fades out.
#[test]
fn a_slow_start_shows_the_bar_and_it_never_goes_back() {
    for _ in 0..3 {
        let mut l = Loader::new(Expected::default(), false);
        l.presented(0.0);
        for (t, f) in run(&mut l, 0.0, SHOW_BAR_AFTER_MS, &waiting(2)) {
            assert!(f.bar.is_none(), "no bar at {t}");
        }
        let mut last = 0.0f32;
        let mut alphas = Vec::new();
        let reports = [
            (SHOW_BAR_AFTER_MS, 600.0, waiting(2)),
            (
                600.0,
                900.0,
                Report {
                    decoded: 1,
                    ..waiting(2)
                },
            ),
            (
                900.0,
                1200.0,
                Report {
                    decoded: 1,
                    ..waiting(4)
                },
            ),
            (
                1200.0,
                1500.0,
                Report {
                    fonts: true,
                    decoded: 3,
                    ..waiting(4)
                },
            ),
        ];
        for (from, to, r) in reports {
            for (t, f) in run(&mut l, from, to, &r) {
                let (p, a) = f.bar.expect("a bar");
                assert!(p >= last, "back from {last} to {p} at {t}");
                assert!(p < 1.0 && !f.reveal);
                last = p;
                alphas.push(a);
            }
        }
        assert_eq!(alphas[0], 0.0);
        assert!(alphas.windows(2).all(|w| w[1] >= w[0]));
        assert_eq!(*alphas.last().unwrap(), 1.0);
        // Ready: the rest filled within FINISH_MS, then in, then gone.
        let mut revealed = None;
        let mut done = None;
        for (t, f) in run(&mut l, 1500.0, 2500.0, &ready(4)) {
            if let Some((p, _)) = f.bar {
                assert!(p >= last);
                last = p;
            }
            if f.reveal {
                assert!(revealed.is_none());
                revealed = Some(t);
            }
            if f.done && done.is_none() {
                done = Some(t);
            }
        }
        let revealed = revealed.expect("in");
        assert!(revealed - 1500.0 <= FINISH_MS + FRAME);
        assert!(done.expect("over") - revealed <= FADE_OUT_MS + FRAME);
        assert_eq!(last, 1.0);
    }
}

/// Something that never comes: the screens come in at the cap.
#[test]
fn the_cap_brings_the_screens_in_whatever_is_missing() {
    for _ in 0..3 {
        let mut l = Loader::new(Expected::default(), false);
        l.presented(100.0);
        let mut revealed = None;
        for (t, f) in run(&mut l, 100.0, 100.0 + CAP_MS + 1000.0, &waiting(3)) {
            if f.reveal {
                revealed = Some(t);
                break;
            }
        }
        let at = revealed.expect("in at the cap");
        assert!((100.0 + CAP_MS..=100.0 + CAP_MS + FINISH_MS + FRAME).contains(&at));
    }
}

/// Under reduced motion: the bar at full opacity at once, its steps
/// whole, no fill to finish and no fade out.
#[test]
fn reduced_motion_takes_each_step_whole() {
    for _ in 0..3 {
        let mut l = Loader::new(Expected::default(), true);
        l.presented(0.0);
        run(&mut l, 0.0, SHOW_BAR_AFTER_MS, &waiting(2));
        let f = l.step(SHOW_BAR_AFTER_MS, &waiting(2));
        assert_eq!(f.bar.map(|b| b.1), Some(1.0));
        let half = Report {
            fonts: true,
            decoded: 1,
            ..waiting(2)
        };
        let f = l.step(SHOW_BAR_AFTER_MS + FRAME, &half);
        let goal = (SHARE * l.target()) as f32;
        assert_eq!(f.bar.map(|b| b.0), Some(goal));
        let f = l.step(SHOW_BAR_AFTER_MS + 2.0 * FRAME, &ready(2));
        assert!(f.reveal && f.done && f.bar.is_none());
    }
}

/// A play started at once (`--play … --start`) brings the screens in.
#[test]
fn a_play_brings_the_screens_in() {
    let mut l = Loader::new(Expected::default(), false);
    l.presented(0.0);
    let f = l.step(
        FRAME,
        &Report {
            playing: true,
            ..waiting(1)
        },
    );
    assert!(f.reveal);
}

/// The weights measured are kept for the next start, the images' per
/// image.
#[test]
fn the_weights_measured_are_the_next_start_s() {
    let mut l = Loader::new(Expected::default(), false);
    l.step(0.0, &waiting(2));
    l.step(
        120.0,
        &Report {
            fonts: true,
            decoded: 1,
            ..waiting(2)
        },
    );
    l.step(200.0, &ready(2));
    let m = l.measured();
    assert_eq!(m.fonts_ms, 120.0);
    assert_eq!(m.image_ms, 100.0);
    assert!(m.sane());
}

/// A part with no bound held (the history, the library's list): the bar
/// shows and keeps moving, never full, the screens wait for it up to
/// `BEHIND_CAP_MS` and then come in with it still missing.
#[test]
fn what_has_no_bound_is_waited_for_up_to_its_cap() {
    for held in ["history", "library"] {
        for _ in 0..3 {
            let mut l = Loader::new(Expected::default(), false);
            l.presented(0.0);
            let r = Report {
                history: held != "history",
                library: held != "library",
                ..ready(2)
            };
            let mut last = 0.0f32;
            let mut revealed = None;
            for (t, f) in run(&mut l, 0.0, BEHIND_CAP_MS + 1000.0, &r) {
                if let Some((p, _)) = f.bar {
                    assert!(p >= last, "{held}: back at {t}");
                    // Moving every frame while it waits, never full.
                    if t > SHOW_BAR_AFTER_MS + FRAME && revealed.is_none() && !l.ready() {
                        assert!(p > last, "{held}: standing at {t}");
                        assert!(f64::from(p) < SHARE);
                    }
                    last = p;
                }
                if f.reveal {
                    revealed = Some(t);
                }
            }
            let at = revealed.expect("in at the cap");
            assert!(
                (BEHIND_CAP_MS..=BEHIND_CAP_MS + FINISH_MS + FRAME).contains(&at),
                "{held}: in at {at}"
            );
        }
    }
}

/// A part with a bound held (the fonts, the preview's pipelines, the
/// window's restore where one is wanted): waited for until it comes, up
/// to `CAP_MS`.
#[test]
fn what_is_bounded_is_waited_for_until_it_comes() {
    for held in ["fonts", "pipelines", "window"] {
        for _ in 0..3 {
            let mut l = Loader::new(Expected::default(), false);
            l.presented(0.0);
            let r = Report {
                fonts: held != "fonts",
                pipelines: held != "pipelines",
                window_wanted: held == "window",
                window: held != "window",
                ..ready(2)
            };
            // Past the history's cap, still waiting.
            for (_, f) in run(&mut l, 0.0, BEHIND_CAP_MS + 2000.0, &r) {
                assert!(!f.reveal, "{held}");
            }
            let in_at = BEHIND_CAP_MS + 2000.0;
            let mut revealed = None;
            for (t, f) in run(&mut l, in_at, in_at + 1000.0, &ready(2)) {
                if f.reveal {
                    revealed = Some(t);
                }
            }
            assert!(revealed.expect("in once it came") - in_at <= FINISH_MS + FRAME);
        }
    }
}

/// The window's restore: nothing to wait for on a windowed start (its
/// remembered time left as it was), waited for and measured where one is
/// wanted.
#[test]
fn the_window_as_it_was_left_is_waited_for_where_wanted() {
    let mut l = Loader::new(Expected::default(), true);
    l.presented(0.0);
    let windowed = Report {
        window: false,
        ..ready(1)
    };
    assert!(l.step(FRAME, &windowed).reveal, "a windowed start waited");
    assert_eq!(l.measured().window_ms, WINDOW_GUESS_MS);

    let mut l = Loader::new(Expected::default(), true);
    l.presented(0.0);
    let restoring = Report {
        window_wanted: true,
        window: false,
        ..ready(1)
    };
    for (t, f) in run(&mut l, FRAME, 1200.0, &restoring) {
        assert!(!f.reveal, "in at {t} under the restore");
    }
    let f = l.step(
        1200.0,
        &Report {
            window: true,
            ..restoring
        },
    );
    assert!(f.reveal);
    // From the loader's first step.
    assert_eq!(l.measured().window_ms, 1200.0 - FRAME);
}

/// The settings' skin: waited for at most `SKIN_WAIT_MS` whatever the
/// last start took (round DS-A, phase 4); its time measured from the
/// first frame shown, whether it came under the loader or after it.
#[test]
fn the_skin_is_waited_for_up_to_its_bound_whatever_the_last_start_took() {
    let held = Report {
        skin: false,
        ..ready(1)
    };
    for last in [600.0, SKIN_WAIT_MS + 500.0, CAP_MS] {
        for _ in 0..3 {
            let mut l = Loader::new(
                Expected {
                    skin_ms: last,
                    ..Expected::default()
                },
                false,
            );
            l.presented(0.0);
            let mut revealed = None;
            for (t, f) in run(&mut l, 0.0, SKIN_WAIT_MS + 1000.0, &held) {
                if f.reveal {
                    revealed = Some(t);
                    break;
                }
            }
            let at = revealed.expect("in at the skin's bound");
            assert!(
                (SKIN_WAIT_MS..=SKIN_WAIT_MS + FINISH_MS + FRAME).contains(&at),
                "last {last}: in at {at}"
            );
            // Not in: its remembered time stays until it is measured.
            assert!(!l.skin_measured());
            assert_eq!(l.measured().skin_ms, last);
        }
    }
    // Measured as it comes.
    let mut l = Loader::new(Expected::default(), true);
    l.presented(0.0);
    assert!(!l.step(FRAME, &held).reveal);
    l.step(700.0, &ready(1));
    assert_eq!(l.measured().skin_ms, 700.0);
}

/// What is readied ahead once the skin is in (its drawing, a play's
/// view): waited for until it comes, at most `AHEAD_WAIT_MS`, and its
/// time measured for the next start's pace.
#[test]
fn what_is_readied_ahead_is_waited_for_up_to_its_bound() {
    for held in ["drawn", "play view"] {
        for _ in 0..3 {
            let r = Report {
                drawn: held != "drawn",
                play_view: held != "play view",
                ..ready(1)
            };
            let mut l = Loader::new(Expected::default(), false);
            l.presented(0.0);
            let mut revealed = None;
            let mut last = 0.0f32;
            for (t, f) in run(&mut l, 0.0, AHEAD_WAIT_MS + 1000.0, &r) {
                if let Some((p, _)) = f.bar {
                    assert!(p >= last, "{held}: back at {t}");
                    last = p;
                }
                if f.reveal {
                    revealed = Some(t);
                    break;
                }
            }
            let at = revealed.expect("in at its bound");
            assert!(
                (AHEAD_WAIT_MS..=AHEAD_WAIT_MS + FINISH_MS + FRAME).contains(&at),
                "{held}: in at {at}"
            );
            // Coming in time: in then, and measured.
            let mut l = Loader::new(Expected::default(), true);
            l.presented(0.0);
            assert!(!l.step(FRAME, &r).reveal, "{held}");
            assert!(l.step(1300.0, &ready(1)).reveal, "{held}");
            let m = l.measured();
            let ms = if held == "drawn" {
                m.drawn_ms
            } else {
                m.play_view_ms
            };
            // From the loader's first step.
            assert_eq!(ms, 1300.0 - FRAME, "{held}");
            assert!(m.sane());
        }
    }
}

/// A thread lowered for background work (the importer's): it says so,
/// and another thread is left as it was.
#[test]
fn a_thread_is_lowered_alone() {
    let lowered = std::thread::spawn(lower_this_thread).join().unwrap();
    assert_eq!(
        lowered,
        cfg!(any(target_os = "macos", target_os = "linux")),
        "lowered"
    );
    #[cfg(target_os = "linux")]
    {
        // SAFETY: plain integers; the calling thread.
        let mine = unsafe {
            libc::getpriority(
                libc::PRIO_PROCESS,
                libc::syscall(libc::SYS_gettid) as libc::id_t,
            )
        };
        assert!(mine < 10, "this thread untouched: {mine}");
    }
}

/// A process started from a lowered thread is lowered too; one started
/// from another thread is left alone.
#[cfg(unix)]
#[test]
fn a_child_of_a_lowered_thread_is_lowered() {
    let start = || {
        std::process::Command::new("sleep")
            .arg("2")
            .spawn()
            .unwrap()
    };
    let mut plain = start();
    assert!(!lower_child(plain.id()));
    let mut lowered = std::thread::spawn(move || {
        lower_this_thread();
        let child = start();
        assert!(lower_child(child.id()));
        child
    })
    .join()
    .unwrap();
    // SAFETY: plain integers naming children of this process.
    let nice = |pid: u32| unsafe { libc::getpriority(libc::PRIO_PROCESS, pid as libc::id_t) };
    assert_eq!(nice(lowered.id()), nice(std::process::id()).max(10));
    assert_eq!(nice(plain.id()), nice(std::process::id()));
    let _ = (plain.kill(), lowered.kill(), plain.wait(), lowered.wait());
}

/// A key pressed under the loader never reaches the screens: not as it is
/// pressed, nor its repeats or its release after the reveal; pressed again
/// it does.
#[test]
fn a_key_held_through_the_reveal_does_nothing() {
    let mut held = std::collections::HashSet::new();
    assert!(!key_passes(&mut held, true, "ArrowDown", true, false));
    assert!(!key_passes(&mut held, true, "ArrowDown", true, true));
    // Revealed, still held: the system's repeats.
    assert!(!key_passes(&mut held, false, "ArrowDown", true, true));
    assert!(!key_passes(&mut held, false, "ArrowDown", true, true));
    // Another key passes.
    assert!(key_passes(&mut held, false, "Enter", true, false));
    // Let go, then pressed again.
    assert!(!key_passes(&mut held, false, "ArrowDown", false, false));
    assert!(key_passes(&mut held, false, "ArrowDown", true, false));
    assert!(key_passes(&mut held, false, "ArrowDown", false, false));
    // Pressed and let go under it: nothing after.
    assert!(!key_passes(&mut held, true, "KeyA", true, false));
    assert!(!key_passes(&mut held, true, "KeyA", false, false));
    assert!(held.is_empty());
}

/// What a start before kept under `ddi.desktop.start.v1` is read as it
/// was and written back the same, byte for byte; one with a part missing
/// takes that part's guess, one out of bounds the guesses; and a start's
/// measured weights are each kept in its own place.
#[test]
fn the_weights_kept_read_and_write_as_before() {
    use std::rc::Rc;
    let store = Rc::new(ddi_platform::storage::MemoryStore::default());
    ddi_platform::storage::install(store);
    let local = ddi_platform::storage::Area::Local;
    let before = r#"{"fonts_ms":310.5,"image_ms":41.0,"settle_ms":52.0,"pipelines_ms":280.0,"skin_ms":1600.0,"history_ms":45.0,"library_ms":60.0,"window_ms":2100.0,"drawn_ms":870.0,"play_view_ms":990.0}"#;
    ddi_platform::storage::set(local, KEY, before).unwrap();
    let e = Expected::load();
    assert_eq!(
        e,
        Expected {
            fonts_ms: 310.5,
            image_ms: 41.0,
            settle_ms: 52.0,
            pipelines_ms: 280.0,
            skin_ms: 1600.0,
            history_ms: 45.0,
            library_ms: 60.0,
            window_ms: 2100.0,
            drawn_ms: 870.0,
            play_view_ms: 990.0,
        }
    );
    ddi_platform::storage::set(local, KEY, "").unwrap();
    e.save();
    assert_eq!(
        ddi_platform::storage::get(local, KEY).as_deref(),
        Some(before)
    );
    // Kept before the window's, the drawing's and the play view's parts.
    let older = r#"{"fonts_ms":200.0,"image_ms":30.0,"settle_ms":40.0,"pipelines_ms":250.0,"skin_ms":500.0,"history_ms":20.0,"library_ms":30.0}"#;
    ddi_platform::storage::set(local, KEY, older).unwrap();
    let e = Expected::load();
    assert_eq!((e.fonts_ms, e.library_ms), (200.0, 30.0));
    let guess = Expected::default();
    assert_eq!(
        (e.window_ms, e.drawn_ms, e.play_view_ms),
        (guess.window_ms, guess.drawn_ms, guess.play_view_ms)
    );
    for bad in [
        before.replace("990.0", "-1.0"),
        before.replace("990.0", &format!("{}", CAP_MS + 1.0)),
    ] {
        ddi_platform::storage::set(local, KEY, &bad).unwrap();
        assert_eq!(Expected::load(), guess, "{bad}");
    }
    // Every part waited for, each a time of its own: each kept in its own
    // place (the skin's from the first frame shown).
    let mut l = Loader::new(guess, false);
    let none = Report {
        fonts: false,
        requested: 1,
        decoded: 0,
        settled: false,
        pipelines: false,
        skin: false,
        drawn: false,
        play_view: false,
        history: false,
        library: false,
        window_wanted: true,
        window: false,
        playing: false,
    };
    l.step(0.0, &none);
    l.presented(0.0);
    let mut r = none;
    type Step = (f64, fn(&mut Report));
    let steps: [Step; 10] = [
        (10.0, |r| r.fonts = true),
        (20.0, |r| r.decoded = 1),
        (30.0, |r| r.settled = true),
        (40.0, |r| r.pipelines = true),
        (50.0, |r| r.skin = true),
        (60.0, |r| r.history = true),
        (70.0, |r| r.library = true),
        (80.0, |r| r.window = true),
        (90.0, |r| r.drawn = true),
        (100.0, |r| r.play_view = true),
    ];
    for (t, f) in steps {
        f(&mut r);
        l.step(t, &r);
    }
    assert_eq!(
        l.measured(),
        Expected {
            fonts_ms: 10.0,
            image_ms: 20.0,
            settle_ms: 30.0,
            pipelines_ms: 40.0,
            skin_ms: 50.0,
            history_ms: 60.0,
            library_ms: 70.0,
            window_ms: 80.0,
            drawn_ms: 90.0,
            play_view_ms: 100.0,
        }
    );
    // Without a restore wanted, the window's kept as it was.
    let mut l = Loader::new(guess, false);
    l.step(
        0.0,
        &Report {
            window_wanted: false,
            window: true,
            ..none
        },
    );
    l.presented(0.0);
    l.step(10.0, &ready(1));
    assert_eq!(l.measured().window_ms, guess.window_ms);
}

/// The parts the loader is given are the parts whose weights are kept,
/// in the same order.
#[test]
fn every_part_has_its_weight_kept() {
    let ids: Vec<&str> = ready(1)
        .parts(&Expected::default())
        .iter()
        .map(|p| p.id)
        .collect();
    let kept: Vec<&str> = PARTS.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, kept);
    let mut e = Expected::default();
    for (i, (_, slot)) in PARTS.iter().enumerate() {
        *slot(&mut e) = i as f64;
    }
    let mut seen: Vec<f64> = PARTS.iter().map(|(_, slot)| *slot(&mut e)).collect();
    seen.dedup();
    assert_eq!(seen.len(), PARTS.len(), "each part a place of its own");
}
