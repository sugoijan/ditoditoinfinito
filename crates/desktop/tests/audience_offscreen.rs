//! A stage watched with a room's audience (`docs/plans/multiplayer-audience.md`),
//! as the desktop window runs it, on this machine's GPU offscreen and a
//! fake clock with no sound device: two members' scripted streams
//! through the fake room, a seat in its audience on a relay of the fake's
//! (its socket 60 ms away), the stage handed over by the seat's client and
//! drawn by the play host as the spectator view (the grid), its music and
//! fields the audience's delay behind the room's song time. Compared
//! structurally (two fields, both moving, the grid, the delay within the
//! audience's ceiling) and kept as a picture with `DDI_OFFSCREEN_PPM=<dir>`.
//!
//! Without a GPU adapter (CI) the stage runs undrawn
//! (`common::rig::Draws`) and the pages are laid out unpainted
//! (`common::gpu::Pictures`): the seats, the watched stage's fields and
//! their delay, and the pages' parts are checked all the same; only the
//! stage's picture kept for the page (the view reads it) and the
//! pictures themselves are not.

mod common;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use ddi_chart::{NoteKind, Song};
use ddi_desktop::play::host::Host;
use ddi_platform::HostTime;
use ddi_room::fake::{FakeServer, FakeSocket, HttpRoom, Latency, SharedFake};
use ddi_room::live::{Moment, MomentKind};
use ddi_room::{Command, ContentStatus, Identity, Intent, ManualClock, RoomPolicy};
use ddi_ui::event::UiEvent;
use ddi_room::fake::FakeAudienceSocket;
use ddi_ui::state::audience::AudienceClient;

use ddi_ui::screens::data::{Difficulty, SongEntry};
use ddi_ui::state::online::api::{ApiRequest, ApiResponse};
use ddi_ui::state::online::{Http, Online, OnlineConfig, Platform, SharedOnline};
use ddi_ui::state::room::{Picked, RoomClient, SharedRoom, prepare_stage};

const SIZE: [u32; 2] = [1280, 720];
/// The room's audience link (the fake's).
const LINK: &str = "Room000001.audienceAUDIENCEaudien01";
/// The wall clock's ms at the fake clock's start.
const WALL: u64 = 1_700_000_000_000;
/// A frame of the test: 50 ms (the room's frames come every 100).
const FRAME_NS: u64 = 50_000_000;

/// A person signed in to the fake room's live HTTP (as the session's
/// live tests answer it).
fn person(server: &SharedFake, who: &'static str) -> SharedOnline {
    common::online::signed_in(common::online::RoomHttp::live(server, who))
}

/// The chart of Beatucada's in single with the most of what a person's
/// field draws: holds (two at least) and mines.
fn chart_with_holds_and_mines(song: &Song) -> usize {
    (0..song.charts.len())
        .filter(|&c| song.charts[c].layout == "dance-single")
        .max_by_key(|&c| {
            let n = &song.charts[c].notes;
            let holds = n.iter().filter(|x| matches!(x.kind, NoteKind::HoldHead { .. })).count();
            let mines = n.iter().filter(|x| x.kind == NoteKind::Mine).count();
            (usize::from(holds >= 2) + usize::from(mines >= 1), mines.min(5), holds.min(5))
        })
        .expect("a single chart")
}


/// The audience join answered from the fake room's audience, for a
/// viewer who is not signed in (desktop with no `online-session` file):
/// `/me` says signed out, the invite's preview is the fake room's, the
/// join is admitted anonymously.
struct AudienceHttp {
    server: SharedFake,
    out: Vec<(u64, ApiResponse)>,
}

impl Http for AudienceHttp {
    fn start(&mut self, id: u64, req: ApiRequest) {
        // As the server answers it (`FakeServer::answer_http`), the seat's
        // socket a little away.
        let latency = Latency {
            down_ms: 60,
            down_jitter_ms: 40,
            up_ms: 60,
            up_jitter_ms: 40,
            seed: 7,
        };
        let room = HttpRoom {
            name: "After Hours",
            grants_anyone: false,
        };
        let asked = (req.method.as_str(), req.path.as_str(), req.body.as_deref());
        let (status, body) = self
            .server
            .borrow_mut()
            .answer_http(None, room, asked, Some(latency))
            .unwrap_or_else(|| panic!("unexpected {req:?}"));
        if req.path.ends_with("/audience") {
            assert_eq!(status, 200, "{body}");
        }
        let answer = ApiResponse {
            status,
            body,
            session: None,
        };
        self.out.push((id, answer));
    }

