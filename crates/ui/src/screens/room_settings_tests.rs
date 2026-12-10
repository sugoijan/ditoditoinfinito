//! Round ST3: a room's rules and settings in Settings (This room, the
//! Apply bar, When you host), over CPU practice and the fake online room,
//! driven as a person would (`super::options_room::testing`).

use std::cell::RefCell;
use std::rc::Rc;

use super::options_room::{APPLY, CPUS, KEEP, SECTION, testing};
use super::room_tests::{Three, online_select, said, songs_of};
use super::test_kit::{Orders, env, harness, shell, there, top};
use super::{Env, sample};
use crate::PointerKind;
use crate::state::room::{RoomClient, SharedRoom};
use crate::state::settings::Settings;
use crate::testing::Harness;
use ddi_room::{Charts, HostLeaves, MatchDifficulty, PointsBias};

/// A fresh store: the settings as a new player's.
fn fresh() {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
}

/// CPU practice's song select, on a harness of its own.
fn practice(env: &Env) -> (SharedRoom, Harness) {
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(
        sample::room_select(env, room.clone(), songs_of(&["Alpha One"]))
            .with_room(room.clone(), shell(&room, &orders)),
    );
    h.run(0.5);
    (room, h)
}

/// The room's button: Settings on This room.
fn open(h: &mut Harness, env: &Env) {
    h.tap(PointerKind::Mouse, super::select::ROOM_SETTINGS);
    h.run(0.6);
    assert_eq!(top(h), "options", "{:?}", h.ui.layers());
    assert_eq!(env.state.borrow().section, SECTION);
}

/// What the bar under the match rules says (none: no bar).
fn bar(h: &mut Harness, env: &Env) -> Option<String> {
    h.run(0.05);
    if !testing::has(env, APPLY) {
        return None;
    }
    let i = super::options_room::card_index(env, APPLY);
    Some(said(h, &format!("Option{i}.Label0")))
}

/// Whether row `id`'s card is marked changed.
fn marked(h: &Harness, env: &Env, id: &str) -> bool {
    let i = super::options_room::card_index(env, id);
    there(h, &format!("Option{i}.Changed"))
}

/// Whether row `id`'s card is read and never opened.
fn locked(env: &Env, id: &str) -> bool {
    // A locked card's value has no minus and plus, and Enter on it opens
    // nothing: read from the model through the screen's rows.
    let rows = env.state.borrow().option_rows.clone();
    assert!(rows.iter().any(|r| r == id), "no card {id}: {rows:?}");
    LOCKED.with(|l| l.borrow().contains(&id.to_string()))
}

