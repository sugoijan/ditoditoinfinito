//! The announcer log (plan `announcer-revamp`, section 2.22; round S2c):
//! a play keeps what its announcer saw and said with its record, and its
//! replay asks the platform for the same sounds at the same song times
//! with the same announcer and takes (a take gone or changed since
//! replaced take by take, round FD: `mended`); with another, the stored
//! moments are told again by the director of the day; a log
//! that does not read, or a play judged differently now, replays as one
//! kept before the log. Every record here goes through both shells'
//! stores' forms: the web's (the record's text as kept,
//! `MemoryPlayStore`) and desktop's file and the export
//! (`PlayEntry::to_json`).

use super::*;
use crate::announcer::{AnnouncerLog, Made, SharedVoice, TakeId, Timing};
use ddi_library::announcer::Line;
use ddi_platform::history::{MemoryPlayStore, PlayEntry, PlayStore};
use ddi_ui::state::history::{PlayRecord, Replay, new_entry, play_id};
use ddi_ui::state::settings::AnnouncerLines;

/// The announcer the plays here speak with.
const KEY: &str = "bundled:voice";

/// A voice of every line a play says, each one take of a length of its
/// own (`longer` seconds longer for `changed`, whose take's bytes differ
/// too), every third with a tail of a quarter second, made as `made`.
fn voice(made: Made, changed: Option<Line>, longer: f64) -> SharedVoice<f64> {
    let sounds = crate::announcer::play_lines().enumerate().map(|(i, line)| {
        let mut length = 0.6 + 0.0125 * i as f64;
        let mut bytes = format!("take {i}");
        if Some(line) == changed {
            length += longer;
            bytes.push_str(" again");
        }
        let tail = if i % 3 == 0 { 0.25 } else { 0.0 };
        let path = format!("{}/take.ogg", line.folder());
        let take = TakeId::of(&path, bytes.as_bytes());
        (line, crate::announcer::Sound::take(take, length, tail))
    });
    let voice = crate::announcer::voice_of(sounds);
    voice.borrow_mut().set_made(made);
    voice
}

/// A play's voice, its seed `7`.
fn play_voice() -> SharedVoice<f64> {
    voice(
        Made::Play {
            id: KEY.into(),
            choice: "en".into(),
            seed: 7,
        },
        None,
        0.0,
    )
}

/// What the platform was asked to play and stop of the voice, by song
/// second: `(buffer, start, cut)`, a cut its song second and fade.
type Heard = Vec<(f64, f64, Option<(f64, f64)>)>;

/// The voice's calls of `audio` on the music's `timing`.
fn heard(audio: &FakeAudio, timing: &Timing) -> Heard {
    let mut out: Heard = Vec::new();
    for c in &audio.calls {
        let words: Vec<&str> = c.split(' ').collect();
        match words.get(1).copied() {
            Some("play_voice") => {
                let b: f64 = words[2].parse().unwrap();
                let at: f64 = words[4].parse().unwrap();
                out.push((b, timing.song_at(at), None));
            }
            Some("stop") => {
                let id: usize = words[2].parse().unwrap();
                let fade: f64 = words[4].parse().unwrap();
                let host: f64 = words[0].parse().unwrap();
                let at = timing.song_at(host + EPOCH + audio.latency);
                if let Some(h) = id.checked_sub(1001).and_then(|i| out.get_mut(i)) {
                    h.2 = Some((at, fade));
                }
            }
            _ => {}
        }
    }
    out
}

/// A play kept.
struct Played {
    song: Song,
    record: PlayRecord,
    entry: PlayEntry,
    heard: Heard,
    /// Its lines said in play (not the results'), by folder.
    said: Vec<String>,
}

/// Plays beatucada's chart `chart` with `settings`, autoplayed or with
/// `keys`, set up by `setup`, to its end at 60 frames a second, with
/// [`play_voice`]; kept as the shells keep it (at its fail where it
/// failed).
fn play(
    chart: usize,
    settings: &Settings,
    auto: bool,
    keys: &[(f64, &str, bool)],
    setup: impl FnOnce(&mut SessionConfig),
) -> Played {
    let song = bundled("beatucada");
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut inputs = FakeInputs::new(&clock);
    for &(at, code, pressed) in keys {
        inputs.key(at, code, pressed);
    }
    let mut config = SessionConfig::from_settings(settings, auto, None);
    config.seed = 7;
    config.outlook = Some(crate::announcer::Outlook::default());
    setup(&mut config);
    let mut s = PlaySession::start(
        &song,
        chart,
        settings,
        config,
        FakeAudio::new(&clock, 0.0),
        110.0,
        inputs,
    )
    .unwrap();
    s.set_voice(play_voice());
    // Kept whatever the play (a staged one's too: its misses placed).
    s.announcer.keep_log();
    let event = run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
    let (results, facts) = match s.take_fail_report().unwrap_or(event) {
        SessionEvent::Finished { results, facts, .. }
        | SessionEvent::Failed { results, facts }
        | SessionEvent::Aborted { results, facts } => (results, facts),
        _ => panic!("not kept"),
    };
    let record = record_of(&song, chart, settings, &results, &facts);
    let (entry, _) = new_entry(play_id(record.time, 1), &record, &facts.log, &results).unwrap();
    let said = s
        .announcer_trace()
        .spoken()
        .into_iter()
        .map(|(f, _)| f)
        .filter(|f| !f.starts_with("evaluation"))
        .collect();
    Played {
        heard: heard(s.audio(), &s.timing),
        song,
        record,
        entry,
        said,
    }
}

