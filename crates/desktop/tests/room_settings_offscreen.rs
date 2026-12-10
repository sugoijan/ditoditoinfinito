//! A room's rules and settings in Settings (round ST3, `docs/plans/
//! ui-levels.md`, section 23) as the desktop window draws them, offscreen
//! on this machine's GPU in the game's theme, over CPU practice and the
//! room model's fake room (`ddi_room::fake`: the server's room in process;
//! no network, no sign-in): This room as the owner with two changes
//! waiting and the bar, as a member (every card read, none opened), as a
//! co-host, in CPU practice, during a match (From stage 2); Battle → When
//! you host; the room's song select with its Room settings button; the
//! question on leaving with changes; Keep as my defaults. Each at
//! 1280×720 in English and Japanese, This room at 1688×780 and 780×1688
//! in English. What each shows is checked without a GPU too (CI: the
//! pictures alone are skipped). `DDI_OFFSCREEN_PPM=<dir>` keeps the
//! pictures (`<what>-<lang>-<w>x<h>.png`); `DDI_ST3_CLIP=<dir>` keeps two
//! clips' frames (`<clip>/<n>.png`, 30 a second).

mod common;

use std::path::PathBuf;
use std::rc::Rc;

use common::online::{ROOM, Scene, Songs, library, person};
use ddi_room::fake::FakeServer;
use ddi_room::{Command, HostLeaves, Identity, Intent, ManualClock, MatchDifficulty, ParticipantId, RoomPolicy};
use ddi_ui::event::{KeyEvent, UiEvent};
use ddi_ui::screens::Env;
use ddi_ui::screens::options_room::{APPLY, CPUS, KEEP, SECTION};
use ddi_ui::state::settings::Settings;
use ddi_ui::Ui;

/// The pictures' sizes: the screen's, and a phone's (at a ratio of 2).
const WIDE: [u32; 2] = [1280, 720];

fn key(ui: &mut Ui, code: &str, k: &str) {
    ui.handle(UiEvent::Key(KeyEvent::down(code, k)));
    ui.handle(UiEvent::Key(KeyEvent::up(code, k)));
    ui.update(1.0 / 60.0);
}

/// Along the cards (Right, then Left) to row `id`'s card.
fn card(ui: &mut Ui, env: &Env, id: &str) {
    if ui.focused() != Some("RowsClip") {
        key(ui, "ArrowDown", "ArrowDown");
    }
    for k in ["ArrowRight", "ArrowLeft"] {
        for _ in 0..80 {
            if env.state.borrow().option_id == id {
                return;
            }
            key(ui, k, k);
        }
    }
    panic!("no card {id}: {:?}", env.state.borrow().option_rows);
}

/// Row `id`'s card a step up or down (minus or plus).
fn step(ui: &mut Ui, env: &Env, id: &str, by: i32) {
    card(ui, env, id);
    for _ in 0..by.unsigned_abs() {
        if by > 0 {
            key(ui, "NumpadAdd", "+");
        } else {
            key(ui, "NumpadSubtract", "-");
        }
    }
}

fn index(env: &Env, id: &str) -> usize {
    env.state
        .borrow()
        .option_rows
        .iter()
        .position(|r| r == id)
        .unwrap_or_else(|| panic!("no card {id}: {:?}", env.state.borrow().option_rows))
}

fn text(ui: &Ui, name: &str) -> String {
    match &ui.actor(name).unwrap_or_else(|| panic!("no {name}")).kind {
        ddi_actor::Kind::Text(t) => t.text().to_string(),
        _ => panic!("{name} is not text"),
    }
}

/// What row `id`'s card says.
fn value(ui: &mut Ui, env: &Env, id: &str) -> String {
    ui.update(1.0 / 60.0);
    text(ui, &format!("Option{}.Value", index(env, id)))
}

/// Button `button` of row `id`'s card pressed.
fn press(ui: &mut Ui, env: &Env, id: &str, button: usize) {
    let i = index(env, id);
    common::ui::tap(ui, &format!("Option{i}.Button{button}"), 0.3);
}