thread_local! {
    /// The locked rows of the last data looked at ([`look`]).
    static LOCKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The locked rows of This room as `room`'s model makes them now.
fn look(room: &SharedRoom) {
    let model = super::options_model::OptionsModel::new(
        Settings::load(),
        super::options_model::World::default(),
    )
    .with_room(room.clone());
    let d = model.data();
    let ids = d
        .sections
        .iter()
        .flat_map(|s| &s.options)
        .filter(|o| o.locked)
        .map(|o| o.id.clone())
        .collect();
    LOCKED.with(|l| *l.borrow_mut() = ids);
}

/// The room's button (and R) opens Settings on This room, Back returns to
/// the room; out of a room Settings has no This room.
#[test]
fn the_rooms_button_opens_this_room_and_back_returns() {
    fresh();
    let env = env();
    let (_room, mut h) = practice(&env);
    assert!(there(&h, super::select::ROOM_SETTINGS));
    open(&mut h, &env);
    // Practice: the match rules, the CPUs, the player's own part and Keep;
    // no room settings (nothing of an online room's).
    for id in ["room.stages", "room.difficulty", "room.charts", CPUS, "room.intent", KEEP] {
        assert!(testing::has(&env, id), "{id}");
    }
    assert!(!testing::has(&env, "room.host_leaves"));
    assert_eq!(testing::value(&mut h, &env, "room.stages"), "4");
    assert_eq!(testing::value(&mut h, &env, "room.charts"), "Adaptive");
    assert_eq!(testing::value(&mut h, &env, "room.attacks"), "On");
    assert_eq!(bar(&mut h, &env), None, "nothing waits");
    h.key("Escape", "Escape");
    h.run(0.6);
    assert_eq!(top(&h), "select");
    h.key("KeyR", "r");
    h.run(0.6);
    assert_eq!(top(&h), "options");
    assert_eq!(env.state.borrow().section, SECTION);
    h.key("Escape", "Escape");
    h.run(0.6);
    assert_eq!(top(&h), "select");
    // Settings out of a room: no This room.
    let d = super::options_model::OptionsModel::new(
        Settings::load(),
        super::options_model::World::default(),
    )
    .data();
    assert!(!d.sections.iter().any(|s| s.id == SECTION));
}

/// The hidden option (`Settings::multiplayer_rules_first`) opens This
/// room by itself on entering, where it opened the Rules pop-up.
#[test]
fn the_hidden_option_opens_this_room_on_entering() {
    fresh();
    let mut settings = Settings::load();
    settings.multiplayer_rules_first = true;
    settings.save();
    let env = env();
    let mut h = harness();
    h.push(sample::start_screen(&env, false));
    h.run(0.3);
    h.key("a", "a");
    h.key("ArrowDown", "ArrowDown");
    h.key("Enter", "Enter");
    h.run(0.5);
    assert_eq!(top(&h), "multiplayer");
    h.tap(PointerKind::Mouse, "Choice.practice");
    h.run(1.2);
    assert_eq!(top(&h), "options", "{:?}", h.ui.layers());
    assert_eq!(env.state.borrow().section, SECTION);
    h.key("Escape", "Escape");
    h.run(0.6);
    assert_eq!(top(&h), "select");
    // Not again while the player stays.
    h.run(0.6);
    assert_eq!(top(&h), "select");
}

/// Rules are held until Apply: each change marked, the bar saying how
/// many wait and where; Discard puts the room's back; Apply sends them as
/// one change.
#[test]
fn rules_are_held_marked_and_applied_together() {
    fresh();
    let env = env();
    let (room, mut h) = practice(&env);
    open(&mut h, &env);
    testing::step(&mut h, &env, "room.difficulty", 1);
    testing::step(&mut h, &env, "room.points", 1);
    assert_eq!(testing::value(&mut h, &env, "room.difficulty"), "Hard");
    assert_eq!(testing::value(&mut h, &env, "room.points"), "Medium");
    // Nothing sent yet.
    assert_eq!(room.borrow().state().next.rules.difficulty, MatchDifficulty::Normal);
    assert_eq!(
        bar(&mut h, &env).as_deref(),
        Some("2 changes wait · apply to the next match")
    );
    assert!(marked(&h, &env, "room.difficulty") && marked(&h, &env, "room.points"));
    assert!(!marked(&h, &env, "room.boos"));
    assert_eq!(env.state.borrow().cards.as_ref().map(|c| c.columns), Some(4));
    // Apply (the bar's last button).
    testing::press(&mut h, &env, APPLY, 1);
    let rules = room.borrow().state().next.rules.clone();
    assert_eq!((rules.difficulty, rules.points), (MatchDifficulty::Hard, PointsBias::Medium));
    assert_eq!(bar(&mut h, &env), None);
    assert!(!marked(&h, &env, "room.difficulty"));
    // Discard: the room's again.
    testing::step(&mut h, &env, "room.boos", 1);
    assert_eq!(testing::value(&mut h, &env, "room.boos"), "On");
    assert_eq!(bar(&mut h, &env).as_deref(), Some("1 change waits · applies to the next match"));
    testing::press(&mut h, &env, APPLY, 0);
    assert_eq!(testing::value(&mut h, &env, "room.boos"), "Off");
    assert!(!room.borrow().state().next.rules.boos);
    assert_eq!(bar(&mut h, &env), None);
}

/// Attacks at once and Shocks per attack show under Attacks while they
/// are On (Three and Four by default); Charts is Adaptive in practice; an
/// online room that does not play live has neither, read as such.
#[test]
fn the_attacks_rows_follow_attacks_and_rules_a_room_lacks_are_read() {
    fresh();
    let env = env();
    let (_room, mut h) = practice(&env);
    open(&mut h, &env);
    assert_eq!(testing::value(&mut h, &env, "room.at_once"), "3");
    assert_eq!(testing::value(&mut h, &env, "room.shocks"), "4");
    testing::step(&mut h, &env, "room.attacks", -1);
    assert_eq!(testing::value(&mut h, &env, "room.attacks"), "Off");
    assert!(!testing::has(&env, "room.at_once") && !testing::has(&env, "room.shocks"));
    testing::step(&mut h, &env, "room.attacks", 1);
    assert!(testing::has(&env, "room.at_once"));
    // An online room that does not play live.
    let t = Three::new(false);
    let ea = env_online();
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    t.settle(400, &mut [&mut ha]);
    open(&mut ha, &ea);
    assert_eq!(
        testing::value(&mut ha, &ea, "room.attacks"),
        "Off · not in online rooms yet"
    );
    assert_eq!(
        testing::value(&mut ha, &ea, "room.charts"),
        "As picked · not in online rooms yet"
    );
    look(&t.alice);
    assert!(locked(&ea, "room.attacks") && locked(&ea, "room.charts"));
    assert!(!locked(&ea, "room.difficulty"));
}

/// Another environment of the same kind (a second screen's).
fn env_online() -> Env {
    env()
}

/// The CPU opponents' card opens their roster: Add random and remove, the
/// change held and applied with the rules; the roster kept for the next
/// practice room, as before.
#[test]
fn the_cpu_card_opens_the_roster_held_with_the_rules() {
    fresh();
    let env = env();
    let (room, mut h) = practice(&env);
    open(&mut h, &env);
    assert_eq!(testing::value_note(&mut h, &env, CPUS), "3 CPUs");
    testing::press(&mut h, &env, CPUS, 0);
    assert_eq!(top(&h), "room-roster");
    assert!(there(&h, "Remove.2") && !there(&h, "Remove.3"));
    h.tap(PointerKind::Mouse, "AddRandom");
    h.run(0.3);
    assert!(there(&h, "Remove.3"));
    h.tap(PointerKind::Mouse, "AddCustom");
    h.run(0.3);
    assert_eq!(top(&h), "room-add-cpus");
    h.key("Escape", "Escape");
    h.run(0.3);
    h.tap(PointerKind::Mouse, "Remove.0");
    h.run(0.3);
    h.tap(PointerKind::Mouse, "AddRandom");
    h.run(0.3);
    h.tap(PointerKind::Mouse, "Done");
    h.run(0.4);
    assert_eq!(top(&h), "options");
    assert_eq!(testing::value_note(&mut h, &env, CPUS), "4 CPUs");
    assert_eq!(bar(&mut h, &env).as_deref(), Some("1 change waits · applies to the next match"));
    assert_eq!(room.borrow().rules().cpu.roster.len(), 3, "held");
    testing::press(&mut h, &env, APPLY, 1);
    let kept = crate::state::cpu_roster::roster_of(room.borrow().rules(), 1);
    assert_eq!(kept.len(), 4);
    // The next practice room starts with it (CPU practice's own roster,
    // kept apart as before).
    let next = RoomClient::practice(0, 7);
    let names = |r: &[ddi_room::OpponentSpec]| r.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
    assert_eq!(
        names(&crate::state::cpu_roster::roster_of(next.rules(), 1)),
        names(&kept)
    );
}

/// During a match: where changes apply (a later stage, or the next
/// match), a stage's own rules alone changing from a later stage, the
/// bar saying where; Apply lands them there; Apply and restart asks once,
/// then stops the match.
#[test]
fn during_a_match_changes_apply_from_a_later_stage_the_next_match_or_by_restart() {
    fresh();
    let env = env();
    let (room, mut h) = practice(&env);
    let data = songs_of(&["Alpha One"]);
    let song = data.songs[0].clone();
    room.borrow_mut().pick(&song, &song.charts[0]).unwrap();
    h.run(0.5);
    // The stage's prompt over the room; Settings from the room under it.
    while top(&h) != "select" {
        h.key("Escape", "Escape");
        h.run(0.5);
    }
    open(&mut h, &env);
    assert_eq!(testing::value(&mut h, &env, "room.dest"), "From stage 2");
    look(&room);
    assert!(locked(&env, "room.stages") && locked(&env, CPUS));
    assert!(!locked(&env, "room.difficulty"));
    testing::step(&mut h, &env, "room.difficulty", 1);
    assert_eq!(
        bar(&mut h, &env).as_deref(),
        Some("1 change waits · applies from stage 2")
    );
    testing::press(&mut h, &env, APPLY, 2);
    let second = room.borrow().stages()[1].id;
    assert_eq!(
        room.borrow().rules_for_stage(second).map(|r| r.difficulty),
        Some(MatchDifficulty::Hard)
    );
    assert_eq!(room.borrow().state().next.rules.difficulty, MatchDifficulty::Normal);
    // The next match: Stages too.
    testing::step(&mut h, &env, "room.dest", 1);
    assert_eq!(testing::value(&mut h, &env, "room.dest"), "Next match");
    testing::step(&mut h, &env, "room.stages", 1);
    assert_eq!(bar(&mut h, &env).as_deref(), Some("1 change waits · applies to the next match"));
    testing::press(&mut h, &env, APPLY, 2);
    assert_eq!(room.borrow().state().next.rules.stages, 5);
    assert!(room.borrow().state().phase.kind().match_running());
    // Apply and restart: asked once.
    testing::step(&mut h, &env, "room.boos", 1);
    testing::press(&mut h, &env, APPLY, 0);
    assert_eq!(top(&h), super::room_dialogs::RESTART_QUESTION);
    h.tap(PointerKind::Mouse, "Confirm");
    h.run(0.5);
    assert!(!room.borrow().state().phase.kind().match_running(), "stopped");
    assert!(room.borrow().state().next.rules.boos);
}

/// Who may change what is the room's: its owner every card; a co-host the
/// rules and none of the owner's settings; a member reads every card and
/// opens none, with no bar; and every screen follows what the host
/// applied without opening it again.
#[test]
fn each_member_reads_the_cards_and_changes_what_the_room_lets_them() {
    fresh();
    let t = Three::new(true);
    let (ea, eb, ec) = (env(), env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    for (h, e) in [(&mut ha, &ea), (&mut hb, &eb), (&mut hc, &ec)] {
        open(h, e);
    }
    look(&t.alice);
    assert!(!locked(&ea, "room.difficulty") && !locked(&ea, "room.host_leaves"));
    look(&t.bob);
    assert!(!locked(&eb, "room.difficulty"), "a co-host edits the rules");
    assert!(locked(&eb, "room.host_leaves"), "the owner's");
    look(&t.carol);
    for id in ["room.stages", "room.difficulty", "room.points", "room.host_leaves"] {
        assert!(locked(&ec, id), "{id}");
    }
    assert!(!locked(&ec, "room.intent"), "her own part");
    assert_eq!(
        testing::value_note(&mut hc, &ec, "room.difficulty"),
        "The room's hosts change this."
    );
    // A member's minus and plus change nothing.
    testing::step(&mut hc, &ec, "room.difficulty", 1);
    assert_eq!(testing::value(&mut hc, &ec, "room.difficulty"), "Normal");
    assert_eq!(bar(&mut hc, &ec), None);
    // The host applies; everyone's cards follow.
    testing::step(&mut ha, &ea, "room.difficulty", 1);
    testing::press(&mut ha, &ea, APPLY, 1);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(
        t.server.borrow().state().next.rules.difficulty,
        MatchDifficulty::Hard
    );
    for (h, e) in [(&mut ha, &ea), (&mut hb, &eb), (&mut hc, &ec)] {
        assert_eq!(testing::value(h, e, "room.difficulty"), "Hard");
    }
    assert_eq!(bar(&mut ha, &ea), None, "applied: nothing waits");
    // Changed again once the room said it: held and said again.
    testing::step(&mut ha, &ea, "room.points", 1);
    assert_eq!(
        bar(&mut ha, &ea).as_deref(),
        Some("1 change waits · applies to the next match")
    );
    testing::step(&mut ha, &ea, "room.points", -1);
    // The owner's room setting, at once.
    testing::step(&mut ha, &ea, "room.host_leaves", 1);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(t.server.borrow().state().if_host_leaves(), HostLeaves::Close);
    assert_eq!(testing::value(&mut hc, &ec, "room.host_leaves"), "Close the room");
}

/// A save someone else made meanwhile: Apply says so as the Rules pop-up
/// did, and the room's rules show as they are now.
#[test]
fn an_apply_over_rules_changed_meanwhile_says_so_and_shows_them() {
    fresh();
    let t = Three::new(true);
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb]);
    open(&mut ha, &ea);
    open(&mut hb, &eb);
    testing::step(&mut ha, &ea, "room.points", 1);
    testing::step(&mut hb, &eb, "room.difficulty", 1);
    testing::press(&mut hb, &eb, APPLY, 1);
    t.settle(400, &mut [&mut ha, &mut hb]);
    // Alice's change kept meanwhile, as the pop-up kept it.
    assert_eq!(testing::value(&mut ha, &ea, "room.points"), "Medium");
    testing::press(&mut ha, &ea, APPLY, 1);
    t.settle(400, &mut [&mut ha, &mut hb]);
    let said_now = bar(&mut ha, &ea).expect("said in the bar");
    assert_eq!(
        said_now,
        String::from(ddi_l10n::msg::room::refused_rules_changed())
    );
    assert_eq!(testing::value(&mut ha, &ea, "room.difficulty"), "Hard");
    assert_eq!(testing::value(&mut ha, &ea, "room.points"), "Strong");
    assert_eq!(t.server.borrow().state().next.rules.points, PointsBias::Strong);
}

