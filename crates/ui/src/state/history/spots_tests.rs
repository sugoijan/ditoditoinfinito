//! A chart's trouble spots (round S6a, `trouble-spots-v0`): small plays
//! made here, judged again from their input logs; never a real history.

use ddi_chart::formats::sm::parse_simfile;
use ddi_chart::{Song, Tick};
use ddi_engine::player::{PlayOptions, Player};

use super::spots::*;
use super::tests::{ddi_key, record};
use super::*;

/// 32 measures at 120 BPM, a quarter note each beat: a part (four beats,
/// two seconds) is a measure.
fn song() -> Song {
    let measure = "1000\n0100\n0010\n0001\n";
    let notes = vec![measure; 32].join(",\n");
    let sm = format!(
        "#TITLE:Spots;#OFFSET:0;#BPMS:0=120;\n#NOTES:\n dance-single:\n :\n Hard:\n 6:\n 0,0,0,0,0:\n{notes};\n"
    );
    parse_simfile(&sm, "sm").unwrap()
}

/// How a play goes.
#[derive(Clone, Copy)]
struct Way<'a> {
    /// The parts whose notes are not pressed (missed).
    missed: &'a [usize],
    /// Every press this late, seconds.
    bias: f64,
    /// The song offset it was played under.
    offset: f64,
    /// Quit at this song second (the song's own).
    quit: Option<f64>,
    /// Each part's first note not pressed either.
    firsts: bool,
}

const CLEAN: Way = Way {
    missed: &[],
    bias: 0.0,
    offset: 0.0,
    quit: None,
    firsts: false,
};

/// DDI with Practice on: a play whose life runs out goes on to the end
/// (a failure), so that every part is reached.
fn practice() -> RulesetKey {
    let mut key = ddi_key();
    key.ddi = Some(ddi_engine::rules::ddi::DdiOptions {
        practice: true,
        ..key.ddi.unwrap_or_default()
    });
    key
}

/// A kept play of `song`'s chart `n` minutes into the history, as `way`
/// says, under DDI with Practice on ([`practice`]): its id, summary and
/// entry.
fn kept_play(song: &Song, n: u32, way: Way) -> (String, PlaySummary, PlayEntry) {
    let rules = practice();
    let shifted = song.shifted(way.offset);
    let player = Player::new(
        &shifted,
        0,
        rules.build(&shifted.charts[0]),
        PlayOptions::default(),
    );
    let mut inputs = Vec::new();
    for p in ddi_engine::autoplay::script(player.judge().notes(), way.bias) {
        let own = p.press - way.bias - way.offset;
        let part = (own / 2.0 + 1e-6).floor() as usize;
        let first = ((own * 2.0 + 1e-6).floor() as i64) % 4 == 0;
        if way.missed.contains(&part) || way.quit.is_some_and(|q| own >= q) || (way.firsts && first)
        {
            continue;
        }
        for (time, pressed) in [(p.press, true), (p.release, false)] {
            inputs.push(LoggedInput {
                time,
                lane: p.lane,
                pressed,
            });
        }
    }
    inputs.sort_by(|a, b| a.time.total_cmp(&b.time));
    let log = PlayLog {
        start: 0.0,
        inputs,
        end: way.quit.map(|q| q + way.offset),
        ..Default::default()
    };
    let results = replay(&shifted, 0, &rules, &PlayOptions::default(), &log);
    let time = 1_760_000_000_000.0 + f64::from(n) * 60_000.0;
    let mut r = record(song, 0, &rules, time, false);
    r.song_offset = way.offset;
    r.ended = if results.quit {
        Ending::Quit
    } else if results.failed {
        Ending::Failed
    } else {
        Ending::Finished
    };
    let id = format!("p{n:02}");
    let (entry, summary) = new_entry(id.clone(), &r, &log, &results).unwrap();
    (id, summary, entry)
}

