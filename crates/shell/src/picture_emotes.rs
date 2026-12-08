//! The emotes of Settings' pictures of a room's chat (round EM,
//! `docs/plans/multiplayer-twitch.md`, "Round EM"; the choice of which in
//! `ddi_chat::picture`), for the session, one store a thread (both shells
//! draw their stills on their main thread).
//!
//! - **The fallback** (`assets/emotes/`: the maintainer's sample emotes,
//!   then Noto's emoji) is read when a chat picture is first wanted (a
//!   card's or a chooser's), its images fetched and decoded by the shell
//!   as any emote's are ([`Io::fetch`]), so the pictures' first stills wait
//!   for it a little ([`settling`], at most [`SETTLE_MOST`] frames).
//! - **Real global emotes** are asked for only when a chooser showing a
//!   chat picture opens ([`open`], from `crate::stills`), only where the
//!   shell's [`Setup`] says this device may ask (the player's own run and
//!   "Twitch chat in rooms" on), only whom it may ask (signed out: never
//!   our server, so neither Twitch's set nor the proxy; "Emotes from:
//!   Twitch": Twitch's alone), through the real chat's code: the sets by
//!   `ddi_chat::global::GlobalSets`, the images by an
//!   `ddi_chat::cache::EmoteCache` (directly, then through the proxy once),
//!   fetched and decoded off the frame by the shell under
//!   `anim-limits-v0`. The pictures never wait for them: once every one
//!   asked for has ended, those in are shown, the stills drawn again once
//!   ([`version`]).
//!
//! What a picture's chat shows is [`shown`], given its images by
//! [`answer`]. Kept for the session: at most [`KEPT_MOST`] images and
//! [`KEPT_BYTES`] of decoded pixels (past it an animation keeps its first
//! frame, else an image is not kept).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ddi_chat::EmotesFrom;
use ddi_chat::cache::{Answer, EmoteCache, Fetch, Got, Via};
use ddi_chat::emotes::{EmoteSets, List, Provider};
use ddi_chat::global::{GlobalSets, SetRead};
use ddi_chat::overlay::Readiness;
use ddi_chat::picture::{self, Index};

use crate::chat::Decoded;

/// Frames the pictures' first stills wait for the fallback at most (a
/// few seconds; it is the game's own files).
pub const SETTLE_MOST: u32 = 240;
/// Frames the real emotes' reads and fetches may take at most before
/// those in are shown and the rest given up (about thirty seconds at 60
/// frames a second; each request has the shell's own bound besides).
pub const READ_MOST: u32 = 1800;
/// Images kept at most.
pub const KEPT_MOST: usize = 96;
/// Decoded pixels kept at most, bytes.
pub const KEPT_BYTES: usize = 16 << 20;

/// What a shell says of this device when a chooser opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    /// Whether the providers may be asked at all: the player's own run
    /// (never a test's, a tool's or the gallery's export) on a device
    /// whose "Twitch chat in rooms" is on.
    pub asks: bool,
    /// The device's "Emotes from".
    pub from: EmotesFrom,
    /// Our server's API base where signed in (its proxy and Twitch's
    /// list need a sign-in); none signed out.
    pub api: Option<String>,
    /// TESTING ONLY: every provider's address served from here instead
    /// (`ddi_chat::global::local`).
    pub at: Option<String>,
}

/// What came back to a shell since the last frame.
#[derive(Debug)]
pub enum Back {
    /// The fallback's index (none: there is none).
    Index(Option<Index>),
    /// A set's read: its text or why it failed, and the bytes received.
    Set {
        provider: Provider,
        via: Via,
        answer: Result<String, String>,
        bytes: usize,
    },
    /// An image fetched and decoded (none: failed or refused), and the
    /// bytes received.
    Image {
        fetch: Fetch,
        decoded: Option<Decoded>,
        bytes: usize,
    },
}

/// A shell's side: the reads and fetches made off the frame, their
/// answers taken each frame.
pub trait Io {
    /// The device now ([`Setup`]).
    fn setup(&mut self) -> Setup;
    /// The fallback's folder's address, ending in `/` (the web's
    /// `emotes/`, desktop's assets folder's).
    fn base(&self) -> String;
    /// Read the fallback's index ([`Back::Index`]).
    fn index(&mut self);
    /// Read a provider's global set ([`Back::Set`]).
    fn read(&mut self, read: &SetRead);
    /// Fetch and decode an image as a chat's emote is ([`Back::Image`]).
    fn fetch(&mut self, fetch: &Fetch);
    /// What came back since.
    fn take(&mut self) -> Vec<Back>;
}