/// The host's pick that starts the match, made in the room's own state
/// (`content` the stage's song).
fn start_match(t: &Three, content: ddi_room::ContentId) {
    use ddi_room::{Actor, Command, Millis, ParticipantId};
    t.server.borrow_mut().rewrite(move |s| {
        let rev = s.revision;
        s.apply(
            Actor::Member(ParticipantId(1)),
            Some(rev),
            &Command::Pick { content, card: None },
            Millis(1_000),
        )
        .unwrap();
    });
}

fn a_song() -> ddi_room::ContentId {
    ddi_room::ContentId {
        song: ddi_room::SongKey::new("song-1"),
        chart: ddi_room::ChartKey::new("digest-1"),
    }
}

/// The quiet line under the bar (none: no bar, or no line): where its
/// changes went since they were made (round RHC).
fn line(h: &mut Harness, env: &Env) -> Option<String> {
    h.run(0.05);
    if !testing::has(env, APPLY) {
        return None;
    }
    let i = super::options_room::card_index(env, APPLY);
    let name = format!("Option{i}.Note0");
    there(h, &name).then(|| said(h, &name))
}

/// Back to Settings from what the room put over it (the stage due for
/// the player): Escape until it shows.
fn back_to_settings(h: &mut Harness) {
    for _ in 0..3 {
        if top(h) == "options" {
            break;
        }
        h.key("Escape", "Escape");
        h.run(0.5);
    }
    assert_eq!(top(h), "options", "{:?}", h.ui.layers());
}

/// Apply, the bar's last button (Apply and restart first where offered).
fn apply(h: &mut Harness, env: &Env) {
    let i = super::options_room::card_index(env, APPLY);
    let last = (0..4).filter(|k| there(h, &format!("Option{i}.Button{k}"))).count() - 1;
    testing::press(h, env, APPLY, last);
}

/// Round RHC (the maintainer's decision of 2026-12-10, round DR's
/// refusal undone): a change of the next match's rules held as the match
/// starts (a pick in the lobby) stays held, moved to the match from its
/// first stage not begun, the quiet line under the bar saying so; Apply
/// lands it there and the line goes.
#[test]
fn a_change_held_as_the_match_starts_is_kept_and_said_where_it_lands() {
    fresh();
    let t = Three::new(true);
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    open(&mut hb, &eb);
    testing::step(&mut hb, &eb, "room.difficulty", 1);
    assert_eq!(bar(&mut hb, &eb).as_deref(), Some("1 change waits · applies to the next match"));
    assert_eq!(line(&mut hb, &eb), None, "nothing moved yet");
    start_match(&t, a_song());
    t.settle(400, &mut [&mut hb]);
    back_to_settings(&mut hb);
    assert_eq!(testing::value(&mut hb, &eb, "room.difficulty"), "Hard", "held");
    assert_eq!(testing::value(&mut hb, &eb, "room.dest"), "From stage 2");
    assert_eq!(bar(&mut hb, &eb).as_deref(), Some("1 change waits · applies from stage 2"));
    assert_eq!(
        line(&mut hb, &eb).as_deref(),
        Some("The match started before you applied this change. It now applies from stage 2.")
    );
    apply(&mut hb, &eb);
    t.settle(400, &mut [&mut hb]);
    t.settle(400, &mut [&mut hb]);
    {
        let server = t.server.borrow();
        let m = server.state().current.as_ref().expect("a match");
        assert_eq!(m.rules_for(m.stages[0].id).difficulty, MatchDifficulty::Normal);
        assert_eq!(m.rules_for(m.stages[1].id).difficulty, MatchDifficulty::Hard);
        assert_eq!(server.state().next.rules.difficulty, MatchDifficulty::Normal);
    }
    assert_eq!(bar(&mut hb, &eb), None, "applied");
    assert_eq!(line(&mut hb, &eb), None);
}

/// The same where the Apply was on its way as the match started: the
/// room's refusal (stale) never said, the change held where it lands now.
#[test]
fn an_apply_on_its_way_as_the_match_starts_keeps_the_change() {
    use ddi_room::ParticipantId;
    use ddi_room::fake::Fault;
    fresh();
    let t = Three::new(true);
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    open(&mut hb, &eb);
    testing::step(&mut hb, &eb, "room.difficulty", 1);
    t.server.borrow_mut().fault_uplink(ParticipantId(2), Fault::Delay(1_000));
    testing::press(&mut hb, &eb, APPLY, 1);
    start_match(&t, a_song());
    t.settle(1_500, &mut [&mut hb]);
    t.settle(400, &mut [&mut hb]);
    assert_eq!(
        t.server.borrow().state().next.rules.difficulty,
        MatchDifficulty::Normal,
        "refused by the room"
    );
    let other: String = ddi_l10n::msg::room::refused_rules_changed().into();
    let texts = hb.texts().join(" ");
    assert!(!texts.contains(&other), "{texts}");
    back_to_settings(&mut hb);
    assert_eq!(testing::value(&mut hb, &eb, "room.difficulty"), "Hard", "held");
    assert_eq!(bar(&mut hb, &eb).as_deref(), Some("1 change waits · applies from stage 2"));
    assert_eq!(
        line(&mut hb, &eb).as_deref(),
        Some("The match started before you applied this change. It now applies from stage 2.")
    );
}