/// The spots of `plays` (oldest first) for DDI's key, `skill` given.
fn spots_of(
    song: &Song,
    plays: &[(String, PlaySummary, PlayEntry)],
    skill: Option<Skill>,
) -> Spots {
    let mut h = History::default();
    for (id, s, _) in plays {
        h.add(id.clone(), s.clone());
    }
    let key = BestKey {
        digest: song.chart_digest(0),
        ruleset: ddi_key().best_key(),
        assist: false,
    };
    let to_read = plays_of(&h, &key);
    let entries: Vec<PlayEntry> = plays.iter().map(|(_, _, e)| e.clone()).collect();
    let reads: Vec<Read> = to_read
        .iter()
        .map(|t| Read {
            id: &t.id,
            ruleset: &t.ruleset,
            entry: entries.iter().find(|e| e.id == t.id).unwrap(),
        })
        .collect();
    make(song, key.digest, &reads, skill)
}

fn many(song: &Song, ways: &[Way]) -> Vec<(String, PlaySummary, PlayEntry)> {
    ways.iter()
        .enumerate()
        .map(|(i, w)| kept_play(song, i as u32, *w))
        .collect()
}

/// Three plays erring in the same parts make a spot of them: its parts,
/// its ticks, its first note, never gone through clean before.
#[test]
fn three_plays_erring_in_the_same_parts_make_a_spot() {
    let song = song();
    let err = Way {
        missed: &[5, 6],
        ..CLEAN
    };
    let s = spots_of(&song, &many(&song, &[err, err, err]), None);
    assert_eq!(s.why.counted.len(), 3, "{s}");
    assert_eq!(s.floor, Judgement::W1, "{s}");
    assert_eq!(s.why.trouble, [5, 6], "{s}");
    assert_eq!(s.spots.len(), 1, "{s}");
    let spot = &s.spots[0];
    assert_eq!((spot.first_part, spot.last_part), (5, 6));
    assert_eq!((spot.from, spot.to), (Tick(20 * 48), Tick(28 * 48)));
    assert_eq!(spot.first_note, Tick(20 * 48));
    assert!(!spot.clean_before);
    assert_eq!(spot.rates, [1.0, 1.0]);
    let t = s.trouble().unwrap();
    assert_eq!(t.floor, Judgement::W1);
    assert!(t.spans[0].unwrap().first_time && t.spans[1].is_none());
    assert!(
        s.to_string()
            .contains("spot 1: parts 5 to 6 (beats 20 to 28)"),
        "{s}"
    );
    // A fourth, older, went through it clean: not the first time.
    let s = spots_of(&song, &many(&song, &[CLEAN, err, err, err]), None);
    assert_eq!(s.spots.len(), 1, "{s}");
    assert!(s.spots[0].clean_before, "{s}");
    assert!(!s.trouble().unwrap().spans[0].unwrap().first_time);
}

/// A chart played twice has none, whatever the two did.
#[test]
fn a_chart_played_twice_has_no_spot() {
    let song = song();
    let err = Way {
        missed: &[5, 6],
        ..CLEAN
    };
    let s = spots_of(&song, &many(&song, &[err, err]), None);
    assert!(s.spots.is_empty() && s.why.trouble.is_empty(), "{s}");
}

/// A chart that goes wrong all through is no spot anywhere: a part's rate
/// is against the player's own mean on the chart.
#[test]
fn a_chart_erring_everywhere_has_no_spot() {
    let song = song();
    // Each part's first note missed by every play: every part's rate a
    // quarter, the mean's.
    let firsts = Way {
        firsts: true,
        ..CLEAN
    };
    let s = spots_of(&song, &many(&song, &[firsts; 4]), None);
    assert_eq!(s.why.counted.len(), 4, "{s}");
    assert!((s.why.mean_rate - 0.25).abs() < 1e-9, "{s}");
    assert!(s.spots.is_empty() && s.why.trouble.is_empty(), "{s}");
}