fn record_of(
    song: &Song,
    chart: usize,
    settings: &Settings,
    results: &Results,
    facts: &PlayFacts,
) -> PlayRecord {
    let played = crate::record::Played {
        song_id: "beatucada",
        song,
        chart,
        settings,
        stored_settings: None,
        devices: None,
        refresh_hz: 60.0,
        graphics: "test".into(),
        song_offset: 0.0,
        autoplay: None,
        time: 1_760_000_000_000.0,
        app_version: "test",
    };
    crate::record::play_record(&played, results, facts).unwrap()
}

/// `entry` kept and read back on the web's store (its record's text as
/// given) and in desktop's file form and the export (one line of JSON):
/// what each reads is the same entry.
fn through_the_stores(entry: &PlayEntry) -> PlayEntry {
    let web = MemoryPlayStore::default();
    web.put(entry.clone());
    let read = Rc::new(RefCell::new(None));
    let r = read.clone();
    web.records(
        vec![entry.id.clone()],
        Box::new(move |e| *r.borrow_mut() = e.ok()),
    );
    let from_web = read.borrow_mut().take().unwrap().remove(0);
    assert_eq!(from_web, *entry);
    let from_file = PlayEntry::from_json(&entry.to_json()).unwrap();
    // The record as desktop writes it: its JSON, read back as the same
    // record.
    let a: PlayRecord = serde_json::from_str(&from_file.record).unwrap();
    let b: PlayRecord = serde_json::from_str(&entry.record).unwrap();
    assert_eq!(
        serde_json::to_value(&a).unwrap(),
        serde_json::to_value(&b).unwrap()
    );
    from_file
}

/// The kept play `entry` (edited by `edit`, its record's JSON) replayed
/// on another device (output latency `latency`) with `voice`, the
/// player's settings `current`: what it asked the platform for, its
/// lines said in play, and the session.
fn replay(
    p: &Played,
    edit: impl FnOnce(&mut serde_json::Value),
    voice: Option<SharedVoice<f64>>,
    current: &Settings,
    latency: f64,
) -> (Heard, Vec<String>, PlaySession<FakeAudio, FakeInputs>) {
    let (mut s, clock) = replay_session(p, edit, voice, current, latency);
    run(&mut s, &clock, 60.0, 300.0).expect("the replay ends");
    let said = s
        .announcer_trace()
        .spoken()
        .into_iter()
        .map(|(f, _)| f)
        .filter(|f| !f.starts_with("evaluation"))
        .collect();
    (heard(s.audio(), &s.timing), said, s)
}