/// Requests made, bytes received and how they ended (the debug state's
/// and the round's report).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// The providers' sets asked (each way).
    pub sets: usize,
    /// Their images asked (each way).
    pub images: usize,
    /// The fallback's images read.
    pub fallback: usize,
    /// Bytes received from the providers (and the proxy).
    pub bytes: usize,
    /// Requests that failed.
    pub failed: usize,
    /// Images kept and their decoded bytes.
    pub kept: usize,
    pub kept_bytes: usize,
}

#[derive(Default)]
enum Fallback {
    #[default]
    NotAsked,
    /// Its index asked for, or its images being fetched.
    Loading {
        list: Option<List>,
        waited: u32,
    },
    Ready,
}

/// The real emotes' reads under one setup.
struct Real {
    key: (EmotesFrom, bool, Option<String>),
    sets: GlobalSets,
    cache: EmoteCache,
    chosen: Option<List>,
    waited: u32,
    done: bool,
}

struct Store {
    io: Option<Box<dyn Io>>,
    fallback: Fallback,
    fallback_cache: EmoteCache,
    fallback_list: List,
    real: Option<Real>,
    /// Images in, by their own address (the one a picture's chat asks).
    images: HashMap<String, Rc<Decoded>>,
    /// Addresses that never came.
    failed: Vec<String>,
    shown: List,
    version: u64,
    counts: Counts,
}