    fn poll(&mut self) -> Vec<(u64, ApiResponse)> {
        std::mem::take(&mut self.out)
    }
}

/// Every tap of chart `chart` hit, by its time (ms), with its combo.
fn taps(song: &Song, chart: usize) -> Vec<Moment> {
    let c = &song.charts[chart];
    let timing = c.timing(song);
    let mut combo = 0;
    c.notes
        .iter()
        .filter(|n| matches!(n.kind, NoteKind::Tap))
        .map(|n| {
            combo += 1;
            Moment {
                at_ms: (timing.seconds_at(n.tick) * 1_000.0).round() as i32,
                tick: n.tick.0,
                lane: n.lane,
                kind: MomentKind::Tap {
                    tier: 1,
                    offset_ms: 0,
                    w0: true,
                },
                life_ppm: 1_000_000,
                combo,
                score: i64::from(combo) * 10_100,
            }
        })
        .collect()
}

#[test]
fn a_stage_watched_with_the_audience_is_drawn_behind_the_room() {
    common::indexes();
    let mut pictures = common::gpu::Pictures::new();
    let (mut ui, env) = common::ui::theme("start", common::ui::lowercase(), SIZE, true);
    let mut host = Host::new(Rc::default(), None);
    let clock = common::rig::fake_clock(&mut host);
    let draws = common::rig::Draws::here(&mut host, SIZE);
    let wall: Rc<dyn Fn() -> u64> = {
        let c = clock.clone();
        Rc::new(move || WALL + (c.load(Ordering::SeqCst) - 1_000_000_000) / 1_000_000)
    };
    let server_clock = ManualClock::new(wall());
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default().with_live().with_audience(),
        server_clock.clone(),
    )
    .shared();
    server.borrow_mut().set_room_name("Friday night");
    server
        .borrow_mut()
        .join(Identity::new("dev:bob"), "bob", Intent::Play)
        .unwrap();
    let rooms: Vec<SharedRoom> = ["alice", "bob"]
        .into_iter()
        .map(|who| {
            Rc::new(RefCell::new(RoomClient::online(
                person(&server, who),
                "Room000001",
                Box::new(FakeSocket::new(server.clone())),
                ddi_room::ClientId::new(format!("{who}-test")),
                wall(),
            )))
        })
        .collect();
    let online = Online::new(
        Box::new(AudienceHttp {
            server: server.clone(),
            out: Vec::new(),
        }),
        OnlineConfig {
            platform: Platform::Desktop,
            site: "http://localhost:8080/".into(),
        },
    )
    // No session kept (no `online-session` file).
    .with_token(None, Rc::new(|_| {}))
    .shared();
    // `--join <audience link>`: its page, Watch, the seat: no sign-in.
    let ticket = {
        let mut o = online.borrow_mut();
        o.check();
        o.open_invite(LINK);
        o.poll(0);
        assert!(o.me().is_none(), "nobody signed in");
        assert!(o.invite().unwrap().audience_link());
        o.watch_audience();
        o.poll(0);
        assert_eq!(
            *o.sign_in_state(),
            ddi_ui::state::online::SignIn::Idle,
            "watching asks for no sign-in"
        );
        assert!(o.take_redirect().is_none(), "nor a browser opened");
        let seated = o.take_seated().expect("a seat");
        assert_eq!(seated.link, LINK);
        seated.ticket
    };
    let audience = Rc::new(RefCell::new(AudienceClient::new(
        online,
        LINK,
        Box::new(FakeAudienceSocket::new(server.clone())),
        Some(ticket),
        wall(),
    )));
    let step = |ns: u64| {
        clock.fetch_add(ns, Ordering::SeqCst);
        server_clock.set(wall());
        for r in &rooms {
            r.borrow_mut().tick(wall());
        }
        server.borrow_mut().pump();
    };
    let run = |seconds: f64| {
        for _ in 0..(seconds * 20.0) as usize {
            step(FRAME_NS);
            audience.borrow_mut().tick(wall());
        }
    };
    for _ in 0..10 {
        run(0.5);
        if rooms.iter().all(|r| r.borrow().room_now().is_some()) {
            break;
        }
    }
    let song = ddi_desktop::play::load::read_chart("beatucada").unwrap();
    let chart = chart_with_holds_and_mines(&song);
    let mut rules = rooms[0].borrow().rules().clone();
    rules.set_attacks(false);
    rules.stages = 1;
    rooms[0].borrow_mut().save_rules(rules).unwrap();
    run(1.0);
    let entry = common::practice::song_entry("beatucada", "Beatucada", chart, Difficulty::Hard);
    rooms[0].borrow_mut().pick(&entry, &entry.charts[0]).unwrap();
    run(1.0);
    let uploads = rooms[0].borrow_mut().take_upload_jobs();
    for j in uploads {
        server
            .borrow_mut()
            .authority(Command::SetContentStatus {
                stage: j.stage,
                status: ContentStatus::Available,
                share: Some("abc12345".into()),
            })
            .unwrap();
        rooms[0].borrow_mut().upload_finished(j.stage, Ok("abc12345".into()));
    }
    // Everyone prepares the song as a shell does (the audience from the
    // room's share as its view names it); the members ready.
    let picked = |id: &str| Picked {
        song: SongEntry {
            id: id.into(),
            ..entry.clone()
        },
        chart: entry.charts[0].clone(),
    };
    let mut readied = false;
    for _ in 0..40 {
        run(0.5);
        for room in &rooms {
            let jobs = room.borrow_mut().take_load_jobs();
            for job in jobs {
                let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
                if job.share.is_some() {
                    room.borrow_mut()
                        .finish_shared_load_live(&job, Ok((picked(&job.song), prepared.live)));
                } else {
                    room.borrow_mut().finish_load_live(&job, Ok(prepared.live));
                }
            }
            let _ = room.borrow_mut().take_stage_order();
        }
        let jobs = audience.borrow_mut().take_load_jobs();
        for job in jobs {
            let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
            // (The share's song is the bundled one here: the window reads
            // it by its library id rather than from a share's cache.)
            assert!(job.song.starts_with("shared:abc12345"));
            audience
                .borrow_mut()
                .finish_load(&job, Ok((picked("beatucada"), prepared.live)));
        }
        if !readied && rooms.iter().all(|r| r.borrow_mut().set_ready(true).is_ok()) {
            readied = true;
        }
        let stage = audience.borrow().current_stage();
        if stage.is_some_and(|s| rooms[0].borrow().stage_started(s)) {
            break;
        }
    }
    let stage = audience.borrow().current_stage().expect("the stage");
    assert!(rooms[0].borrow().stage_started(stage), "the room started it");
    let zero = rooms[0].borrow().song_zero_at(stage).unwrap();
    let scripted = taps(&song, chart);
    let mut sent = [0usize; 2];
    // The members' devices: their taps judged by now, streamed.
    let stream = |sent: &mut [usize; 2]| {
        for (i, room) in rooms.iter().enumerate() {
            let now = room
                .borrow()
                .room_now()
                .map_or(0, |n| n.0 as i64 - zero.0 as i64);
            let mut r = room.borrow_mut();
            if let Some(out) = r.live_stream(stage) {
                while let Some(m) = scripted.get(sent[i]).filter(|m| i64::from(m.at_ms) <= now) {
                    out.moment(*m);
                    sent[i] += 1;
                }
                out.judged_to(now.max(0) * 1_000);
            }
        }
    };
    let mut order = None;
    for _ in 0..200 {
        step(FRAME_NS);
        stream(&mut sent);
        audience.borrow_mut().tick(wall());
        order = audience.borrow_mut().take_stage_order();
        if order.is_some() {
            break;
        }
    }
    let order = order.expect("the audience's order");
    // A seat that arrives during the stage: not handed it by itself; its
    // page offers Watch, focused first, and Enter takes it into the stage
    // as it stands (the shell told of the press first). The seat that was
    // handed it is offered it again (back from it, as after Back).
    {
        use ddi_ui::screens::audience::{AudienceCall, AudienceScreen};
        let online = Online::new(
            Box::new(AudienceHttp {
                server: server.clone(),
                out: Vec::new(),
            }),
            OnlineConfig {
                platform: Platform::Desktop,
                site: "http://localhost:8080/".into(),
            },
        )
        .shared();
        online.borrow_mut().check();
        online.borrow_mut().poll(0);
        let late = Rc::new(RefCell::new(AudienceClient::new(
            online,
            "Room000001.audienceAUDIENCEaudien01",
            Box::new(FakeAudienceSocket::new(server.clone())),
            None,
            wall(),
        )));
        let calls: Rc<RefCell<Vec<&'static str>>> = Rc::default();
        let c = calls.clone();
        let jobs: Rc<RefCell<Vec<ddi_ui::state::room::LoadJob>>> = Rc::default();
        let j = jobs.clone();
        let (mut page_ui, page_env) =
            common::ui::theme("start", common::ui::lowercase(), SIZE, true);
        page_ui.push_over(AudienceScreen::new(
            page_env.clone(),
            late.clone(),
            Rc::new(move |call, _| {
                c.borrow_mut().push(match call {
                    AudienceCall::WatchPressed => "pressed",
                    AudienceCall::Watch(_) => "watch",
                    AudienceCall::Prepare(job) => {
                        j.borrow_mut().push(job);
                        "prepare"
                    }
                    _ => "other",
                })
            }),
        ));
        for _ in 0..200 {
            step(FRAME_NS);
            stream(&mut sent);
            audience.borrow_mut().tick(wall());
            let mut todo = late.borrow_mut().take_load_jobs();
            todo.extend(jobs.borrow_mut().drain(..));
            for job in todo {
                let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
                late.borrow_mut()
                    .finish_load(&job, Ok((picked("beatucada"), prepared.live)));
            }
            page_ui.set_clock(wall() as f64 / 1_000.0);
            page_ui.update(0.05);
            if late.borrow().watchable().is_some() {
                break;
            }
        }
        assert_eq!(late.borrow().watchable(), Some(stage), "the late seat may watch");
        for _ in 0..4 {
            page_ui.update(0.05);
        }
        assert!(!calls.borrow().contains(&"watch"), "never handed over by itself");
        // The audience's page (`audience-page-v1`): its card over the
        // start menu's rain (no stage watched yet on this seat), Watch
        // offered.
        assert!(page_ui.actor("MenuBackground").is_some(), "the rain");
        assert!(page_ui.actor("Audience.Backdrop").is_none());
        pictures.shot(&mut page_ui, SIZE, "audience-page-during-a-stage.ppm");
        assert!(
            page_ui.actor("Item.watch").is_some() || page_env.state.borrow().page_items.iter().any(|i| i.contains("watch")),
            "Watch on the page: {:?}",
            page_env.state.borrow().page_items
        );
        page_ui.handle(UiEvent::Key(ddi_ui::event::KeyEvent::down("Enter", "Enter")));
        page_ui.handle(UiEvent::Key(ddi_ui::event::KeyEvent::up("Enter", "Enter")));
        page_ui.update(0.05);
        let seen = calls.borrow().iter().filter(|c| **c != "prepare").copied().collect::<Vec<_>>();
        assert_eq!(seen, vec!["pressed", "watch"], "Watch focused first and pressed");
        // The first seat, handed it before: offered it again.
        assert_eq!(audience.borrow().watchable(), Some(stage));
        assert!(audience.borrow_mut().take_stage_order().is_none(), "not twice by itself");
        assert_eq!(audience.borrow_mut().watch_now().map(|o| o.stage), Some(stage));
    }
    // Handed to the play host as the audience's page hands it.
    let mut seat = ddi_desktop::room::StageRoom::audience(audience.clone());
    seat.wall_ms = wall.clone();
    *host.requested.borrow_mut() = Some(ddi_desktop::play::Request::stage(order, seat));
    // The song's read held (`common::rig::SlowSong`, as a loaded machine
    // makes it slow) while frames pass on the room's clock: the prompt
    // counts down from the first frame (Start never waits for what loads
    // behind it), runs out and presses Start by itself, then waits on
    // its loading screen; nothing started meanwhile, nothing pressed.
    let slow = common::rig::SlowSong::hold();
    let mut frames = 0;
    let prompt_view = |env: &ddi_ui::screens::Env| {
        let st = env.state.borrow();
        (st.screen.clone(), st.prompt.as_ref().map(|p| p.countdown_state.clone()))
    };
    let mut first_seen = false;
    loop {
        step(FRAME_NS);
        stream(&mut sent);
        audience.borrow_mut().tick(wall());
        ui.set_clock(wall() as f64 / 1_000.0);
        ui.update(0.05);
        draws.poll(&mut host, &mut ui, &env);
        assert!(!host.prompt_ready() && !host.playing(), "nothing started while the song is held");
        // The first frame the prompt shows says Watching, the song still
        // held: its watching line, without this play's options or diagram.
        if !first_seen && let Some(p) = env.state.borrow().prompt.clone() {
            first_seen = true;
            assert!(p.watched, "Watching from the first frame: {p:?}");
            assert!(p.options.is_empty() && p.bindings.is_empty(), "{p:?}");
            let line = (0..8)
                .filter_map(|i| match ui.actor(&format!("Mods{i}")).map(|a| &a.kind) {
                    Some(ddi_actor::Kind::Text(t)) => Some(t.text().to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(" ");
            assert!(line.contains("watching"), "the watching line: {line:?}");
            assert!(ui.actor("BindingKey0").is_none(), "no diagram");
            assert_eq!(env.state.borrow().chart, None, "its chart not read yet");
        }
        frames += 1;
        if prompt_view(&env).1.as_deref() == Some("done") {
            break;
        }
        assert!(frames < 400, "the prompt never counted down: {:?}", prompt_view(&env));
    }
    // A few frames more on its loading screen, still nothing.
    for _ in 0..10 {
        step(FRAME_NS);
        stream(&mut sent);
        audience.borrow_mut().tick(wall());
        ui.set_clock(wall() as f64 / 1_000.0);
        ui.update(0.05);
        draws.poll(&mut host, &mut ui, &env);
        assert!(!host.playing(), "nothing started while the song is held");
    }
    assert!(first_seen, "its prompt was seen while the song was held");
    assert_eq!(prompt_view(&env).0, "prompt", "its prompt shows");
    assert!(
        env.state.borrow().prompt.as_ref().is_some_and(|p| p.loading),
        "its loading screen after Start"
    );
    // Let go: the stage starts by itself the moment the song is in (its
    // Start pressed by the countdown above; no key here), the clocks
    // still while the read runs in real time.
    drop(slow);
    let started = std::time::Instant::now();
    while !host.playing() {
        draws.poll(&mut host, &mut ui, &env);
        ui.update(0.0);
        std::thread::sleep(std::time::Duration::from_millis(10));
        assert!(
            started.elapsed() < common::rig::HUNG,
            "the watched stage never started by itself: {:?} {:?}",
            host.prompt_waiting(),
            ui.layers()
        );
    }
    let mut behind = Vec::new();
    let mut combos = [0u32; 2];
    let mut delays = Vec::new();
    let mut grid = false;
    let mut shot = false;
    let delay = audience.borrow().music_delay_ms(stage) as f64 / 1_000.0;
    for _ in 0..(20 * 30) {
        step(FRAME_NS);
        stream(&mut sent);
        let now = clock.load(Ordering::SeqCst);
        ui.set_clock(wall() as f64 / 1_000.0);
        draws.frame(&mut host, &mut ui, &env, now);
        let Some(play) = host.running() else {
            break;
        };
        let s = &play.session;
        let b = s.battle().expect("a stage");
        assert!(b.is_live() && !b.competes(), "watched, live");
        assert_eq!(b.views().len(), 2, "both members' fields");
        for (c, v) in combos.iter_mut().zip(b.views()) {
            *c = (*c).max(v.combo);
        }
        let t = s.player.judge_time(HostTime(now as f64 / 1e9));
        let song_t = (wall() as f64 - zero.0 as f64) / 1_000.0;
        if song_t > 3.0 {
            behind.push(song_t - t);
            delays.push(b.live_state().unwrap().delay_ms);
        }
        grid |= s.watch(now as f64 / 1e9).is_some_and(|w| w.focus.is_none());
        if !shot && song_t > 20.0 && draws.drawn() {
            shot = true;
            std::thread::sleep(std::time::Duration::from_millis(30));
            draws.shot("audience-grid.ppm");
        }
    }
    assert!(grid, "the grid: nobody followed");
    assert!(combos.iter().all(|c| *c > 10), "both fields moved: {combos:?}");
    let (lo, hi) = behind
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
    eprintln!("audience: {lo:.3}..{hi:.3} s behind (music delay {delay}), fields {:.0} ms more at most", delays.iter().cloned().fold(0.0, f64::max));
    assert!(lo >= delay - 0.06 && hi <= delay + 0.35, "{lo}..{hi} for {delay}");
    let ceiling = ddi_room::audience::AUDIENCE_V0.presentation_delay_ms as f64;
    assert!(delays.iter().all(|d| d + hi * 1_000.0 <= ceiling), "{delays:?}");
    assert_eq!(audience.borrow().sockets(), 1);
    // After the stage: its picture is the page's backdrop
    // (`audience-page-v1`), the card over it.
    // (The view tells the seat the song's picture: a drawn play's.)
    if draws.drawn() {
        assert!(audience.borrow().backdrop().is_some(), "the stage's picture kept for the page");
    } else {
        audience
            .borrow_mut()
            .set_backdrop(Some((bundled("Background.png"), 16.0 / 9.0)));
    }
    {
        use ddi_ui::screens::audience::AudienceScreen;
        let (mut page_ui, page_env) =
            common::ui::theme("start", common::ui::lowercase(), SIZE, true);
        page_ui.push_over(AudienceScreen::new(page_env, audience.clone(), Rc::new(|_, _| {})));
        for _ in 0..10 {
            page_ui.update(0.05);
        }
        assert!(page_ui.actor("Audience.Backdrop").is_some(), "the last stage's picture");
        // (The pictures' files are read on a thread: real time for them.)
        for _ in 0..10 {
            if pictures.drawn() {
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            let _ = pictures.draw(&mut page_ui, SIZE);
            page_ui.update(0.05);
        }
        pictures.shot(&mut page_ui, SIZE, "audience-page-after-a-stage.ppm");
    }
}


/// A bundled song's file as desktop's texture source.
fn bundled(file: &str) -> String {
    format!("{}/../../assets/songs/beatucada/{file}", env!("CARGO_MANIFEST_DIR"))
}

/// Round D3: the audience's page between the stages of a match of two,
/// in the window's own look, on this machine's GPU offscreen: before a
/// first stage (the rain, the players), the song picked (its banner
/// beside its title once the seat read the room's share), during a stage
/// (Watch), after a stage (its Standings, the members' table, over the
/// stage's picture), for a seat that joins then (the last played stage's
/// picture read from its share), and after the match (its result on
/// top). Each kept as a picture in English and Japanese with
/// `DDI_OFFSCREEN_PPM=<dir>` (a phone's layouts are the web's: the
/// window keeps its design's shape).
///
/// Without a GPU adapter (CI) the pages are laid out unpainted and their
/// parts checked all the same.
#[test]
fn the_audience_s_page_between_stages_has_the_standings_the_banner_and_the_last_picture() {
    use ddi_ui::screens::audience::{AudienceCall, AudienceScreen};
    use ddi_ui::state::audience::SharedAudience;
    use ddi_ui::state::room::LoadJob;
    common::indexes();
    let mut pictures = common::gpu::Pictures::new();
    let wall = std::cell::Cell::new(WALL);
    let server_clock = ManualClock::new(WALL);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default().with_live().with_audience(),
        server_clock.clone(),
    )
    .shared();
    server.borrow_mut().set_room_name("Friday night");
    server
        .borrow_mut()
        .join(Identity::new("dev:bob"), "bob", Intent::Play)
        .unwrap();
    let rooms: Vec<SharedRoom> = ["alice", "bob"]
        .into_iter()
        .map(|who| {
            Rc::new(RefCell::new(RoomClient::online(
                person(&server, who),
                "Room000001",
                Box::new(FakeSocket::new(server.clone())),
                ddi_room::ClientId::new(format!("{who}-test")),
                WALL,
            )))
        })
        .collect();
    let song = ddi_desktop::play::load::read_chart("beatucada").unwrap();
    let chart = chart_with_holds_and_mines(&song);
    let mut entry = common::practice::song_entry("beatucada", "Beatucada", chart, Difficulty::Hard);
    entry.artist = "Vários".into();
    let seats: RefCell<Vec<SharedAudience>> = RefCell::default();
    let asked: Rc<RefCell<Vec<(SharedAudience, LoadJob)>>> = Rc::default();
    // A seat by the audience link, nobody signed in.
    let arrive = || -> SharedAudience {
        let online = Online::new(
            Box::new(AudienceHttp {
                server: server.clone(),
                out: Vec::new(),
            }),
            OnlineConfig {
                platform: Platform::Desktop,
                site: "http://localhost:8080/".into(),
            },
        )
        .shared();
        online.borrow_mut().check();
        online.borrow_mut().poll(0);
        let seat = Rc::new(RefCell::new(AudienceClient::new(
            online,
            LINK,
            Box::new(FakeAudienceSocket::new(server.clone())),
            None,
            wall.get(),
        )));
        seats.borrow_mut().push(seat.clone());
        seat
    };
    // Time passes: the room, its members (who prepare what they are asked
    // and take their prompts, as their screens would) and the seats
    // (whose songs are read as a shell reads a share's: the bundled song
    // here, with its banner and its background).
    let run = |ms: u64| {
        for _ in 0..ms / 50 {
            wall.set(wall.get() + 50);
            server_clock.set(wall.get());
            for room in &rooms {
                room.borrow_mut().tick(wall.get());
                let jobs = room.borrow_mut().take_load_jobs();
                for job in jobs {
                    let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
                    if job.share.is_some() {
                        let picked = Picked {
                            song: SongEntry { id: job.song.clone(), ..entry.clone() },
                            chart: entry.charts[0].clone(),
                        };
                        room.borrow_mut()
                            .finish_shared_load_live(&job, Ok((picked, prepared.live)));
                    } else {
                        room.borrow_mut().finish_load_live(&job, Ok(prepared.live));
                    }
                }
                let _ = room.borrow_mut().take_stage_order();
            }
            server.borrow_mut().pump();
            for seat in seats.borrow().iter() {
                seat.borrow_mut().tick(wall.get());
                let jobs = seat.borrow_mut().take_load_jobs();
                asked.borrow_mut().extend(jobs.into_iter().map(|j| (seat.clone(), j)));
            }
            for (seat, job) in asked.borrow_mut().drain(..) {
                let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
                let picked = Picked {
                    song: SongEntry {
                        id: "beatucada".into(),
                        banner: Some(bundled("Banner.png")),
                        ..entry.clone()
                    },
                    chart: entry.charts[0].clone(),
                };
                seat.borrow_mut().finish_load_with(
                    &job,
                    Ok((picked, prepared.live)),
                    Some(bundled("Background.png")),
                );
            }
        }
    };
    // The page over `seat` in each language: `there` drawn, `gone` not
    // (the start menu lies under the page here, with its own rain: the
    // rain's going is the UI's own tests'); its pictures kept as
    // `audience-page-<state>-<lang>.png`.
    let mut shoot = |state: &str, seat: &SharedAudience, there: &[&str], gone: &[&str]| {
        for lang in ["en", "ja"] {
            assert!(ddi_l10n::force(lang));
            {
                let size = SIZE;
                let (mut ui, env) = common::ui::theme("start", common::ui::lowercase(), size, true);
                let sink = asked.clone();
                let of = seat.clone();
                ui.push_over(AudienceScreen::new(
                    env,
                    seat.clone(),
                    Rc::new(move |call, _| {
                        if let AudienceCall::Prepare(job) = call {
                            sink.borrow_mut().push((of.clone(), job));
                        }
                    }),
                ));
                for _ in 0..8 {
                    ui.update(0.05);
                }
                // (The pictures' files are read on a thread: real time
                // for them.)
                for _ in 0..10 {
                    if pictures.drawn() {
                        std::thread::sleep(std::time::Duration::from_millis(30));
                    }
                    let _ = pictures.draw(&mut ui, size);
                    ui.update(0.05);
                }
                for name in there {
                    assert!(ui.actor(name).is_some(), "{state} {lang}: no {name}");
                }
                for name in gone {
                    assert!(ui.actor(name).is_none(), "{state} {lang}: {name}");
                }
                pictures.shot(&mut ui, size, &format!("audience-page-{state}-{lang}.png"));
            }
        }
        ddi_l10n::unforce();
    };
    // A stage played to its settlement: picked, shared, everyone ready,
    // started, each member's run reported with how they performed, the
    // song ended. `between` is called once the song is picked and read,
    // and once the stage plays.
    let details = |out: bool| ddi_room::RunDetail {
        score: Some(if out { 2_104_330 } else { 5_912_480 }),
        percent: Some(if out { 4_120 } else { 9_853 }),
        grade: if out { "C" } else { "S" }.into(),
        life_ppm: if out { 0 } else { 870_000 },
        out_at_ms: out.then_some(71_300),
        max_combo: if out { 45 } else { 318 },
        tiers: if out { vec![60, 50, 40, 20, 10, 5, 30] } else { vec![200, 90, 20, 6, 2, 1, 1] },
        attacks: Some(if out { 1 } else { 3 }),
        received: Some(if out { 3 } else { 1 }),
        shocks: Some(if out { 9 } else { 2 }),
        chart: out.then(|| "Medium".to_string()),
        ..Default::default()
    };
    let play = |share: &str, between: &mut dyn FnMut(&str)| -> ddi_room::StageId {
        use ddi_room::{Finish, Finisher, Phase, Run};
        rooms[0].borrow_mut().pick(&entry, &entry.charts[0]).unwrap();
        run(500);
        let Phase::Preparing { stage, .. } = rooms[0].borrow().state().phase.clone() else {
            panic!("the pick opens the stage: {:?}", rooms[0].borrow().state().phase);
        };
        let uploads = rooms[0].borrow_mut().take_upload_jobs();
        for j in uploads {
            server
                .borrow_mut()
                .authority(Command::SetContentStatus {
                    stage: j.stage,
                    status: ContentStatus::Available,
                    share: Some(share.into()),
                })
                .unwrap();
            rooms[0].borrow_mut().upload_finished(j.stage, Ok(share.into()));
        }
        run(2_500);
        between("picked");
        let mut readied = false;
        for _ in 0..120 {
            if !readied && rooms.iter().all(|r| r.borrow_mut().set_ready(true).is_ok()) {
                readied = true;
            }
            if rooms[0].borrow().stage_started(stage)
                && rooms[0].borrow().song_zero_at(stage).is_some()
            {
                break;
            }
            run(500);
        }
        assert!(rooms[0].borrow().stage_started(stage), "the room started it");
        run(2_500);
        between("playing");
        let (a, b) = (rooms[0].borrow().me(), rooms[1].borrow().me());
        let run_a = Run::Live { life: 0.87, score: 5_912_480, steps: 0 };
        rooms[0].borrow_mut().report_run(stage, run_a, Some(details(false))).unwrap();
        rooms[1]
            .borrow_mut()
            .report_run(stage, Run::Out { at: 71.3 }, Some(details(true)))
            .unwrap();
        run(500);
        if !rooms[0].borrow().stage_confirmed(stage) {
            let ranking = vec![
                vec![Finisher { participant: a, finish: Finish::Survived }],
                vec![Finisher { participant: b, finish: Finish::Eliminated }],
            ];
            server
                .borrow_mut()
                .authority(Command::EndSong { stage, ranking: Some(ranking) })
                .unwrap();
        }
        run(2_500);
        assert!(rooms[0].borrow().stage_confirmed(stage));
        stage
    };
    let carol = arrive();
    run(3_000);
    let mut rules = rooms[0].borrow().rules().clone();
    rules.stages = 2;
    rooms[0].borrow_mut().save_rules(rules).unwrap();
    run(2_000);
    shoot(
        "1-before-a-stage",
        &carol,
        &["Card", "Audience.Player0.Name"],
        &["Tab.Standings", "Audience.BannerPlate", "Audience.Backdrop"],
    );
    let first = play("share001", &mut |at| match at {
        "picked" => shoot(
            "2-song-picked",
            &carol,
            &["Audience.Banner", "Audience.Song"],
            &["Tab.Standings"],
        ),
        _ => shoot("3-during-a-stage", &carol, &["Item.watch", "Audience.Banner"], &["Tab.Standings"]),
    });
    // After the stage: its Standings over its picture (the song as this
    // seat read it, no stage watched).
    assert_eq!(carol.borrow().settled_stage(), Some(first));
    shoot(
        "4-after-a-stage",
        &carol,
        &["Tab.Standings", "Tab.Players", "Stand0", "Stand1", "Audience.Backdrop"],
        &["Final.Winners", "Audience.Player0.Name"],
    );
    // A seat that joins now: the last played stage's picture, read from
    // the share the view names for it.
    let dan = arrive();
    run(3_000);
    assert_eq!(dan.borrow().backdrop().map(|b| b.0.clone()), Some(bundled("Background.png")));
    shoot("5-a-late-joiner", &dan, &["Audience.Backdrop", "Stand0"], &[]);
    // The match's last stage: its result on top.
    let second = play("share002", &mut |_| {});
    run(2_000);
    assert_eq!(rooms[0].borrow().state().phase, ddi_room::Phase::MatchResults);
    assert_eq!(carol.borrow().settled_stage(), Some(second));
    shoot(
        "6-after-the-match",
        &carol,
        &["Final.Winners", "Stand0", "Audience.Backdrop"],
        &["Audience.BannerPlate"],
    );
}