/// During a match: a change from stage 1 held as stage 1 is picked (the
/// host's pick, no Apply on its way) moves to stage 2, said so; Apply
/// lands it from stage 2, stage 1 as it was.
#[test]
fn a_change_held_as_its_stage_is_picked_lands_from_the_next_and_says_so() {
    use ddi_room::{
        Actor, ChartKey, Command, ContentId, ContentStatus, Loading, Millis, ParticipantId,
        SongKey,
    };
    fresh();
    let content = ContentId {
        song: SongKey::new("song-1"),
        chart: ChartKey::new("digest-1"),
    };
    let content2 = content.clone();
    let t = Three::new(true);
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    t.server.borrow_mut().rewrite(move |s| {
        let rev = s.revision;
        s.apply(
            Actor::Member(ParticipantId(1)),
            Some(rev),
            &Command::Pick { content, card: None },
            Millis(1_000),
        )
        .unwrap();
        let stage = s.upcoming_stage().unwrap();
        s.apply(
            Actor::Authority,
            None,
            &Command::SetContentStatus {
                stage,
                status: ContentStatus::Available,
                share: Some("share-1".into()),
            },
            Millis(1_000),
        )
        .unwrap();
        // Readied, then backed out of: stage 1 is where a change lands.
        let rev = s.stage(stage).unwrap().readiness_rev;
        for (who, cmd) in [
            (3, Command::ReportLoading { stage, readiness_rev: rev, loading: Loading::Loaded }),
            (3, Command::SetReady { stage, readiness_rev: rev, ready: true }),
            (1, Command::CancelStart { stage }),
        ] {
            let at = s.revision;
            s.apply(Actor::Member(ParticipantId(who)), Some(at), &cmd, Millis(1_000))
                .unwrap();
        }
    });
    t.settle(400, &mut [&mut hb]);
    open(&mut hb, &eb);
    testing::step(&mut hb, &eb, "room.boos", 1);
    assert_eq!(bar(&mut hb, &eb).as_deref(), Some("1 change waits · applies from stage 1"));
    assert_eq!(line(&mut hb, &eb), None);
    // The host picks stage 1 again; nothing applied.
    t.server.borrow_mut().rewrite(move |s| {
        let at = s.revision;
        let again = Command::Pick { content: content2, card: None };
        s.apply(Actor::Member(ParticipantId(1)), Some(at), &again, Millis(1_000))
            .unwrap();
    });
    t.settle(400, &mut [&mut hb]);
    back_to_settings(&mut hb);
    assert_eq!(testing::value(&mut hb, &eb, "room.boos"), "On", "held");
    assert_eq!(bar(&mut hb, &eb).as_deref(), Some("1 change waits · applies from stage 2"));
    assert_eq!(
        line(&mut hb, &eb).as_deref(),
        Some("Stage 1 started before you applied this change. It now applies from stage 2.")
    );
    apply(&mut hb, &eb);
    t.settle(400, &mut [&mut hb]);
    t.settle(400, &mut [&mut hb]);
    {
        let server = t.server.borrow();
        let m = server.state().current.as_ref().expect("a match");
        assert!(!m.rules_for(m.stages[0].id).boos, "stage 1 as it was");
        assert!(m.rules_for(m.stages[1].id).boos, "from stage 2");
    }
    assert_eq!(bar(&mut hb, &eb), None);
    assert_eq!(line(&mut hb, &eb), None);
}

/// Under Song choice: Group, the draw counting down while a change waits
/// for the match it starts: the line says the stage is being drawn and
/// that a change applied now applies from it; once drawn (the match
/// started, the change not applied) the line says where it lands now;
/// Discard puts the room's rules back and the line goes.
#[test]
fn a_draw_counting_down_is_said_under_the_bar_and_goes_after() {
    fresh();
    let t = Three::over(|s| s.next.rules.choice = ddi_room::SongChoice::Group, true);
    super::room_tests::listed(&t, &["Alpha One", "Bravo One", "Charlie One"], 1);
    t.step(400);
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    open(&mut hb, &eb);
    testing::step(&mut hb, &eb, "room.difficulty", 1);
    assert_eq!(line(&mut hb, &eb), None, "no draw yet");
    // The host's choice opens the draw.
    let song = t.alice.borrow().room_songs()[0].clone();
    t.alice.borrow_mut().choose(song.id, &song.charts[0].chart).unwrap();
    t.settle(200, &mut [&mut hb]);
    assert!(t.bob.borrow().draw_countdown().is_some(), "counting down");
    assert_eq!(
        line(&mut hb, &eb).as_deref(),
        Some("Stage 1's song is being drawn. This change, applied now, applies from that stage.")
    );
    // Drawn: the match started under the room's rules, the change held.
    for _ in 0..80 {
        if t.server.borrow().state().current.is_some() {
            break;
        }
        t.settle(200, &mut [&mut hb]);
    }
    assert!(t.server.borrow().state().current.is_some(), "drawn and picked");
    t.settle(400, &mut [&mut hb]);
    back_to_settings(&mut hb);
    assert!(t.bob.borrow().draw_countdown().is_none());
    assert_eq!(testing::value(&mut hb, &eb, "room.difficulty"), "Hard", "held");
    assert_eq!(
        line(&mut hb, &eb).as_deref(),
        Some("The match started before you applied this change. It now applies from stage 2.")
    );
    // Discard: the room's rules, no bar, no line.
    let i = super::options_room::card_index(&eb, APPLY);
    let buttons = (0..4).filter(|k| there(&hb, &format!("Option{i}.Button{k}"))).count();
    testing::press(&mut hb, &eb, APPLY, buttons - 2);
    assert_eq!(testing::value(&mut hb, &eb, "room.difficulty"), "Normal");
    assert_eq!(bar(&mut hb, &eb), None);
    assert_eq!(line(&mut hb, &eb), None);
}

/// Stage 1 of a running match readied and backed out of (`content` its
/// song, made available), so it is where a change lands (round RHC's
/// tests' way).
fn stage_one_waiting(t: &Three, content: ddi_room::ContentId) {
    use ddi_room::{Actor, Command, ContentStatus, Loading, Millis, ParticipantId};
    t.server.borrow_mut().rewrite(move |s| {
        let stage = s.upcoming_stage().unwrap();
        if s.stage(stage).is_some_and(|st| st.content.is_none()) || s.current.is_none() {
            let rev = s.revision;
            s.apply(
                Actor::Member(ParticipantId(1)),
                Some(rev),
                &Command::Pick { content, card: None },
                Millis(1_000),
            )
            .unwrap();
        }
        let stage = s.upcoming_stage().unwrap();
        s.apply(
            Actor::Authority,
            None,
            &Command::SetContentStatus {
                stage,
                status: ContentStatus::Available,
                share: Some("share-1".into()),
            },
            Millis(1_000),
        )
        .unwrap();
        let rev = s.stage(stage).unwrap().readiness_rev;
        for (who, cmd) in [
            (3, Command::ReportLoading { stage, readiness_rev: rev, loading: Loading::Loaded }),
            (3, Command::SetReady { stage, readiness_rev: rev, ready: true }),
            (1, Command::CancelStart { stage }),
        ] {
            let at = s.revision;
            s.apply(Actor::Member(ParticipantId(who)), Some(at), &cmd, Millis(1_000))
                .unwrap();
        }
    });
}