/// Each outlier test leaves its play out and says why; the rest still
/// find the spot.
#[test]
fn each_outlier_test_leaves_its_play_out_and_says_so() {
    let song = song();
    let err = Way {
        missed: &[5, 6],
        ..CLEAN
    };
    // Timing shifted: one play pressed 40 ms late all through.
    let late = Way { bias: 0.040, ..err };
    let s = spots_of(&song, &many(&song, &[err, late, err, err]), None);
    assert_eq!(s.why.left_out.len(), 1, "{s}");
    assert_eq!(s.why.left_out[0].0, "p01");
    assert!(
        matches!(s.why.left_out[0].1, Outlier::TimingShifted { offset_ms, .. } if (offset_ms - 40.0).abs() < 1.0),
        "{s}"
    );
    assert!(
        s.to_string().contains("a play left out, timing shifted"),
        "{s}"
    );
    assert_eq!(s.spots.len(), 1, "{s}");
    // Errors far above their own: five plays with a slip each, one that
    // missed most of the chart.
    let slip = Way {
        missed: &[2],
        ..CLEAN
    };
    let bad = Way {
        missed: &[1, 2, 3, 4, 7, 8],
        ..CLEAN
    };
    let s = spots_of(
        &song,
        &many(&song, &[slip, slip, bad, slip, slip, slip]),
        None,
    );
    assert_eq!(s.why.left_out.len(), 1, "{s}");
    assert_eq!(s.why.left_out[0].0, "p02");
    assert!(matches!(s.why.left_out[0].1, Outlier::Errors { .. }), "{s}");
    assert!(s.to_string().contains("errors far above their own"), "{s}");
    // Far below the skill estimate, where it is confident: a finished
    // play well under what the player makes of the chart.
    // The chart two levels past the player's comfortable line: two levels
    // below them makes 70% of it (the plays missing two parts make 77%,
    // the weak one 64%).
    let skill = Skill {
        scale: model::Scale::Meter,
        comfortable: 8.0,
        hard: 11.0,
        at: 10.0,
    };
    assert!((skill.under() - 70.0).abs() < 1e-9);
    let weak = Way {
        missed: &[1, 13, 19],
        ..CLEAN
    };
    let plays = many(&song, &[err, weak, err, err]);
    assert!(!plays[1].1.worked.as_ref().unwrap().failed);
    let s = spots_of(&song, &plays, Some(skill));
    assert_eq!(s.why.left_out.len(), 1, "{s}");
    assert_eq!(s.why.left_out[0].0, "p01");
    assert!(
        matches!(s.why.left_out[0].1, Outlier::BelowSkill { .. }),
        "{s}"
    );
    assert!(
        s.to_string().contains("far below the skill estimate"),
        "{s}"
    );
    // Without the estimate, the same play counts.
    let s = spots_of(&song, &plays, None);
    assert!(s.why.left_out.is_empty(), "{s}");
}

/// A play quit counts to where it was quit: its last passage's errors are
/// counted, and the parts after it are not reached.
#[test]
fn a_quit_s_last_passage_counts() {
    let song = song();
    // Missing parts 5 and 6, quit near part 6's end (song second 13.9).
    let quit = Way {
        missed: &[5, 6],
        quit: Some(13.9),
        ..CLEAN
    };
    let plays = many(&song, &[quit, quit, quit]);
    assert!(plays.iter().all(|(_, s, _)| s.ended == Ending::Quit));
    let s = spots_of(&song, &plays, None);
    assert_eq!(s.why.counted.len(), 3, "{s}");
    assert_eq!(s.why.trouble, [5, 6], "{s}");
    assert_eq!(s.spots.len(), 1, "{s}");
    assert!(!s.spots[0].clean_before);
}

