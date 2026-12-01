//! CPUs in an online room (`ddi_room::live::cpus`, `online-cpus-v0`,
//! 2026-11-13) on its screens, drawn offscreen on this machine's GPU in
//! the game's theme over the room model's fake room (`common::online`: no
//! network, no sign-in). Without a GPU adapter (CI) only the
//! pictures (and a play's prompt, which readies its skin on one) are
//! skipped: the rest is checked all the same.
//!
//! The pictures: the owner's Rules pop-up in a room that plays live with
//! the roster's rows (Add CPU, Add random, each CPU's stars and its
//! remove), then the room's song select as the owner and a member see it
//! with the CPUs among the players (stars, never Bot), wide and on a
//! phone, in English and Japanese. `DDI_OFFSCREEN_PPM=<dir>` keeps them.

mod common;
use std::rc::Rc;

use ddi_room::fake::FakeServer;
use ddi_room::{Identity, Intent, ManualClock, RoomPolicy};
use common::online::{ROOM, Scene, Songs, drawn, keep, library, person};
use common::ui::tap;

/// Settings → This room's CPU opponents (round ST3; the Rules pop-up's
/// rows before): This room by the room's key R, then its CPU card's
/// button, the roster's dialog.
fn open_roster(ui: &mut ddi_ui::Ui, env: &ddi_ui::screens::Env) {
    common::ui::key(ui, "KeyR", "r");
    common::ui::frames(ui, 0.8);
    let i = env
        .state
        .borrow()
        .option_rows
        .iter()
        .position(|r| r == ddi_ui::screens::options_room::CPUS)
        .expect("the CPU opponents' card");
    tap(ui, &format!("Option{i}.Button0"), 0.6);
}

/// The bar's Apply (its last button), then back to the room.
fn apply(ui: &mut ddi_ui::Ui, env: &ddi_ui::screens::Env) {
    let i = env
        .state
        .borrow()
        .option_rows
        .iter()
        .position(|r| r == ddi_ui::screens::options_room::APPLY)
        .expect("the bar");
    let last = (0..4).filter(|k| ui.actor(&format!("Option{i}.Button{k}")).is_some()).count() - 1;
    tap(ui, &format!("Option{i}.Button{last}"), 0.6);
    common::ui::key(ui, "Escape", "Escape");
    common::ui::frames(ui, 0.8);
}

#[test]
fn an_online_rooms_cpus_on_its_rules_and_its_players() {
    let mut pictures = common::gpu::Pictures::new();
    for (size, lang) in [
        ([1280u32, 720u32], "en"),
        ([1280, 720], "ja"),
        ([844, 390], "en"),
    ] {
        assert!(ddi_l10n::set_language(lang));
        let css = [size[0] as f32, size[1] as f32];
        let clock = ManualClock::new(1_000);
        let server = FakeServer::hosted(
            ROOM,
            Identity::new("dev:alice"),
            "alice",
            RoomPolicy::default().with_live(),
            clock.clone(),
        )
        .shared();
        server
            .borrow_mut()
            .join(Identity::new("dev:bob"), "bob", Intent::Play)
            .unwrap();
        let (a, b) = (library(0, 0x1000), library(9, 0x9000));
        let all: Songs = Rc::new(a.songs.iter().chain(&b.songs).cloned().collect());
        let mut scene = Scene {
            clock,
            server: server.clone(),
            people: vec![
                person(&server, "alice", a, &all, css),
                person(&server, "bob", b, &all, css),
            ],
        };
        scene.run(2.0);
        assert!(scene.people[0].room.borrow().cpus_offered());
        // A frame drawn first: the footer's links are placed from their
        // measured text as a frame is drawn (Rules is one since follow-up
        // round F), so their boxes are where a person would tap.
        let _ = pictures.draw(&mut scene.people[0].ui, size);
        {
            let p = &mut scene.people[0];
            open_roster(&mut p.ui, &p.env);
        }
        assert!(scene.people[0].ui.actor("AddRandom").is_some(), "the roster's rows");
        for _ in 0..3 {
            tap(&mut scene.people[0].ui, "AddRandom", 0.3);
        }
        if let Some(pixels) = pictures.draw(&mut scene.people[0].ui, size) {
            keep("cpus-rules", size, lang, &pixels);
            assert!(drawn(&pixels, size, [0.3, 0.3, 0.7, 0.7]));
        }
        assert!(scene.people[0].ui.actor("Cpu2.Stars").is_some(), "three CPUs as stars");
        tap(&mut scene.people[0].ui, "Done", 0.6);
        {
            let p = &mut scene.people[0];
            apply(&mut p.ui, &p.env);
        }
        scene.run(2.0);
        let roster = server.borrow().state().next.rules.cpu.roster.clone();
        assert_eq!(roster.len(), 3);
        for (who, name) in [(0, "cpus-players-host"), (1, "cpus-players-member")] {
            if let Some(pixels) = pictures.draw(&mut scene.people[who].ui, size) {
                keep(name, size, lang, &pixels);
            }
            // The CPUs among the players, with their levels (stars),
            // never bots.
            let view = scene.people[who].env.state.borrow().room.clone().unwrap();
            let cpus: Vec<_> = view.members.iter().filter(|m| m.cpu).collect();
            assert_eq!(cpus.len(), 3, "{:?}", view.members);
            assert!(cpus.iter().all(|m| m.level.is_some() && !m.bot && m.at_start));
            assert_eq!(cpus[0].name, roster[0].name.clone().unwrap());
        }
    }
    assert!(ddi_l10n::set_language("en"));
}