/// Round R4 (D): a change from the last stage of a running match held as
/// that stage is picked: no stage of the match is left for it, so it
/// moves to the next match, the line saying so.
#[test]
fn a_change_with_no_stage_left_moves_to_the_next_match_and_says_so() {
    use ddi_room::{Actor, Command, Millis, ParticipantId};
    fresh();
    let content = a_song();
    let again = content.clone();
    // A match of one stage (its playlist made as a saved rule makes it).
    let t = Three::over(
        |s| {
            s.next.rules.stages = 1;
            s.playlist.truncate(1);
        },
        true,
    );
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    stage_one_waiting(&t, content);
    t.settle(400, &mut [&mut hb]);
    open(&mut hb, &eb);
    testing::step(&mut hb, &eb, "room.boos", 1);
    assert_eq!(bar(&mut hb, &eb).as_deref(), Some("1 change waits · applies from stage 1"));
    assert_eq!(line(&mut hb, &eb), None);
    // The host picks stage 1, the match's last, again; nothing applied.
    t.server.borrow_mut().rewrite(move |s| {
        let at = s.revision;
        let pick = Command::Pick { content: again, card: None };
        s.apply(Actor::Member(ParticipantId(1)), Some(at), &pick, Millis(1_000))
            .unwrap();
    });
    t.settle(400, &mut [&mut hb]);
    back_to_settings(&mut hb);
    assert_eq!(testing::value(&mut hb, &eb, "room.boos"), "On", "held");
    assert_eq!(bar(&mut hb, &eb).as_deref(), Some("1 change waits · applies to the next match"));
    assert_eq!(
        line(&mut hb, &eb).as_deref(),
        Some("No stage of this match is left for this change. It now applies to the next match.")
    );
}

/// Round R4 (D): a change only a new match takes (Stages), held as the
/// match starts, by a player who may no longer restart it (his co-host
/// role taken): the line says it applies to the next match, and offers
/// no Apply and restart.
#[test]
fn a_change_moved_to_the_next_match_offers_no_restart_where_none_is() {
    use ddi_room::ParticipantId;
    fresh();
    let t = Three::new(true);
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    open(&mut hb, &eb);
    testing::step(&mut hb, &eb, "room.stages", 1);
    assert_eq!(bar(&mut hb, &eb).as_deref(), Some("1 change waits · applies to the next match"));
    start_match(&t, a_song());
    t.settle(400, &mut [&mut hb]);
    back_to_settings(&mut hb);
    assert_eq!(
        line(&mut hb, &eb).as_deref(),
        Some(
            "The match started before you applied this change. It now applies to the next match, or to this one with Apply and restart."
        )
    );
    t.server
        .borrow_mut()
        .authority(ddi_room::Command::SetCoHost {
            participant: ParticipantId(2),
            on: false,
        })
        .unwrap();
    t.settle(400, &mut [&mut hb]);
    back_to_settings(&mut hb);
    assert_eq!(
        line(&mut hb, &eb).as_deref(),
        Some("The match started before you applied this change. It now applies to the next match.")
    );
}

/// A value held that the room takes meanwhile (another host's save)
/// drops out of the count: no longer a change.
#[test]
fn a_held_value_the_room_takes_meanwhile_is_no_longer_a_change() {
    fresh();
    let t = Three::new(true);
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    open(&mut hb, &eb);
    testing::step(&mut hb, &eb, "room.difficulty", 1);
    testing::step(&mut hb, &eb, "room.points", 1);
    assert_eq!(bar(&mut hb, &eb).as_deref(), Some("2 changes wait · apply to the next match"));
    let mut rules = t.alice.borrow().state().next.rules.clone();
    rules.difficulty = MatchDifficulty::Hard;
    t.alice.borrow_mut().save_rules(rules).unwrap();
    t.settle(400, &mut [&mut hb]);
    assert_eq!(bar(&mut hb, &eb).as_deref(), Some("1 change waits · applies to the next match"));
    assert!(!marked(&hb, &eb, "room.difficulty"), "the room's own now");
    assert!(marked(&hb, &eb, "room.points"));
}

/// An online Apply refused on its answer for a reason that changes no
/// rules (review 3, settings-core F1): said once over This room, then
/// the bar back with the edits still held, and Back asks before they
/// go. Here a co-host's role taken away while the Apply travels.
#[test]
fn an_apply_refused_on_its_answer_for_a_lost_role_keeps_the_edits() {
    use ddi_room::ParticipantId;
    use ddi_room::fake::Fault;
    fresh();
    let t = Three::new(true);
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    open(&mut hb, &eb);
    testing::step(&mut hb, &eb, "room.difficulty", 1);
    let waits = Some("1 change waits · applies to the next match".to_string());
    assert_eq!(bar(&mut hb, &eb), waits);
    // His Apply on its way, his role taken before it lands.
    t.server.borrow_mut().fault_uplink(ParticipantId(2), Fault::Delay(1_000));
    testing::press(&mut hb, &eb, APPLY, 1);
    t.server
        .borrow_mut()
        .authority(ddi_room::Command::SetCoHost {
            participant: ParticipantId(2),
            on: false,
        })
        .unwrap();
    t.settle(1_500, &mut [&mut hb]);
    t.settle(400, &mut [&mut hb]);
    assert_eq!(
        t.server.borrow().state().next.rules.difficulty,
        MatchDifficulty::Normal,
        "refused"
    );
    assert_eq!(top(&hb), "room-notice", "said: {:?}", hb.ui.layers());
    hb.key("Escape", "Escape");
    hb.run(0.5);
    assert_eq!(top(&hb), "options");
    assert_eq!(testing::value(&mut hb, &eb, "room.difficulty"), "Hard", "held");
    assert_eq!(bar(&mut hb, &eb), waits, "the bar back");
    hb.key("Escape", "Escape");
    hb.run(0.4);
    assert_eq!(top(&hb), super::options_shell::LEAVE_QUESTION, "Back asks");
}

/// Round R4 (F1, code review 4's sketch): a refusal reaching Settings
/// while the keyboard's binding is up (`Screen::holds_notices`) waits
/// until the binding is canceled, then is said: never pushed over it,
/// taking its focus and the press meant for it.
#[test]
fn a_refusal_waits_for_a_binding_to_end() {
    use ddi_room::ParticipantId;
    use ddi_room::fake::Fault;
    fresh();
    let t = Three::new(true);
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    open(&mut hb, &eb);
    testing::step(&mut hb, &eb, "room.difficulty", 1);
    // His Apply on its way, his role taken before it lands.
    t.server.borrow_mut().fault_uplink(ParticipantId(2), Fault::Delay(1_000));
    testing::press(&mut hb, &eb, APPLY, 1);
    t.server
        .borrow_mut()
        .authority(ddi_room::Command::SetCoHost {
            participant: ParticipantId(2),
            on: false,
        })
        .unwrap();
    // Meanwhile Controls, the keyboard's binding.
    for _ in 0..16 {
        if eb.state.borrow().section == "Controls" {
            break;
        }
        hb.key("Tab", "Tab");
        hb.run(0.05);
    }
    assert_eq!(eb.state.borrow().section, "Controls");
    testing::card(&mut hb, &eb, "keys");
    for _ in 0..2 {
        hb.key("Enter", "Enter");
        hb.run(0.3);
    }
    assert_eq!(top(&hb), "bind", "{:?}", hb.ui.layers());
    t.settle(1_500, &mut [&mut hb]);
    t.settle(400, &mut [&mut hb]);
    assert_eq!(top(&hb), "bind", "the binding not interrupted: {:?}", hb.ui.layers());
    // Canceled: the refusal said now.
    hb.key("Escape", "Escape");
    hb.run(0.5);
    t.settle(400, &mut [&mut hb]);
    assert_eq!(top(&hb), "room-notice", "{:?}", hb.ui.layers());
}