/// The bar's words (none: no bar).
fn bar(ui: &mut Ui, env: &Env) -> Option<String> {
    ui.update(1.0 / 60.0);
    let rows = env.state.borrow().option_rows.clone();
    let i = rows.iter().position(|r| r == APPLY)?;
    Some(text(ui, &format!("Option{i}.Label0")))
}

/// Whether row `id`'s card is marked changed.
fn marked(ui: &Ui, env: &Env, id: &str) -> bool {
    ui.actor(&format!("Option{}.Changed", index(env, id))).is_some()
}

/// The room's button tapped as the window's pointer taps it: Settings on
/// This room. A frame is laid out first, as a window draws one before
/// any press: the footer's links are placed from their measured text as
/// a frame is drawn (a tap before any frame missed the link).
fn open(ui: &mut Ui, env: &Env, pictures: &mut common::gpu::Pictures) {
    let _ = pictures.draw(ui, WIDE);
    assert!(ui.actor(ddi_ui::screens::select::ROOM_SETTINGS).is_some(), "the button");
    common::ui::tap(ui, ddi_ui::screens::select::ROOM_SETTINGS, 0.8);
    assert_eq!(common::ui::top(ui), "options", "{:?} {:?}", ui.layers(), ui.focused());
    assert_eq!(env.state.borrow().section, SECTION);
}

/// The room's key R: Settings on This room.
fn open_by_key(ui: &mut Ui, env: &Env) {
    key(ui, "KeyR", "r");
    common::ui::frames(ui, 0.8);
    assert_eq!(common::ui::top(ui), "options", "{:?} {:?}", ui.layers(), ui.focused());
    assert_eq!(env.state.borrow().section, SECTION);
}

/// A fresh store, the UI in `lang`.
fn fresh(lang: &str) {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    assert!(ddi_l10n::force(lang));
}

/// The fake room hosted by alice with bob (a co-host) and carol in it,
/// playing live (attacks, adaptive charts, CPUs offered), each with their
/// song select at `css` (their pictures at a ratio of `ratio`).
fn three(css: [f32; 2], ratio: f32) -> Scene {
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        ROOM,
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default().with_live(),
        clock.clone(),
    )
    .shared();
    for who in ["bob", "carol"] {
        server
            .borrow_mut()
            .join(Identity::new(format!("dev:{who}")), who, Intent::Play)
            .unwrap();
    }
    server
        .borrow_mut()
        .authority(Command::SetCoHost {
            participant: ParticipantId(2),
            on: true,
        })
        .unwrap();
    let data = library(0, 0x1000);
    let all: Songs = Rc::new(data.songs.clone());
    let mut people = Vec::new();
    for who in ["alice", "bob", "carol"] {
        let mut p = person(&server, who, data.clone(), &all, css);
        if ratio != 1.0 {
            p.ui.handle(UiEvent::Resize { size: css, ratio });
        }
        people.push(p);
    }
    let mut scene = Scene {
        clock,
        server,
        people,
    };
    scene.run(5.0);
    scene
}

/// A person's UI and environment, apart.
fn parts(p: &mut common::online::Person) -> (&mut Ui, &Env) {
    (&mut p.ui, &p.env)
}

/// What the pictures are drawn at and kept as.
struct Shots {
    pictures: common::gpu::Pictures,
}

impl Shots {
    fn keep(&mut self, ui: &mut Ui, size: [u32; 2], what: &str, lang: &str) -> Option<Vec<u8>> {
        // Every entrance over.
        common::ui::frames(ui, 0.6);
        let pixels = self.pictures.draw(ui, size)?;
        common::shot(&format!("{what}-{lang}-{}x{}.png", size[0], size[1]), &pixels, size);
        Some(pixels)
    }
}