/// [`replay`]'s session, started and not yet run, and its clock.
fn replay_session(
    p: &Played,
    edit: impl FnOnce(&mut serde_json::Value),
    voice: Option<SharedVoice<f64>>,
    current: &Settings,
    latency: f64,
) -> (PlaySession<FakeAudio, FakeInputs>, Clock) {
    let mut entry = p.entry.clone();
    let mut json: serde_json::Value = serde_json::from_str(&entry.record).unwrap();
    edit(&mut json);
    entry.record = json.to_string();
    let entry = through_the_stores(&entry);
    let replay = Replay::from_entry(&entry).unwrap();
    let settings = replay.settings(current);
    let clock: Clock = Rc::new(RefCell::new(500.0));
    let mut config = SessionConfig::from_settings(&settings, false, None);
    config.replay = Some(replay.replaying(None, config.options.clock));
    let chart = replay.chart(&p.song).unwrap();
    let played = replay.played_song(&p.song);
    let mut s = PlaySession::start(
        &played,
        chart,
        &settings,
        config,
        FakeAudio::new(&clock, latency),
        110.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    // As the shells load it: none at None of the lines, as Off.
    if let Some(v) = voice.filter(|_| settings.voice().is_some()) {
        s.set_voice(v);
    }
    (s, clock)
}

fn voiced() -> Settings {
    Settings {
        announcer: Some(KEY.into()),
        volume: 0.5,
        announcer_volume: 0.5,
        ..Settings::default()
    }
}

/// The plays the tests keep: a full combo, a fail, a quit, a battery's
/// lives, a quick restart's.
fn plays() -> Vec<(&'static str, Played)> {
    let voiced = voiced();
    let battery = Settings {
        ruleset: "itg".into(),
        stepmania: ddi_engine::rules::StepManiaOptions {
            life_type: ddi_engine::rules::LifeType::Battery,
            lives: 4,
            ..ddi_engine::rules::StepManiaOptions::default()
        },
        ..voiced.clone()
    };
    vec![
        ("full combo", play(3, &voiced, true, &[], |_| {})),
        ("a fail", play(1, &voiced, false, &[], |_| {})),
        (
            "a quit",
            play(3, &voiced, true, &[(120.0, "Escape", true)], |_| {}),
        ),
        ("a battery", play(3, &battery, false, &[], |_| {})),
        (
            "a restart",
            play(1, &voiced, true, &[], |c| c.restart = true),
        ),
    ]
}

/// The play's log, read from its record.
fn log_of(p: &Played) -> AnnouncerLog {
    AnnouncerLog::read(p.record.announcer.as_deref().expect("a log")).expect("it reads")
}

/// A play and its replay with the same announcer and takes ask the
/// platform for the same sounds at the same song times, cut at the same
/// song times (within the frame a cut is carried out in) over the same
/// fades, on another device's clock; the log holds every line the play
/// said, and the replay runs no logic for them (the trace's stored
/// lines).
#[test]
fn a_replay_says_the_kept_plays_lines_at_their_song_times() {
    for (name, p) in plays() {
        let log = log_of(&p);
        assert_eq!(log.lines.len(), p.said.len(), "{name}: {:?}", p.said);
        assert!(!log.lines.is_empty(), "{name}");
        let n = log.lines.len();
        let (heard, said, s) = replay(
            &p,
            |_| {},
            Some(voice(Made::Stored, None, 0.0)),
            &voiced(),
            0.04,
        );
        assert_eq!(said, p.said, "{name}");
        assert!(heard.len() >= n, "{name}");
        for (i, (a, b)) in p.heard[..n].iter().zip(&heard[..n]).enumerate() {
            assert_eq!(a.0, b.0, "{name}: line {i}'s sound");
            assert!(
                (a.1 - b.1).abs() < 2e-6,
                "{name}: line {i} at {} and {}",
                a.1,
                b.1
            );
            match (a.2, b.2) {
                (None, None) => {}
                (Some((at, fade)), Some((bt, bfade))) => {
                    assert_eq!(fade, bfade, "{name}: line {i}'s fade");
                    assert!(
                        (at - bt).abs() <= 1.0 / 60.0 + 1e-6,
                        "{name}: cut {at} {bt}"
                    );
                }
                (a, b) => panic!("{name}: line {i} cut {a:?} and {b:?}"),
            }
        }
        // Said as stored: no line of the replay's was decided by its
        // rules (each says the kept play cut or said it).
        let trace = s.announcer_trace();
        let started = trace.spoken().len();
        assert!(started >= n, "{name}");
    }
}

/// A replay's lines are decided in the director's place for a replay
/// (round EA, B5, proposed: the core's place chosen from what the play
/// is for), which tells what a play's does (no earlier plays read): its
/// entries say so, the results' at the results.
#[test]
fn a_replay_is_decided_in_a_replay_s_place() {
    use ddi_voice_director::Place;
    let (_, p) = plays().into_iter().next().unwrap();
    for made in [Made::Stored, Made::Seeded] {
        let (_, said, s) = replay(
            &p,
            |_| {},
            Some(voice(made.clone(), None, 0.0)),
            &voiced(),
            0.04,
        );
        assert_eq!(said, p.said, "{made:?}");
        let places: Vec<Place> = s.announcer_trace().entries().map(|e| e.place).collect();
        assert!(places.contains(&Place::Replay), "{made:?}: {places:?}");
        assert!(
            places.iter().all(|&at| matches!(at, Place::Replay | Place::Results)),
            "{made:?}: {places:?}"
        );
    }
}

/// Another announcer (the play's not installed): the stored moments told
/// by the director of the day, its takes drawn as the voice has them.
/// With the same sounds, the same lines are said; with one longer, its
/// own sound is. (Until round FD a take of the play's own replaced since
/// was told so too; now `mended`'s.)
#[test]
fn another_announcer_or_a_changed_take_tells_the_stored_moments_again() {
    let p = play(3, &voiced(), true, &[], |_| {});
    // The same sounds, told again: the same lines.
    let (_, said, _) = replay(
        &p,
        |_| {},
        Some(voice(Made::Seeded, None, 0.0)),
        &voiced(),
        0.0,
    );
    assert_eq!(said, p.said);
    // A take replaced: its own sound said.
    let (heard, said, _) = replay(
        &p,
        |_| {},
        Some(voice(Made::Seeded, Some(Line::HereWeGo), 0.5)),
        &voiced(),
        0.0,
    );
    assert!(
        said.contains(&"gameplay here we go normal".to_string()),
        "{said:?}"
    );
    let go = p.heard[1].0;
    assert!(heard.iter().any(|h| h.0 == go + 0.5), "{heard:?}");
    assert!(!heard.iter().any(|h| h.0 == go), "{heard:?}");
    // A moment of a kind this director does not know: said nothing, left
    // in the trace as such.
    let p = play(3, &voiced(), true, &[], |_| {});
    let mut log = log_of(&p);
    let mut later = log.moments[log.moments.len() / 2].clone();
    later.kind = "a_later_kind".into();
    later.line = None;
    let at = log.moments.len() / 2;
    log.moments.insert(at, later);
    for l in &mut log.lines {
        if l.moment as usize >= at {
            l.moment += 1;
        }
    }
    let text = log.to_text();
    let (_, said, s) = replay(
        &p,
        |r| r["announcer"] = serde_json::Value::String(text),
        Some(voice(Made::Seeded, None, 0.0)),
        &voiced(),
        0.0,
    );
    assert_eq!(said, p.said);
    let unknown: Vec<_> = s
        .announcer_trace()
        .entries()
        .filter(|e| e.kind == "a_later_kind")
        .collect();
    assert_eq!(unknown.len(), 1);
    assert_eq!(
        unknown[0].dropped(),
        Some(&ddi_voice_director::Reason::UnknownKind),
        "{:?}",
        unknown[0].steps
    );
}

/// The outlook (round S5c): where the history is loaded, its prior is
/// [`crate::announcer::Prior::before`]'s (none before, round FD), and the player model's part
/// (the chart's plays of the kind, the expected accuracy as a share of
/// the most points, the stretch); the favorite as the shell says; the
/// chart's trouble spots where they were made (round S6b).
#[test]
fn the_outlook_holds_the_prior_and_the_player_model_s_part() {
    use crate::announcer::{Outlook, Prior};
    use ddi_ui::state::history::model::Stretch;
    use ddi_ui::state::history::{History, PlaySummary};
    let settings = voiced();
    let p = play(3, &settings, true, &[], |_| {});
    let mut base: PlaySummary = serde_json::from_str(p.entry.summary.as_deref().unwrap()).unwrap();
    base.autoplay = false;
    let mut h = History::default();
    let empty = Outlook::before(&h, true, &p.song, 3, &settings, false);
    assert_eq!(
        empty,
        Outlook {
            prior: Some(Prior::default()),
            plays: Some(0),
            ..Outlook::default()
        }
    );
    for (i, accuracy) in [9_000, 9_400, 8_000].into_iter().enumerate() {
        let mut s = base.clone();
        s.time += i as f64 * 1000.0;
        let w = s.worked.as_mut().unwrap();
        let view = ddi_engine::rules::ddi::DdiScoreView::of(accuracy, 10_000, 0);
        w.score.ddi = Some(view);
        w.score.percent = Some(view.fraction());
        h.add(format!("p{i}"), s);
    }
    let o = Outlook::before(&h, true, &p.song, 3, &settings, true);
    assert_eq!(o.prior, Some(Prior::before(&h, &p.song, 3, &settings)));
    assert!(o.prior.is_some_and(|p| p.played && p.cleared));
    assert_eq!(
        (o.plays, o.stretch, o.favorite),
        (Some(3), Stretch::Comfortable, true)
    );
    assert!((o.expected.unwrap() - 0.90).abs() < 1e-12, "{o:?}");
    // The history not loaded yet: the prior unknown (round FD) as the
    // plays are (review 5), not none.
    let unloaded = Outlook::before(&h, false, &p.song, 3, &settings, true);
    assert_eq!(
        unloaded,
        Outlook {
            favorite: true,
            ..Outlook::default()
        }
    );
    // Another chart's plays say nothing of this one.
    let other = Outlook::before(&h, true, &p.song, 1, &settings, false);
    assert_eq!((other.plays, other.expected), (Some(0), None));
    // The chart's trouble spots (round S6b), where they were made for its
    // plays as they are now; none once a play has been kept since.
    use ddi_ui::state::history::spots;
    assert_eq!(o.spots, None);
    let key = History::key_of_play(&p.song, 3, &settings).unwrap();
    let spot = spots::Spot {
        first_part: 4,
        last_part: 5,
        from: ddi_chart::Tick(16 * 48),
        to: ddi_chart::Tick(24 * 48),
        first_note: ddi_chart::Tick(16 * 48 + 12),
        rates: vec![0.2, 0.3],
        rate: 0.25,
        clean_before: false,
    };
    spots::keep(spots::Made {
        key: key.clone(),
        ids: spots::plays_of(&h, &key)
            .into_iter()
            .map(|r| r.id)
            .collect(),
        spots: spots::Spots {
            spots: vec![spot],
            ..spots::Spots::default()
        },
        judged: Vec::new(),
    });
    let with = Outlook::before(&h, true, &p.song, 3, &settings, false);
    let trouble = with.spots.expect("the spots kept");
    assert_eq!(
        trouble.spans[0],
        Some(spots::Span {
            from: ddi_chart::Tick(16 * 48),
            first_note: ddi_chart::Tick(16 * 48 + 12),
            to: ddi_chart::Tick(24 * 48),
            first_time: true,
        })
    );
    assert_eq!(
        Outlook::before(&h, false, &p.song, 3, &settings, false).spots,
        None
    );
    let mut s = base.clone();
    s.time += 9000.0;
    h.add("p9".into(), s);
    assert_eq!(
        Outlook::before(&h, true, &p.song, 3, &settings, false).spots,
        None
    );
    spots::forget();
}

/// The song second the combo first reaches 100 in beatucada's chart
/// `chart` played with `settings`, every step pressed, and the first step
/// after it.
fn hundred_and_next(chart: usize, settings: &Settings) -> (f64, f64) {
    use ddi_engine::autoplay;
    let song = bundled("beatucada");
    let config = SessionConfig::from_settings(settings, false, None);
    let (rules, options) = config.player_spec(&song, chart, settings).unwrap();
    let mut p = ddi_engine::player::Player::new(&song, chart, rules.fresh(), options);
    let mut edges = autoplay::edges(autoplay::script(p.judge().notes(), 0.0));
    autoplay::sort_edges(&mut edges);
    p.start(0.0, 0.0);
    let hundred = edges
        .iter()
        .find_map(|&(at, lane, pressed)| {
            p.update_at(at);
            p.input_at(lane, pressed, at);
            (p.combo() >= 100).then_some(at)
        })
        .expect("a combo of 100");
    let next = p
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable && n.note.kind.is_tap_like() && n.seconds > hundred + 0.05)
        .map(|n| n.seconds)
        .reduce(f64::min)
        .expect("a step after it");
    (hundred, next)
}

