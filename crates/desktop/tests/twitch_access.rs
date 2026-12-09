//! Settings' Twitch access (round PC, proved through the app in round
//! PB): the desktop app opened straight on Settings (`--screen settings`,
//! `Shell::named("options")`), nothing online visited first, knows the
//! sign-in this device holds (its `online-session` file) by asking the
//! server once, the card in General and its copy in Battle following the
//! answer: signed in with the login and what it grants; the server not
//! answering (Try again, which asks once more); a 401 (signed out, the
//! session's file deleted, as `Online::note_problem` does); no session
//! file (signed out, nothing asked).
//!
//! The server is a fake on a loopback port of this process (TESTING ONLY:
//! `/api/me` alone, every request recorded); never the real one, never
//! Twitch. The session in the file is made up here, under a home of the
//! test's own (`DDI_HOME`). Each case runs on a thread of its own, so
//! the run's online state (thread-local) starts afresh. No window, no
//! sound, no GPU: the UI is stepped, never drawn.

mod common;

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ddi_desktop::shell::Shell;

/// The made-up session the file holds.
const SESSION: &str = "made-up-session-for-tests";

/// How the fake answers a `/me`.
#[derive(Clone, Debug)]
enum Reply {
    /// Signed in as `carol`, her Twitch access granting `features`.
    SignedIn(&'static [&'static str]),
    /// 401: the session is not one the server knows.
    Unauthorized,
    /// The connection closed with no answer at all.
    Nothing,
}

#[derive(Default)]
struct State {
    /// The answers to give, in order (`Nothing` once they run out).
    replies: VecDeque<Reply>,
    /// Answers wait while held (a test seeing "Checking…" first).
    held: bool,
    /// Each request as read: `GET /api/me Bearer …`.
    seen: Vec<String>,
}

#[derive(Clone)]
struct FakeMe {
    base: String,
    state: Arc<Mutex<State>>,
}

impl FakeMe {
    fn start() -> FakeMe {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let base = format!("http://{}/api", listener.local_addr().unwrap());
        let state: Arc<Mutex<State>> = Arc::default();
        let s = state.clone();
        std::thread::Builder::new()
            .name("fake-me".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let s = s.clone();
                    std::thread::spawn(move || {
                        let _ = serve(stream, &s);
                    });
                }
            })
            .unwrap();
        FakeMe { base, state }
    }

    /// The next case: these answers, held or not; nothing seen yet.
    fn expect(&self, replies: &[Reply], held: bool) {
        let mut st = self.state.lock().unwrap();
        st.replies = replies.iter().cloned().collect();
        st.held = held;
        st.seen.clear();
    }

    fn release(&self) {
        self.state.lock().unwrap().held = false;
    }

    fn seen(&self) -> Vec<String> {
        self.state.lock().unwrap().seen.clone()
    }
}

