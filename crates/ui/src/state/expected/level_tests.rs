//! The player's level over made-up plays (round MC): which plays are a
//! chart's first, what is asked to be made and in what order, and what a
//! play reads. Pure: a [`Curves`] of its own a test, no thread, no clock.

use super::*;
use crate::state::history::Lamp;
use crate::state::history::tests::{ddi_key, summary};
use ddi_engine::rules::ddi::{DdiOptions, DdiScoreView};
use std::cell::OnceCell;

/// Every made-up chart's curve: 50% at level 1 to 95% at level 10, five
/// points a level.
fn curve() -> [f64; 10] {
    std::array::from_fn(|l| 0.50 + 0.05 * l as f64)
}

/// A play of chart `chart` (of song `s<chart>`) at `time` at `accuracy` (a
/// share), to the end, under DDI's defaults, as written.
fn play(chart: u128, time: f64, accuracy: f64) -> PlaySummary {
    thread_local! {
        static BASE: OnceCell<PlaySummary> = const { OnceCell::new() };
    }
    let mut s = BASE.with(|b| {
        b.get_or_init(|| summary(&ddi_key(), 0.0, 0.5, Lamp::Clear))
            .clone()
    });
    s.chart.digest = ChartDigest(chart);
    s.chart.song = format!("s{chart}");
    s.time = time;
    s.options = Some(PlayOptions::default());
    s.worked.as_mut().unwrap().score.ddi = Some(DdiScoreView::of(
        (accuracy * 10_000.0).round() as i64,
        10_000,
        0,
    ));
    s
}

fn history(plays: impl IntoIterator<Item = PlaySummary>) -> History {
    let mut h = History::default();
    for (n, p) in plays.into_iter().enumerate() {
        h.add(format!("{:015}-{n:04}", p.time as u64), p);
    }
    h
}

/// First plays of charts 1 to `n`, a time apart, all at `accuracy`.
fn first_plays(n: u128, accuracy: f64) -> Vec<PlaySummary> {
    (1..=n).map(|c| play(c, c as f64, accuracy)).collect()
}

/// `c` with every curve `h` asks for made.
fn made(mut c: Curves, h: &History) -> Curves {
    while let Some(job) = c.next(h) {
        let curves: Vec<Curve> = job.digests.iter().map(|d| (*d, Some(curve()))).collect();
        c.done(&job, &curves);
    }
    c
}

fn near(level: Result<Level, NoLevel>, at: f64, charts: usize) -> bool {
    level.is_ok_and(|l| (l.at - at).abs() < 1e-9 && l.charts == charts)
}

/// No plays, too few, enough: a level only from [`FROM`] placed.
#[test]
fn a_level_needs_enough_first_plays() {
    let none = Curves::default().read(&History::default());
    assert_eq!(none, Err(NoLevel::Few { charts: 0 }));
    let few = history(first_plays(FROM as u128 - 1, 0.75));
    let mut c = Curves::default();
    assert_eq!(c.read(&few), Err(NoLevel::NotReady), "no curve made yet");
    let mut c = made(c, &few);
    assert_eq!(c.read(&few), Err(NoLevel::Few { charts: FROM - 1 }));
    let enough = history(first_plays(FROM as u128, 0.75));
    assert_eq!(c.read(&enough), Err(NoLevel::NotReady), "one more to make");
    // 75% is what level 6 is expected to play.
    assert!(near(made(c, &enough).read(&enough), 6.0, FROM));
}

/// Later plays of a chart move nothing; the newest [`LAST`] charts first
/// played are read, by when each was first played.
#[test]
fn only_the_newest_first_plays_count() {
    let n = LAST as u128;
    // Fifty charts at 60% (level 3), then all of them again at 90%.
    let mut plays = first_plays(n, 0.60);
    plays.extend((1..=n).map(|c| play(c, 1_000.0 + c as f64, 0.90)));
    let h = history(plays.clone());
    let mut c = made(Curves::default(), &h);
    assert!(near(c.read(&h), 3.0, LAST));
    // Twenty-five more at 80% (level 7) and one at 70% (level 5): the
    // oldest twenty-six are let go.
    plays.extend((1..=25).map(|k| play(n + k, 2_000.0 + k as f64, 0.80)));
    plays.push(play(n + 26, 3_000.0, 0.70));
    let h = history(plays);
    c = made(c, &h);
    // 24 at level 3, one at 5, 25 at 7: the median between 5 and 7.
    assert!(near(c.read(&h), 6.0, LAST), "{:?}", c.read(&h));
}