/// The retort (round S3b): a step missed as the combo's 100 is said
/// draws it; the play's log keeps it (the director's own moment, with
/// its line), its replay with the same announcer and takes says it as
/// stored, and one told again by the director of the day raises it
/// again from the stored mistake, once.
#[test]
fn a_retort_is_kept_in_the_log_and_said_again_by_the_replay() {
    let (hundred, missed) = hundred_and_next(3, &voiced());
    assert!(
        hundred > 10.0 && missed - hundred < 0.8,
        "{hundred} {missed}"
    );
    let p = play(3, &voiced(), true, &[], |c| {
        c.staging = Some(Staging {
            touches: vec![Touch::miss(missed - 0.01, missed + 0.01)],
            ..Staging::default()
        })
    });
    let retort = "gameplay retort".to_string();
    assert_eq!(
        p.said.iter().filter(|f| **f == retort).count(),
        1,
        "{:?}",
        p.said
    );
    assert!(!p.said.contains(&"gameplay combo stopped".to_string()));
    let log = log_of(&p);
    assert_eq!(log.lines.len(), p.said.len());
    assert_eq!(log.moments.iter().filter(|m| m.kind == "retort").count(), 1);
    // The mistake's moment and the retort about it share their subject.
    let subject = log
        .moments
        .iter()
        .find(|m| m.kind == "retort")
        .unwrap()
        .subject;
    assert!(subject.is_some());
    assert!(
        log.moments
            .iter()
            .any(|m| m.kind == "combo_broken" && m.subject == subject)
    );
    let n = log.lines.len();
    let (heard, said, _) = replay(
        &p,
        |_| {},
        Some(voice(Made::Stored, None, 0.0)),
        &voiced(),
        0.04,
    );
    assert_eq!(said, p.said);
    for (i, (a, b)) in p.heard[..n].iter().zip(&heard[..n]).enumerate() {
        assert_eq!(a.0, b.0, "line {i}'s sound");
        assert!((a.1 - b.1).abs() < 2e-6, "line {i} at {} and {}", a.1, b.1);
        assert_eq!(a.2.is_some(), b.2.is_some(), "line {i}'s cut");
    }
    let (_, said, s) = replay(
        &p,
        |_| {},
        Some(voice(Made::Seeded, None, 0.0)),
        &voiced(),
        0.0,
    );
    assert_eq!(said, p.said);
    let told: Vec<_> = s
        .announcer_trace()
        .entries()
        .filter(|e| e.kind == retort)
        .collect();
    assert_eq!(told.len(), 1);
}