/// Plays under different song offsets place their judgments alike: the
/// same spots as plays under none.
#[test]
fn plays_under_two_song_offsets_agree() {
    let song = song();
    let at = |offset: f64| Way {
        missed: &[9, 10, 12],
        offset,
        ..CLEAN
    };
    let none = spots_of(&song, &many(&song, &[at(0.0), at(0.0), at(0.0)]), None);
    let mixed = spots_of(&song, &many(&song, &[at(0.137), at(-0.05), at(0.0)]), None);
    assert_eq!(none.spots, mixed.spots, "{none}\n{mixed}");
    assert_eq!(none.floor, mixed.floor);
    assert_eq!(none.why.trouble, mixed.why.trouble);
    assert!(mixed.why.left_out.is_empty(), "{mixed}");
    // 9 and 10 joined, then across the clean 11 to 12: one spot of 16
    // beats.
    assert_eq!(none.spots.len(), 1, "{none}");
    assert_eq!((none.spots[0].first_part, none.spots[0].last_part), (9, 12));
}

/// The same records give the same spots, every time.
#[test]
fn the_same_records_give_the_same_spots() {
    let song = song();
    let err = Way {
        missed: &[3, 4, 11, 12],
        ..CLEAN
    };
    let plays = many(&song, &[CLEAN, err, err, err, err]);
    let a = spots_of(&song, &plays, None);
    let b = spots_of(&song, &plays, None);
    assert_eq!(a, b);
    assert_eq!(a.to_string(), b.to_string());
    assert_eq!(a.spots.len(), 2, "{a}");
}

/// What to read for a song's spots, and when they are kept: a job for a
/// key with enough plays; none once kept for those plays; again once a
/// play is kept; and [`kept`] gives none meanwhile.
#[test]
fn spots_are_asked_for_kept_and_made_again_after_a_play() {
    forget();
    let song = song();
    let err = Way {
        missed: &[5, 6],
        ..CLEAN
    };
    let plays = many(&song, &[err, err, err, err]);
    let mut h = History::default();
    for (id, s, _) in &plays[..2] {
        h.add(id.clone(), s.clone());
    }
    let mut finder = Finder::default();
    // Two plays: no spot can come of them, nothing to read.
    assert_eq!(finder.select(&h, true, Some("s1")), None);
    h.add(plays[2].0.clone(), plays[2].1.clone());
    // Not before the history is in.
    assert_eq!(finder.select(&h, false, Some("s1")), None);
    let job = finder.select(&h, true, Some("s1")).expect("three plays");
    assert_eq!(job.wants.len(), 1);
    assert_eq!(job.ids(), ["p02", "p01", "p00"]);
    // One at a time.
    assert_eq!(finder.select(&h, true, Some("s1")), None);
    let entries: Vec<PlayEntry> = plays.iter().map(|(_, _, e)| e.clone()).collect();
    let made = work(&job, &song, &entries);
    assert_eq!(made[0].spots.spots.len(), 1, "{}", made[0].spots);
    assert_eq!(finder.done(&h, true, made), None, "kept for these plays");
    let key = job.wants[0].key.clone();
    assert!(kept(&h, &key).is_some_and(|s| s.spots.len() == 1));
    // Another song: nothing of it.
    assert_eq!(finder.select(&h, true, Some("s2")), None);
    // A play kept: none until made again.
    h.add(plays[3].0.clone(), plays[3].1.clone());
    assert!(kept(&h, &key).is_none());
    assert_eq!(finder.changed(&h, true, 1), None, "s2 is shown");
    let job = finder.select(&h, true, Some("s1")).expect("made again");
    // Of its four plays, only the new one read: the others judged before.
    assert_eq!(job.wants[0].plays.len(), 4);
    assert_eq!(job.ids(), ["p03"]);
    assert_eq!(finder.changed(&h, true, 2), None, "busy");
    let made = work(&job, &song, &entries);
    assert_eq!(finder.done(&h, true, made), None);
    assert!(kept(&h, &key).is_some());
    forget();
}