/// The owner changes two rules (held, marked, the bar), a member reads
/// every card and opens none, a co-host changes the rules and none of the
/// owner's settings; the owner applies and every screen follows; a
/// refusal is said; the question on leaving with changes; Keep as my
/// defaults. Drawn in English and Japanese at 1280×720, This room at
/// 1688×780 and 780×1688 in English.
#[test]
fn this_room_as_owner_co_host_and_member() {
    let mut shots = Shots {
        pictures: common::gpu::Pictures::new(),
    };
    for (size, ratio, lang) in [
        (WIDE, 1.0, "en"),
        (WIDE, 1.0, "ja"),
        ([1688, 780], 2.0, "en"),
        ([780, 1688], 2.0, "en"),
    ] {
        fresh(lang);
        let css = [size[0] as f32 / ratio, size[1] as f32 / ratio];
        let mut scene = three(css, ratio);
        let wide = size == WIDE;
        if wide {
            // The room's song select with its Room settings button.
            let ui = &mut scene.people[0].ui;
            assert!(ui.actor(ddi_ui::screens::select::ROOM_SETTINGS).is_some());
            shots.keep(ui, size, "room-select", lang);
        }
        for (p, person) in scene.people.iter_mut().enumerate() {
            let (ui, env) = parts(person);
            if wide && p < 2 {
                // Its link tapped (the owner's, the co-host's).
                open(ui, env, &mut shots.pictures);
            } else {
                // Its key (the member's; a phone's footer has no link, its
                // More has the item).
                open_by_key(ui, env);
            }
        }
        scene.run(0.5);
        // The owner: two changes waiting, marked, the bar.
        {
            let (ui, env) = parts(&mut scene.people[0]);
            step(ui, env, "room.difficulty", 1);
            step(ui, env, "room.points", 1);
            assert!(marked(ui, env, "room.difficulty") && marked(ui, env, "room.points"));
            let said = bar(ui, env).expect("the bar");
            if lang == "en" {
                assert_eq!(said, "2 changes wait · apply to the next match");
            }
            if !wide {
                // The bar in view.
                card(ui, env, APPLY);
            }
            let what = if wide { "this-room-owner" } else { "this-room" };
            shots.keep(ui, size, what, lang);
        }
        assert_eq!(
            scene.server.borrow().state().next.rules.difficulty,
            MatchDifficulty::Normal,
            "held"
        );
        if !wide {
            continue;
        }
        // The member: every rule read, none opened, no bar.
        {
            let (ui, env) = parts(&mut scene.people[2]);
            step(ui, env, "room.difficulty", 1);
            assert_eq!(bar(ui, env), None);
            card(ui, env, "room.stages");
            shots.keep(ui, size, "this-room-member", lang);
        }
        // The co-host: the rules theirs to change; If the host leaves the
        // owner's.
        {
            let (ui, env) = parts(&mut scene.people[1]);
            step(ui, env, "room.host_leaves", 1);
            step(ui, env, "room.boos", 1);
            assert!(bar(ui, env).is_some());
            shots.keep(ui, size, "this-room-co-host", lang);
            press(ui, env, APPLY, 1);
        }
        scene.run(1.0);
        assert_eq!(scene.server.borrow().state().if_host_leaves(), HostLeaves::PassOn);
        assert!(scene.server.borrow().state().next.rules.boos, "the co-host's applied");
        // The owner applies over the co-host's save: said in the bar, the
        // room's rules shown (as the Rules pop-up said it).
        {
            let (ui, env) = parts(&mut scene.people[0]);
            press(ui, env, APPLY, 1);
        }
        scene.run(1.0);
        {
            let (ui, env) = parts(&mut scene.people[0]);
            assert!(bar(ui, env).is_some(), "said");
            shots.keep(ui, size, "this-room-refused", lang);
            // Again: applied, and everyone's cards follow.
            step(ui, env, "room.difficulty", 1);
            press(ui, env, APPLY, 1);
        }
        scene.run(1.0);
        assert_eq!(
            scene.server.borrow().state().next.rules.difficulty,
            MatchDifficulty::Hard
        );
        for (p, person) in scene.people.iter_mut().enumerate() {
            let (ui, env) = parts(person);
            let hard = value(ui, env, "room.difficulty");
            if lang == "en" {
                assert_eq!(hard, "Hard", "person {p}");
            }
        }
        // Keep as my defaults: When you host takes them.
        {
            let (ui, env) = parts(&mut scene.people[0]);
            press(ui, env, KEEP, 0);
            assert_eq!(Settings::load().host_defaults().difficulty, MatchDifficulty::Hard);
            shots.keep(ui, size, "keep-as-defaults", lang);
            // The question on leaving with changes.
            step(ui, env, "room.points", 1);
            assert!(bar(ui, env).is_some(), "a change waits: {}", value(ui, env, "room.points"));
            key(ui, "Escape", "Escape");
            common::ui::frames(ui, 0.4);
            assert_eq!(
                common::ui::top(ui),
                ddi_ui::screens::options_shell::LEAVE_QUESTION
            );
            shots.keep(ui, size, "leave-question", lang);
            common::ui::tap(ui, "Confirm", 0.8);
            assert_eq!(common::ui::top(ui), "select");
        }
    }
    ddi_l10n::unforce();
    assert!(ddi_l10n::set_language("en"));
}