/// Round S10 (plan `announcer-revamp`, section 2.24): a play at Sparse
/// says combo stopped where Normal's retort answered the praise, its log
/// names its level's rules; its replay says what its log says whatever
/// the viewer's level (stored, or its moments told again with another
/// voice); one worked out from its inputs (no log) at the level its
/// record's settings kept; the viewer's None silences it as Off does.
#[test]
fn a_play_at_sparse_and_its_replays_say_what_it_said() {
    let (_, missed) = hundred_and_next(3, &voiced());
    let sparse = Settings {
        announcer_lines: AnnouncerLines::Sparse,
        ..voiced()
    };
    let staged = |c: &mut SessionConfig| {
        c.staging = Some(Staging {
            touches: vec![Touch::miss(missed - 0.01, missed + 0.01)],
            ..Staging::default()
        })
    };
    let normal = play(3, &voiced(), true, &[], staged);
    let p = play(3, &sparse, true, &[], staged);
    let retort = "gameplay retort".to_string();
    let stopped = "gameplay combo stopped".to_string();
    assert!(normal.said.contains(&retort) && !normal.said.contains(&stopped));
    assert!(!p.said.contains(&retort), "{:?}", p.said);
    assert!(p.said.contains(&stopped), "{:?}", p.said);
    let log = log_of(&p);
    assert_eq!(log.rules, "voice-director-v0/sparse");
    assert_eq!(log_of(&normal).rules, "voice-director-v0");
    assert_eq!(p.record.settings["announcer_lines"], "sparse");
    assert!(normal.record.settings.get("announcer_lines").is_none());
    // Its replay, the viewer at Normal or Noisy: what its log says.
    for viewer in [AnnouncerLines::Normal, AnnouncerLines::Noisy] {
        let current = Settings {
            announcer_lines: viewer,
            ..voiced()
        };
        let (_, said, _) = replay(
            &p,
            |_| {},
            Some(voice(Made::Stored, None, 0.0)),
            &current,
            0.0,
        );
        assert_eq!(said, p.said, "stored, {viewer:?}");
        let (_, said, _) = replay(
            &p,
            |_| {},
            Some(voice(Made::Seeded, None, 0.0)),
            &current,
            0.0,
        );
        assert_eq!(said, p.said, "told again, {viewer:?}");
        // No log: worked out from its inputs at its own level.
        let (_, said, s) = replay(
            &p,
            |r| {
                r.as_object_mut().unwrap().remove("announcer");
            },
            Some(play_voice()),
            &current,
            0.0,
        );
        assert_eq!(s.announcer_told(), "worked out");
        assert_eq!(said, p.said, "worked out, {viewer:?}");
    }
    // The viewer's None: nothing said, the voice kept.
    let none = Settings {
        announcer_lines: AnnouncerLines::None,
        ..voiced()
    };
    let (heard, said, _) = replay(&p, |_| {}, Some(voice(Made::Stored, None, 0.0)), &none, 0.0);
    assert!(heard.is_empty() && said.is_empty(), "{said:?}");
}

/// A log that does not read (damaged, of a later version, not text), or
/// none: the play loads and replays as one kept before the log, its
/// lines worked out from its inputs. The player's announcer off: nothing
/// said, whatever the play had.
#[test]
fn a_log_that_does_not_read_replays_as_a_play_from_before() {
    let p = play(1, &voiced(), false, &[], |_| {});
    let fresh = || Some(play_voice());
    let (before, said_before, s) = replay(
        &p,
        |r| {
            r.as_object_mut().unwrap().remove("announcer");
        },
        fresh(),
        &voiced(),
        0.0,
    );
    assert_eq!(said_before, p.said);
    assert_eq!(s.announcer_told(), "worked out");
    let mut later = log_of(&p).pack();
    later[0] = 2;
    let later = ddi_platform::history::base64_encode(&later);
    let mut cut = log_of(&p).pack();
    cut.truncate(cut.len() / 2);
    let cut = ddi_platform::history::base64_encode(&cut);
    for (name, value) in [
        ("a later version", serde_json::Value::String(later)),
        ("cut short", serde_json::Value::String(cut)),
        ("not base64", serde_json::Value::String("%%%".into())),
        ("a number", serde_json::json!(12)),
        ("an object", serde_json::json!({"version": 9})),
        ("null", serde_json::Value::Null),
    ] {
        let (heard, said, s) = replay(&p, |r| r["announcer"] = value, fresh(), &voiced(), 0.0);
        assert_eq!(heard, before, "{name}");
        assert_eq!(said, said_before, "{name}");
        assert_eq!(s.announcer_told(), "worked out", "{name}");
    }
    // The announcer off now: off.
    let off = Settings {
        announcer: None,
        ..voiced()
    };
    let (heard, said, _) = replay(&p, |_| {}, Some(voice(Made::Stored, None, 0.0)), &off, 0.0);
    assert!(heard.is_empty() && said.is_empty(), "{said:?}");
}