/// A job whose chart or records did not read keeps nothing: its song is
/// not asked again at once, but when it is shown again or the history
/// changes (code review 5, spots L5).
#[test]
fn a_job_that_did_not_read_is_asked_again_when_its_song_shows_again() {
    forget();
    let song = song();
    let err = Way {
        missed: &[5, 6],
        ..CLEAN
    };
    let plays = many(&song, &[err, err, err]);
    let mut h = History::default();
    for (id, s, _) in &plays {
        h.add(id.clone(), s.clone());
    }
    let mut finder = Finder::default();
    let job = finder.select(&h, true, Some("s1")).expect("three plays");
    let key = job.wants[0].key.clone();
    // Nothing read: nothing kept, and not asked again at once.
    assert_eq!(finder.failed(&job, &h, true), None);
    assert!(kept(&h, &key).is_none());
    let moved = finder.changed(&h, true, 0).expect("the history moved");
    assert_eq!(moved, job);
    assert_eq!(finder.failed(&moved, &h, true), None);
    // Shown again (another song, then this one): asked again.
    assert_eq!(finder.select(&h, true, Some("s2")), None);
    let again = finder.select(&h, true, Some("s1")).expect("asked again");
    assert_eq!(again, job);
    let entries: Vec<PlayEntry> = plays.iter().map(|(_, _, e)| e.clone()).collect();
    assert_eq!(finder.done(&h, true, work(&again, &song, &entries)), None);
    assert!(kept(&h, &key).is_some());
    forget();
}

/// A job worked a play at a time ([`Working`], the web's turns) gives
/// what [`work`] gives at once (desktop's), each turn judging one play
/// at most, a play whose record was not read left out as there (code
/// review 5, spots M3).
#[test]
fn a_job_worked_a_play_at_a_time_gives_works_answer() {
    forget();
    let song = song();
    let err = Way {
        missed: &[5, 6],
        ..CLEAN
    };
    let late = Way { bias: 0.040, ..err };
    let slip = Way {
        missed: &[2],
        ..CLEAN
    };
    let bad = Way {
        missed: &[1, 2, 3, 4, 7, 8],
        ..CLEAN
    };
    let histories = [
        many(&song, &[err, err, err, err]),
        many(&song, &[err, late, err, err]),
        many(&song, &[slip, slip, bad, slip, slip, slip]),
        many(&song, &[CLEAN, err, err, err, err]),
    ];
    for (n, plays) in histories.iter().enumerate() {
        let mut h = History::default();
        for (id, s, _) in plays {
            h.add(id.clone(), s.clone());
        }
        let job = Job::of(&h, "s1", None).expect("enough plays");
        // Every record read, and one missing.
        for missing in [None, Some(1)] {
            let entries: Vec<PlayEntry> = plays
                .iter()
                .enumerate()
                .filter(|(i, _)| Some(*i) != missing)
                .map(|(_, (_, _, e))| e.clone())
                .collect();
            let whole = work(&job, &song, &entries);
            let mut working = Working::new(job.clone(), entries.clone());
            assert_eq!(working.job(), &job);
            let mut turns = 0;
            let made = loop {
                if let Some(made) = working.step(&song) {
                    break made;
                }
                turns += 1;
            };
            assert_eq!(made, whole, "history {n}, missing {missing:?}");
            assert_eq!(turns, entries.len(), "one play a turn: history {n}");
        }
    }
    forget();
}

/// The plays replayed on this thread so far ([`judge`]'s count).
fn replays() -> usize {
    REPLAYS.with(std::cell::Cell::get)
}