/// The same for a change from a later stage refused because a stage was
/// picked meanwhile (`Rejection::RulesLandLater`): the edits held, the
/// bar saying where they would land now, Back asking.
#[test]
fn an_apply_refused_on_its_answer_because_rules_land_later_keeps_the_edits() {
    use ddi_room::fake::Fault;
    use ddi_room::{
        Actor, ChartKey, Command, ContentId, ContentStatus, Loading, Millis, ParticipantId,
        SongKey,
    };
    fresh();
    let content = ContentId {
        song: SongKey::new("song-1"),
        chart: ChartKey::new("digest-1"),
    };
    let content2 = content.clone();
    let t = Three::new(true);
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    t.server.borrow_mut().rewrite(move |s| {
        let rev = s.revision;
        s.apply(
            Actor::Member(ParticipantId(1)),
            Some(rev),
            &Command::Pick { content, card: None },
            Millis(1_000),
        )
        .unwrap();
        let stage = s.upcoming_stage().unwrap();
        s.apply(
            Actor::Authority,
            None,
            &Command::SetContentStatus {
                stage,
                status: ContentStatus::Available,
                share: Some("share-1".into()),
            },
            Millis(1_000),
        )
        .unwrap();
        // Readied, then backed out of: stage 1 is where a change lands.
        let rev = s.stage(stage).unwrap().readiness_rev;
        for (who, cmd) in [
            (3, Command::ReportLoading { stage, readiness_rev: rev, loading: Loading::Loaded }),
            (3, Command::SetReady { stage, readiness_rev: rev, ready: true }),
            (1, Command::CancelStart { stage }),
        ] {
            let at = s.revision;
            s.apply(Actor::Member(ParticipantId(who)), Some(at), &cmd, Millis(1_000))
                .unwrap();
        }
    });
    t.settle(400, &mut [&mut hb]);
    open(&mut hb, &eb);
    assert_eq!(testing::value(&mut hb, &eb, "room.dest"), "From stage 1");
    testing::step(&mut hb, &eb, "room.boos", 1);
    assert_eq!(
        bar(&mut hb, &eb).as_deref(),
        Some("1 change waits · applies from stage 1")
    );
    // His Apply on its way; the host picks stage 1 again before it lands.
    t.server.borrow_mut().fault_uplink(ParticipantId(2), Fault::Delay(1_000));
    let i = super::options_room::card_index(&eb, APPLY);
    let last = (0..4).filter(|k| there(&hb, &format!("Option{i}.Button{k}"))).count() - 1;
    testing::press(&mut hb, &eb, APPLY, last);
    t.server.borrow_mut().rewrite(move |s| {
        let at = s.revision;
        let again = Command::Pick { content: content2, card: None };
        s.apply(Actor::Member(ParticipantId(1)), Some(at), &again, Millis(1_000))
            .unwrap();
    });
    t.settle(1_500, &mut [&mut hb]);
    t.settle(400, &mut [&mut hb]);
    {
        let server = t.server.borrow();
        let m = server.state().current.as_ref().expect("a match");
        assert!(!m.rules_for(m.stages[0].id).boos, "refused");
    }
    // The stage due for him first (Stay here); the notice waits for it,
    // never over a dialog (round R4), and is said once it is closed.
    assert_eq!(top(&hb), "room-stage-due", "{:?}", hb.ui.layers());
    hb.key("Escape", "Escape");
    hb.run(0.5);
    assert_eq!(top(&hb), "room-notice", "said: {:?}", hb.ui.layers());
    hb.key("Escape", "Escape");
    hb.run(0.5);
    assert_eq!(top(&hb), "options");
    assert_eq!(testing::value(&mut hb, &eb, "room.boos"), "On", "held");
    assert_eq!(
        bar(&mut hb, &eb).as_deref(),
        Some("1 change waits · applies from stage 2"),
        "the bar back, where it lands now"
    );
    hb.key("Escape", "Escape");
    hb.run(0.4);
    assert_eq!(top(&hb), super::options_shell::LEAVE_QUESTION, "Back asks");
}

/// Leaving Settings with changes not applied asks first: Stay keeps them,
/// Discard and leave throws them away.
#[test]
fn leaving_with_changes_not_applied_asks_first() {
    fresh();
    let env = env();
    let (room, mut h) = practice(&env);
    open(&mut h, &env);
    testing::step(&mut h, &env, "room.difficulty", 1);
    h.key("Escape", "Escape");
    h.run(0.4);
    assert_eq!(top(&h), super::options_shell::LEAVE_QUESTION);
    assert!(super::room_tests::has(&h, "Leave without applying?"), "{:?}", h.texts());
    h.tap(PointerKind::Mouse, "Cancel");
    h.run(0.4);
    assert_eq!(top(&h), "options");
    assert_eq!(testing::value(&mut h, &env, "room.difficulty"), "Hard");
    h.key("Escape", "Escape");
    h.run(0.4);
    h.tap(PointerKind::Mouse, "Confirm");
    h.run(0.8);
    assert_eq!(top(&h), "select");
    assert_eq!(room.borrow().state().next.rules.difficulty, MatchDifficulty::Normal);
}

/// A rule changed in a room is not the player's default; Keep as my
/// defaults copies the room's rules to When you host, which the next
/// practice room starts from.
#[test]
fn keep_as_my_defaults_copies_the_rooms_rules_and_a_new_room_starts_from_them() {
    fresh();
    let env = env();
    let (room, mut h) = practice(&env);
    open(&mut h, &env);
    testing::step(&mut h, &env, "room.difficulty", 1);
    testing::step(&mut h, &env, "room.charts", -1);
    testing::press(&mut h, &env, APPLY, 1);
    assert_eq!(room.borrow().state().next.rules.charts, Charts::AsPicked);
    let d = Settings::load().host_defaults();
    assert_eq!(
        (d.difficulty, d.charts),
        (MatchDifficulty::Normal, Charts::Adaptive),
        "the room's, not the defaults"
    );
    testing::press(&mut h, &env, KEEP, 0);
    assert_eq!(env.state.borrow().notice, "Kept as your defaults for the rooms you host.");
    let d = Settings::load().host_defaults();
    assert_eq!((d.difficulty, d.charts), (MatchDifficulty::Hard, Charts::AsPicked));
    let next = RoomClient::practice(0, 9);
    assert_eq!(next.rules().difficulty, MatchDifficulty::Hard);
    assert_eq!(next.rules().charts, Charts::AsPicked);
}

/// Battle → When you host: the whole set kept in the settings (the old
/// keys read where it has none), changed out of a room as any setting.
#[test]
fn when_you_host_keeps_the_whole_set_and_reads_the_old_keys() {
    use ddi_room::{TwitchChat, TwitchMirror};
    fresh();
    let mut s = Settings::load();
    s.room_twitch = Some(crate::state::twitch::HostTwitch {
        mirror: TwitchMirror::Off,
        chat: TwitchChat::Emotes,
    });
    s.save();
    let mut m = super::options_model::OptionsModel::new(
        Settings::load(),
        super::options_model::World::default(),
    );
    let find = |m: &super::options_model::OptionsModel, id: &str| {
        m.data()
            .sections
            .into_iter()
            .find(|s| s.id == "Multiplayer")
            .and_then(|s| s.options.into_iter().find(|o| o.id == id))
            .unwrap_or_else(|| panic!("no {id}"))
    };
    assert_eq!(find(&m, "host.twitch_bans").value(), "Off", "the old key read");
    assert_eq!(find(&m, "host.stages").value(), "4");
    assert!(!find(&m, "host.stages").changed());
    m.change("host.difficulty", 2);
    m.change("host.host_leaves", 1);
    let d = Settings::load().host_defaults();
    assert_eq!((d.difficulty, d.host_leaves), (MatchDifficulty::Hard, HostLeaves::Close));
    assert_eq!(d.twitch.map(|t| t.mirror), Some(TwitchMirror::Off), "kept in the set");
    assert!(find(&m, "host.difficulty").changed());
    assert_eq!(crate::state::twitch::host_wanted().mirror, TwitchMirror::Off);
}