impl Default for Store {
    fn default() -> Store {
        Store {
            io: None,
            fallback: Fallback::NotAsked,
            fallback_cache: EmoteCache::new(None),
            fallback_list: Vec::new(),
            real: None,
            images: HashMap::new(),
            failed: Vec::new(),
            shown: Vec::new(),
            version: 0,
            counts: Counts::default(),
        }
    }
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

fn with<T>(f: impl FnOnce(&mut Store) -> T) -> T {
    STORE.with(|s| f(&mut s.borrow_mut()))
}

/// The shell's side, once (a second is not taken: the session keeps the
/// first).
pub fn install(io: Box<dyn Io>) {
    with(|s| {
        if s.io.is_none() {
            s.io = Some(io);
        }
    });
}

/// Whether a shell's side is there.
pub fn installed() -> bool {
    with(|s| s.io.is_some())
}

/// TESTS ONLY: the store as at the session's start, the shell's side
/// `io` (none: none); its version goes on from where it was, so that no
/// still kept under an earlier one is taken for a new one.
pub fn reset(io: Option<Box<dyn Io>>) {
    with(|s| {
        let version = s.version;
        *s = Store::default();
        s.io = io;
        s.version = version + 1;
    });
}

/// A chat picture is wanted (a card's or a chooser's): the fallback read
/// where it has not been.
pub fn want_fallback() {
    with(|s| {
        if !matches!(s.fallback, Fallback::NotAsked) {
            return;
        }
        let Some(io) = s.io.as_mut() else {
            return;
        };
        io.index();
        s.fallback = Fallback::Loading {
            list: None,
            waited: 0,
        };
    });
}

/// A chooser showing a chat picture opened: the real emotes asked for
/// where this device may ask and has not under the same setup this
/// session; where it may not (any more), only the fallback shown.
pub fn open() {
    with(|s| {
        let Some(io) = s.io.as_mut() else {
            return;
        };
        let setup = io.setup();
        if !setup.asks {
            if s.real.take().is_some() {
                s.reshow();
            }
            return;
        }
        let key = (setup.from, setup.api.is_some(), setup.at.clone());
        if s.real.as_ref().is_some_and(|r| r.key == key) {
            return;
        }
        let sets = match &setup.api {
            Some(api) => GlobalSets::new(setup.from, Some(api.clone()), setup.at.clone()),
            None => GlobalSets::signed_out(setup.from, setup.at.clone()),
        };
        let cache = EmoteCache::new(sets.api().map(str::to_string));
        s.real = Some(Real {
            key,
            sets,
            cache,
            chosen: None,
            waited: 0,
            done: false,
        });
    });
}

/// A frame: what came back taken in, what is next asked for.
pub fn pump() {
    with(Store::pump);
}

/// Whether the pictures' stills wait for the fallback.
pub fn settling() -> bool {
    with(|s| matches!(s.fallback, Fallback::Loading { .. }))
}

/// Whether anything is being read (frames go on meanwhile).
pub fn busy() -> bool {
    with(|s| {
        matches!(s.fallback, Fallback::Loading { .. }) || s.real.as_ref().is_some_and(|r| !r.done)
    })
}

/// Changes each time what the pictures show changes.
pub fn version() -> u64 {
    with(|s| s.version)
}

/// The emotes the pictures show now: the real ones in (the providers'
/// turn by turn), then the fallback's; none before the fallback is in
/// (the shapes made by code, `crate::chat_scene`).
pub fn shown() -> List {
    with(|s| s.shown.clone())
}

/// The image of address `url` for a picture's chat: in (`Some(Some)`),
/// never coming (`Some(None)`), or not yet (`None`).
/// Its pixels are shared with the store, never copied.
pub fn answer(url: &str) -> Option<Option<Rc<Decoded>>> {
    with(|s| {
        if let Some(d) = s.images.get(url) {
            return Some(Some(d.clone()));
        }
        let known = s.shown.iter().any(|(_, _, i)| i.url == url) && !s.failed.iter().any(|f| f == url);
        if known { None } else { Some(None) }
    })
}

/// Requests made and what they brought ([`Counts`]).
pub fn counts() -> Counts {
    with(|s| s.counts)
}

/// What each provider answered, for the debug state (null where nothing
/// was asked).
pub fn report() -> serde_json::Value {
    with(|s| {
        let c = s.counts;
        serde_json::json!({
            "version": s.version,
            "shown": s.shown.iter().map(|(w, e, _)| serde_json::json!([w, format!("{:?}", e.provider), e.animated])).collect::<Vec<_>>(),
            "sets": s.real.as_ref().map(|r| r.sets.report(r.chosen.as_ref().unwrap_or(&Vec::new()))),
            "requests": {"sets": c.sets, "images": c.images, "fallback": c.fallback, "bytes": c.bytes, "failed": c.failed},
            "kept": {"images": c.kept, "bytes": c.kept_bytes},
        })
    })
}

impl Store {
    fn pump(&mut self) {
        let Some(io) = self.io.as_mut() else {
            return;
        };
        let backs = io.take();
        for back in backs {
            match back {
                Back::Index(index) => {
                    let base = self.io.as_ref().map(|io| io.base()).unwrap_or_default();
                    let list = index.map(|i| i.list(&base)).unwrap_or_default();
                    let sets = sets_of(&list);
                    for (_, e, _) in &list {
                        self.fallback_cache.want(e, &sets);
                    }
                    if let Fallback::Loading { list: l, .. } = &mut self.fallback {
                        *l = Some(list);
                    }
                }
                Back::Set {
                    provider,
                    via,
                    answer,
                    bytes,
                } => {
                    self.counts.bytes += bytes;
                    self.counts.failed += usize::from(answer.is_err());
                    if let Some(r) = &mut self.real {
                        r.sets.answered(provider, via, answer);
                    }
                }
                Back::Image { fetch, decoded, bytes } => self.image_back(fetch, decoded, bytes),
            }
        }
        self.pump_fallback();
        self.pump_real();
    }

    fn image_back(&mut self, fetch: Fetch, decoded: Option<Decoded>, bytes: usize) {
        let fallback = fetch.emote.provider == Provider::Test;
        if !fallback {
            self.counts.bytes += bytes;
        }
        self.counts.failed += usize::from(decoded.is_none());
        let got = decoded.as_ref().map(|d| Got {
            size: d.size,
            durations: d.durations.clone(),
        });
        let fallback_list = if fallback { self.fallback_list_or_loading() } else { Vec::new() };
        let (cache, list) = match (fallback, &mut self.real) {
            (true, _) => (&mut self.fallback_cache, fallback_list),
            (false, Some(r)) => (&mut r.cache, r.chosen.clone().unwrap_or_default()),
            (false, None) => return,
        };
        let answer = cache.fetched(&fetch.emote, fetch.via, got);
        let Some((_, _, image)) = list.iter().find(|(_, e, _)| *e == fetch.emote) else {
            return;
        };
        let url = image.url.clone();
        match (answer, decoded) {
            (Answer::Place { .. }, Some(d)) => self.keep(url, d),
            (Answer::Retry, _) => {}
            _ => self.failed.push(url),
        }
    }

