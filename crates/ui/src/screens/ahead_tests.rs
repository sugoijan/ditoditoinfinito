//! Round PA2: Settings' pictures are drawn ahead on every screen that
//! waits on the player, by one rule rather than a list of screens
//! (`Ui::ahead`, `Screen::waiting`; the maintainer's decision of
//! 2026-12-10), and never during gameplay.

use std::rc::Rc;

use ddi_platform::storage::{self, MemoryStore};

use super::test_kit::{env, harness};
use super::{Env, sample};
use crate::Ahead;
use crate::testing::Harness;

/// A harness over `screen` after `seconds` at rest.
fn rested(h: &mut Harness, seconds: f32) -> Ahead {
    h.run(seconds);
    h.ui.ahead()
}

fn fresh() -> Env {
    storage::install(Rc::new(MemoryStore::default()));
    env()
}

/// The start menu, song select, the results once their grade landed, and
/// the battle screens the maintainer named (the multiplayer home, Join
/// room, an invite's page, the sign-in dialog, CPU practice's and an
/// online room's song select, the audience's page): each open at rest,
/// none listed anywhere.
#[test]
fn every_screen_that_waits_on_the_player_draws_ahead_at_rest() {
    use super::audience::AudienceScreen;
    use super::online::{OnlinePage, OnlineScreen};
    use super::online_home::{Home, SignInDialog};
    use crate::state::online::tests::{INVITE, ME, err, ok, rig};
    use crate::state::online::{Dest, Platform};
    let env = fresh();
    let quiet = || -> super::online::OnlineShell { Rc::new(|_, _| {}) };
    let mut walked = Vec::new();
    let mut check = |what: &str, h: &mut Harness| {
        let top =
            h.ui.layers()
                .last()
                .map(|l| l.name.clone())
                .unwrap_or_default();
        assert_eq!(rested(h, 2.5), Ahead::Open, "{what} ({top}) at rest");
        walked.push(what.to_string());
    };
    for desktop in [false, true] {
        let mut h = harness();
        h.push(sample::start_screen(&env, desktop));
        check("the start menu", &mut h);
    }
    let mut h = harness();
    h.push(sample::select_screen(&env, None));
    check("song select", &mut h);
    let mut h = harness();
    h.push(sample::multiplayer_screen(&env));
    check("the multiplayer home", &mut h);
    let r = rig(Platform::Web, Box::new(|_| err(401, "signed_out")));
    let mut h = harness();
    h.push(OnlineScreen::new(
        env.clone(),
        r.online.clone(),
        OnlinePage::JoinLink,
        quiet(),
    ));
    check("Join room", &mut h);
    let preview = ok(
        r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"open","members":2}"#,
    );
    let p = std::cell::RefCell::new(preview);
    let r = rig(
        Platform::Web,
        Box::new(move |req| match req.path.as_str() {
            "/me" => ok(ME),
            _ => p.borrow_mut().take(),
        }),
    );
    let mut h = harness();
    h.push(OnlineScreen::new(
        env.clone(),
        r.online.clone(),
        OnlinePage::Invite(INVITE.into()),
        quiet(),
    ));
    check("an invite's page", &mut h);
    let attempt = r#"{"attempt_id":"a1","poll_secret":"s1","open_url":"u","user_code":"ABC234","expires_at_ms":9}"#;
    let r = rig(
        Platform::Desktop,
        Box::new(move |req| match req.path.as_str() {
            "/auth/attempts" => ok(attempt),
            "/me" => err(401, "signed_out"),
            _ => None,
        }),
    );
    r.online.borrow_mut().connect_twitch(Dest::Home, "chat");
    let mut h = harness();
    h.push(Home::new(env.clone(), r.online.clone(), quiet()));
    h.push(SignInDialog::connecting(
        env.clone(),
        r.online.clone(),
        Dest::Home,
        "chat",
        None,
    ));
    r.online.borrow_mut().poll(1);
    check("the sign-in dialog", &mut h);
    // CPU practice's song select.
    let practice = crate::state::room::RoomClient::shared(0, 1);
    let mut h = harness();
    h.push(sample::room_screen(&env, practice));
    check("CPU practice's song select", &mut h);
    // An online room's song select and the audience's page, over the
    // fake room.
    {
        use crate::state::audience::tests::{AUDIENCE_LINK, arrive, room, run};
        use crate::state::online::tests::room::{client, person};
        use ddi_room::{ManualClock, RoomPolicy};
        let clock = ManualClock::new(5_000);
        let server = room(&clock, RoomPolicy::default().with_live().with_audience());
        let alice = Rc::new(std::cell::RefCell::new(client(
            &server,
            person(&server, "alice"),
            "alice",
            5_000,
        )));
        let carol = Rc::new(std::cell::RefCell::new(
            arrive(&server, "carol", AUDIENCE_LINK, 5_000).unwrap(),
        ));
        run(
            &clock,
            &server,
            &mut [&mut alice.borrow_mut()],
            &mut [&mut carol.borrow_mut()],
            6_000,
        );
        let mut ha = harness();
        ha.push(sample::room_screen(&env, alice.clone()));
        check("an online room's song select", &mut ha);
        let mut hc = harness();
        hc.push(AudienceScreen::new(
            env.clone(),
            carol.clone(),
            Rc::new(|_, _| {}),
        ));
        check("the audience's page", &mut hc);
    }
    // The results, once their grade has landed: not before.
    let mut h = harness();
    h.push(sample::results_screen(&env));
    h.frame(1.0 / 60.0);
    assert_ne!(h.ui.ahead(), Ahead::Open, "the results' grade on its way");
    let mut waited = 0.0;
    while h.ui.ahead() != Ahead::Open {
        assert!(waited < 30.0, "the results never opened");
        h.run(0.25);
        waited += 0.25;
    }
    walked.push("the results".into());
    assert_eq!(walked.len(), 11, "{walked:?}");
}