/// After a play is kept, a key's spots made again are those of every
/// play judged afresh, byte for byte (the spots, the floor, `why` and
/// what is said of them), on desktop's whole job as on the web's turns;
/// the plays replayed for it are counted (efficiency 1).
#[test]
fn a_play_kept_gives_the_spots_of_every_play_judged_afresh() {
    forget();
    let song = song();
    let err = Way {
        missed: &[5, 6],
        ..CLEAN
    };
    let late = Way { bias: 0.040, ..err };
    let slip = Way {
        missed: &[2, 5],
        ..CLEAN
    };
    let ways: Vec<Way> = (0..=SPOT_PLAYS)
        .map(|i| match i % 5 {
            0 => slip,
            3 => late,
            _ => err,
        })
        .collect();
    let plays = many(&song, &ways);
    let entries: Vec<PlayEntry> = plays.iter().map(|(_, _, e)| e.clone()).collect();
    let mut h = History::default();
    for (id, s, _) in &plays[..SPOT_PLAYS] {
        h.add(id.clone(), s.clone());
    }
    let mut finder = Finder::default();
    let job = finder.select(&h, true, Some("s1")).expect("enough plays");
    let before = replays();
    let made = work(&job, &song, &entries);
    assert_eq!(replays() - before, SPOT_PLAYS, "every play judged");
    assert_eq!(finder.done(&h, true, made), None);
    // The newest play kept: the oldest is no longer read.
    let (id, s, _) = &plays[SPOT_PLAYS];
    h.add(id.clone(), s.clone());
    let job = finder.changed(&h, true, 1).expect("a play kept");
    let read: Vec<PlayEntry> = entries
        .iter()
        .filter(|e| job.ids().contains(&e.id))
        .cloned()
        .collect();
    let before = replays();
    let made = work(&job, &song, &read);
    let replayed = replays() - before;
    let mut working = Working::new(job.clone(), read);
    let turned = loop {
        if let Some(made) = working.step(&song) {
            break made;
        }
    };
    assert_eq!(turned, made, "a play at a time as at once");
    // Every play judged afresh.
    forget();
    let fresh = work(
        &Job::of(&h, "s1", None).expect("enough plays"),
        &song,
        &entries,
    );
    assert_eq!(made, fresh);
    assert_eq!(made[0].spots.to_string(), fresh[0].spots.to_string());
    assert_eq!(made[0].spots.why.read, SPOT_PLAYS);
    assert!(!made[0].spots.spots.is_empty(), "{}", made[0].spots);
    assert!(!made[0].spots.why.left_out.is_empty(), "{}", made[0].spots);
    assert_eq!(replayed, 1, "the plays replayed after a play kept");
    forget();
}

/// What a song's job reads, key by key (cleanup 7 pins it): each
/// comparable key of the song's plays as played and as judged again, in
/// the order the history lists them; each key's plays by its chart's
/// digest under any song id, the newest first, not autoplayed, each under
/// the first of its rules that is the key's; a key with too few plays
/// left out.
#[test]
fn a_songs_job_reads_each_key_of_its_plays() {
    forget();
    let song = song();
    let other = parse_simfile(
        "#TITLE:Other;#OFFSET:0;#BPMS:0=120;\n#NOTES:\n dance-single:\n :\n Hard:\n 6:\n 0,0,0,0,0:\n1000\n0100\n0010\n0001\n;\n",
        "sm",
    )
    .unwrap();
    let (d0, d1) = (song.chart_digest(0), other.chart_digest(0));
    let ddi = practice();
    let itg = ddi_engine::rules::presets::itg().key();
    let base = kept_play(&song, 0, CLEAN).1;
    // (id, song id, digest, played under, judged again under, assist,
    // autoplayed, worked out)
    type Play<'a> = (
        &'a str,
        &'a str,
        ChartDigest,
        &'a RulesetKey,
        Option<&'a RulesetKey>,
        bool,
        bool,
        bool,
    );
    let plays: [Play; 13] = [
        ("p00", "s1", d0, &ddi, None, false, false, true),
        ("p01", "s1", d0, &ddi, None, true, false, true),
        ("p02", "s1", d1, &ddi, None, false, false, true),
        ("p03", "s2", d0, &ddi, None, false, false, true),
        ("p04", "s1", d0, &itg, Some(&ddi), false, false, true),
        ("p05", "s1", d0, &ddi, None, false, true, true),
        ("p06", "s1", d0, &ddi, None, false, false, false),
        ("p07", "s1", d0, &ddi, None, false, false, true),
        ("p08", "s1", d1, &ddi, None, false, false, true),
        ("p09", "s1", d1, &ddi, None, false, false, true),
        ("p10", "s2", d0, &itg, None, false, false, true),
        ("p11", "s1", d0, &ddi, Some(&itg), false, false, true),
        ("p12", "s3", d1, &itg, None, false, false, true),
    ];
    let mut h = History::default();
    for (n, (id, song_id, digest, played, again, assist, auto, worked)) in
        plays.into_iter().enumerate()
    {
        let mut s = base.clone();
        s.time = 1_760_000_000_000.0 + n as f64 * 60_000.0;
        s.chart.song = song_id.into();
        s.chart.digest = digest;
        s.ruleset = played.clone();
        s.autoplay = auto;
        let w = s.worked.as_mut().unwrap();
        w.assist = assist;
        let w = w.clone();
        s.worked = worked.then(|| w.clone());
        s.rejudged = again.map(|r| Rejudged {
            ruleset: r.clone(),
            worked: Some(w),
        });
        h.add(id.into(), s);
    }
    let want = |digest: ChartDigest, key: &RulesetKey, plays: &[(&str, &RulesetKey)]| Want {
        key: BestKey {
            digest,
            ruleset: key.best_key(),
            assist: false,
        },
        plays: plays
            .iter()
            .map(|(id, r)| ToRead {
                id: id.to_string(),
                ruleset: (*r).clone(),
                judged: None,
            })
            .collect(),
        skill: None,
    };
    let expected = Job {
        song: "s1".into(),
        digests: vec![d0, d1, d0],
        wants: vec![
            want(
                d0,
                &ddi,
                &[
                    ("p11", &ddi),
                    ("p07", &ddi),
                    ("p04", &ddi),
                    ("p03", &ddi),
                    ("p00", &ddi),
                ],
            ),
            want(d1, &ddi, &[("p09", &ddi), ("p08", &ddi), ("p02", &ddi)]),
            want(d0, &itg, &[("p11", &itg), ("p10", &itg), ("p04", &itg)]),
        ],
    };
    assert_eq!(Job::of(&h, "s1", None), Some(expected));
    assert_eq!(Job::of(&h, "s3", None), None, "one play of its key");
    forget();
}