/// What the room refuses is said over Settings in the room's words.
#[test]
fn a_refusal_is_said_over_this_room() {
    fresh();
    let env = env();
    let (room, mut h) = practice(&env);
    open(&mut h, &env);
    // A pick the CPUs cannot play, refused while This room shows.
    let mut data = songs_of(&["Alpha One"]);
    let song = &mut data.songs[0];
    song.charts[0].style = "dance-double".into();
    let song = song.clone();
    assert!(room.borrow_mut().pick(&song, &song.charts[0]).is_err());
    h.run(0.4);
    assert_eq!(top(&h), "room-notice", "{:?}", h.ui.layers());
    assert!(room.borrow().refusal().is_none(), "said once");
}

/// An online room made here starts from When you host, as far as it takes
/// them (round ST3: sent as its owner's first changes in its lobby).
#[test]
fn an_online_room_made_here_starts_from_the_defaults() {
    fresh();
    let mut s = Settings::load();
    let mut d = s.host_defaults();
    d.difficulty = MatchDifficulty::Hard;
    d.host_leaves = HostLeaves::Close;
    d.stages = 6;
    s.set_host_defaults(d);
    s.save();
    let t = Three::new(false);
    let online = t.alice.borrow().online_link().unwrap().online().clone();
    online.borrow_mut().set_made(
        "Room000001",
        crate::state::twitch::HOST_DEFAULT,
        Some(crate::state::twitch::HOST_DEFAULT),
    );
    t.step(400);
    t.step(400);
    let st = t.server.borrow().state().clone();
    assert_eq!(st.next.rules.difficulty, MatchDifficulty::Hard);
    assert_eq!(st.next.rules.stages, 6);
    assert_eq!(st.if_host_leaves(), HostLeaves::Close);
    // Once: Bob's (a member's) changes nothing.
    let online = t.bob.borrow().online_link().unwrap().online().clone();
    online.borrow_mut().set_made(
        "Room000001",
        crate::state::twitch::HOST_DEFAULT,
        Some(crate::state::twitch::HOST_DEFAULT),
    );
    t.step(400);
}

/// This room's numbers open their dial and its On/Off rules their two
/// tiles (round ST4); what they choose is held with the other rules until
/// Apply, as a card's minus and plus are.
#[test]
fn this_rooms_dials_and_on_off_tiles_hold_their_change_until_apply() {
    fresh();
    let env = env();
    let (room, mut h) = practice(&env);
    open(&mut h, &env);
    // Stages: its dial, a step up, kept.
    testing::card(&mut h, &env, "room.stages");
    let before = testing::value(&mut h, &env, "room.stages");
    h.key("Enter", "Enter");
    h.run(0.3);
    let d = env.state.borrow().dial.clone().expect("Stages' dial");
    assert_eq!((d.row.as_str(), d.picture.as_str()), ("room.stages", "drawn"));
    assert!(!d.sentence.is_empty());
    h.key("ArrowRight", "ArrowRight");
    h.key("Enter", "Enter");
    h.run(0.4);
    assert!(env.state.borrow().dial.is_none());
    assert_ne!(testing::value(&mut h, &env, "room.stages"), before);
    assert!(marked(&h, &env, "room.stages"));
    // Stray presses: its two tiles, On picked.
    testing::card(&mut h, &env, "room.boos");
    h.key("Enter", "Enter");
    h.run(0.3);
    let c = env.state.borrow().chooser.clone().expect("Stray presses' tiles");
    assert_eq!(c.tiles.len(), 2);
    h.key("ArrowRight", "ArrowRight");
    h.key("Enter", "Enter");
    h.run(0.4);
    assert_eq!(testing::value(&mut h, &env, "room.boos"), "On");
    // Held: nothing sent yet.
    assert!(!room.borrow().state().next.rules.boos);
    assert_eq!(
        bar(&mut h, &env).as_deref(),
        Some("2 changes wait · apply to the next match")
    );
    testing::press(&mut h, &env, APPLY, 1);
    assert!(room.borrow().state().next.rules.boos);
}

/// A room's list held at a size off the row's own (25, set by another
/// client, a bot or an older room; review 3, settings-core F3 and F4):
/// minus and plus step to the sizes shown beside it, the dial says the
/// size at each of its stops, and its minus and plus go by the character
/// as the cards' do (a German keyboard's minus is on `Slash`).
#[test]
fn a_list_size_off_the_rows_sizes_steps_and_dials_by_the_sizes_shown() {
    use ddi_room::{Actor, Command, ListRules, Millis, ParticipantId};
    fresh();
    let t = Three::new(true);
    let ea = env();
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    t.settle(400, &mut [&mut ha]);
    t.server.borrow_mut().rewrite(|s| {
        let at = s.revision;
        let rules = ListRules {
            size: 25,
            ..ListRules::default()
        };
        s.apply(Actor::Member(ParticipantId(1)), Some(at), &Command::SetSongList { rules }, Millis(1_000))
            .unwrap();
    });
    t.settle(400, &mut [&mut ha]);
    open(&mut ha, &ea);
    assert_eq!(testing::value(&mut ha, &ea, "room.list_size"), "25 songs");
    testing::step(&mut ha, &ea, "room.list_size", 1);
    t.settle(400, &mut [&mut ha]);
    assert_eq!(t.server.borrow().state().songs.rules.size, 30, "the size shown after 25");
    assert_eq!(testing::value(&mut ha, &ea, "room.list_size"), "30 songs");
    // Back to 25 by the room, then the dial over it.
    t.server.borrow_mut().rewrite(|s| {
        let at = s.revision;
        let rules = ListRules {
            size: 25,
            ..ListRules::default()
        };
        s.apply(Actor::Member(ParticipantId(1)), Some(at), &Command::SetSongList { rules }, Millis(2_000))
            .unwrap();
    });
    t.settle(400, &mut [&mut ha]);
    testing::card(&mut ha, &ea, "room.list_size");
    ha.key("Enter", "Enter");
    ha.run(0.3);
    let sentence = |ea: &Env| ea.state.borrow().dial.as_ref().expect("the dial").sentence.clone();
    assert_eq!(sentence(&ea), "The room's list holds at most 25 songs.");
    // Plus by its character on another key, then minus the same way.
    ha.key("BracketRight", "+");
    ha.run(0.1);
    assert_eq!(sentence(&ea), "The room's list holds at most 30 songs.");
    ha.key("Slash", "-");
    ha.key("Slash", "-");
    ha.run(0.1);
    assert_eq!(sentence(&ea), "The room's list holds at most 20 songs.");
    // The last stop: the largest size, never past the table.
    for _ in 0..12 {
        ha.key("NumpadAdd", "+");
    }
    ha.run(0.1);
    assert_eq!(sentence(&ea), "The room's list holds at most 100 songs.");
    ha.key("Escape", "Escape");
    ha.run(0.3);
}