    fn fallback_list_or_loading(&self) -> List {
        match &self.fallback {
            Fallback::Loading { list: Some(l), .. } => l.clone(),
            _ => self.fallback_list.clone(),
        }
    }

    /// Keeps an image within the bounds: an animation past them its
    /// first frame; an image past them not at all.
    fn keep(&mut self, url: String, mut d: Decoded) {
        let size = |d: &Decoded| d.rgba.len();
        if self.images.len() >= KEPT_MOST {
            self.failed.push(url);
            return;
        }
        if self.counts.kept_bytes + size(&d) > KEPT_BYTES && d.durations.len() > 1 {
            let first = d.frame(0).map(<[u8]>::to_vec).unwrap_or_default();
            d = Decoded::still(d.size, first);
        }
        if self.counts.kept_bytes + size(&d) > KEPT_BYTES {
            self.failed.push(url);
            return;
        }
        self.counts.kept += 1;
        self.counts.kept_bytes += size(&d);
        self.images.insert(url, Rc::new(d));
    }

    fn pump_fallback(&mut self) {
        let Fallback::Loading { list, waited } = &mut self.fallback else {
            return;
        };
        *waited += 1;
        let over = *waited > SETTLE_MOST;
        let Some(list) = list.clone() else {
            if over {
                self.fallback = Fallback::Ready;
            }
            return;
        };
        self.fallback_cache.next_frame();
        let starts = self.fallback_cache.start();
        let io = self.io.as_mut().expect("there");
        for f in starts {
            self.counts.fallback += 1;
            io.fetch(&f);
        }
        let ended = list
            .iter()
            .all(|(_, e, _)| !matches!(self.fallback_cache.readiness(e), Readiness::Waiting));
        if ended || over {
            self.fallback_list = list
                .into_iter()
                .filter(|(_, _, i)| self.images.contains_key(&i.url))
                .collect();
            self.fallback = Fallback::Ready;
            self.reshow();
        }
    }

    fn pump_real(&mut self) {
        let Some(r) = &mut self.real else {
            return;
        };
        if r.done {
            return;
        }
        r.waited += 1;
        let io = self.io.as_mut().expect("there");
        for read in r.sets.start() {
            self.counts.sets += 1;
            io.read(&read);
        }
        if r.chosen.is_none() && r.sets.done() {
            let chosen = r.sets.assortment(picture::ANIMATED, picture::STILL);
            let sets = sets_of(&chosen);
            for (_, e, _) in &chosen {
                r.cache.want(e, &sets);
            }
            r.chosen = Some(chosen);
        }
        let Some(chosen) = r.chosen.clone() else {
            if r.waited > READ_MOST {
                r.done = true;
            }
            return;
        };
        r.cache.next_frame();
        for f in r.cache.start() {
            // In already this session (another setup's, the same image):
            // answered at once, nothing asked.
            let direct = chosen.iter().find(|(_, e, _)| *e == f.emote).map(|(_, _, i)| i.url.clone());
            if let Some(d) = direct.as_ref().and_then(|u| self.images.get(u)) {
                let got = Got {
                    size: d.size,
                    durations: d.durations.clone(),
                };
                r.cache.fetched(&f.emote, f.via, Some(got));
                continue;
            }
            self.counts.images += 1;
            io.fetch(&f);
        }
        let ended = chosen
            .iter()
            .all(|(_, e, _)| !matches!(r.cache.readiness(e), Readiness::Waiting));
        if ended || r.waited > READ_MOST {
            r.done = true;
            self.reshow();
        }
    }

    /// What the pictures show, again: the version moves where it changed.
    fn reshow(&mut self) {
        let real: List = self
            .real
            .as_ref()
            .filter(|r| r.done)
            .and_then(|r| r.chosen.clone())
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, _, i)| self.images.contains_key(&i.url))
            .collect();
        let mut shown = picture::interleaved(&real);
        for item in &self.fallback_list {
            if !shown.iter().any(|(w, ..)| *w == item.0) {
                shown.push(item.clone());
            }
        }
        self.counts.kept = self.images.len();
        if shown != self.shown {
            self.shown = shown;
            self.version += 1;
        }
    }
}

/// Sets that give each of `list`'s emotes its image (nothing asked of a
/// provider by them).
fn sets_of(list: &List) -> EmoteSets {
    let mut sets = EmoteSets::offline();
    for (_, e, i) in list {
        sets.set_image(e.clone(), i.clone());
    }
    sets
}

#[cfg(test)]
pub(crate) mod tests;