/// What is no first play: an autoplayed, quit or failed play, one at
/// another rate, assisted, or turned other than mirrored is passed over
/// and the next play is the first; a first play under other rules, or kept
/// with no options, leaves its chart out.
#[test]
fn a_chart_s_first_play_is_the_first_as_the_estimator_reads_it() {
    let with = |f: &dyn Fn(&mut PlaySummary)| {
        let mut s = play(1, 1.0, 0.90);
        f(&mut s);
        firsts(&history([s, play(1, 2.0, 0.60)]))
            .iter()
            .map(|f| (f.time, f.accuracy))
            .collect::<Vec<_>>()
    };
    let options = |f: &dyn Fn(&mut PlayOptions)| with(&|s| f(s.options.as_mut().unwrap()));
    let (first, second) = (vec![(1.0, Some(0.90))], vec![(2.0, Some(0.60))]);
    assert_eq!(with(&|_| {}), first);
    assert_eq!(options(&|o| o.transform.turn = Turn::Mirror), first);
    assert_eq!(with(&|s| s.autoplay = true), second);
    assert_eq!(with(&|s| s.ended = Ending::Quit), second);
    assert_eq!(with(&|s| s.ended = Ending::Failed), second);
    assert_eq!(options(&|o| o.clock.rate = 1.5), second);
    assert_eq!(options(&|o| o.transform.turn = Turn::Left), second);
    assert_eq!(options(&|o| o.transform.no_holds = true), second);
    let out = vec![(1.0, None)];
    assert_eq!(with(&|s| s.options = None), out);
    assert_eq!(with(&|s| s.worked = None), out);
    let rules = |difficulty, boos| {
        let o = DdiOptions {
            difficulty,
            boos,
            ..DdiOptions::default()
        };
        ddi::ruleset(&o).key()
    };
    let hard = rules(Difficulty::Hard, false);
    let boos = rules(Difficulty::Normal, true);
    let itg = ddi_engine::rules::presets::itg().key();
    for other in [&hard, &boos, &itg] {
        assert_eq!(with(&|s| s.ruleset = other.clone()), out, "{other:?}");
    }
    // Judged again under DDI Normal: that is its accuracy.
    let again = with(&|s| {
        s.rejudged = Some(crate::state::history::Rejudged {
            ruleset: s.ruleset.clone(),
            worked: s.worked.clone(),
        });
        s.ruleset = itg.clone();
        s.worked.as_mut().unwrap().score.ddi = None;
    });
    assert_eq!(again, first);
    // And only plays under it read a level.
    assert!(reads(&ddi_key()));
    assert!(![&hard, &boos, &itg].into_iter().any(reads));
    let h = history([]);
    assert_eq!(read(&h, true, &hard), Err(NoLevel::Rules));
    assert_eq!(read(&h, false, &ddi_key()), Err(NoLevel::NotReady));
}

/// A song that does not read and a chart outside the estimator's domain
/// are left out, older charts read in their place.
#[test]
fn a_chart_that_cannot_be_placed_is_left_out() {
    let h = history(first_plays(LAST as u128 + 2, 0.75));
    let mut c = Curves::default();
    let (mut asked, mut most) = (0, 0);
    while let Some(job) = c.next(&h) {
        assert!(c.next(&h).is_none(), "one at a time");
        asked += job.digests.len();
        most = most.max(c.busy.len());
        // The newest song is gone, the next one's chart outside.
        let made: Vec<Curve> = match asked {
            1 => Vec::new(),
            2 => vec![(job.digests[0], None)],
            _ => vec![(job.digests[0], Some(curve()))],
        };
        c.done(&job, &made);
    }
    assert_eq!((asked, most), (LAST + 2, 1));
    assert!(near(c.read(&h), 6.0, LAST));
    // Asked again: nothing left, and nothing looked at again.
    assert_eq!(c.over, Some(h.stamp()));
}