/// CPU practice's This room (its CPU opponents, from When you host), and
/// during its match: From stage 2, a stage's own rules alone changing, the
/// bar saying where; then Battle → When you host out of a room, and a new
/// practice room starting from it.
#[test]
fn this_room_in_practice_during_a_match_and_when_you_host() {
    let mut shots = Shots {
        pictures: common::gpu::Pictures::new(),
    };
    for lang in ["en", "ja"] {
        fresh(lang);
        // When you host: Hard timing for the rooms this player makes.
        let mut s = Settings::load();
        let mut d = s.host_defaults();
        d.difficulty = MatchDifficulty::Hard;
        s.set_host_defaults(d);
        s.save();
        ddi_desktop::room::seed_for_tests(common::practice::SEED);
        let (mut ui, env) = common::ui::theme("room", common::ui::lowercase(), WIDE, true);
        common::ui::frames(&mut ui, 0.5);
        let room = ddi_desktop::room::current();
        assert_eq!(
            room.borrow().state().next.rules.difficulty,
            MatchDifficulty::Hard,
            "practice starts from When you host"
        );
        open(&mut ui, &env, &mut shots.pictures);
        assert!(env.state.borrow().option_rows.iter().any(|r| r == CPUS));
        shots.keep(&mut ui, WIDE, "this-room-practice", lang);
        key(&mut ui, "Escape", "Escape");
        common::ui::frames(&mut ui, 0.6);
        // A stage picked: changes land on stage 2.
        let entry = common::practice::song_entry(
            "beatucada",
            "Beatucada",
            4,
            ddi_ui::screens::data::Difficulty::Medium,
        );
        room.borrow_mut().pick(&entry, &entry.charts[0]).unwrap();
        common::ui::frames(&mut ui, 0.3);
        while common::ui::top(&ui) != "select" {
            key(&mut ui, "Escape", "Escape");
            common::ui::frames(&mut ui, 0.5);
        }
        open_by_key(&mut ui, &env);
        step(&mut ui, &env, "room.points", 1);
        let said = bar(&mut ui, &env).expect("the bar");
        if lang == "en" {
            assert_eq!(value(&mut ui, &env, "room.dest"), "From stage 2");
            assert_eq!(said, "1 change waits · applies from stage 2");
        }
        card(&mut ui, &env, "room.dest");
        shots.keep(&mut ui, WIDE, "this-room-match", lang);
        // Stages cannot change from a later stage: read alone.
        step(&mut ui, &env, "room.stages", 1);
        assert_eq!(room.borrow().state().next.rules.stages, 4);
        press(&mut ui, &env, APPLY, 2);
        let second = room.borrow().stages()[1].id;
        assert_eq!(
            room.borrow().rules_for_stage(second).map(|r| r.points),
            Some(ddi_room::PointsBias::Medium)
        );
        key(&mut ui, "Escape", "Escape");
        common::ui::frames(&mut ui, 0.6);
        let status = env.state.borrow().room.clone().unwrap().status;
        if lang == "en" {
            assert!(status.contains("From stage 2 on: Medium points"), "{status}");
        }
        // Battle → When you host, out of a room.
        let (screen, _shared) = ddi_desktop::options::screen(&env, None, None);
        ui.push(screen.in_section());
        common::ui::frames(&mut ui, 0.8);
        for _ in 0..12 {
            if env.state.borrow().section == "Multiplayer" {
                break;
            }
            key(&mut ui, "Tab", "Tab");
        }
        assert_eq!(env.state.borrow().section, "Multiplayer");
        card(&mut ui, &env, "host.stages");
        if lang == "en" {
            assert_eq!(value(&mut ui, &env, "host.difficulty"), "Hard");
        }
        shots.keep(&mut ui, WIDE, "battle-when-you-host", lang);
    }
    ddi_l10n::unforce();
    assert!(ddi_l10n::set_language("en"));
}