/// A play's prompt (its loading and countdown) is gameplay, with a
/// chooser of its own over it too; it never opens, whatever the idle.
#[test]
fn a_plays_prompt_is_gameplay() {
    use super::prompt::PromptStep;
    let env = fresh();
    for step in [PromptStep::Ready, PromptStep::Loading] {
        let mut h = harness();
        h.push(sample::select_screen(&env, None));
        h.push(sample::prompt_screen(&env, step.clone()));
        assert_eq!(h.ui.ahead(), Ahead::Play, "{step:?} at once");
        assert_eq!(rested(&mut h, 3.0), Ahead::Play, "{step:?} at rest");
    }
}

/// A screen or a dialog that comes without an input (a notice, a room's
/// stage due) gets the idle second from its coming, as an input would:
/// nothing is drawn ahead on its first frames, even where its entrance
/// is instant (reduced motion).
#[test]
fn a_screen_coming_without_input_waits_its_second() {
    for reduced in [false, true] {
        let env = fresh();
        if reduced {
            env.follow_motion(crate::state::settings::ReducedMotion::On, false);
        }
        let mut h = harness();
        h.push(sample::start_screen(&env, true));
        assert_eq!(rested(&mut h, 2.5), Ahead::Open);
        let dialog =
            super::dialog::ConfirmDialog::new(env.clone(), "Title", "Body", "Yes", Rc::new(|_| {}));
        assert!(h.ui.push_dialog(dialog));
        assert_ne!(
            h.ui.ahead(),
            Ahead::Open,
            "reduced {reduced}: the dialog's first frame"
        );
        h.frame(1.0 / 60.0);
        assert_ne!(h.ui.ahead(), Ahead::Open, "reduced {reduced}: its next");
        h.run(0.8);
        assert_ne!(
            h.ui.ahead(),
            Ahead::Open,
            "reduced {reduced}: within its second"
        );
        // A dialog waits on the player too: open once it rests.
        assert_eq!(
            rested(&mut h, 1.5),
            Ahead::Open,
            "reduced {reduced}: under the dialog at rest"
        );
        // Gone: the screen under it rests a second again.
        h.key("Escape", "Escape");
        assert_ne!(
            rested(&mut h, 0.1),
            Ahead::Open,
            "reduced {reduced}: as it goes"
        );
        assert_eq!(
            rested(&mut h, 2.0),
            Ahead::Open,
            "reduced {reduced}: back at rest"
        );
    }
}