/// The songs asked for, the newest first play's first, one with every
/// chart of it wanted; a chart whose own expectation was made is not asked
/// for, and a curve once known is not forgotten.
#[test]
fn a_song_s_charts_are_made_together_and_once() {
    let mut plays = first_plays(4, 0.75);
    for p in &mut plays[1..3] {
        p.chart.song = "two".into();
    }
    let h = history(plays);
    let mut c = Curves::default();
    c.learn(ChartDigest(4), Some(curve()));
    let job = c.next(&h).unwrap();
    assert_eq!(job.song, "two");
    assert_eq!(job.digests, [ChartDigest(3), ChartDigest(2)]);
    c.done(&job, &[(ChartDigest(2), Some(curve()))]);
    // (3 was left out: its play's own expectation gives it back.)
    assert_eq!(c.of[&ChartDigest(3)], None);
    c.learn(ChartDigest(3), Some(curve()));
    c.learn(ChartDigest(3), None);
    assert_eq!(c.of[&ChartDigest(3)], Some(curve()));
    assert_eq!(c.next(&h).unwrap().digests, [ChartDigest(1)]);
}

/// A song not read in time is asked for again once the others had their
/// turn: made then, nothing is missing; at its last try it is left out,
/// and the level is of the others.
#[test]
fn a_song_not_read_in_time_is_asked_for_again_after_the_others() {
    let h = history(first_plays(FROM as u128 + 1, 0.75));
    let newest = format!("s{}", FROM + 1);
    for ends in [true, false] {
        let mut c = Curves::default();
        let job = c.next(&h).unwrap();
        assert_eq!(job.song, newest);
        assert!(c.put_off(&job));
        for _ in 0..FROM {
            let job = c.next(&h).unwrap();
            assert_ne!(job.song, newest);
            c.done(&job, &[(job.digests[0], Some(curve()))]);
        }
        assert_eq!(c.read(&h), Err(NoLevel::NotReady));
        if ends {
            let mut c = made(c, &h);
            assert!(near(c.read(&h), 6.0, FROM + 1));
            continue;
        }
        for tries in 2..=READ_TRIES {
            let job = c.next(&h).unwrap();
            assert_eq!(job.song, newest);
            assert_eq!(c.put_off(&job), tries < READ_TRIES);
        }
        assert_eq!(c.next(&h), None);
        assert!(near(c.read(&h), 6.0, FROM));
    }
}

/// A song read after all is as any other again: another chart of it first
/// played later waits behind no other song, and has all its tries.
#[test]
fn a_song_read_after_all_is_no_longer_put_off() {
    let mut plays = first_plays(2, 0.75);
    let h = history(plays.clone());
    let mut c = Curves::default();
    let job = c.next(&h).unwrap();
    assert_eq!(job.song, "s2");
    assert!(c.put_off(&job));
    let mut c = made(c, &h);
    let mut another = play(4, 4.0, 0.75);
    another.chart.song = "s2".into();
    plays.extend([play(3, 3.0, 0.75), another]);
    let h = history(plays);
    for tries in 1..=READ_TRIES {
        let job = c.next(&h).unwrap();
        assert_eq!(job.song, "s2");
        assert_eq!(c.put_off(&job), tries < READ_TRIES);
        if tries == 1 {
            let job = c.next(&h).unwrap();
            assert_eq!(job.song, "s3");
            c.done(&job, &[(ChartDigest(3), Some(curve()))]);
        }
    }
    assert_eq!(c.next(&h), None);
}