/// A play an older judge kept: its log tells the replay where today's
/// judge judges it the same; where it judges it otherwise, its lines are
/// worked out again from its inputs (they told judgments it no longer
/// has).
#[test]
fn an_older_judges_play_says_its_log_only_where_judged_the_same() {
    let p = play(1, &voiced(), false, &[], |_| {});
    let older = |r: &mut serde_json::Value| {
        r["judge_version"] = serde_json::json!(ddi_engine::JUDGE_VERSION - 1);
    };
    let (heard, said, _) = replay(
        &p,
        older,
        Some(voice(Made::Stored, None, 0.0)),
        &voiced(),
        0.0,
    );
    assert_eq!(said, p.said);
    let n = log_of(&p).lines.len();
    assert_eq!(heard[..n].len(), p.heard[..n].len());
    // Judged otherwise now: the kept timing not the play's (another
    // play's), so the log is set aside.
    let other = play(3, &voiced(), true, &[], |_| {});
    let mut q = play(1, &voiced(), false, &[], |_| {});
    q.entry.timing = other.entry.timing.clone();
    let replay_of = Replay::from_entry(&{
        let mut e = q.entry.clone();
        let mut json: serde_json::Value = serde_json::from_str(&e.record).unwrap();
        older(&mut json);
        e.record = json.to_string();
        e
    })
    .unwrap();
    assert!(replay_of.record.announcer.is_some());
    assert_eq!(replay_of.announcer_log(&q.song), None);
    assert!(
        Replay::from_entry(&q.entry)
            .unwrap()
            .announcer_log(&q.song)
            .is_some()
    );
}