/// No job begins while a play runs (the web's spots wait for its end,
/// as desktop's are never asked then); once it is over, the job due then
/// (code review 5, spots M3).
#[test]
fn no_job_begins_while_a_play_runs() {
    forget();
    let song = song();
    let err = Way {
        missed: &[5, 6],
        ..CLEAN
    };
    let plays = many(&song, &[err, err, err]);
    let mut h = History::default();
    for (id, s, _) in &plays {
        h.add(id.clone(), s.clone());
    }
    let mut finder = Finder::default();
    assert_eq!(finder.set_playing(&h, true, true), None);
    assert!(finder.playing());
    assert_eq!(finder.select(&h, true, Some("s1")), None, "playing");
    assert_eq!(finder.changed(&h, true, 1), None, "playing");
    let job = finder.set_playing(&h, true, false).expect("due once over");
    assert_eq!(job.ids().len(), 3);
    assert!(finder.busy());
    forget();
}

/// What working out one chart's spots costs: records read and notes
/// judged for [`SPOT_PLAYS`] plays of a long chart (an ignored test: it
/// prints the time, asserting nothing of it).
#[test]
#[ignore]
fn bench_one_chart_s_spots() {
    // About three minutes at 160 BPM, eighth notes: 960 notes.
    let measure = "1000\n0100\n0010\n0001\n1000\n0100\n0010\n0001\n";
    let notes = vec![measure; 120].join(",\n");
    let sm = format!(
        "#TITLE:Long;#OFFSET:0;#BPMS:0=160;\n#NOTES:\n dance-single:\n :\n Hard:\n 9:\n 0,0,0,0,0:\n{notes};\n"
    );
    let song = parse_simfile(&sm, "sm").unwrap();
    let plays: Vec<_> = (0..SPOT_PLAYS as u32)
        .map(|n| {
            kept_play(
                &song,
                n,
                Way {
                    missed: &[10, 11, 40],
                    bias: 0.004 * f64::from(n % 5),
                    ..CLEAN
                },
            )
        })
        .collect();
    let started = std::time::Instant::now();
    let s = spots_of(&song, &plays, None);
    let took = started.elapsed();
    eprintln!(
        "{} records read, {} notes judged, {} spots: {:.2} ms",
        s.why.read,
        s.why.judged,
        s.spots.len(),
        took.as_secs_f64() * 1000.0
    );
}

