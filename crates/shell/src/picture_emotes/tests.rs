//! The pictures' emotes over a fake shell: what is asked of whom and
//! when, what shows, and the bounds. No clock: each answer given when the
//! test says, each frame a `pump`.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use ddi_chat::picture::{Entry, Kind};

fn fixture(name: &str) -> String {
    let path = format!("{}/../chat/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn set_text(p: Provider) -> String {
    fixture(match p {
        Provider::Twitch => "twitch-global.json",
        Provider::SevenTv => "demo-7tv-global.json",
        Provider::Bttv => "demo-bttv-global.json",
        _ => "demo-ffz-global.json",
    })
}

/// What the fake shell was asked and how it answers.
#[derive(Default)]
pub(crate) struct Log {
    pub(crate) setup: Option<Setup>,
    pub(crate) index: Option<Index>,
    pub(crate) index_asked: usize,
    pub(crate) reads: Vec<SetRead>,
    pub(crate) fetches: Vec<Fetch>,
    /// Answer the providers (else every read and fetch fails: offline).
    pub(crate) online: bool,
    /// Hold every answer until let go.
    pub(crate) hold: bool,
    pub(crate) held: Vec<Back>,
    /// An animated image's frames.
    pub(crate) frames: usize,
}

struct Fake(Rc<RefCell<Log>>);

impl Io for Fake {
    fn setup(&mut self) -> Setup {
        self.0.borrow().setup.clone().expect("a setup")
    }
    fn base(&self) -> String {
        "emotes/".into()
    }
    fn index(&mut self) {
        let mut l = self.0.borrow_mut();
        l.index_asked += 1;
        let index = l.index.clone();
        l.held.push(Back::Index(index));
    }
    fn read(&mut self, read: &SetRead) {
        let mut l = self.0.borrow_mut();
        l.reads.push(read.clone());
        let answer = if l.online { Ok(set_text(read.provider)) } else { Err("offline".to_string()) };
        let bytes = answer.as_ref().map_or(0, String::len);
        l.held.push(Back::Set {
            provider: read.provider,
            via: read.via,
            answer,
            bytes,
        });
    }
    fn fetch(&mut self, fetch: &Fetch) {
        let mut l = self.0.borrow_mut();
        l.fetches.push(fetch.clone());
        let ours = fetch.emote.provider == Provider::Test;
        let decoded = (ours || l.online).then(|| {
            let n = if fetch.emote.animated { l.frames.max(2) } else { 1 };
            Decoded {
                size: [64, 64],
                rgba: vec![200; 64 * 64 * 4 * n],
                durations: vec![50; n],
            }
        });
        l.held.push(Back::Image {
            fetch: fetch.clone(),
            decoded,
            bytes: 1000,
        });
    }
    fn take(&mut self) -> Vec<Back> {
        let mut l = self.0.borrow_mut();
        if l.hold {
            return Vec::new();
        }
        std::mem::take(&mut l.held)
    }
}

fn emoji_index() -> Index {
    Index {
        emotes: ["emoji_u1f602.png", "emoji_u1f525.png", "emoji_u2764.png"]
            .iter()
            .map(|f| Entry {
                word: ddi_chat::picture::emoji_word(f).unwrap(),
                file: format!("noto/{f}"),
                kind: Kind::Emoji,
                animated: false,
            })
            .collect(),
    }
}

fn setup(asks: bool, from: EmotesFrom, signed_in: bool) -> Setup {
    Setup {
        asks,
        from,
        api: signed_in.then(|| "https://api.test/".into()),
        at: None,
    }
}

/// A store over a fake shell.
fn fake(index: Option<Index>, setup: Setup, online: bool) -> Rc<RefCell<Log>> {
    let log = Rc::new(RefCell::new(Log {
        setup: Some(setup),
        index,
        online,
        frames: 3,
        ..Log::default()
    }));
    reset(Some(Box::new(Fake(log.clone()))));
    // Each test's versions counted from the start.
    super::with(|s| s.version = 0);
    log
}

/// A fake shell signed in, online, its fallback three emoji (the
/// stills' tests').
pub(crate) fn fake_signed_in() -> Rc<RefCell<Log>> {
    fake(Some(emoji_index()), setup(true, EmotesFrom::TwitchAndOthers, true), true)
}

fn frames(n: usize) {
    for _ in 0..n {
        pump();
    }
}

fn words() -> Vec<String> {
    shown().into_iter().map(|(w, ..)| w).collect()
}

/// Nothing is read until a chat picture is wanted; then the fallback
/// alone (a card's): the providers only once a chooser opens.
#[test]
fn the_providers_are_asked_only_when_a_chooser_opens() {
    let log = fake(Some(emoji_index()), setup(true, EmotesFrom::TwitchAndOthers, true), true);
    frames(5);
    assert_eq!(log.borrow().index_asked, 0);
    assert!(shown().is_empty() && version() == 0);
    want_fallback();
    assert!(settling());
    frames(5);
    want_fallback();
    assert!(!settling() && !busy());
    assert_eq!(log.borrow().index_asked, 1, "read once");
    assert_eq!(words(), ["😂", "🔥", "❤"]);
    assert_eq!(version(), 1);
    assert!(log.borrow().reads.is_empty(), "a card asks no provider");
    assert!(log.borrow().fetches.iter().all(|f| f.emote.provider == Provider::Test));
    // A chooser: the four sets, then four images a provider.
    open();
    frames(20);
    let l = log.borrow();
    assert_eq!(l.reads.len(), 4);
    let real: Vec<&Fetch> = l.fetches.iter().filter(|f| f.emote.provider != Provider::Test).collect();
    assert_eq!(real.len(), 4 + 4 + 4 + 4, "{real:?}");
    drop(l);
    assert!(!busy());
    // Shown once, real ones first, the providers turn by turn, the
    // fallback after.
    assert_eq!(version(), 2);
    let s = shown();
    assert_eq!(s.len(), 16 + 3);
    let providers: Vec<Provider> = s.iter().take(4).map(|(_, e, _)| e.provider).collect();
    assert_eq!(providers, [Provider::Twitch, Provider::SevenTv, Provider::Bttv, Provider::Ffz]);
    assert_eq!(s[16].0, "😂");
    // Each image's answer for a picture's chat; an unknown one none.
    for (_, _, image) in &s {
        assert!(matches!(answer(&image.url), Some(Some(_))), "{}", image.url);
    }
    assert!(matches!(answer("https://elsewhere.test/x.png"), Some(None)));
    // Opened again: nothing asked again.
    open();
    frames(5);
    assert_eq!(log.borrow().reads.len(), 4);
    assert_eq!(version(), 2);
    let c = counts();
    assert_eq!((c.sets, c.images, c.fallback), (4, 16, 3));
}

/// Signed out, our server is never asked (no Twitch, no proxy); "Emotes
/// from: Twitch" signed out asks nobody; a device that may not ask asks
/// nobody; signed in with Twitch alone, Twitch's set through the server.
#[test]
fn signed_out_and_twitch_alone_ask_whom_they_should() {
    let log = fake(None, setup(true, EmotesFrom::TwitchAndOthers, false), true);
    open();
    frames(20);
    {
        let l = log.borrow();
        let asked: Vec<(Provider, Via)> = l.reads.iter().map(|r| (r.provider, r.via)).collect();
        assert_eq!(
            asked,
            [(Provider::SevenTv, Via::Direct), (Provider::Bttv, Via::Direct), (Provider::Ffz, Via::Direct)]
        );
        assert!(l.fetches.iter().all(|f| f.via == Via::Direct && !f.url.contains("api.test")));
        assert!(l.fetches.iter().all(|f| f.emote.provider != Provider::Twitch));
    }
    assert!(shown().iter().all(|(_, e, _)| e.provider != Provider::Twitch));
    assert_eq!(shown().len(), 12);

    let log = fake(None, setup(true, EmotesFrom::TwitchOnly, false), true);
    open();
    frames(20);
    assert!(log.borrow().reads.is_empty() && log.borrow().fetches.is_empty());
    assert!(!busy());

    let log = fake(None, setup(false, EmotesFrom::TwitchAndOthers, true), true);
    open();
    frames(20);
    assert!(log.borrow().reads.is_empty() && log.borrow().fetches.is_empty());

    let log = fake(None, setup(true, EmotesFrom::TwitchOnly, true), true);
    open();
    frames(20);
    let l = log.borrow();
    assert_eq!(
        l.reads.iter().map(|r| (r.provider, r.via)).collect::<Vec<_>>(),
        [(Provider::Twitch, Via::Proxy)]
    );
    assert!(l.fetches.iter().all(|f| f.emote.provider == Provider::Twitch));
    drop(l);
    assert!(shown().iter().all(|(_, e, _)| e.provider == Provider::Twitch));
}

/// Offline: every read fails (through the proxy too), the fallback shows
/// and nothing moves after it; held answers never hold a frame up (the
/// fallback waits its frames at most, the real ones never).
#[test]
fn offline_shows_the_fallback_and_nothing_waits() {
    let log = fake(Some(emoji_index()), setup(true, EmotesFrom::TwitchAndOthers, true), false);
    want_fallback();
    open();
    frames(30);
    assert!(!busy());
    assert_eq!(words(), ["😂", "🔥", "❤"]);
    assert_eq!(version(), 1, "the fallback once, nothing after");
    // Each set asked directly, then through the proxy (Twitch's there
    // alone), then given up.
    let reads: Vec<(Provider, Via)> = log.borrow().reads.iter().map(|r| (r.provider, r.via)).collect();
    assert_eq!(reads.len(), 7, "{reads:?}");
    assert!(log.borrow().fetches.iter().all(|f| f.emote.provider == Provider::Test));

    // Nothing answers at all: the fallback is given up on after its
    // frames, the real reads after theirs, and no picture waited for
    // the providers meanwhile (the fallback's version came first).
    let log = fake(Some(emoji_index()), setup(true, EmotesFrom::TwitchAndOthers, true), true);
    log.borrow_mut().hold = true;
    want_fallback();
    open();
    frames(SETTLE_MOST as usize);
    assert!(settling());
    frames(1);
    assert!(!settling(), "the fallback waits its frames at most");
    assert!(shown().is_empty());
    assert!(busy());
    frames(READ_MOST as usize);
    assert!(!busy(), "the reads are given up");
    assert!(shown().is_empty());
}

/// Without a fallback (an empty folder, no index), the real ones alone;
/// without either, nothing (the shapes made by code).
#[test]
fn an_empty_fallback_shows_nothing_of_its_own() {
    fake(Some(Index::default()), setup(false, EmotesFrom::TwitchAndOthers, true), true);
    want_fallback();
    frames(3);
    assert!(!settling());
    assert!(shown().is_empty() && version() == 0);
    fake(None, setup(false, EmotesFrom::TwitchAndOthers, true), true);
    want_fallback();
    frames(3);
    assert!(!settling() && shown().is_empty());
}

/// What is kept is bounded: an animation past the bytes its first frame,
/// an image past them not at all.
#[test]
fn what_is_kept_is_bounded() {
    let log = fake(None, setup(true, EmotesFrom::TwitchAndOthers, true), true);
    // Each animated image 64 × 64 × 4 × 2000 bytes: 32 MiB, past the
    // bound alone.
    log.borrow_mut().frames = 2000;
    open();
    frames(20);
    let c = counts();
    assert!(c.kept_bytes <= KEPT_BYTES, "{c:?}");
    assert_eq!(c.kept, 16);
    let animated: Vec<_> = shown().into_iter().filter(|(_, e, _)| e.animated).collect();
    assert!(!animated.is_empty());
    for (_, _, image) in animated {
        let Some(Some(d)) = answer(&image.url) else { panic!("kept") };
        assert_eq!(d.durations.len(), 1, "its first frame alone");
    }
}

/// A device that turned its chat off since: the real ones go at the next
/// open, the fallback stays.
#[test]
fn turned_off_the_real_ones_go() {
    let log = fake(Some(emoji_index()), setup(true, EmotesFrom::TwitchAndOthers, true), true);
    want_fallback();
    open();
    frames(20);
    assert_eq!(shown().len(), 19);
    log.borrow_mut().setup = Some(setup(false, EmotesFrom::TwitchAndOthers, true));
    let v = version();
    open();
    assert_eq!(words(), ["😂", "🔥", "❤"]);
    assert_eq!(version(), v + 1);
}

/// An image kept is answered as the store's own pixels, each time
/// (efficiency round S5B, finding 4): before, each answer copied them
/// whole (a 72-pixel emoji's 20,736 bytes, a chat's every image for each
/// picture of it); now none are, every answer the one allocation.
#[test]
fn an_images_answers_share_its_pixels() {
    let url = "https://example.invalid/kept.png";
    with(|s| s.keep(url.to_string(), Decoded::still([72, 72], vec![7; 72 * 72 * 4])));
    let (Some(Some(a)), Some(Some(b))) = (answer(url), answer(url)) else {
        panic!("kept");
    };
    let copied = [&a, &b].iter().filter(|d| !Rc::ptr_eq(d, &a)).count() * a.rgba.len();
    println!("bytes copied by two answers: {copied}");
    assert!(Rc::ptr_eq(&a, &b));
    assert_eq!(copied, 0);
}