fn serve(stream: TcpStream, state: &Mutex<State>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut out = stream;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let mut parts = line.split_whitespace();
        let (method, path) = (
            parts.next().unwrap_or_default().to_string(),
            parts.next().unwrap_or_default().to_string(),
        );
        let (mut length, mut auth) = (0usize, String::new());
        loop {
            let mut h = String::new();
            reader.read_line(&mut h)?;
            let h = h.trim_end();
            if h.is_empty() {
                break;
            }
            if let Some((name, value)) = h.split_once(':') {
                match name.trim().to_ascii_lowercase().as_str() {
                    "content-length" => length = value.trim().parse().unwrap_or(0),
                    "authorization" => auth = value.trim().to_string(),
                    _ => {}
                }
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let reply = {
            let mut st = state.lock().unwrap();
            st.seen.push(format!("{method} {path} {auth}"));
            st.replies.pop_front().unwrap_or(Reply::Nothing)
        };
        // Held until the test lets the answers go.
        while state.lock().unwrap().held {
            std::thread::sleep(Duration::from_millis(2));
        }
        let (status, answer) = match (path.as_str(), reply) {
            ("/api/me", Reply::SignedIn(features)) => (
                200,
                serde_json::json!({
                    "player_id": "dev:carol",
                    "login": "carol",
                    "display_name": "Carol",
                    "admin": false,
                    "expires_at_ms": 1,
                    "twitch": { "features": features, "login": "carol" },
                })
                .to_string(),
            ),
            ("/api/me", Reply::Unauthorized) => (401, r#"{"error":"signed_out"}"#.to_string()),
            ("/api/me", Reply::Nothing) => return Ok(()),
            _ => (404, "{}".to_string()),
        };
        write!(
            out,
            "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nContent-Type: application/json\r\n\r\n{answer}",
            answer.len()
        )?;
        out.flush()?;
    }
}

/// The session's file, where the app keeps it in this run's home.
fn session_file() -> PathBuf {
    ddi_desktop::paths::config_dir()
        .expect("the test's home")
        .join("online-session")
}

/// What one case saw.
struct Case {
    shell: Shell,
    /// The home's tile the focus is on (the section last left).
    tile: Option<usize>,
}

impl Case {
    /// The app opened straight on Settings, as `--screen settings` opens it.
    fn open() -> Case {
        let mut shell = Shell::named("options");
        common::ui::resize(&mut shell.ui, [1280, 720]);
        shell.ui.update(1.0 / 60.0);
        Case { shell, tile: None }
    }

    fn env(&self) -> ddi_ui::screens::Env {
        self.shell.theme.as_ref().expect("the theme").0.clone()
    }

    /// What the screens say now.
    fn st(&self) -> ddi_ui::screens::ThemeState {
        self.env().state.borrow().clone()
    }

    /// Frames (and a moment for the answer's thread) until `done` holds.
    fn until(&mut self, what: &str, done: impl Fn(&Case) -> bool) {
        for _ in 0..5000 {
            if done(self) {
                return;
            }
            self.shell.ui.update(1.0 / 60.0);
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("{what}: never ({:?})", self.card());
    }

    /// Settings' section `id` opened from its home (Back to the home
    /// first where a section shows; the sections opened in their order).
    fn section(&mut self, id: &str) {
        if self.st().options_view == "section" {
            common::ui::key(&mut self.shell.ui, "Escape", "Escape");
            self.until("the home", |c| {
                c.st().options_view == "home"
            });
        }
        let ids = self.st().option_sections.clone();
        let i = ids.iter().position(|s| s == id).expect("the section");
        let tabs = match self.tile {
            None => i,
            Some(j) => i.checked_sub(j).expect("sections in their order"),
        };
        for _ in 0..tabs {
            common::ui::key(&mut self.shell.ui, "Tab", "Tab");
        }
        common::ui::frames(&mut self.shell.ui, 0.05);
        common::ui::key(&mut self.shell.ui, "Enter", "Enter");
        self.until("the section", |c| {
            let st = c.st();
            st.options_view == "section" && st.section == id
        });
        self.tile = Some(i);
    }

    /// The Twitch access card as shown: its note and its buttons' words.
    fn card(&self) -> Option<(String, Vec<String>)> {
        let st = self.st();
        let i = st.option_rows.iter().position(|r| r == "twitch")?;
        let name = format!("Option{i}");
        let note = self
            .shell
            .ui
            .actor(&format!("{name}.Note"))
            .map(texts)
            .unwrap_or_default()
            .join("");
        let buttons = (0..4)
            .filter_map(|j| self.shell.ui.actor(&format!("{name}.Button{j}")))
            .map(|b| texts(b).join(""))
            .collect();
        Some((note, buttons))
    }

    fn note(&self) -> String {
        self.card().map(|c| c.0).unwrap_or_default()
    }

    /// The focus along the cards to the Twitch access card, then Enter:
    /// its one button pressed.
    fn press(&mut self) {
        for _ in 0..400 {
            let (here, at) = {
                let st = self.st();
                let at = st.option_rows.iter().position(|r| r == "twitch");
                (st.option_rows.iter().position(|r| *r == st.option_id), at)
            };
            let at = at.expect("the card");
            if here == Some(at) {
                common::ui::key(&mut self.shell.ui, "Enter", "Enter");
                self.shell.ui.update(1.0 / 60.0);
                return;
            }
            let k = if here.unwrap_or(0) < at {
                "ArrowRight"
            } else {
                "ArrowLeft"
            };
            common::ui::key(&mut self.shell.ui, k, k);
            self.shell.ui.update(1.0 / 60.0);
        }
        panic!("never reached the card");
    }
}

/// Every text under `a`.
fn texts(a: &ddi_actor::Actor) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(a: &ddi_actor::Actor, out: &mut Vec<String>) {
        match &a.kind {
            ddi_actor::Kind::Text(t) => out.push(t.text().to_string()),
            ddi_actor::Kind::Frame(children) => children.iter().for_each(|c| walk(c, out)),
            _ => {}
        }
    }
    walk(a, &mut out);
    out
}

/// `f` on a thread of its own (a fresh online state), its panic passed on.
fn on_own_thread(f: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::spawn(f).join() {
        std::panic::resume_unwind(e);
    }
}

/// The settings a new player has, in a store of the thread's own.
fn fresh_settings() {
    ddi_platform::storage::install(std::rc::Rc::new(
        ddi_platform::storage::MemoryStore::default(),
    ));
}

#[test]
fn settings_knows_the_sign_in_without_visiting_anything_online() {
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let fake = FakeMe::start();
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("twitch-access-{}", std::process::id()));
    // SAFETY: set before any thread of this test reads the environment.
    unsafe {
        std::env::set_var("DDI_HOME", &home);
        std::env::set_var("DDI_API_URL", &fake.base);
    }
    let file = session_file();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let me = format!("GET /api/me Bearer {SESSION}");

    // Signed in: "Checking…" while the server is asked (once), then the
    // login and what it grants, in General and in Battle's copy.
    std::fs::write(&file, SESSION).unwrap();
    fake.expect(&[Reply::SignedIn(&["bans", "chat"])], true);
    let f = fake.clone();
    let me2 = me.clone();
    on_own_thread(move || {
        fresh_settings();
        let mut c = Case::open();
        c.section("Multiplayer");
        assert_eq!(
            c.card(),
            Some(("Checking…".to_string(), vec![])),
            "Battle's copy"
        );
        c.until("asked", |_| f.seen().len() == 1);
        f.release();
        c.until("signed in", |c| c.note().starts_with("carol"));
        let (note, buttons) = c.card().unwrap();
        println!("signed in, Battle: {note:?} {buttons:?}");
        assert!(note.starts_with("carol: "), "{note}");
        assert_eq!(buttons, ["Disconnect"]);
        c.section("General");
        println!("signed in, General: {:?}", c.card());
        assert_eq!(c.card(), Some((note, buttons)));
        assert_eq!(f.seen(), [me2], "asked once");
    });
    assert!(file.is_file(), "the session kept");

    // The server not answering: said so with Try again, which asks once
    // more (and this time it answers).
    fake.expect(&[Reply::Nothing, Reply::SignedIn(&["chat"])], false);
    let f = fake.clone();
    let me2 = me.clone();
    on_own_thread(move || {
        fresh_settings();
        let mut c = Case::open();
        c.section("General");
        c.until("unreachable", |c| c.note().starts_with("Couldn’t check"));
        let (note, buttons) = c.card().unwrap();
        println!("unreachable: {note:?} {buttons:?}");
        assert_eq!(buttons, ["Try again"]);
        assert_eq!(f.seen().len(), 1, "{:?}", f.seen());
        c.press();
        c.until("asked again", |_| f.seen().len() == 2);
        c.until("signed in", |c| c.note().starts_with("carol"));
        assert_eq!(f.seen(), [me2.clone(), me2], "asked twice");
    });

    // A 401: signed out, the session's file deleted.
    std::fs::write(&file, SESSION).unwrap();
    fake.expect(&[Reply::Unauthorized], false);
    let f = fake.clone();
    let me2 = me.clone();
    on_own_thread(move || {
        fresh_settings();
        let mut c = Case::open();
        c.section("General");
        c.until("signed out", |c| c.note() == "Nothing connected");
        println!("401: {:?}", c.card());
        assert_eq!(c.card().unwrap().1, Vec::<String>::new());
        assert_eq!(f.seen(), [me2], "asked once");
    });
    assert!(!file.exists(), "a 401 deletes the session's file");

    // No session file: signed out, nothing asked.
    fake.expect(&[], false);
    let f = fake.clone();
    on_own_thread(move || {
        fresh_settings();
        let mut c = Case::open();
        c.section("Multiplayer");
        assert_eq!(c.card(), Some(("Nothing connected".to_string(), vec![])));
        c.section("General");
        assert_eq!(c.card(), Some(("Nothing connected".to_string(), vec![])));
        common::ui::frames(&mut c.shell.ui, 0.5);
        assert!(f.seen().is_empty(), "{:?}", f.seen());
    });
    let _ = std::fs::remove_dir_all(&home);
}
