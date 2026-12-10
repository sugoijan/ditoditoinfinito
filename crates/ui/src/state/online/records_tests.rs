//! Round LG3: an online room as records (`state::room::records`), over the
//! fake room: a stage's walk from the join to its confirmation in order,
//! and a room whose every name is the marked word, which no record holds.

use super::tests::room::{client, person, shared_pick, song, tick};
use ddi_log::Record;
use ddi_log::testing::capture;
use ddi_room::fake::{FakeServer, SharedFake};
use ddi_room::{Command, ContentStatus, Identity, Intent, ManualClock, RoomPolicy, Run};

/// A room hosted by `owner` with `others` in it.
fn room(clock: &ManualClock, owner: &'static str, others: &[&str]) -> SharedFake {
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new(format!("dev:{owner}")),
        owner,
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    for who in others {
        server
            .borrow_mut()
            .join(Identity::new(format!("dev:{who}")), who, Intent::Play)
            .unwrap();
    }
    server
}

/// The room's records' messages, in order.
fn messages(records: &[Record]) -> Vec<&str> {
    records
        .iter()
        .filter(|r| r.target == "ddi::room")
        .map(|r| r.message.as_str())
        .collect()
}

/// Whether `want` is in `got` in its order (others between).
fn in_order(got: &[&str], want: &[&str]) -> bool {
    let mut at = 0;
    for w in want {
        match got[at..].iter().position(|g| g == w) {
            Some(i) => at += i + 1,
            None => return false,
        }
    }
    true
}

/// A stage played from the host's and a guest's devices: the host's song
/// added and uploaded, picked, loaded from the library and from the
/// room's share, both ready, the start, both runs and the confirmation;
/// a guest's pick refused on the way. What each device says, as records.
fn walk(host: &'static str, guest: &'static str, word: &str) -> Vec<Record> {
    let cap = capture("info");
    let clock = ManualClock::new(1_000);
    let server = room(&clock, host, &[guest]);
    let mut a = client(&server, person(&server, host), host, 1_000);
    let mut b = client(&server, person(&server, guest), guest, 1_000);
    tick(&clock, &mut [&mut a, &mut b], 400);
    let mut s = song();
    s.id = format!("u-{word}");
    s.title = word.into();
    s.pack = Some(word.into());
    a.set_library(std::slice::from_ref(&s));
    a.add_song(&s).unwrap();
    tick(&clock, &mut [&mut a, &mut b], 800);
    let share = format!("{word}0");
    let entry = b.room_songs()[0].clone();
    assert_eq!(a.take_upload_jobs().len(), 1);
    server
        .borrow_mut()
        .authority(Command::SetSongContent {
            song: entry.id,
            status: ContentStatus::Available,
            share: Some(share.clone()),
            charts: None,
        })
        .unwrap();
    a.song_upload_finished(entry.id, Ok(share));
    tick(&clock, &mut [&mut a, &mut b], 400);
    let entry = b.room_songs()[0].clone();
    let chart = entry.charts[0].chart.clone();
    // Refused by the room: the guest does not choose.
    assert!(b.pick_listed(entry.id, &chart).is_err());
    tick(&clock, &mut [&mut a, &mut b], 400);
    a.pick_listed(entry.id, &chart).unwrap();
    tick(&clock, &mut [&mut a, &mut b], 400);
    let stage = a.stages()[0].id;
    let ja = a.take_load_jobs();
    let jb = b.take_load_jobs();
    a.finish_load(&ja[0], Ok(()));
    b.finish_shared_load(&jb[0], Ok(shared_pick(&s)));
    tick(&clock, &mut [&mut a, &mut b], 400);
    a.set_ready(true).unwrap();
    b.set_ready(true).unwrap();
    tick(&clock, &mut [&mut a, &mut b], 400);
    tick(&clock, &mut [&mut a, &mut b], 4_000);
    assert!(a.stage_started(stage) && b.stage_started(stage));
    b.report_run(stage, Run::Out { at: 12.5 }, None).unwrap();
    a.report_run(
        stage,
        Run::Live {
            life: 0.4,
            score: 0,
            steps: 0,
        },
        None,
    )
    .unwrap();
    tick(&clock, &mut [&mut a, &mut b], 400);
    assert!(a.stage_table(stage).unwrap().confirmed);
    cap.take()
}

#[test]
fn a_stage_from_the_join_to_its_confirmation_in_order() {
    let records = walk("alice", "bob", "Sunrise");
    let got = messages(&records);
    assert!(
        in_order(
            &got,
            &[
                "a ticket asked",
                "a ticket had",
                "the room's link",
                "an upload started",
                "an upload done",
                "a command was refused",
                "the match started",
                "a stage's song chosen",
                "the stage loaded",
                "ready",
                "the start committed",
                "the run reported",
                "the stage confirmed",
            ]
        ),
        "{got:#?}"
    );
    let field = |message: &str, name: &str| {
        records
            .iter()
            .find(|r| r.message == message)
            .and_then(|r| r.field(name))
            .map(|v| v.to_string())
    };
    assert_eq!(field("the room's link", "state").as_deref(), Some("connected"));
    assert_eq!(field("the room's link", "from").as_deref(), Some("joining"));
    assert_eq!(field("a command was refused", "why").as_deref(), Some("unauthorized"));
    assert_eq!(field("the match started", "players").as_deref(), Some("2"));
    assert_eq!(field("the stage loaded", "stage").as_deref(), Some("1"));
    assert_eq!(field("the start committed", "playing").as_deref(), Some("true"));
    // The fake room does not play live: its clock not known here, no lead.
    assert_eq!(field("the start committed", "lead_ms"), None);
    assert_eq!(field("the stage confirmed", "starters").as_deref(), Some("2"));
    // Each device says its own run: the guest's out, the host's live.
    let runs: Vec<_> = records
        .iter()
        .filter(|r| r.message == "the run reported")
        .filter_map(|r| r.field("run").map(|v| v.to_string()))
        .collect();
    assert_eq!(runs, ["out", "live"]);
    // None at a frame's or a batch's rate: a few dozen for the walk.
    assert!(got.len() < 60, "{}", got.len());
}

/// Everyone, the song's title, pack and id, the share and the grants all
/// the marked word: no record holds it, nor the room's id or name.
#[test]
fn a_room_of_someones_names_nobody_in_its_records() {
    let records = walk("someone", "someone-else", "someone");
    assert!(!records.is_empty());
    for r in &records {
        // Its message and fields (its line names the test's thread).
        let mut line = r.message.to_lowercase();
        for (k, v) in &r.fields {
            line.push_str(&format!(" {k}={v}").to_lowercase());
        }
        for bad in ["someone", "room000001", "after hours", "dev:", "grant-"] {
            assert!(!line.contains(bad), "{bad} in {line}");
        }
    }
}