/// Round RHC: in CPU practice's lobby a change held as a pick starts the
/// match stays held, moved to the match from stage 2, the quiet line under
/// the bar saying so (the stage due told first, Stay here). Drawn at
/// 1280×720 in English and Japanese (`this-room-started`).
#[test]
fn a_change_held_as_the_match_starts_is_said_under_the_bar() {
    let mut shots = Shots {
        pictures: common::gpu::Pictures::new(),
    };
    for lang in ["en", "ja"] {
        fresh(lang);
        ddi_desktop::room::seed_for_tests(common::practice::SEED);
        let (mut ui, env) = common::ui::theme("room", common::ui::lowercase(), WIDE, true);
        common::ui::frames(&mut ui, 0.5);
        let room = ddi_desktop::room::current();
        open(&mut ui, &env, &mut shots.pictures);
        step(&mut ui, &env, "room.difficulty", 1);
        let entry = common::practice::song_entry(
            "beatucada",
            "Beatucada",
            4,
            ddi_ui::screens::data::Difficulty::Medium,
        );
        room.borrow_mut().pick(&entry, &entry.charts[0]).unwrap();
        common::ui::frames(&mut ui, 0.3);
        for _ in 0..3 {
            if common::ui::top(&ui) == "options" {
                break;
            }
            key(&mut ui, "Escape", "Escape");
            common::ui::frames(&mut ui, 0.5);
        }
        assert_eq!(common::ui::top(&ui), "options", "{:?}", ui.layers());
        let said = bar(&mut ui, &env).expect("the bar");
        let line = text(&ui, &format!("Option{}.Note0", index(&env, APPLY)));
        if lang == "en" {
            assert_eq!(value(&mut ui, &env, "room.difficulty"), "Hard", "held");
            assert_eq!(said, "1 change waits · applies from stage 2");
            assert_eq!(
                line,
                "The match started before you applied this change. It now applies from stage 2."
            );
        }
        card(&mut ui, &env, APPLY);
        shots.keep(&mut ui, WIDE, "this-room-started", lang);
    }
    ddi_l10n::unforce();
    assert!(ddi_l10n::set_language("en"));
}