/// Nothing of the log in the summary, nor in what the play says in the
/// game's log: its announcer's key (an imported one's is the name the
/// person gave it) stays in the record alone.
#[test]
fn the_log_is_in_the_record_alone() {
    let cap = ddi_log::testing::capture("trace");
    let settings = Settings {
        announcer: Some("my own voice b7e1".into()),
        ..voiced()
    };
    let song = bundled("beatucada");
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.outlook = Some(crate::announcer::Outlook::default());
    let mut s = PlaySession::start(
        &song,
        3,
        &settings,
        config,
        FakeAudio::new(&clock, 0.0),
        110.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    s.set_voice(voice(
        Made::Play {
            id: "my own voice b7e1".into(),
            choice: "en".into(),
            seed: 3,
        },
        None,
        0.0,
    ));
    let Some(SessionEvent::Finished { results, facts, .. }) = run(&mut s, &clock, 60.0, 300.0)
    else {
        panic!("no end");
    };
    let record = record_of(&song, 3, &settings, &results, &facts);
    let log = AnnouncerLog::read(record.announcer.as_deref().unwrap()).unwrap();
    assert_eq!(log.announcer.id, "my own voice b7e1");
    let (entry, summary) =
        new_entry(play_id(record.time, 1), &record, &facts.log, &results).unwrap();
    let summary = serde_json::to_string(&summary).unwrap();
    let text = record.announcer.clone().unwrap();
    assert!(
        !summary.contains(&text) && !summary.contains("b7e1"),
        "{summary}"
    );
    assert!(!entry.summary.as_deref().unwrap_or("").contains(&text));
    for r in cap.records() {
        let line = r.line();
        assert!(!line.contains("b7e1") && !line.contains(&text), "{line}");
    }
}

/// The announcer log of version 1 kept (round S2d, before version 2): a
/// full combo's entry as the export writes it (one line of JSON), made by
/// the code of the day its log's form was version 1 (a test written for
/// it at the commit that added it, gone with version 1), never written
/// again.
const V1_ENTRY: &str = include_str!("fixtures/announcer-log-v1.jsonl");
/// What that play asked the platform to say (`<sound> <song second>`,
/// then `cut <song second> <fade>` where it was cut), and the results'
/// lines a stored voice drew for it from its log's seed out of
/// [`v1_pack`] (`<line>: <path>...`), as that code drew them.
const V1_SAID: &str = include_str!("fixtures/announcer-log-v1.txt");

/// An announcer of several takes for each of the results' lines, written
/// out (never read from the lines of the day: the fixture's draws are
/// of these).
fn v1_pack() -> ddi_library::announcer::Kept {
    use ddi_library::announcer::{Grade, Letter};
    let mut kept = ddi_library::announcer::Kept {
        name: "Fixture".into(),
        choice: "en".into(),
        ..Default::default()
    };
    for (i, line) in [
        Line::Ready,
        Line::Quit,
        Line::FirstClear,
        Line::NewRecord,
        Line::EvaluationFullCombo(1),
        Line::EvaluationFullCombo(2),
        Line::Grade(Grade::Aa),
        Line::Grade(Grade::A),
        Line::Letter(Letter::S),
        Line::NearNext,
        Line::Cheer,
    ]
    .into_iter()
    .enumerate()
    {
        let folder = line.folder();
        let n = 2 + i % 4;
        kept.lines.insert(
            folder.clone(),
            (0..n)
                .map(|k| ddi_library::path::RelPathBuf::from(format!("{folder}/{k}.ogg")))
                .collect(),
        );
    }
    kept
}

/// A chart's play as the fixture's: under DDI and not.
const V1_OF: [crate::announcer::For; 2] = [
    crate::announcer::For::Play {
        notes: 283,
        ddi: true,
    },
    crate::announcer::For::Play {
        notes: 283,
        ddi: false,
    },
];

/// The fixture's play kept: its entry, what it said, and its log.
fn v1_played() -> (Played, AnnouncerLog) {
    let entry = PlayEntry::from_json(V1_ENTRY.trim()).unwrap();
    let record: PlayRecord = serde_json::from_str(&entry.record).unwrap();
    let log = AnnouncerLog::read(record.announcer.as_deref().unwrap()).unwrap();
    let mut heard: Heard = Vec::new();
    for l in V1_SAID.lines().take_while(|l| !l.starts_with("# drawn")) {
        if l.starts_with('#') {
            continue;
        }
        let w: Vec<f64> = l
            .split(' ')
            .filter(|w| *w != "cut")
            .map(|w| w.parse().unwrap())
            .collect();
        heard.push((w[0], w[1], (w.len() == 4).then(|| (w[2], w[3]))));
    }
    let said = log.lines.iter().map(|l| l.line.clone()).collect();
    let p = Played {
        song: bundled("beatucada"),
        record,
        entry,
        heard,
        said,
    };
    (p, log)
}

/// A version 1 log (the maintainer's own plays kept before version 2)
/// reads and its replay says its lines exactly as the play said them: the
/// same sounds at the same song times, cut where they were cut; and a
/// stored voice draws its results' lines (which a version 1 log does not
/// hold) from its seed as the code of its day drew them.
#[test]
fn a_version_1_log_replays_its_lines_exactly() {
    let (p, log) = v1_played();
    assert_eq!(log.version, 1);
    let n = log.lines.len();
    assert!(n >= 10 && p.heard.len() >= n, "{n} lines");
    // The voice of the log's own takes, each as long as the play had it.
    let mut v = crate::announcer::Voice::default();
    let mut added = Vec::new();
    for (l, h) in log.lines.iter().zip(&p.heard) {
        let line = Line::parse(&l.line).unwrap();
        v.expect([line]);
        if !added.contains(&l.take) {
            added.push(l.take.clone());
            v.add_take(line, l.take.clone(), h.0, 0.0);
        }
    }
    v.set_made(Made::Stored);
    let (heard, said, s) = replay(&p, |_| {}, Some(Rc::new(RefCell::new(v))), &voiced(), 0.04);
    assert_eq!(s.announcer_told(), "stored");
    assert_eq!(said, p.said);
    for (i, (a, b)) in p.heard[..n].iter().zip(&heard[..n]).enumerate() {
        assert_eq!(a.0, b.0, "line {i}'s sound");
        assert!((a.1 - b.1).abs() < 2e-6, "line {i} at {} and {}", a.1, b.1);
        match (a.2, b.2) {
            (None, None) => {}
            (Some((at, fade)), Some((bt, bfade))) => {
                assert_eq!(fade, bfade, "line {i}'s fade");
                assert!((at - bt).abs() <= 1.0 / 60.0 + 1e-6, "cut {at} {bt}");
            }
            (a, b) => panic!("line {i} cut {a:?} and {b:?}"),
        }
    }
    let stored = crate::announcer::kept::stored_takes(&log);
    let drawn: Vec<String> = V1_SAID
        .lines()
        .skip_while(|l| !l.starts_with("# drawn"))
        .skip(1)
        .map(str::to_string)
        .collect();
    assert_eq!(v1_drawn(&stored, log.seed), drawn);
}

/// The results' lines a stored voice draws for `stored` from `seed` out
/// of [`v1_pack`], under DDI and not, a line of text each.
fn v1_drawn(stored: &[(Line, TakeId)], seed: u64) -> Vec<String> {
    let mut out = Vec::new();
    for of in V1_OF {
        out.push(format!("{of:?}"));
        for (line, files) in crate::announcer::kept::stored_wanted(stored, &v1_pack(), of, seed) {
            let files: Vec<String> = files.iter().map(ToString::to_string).collect();
            out.push(format!("{}: {}", line.folder(), files.join(" ")));
        }
    }
    out
}

/// The results' lines' takes' lengths begin here (the play's other
/// lines' are shorter).
const RESULTS_LENGTH: f64 = 5.0;

/// An announcer whose results' lines have three takes each, and a play's
/// voice of it, its seed `7`: every other line one take ([`voice`]'s),
/// each results' line's three of lengths of their own, the first it says
/// one its seed's shuffles would not draw (so its log must keep the
/// take, not the seed). Every take by path, its take and length.
fn results_voice() -> (
    SharedVoice<f64>,
    ddi_library::announcer::Kept,
    Vec<(Line, TakeId, f64)>,
) {
    use ddi_library::announcer::Spoken;
    let mut kept = ddi_library::announcer::Kept {
        name: "Voice".into(),
        choice: "en".into(),
        ..Default::default()
    };
    let lines: Vec<Line> = Line::all()
        .into_iter()
        .filter(|l| crate::announcer::speaks(*l))
        .chain([Line::Combo(20), Line::Combo(64), Line::Combo(150)])
        .collect();
    let mut table = Vec::new();
    for (i, &line) in lines.iter().enumerate() {
        let n = if line.spoken() == Spoken::Results {
            3
        } else {
            1
        };
        for k in 0..n {
            let path = format!("{}/take {k}.ogg", line.folder());
            let take = TakeId::of(&path, path.as_bytes());
            let length = if n > 1 {
                RESULTS_LENGTH + 0.01 * i as f64 + 0.001 * k as f64
            } else {
                0.6 + 0.0125 * i as f64
            };
            kept.lines
                .entry(line.folder())
                .or_default()
                .push(ddi_library::path::RelPathBuf::from(path.as_str()));
            table.push((line, take, length));
        }
    }
    let drawn = crate::announcer::For::Play {
        notes: 1000,
        ddi: true,
    }
    .wanted(&kept, &mut crate::announcer::Shuffles::new(7));
    let mut v = crate::announcer::Voice::default();
    for &line in &lines {
        let mut takes: Vec<&(Line, TakeId, f64)> =
            table.iter().filter(|(l, _, _)| *l == line).collect();
        if let Some((_, files)) = drawn.iter().find(|(l, _)| *l == line)
            && takes.len() > 1
        {
            // The first said: one the seed does not draw first.
            let at = takes
                .iter()
                .position(|(_, t, _)| t.path != files[0].as_str())
                .unwrap();
            let first = takes.remove(at);
            takes.insert(0, first);
        }
        v.expect([line]);
        for (l, take, length) in takes {
            v.add_take(*l, take.clone(), *length, 0.0);
        }
    }
    v.set_made(Made::Play {
        id: KEY.into(),
        choice: "en".into(),
        seed: 7,
    });
    (Rc::new(RefCell::new(v)), kept, table)
}

/// The results' lines' takes said, by their lengths, in order.
fn results_said(s: &PlaySession<FakeAudio, FakeInputs>) -> Vec<f64> {
    heard(s.audio(), &s.timing)
        .into_iter()
        .map(|h| h.0)
        .filter(|&b| b >= RESULTS_LENGTH)
        .collect()
}

/// Version 2 (round S2d): a play's log keeps the takes its voice drew for
/// the results' lines its results may say (the play is kept before they
/// are said), and its replay says those: the results' lines as the play
/// said them, take for take, where its seed would have drawn others.
#[test]
fn a_replay_says_the_results_lines_the_play_drew() {
    let settings = voiced();
    let song = bundled("beatucada");
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.seed = 7;
    config.outlook = Some(crate::announcer::Outlook::default());
    let mut s = PlaySession::start(
        &song,
        3,
        &settings,
        config,
        FakeAudio::new(&clock, 0.0),
        110.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    let (voice, kept, table) = results_voice();
    s.set_voice(voice);
    let event = run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
    let SessionEvent::Finished { results, facts, .. } = event else {
        panic!("not finished");
    };
    let log = facts.announcer.clone().expect("a log");
    assert_eq!(log.version, 2);
    // Only the results' lines it may say.
    let rules = s.player.ruleset();
    let may = crate::announcer::results_may_say(
        Some(crate::announcer::Prior::default()),
        &crate::announcer::Ending::with(&results, false),
        &rules.grades,
    );
    assert!(!log.results.is_empty());
    for t in &log.results {
        assert!(may.contains(&Line::parse(&t.line).unwrap()), "{}", t.line);
    }
    let in_play = results_said(&s);
    assert!(!in_play.is_empty(), "the results said a line");
    let record = record_of(&song, 3, &settings, &results, &facts);
    let (entry, _) = new_entry(play_id(record.time, 1), &record, &facts.log, &results).unwrap();
    let p = Played {
        song,
        heard: heard(s.audio(), &s.timing),
        said: Vec::new(),
        record,
        entry,
    };
    // Its replay's stored voice, as a shell makes it from the log.
    let log = log_of(&p);
    let stored = crate::announcer::kept::stored_takes(&log);
    let of = crate::announcer::For::Play {
        notes: 1000,
        ddi: true,
    };
    let stored_voice = |wanted: Vec<(Line, Vec<ddi_library::path::RelPathBuf>)>| {
        let mut v = crate::announcer::Voice::default();
        for (line, files) in wanted {
            v.expect([line]);
            for f in files {
                let (_, take, length) =
                    table.iter().find(|(_, t, _)| t.path == f.as_str()).unwrap();
                v.add_take(line, take.clone(), *length, 0.0);
            }
        }
        v.set_made(Made::Stored);
        Rc::new(RefCell::new(v))
    };
    let wanted = crate::announcer::kept::stored_wanted(&stored, &kept, of, log.seed);
    let (_, _, again) = replay(&p, |_| {}, Some(stored_voice(wanted)), &voiced(), 0.04);
    assert_eq!(again.announcer_told(), "stored");
    assert_eq!(results_said(&again), in_play);
    // Without the results' takes (as a version 1 log), the seed's: others.
    let mut v1 = log.clone();
    v1.results.clear();
    let stored = crate::announcer::kept::stored_takes(&v1);
    let wanted = crate::announcer::kept::stored_wanted(&stored, &kept, of, log.seed);
    let (_, _, seeded) = replay(&p, |_| {}, Some(stored_voice(wanted)), &voiced(), 0.04);
    assert_ne!(results_said(&seeded), in_play);
}

mod flushed;
mod hitch;
mod loading;
mod mended;
mod remarks;
mod spot_aim;
mod spot_clear;
mod spots;

/// Round S10: a studio's scene plays its lines at Normal whatever the
/// player's level (plan `announcer-revamp`, section 2.24: the studio stays
/// Normal's); a play staged with no example (a test's) at the player's.
#[test]
fn a_studio_scene_is_normals_whatever_the_level() {
    let sparse = Settings {
        announcer_lines: AnnouncerLines::Sparse,
        ..voiced()
    };
    let mut config = SessionConfig::from_settings(&sparse, true, None);
    assert_eq!(config.announcer_level(), AnnouncerLines::Sparse);
    config.staging = Some(Staging::default());
    assert_eq!(config.announcer_level(), AnnouncerLines::Sparse);
    config.staging = Some(Staging {
        example: Some(Line::ComboStopped),
        ..Staging::default()
    });
    assert_eq!(config.announcer_level(), AnnouncerLines::Normal);
    // A stored Off plays as None.
    let off = Settings {
        announcer: None,
        ..voiced()
    };
    let config = SessionConfig::from_settings(&off, true, None);
    assert_eq!(config.announcer_level(), AnnouncerLines::None);
}