/// A chart with a stop on a part's bound, a warp over another, a note
/// before beat 0's part ends and a hold over a bound, for
/// [`the_ratings_parts_are_the_spots_parts`].
fn stops_and_warps() -> Song {
    let measure = "1000\n0200\n0010\n0301\n";
    let notes = [measure; 12].join(",\n");
    let ssc = format!(
        "#VERSION:0.83;#TITLE:Parts;#OFFSET:-0.1;#BPMS:0=120;#STOPS:8=1.5;#WARPS:20=4;\n#NOTEDATA:;#STEPSTYPE:dance-single;#DIFFICULTY:Hard;#METER:6;#NOTES:\n{notes};\n"
    );
    parse_simfile(&ssc, "ssc").unwrap()
}

/// The chart estimate's expectation by part (`ddi_rating::expected_parts`,
/// round E3; read by the announcer's experimental remarks,
/// `announcer.remarks`, off by default) is read over the parts
/// the spots cut a chart in, given their bounds: it places a time where
/// the spots place a judgment ([`part_of`], against `ddi_rating::part_of`)
/// and has a part for each of theirs. Every bundled Single chart and one
/// with a stop and a warp, at every judgeable note's time, a hold's end
/// and each bound's edges. Fails if either side's parts drift.
#[test]
fn the_ratings_parts_are_the_spots_parts() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut songs = ddi_library::bundled_charts::songs(&root).unwrap();
    let odd = stops_and_warps();
    let b = bounds(&odd, 0);
    assert_eq!(b[2] - b[1], 3_500_000, "the stop lengthens the third part");
    assert_eq!(b[4], b[5], "the warp empties the sixth part");
    songs.push(("stops and warps".into(), odd));
    let mut charts = 0;
    for (id, song) in &songs {
        for (i, c) in song.charts.iter().enumerate() {
            if c.layout != "dance-single" || c.derivation.is_some() {
                continue;
            }
            charts += 1;
            let b = bounds(song, i);
            let player = Player::new(song, i, practice().build(c), PlayOptions::default());
            let mut times: Vec<f64> = player
                .judge()
                .notes()
                .iter()
                .filter(|n| n.judgeable)
                .flat_map(|n| [n.seconds, n.end_seconds])
                .collect();
            for &x in &b {
                let x = x as f64 / 1e6;
                for d in [-1e-3 - 1e-6, -1e-3, -1e-3 + 1e-6, -1e-6, 0.0, 1e-6] {
                    times.push(x + d);
                }
            }
            for t in times {
                assert_eq!(ddi_rating::part_of(&b, t), part_of(&b, t), "{id} {i}: {t}");
            }
            let e =
                ddi_rating::expected_parts(song, i, &b).unwrap_or_else(|e| panic!("{id} {i}: {e}"));
            for parts in &e.levels {
                assert_eq!(parts.len(), b.len().max(1), "{id} {i}");
            }
        }
    }
    assert!(charts >= 20, "{charts} charts");
    // The same slack, and the same answer at the edges: no bounds, one,
    // before the first, long past the last, a time a part's bound rounds
    // to either way.
    assert_eq!(ddi_rating::PLACE_SLACK.to_bits(), PLACE_SLACK.to_bits());
    let edges: [&[i64]; 4] = [
        &[],
        &[1_000_000],
        &[0, 1_000_000, 1_000_000, 2_000_000],
        &[-500, 7],
    ];
    for b in edges {
        for t in [
            -1e9,
            -5.0,
            -1e-3,
            -0.000_999_5,
            0.0,
            0.998_999_5,
            0.999,
            1.0,
            1.999,
            2.5,
            1e9,
        ] {
            assert_eq!(ddi_rating::part_of(b, t), part_of(b, t), "{b:?}: {t}");
        }
    }
}