/// A song given up, or read with none of the charts asked for left in it:
/// another chart of it first played later has all its tries.
#[test]
fn a_song_given_up_is_no_longer_put_off() {
    for read in [false, true] {
        let mut plays = first_plays(2, 0.75);
        let h = history(plays.clone());
        let mut c = Curves::default();
        let job = c.next(&h).unwrap();
        assert_eq!(job.song, "s2");
        assert!(c.put_off(&job));
        let other = c.next(&h).unwrap();
        c.done(&other, &[(ChartDigest(1), Some(curve()))]);
        if read {
            let job = c.next(&h).unwrap();
            c.done(&job, &[]);
        } else {
            for tries in 2..=READ_TRIES {
                let job = c.next(&h).unwrap();
                assert_eq!(c.put_off(&job), tries < READ_TRIES);
            }
        }
        assert_eq!(c.next(&h), None);
        let mut another = play(4, 4.0, 0.75);
        another.chart.song = "s2".into();
        plays.extend([play(3, 3.0, 0.75), another]);
        let h = history(plays);
        let job = c.next(&h).unwrap();
        assert_eq!(job.song, "s2", "behind no other");
        assert!(c.put_off(&job), "not its last try");
    }
}

/// A play kept counts with nothing made again where its own expectation
/// was made for it; with no choice, no worker or a play running, nothing
/// is asked for.
#[test]
fn a_play_kept_counts_at_once() {
    let mut plays = first_plays(FROM as u128, 0.75);
    let h = history(plays.clone());
    let mut c = made(Curves::default(), &h);
    assert!(near(c.read(&h), 6.0, FROM));
    // Behind the next chart's prompt its expectation is made; played.
    c.learn(ChartDigest(99), Some(curve()));
    plays.push(play(99, 99.0, 0.95));
    let h = history(plays.clone());
    assert!(near(c.read(&h), 6.0, FROM + 1));
    assert_eq!(c.next(&h), None);
    c.stopped = true;
    plays.push(play(100, 100.0, 0.95));
    let h = history(plays);
    assert_eq!(c.next(&h), None, "none can be made");
    assert_eq!(c.read(&h), Err(NoLevel::NotReady));
}

/// Nothing is asked for unless the experimental choice is (the default's
/// first law), nor while a play runs or before the history is read.
#[test]
fn nothing_is_asked_for_at_today_s_choice() {
    use crate::state::settings::AnnouncerRemarks;
    // (This test's own digests: the curves kept are the process's.)
    let c = 0x4d43_0000;
    let h = history([play(c, 1.0, 0.75)]);
    want(&Settings::default());
    assert!(!wanted());
    assert_eq!(next(&h, true, false), None);
    want(&Settings {
        announcer_remarks: AnnouncerRemarks::Hybrid,
        ..Settings::default()
    });
    assert!(wanted());
    assert_eq!(next(&h, true, true), None, "playing");
    assert_eq!(next(&h, false, false), None, "not read yet");
    let job = next(&h, true, false).expect("asked for");
    assert_eq!(job.digests, [ChartDigest(c)]);
    done(&job, &[]);
    want(&Settings::default());
    assert_eq!(next(&h, true, false), None);
}

/// The level learns the same from [`ddi_rating::curves`], which answers a
/// chart the estimator refuses with none, as from the charts a play could
/// read alone ([`super::super::may_read`]): over every bundled song, its
/// generated versions with it.
#[test]
fn a_refused_chart_is_learned_as_one_not_answered() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut placed, mut out) = (0, 0);
    for (id, mut song) in ddi_library::bundled_charts::songs(&root).unwrap() {
        song.add_chart_versions();
        let digests: Vec<ChartDigest> = (0..song.charts.len())
            .map(|i| song.chart_digest(i))
            .collect();
        let readable: Vec<Curve> = (0..song.charts.len())
            .filter(|&i| super::super::may_read(&song, i))
            .map(|i| (digests[i], ddi_rating::curve(&song, i).ok()))
            .collect();
        let job = Job {
            song: id.clone(),
            digests,
        };
        let learned = |made: &[Curve]| {
            let mut c = Curves::default();
            c.done(&job, made);
            assert!(c.busy.is_empty());
            c.of
        };
        let of = learned(&make(&song, &job.digests));
        assert_eq!(of, learned(&readable), "{id}");
        placed += of.values().filter(|c| c.is_some()).count();
        out += of.values().filter(|c| c.is_none()).count();
    }
    assert!(placed > 0 && out > 0, "{placed} placed, {out} left out");
}