/// A stage's own rule and Stages changed for the next match before it
/// starts (in the lobby, where every change is the next match's), the
/// match then started by a pick with the changes not applied (review 3,
/// settings-core, its suspicion; round RHC): the cards go on showing the
/// changes counted under the bar where they apply now (the next match:
/// Stages only a new match takes), never the stage's rules with a change
/// hidden and still counted, the line saying so and offering Apply and
/// restart to who may restart.
#[test]
fn a_change_waiting_as_a_match_starts_stays_shown_where_it_applies() {
    fresh();
    let env = env();
    let (room, mut h) = practice(&env);
    open(&mut h, &env);
    let before = testing::value(&mut h, &env, "room.difficulty");
    testing::step(&mut h, &env, "room.difficulty", 1);
    testing::step(&mut h, &env, "room.stages", 1);
    let changed = testing::value(&mut h, &env, "room.difficulty");
    assert_ne!(changed, before);
    assert_eq!(bar(&mut h, &env).as_deref(), Some("2 changes wait · apply to the next match"));
    let data = songs_of(&["Alpha One"]);
    let song = data.songs[0].clone();
    room.borrow_mut().pick(&song, &song.charts[0]).unwrap();
    h.run(0.5);
    assert!(room.borrow().state().phase.kind().match_running());
    assert_eq!(testing::value(&mut h, &env, "room.difficulty"), changed, "the change shown");
    assert!(marked(&h, &env, "room.difficulty"));
    assert_eq!(testing::value(&mut h, &env, "room.dest"), "Next match");
    assert_eq!(bar(&mut h, &env).as_deref(), Some("2 changes wait · apply to the next match"));
    assert_eq!(
        line(&mut h, &env).as_deref(),
        Some(
            "The match started before you applied these changes. They now apply to the next match, or to this one with Apply and restart."
        )
    );
    // Apply (the stage due for the player told first, Stay here): the
    // next match's, nothing refused.
    back_to_settings(&mut h);
    apply(&mut h, &env);
    assert_eq!(room.borrow().state().next.rules.difficulty, MatchDifficulty::Hard);
    assert_eq!(room.borrow().state().next.rules.stages, 5);
    assert_eq!(bar(&mut h, &env), None);
}

/// A card of actions read and never opened (the audience's, for who may
/// not close it) presses nothing even where its actions' panel was open
/// as it became read only (review 3, settings-core, its suspicion): the
/// panel's pick, told to Settings, is taken as the card's press would
/// be, and a locked card's is none.
#[test]
fn a_locked_cards_actions_press_nothing() {
    fresh();
    let policy = ddi_room::RoomPolicy::default().with_live().with_audience();
    let t = Three::over(move |s| s.policy = policy, true);
    let (ea, ec) = (env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hc]);
    open(&mut hc, &ec);
    assert!(testing::has(&ec, "room.audience"), "{:?}", ec.state.borrow().option_rows);
    look(&t.carol);
    assert!(locked(&ec, "room.audience"));
    let open_before = t.alice.borrow().audience();
    hc.ui.broadcast(
        crate::message::Message::new(super::options::THINGS_PRESS)
            .with("id", crate::message::Param::Str("room.audience".into()))
            .with("button", crate::message::Param::Int(0)),
    );
    t.settle(400, &mut [&mut ha, &mut hc]);
    assert!(t.carol.borrow().refusal().is_none(), "nothing asked of the room");
    assert_eq!(t.alice.borrow().audience(), open_before);
}

/// Decision 27 of 2026-12-08, pinned: no default When you host can save
/// is refused by a room made today (`RoomClient::start_from_defaults`
/// sends them as its owner's first changes and says nothing of a
/// refusal). Each value of each default, alone and all at their far ends
/// together, in an online room that plays live and in one that does not:
/// the room takes them as `RoomClient::host_rules` makes them, its
/// settings as they are, and no refusal is left. A default that a room
/// refused would need its rules sent one at a time and a line saying
/// which was not taken; none can be today.
#[test]
fn a_new_room_takes_every_default_when_you_host_can_save() {
    use crate::state::hosting::HostDefaults;
    use ddi_room::songs::{ListRules, MAX_SONGS, WhenFull, WhoAdds};
    use ddi_room::{AtEasiest, AttacksAtOnce, Repeats, ShocksPerAttack, SongChoice};
    let one = |f: fn(&mut HostDefaults)| -> HostDefaults {
        let mut d = HostDefaults::default();
        f(&mut d);
        d
    };
    let mut cases: Vec<(&str, HostDefaults)> = vec![
        ("default", HostDefaults::default()),
        ("one stage", one(|d| d.stages = 1)),
        ("most stages", one(|d| d.stages = u16::MAX)),
        ("open-ended", one(|d| d.open_ended = true)),
        ("easy", one(|d| d.difficulty = MatchDifficulty::Easy)),
        ("hard", one(|d| d.difficulty = MatchDifficulty::Hard)),
        ("boos", one(|d| d.boos = true)),
        ("no joining", one(|d| d.mid_match = false)),
        ("adaptive", one(|d| d.charts = Charts::Adaptive)),
        ("as picked", one(|d| d.charts = Charts::AsPicked)),
        ("out", one(|d| d.life_out = AtEasiest::Out)),
        ("attacks", one(|d| d.attacks = true)),
        ("no attacks", one(|d| d.attacks = false)),
        ("one at once", one(|d| d.at_once = AttacksAtOnce::One)),
        ("no limit", one(|d| d.at_once = AttacksAtOnce::NoLimit)),
        ("two shocks", one(|d| d.shocks = ShocksPerAttack::Two)),
        ("eight shocks", one(|d| d.shocks = ShocksPerAttack::Eight)),
        ("mild", one(|d| d.points = PointsBias::Mild)),
        ("group", one(|d| d.choice = SongChoice::Group)),
        ("not in a row", one(|d| {
            d.choice = SongChoice::Group;
            d.repeats = Repeats::NotInARow;
        })),
        ("not in a match", one(|d| {
            d.choice = SongChoice::Group;
            d.repeats = Repeats::NotInAMatch;
        })),
        ("close", one(|d| d.host_leaves = HostLeaves::Close)),
        ("everyone adds", one(|d| d.who_adds = WhoAdds::Everyone)),
        ("one song", one(|d| d.list = ListRules { size: 1, when_full: WhenFull::Refuse })),
        ("most songs", one(|d| d.list = ListRules { size: MAX_SONGS, when_full: WhenFull::RemoveOldest })),
    ];
    let far = HostDefaults {
        stages: u16::MAX,
        open_ended: true,
        difficulty: MatchDifficulty::Hard,
        boos: true,
        mid_match: true,
        charts: Charts::Adaptive,
        life_out: AtEasiest::Out,
        attacks: true,
        at_once: AttacksAtOnce::NoLimit,
        shocks: ShocksPerAttack::Eight,
        points: PointsBias::Mild,
        choice: SongChoice::Group,
        repeats: Repeats::NotInAMatch,
        host_leaves: HostLeaves::Close,
        who_adds: WhoAdds::Everyone,
        list: ListRules {
            size: 1,
            when_full: WhenFull::Refuse,
        },
        ..HostDefaults::default()
    };
    cases.push(("far ends", far));
    for live in [false, true] {
        for (what, d) in &cases {
            fresh();
            let mut s = Settings::load();
            s.set_host_defaults(d.clone());
            s.save();
            let t = Three::over(
                |st| {
                    if live {
                        st.policy = st.policy.clone().with_live();
                        st.next.rules = ddi_room::MatchRules::hosted_for(&st.policy);
                    }
                },
                false,
            );
            let online = t.alice.borrow().online_link().unwrap().online().clone();
            online.borrow_mut().set_made(
                "Room000001",
                crate::state::twitch::HOST_DEFAULT,
                Some(crate::state::twitch::HOST_DEFAULT),
            );
            t.step(400);
            t.step(400);
            t.step(400);
            let case = format!("{what}, live {live}");
            assert_eq!(t.alice.borrow().refusal(), None, "{case}");
            let want = t.alice.borrow().host_rules(d);
            let st = t.server.borrow().state().clone();
            assert_eq!(st.next.rules, want, "{case}");
            assert_eq!(st.if_host_leaves(), d.host_leaves, "{case}");
            assert_eq!(st.songs.who_adds, d.who_adds, "{case}");
            assert_eq!(st.songs.rules, d.list, "{case}");
        }
    }
}