/// Two clips (`DDI_ST3_CLIP`): the owner changing two rules and applying
/// them; a member watching the cards change as the owner applies.
#[test]
fn clips_of_applying_and_watching() {
    let Some(dir) = std::env::var_os("DDI_ST3_CLIP").map(PathBuf::from) else {
        return;
    };
    let mut pictures = common::gpu::Pictures::new();
    if !pictures.drawn() {
        return;
    }
    fresh("en");
    let mut scene = three([1280.0, 720.0], 1.0);
    for p in [0, 2] {
        let (ui, env) = parts(&mut scene.people[p]);
        open(ui, env, &mut pictures);
    }
    scene.run(0.5);
    let mut frames: [usize; 2] = [0, 0];
    let mut film = |scene: &mut Scene, who: usize, clip: &str, seconds: f32| {
        let d = dir.join(clip);
        std::fs::create_dir_all(&d).expect("the clip's folder");
        for _ in 0..(seconds * 30.0) as usize {
            scene.run(1.0 / 30.0);
            let n = &mut frames[usize::from(clip == "watching")];
            if let Some(pixels) = pictures.draw(&mut scene.people[who].ui, WIDE) {
                image::save_buffer(d.join(format!("{:05}.png", *n)), &pixels, WIDE[0], WIDE[1], image::ColorType::Rgba8)
                    .expect("a frame");
            }
            *n += 1;
        }
    };
    film(&mut scene, 0, "applying", 0.8);
    for (id, by) in [("room.difficulty", 1), ("room.points", 1)] {
        let (ui, env) = parts(&mut scene.people[0]);
        card(ui, env, id);
        film(&mut scene, 0, "applying", 0.5);
        let (ui, env) = parts(&mut scene.people[0]);
        step(ui, env, id, by);
        film(&mut scene, 0, "applying", 0.8);
    }
    let (ui, env) = parts(&mut scene.people[0]);
    card(ui, env, APPLY);
    film(&mut scene, 0, "applying", 0.8);
    // The member's screen while the owner applies.
    film(&mut scene, 2, "watching", 1.0);
    let (ui, env) = parts(&mut scene.people[0]);
    press(ui, env, APPLY, 1);
    film(&mut scene, 0, "applying", 1.2);
    film(&mut scene, 2, "watching", 2.0);
    ddi_l10n::unforce();
}



/// Round ST5: This room's Explained choosers as the owner opens them from
/// their cards (Charts, When life runs out, Points, Song choice, Timing
/// difficulty, If the host leaves, Who can add songs, When the list is
/// full, Twitch bans, Show my Twitch chat, the attack policy), each drawn,
/// then left by Escape with nothing changed; English at 1280×720.
#[test]
fn this_rooms_explained_choosers() {
    let mut shots = Shots {
        pictures: common::gpu::Pictures::new(),
    };
    fresh("en");
    let mut scene = three(WIDE.map(|v| v as f32), 1.0);
    let (ui, env) = parts(&mut scene.people[0]);
    open(ui, env, &mut shots.pictures);
    common::ui::frames(ui, 0.5);
    let rows = env.state.borrow().option_rows.clone();
    let mut opened = Vec::new();
    for id in rows {
        if ddi_ui::screens::options_explained::diagram(&id).is_none() {
            continue;
        }
        card(ui, env, &id);
        key(ui, "Enter", "Enter");
        common::ui::frames(ui, 0.6);
        let Some(chooser) = env.state.borrow().chooser.clone() else {
            continue;
        };
        assert_eq!(chooser.rows, std::slice::from_ref(&id));
        // A scene's tiles are stills the shells draw (no stills here:
        // When life runs out's, round PX-H, drawn by
        // `settings_scenes_offscreen`); every drawing drawn.
        assert!(
            chooser.drawn == chooser.tiles.len() || chooser.stills == chooser.tiles.len(),
            "{id}: drawn"
        );
        shots.keep(ui, WIDE, &format!("explained-{}", id.replace('.', "-")), "en");
        opened.push(id.clone());
        key(ui, "Escape", "Escape");
        common::ui::frames(ui, 0.6);
        assert!(env.state.borrow().chooser.is_none());
    }
    println!("opened: {opened:?}");
    for want in ["room.charts", "room.points", "room.host_leaves", "room.policy"] {
        assert!(opened.iter().any(|o| o == want), "{want}: {opened:?}");
    }
    assert!(!marked(ui, env, "room.points"), "nothing changed by looking");
    ddi_l10n::unforce();
    assert!(ddi_l10n::set_language("en"));
}
